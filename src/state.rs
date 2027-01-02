//! Everything the WM knows, and how it is set up.

use std::{collections::{HashMap, HashSet, VecDeque}, fs::File, os::unix::process::CommandExt, path::PathBuf, process::Command, sync::{Arc, OnceLock}, thread::JoinHandle, time::Duration};

use smithay::{
    backend::input::Keycode,
    desktop::{PopupManager, Space, Window},
    input::{
        Seat, SeatState,
        keyboard::{KeyboardHandle, XkbConfig},
        pointer::{CursorImageStatus, PointerHandle},
    },
    output::Output,
    reexports::{
        calloop::{Interest, LoopHandle, Mode, RegistrationToken, PostAction, generic::Generic},
        wayland_protocols_misc::server_decoration::server::org_kde_kwin_server_decoration_manager::Mode as KdeMode,
        wayland_server::{
            Client, Display, DisplayHandle, ListeningSocket,
            backend::{ClientData, ClientId, DisconnectReason},
            protocol::{wl_data_source::WlDataSource, wl_surface::WlSurface},
        },
    },
    utils::{Clock, Logical, Monotonic, Point, Size},
    wayland::{
        compositor::{CompositorClientState, CompositorState},
        cursor_shape::CursorShapeManagerState,
        dmabuf::{DmabufGlobal, DmabufState},
        drm_syncobj::DrmSyncobjState,
        fractional_scale::FractionalScaleManagerState,
        input_method::InputMethodManagerState,
        output::OutputManagerState,
        pointer_constraints::PointerConstraintsState,
        pointer_gestures::PointerGesturesState,
        presentation::PresentationState,
        relative_pointer::RelativePointerManagerState,
        security_context::SecurityContextState,
        selection::{
            data_device::DataDeviceState, primary_selection::PrimarySelectionState, wlr_data_control::DataControlState,
        },
        idle_inhibit::IdleInhibitManagerState,
        idle_notify::IdleNotifierState,
        shell::{
            kde::decoration::KdeDecorationState,
            wlr_layer::WlrLayerShellState,
            xdg::{XdgShellState, decoration::XdgDecorationState, dialog::XdgDialogState},
        },
        session_lock::SessionLockManagerState,
        shm::ShmState,
        single_pixel_buffer::SinglePixelBufferState,
        text_input::TextInputManagerState,
        viewporter::ViewporterState,
        virtual_keyboard::VirtualKeyboardManagerState,
        xdg_activation::XdgActivationState,
        xdg_foreign::XdgForeignState,
        xwayland_keyboard_grab::XWaylandKeyboardGrabState,
        xwayland_shell::XWaylandShellState,
    },
};
use tracing::{error, info, warn};

use crate::{
    xwayland::X11,
    backend::Backend, blue::{Blue, Question}, bus::Lines, drops::Opened, ime::Methods, net::Net, notes::Past, players::Player, tray::Tray, config::Config, cursor::Cursor, display::Light, input::{Action, Drag, Hit}, modules::Module, news::News, lock::Lock,
    motion::{Fx, Ghost}, render::Redraw, screencopy, shell::Wm, stats::Poke, text::Fonts, ui::Ui,
    session::Session,
    share::Share,
};

#[derive(Debug, Default)]
pub struct ClientState {
    pub compositor: CompositorClientState,
    /// it runs in a sandbox, such as Flatpak's
    pub boxed: bool,
    /// and the user trusts it anyway
    pub trusted: bool,
}

/// Whether it may have what reaches beyond its own windows: pictures of the screen, the clipboard at any time,
/// typing for the user, the lock, and lying on top of everything.
fn free(client: &Client) -> bool {
    client.get_data::<ClientState>().is_none_or(|c| !c.boxed || c.trusted)
}

impl ClientData for ClientState {
    fn initialized(&self, _: ClientId) {}
    fn disconnected(&self, _: ClientId, _: DisconnectReason) {
        crate::clips::LEFT.store(true, std::sync::atomic::Ordering::Relaxed);
    }
}

