//! Screen sharing and screenshots for other programs: the part of xdg-desktop-portal that every desktop brings itself.

use std::{
    collections::{HashMap, VecDeque},
    future::poll_fn,
    hash::{BuildHasher, RandomState},
    path::PathBuf,
    process::{Command, Stdio},
    sync::{Arc, Mutex},
    task::{Poll, Waker},
    time::{Duration, SystemTime},
};

use smithay::{
    backend::{
        allocator::{Fourcc, Modifier, gbm::{GbmAllocator, GbmBufferFlags, GbmDevice}},
        renderer::gles::GlesRenderer,
    },
    desktop::PopupManager,
    input::pointer::CursorImageStatus,
    reexports::calloop::{LoopHandle, channel::{self, Sender}, timer::{TimeoutAction, Timer}},
    utils::{Physical, Point, Size},
    wayland::seat::WaylandFocus,
};
use tracing::{info, warn};
use zbus::{ObjectServer, OwnedObjectPath, OwnedVariant, Variant, object_server::SignalEmitter};

use crate::{
    cast::{self, Cast, Gpu, PipeWire},
    drops::Act,
    menu::{Choice, Form, Item, Kind},
    render::{Elem, Final, tree, zoomed},
    state::Rune,
};

const PATH: &str = "/org/freedesktop/portal/desktop";
pub const NAME: &str = "org.freedesktop.impl.portal.desktop.runewm";
const SCREEN: u32 = 1;
const WINDOW: u32 = 2;
/// What a call answers: it went well, or the user said no.
const DONE: u32 = 0;
const NO: u32 = 1;

type Options = HashMap<String, OwnedVariant>;
type Results = HashMap<&'static str, Variant<'static>>;

/// The answer, or that there won't be one; and who to wake for it.
type Slot<T> = (Option<Option<T>>, Option<Waker>);

/// One answer from the main loop to a call that waits for it. Without one, the call hears nothing.
pub struct Answer<T>(Arc<Mutex<Slot<T>>>);

impl<T> Answer<T> {
    pub fn new() -> (Self, impl Future<Output = Option<T>>) {
        let slot = Arc::new(Mutex::new(Slot::<T>::default()));
        let theirs = slot.clone();
        let wait = poll_fn(move |cx| {
            let mut slot = theirs.lock().unwrap();
            match slot.0.take() {
                Some(answer) => Poll::Ready(answer),
                None => { slot.1 = Some(cx.waker().clone()); Poll::Pending }
            }
        });
        (Self(slot), wait)
    }

    pub fn send(self, value: T) {
        self.0.lock().unwrap().0 = Some(Some(value));
    }
}

