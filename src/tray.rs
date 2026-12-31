//! The icons programs put in the bar (StatusNotifierItem), and their menus (DBusMenu).

use std::{
    hash::{DefaultHasher, Hash, Hasher},
    path::{Path, PathBuf},
    rc::Rc,
    sync::{Arc, Mutex, atomic::{AtomicI32, Ordering::Relaxed}},
};

use zbus::{Connection, OwnedObjectPath, OwnedVariant, Variant, message::Header, names::WellKnownName, object_server::SignalEmitter};

use crate::{
    bus::{Line, Place, Props, call, get, is_there, listen, props},
    canvas::{Canvas, zoom},
    drops::Act,
    menu::{Form, Item},
    state::Rune,
    ui::BarPart,
};

const WATCHER: &str = "org.kde.StatusNotifierWatcher";
const WATCHES: &str = "/StatusNotifierWatcher";
const ITEM: &str = "org.kde.StatusNotifierItem";
const MENU: &str = "com.canonical.dbusmenu";

/// real pixels of an icon
static SIZE: AtomicI32 = AtomicI32::new(18);
/// the menu that is open: whose it is, and which part of it
static OPEN: Mutex<Option<(u32, i32)>> = Mutex::new(None);
/// has nothing to show for a click, so it gets its menu
static MUTE: Mutex<Option<u32>> = Mutex::new(None);

/// Keeps the list for everybody on this bus.
struct Watcher(Arc<Mutex<Vec<String>>>);

#[zbus::interface(name = "org.kde.StatusNotifierWatcher")]
impl Watcher {
    async fn register_status_notifier_item(&self, service: String, #[zbus(header)] header: Header<'_>, #[zbus(signal_emitter)] emitter: SignalEmitter<'_>) {
        let sender = header.sender().map(|s| s.to_string()).unwrap_or_default();
        // some give their name, others only the place of their icon
        let item = if service.starts_with('/') { sender + &service } else { service + "/StatusNotifierItem" };
        {
            let mut all = self.0.lock().unwrap();
            // a program gone wild can't fill the bar
            if all.contains(&item) || all.len() >= 40 {
                return;
            }
            all.push(item.clone());
        }
        let _ = Self::status_notifier_item_registered(&emitter, &item).await;
    }

    fn register_status_notifier_host(&self, _service: String) {}

    #[zbus(property)]
    fn registered_status_notifier_items(&self) -> Vec<String> {
        self.0.lock().unwrap().clone()
    }

    #[zbus(property)]
    fn is_status_notifier_host_registered(&self) -> bool {
        true
    }

    #[zbus(property)]
    fn protocol_version(&self) -> i32 {
        0
    }