/// Protocol bookkeeping that is only ever handed back to Smithay.
pub struct Protocols {
    pub compositor: CompositorState,
    pub shm: ShmState,
    pub xdg_shell: XdgShellState,
    pub _dialog: XdgDialogState,
    pub layer_shell: WlrLayerShellState,
    pub data_device: DataDeviceState,
    pub primary_selection: PrimarySelectionState,
    pub data_control: DataControlState,
    pub activation: XdgActivationState,
    pub foreign: XdgForeignState,
    pub kde_decoration: KdeDecorationState,
    pub dmabuf: DmabufState,
    pub dmabuf_global: Option<DmabufGlobal>,
    pub syncobj: Option<DrmSyncobjState>,
    pub lock: SessionLockManagerState,
    pub xwayland_shell: XWaylandShellState,
    pub idle: IdleNotifierState<Rune>,
    /// kept alive, never read
    _rest: (
        OutputManagerState, ViewporterState, XdgDecorationState, PresentationState, FractionalScaleManagerState,
        SinglePixelBufferState, CursorShapeManagerState,
    ),
}

pub struct Rune {
    pub handle: LoopHandle<'static, Rune>,
    pub running: bool,
    pub dh: DisplayHandle,
    pub socket: String,
    /// where apps come in; its files go when it is taken out of the loop
    pub door: RegistrationToken,
    /// tells when somebody writes the settings
    pub watch: Option<std::fs::File>,
    pub clock: Clock<Monotonic>,
    pub config: Config,
    /// what is wrong with the settings file
    pub config_wrong: Vec<String>,
    pub reload_soon: bool,

    pub backend: Backend,
    pub redraw: Redraw,
    /// The one monitor in use; none while it is unplugged.
    pub output: Option<Output>,

    pub proto: Protocols,
    pub seat_state: SeatState<Rune>,
    pub seat: Seat<Rune>,
    pub pointer: PointerHandle<Rune>,
    pub keyboard: KeyboardHandle<Rune>,
    pub popups: PopupManager,

    pub space: Space<Window>,
    pub wm: Wm,
    pub ui: Ui,
    pub fonts: Fonts,
    /// made once there is something to draw with
    pub fx: Option<Fx>,
    pub ghosts: Vec<Ghost>,
    /// something moved in the last frame, so another one has to follow
    pub moving: bool,

    pub cursor: Cursor,
    pub cursor_status: CursorImageStatus,
    pub dnd_icon: Option<(WlSurface, Point<i32, Logical>)>,
    /// what an app is dragging, if others may have it
    pub dnd_source: Option<WlDataSource>,
    /// a part of the bar that something dragged rests on
    pub spring: Option<crate::bar::BarPart>,
    pub sprung: Duration,
    /// Keys and buttons whose press the WM took, so their release is taken too.
    pub held_keys: HashSet<Keycode>,
    pub held_buttons: HashSet<u32>,
    /// the button that has to be let go to end the drag
    pub drag_button: u32,
    /// what keys do when they are let go
    pub on_release: HashMap<Keycode, Action>,
    /// a key like Super that is down, and nothing else has been pressed since
    pub tap: Option<Keycode>,
    /// the shortcuts of this mode count, not the usual ones
    pub mode: String,
    /// a window for this pocket has been asked for: the program that should open it, and since when
    pub pocket: Option<(String, i32, Duration)>,
    /// when the last sound was played
    pub chimed: Option<Duration>,
    /// of the settings, when they were closed
    pub last_page: usize,
    pub news: News,
    pub drag: Option<Drag>,
    /// what the pointer was last seen on
    pub hover: Hit,
    /// the next picture of an animated cursor is on its way, or the next bit of snow
    pub timers: [bool; 7],
    /// a key being held down for one of our own menus or actions
    pub repeat: Option<(Keycode, RegistrationToken)>,
    pub poke_stats: Option<Poke>,
    pub clips: crate::clips::Clips,
    pub places: crate::places::Places,
    pub lens: crate::lens::Lens,
    /// to the services behind parts of the bar
    pub lines: Lines,
    pub tray: Tray,
    pub net: Net,
    pub blue: Blue,
    /// something a Bluetooth device waits for
    pub question: Option<Question>,
    pub player: Option<Player>,
    pub methods: Methods,
    pub scribe: crate::scribe::Scribe,
    /// notifications that went by, the newest last
    pub past: VecDeque<Past>,
    /// what is open in a menu of the bar
    pub opened: Opened,