impl<T> Drop for Answer<T> {
    fn drop(&mut self) {
        let mut slot = self.0.lock().unwrap();
        slot.0.get_or_insert(None);
        if let Some(waker) = slot.1.take() {
            waker.wake();
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum What {
    Screen,
    Window(u64),
}

/// What an app wants, as far as it has told.
#[derive(Clone, Default)]
struct Wish {
    kinds: u32,
    cursor: bool,
    /// whether it would like to have the same again next time
    lasts: bool,
    /// the key it got for that last time
    again: Option<String>,
}

struct Ask {
    handle: String,
    session: String,
    app: String,
    wish: Wish,
    /// the user wants it to have the same again without asking
    keep: bool,
    answer: Answer<Given>,
}

/// What an app may see again without asking, until the user stops it once.
#[derive(Clone, PartialEq, Debug)]
struct Grant {
    key: String,
    /// who may; nothing for programs that don't say who they are
    asker: String,
    /// the app and the title of a window, or the whole screen
    window: Option<(String, String)>,
}

fn grants_file() -> PathBuf {
    crate::log_path().with_file_name("shares")
}

fn read_grants(text: &str) -> Vec<Grant> {
    text.lines().filter_map(|line| {
        let [key, asker, app, title] = line.split('\t').collect::<Vec<_>>().try_into().ok()?;
        Some(Grant { key: key.into(), asker: asker.into(), window: (!app.is_empty()).then(|| (app.into(), title.into())) })
    }).collect()
}

fn write_grants(grants: &[Grant]) -> String {
    // shortcut: a grant nobody uses any more only goes when there are fifty newer ones, show them in the settings if that is too long
    grants.iter().rev().take(50).rev().map(|g| {
        let (app, title) = g.window.as_ref().map_or(("", ""), |(app, title)| (app, title));
        format!("{}\t{}\t{app}\t{title}\n", g.key, g.asker)
    }).collect()
}

fn grants() -> Vec<Grant> {
    read_grants(&std::fs::read_to_string(grants_file()).unwrap_or_default())
}

fn save_grants(grants: &[Grant]) {
    let file = grants_file();
    if let Err(err) = std::fs::create_dir_all(file.parent().unwrap()).and_then(|()| crate::source::save(&file, &write_grants(grants))) {
        warn!("could not write who may share the screen: {err}");
    }
}

/// On one line, the way it is written down.
fn flat(text: &str) -> String {
    text.replace(char::is_control, " ")
}

/// com.obsproject.Studio is OBS Studio; programs that aren't in a box don't say who they are.
fn name_of(id: &str) -> String {
    let known = crate::apps::installed("").into_iter().find(|app| !id.is_empty() && app.id == id).map(|app| app.name);
    known.or_else(|| id.rsplit('.').find(|part| !part.is_empty()).map(Into::into)).unwrap_or("An app".into())
}

struct Given {
    node: u32,
    kind: u32,
    size: Size<i32, Physical>,
    /// so it can have the same again without asking
    key: Option<String>,
}

enum Event {
    /// Our name is known on the bus now, or it can't be.
    Ready(Option<zbus::Connection>),
    Ask(Ask),
    /// The app doesn't want an answer any more.
    Cancel(String),
    /// The app is done with what it was given.
    End(String),
}

struct Casting {
    session: String,
    /// who sees it
    app: String,
    asker: String,
    what: What,
    cursor: bool,
    cast: Cast,
    /// who waits for the stream to be there, and what to tell them
    answer: Option<(Answer<Given>, Option<Grant>)>,
}

#[derive(Default)]
pub struct Share {
    asks: VecDeque<Ask>,
    /// the one the open menu is about
    asking: Option<Ask>,
    casts: Vec<Casting>,
    pipewire: Option<PipeWire>,
    out: Option<Sender<cast::Event>>,
    bus: Option<zbus::Connection>,
    /// the windows that keys stand for, as long as we run
    known: HashMap<String, u64>,
    last: u64,
    /// a picture that was too early is on its way
    soon: bool,
    /// somebody is shown a picture every now and then, even if nothing changes
    beat: bool,
}

impl Share {
    pub fn active(&self) -> bool {
        !self.casts.is_empty()
    }

    /// Windows somebody looks at although they may not be on screen.
    pub fn windows(&self) -> impl Iterator<Item = u64> {
        self.casts.iter().filter_map(|c| match c.what { What::Window(id) if c.cast.watched() => Some(id), _ => None })
    }
}

// ---- what other programs see

struct Session {
    out: Sender<Event>,
    path: String,
}

#[zbus::interface(name = "org.freedesktop.impl.portal.Session")]
impl Session {
    async fn close(&self, #[zbus(object_server)] server: &ObjectServer) {
        let _ = self.out.send(Event::End(self.path.clone()));
        let _ = server.remove::<Self, _>(self.path.as_str()).await;
    }

    #[zbus(signal)]
    async fn closed(emitter: &SignalEmitter<'_>) -> zbus::Result<()>;

    #[zbus(property)]
    fn version(&self) -> u32 {
        1
    }
}

struct Request {
    out: Sender<Event>,
    path: String,
}

#[zbus::interface(name = "org.freedesktop.impl.portal.Request")]
impl Request {
    fn close(&self) {
        let _ = self.out.send(Event::Cancel(self.path.clone()));
    }
}

struct ScreenCast {
    out: Sender<Event>,
    wishes: Mutex<HashMap<String, Wish>>,
}

fn number(options: &Options, key: &str) -> Option<u32> {
    options.get(key).and_then(|v| u32::try_from(v).ok())
}

/// What we gave out as `restore_data` before; anything else is somebody else's.
fn again(options: &Options) -> Option<String> {
    let Variant::Structure(data) = &**options.get("restore_data")? else { return None };
    match data.fields() {
        [Variant::Str(vendor), Variant::U32(2), Variant::Variant(key)] if vendor == "RuneWM" => match &**key {
            Variant::Str(key) => Some(key.to_string()),
            _ => None,
        },
        _ => None,
    }
}

#[zbus::interface(name = "org.freedesktop.impl.portal.ScreenCast")]
impl ScreenCast {
    async fn create_session(
        &self, _handle: OwnedObjectPath, session_handle: OwnedObjectPath, _app_id: String, _options: Options,
        #[zbus(object_server)] server: &ObjectServer,
    ) -> (u32, Results) {
        let session = Session { out: self.out.clone(), path: session_handle.to_string() };
        if let Err(err) = server.at(session_handle, session).await {
            warn!("no session for screen sharing: {err}");
            return (2, Results::new());
        }
        (DONE, Results::new())
    }

    fn select_sources(&self, _handle: OwnedObjectPath, session_handle: OwnedObjectPath, _app_id: String, options: Options) -> (u32, Results) {
        let kinds = number(&options, "types").unwrap_or(SCREEN) & (SCREEN | WINDOW);
        let wish = Wish { kinds: if kinds == 0 { SCREEN } else { kinds }, cursor: number(&options, "cursor_mode") == Some(2), lasts: number(&options, "persist_mode").is_some_and(|p| p > 0), again: again(&options) };
        self.wishes.lock().unwrap().insert(session_handle.to_string(), wish);
        (DONE, Results::new())
    }

    async fn start(
        &self, handle: OwnedObjectPath, session_handle: OwnedObjectPath, app_id: String, _parent_window: String, _options: Options,
        #[zbus(object_server)] server: &ObjectServer,
    ) -> (u32, Results) {
        let session = session_handle.to_string();
        let wish = self.wishes.lock().unwrap().remove(&session).unwrap_or(Wish { kinds: SCREEN, ..Wish::default() });
        let _ = server.at(&handle, Request { out: self.out.clone(), path: handle.to_string() }).await;
        let (answer, wait) = Answer::new();
        let _ = self.out.send(Event::Ask(Ask { handle: handle.to_string(), session, app: app_id, wish, keep: false, answer }));
        let given = wait.await;
        let _ = server.remove::<Request, _>(&handle).await;
        let Some(given) = given else { return (NO, Results::new()) };
        let mut about: Results = HashMap::from([("size", Variant::new((given.size.w, given.size.h))), ("source_type", Variant::new(given.kind))]);
        if given.kind == SCREEN {
            about.insert("position", Variant::new((0i32, 0i32)));
        }
        let mut results = HashMap::from([("streams", Variant::new(vec![(given.node, about)]))]);
        match given.key {
            Some(key) => results.insert("restore_data", Variant::new(("RuneWM", 2u32, Variant::new(key)))),
            None => results.insert("persist_mode", Variant::new(0u32)),
        };
        (DONE, results)
    }

    #[zbus(property)]
    fn available_source_types(&self) -> u32 {
        SCREEN | WINDOW
    }

    /// Without the pointer, or with it in the picture.
    #[zbus(property)]
    fn available_cursor_modes(&self) -> u32 {
        1 | 2
    }

    #[zbus(property, name = "version")]
    fn version(&self) -> u32 {
        5
    }
}

struct Screenshot {
    /// where our own screen is to be found
    display: String,
}

impl Screenshot {
    /// Runs a small script aside, and gives back what it prints if it went well.
    async fn script(&self, script: &'static str, words: Vec<String>) -> Option<Vec<u8>> {
        let (answer, wait) = Answer::new();
        let mut command = Command::new("sh");
        command.args(["-c", script, "sh"]).args(words).env("WAYLAND_DISPLAY", &self.display).stdin(Stdio::null());
        std::thread::spawn(move || {
            if let Some(out) = command.output().ok().filter(|out| out.status.success()) {
                answer.send(out.stdout);
            }
        });
        wait.await
    }
}

#[zbus::interface(name = "org.freedesktop.impl.portal.Screenshot")]
impl Screenshot {
    async fn screenshot(&self, _handle: OwnedObjectPath, _app_id: String, _parent_window: String, options: Options) -> (u32, Results) {
        let pick = options.get("interactive").and_then(|v| bool::try_from(v).ok()).unwrap_or(false);
        let made = self.script(
            r#"if [ -n "$1" ]; then at=$(slurp -d) || exit 1; set -- -g "$at"; else set --; fi
               dir="$(xdg-user-dir PICTURES)/Screenshots"; mkdir -p "$dir" || exit 1
               file="$dir/$(date +%Y-%m-%d_%H-%M-%S_%N).png"; grim "$@" "$file" && printf %s "$file""#,
            vec![if pick { "pick".into() } else { String::new() }],
        ).await;
        match made.and_then(|name| String::from_utf8(name).ok()) {
            Some(file) => (DONE, HashMap::from([("uri", Variant::new(uri(&file)))])),
            None => (NO, Results::new()),
        }
    }

    async fn pick_color(&self, _handle: OwnedObjectPath, _app_id: String, _parent_window: String, _options: Options) -> (u32, Results) {
        // a picture of one pixel; its colour is the last three bytes
        let made = self.script(r#"at=$(slurp -p) || exit 1; grim -g "$at" -t ppm - | tail -c 3"#, Vec::new()).await;
        match made.as_deref() {
            Some([r, g, b]) => {
                let part = |n: &u8| *n as f64 / 255.0;
                (DONE, HashMap::from([("color", Variant::new((part(r), part(g), part(b))))]))
            }
            _ => (NO, Results::new()),
        }
    }

    #[zbus(property, name = "version")]
    fn version(&self) -> u32 {
        2
    }
}

/// A file name the way a link has it.
fn uri(file: &str) -> String {
    let plain = |b: &u8| b.is_ascii_alphanumeric() || b"/-_.~".contains(b);
    file.bytes().fold("file://".into(), |out, b| if plain(&b) { out + &(b as char).to_string() } else { out + &format!("%{b:02X}") })
}

/// What xdg-desktop-portal has to read to find us. The folder is named to it in XDG_DESKTOP_PORTAL_DIR.
pub fn describe(dir: PathBuf) -> std::io::Result<PathBuf> {
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir)?;
    // it looks nowhere else then, so everything that isn't for another desktop has to be there too
    for file in std::fs::read_dir("/usr/share/xdg-desktop-portal/portals").into_iter().flatten().flatten() {
        let other = std::fs::read_to_string(file.path()).is_ok_and(|text| text.contains("impl.portal.ScreenCast"));
        if !other {
            std::os::unix::fs::symlink(file.path(), dir.join(file.file_name()))?;
        }
    }
    std::fs::write(dir.join("runewm.portal"), include_str!("../data/runewm.portal"))?;
    std::fs::write(dir.join("runewm-portals.conf"), include_str!("../data/runewm-portals.conf"))?;
    Ok(dir)
}

/// Starts the service.
pub fn start(handle: &LoopHandle<'static, Rune>, state: &mut Rune) {
    let (out, incoming) = channel::channel();
    let (cast_out, cast_incoming) = channel::channel();
    let added = handle.insert_source(incoming, |event, _, state: &mut Rune| {
        let channel::Event::Msg(event) = event else { return };
        match event {
            Event::Ready(bus) => {
                state.share.bus = bus;
                state.session_ready();
            }
            Event::Ask(ask) => state.asked(ask),
            Event::Cancel(handle) => {
                state.share.asks.retain(|a| a.handle != handle);
                if state.share.asking.as_ref().is_some_and(|a| a.handle == handle) {
                    state.close_menu();
                }
            }
            Event::End(session) => state.end_casts(|c| c.session == session, false),
        }
    }).is_ok() && handle.insert_source(cast_incoming, |event, _, state: &mut Rune| {
        if let channel::Event::Msg(event) = event {
            state.cast_event(event);
        }
    }).is_ok();
    if !added {
        warn!("no screen sharing: the event loop is full");
        return state.session_ready();
    }
    state.share.out = Some(cast_out);
    let (bus, display) = (state.bus_address.clone(), state.socket.clone());
    std::thread::spawn(move || {
        let cast = ScreenCast { out: out.clone(), wishes: Mutex::default() };
        let builder = match &bus {
            Some(address) => zbus::connection::Builder::address(address.as_str()),
            None => zbus::connection::Builder::session(),
        };
        match zbus::block_on(builder.serve_at(PATH, cast).serve_at(PATH, Screenshot { display }).name(NAME).build()) {
            Ok(bus) => { let _ = out.send(Event::Ready(Some(bus))); }
            Err(err) => {
                warn!("no screen sharing: {err}");
                let _ = out.send(Event::Ready(None));
            }
        }
    });
}

// ---- what we do about it

impl Rune {
    fn asked(&mut self, ask: Ask) {
        // nothing of this desktop leaves it while it is locked
        if self.lock.on || self.output.is_none() {
            return;
        }
        match ask.wish.again.clone().and_then(|key| Some((self.find_shared(&key, &ask.app)?, key))) {
            Some((what, key)) => self.begin_cast(what, ask, Some(key)),
            None => self.share.asks.push_back(ask),
        }
    }

    /// Asks the user about the next app that wants a picture. Runs every loop.
    pub fn ask_next(&mut self) {
        if self.share.asking.is_none() && !self.ui.busy() && !self.lock.on
            && let Some(ask) = self.share.asks.pop_front()
        {
            self.share.asking = Some(ask);
            self.open_menu(Kind::Share);
        }
    }

    /// Who asks, and what there is to choose from. The no comes first: that is what Enter means for somebody who was just typing.
    pub fn share_items(&self) -> (String, Vec<Item>) {
        let Some(ask) = &self.share.asking else { return Default::default() };
        let mut out = vec![Item::new("Don't share", "", Choice::Share(None))];
        if ask.wish.lasts {
            out.push(Item::act(Form::Switch(ask.keep), ' ', "Remember this", "", Act::KeepShare));
        }
        if ask.wish.kinds & SCREEN != 0 {
            let size = self.pixels();
            out.push(Item::new("The whole screen", format!("{}x{}", size.w, size.h), Choice::Share(Some(What::Screen))));
        }
        if ask.wish.kinds & WINDOW != 0 {
            out.extend(self.wm.by_last_use().map(|w| Item::new(w.title(), "window", Choice::Share(Some(What::Window(w.id))))));
        }
        (format!("{} wants to see", name_of(&ask.app)), out)
    }

    /// The switch in the question.
    pub fn keep_share(&mut self) {
        if let Some(ask) = &mut self.share.asking {
            ask.keep = !ask.keep;
        }
        let (items, now) = (self.share_items().1, self.time());
        if let Some(menu) = self.ui.menu.as_mut().filter(|m| m.kind == Kind::Share) {
            menu.other(items, &self.config.look, now);
        }
    }

    pub fn take_ask(&mut self) -> Option<AskToken> {
        self.share.asking.take().map(AskToken)
    }

    pub fn share(&mut self, what: What, ask: AskToken) {
        self.begin_cast(what, ask.0, None);
    }

    /// What the app gets again next time, under this key or a new one. A window without an app can't be found again.
    fn grant(&self, what: What, asker: &str, key: Option<String>) -> Option<Grant> {
        let window = match what {
            What::Screen => None,
            What::Window(id) => Some(self.wm.get(id).map(|w| (flat(&w.app_id()), flat(&w.title()))).filter(|(app, _)| !app.is_empty())?),
        };
        let key = key.unwrap_or_else(|| format!("{:016x}", RandomState::new().hash_one(SystemTime::now())));
        Some(Grant { key, asker: flat(asker), window })
    }

    /// What this app may have again: the same window, or the only one that looks like it. Never another one instead.
    fn find_shared(&self, key: &str, asker: &str) -> Option<What> {
        let grant = grants().into_iter().find(|g| g.key == key && g.asker == flat(asker))?;
        let Some((app, title)) = grant.window else { return Some(What::Screen) };
        if let Some(id) = self.share.known.get(key).filter(|id| self.wm.get(**id).is_some()) {
            return Some(What::Window(*id));
        }
        let mut alike = self.wm.wins.iter().filter(|w| flat(&w.app_id()) == app && flat(&w.title()) == title);
        alike.next().filter(|_| alike.next().is_none()).map(|w| What::Window(w.id))
    }

    fn shared_size(&self, what: What) -> Option<Size<i32, Physical>> {
        let size = match what {
            What::Screen => self.pixels(),
            What::Window(id) => self.wm.get(id)?.window.geometry().size.to_f64().to_physical(self.zoom()).to_i32_round(),
        };
        (size.w > 0 && size.h > 0).then_some(size)
    }

    /// With a key, the app had this before.
    fn begin_cast(&mut self, what: What, ask: Ask, key: Option<String>) {
        let (Some(out), Some(size)) = (self.share.out.clone(), self.shared_size(what)) else { return };
        let made = self.new_cast(what, size, out);
        match made {
            Ok(cast) => {
                info!("sharing {what:?} with {:?}", ask.app);
                let grant = (ask.keep || key.is_some()).then(|| self.grant(what, &ask.app, key)).flatten();
                self.share.casts.push(Casting { app: name_of(&ask.app), asker: ask.app, session: ask.session, what, cursor: ask.wish.cursor, cast, answer: Some((ask.answer, grant)) });
            }
            Err(err) => self.say("Screen sharing doesn't work", &format!("PipeWire: {err}")),
        }
    }

    fn new_cast(&mut self, what: What, size: Size<i32, Physical>, out: Sender<cast::Event>) -> Result<Cast, Box<dyn std::error::Error>> {
        if self.share.pipewire.is_none() {
            self.share.pipewire = Some(PipeWire::connect(&self.handle, out.clone())?);
        }
        let refresh = self.output.as_ref().and_then(|o| o.current_mode()).map_or(60_000, |m| m.refresh);
        self.share.last += 1;
        let gpu = self.cast_gpu();
        info!("{what:?} goes out {}", if gpu.is_some() { "straight from the graphics card" } else { "as copies" });
        Cast::new(self.share.pipewire.as_ref().unwrap(), self.share.last, size, refresh, gpu, out)
    }

    fn cast_gpu(&mut self) -> Option<Gpu> {
        let card = self.backend.card()?;
        let modifiers: Vec<Modifier> = self.backend.renderer()?.egl_context().dmabuf_render_formats().iter()
            .filter(|f| f.code == Fourcc::Xrgb8888 && f.modifier != Modifier::Invalid).map(|f| f.modifier).collect();
        let device = GbmDevice::new(card).ok()?;
        (!modifiers.is_empty()).then(|| Gpu { allocator: GbmAllocator::new(device, GbmBufferFlags::RENDERING), modifiers })
    }

    fn cast_event(&mut self, event: cast::Event) {
        match event {
            cast::Event::Ready(id, node) => {
                if let Some(c) = self.share.casts.iter_mut().find(|c| c.cast.id == id)
                    && let Some((answer, grant)) = c.answer.take()
                {
                    let kind = if c.what == What::Screen { SCREEN } else { WINDOW };
                    let what = c.what;
                    if let Some(size) = self.shared_size(what) {
                        let key = grant.map(|grant| self.keep_grant(grant, what));
                        answer.send(Given { node, kind, size, key });
                    }
                }
            }
            cast::Event::Watched => if !std::mem::replace(&mut self.share.beat, true) {
                // whoever wasn't ready for the first picture would see nothing until something moves
                let beat = Duration::from_secs(1);
                let _ = self.handle.insert_source(Timer::from_duration(beat), move |_, _, state| {
                    state.share.casts.iter_mut().for_each(|c| c.cast.again());
                    state.share.beat = state.share.casts.iter().any(|c| c.cast.watched());
                    if !state.share.beat {
                        return TimeoutAction::Drop;
                    }
                    state.queue_redraw();
                    TimeoutAction::ToDuration(beat)
                });
            },
            cast::Event::Ended(id) => self.end_casts(|c| c.cast.id == id, true),
            cast::Event::Lost => {
                self.end_casts(|_| true, true);
                if let Some(pipewire) = self.share.pipewire.take() {
                    pipewire.close(&self.handle);
                }
            }
        }
        self.queue_redraw();
    }

    /// Who sees what, and the number of it.
    pub fn shared(&self) -> Vec<(String, What, u64)> {
        self.share.casts.iter().map(|c| (c.app.clone(), c.what, c.cast.id)).collect()
    }

    fn keep_grant(&mut self, grant: Grant, what: What) -> String {
        let (key, mut all) = (grant.key.clone(), grants());
        all.retain(|g| g.key != key);
        all.push(grant);
        save_grants(&all);
        if let What::Window(id) = what {
            self.share.known.insert(key.clone(), id);
        }
        key
    }

    /// The user has had enough of it. The app has to ask again, also for anything else it was allowed to have.
    pub fn stop_sharing(&mut self, which: Option<u64>) {
        info!("the user stops sharing");
        let (mut left, stopped) = (grants(), |c: &Casting| which.is_none_or(|id| c.cast.id == id));
        let all = left.len();
        left.retain(|g| !self.share.casts.iter().any(|c| stopped(c) && flat(&c.asker) == g.asker));
        if left.len() < all {
            save_grants(&left);
        }
        self.end_casts(stopped, true);
    }

    /// Ends what is over: windows that are closed. Runs every loop.
    pub fn tidy_casts(&mut self) {
        let gone = |c: &Casting| matches!(c.what, What::Window(id) if self.wm.get(id).is_none());
        if self.share.casts.iter().any(gone) {
            let here: Vec<u64> = self.wm.wins.iter().map(|w| w.id).collect();
            self.end_casts(|c| matches!(c.what, What::Window(id) if !here.contains(&id)), true);
        }
    }

    fn end_casts(&mut self, which: impl Fn(&Casting) -> bool, tell: bool) {
        let ended: Vec<Casting> = self.share.casts.extract_if(.., |c| which(c)).collect();
        if ended.is_empty() {
            return;
        }
        self.queue_redraw();
        if let Some(bus) = self.share.bus.clone().filter(|_| tell) {
            let sessions: Vec<String> = ended.into_iter().map(|c| c.session).collect();
            std::thread::spawn(move || for session in sessions {
                let told = zbus::block_on(async {
                    bus.emit_signal(None::<zbus::names::BusName<'_>>, session.as_str(), "org.freedesktop.impl.portal.Session", "Closed", &()).await?;
                    bus.object_server().remove::<Session, _>(session.as_str()).await
                });
                if let Err(err) = told {
                    warn!("could not say that sharing is over: {err}");
                }
            });
        }
    }

    /// Gives everyone who looks a new picture. `screen` is what the screen shows, after `pointer` pieces of the pointer.
    pub fn send_casts(&mut self, renderer: &mut GlesRenderer, screen: &[Final], pointer: usize) {
        if !self.share.casts.iter().any(|c| c.cast.watched()) {
            return;
        }
        let now = self.time();
        let mut casts = std::mem::take(&mut self.share.casts);
        let mut wait: Option<Duration> = None;
        for c in &mut casts {
            if let Some(size) = self.shared_size(c.what) {
                c.cast.resize(size);
            }
            let too_early = match c.what {
                What::Screen => c.cast.send(renderer, &self.handle, if c.cursor { screen } else { &screen[pointer.min(screen.len())..] }, now),
                // its picture stays as it was while the screen is locked
                What::Window(_) if self.lock.on => None,
                What::Window(id) => {
                    let elements = zoomed(self.window_elements(renderer, id, c.cursor), self.zoom());
                    c.cast.send(renderer, &self.handle, &elements, now)
                }
            };
            wait = [wait, too_early].into_iter().flatten().min();
        }
        self.share.casts = casts;
        if let Some(wait) = wait && !std::mem::replace(&mut self.share.soon, true) {
            let _ = self.handle.insert_source(Timer::from_duration(wait), |_, _, state| {
                state.share.soon = false;
                state.queue_redraw();
                TimeoutAction::Drop
            });
        }
    }

    /// A window by itself, with its menus, front to back.
    fn window_elements(&mut self, renderer: &mut GlesRenderer, id: u64, cursor: bool) -> Vec<Elem> {
        let mut out = Vec::new();
        let Some(win) = self.wm.get(id) else { return out };
        let Some(surface) = win.window.wl_surface().map(|s| s.into_owned()) else { return out };
        let (geo, origin) = (win.window.geometry(), win.content(self.output_size()).loc);
        let hovered = self.pointer.current_focus().is_some_and(|s| crate::handlers::root_of(&s) == surface);
        if cursor && hovered && !matches!(self.cursor_status, CursorImageStatus::Hidden) {
            let at = self.pointer.current_location() - origin.to_f64();
            self.cursor_elements(renderer, at, &mut out);
        }
        for (popup, at) in PopupManager::popups_for_surface(&surface) {
            out.extend(tree(renderer, popup.wl_surface(), (at - popup.geometry().loc).to_physical(1), smithay::backend::renderer::element::Kind::Unspecified));
        }
        let at: Point<i32, Physical> = (-geo.loc.x, -geo.loc.y).into();
        out.extend(tree(renderer, &surface, at, smithay::backend::renderer::element::Kind::Unspecified));
        out
    }
}

/// An app's question, while its answer is being chosen.
pub struct AskToken(Ask);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn answers_arrive_or_end() {
        let (answer, wait) = Answer::new();
        std::thread::spawn(move || { std::thread::sleep(Duration::from_millis(20)); answer.send(7) });
        assert_eq!(zbus::block_on(wait), Some(7));
        let (answer, wait) = Answer::<u8>::new();
        std::thread::spawn(move || drop(answer));
        assert_eq!(zbus::block_on(wait), None);
    }

    #[test]
    fn grants_are_written_and_read() {
        let window = |title: &str| Some(("firefox".to_string(), title.to_string()));
        let all = vec![
            Grant { key: "a1".into(), asker: String::new(), window: None },
            Grant { key: "b2".into(), asker: "com.obsproject.Studio".into(), window: window(&flat("two\twords\nand more")) },
            Grant { key: "c3".into(), asker: String::new(), window: window("") },
        ];
        assert_eq!(read_grants(&write_grants(&all)), all);
        assert_eq!(read_grants("nonsense\n\na\tb\tc\td\te\n"), []);
        let many: Vec<Grant> = (0..60).map(|n| Grant { key: n.to_string(), ..all[0].clone() }).collect();
        assert_eq!(read_grants(&write_grants(&many)), many[10..]);
    }

    #[test]
    fn links_to_files() {
        assert_eq!(uri("/home/a b/雪.png"), "file:///home/a%20b/%E9%9B%AA.png");
    }
}