    #[zbus(signal)]
    async fn status_notifier_item_registered(emitter: &SignalEmitter<'_>, service: &str) -> zbus::Result<()>;

    #[zbus(signal)]
    async fn status_notifier_item_unregistered(emitter: &SignalEmitter<'_>, service: &str) -> zbus::Result<()>;

    #[zbus(signal)]
    async fn status_notifier_host_registered(emitter: &SignalEmitter<'_>) -> zbus::Result<()>;
}

/// The colours of an icon, as many as `SIZE` squared; only a shape if `mono`.
#[derive(Clone, Debug, PartialEq)]
struct Pixels {
    data: Vec<u8>,
    mono: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Icon {
    pub id: u32,
    pub title: String,
    /// of the input method
    ime: bool,
    to: String,
    path: String,
    menu: Option<String>,
    only_menu: bool,
    pixels: Option<Pixels>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    id: i32,
    label: String,
    enabled: bool,
    /// can be on
    on: Option<bool>,
    more: bool,
    line: bool,
}

#[derive(Default)]
pub struct Tray {
    icons: Vec<Icon>,
    /// of the open menu
    entries: Vec<Entry>,
    open: Option<(u32, i32)>,
    /// clicked, but it only has a menu
    mute: Option<u32>,
}

pub enum Wish {
    /// where the click was
    Click(Icon, i32, i32, String),
    Second(Icon, i32, i32),
    Scroll(Icon, i32),
    /// something in its menu
    Choose(Icon, i32),
}

async fn look(bus: &Connection) -> Tray {
    let server = bus.object_server();
    if server.interface::<_, Watcher>(WATCHES).await.is_err() {
        let _ = server.at(WATCHES, Watcher(Arc::default())).await;
        // another one may be there already, and that is just as good
        let name = WellKnownName::try_from(WATCHER).expect("a name");
        let _ = bus.request_name_with_flags(name, zbus::fdo::RequestNameFlags::DO_NOT_QUEUE).await;
        let me = format!("org.kde.StatusNotifierHost-{}-1", std::process::id());
        let _: zbus::Result<()> = call(bus, WATCHER, WATCHES, WATCHER, "RegisterStatusNotifierHost", &(me,)).await;
        if let Ok(ours) = server.interface::<_, Watcher>(WATCHES).await {
            let _ = Watcher::status_notifier_host_registered(ours.signal_emitter()).await;
        }
    }
    let all: Vec<String> = get(&props(bus, WATCHER, WATCHES, WATCHER).await, "RegisteredStatusNotifierItems").unwrap_or_default();
    let mut tray = Tray { open: *OPEN.lock().unwrap(), mute: MUTE.lock().unwrap().take(), ..Default::default() };
    for item in all {
        let Some((to, path)) = item.find('/').map(|at| (&item[..at], &item[at..])) else { continue };
        if !is_there(bus, to).await {
            if let Ok(ours) = server.interface::<_, Watcher>(WATCHES).await {
                ours.get().await.0.lock().unwrap().retain(|i| *i != item);
                let _ = Watcher::status_notifier_item_unregistered(ours.signal_emitter(), &item).await;
            }
            continue;
        }
        let about = props(bus, to, path, ITEM).await;
        let status = get::<String>(&about, "Status").unwrap_or_default();
        if about.is_empty() || status == "Passive" {
            continue;
        }
        let mut hash = DefaultHasher::new();
        item.hash(&mut hash);
        let id = hash.finish() as u32;
        let size = SIZE.load(Relaxed);
        let picture = |kind: &str| pixels(&about, kind, size);
        let title = ["Title", "Id"].iter().find_map(|k| get::<String>(&about, k).filter(|t| !t.is_empty())).unwrap_or_default();
        let ime = get::<String>(&about, "Id").is_some_and(|id| id == "Fcitx");
        let menu = get::<OwnedObjectPath>(&about, "Menu").map(|p| p.to_string()).filter(|p| p != "/" && p != "/NO_DBUSMENU");
        let urgent = if status == "NeedsAttention" { picture("AttentionIcon") } else { None };
        let icon = Icon {
            id, title, ime, to: to.into(), path: path.into(), only_menu: get(&about, "ItemIsMenu").unwrap_or(false), pixels: urgent.or_else(|| picture("Icon")), menu,
        };
        if let Some((_, part)) = tray.open.filter(|(open, _)| *open == id)
            && let Some(menu) = &icon.menu
        {
            tray.entries = entries(bus, to, menu, part).await;
        }
        tray.icons.push(icon);
    }
    tray
}

async fn entries(bus: &Connection, to: &str, menu: &str, part: i32) -> Vec<Entry> {
    // some only fill it now
    let _: zbus::Result<bool> = call(bus, to, menu, MENU, "AboutToShow", &(part,)).await;
    type Node = (i32, Props, Vec<OwnedVariant>);
    let all: zbus::Result<(u32, Node)> = call(bus, to, menu, MENU, "GetLayout", &(part, 1i32, Vec::<&str>::new())).await;
    let Ok((_, (_, _, children))) = all else { return Vec::new() };
    children.into_iter().filter_map(|child| {
        let (id, about, _) = Node::try_from(child).ok()?;
        let text = |key| get::<String>(&about, key).unwrap_or_default();
        if get::<bool>(&about, "visible") == Some(false) {
            return None;
        }
        let on = (!text("toggle-type").is_empty()).then(|| get::<i32>(&about, "toggle-state") == Some(1));
        Some(Entry { id, label: label(&text("label")), enabled: get(&about, "enabled").unwrap_or(true), on, more: text("children-display") == "submenu", line: text("type") == "separator" })
    }).collect()
}

/// `_Open` is Open with the O underlined, and `__` is one of them.
fn label(text: &str) -> String {
    text.replace("__", "\0").replace('_', "").replace('\0', "_").replace(['\n', '\r', '\t'], " ")
}

async fn act(bus: &Connection, wish: Wish) -> zbus::Result<()> {
    match wish {
        Wish::Click(icon, x, y, token) => {
            let _: zbus::Result<()> = call(bus, &icon.to, &icon.path, ITEM, "ProvideXdgActivationToken", &(token,)).await;
            let done: zbus::Result<()> = call(bus, &icon.to, &icon.path, ITEM, "Activate", &(x, y)).await;
            if done.is_err() {
                *MUTE.lock().unwrap() = Some(icon.id);
            }
        }
        Wish::Second(icon, x, y) => {
            let method = if icon.menu.is_none() { "ContextMenu" } else { "SecondaryActivate" };
            let _: zbus::Result<()> = call(bus, &icon.to, &icon.path, ITEM, method, &(x, y)).await;
        }
        Wish::Scroll(icon, by) => {
            let _: zbus::Result<()> = call(bus, &icon.to, &icon.path, ITEM, "Scroll", &(by, "vertical")).await;
        }
        Wish::Choose(icon, id) => {
            let menu = icon.menu.unwrap_or_default();
            call::<_, ()>(bus, &icon.to, &menu, MENU, "Event", &(id, "clicked", Variant::from(0i32), 0u32)).await?;
        }
    }
    Ok(())
}

/// The picture of an item, `size` wide and high.
fn pixels(about: &Props, kind: &str, size: i32) -> Option<Pixels> {
    let sent: Vec<(i32, i32, Vec<u8>)> = get(about, &format!("{kind}Pixmap")).unwrap_or_default();
    let good = sent.iter().filter(|(w, h, data)| *w > 0 && *h > 0 && *w <= 1024 && *h <= 1024 && data.len() == (*w * *h * 4) as usize);
    // the smallest one that is big enough, or else the biggest
    if let Some((w, h, data)) = good.min_by_key(|(w, _, _)| if *w >= size { *w } else { 100_000 - *w }) {
        return Some(Pixels { data: shrink(data, *w, *h, size), mono: false });
    }
    let name = get::<String>(about, &format!("{kind}Name")).filter(|n| !n.is_empty())?;
    let file = find(&name, get::<String>(about, "IconThemePath").filter(|p| !p.is_empty()).map(PathBuf::from))?;
    let data = load(&file, size)?;
    Some(Pixels { data, mono: name.ends_with("-symbolic") })
}

/// Alpha, red, green and blue as they are sent, to what a canvas has, every pixel the middle of those it stands for.
pub fn shrink(data: &[u8], w: i32, h: i32, size: i32) -> Vec<u8> {
    let mut out = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        for x in 0..size {
            let part = |n: i32, all: i32| (n * all / size, ((n + 1) * all / size).max(n * all / size + 1).min(all));
            let ((left, right), (top, foot)) = (part(x, w), part(y, h));
            let (mut sum, mut n) = ([0u32; 4], 0);
            for at in (top..foot).flat_map(|y| (left..right).map(move |x| ((y * w + x) * 4) as usize)) {
                let a = data[at] as u32;
                for (i, part) in [data[at + 3], data[at + 2], data[at + 1]].into_iter().enumerate() {
                    sum[i] += part as u32 * a / 255;
                }
                sum[3] += a;
                n += 1;
            }
            out.extend(sum.map(|s| (s / n.max(1)) as u8));
        }
    }
    out
}

/// Paints a picture in one colour. What was darker in it stands back, or a letter on a tile would be nothing but a tile.
fn one_hue(data: &mut [u8], bgr: [u8; 3]) {
    let dots = data.as_chunks_mut::<4>().0;
    // blue, green and red, as bright as they look
    let light = |d: &[u8; 4]| (d[0] as u32 * 11 + d[1] as u32 * 59 + d[2] as u32 * 30) * 255 / (d[3] as u32 * 100);
    let (low, high) = dots.iter().filter(|d| d[3] > 200).map(light).fold((255, 0), |(low, high), l| (low.min(l), high.max(l)));
    for dot in dots {
        let mut a = dot[3] as u32;
        if a > 0 && high > low + 50 {
            let part = (light(dot).clamp(low, high) - low) * 255 / (high - low);
            a = a * (80 + part * 175 / 255) / 255;
        }
        *dot = [bgr[0], bgr[1], bgr[2], 255].map(|c| (c as u32 * a / 255) as u8);
    }
}

/// The file of an icon with this name.
pub fn find(name: &str, own: Option<PathBuf>) -> Option<PathBuf> {
    find_in(name, own, &["48x48", "48", "64x64", "scalable", "symbolic", "32x32", "32", "24x24", "24", "22x22", "22", "128x128", "256x256", "16x16", "16"])
}

/// The same for a picture that will be shown this big.
pub fn find_for(name: &str, size: i32) -> Option<PathBuf> {
    if size <= 48 {
        return find(name, None);
    }
    find_in(name, None, &["scalable", "128x128", "256x256", "96x96", "512x512", "64x64", "64", "48x48", "48", "32x32", "32", "symbolic"])
}

fn find_in(name: &str, own: Option<PathBuf>, sizes: &[&str]) -> Option<PathBuf> {
    if name.starts_with('/') {
        return Some(PathBuf::from(name)).filter(|p| p.is_file());
    }
    if name.contains("..") {
        return None;
    }
    let file = |dir: &Path| ["svg", "png"].iter().map(|end| dir.join(format!("{name}.{end}"))).find(|p| p.is_file());
    if let Some(found) = own.as_deref().and_then(file) {
        return Some(found);
    }
    let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default();
    let shared = std::env::var("XDG_DATA_DIRS").ok().filter(|s| !s.is_empty()).unwrap_or("/usr/local/share:/usr/share".into());
    let roots = own.into_iter().chain([home.join(".local/share/icons")]).chain(std::env::split_paths(&shared).map(|d| d.join("icons")));
    for root in roots {
        for theme in ["hicolor", "breeze", "Papirus", "Adwaita", "breeze-dark"] {
            for size in sizes {
                for kind in ["apps", "status", "panel", "devices", "actions", "places", "mimetypes"] {
                    if let Some(found) = file(&root.join(theme).join(size).join(kind)).or_else(|| file(&root.join(theme).join(kind).join(size))) {
                        return Some(found);
                    }
                }
            }
        }
    }
    std::env::split_paths(&shared).find_map(|d| file(&d.join("pixmaps")))
}

/// A picture file as what a canvas has, `size` wide and high.
pub fn load(file: &Path, size: i32) -> Option<Vec<u8>> {
    let square = format!("{size}x{size}");
    // a huge picture must not take all the memory, nor all day
    let first = ["-limit", "memory", "256MiB", "-limit", "map", "256MiB", "-limit", "time", "20", "-background", "none"];
    let then = ["-auto-orient", "-resize", &square, "-gravity", "center", "-extent", &square, "-depth", "8", "bgra:-"];
    let done = crate::art::magick(file, Some((size, size)), &first, &then.map(String::from)).ok()?;
    let mut data = done.stdout;
    if data.len() != (size * size * 4) as usize {
        tracing::warn!("{} is no picture: {:?} {}", file.display(), done.status, String::from_utf8_lossy(&done.stderr).trim());
        return None;
    }
    for dot in data.as_chunks_mut::<4>().0 {
        let a = dot[3] as u32;
        dot[..3].iter_mut().for_each(|c| *c = (*c as u32 * a / 255) as u8);
    }
    Some(data)
}

pub fn start(state: &Rune) -> Line<Wish> {
    SIZE.store((state.config.look.bars.tray as f32 * zoom()).round() as i32, Relaxed);
    listen(&state.handle, Place::User(state.bus_address.clone()), "The program doesn't answer", &[
        "type='signal',interface='org.kde.StatusNotifierItem'",
        "type='signal',interface='org.kde.StatusNotifierWatcher'",
        "type='signal',interface='com.canonical.dbusmenu'",
        "type='signal',sender='org.freedesktop.DBus',member='NameOwnerChanged'",
    ], 2, look, act, |state, tray: Tray| {
        let mute = tray.mute;
        state.tray = tray;
        state.paint_tray();
        if let Some(icon) = mute {
            state.open_tray(icon);
        }
        state.queue_redraw();
    })
}

impl Rune {
    /// Makes the pictures for the bar.
    pub fn paint_tray(&mut self) {
        let look = &self.config.look;
        let own = look.bars.tray;
        let size = (own as f32 * zoom()).round() as i32;
        if SIZE.swap(size, Relaxed) != size && let Some(line) = &self.lines.tray {
            line.look();
        }
        // most of them are on the right
        let hues = crate::bar::dress(look, 0.85);
        let [_, r, g, b] = hues.text.to_be_bytes();
        self.ui.signs.ime_icon = self.tray.icons.iter().find(|i| i.ime).map(|i| i.id);
        self.ui.signs.tray = self.tray.icons.iter().map(|icon| {
            let mut canvas = Canvas::new(own, own);
            match &icon.pixels {
                Some(p) if p.data.len() == canvas.data().len() => {
                    let mut data = p.data.clone();
                    if p.mono || look.tray_theme {
                        one_hue(&mut data, [b, g, r]);
                    }
                    canvas.fill(data);
                }
                // no picture, but still something to click on
                _ => {
                    let letter = icon.title.chars().find(|c| c.is_alphanumeric()).unwrap_or('?').to_uppercase().to_string();
                    canvas.text(&mut self.fonts, (own - crate::text::CW) / 2, (own - crate::text::CH) / 2, &letter, hues.accent, true);
                }
            }
            (icon.id, Rc::new(canvas), icon.title.clone())
        }).collect();
    }

    fn icon(&self, id: u32) -> Option<&Icon> {
        self.tray.icons.iter().find(|i| i.id == id)
    }

    /// Opens the menu of an icon.
    pub fn open_tray(&mut self, id: u32) {
        if self.icon(id).is_some_and(|i| i.menu.is_some()) {
            self.tray.entries.clear();
            self.tray_menu(id, 0);
            self.open_menu(crate::menu::Kind::Drop(BarPart::Tray(id)));
        }
    }

    /// Goes to a part of it.
    pub fn tray_menu(&mut self, id: u32, part: i32) {
        *OPEN.lock().unwrap() = Some((id, part));
        if let Some(line) = &self.lines.tray {
            line.look();
        }
    }

    pub fn press_tray(&mut self, id: u32, left: bool, middle: bool) {
        let (Some(icon), Some(line)) = (self.icon(id).cloned(), &self.lines.tray) else { return };
        let at = self.bar_point();
        if middle || (!left && icon.menu.is_none()) {
            line.ask(Wish::Second(icon, at.x, at.y));
        } else if left && !icon.only_menu {
            let token = self.proto.activation.create_external_token(None).0.to_string();
            line.ask(Wish::Click(icon, at.x, at.y, token));
        } else {
            self.open_tray(id);
        }
    }

    pub fn scroll_tray(&self, id: u32, by: i32) {
        if let (Some(icon), Some(line)) = (self.icon(id).cloned(), &self.lines.tray) {
            line.ask(Wish::Scroll(icon, by * 120));
        }
    }

    pub fn tray_items(&self, id: u32) -> (String, Vec<Item>) {
        let Some(icon) = self.icon(id) else { return Default::default() };
        let part = OPEN.lock().unwrap().map_or(0, |(_, part)| part);
        let mut out = Vec::new();
        if part != 0 {
            out.push(Item::act(Form::Line, '\u{f0141}', "Back", "", Act::TrayPart(id, 0)));
        }
        // still that of the menu before
        if self.tray.open == Some((id, part)) {
            for e in self.tray.entries.iter().filter(|e| !e.line && !e.label.is_empty()) {
                let act = if e.more { Act::TrayPart(id, e.id) } else { Act::TrayChoose(id, e.id) };
                out.push(match (e.enabled, e.on) {
                    (false, _) => Item::text(' ', e.label.clone(), ""),
                    (_, Some(on)) => Item::act(Form::Switch(on), ' ', e.label.clone(), "", act),
                    _ => Item::act(Form::Line, ' ', e.label.clone(), if e.more { "more" } else { "" }, act),
                });
            }
        }
        if out.is_empty() {
            out.push(Item::text(' ', "…", ""));
        }
        (icon.title.clone(), out)
    }

    pub fn choose_tray(&mut self, id: u32, entry: i32) {
        if let (Some(icon), Some(line)) = (self.icon(id).cloned(), &self.lines.tray) {
            line.ask(Wish::Choose(icon, entry));
        }
        self.close_menu();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_without_marks() {
        assert_eq!((label("_Open"), label("a__b _c"), label("x\ny")), ("Open".into(), "a_b c".into(), "x y".to_string()));
    }

    #[test]
    fn a_letter_on_a_tile_can_be_read() {
        // red, white and nothing at all
        let mut tile = [[59, 26, 228, 255], [255, 255, 255, 255], [0, 0, 0, 0]].concat();
        one_hue(&mut tile, [200, 100, 50]);
        assert_eq!(tile, [[62, 31, 15, 80], [200, 100, 50, 255], [0, 0, 0, 0]].concat());
        // a shape without anything in it is as bright as the text
        let mut shape = [[30, 30, 30, 255], [15, 15, 15, 128]].concat();
        one_hue(&mut shape, [200, 100, 50]);
        assert_eq!(shape, [[200, 100, 50, 255], [100, 50, 25, 128]].concat());
    }

    #[test]
    fn shrinks_to_the_middle() {
        // two by two, all red, half of it can be seen through
        let data = [[255, 255, 0, 0], [255, 255, 0, 0], [0, 255, 0, 0], [0, 255, 0, 0]].concat();
        assert_eq!(shrink(&data, 2, 2, 1), [0, 0, 127, 127]);
        assert_eq!(shrink(&data, 2, 2, 4).len(), 64);
    }
}