    pub lock: Lock,
    /// looks after the console we were started from, since it was locked for the first time
    pub sentry: Option<std::process::ChildStdin>,
    /// programs that need a password
    pub asks: crate::asks::Asks,
    /// windows that want something, and those that don't answer
    pub calls: crate::calls::Calls,
    pub logind: Option<crate::logind::Logind>,
    /// only in the login screen
    pub login: Option<crate::login::Login>,
    /// A wallpaper is on the monitor already: from the login screen, or from the desktop before it.
    pub seamless: bool,
    /// How long the picture of whoever was here before may stay on the monitor while our wallpaper is being made.
    pub patience: Duration,
    /// when the frame left that the monitor hasn't shown yet, and whether somebody looks after it
    pub sent: Option<Duration>,
    pub expects: bool,
    /// how many were drawn so far
    pub frames: u64,
    /// when the graphics were started again
    pub renewed: Duration,
    /// Everything in front of the wallpaper is on its way in, or out for good.
    pub curtain: Option<(crate::motion::Run, bool)>,
    pub profiles: crate::profiles::Profiles,
    pub x11: X11,
    /// windows that keep the screen on, such as a film
    pub awake: Vec<WlSurface>,
    /// the user wants that, whatever runs
    pub stay_awake: bool,
    /// the hours of the night light, while it is switched off by hand
    pub night_was: Option<String>,
    /// somebody has opened the control center, so what it shows is kept up to date
    pub control_used: bool,
    pub copies: Vec<screencopy::Waiting>,
    /// the session bus, once connected
    pub bus: Option<zbus::Connection>,
    pub telling: Option<JoinHandle<()>>,
    pub note_stamp: u64,
    pub session: Session,
    /// our own message bus, if we have one
    pub bus_address: Option<String>,
    /// where xdg-desktop-portal reads about us
    pub portals: Option<PathBuf>,
    pub share: Share,
    /// how many of the last frame's pieces are the pointer
    pub pointer_parts: usize,
    /// the last click on a title, to notice the second one
    pub title_click: Option<(u64, Duration)>,
    /// the last click on a menu: when, where, and which one in a row
    pub text_click: Option<(Duration, i32, i32, u32)>,
    /// parts of a notch that the wheel has turned, in 120ths
    pub turned: i32,
    pub light: Light,
    /// nobody is there, and the monitor is off
    pub dark: bool,
    pub last_touch: Duration,
    /// the lock was already called because of that
    pub left_alone: bool,
    /// it went to sleep because nobody was there
    pub slept: bool,
    /// how bright the lamp of the screen was told to be
    pub lamp: Option<i32>,
    /// the cursor is hidden, because the mouse hasn't moved since then
    pub cursor_away: bool,
    pub last_move: Duration,
    pub desk: crate::desk::Desk,
    pub dock: crate::dock::Dock,
    /// the user's own widgets
    pub widgets: Vec<crate::modules::Module>,
    /// asks for the weather, if there is one
    pub weather: Vec<crate::modules::Module>,
    /// the pointer is in a corner that does something
    pub corner: bool,
    /// fingers that move over a touchpad
    pub swipe: Option<crate::swipe::Swipe>,
    /// when the wallpaper last changed by itself
    pub paper_since: Duration,
    /// the user's own parts of the bar
    pub modules: Vec<Module>,
    /// settings that are being tried out, and what they were
    pub trial: Option<Vec<(&'static str, String)>>,
}

/// How many files a program may have open, as it was when we started.
static FILES: OnceLock<libc::rlimit> = OnceLock::new();

/// Every window costs a few, and the usual 1024 run out. Apps get the old limit back: some break with a high one.
pub fn raise_file_limit() {
    let mut limit = libc::rlimit { rlim_cur: 0, rlim_max: 0 };
    // SAFETY: both calls only use the struct they are given
    unsafe {
        if libc::getrlimit(libc::RLIMIT_NOFILE, &mut limit) == 0 {
            let _ = FILES.set(limit);
            limit.rlim_cur = limit.rlim_max;
            libc::setrlimit(libc::RLIMIT_NOFILE, &limit);
        }
    }
}

/// The program in a shell command, for the log. The rest may be a password or an address, and people send their logs around.
pub fn program(command: &str) -> &str {
    let first = command.split_whitespace().next().unwrap_or_default();
    if first.contains('=') {
        return "a program with variables of its own";
    }
    first.rsplit('/').next().unwrap_or_default().trim_matches(|c: char| !c.is_alphanumeric())
}

impl Rune {
    pub fn new(
        handle: LoopHandle<'static, Rune>,
        display: Display<Rune>,
        backend: Backend,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let dh = display.handle();
        // an app that hangs for a while mustn't be thrown out because the mouse moved over it: its messages wait here
        dh.set_default_max_buffer_size(8 << 20);
        let clock = Clock::new();
        let patience = if crate::login::handed_over() { Duration::from(clock.now()) + Duration::from_secs(2) } else { Duration::ZERO };
        let last_touch = clock.now().into();
        let (config, config_wrong) = Config::first();
        let mut fonts = Fonts::load(&config.look.font)?;
        fonts.wear(&config.look);

        let listener = ListeningSocket::bind_auto("wayland", 1..33)?;
        let socket = listener.socket_name().ok_or("the socket has no name")?.to_string_lossy().into_owned();
        let mut spare = File::open("/dev/null").ok();
        let door = handle.insert_source(Generic::new(listener, Interest::READ, Mode::Level), move |_, listener, state: &mut Rune| {
            loop {
                match listener.accept() {
                    Ok(Some(stream)) => if let Err(err) = state.dh.insert_client(stream, Arc::new(ClientState::default())) {
                        warn!("could not add a client: {err}");
                    },
                    Ok(None) => break,
                    Err(err) => {
                        // too many files are open: with the spare one, whoever waits is let in and sent away, or it would wait forever
                        if spare.take().is_some() {
                            warn!("could not let an app in: {err}");
                            drop(listener.accept());
                        }
                        spare = File::open("/dev/null").ok();
                        break;
                    }
                }
            }
            Ok(PostAction::Continue)
        })?;
        handle.insert_source(Generic::new(display, Interest::READ, Mode::Level), |_, display, state| {
            // SAFETY: the display is never dropped while the loop runs
            if let Err(err) = unsafe { display.get_mut() }.dispatch_clients(state) {
                error!("dispatching clients failed: {err}");
            }
            Ok(PostAction::Continue)
        })?;
        info!("listening on {socket}");

        let mut seat_state = SeatState::new();
        let mut seat = seat_state.new_wl_seat(&dh, backend.seat_name());
        let pointer = seat.add_pointer();
        let (delay, rate) = (config.repeat_delay, config.repeat_rate);
        let keyboard = match seat.add_keyboard(config.xkb(), delay, rate) {
            Ok(keyboard) => keyboard,
            Err(err) => {
                warn!("keyboard layout {:?} {:?} doesn't work ({err}), using the default", config.keyboard, config.keyboard_options);
                seat.add_keyboard(XkbConfig::default(), delay, rate)?
            }
        };

        let primary_selection = PrimarySelectionState::new::<Self>(&dh);
        let data_control = DataControlState::new::<Self, _>(&dh, Some(&primary_selection), free);
        // globals without any state to keep
        TextInputManagerState::new::<Self>(&dh);
        InputMethodManagerState::new::<Self, _>(&dh, free);
        VirtualKeyboardManagerState::new::<Self, _>(&dh, free);
        // whoever came out of a sandbox can't say that others did
        SecurityContextState::new::<Self, _>(&dh, |client| client.get_data::<ClientState>().is_none_or(|c| !c.boxed));
        RelativePointerManagerState::new::<Self>(&dh);
        PointerConstraintsState::new::<Self>(&dh);
        PointerGesturesState::new::<Self>(&dh);
        crate::screencopy::offer(&dh, free);
        IdleInhibitManagerState::new::<Self>(&dh);
        XWaylandKeyboardGrabState::new::<Self>(&dh);

        let proto = Protocols {
            compositor: CompositorState::new::<Self>(&dh),
            shm: ShmState::new::<Self>(&dh, vec![]),
            xdg_shell: XdgShellState::new::<Self>(&dh),
            _dialog: XdgDialogState::new::<Self>(&dh),
            layer_shell: WlrLayerShellState::new_with_filter::<Self, _>(&dh, free),
            data_device: DataDeviceState::new::<Self>(&dh),
            primary_selection,
            data_control,
            activation: XdgActivationState::new::<Self>(&dh),
            foreign: XdgForeignState::new::<Self>(&dh),
            kde_decoration: KdeDecorationState::new::<Self>(&dh, KdeMode::Server),
            dmabuf: DmabufState::new(),
            dmabuf_global: None,
            syncobj: None,
            lock: SessionLockManagerState::new::<Self, _>(&dh, free),
            xwayland_shell: XWaylandShellState::new::<Self>(&dh),
            idle: IdleNotifierState::new(&dh, handle.clone()),
            _rest: (
                OutputManagerState::new_with_xdg_output::<Self>(&dh),
                ViewporterState::new::<Self>(&dh),
                XdgDecorationState::new::<Self>(&dh),
                PresentationState::new::<Self>(&dh, clock.id() as u32),
                FractionalScaleManagerState::new::<Self>(&dh),
                SinglePixelBufferState::new::<Self>(&dh),
                CursorShapeManagerState::new::<Self>(&dh),
            ),
        };

        Ok(Self {
            cursor: Cursor::load(&config.cursor, config.cursor_pixels()),
            handle,
            running: true,
            dh,
            socket,
            door,
            watch: None,
            clock,
            config,
            config_wrong,
            reload_soon: false,
            backend,
            redraw: Redraw::Idle,
            output: None,
            proto,
            seat_state,
            seat,
            pointer,
            keyboard,
            popups: PopupManager::default(),
            space: Space::default(),
            wm: Wm::default(),
            ui: Ui::default(),
            fonts,
            fx: None,
            ghosts: Vec::new(),
            moving: false,
            cursor_status: CursorImageStatus::default_named(),
            dnd_icon: None, dnd_source: None, spring: None, sprung: Duration::ZERO,
            held_keys: HashSet::new(),
            held_buttons: HashSet::new(),
            drag_button: 0,
            on_release: HashMap::new(),
            tap: None,
            mode: String::new(),
            pocket: None,
            chimed: None,
            last_page: 0,
            news: News::default(),
            drag: None,
            hover: Hit::Nothing,
            timers: [false; 7],
            desk: Default::default(),
            dock: Default::default(),
            widgets: Vec::new(),
            weather: Vec::new(),
            corner: false,
            swipe: None,
            paper_since: Duration::ZERO,
            repeat: None,
            poke_stats: None,
            clips: Default::default(),
            places: crate::places::Places::load(),
            lens: Default::default(),
            lines: Lines::default(),
            tray: Tray::default(),
            net: Net::default(),
            blue: Blue::default(),
            question: None,
            player: None,
            methods: Methods::default(),
            scribe: Default::default(),
            past: VecDeque::new(),
            opened: Opened::default(),
            lock: Lock::default(),
            sentry: None,
            asks: Default::default(),
            calls: Default::default(),
            logind: None,
            login: None,
            seamless: crate::login::handed_over(),
            patience,
            sent: None, frames: 0,
            expects: false,
            renewed: Duration::ZERO,
            curtain: None,
            profiles: Default::default(),
            x11: X11::default(),
            awake: Vec::new(),
            stay_awake: false,
            night_was: None,
            control_used: false,
            copies: Vec::new(),
            bus: None,
            telling: None,
            note_stamp: 0,
            session: Session::Guest,
            bus_address: None,
            portals: None,
            share: Share::default(),
            pointer_parts: 0,
            title_click: None,
            text_click: None,
            turned: 0,
            light: Light::default(),
            dark: false,
            last_touch,
            left_alone: false,
            slept: false,
            lamp: None,
            cursor_away: false,
            last_move: last_touch,
            modules: Vec::new(),
            trial: None,
        })
    }

    pub fn time(&self) -> Duration {
        self.clock.now().into()
    }

    /// Reads the settings again and changes whatever is different.
    pub fn reload(&mut self) {
        let Some((mut config, wrong)) = Config::again() else { return };
        config.look.stamp = self.config.look.stamp;
        if wrong != self.config_wrong {
            self.config_wrong = wrong;
            self.show_wrong();
        }
        if config == self.config {
            return;
        }
        info!("new settings");
        if self.ui.dressing || (&config.look.theme_name, config.dawn()) != (&self.config.look.theme_name, self.config.dawn()) {
            self.shed();
        }
        self.news.settings += 1;
        if let Some(Err(err)) = self.watch.as_ref().map(|watch| config.watch_files(watch)) {
            warn!("changes to some of the settings need a restart: {err}");
        }
        let monitor = |c: &Config| (c.screen.resolution, c.screen.refresh, c.screen.scale, c.screen.rotate);
        let old = std::mem::replace(&mut self.config, config);
        self.clips.at_most(self.config.look.lists.clips as usize);
        if self.config.look.gate.sleep != old.look.gate.sleep {
            self.hold_sleep();
        }
        if self.config.look.ask.by != old.look.ask.by {
            self.start_asking();
        }
        let new = &mut self.config;
        // the dock is painted with its own settings, too
        if new.look != old.look || new.dock != old.dock {
            new.look.stamp += 1;
        }
        if new.look.font != old.look.font {
            match Fonts::load(&new.look.font) {
                // the letters of the moving pictures come from there too
                Ok(fonts) => (self.fonts, self.fx) = (fonts, None),
                Err(err) => warn!("font: {err}"),
            }
        }
        self.fonts.wear(&new.look);
        if (&new.look.letters, &new.look.effect_code, &new.look.screen_code) != (&old.look.letters, &old.look.effect_code, &old.look.screen_code) {
            self.fx = None;
        }
        if self.config.look.own != old.look.own {
            self.start_modules();
            self.start_lines();
        }
        if self.config.look != old.look {
            self.paint_tray();
        }
        self.size_notes();
        self.save_power();
        if (self.config.plan.kind, &self.config.plans) != (old.plan.kind, &old.plans) {
            self.wm.tilings = Default::default();
        }
        if self.config.mouse != old.mouse {
            self.backend.set_mouse(&self.config.mouse);
        }
        if !self.config.binds.has_mode(&self.mode) {
            self.mode.clear();
        }
        let new = &self.config;
        if (&new.cursor, new.cursor_pixels()) != (&old.cursor, old.cursor_pixels()) {
            self.cursor = Cursor::load(&new.cursor, new.cursor_pixels());
            self.dress_x11();
        }
        if (&self.config.keyboard, &self.config.keyboard_options) != (&old.keyboard, &old.keyboard_options) {
            let (keyboard, config) = (self.keyboard.clone(), self.config.clone());
            let numbers = keyboard.modifier_state().num_lock;
            if let Err(err) = keyboard.set_xkb_config(self, config.xkb()) {
                self.say("This keyboard doesn't work", &format!("{} {}: {err}", config.keyboard, config.keyboard_options));
            }
            // a new keymap starts without it
            self.lock_numbers(numbers);
            self.show_language();
        }
        if self.config.numlock != old.numlock {
            self.lock_numbers(self.config.numlock);
        }
        if (self.config.repeat_delay, self.config.repeat_rate) != (old.repeat_delay, old.repeat_rate) {
            self.keyboard.change_repeat_info(self.config.repeat_rate, self.config.repeat_delay);
        }
        if monitor(&self.config) != monitor(&old) {
            self.apply_screen();
            self.tell_scale();
        }
        if self.config.widgets.own != old.widgets.own {
            self.start_widgets();
        }
        let sky = |c: &Config| (crate::widgets::is_on(&c.widgets, crate::widgets::Which::Weather), c.widgets.weather_place.clone(), c.widgets.weather_units);
        if sky(&self.config) != sky(&old) {
            self.start_weather();
        }
        // nearly everything there has a say in how it looks
        self.start_desk();
        let room = self.menu_room();
        for menu in self.ui.menu.iter_mut().chain(&mut self.ui.parked) {
            menu.refresh(&self.config, room);
        }
        self.load_paper();
        self.refit();
        if self.config.window_mode != old.window_mode {
            self.change_mode();
        }
        if self.config.chimes != old.chimes {
            self.try_chimes(&old.chimes);
        }
        if (self.config.look.ime_shows, &self.config.look.ime_names) != (old.look.ime_shows, &old.look.ime_names) {
            self.ui.signs.ime = self.methods.sign(&self.config.look);
        }
        if self.config.pockets != old.pockets {
            self.place_pockets();
        }
        self.arrange();
        self.pointer_moved();
        self.queue_redraw();
    }

    pub fn show_wrong(&mut self) {
        const WRONG: &str = "Something in the settings is wrong";
        if !self.config_wrong.is_empty() {
            let text = self.config_wrong.join("\n");
            warn!("settings: {text}");
            self.say(WRONG, &text);
        } else if let Some(id) = self.ui.notes.iter().find(|n| n.says().starts_with(&format!("RuneWM|{WRONG}"))).map(|n| n.id()) {
            // it has been put right
            self.drop_note(id, crate::notes::Gone::Dismissed);
        }
    }

    pub fn output_size(&self) -> Size<i32, Logical> {
        self.output.as_ref().and_then(|o| self.space.output_geometry(o)).map_or((1920, 1080).into(), |g| g.size)
    }

    /// A program that will find this desktop, ready to be started.
    pub fn command(&self, program: &str) -> Command {
        let mut cmd = Command::new(program);
        cmd.env("WAYLAND_DISPLAY", &self.socket)
            .env("XDG_SESSION_TYPE", "wayland")
            .env("XDG_CURRENT_DESKTOP", "RuneWM")
            .env("XCURSOR_THEME", &self.config.cursor)
            .env("XCURSOR_SIZE", self.config.cursor_size.to_string())
            .envs(self.config.env.iter().map(|(k, v)| (k, v)))
            .env_remove("HYPRLAND_INSTANCE_SIGNATURE")
            .stdin(std::process::Stdio::null())
            .process_group(0);
        if let Some(address) = &self.bus_address {
            cmd.env("DBUS_SESSION_BUS_ADDRESS", address);
        }
        if let Some(dir) = &self.portals {
            cmd.env("XDG_DESKTOP_PORTAL_DIR", dir);
        }
        match self.x11.display {
            Some(n) => cmd.env("DISPLAY", format!(":{n}")),
            None => cmd.env_remove("DISPLAY"),
        };
        // when memory runs out the kernel ends apps, and not the desktop with everything on it
        // SAFETY: open, write and close may be called between fork and exec
        unsafe {
            cmd.pre_exec(|| {
                let file = libc::open(c"/proc/self/oom_score_adj".as_ptr(), libc::O_WRONLY | libc::O_CLOEXEC);
                if file >= 0 {
                    libc::write(file, b"500".as_ptr().cast(), 3);
                    libc::close(file);
                }
                Ok(())
            })
        };
        if let Some(limit) = FILES.get() {
            // SAFETY: setrlimit may be called between fork and exec
            unsafe { cmd.pre_exec(move || { libc::setrlimit(libc::RLIMIT_NOFILE, limit); Ok(()) }) };
        }
        cmd
    }

    /// Runs a shell command as a program of its own, not tied to the WM's life.
    pub fn spawn(&self, command: &str) {
        self.start(command, &[]);
    }

    /// Starts a command with some variables of its own. Tells its number.
    pub fn start(&self, command: &str, vars: &[(&str, String)]) -> Option<i32> {
        info!("starting {}", program(command));
        match self.command("sh").args(["-c", command]).envs(vars.iter().map(|(k, v)| (k, v))).spawn() {
            Ok(mut child) => {
                let id = child.id() as i32;
                // someone has to collect the exit status, or it stays around as a zombie
                std::thread::spawn(move || child.wait());
                Some(id)
            }
            Err(err) => { error!("could not start {}: {err}", program(command)); None }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::program;

    #[test]
    fn only_the_program_gets_into_the_log() {
        for (command, name) in [
            ("kitty", "kitty"), ("\"/home/me/.local/bin/g502\" --watch", "g502"), ("curl -u me:secret https://a.b/?token=secret", "curl"),
            ("systemctl --user start a; echo secret", "systemctl"), ("(sleep 1; secret)", "sleep"), ("", ""), ("  '/opt/my app/run' secret", "my"),
            ("KEY=\"a secret\" program", "a program with variables of its own"),
        ] {
            assert_eq!(program(command), name);
            assert!(!program(command).contains("secret"));
        }
    }
}
