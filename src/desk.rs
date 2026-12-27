//! The desktop under the windows: icons to open, drag and pick, and the widgets between them.

use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
    sync::mpsc,
    time::Duration,
};

use smithay::{
    backend::renderer::gles::GlesRenderer,
    input::keyboard::Keysym,
    utils::{Logical, Point},
};

use crate::{
    art::noise,
    canvas::{Canvas, Picture, Px, px, zoom},
    config::{Clicks, Config, IconLook, IconOrder, Icons, Look, PaperOrder, Place, Side},
    drops::{Act, Do, Page},
    files::{self, Ask, File, Found, Job, Kind, News, Wanted},
    input::Hit,
    menu,
    motion::Run,
    render::{self, Elem},
    state::Rune,
    text::{CH, CW, Fonts, Rgb, char_cols, fit, text_cols},
    theme::mix,
    ui::BarPart,
    widgets::{self, Facts, WIDGETS, Which},
};

/// A widget that is on the desktop now.
struct Shown {
    which: Which,
    place: Px,
    /// in the widget
    buttons: Vec<(Px, Act)>,
}

/// What the mouse has in its hand.
#[derive(Clone, Debug, PartialEq)]
enum Held {
    Icons { from: Point<i32, Logical>, moved: bool },
    /// a box around some icons
    Box { from: Point<i32, Logical> },
    Widget { which: Which, grab: Point<i32, Logical>, at: Px, moved: bool },
}

#[derive(Default)]
pub struct Desk {
    ask: Option<mpsc::Sender<Ask>>,
    found: Found,
    /// where each of the files is, in columns and rows; nothing if there is no room for it
    places: Vec<Option<(i32, i32)>>,
    /// where the user put them
    kept: HashMap<String, (i32, i32)>,
    pub picked: HashSet<PathBuf>,
    held: Option<Held>,
    click: Option<(PathBuf, Duration)>,
    /// the keyboard is for the icons
    keys: bool,
    icons: HashMap<PathBuf, Picture>,
    shown: Vec<Shown>,
    pictures: HashMap<Which, (Picture, Vec<(Px, Act)>)>,
    /// nothing covers it, and since when that is so
    pub open: bool,
    faded: Option<Run>,
    ids: Option<[smithay::backend::renderer::element::Id; 2]>,
}

/// The room icons have, cut into places.
#[derive(Clone, Copy)]
struct Slots { room: Px, size: (i32, i32), many: (i32, i32), right: bool }

const PAD: i32 = 6;

impl Slots {
    fn new(icons: &Icons, room: Px) -> Self {
        let room = px(room.loc.x + 10, room.loc.y + 10, room.size.w - 20, room.size.h - 20);
        let size = if icons.names { ((icons.size + 2 * PAD).max(12 * CW + 2 * PAD), icons.size + 3 * PAD + 2 * CH) } else { (icons.size + 4 * PAD, icons.size + 4 * PAD) };
        Self { room, size, many: ((room.size.w / size.0).max(1), (room.size.h / size.1).max(1)), right: icons.side == Side::Right }
    }

    fn rect(&self, (column, row): (i32, i32)) -> Px {
        let far = column * self.size.0;
        let x = if self.right { self.room.loc.x + self.room.size.w - self.size.0 - far } else { self.room.loc.x + far };
        px(x, self.room.loc.y + row * self.size.1, self.size.0, self.size.1)
    }

    /// The place under this point, or the nearest one.
    fn at(&self, p: Point<i32, Logical>) -> (i32, i32) {
        let x = if self.right { self.room.loc.x + self.room.size.w - 1 - p.x } else { p.x - self.room.loc.x };
        (x.div_euclid(self.size.0).clamp(0, self.many.0 - 1), (p.y - self.room.loc.y).div_euclid(self.size.1).clamp(0, self.many.1 - 1))
    }

    /// From the corner down, then the next column.
    fn all(self) -> impl Iterator<Item = (i32, i32)> {
        (0..self.many.0).flat_map(move |c| (0..self.many.1).map(move |r| (c, r)))
    }
}

/// A place for each of the files.
fn arrange(files: &[File], kept: &HashMap<String, (i32, i32)>, own: bool, slots: Slots) -> Vec<Option<(i32, i32)>> {
    let mut taken = HashSet::new();
    let fits = |(c, r): (i32, i32)| c < slots.many.0 && r < slots.many.1;
    let mut places: Vec<_> = files.iter().map(|f| kept.get(&f.key()).copied().filter(|at| own && fits(*at) && taken.insert(*at))).collect();
    let mut free = slots.all().filter(|at| !taken.contains(at));
    places.iter_mut().filter(|p| p.is_none()).for_each(|p| *p = free.next());
    places
}

fn sort(files: &mut [File], order: IconOrder) {
    // ours come first, then folders, whatever the order
    let first = |f: &File| f.kind.min(Kind::App);
    match order {
        IconOrder::Own | IconOrder::Name => files.sort_by_key(first),
        IconOrder::Kind => files.sort_by_key(|f| f.kind),
        IconOrder::Date => files.sort_by_key(|f| (f.real(), std::cmp::Reverse(f.changed))),
        IconOrder::Size => files.sort_by_key(|f| (first(f), std::cmp::Reverse(if f.kind == Kind::Folder { 0 } else { f.size }))),
    }
}

/// The places are kept in a file of their own: `column row name` in each line.
fn kept_file() -> PathBuf {
    crate::log_path().with_file_name("icons")
}

fn read_kept(text: &str) -> HashMap<String, (i32, i32)> {
    text.lines().filter_map(|l| {
        let mut words = l.splitn(3, ' ');
        let mut number = || words.next()?.parse::<i32>().ok().filter(|n| *n >= 0);
        let at = (number()?, number()?);
        Some((words.next()?.to_string(), at))
    }).collect()
}

/// As something the shell takes for one word.
pub fn word(path: &Path) -> String {
    format!("'{}'", path.display().to_string().replace('\'', r"'\''"))
}

/// Where a path from the settings leads.
fn full(path: &str) -> PathBuf {
    crate::source::path(path, &Config::dir())
}

fn wanted(config: &Config) -> Option<Wanted> {
    let (icons, set) = (&config.icons, &config.widgets);
    let on = |which| WIDGETS.iter().position(|(.., w)| *w == which).is_some_and(|i| set.places[i] != Place::Off);
    let folder = icons.on.then(|| if icons.folder.is_empty() { files::usual_folder() } else { full(&icons.folder) });
    let notes = on(Which::Notes).then(|| full(&set.notes_file));
    let art = (on(Which::Picture) && !set.picture_file.is_empty()).then(|| {
        let mut look = config.look.clone();
        // the art of a wallpaper, only smaller; its age doesn't matter
        (look.wallpaper, look.signature, look.stamp) = (full(&set.picture_file).to_string_lossy().into(), String::new(), 0);
        look.wallpaper_as = crate::config::Paper::Letters;
        (Box::new(look), set.picture_size * 2 + 6, set.picture_size)
    });
    (folder.is_some() || notes.is_some() || art.is_some()).then(|| Wanted {
        folder, hidden: icons.hidden, home: icons.home, trash: icons.trash,
        pictures: (icons.look == IconLook::Pictures).then(|| (icons.size as f32 * zoom()).round() as i32),
        terminal: config.terminal.clone(), notes, art,
    })
}

impl Rune {
    /// Looks after the folder the settings say, and starts the widgets.
    pub fn start_desk(&mut self) {
        if self.desk.kept.is_empty() {
            self.desk.kept = read_kept(&std::fs::read_to_string(kept_file()).unwrap_or_default());
        }
        // sizes and frames are other pictures
        self.desk.icons.clear();
        self.desk.pictures.clear();
        match wanted(&self.config) {
            Some(wanted) => {
                if self.desk.ask.is_none() {
                    self.desk.ask = Some(files::start(self));
                }
                self.ask_desk(Ask::Want(Box::new(wanted)));
            }
            // dropping it ends the thread
            None => (self.desk.ask, self.desk.found) = (None, Found::default()),
        }
        self.sort_desk();
        self.queue_redraw();
    }

    fn ask_desk(&self, ask: Ask) {
        if let Some(line) = &self.desk.ask {
            let _ = line.send(ask);
        }
    }

    pub fn desk_job(&self, job: Job) {
        self.ask_desk(Ask::Do(job));
    }

    pub fn desk_news(&mut self, news: News) {
        // it was turned off in the meantime
        if self.desk.ask.is_none() {
            return;
        }
        match news {
            News::Found(found) => {
                self.desk.found = found;
                self.sort_desk();
                let there: HashSet<_> = self.desk.found.files.iter().map(|f| f.path.clone()).collect();
                self.desk.picked.retain(|p| there.contains(p));
                self.desk.icons.retain(|p, _| there.contains(p));
                self.pointer_moved();
            }
            News::Made(path) => {
                self.desk.picked = HashSet::from([path]);
                // it only waits for a name if nobody is busy with something else
                if self.ui.menu.is_none() && self.desk.open {
                    self.open_menu(menu::Kind::Drop(BarPart::Icon));
                    self.turn_page(Page::Rename);
                }
            }
            News::Trouble(why) => self.say("That didn't work", &why),
        }
        self.queue_redraw();
    }

    fn sort_desk(&mut self) {
        sort(&mut self.desk.found.files, self.config.icons.order);
        self.place_icons();
    }

    fn slots(&self) -> Slots {
        Slots::new(&self.config.icons, self.menu_room())
    }

    fn place_icons(&mut self) {
        self.desk.places = arrange(&self.desk.found.files, &self.desk.kept, self.config.icons.order == IconOrder::Own, self.slots());
    }

    /// Everything that is picked, in the order it is on the screen.
    pub fn picked(&self) -> Vec<&File> {
        self.desk.found.files.iter().filter(|f| self.desk.picked.contains(&f.path)).collect()
    }

    /// What of the desktop is at this point.
    pub fn desk_hit(&self, at: Point<i32, Logical>) -> Option<Hit> {
        if !self.desk.open {
            return None;
        }
        let slots = self.slots();
        let icon = self.desk.places.iter().position(|p| p.is_some_and(|p| {
            let r = slots.rect(p);
            px(r.loc.x + PAD, r.loc.y, r.size.w - 2 * PAD, r.size.h - PAD).contains(at)
        }));
        icon.map(Hit::Icon).or_else(|| {
            let widget = self.desk.shown.iter().rev().find(|w| w.place.contains(at))?;
            Some(Hit::Widget(widget.which, widget.buttons.iter().position(|(r, _)| r.contains(at - widget.place.loc))))
        })
    }

    /// A button went down on the desktop, or beside everything on it.
    pub fn press_desk(&mut self, hit: &Hit, left: bool, more: bool) {
        let at = self.pointer.current_location().to_i32_floor();
        match hit {
            Hit::Icon(i) => {
                let Some(file) = self.desk.found.files.get(*i).cloned() else { return };
                if more && left {
                    self.desk.click = None;
                    if !self.desk.picked.remove(&file.path) {
                        self.desk.picked.insert(file.path.clone());
                    }
                } else if !self.desk.picked.contains(&file.path) {
                    self.desk.picked = HashSet::from([file.path.clone()]);
                }
                self.desk.keys = true;
                self.set_focus(None);
                if !left {
                    self.open_menu(menu::Kind::Drop(BarPart::Icon));
                } else if !more {
                    let (now, last) = (self.time(), self.desk.click.take());
                    if self.config.icons.open == Clicks::Double && last.is_some_and(|(path, then)| path == file.path && now.saturating_sub(then) < Duration::from_millis(400)) {
                        self.open_icon(&file);
                    } else {
                        self.desk.click = Some((file.path, now));
                        self.desk.held = Some(Held::Icons { from: at, moved: false });
                    }
                }
            }
            Hit::Widget(which, button) => {
                let Some(shown) = self.desk.shown.iter().find(|w| w.which == *which) else { return };
                if !left {
                    self.open_menu(menu::Kind::Drop(BarPart::Widget(*which)));
                } else if let Some((_, act)) = button.and_then(|b| shown.buttons.get(b)) {
                    self.act(act.clone());
                } else {
                    self.desk.held = Some(Held::Widget { which: *which, grab: at - shown.place.loc, at: shown.place, moved: false });
                }
            }
            _ => {
                if !more {
                    self.leave_icons();
                }
                if !left {
                    self.open_menu(menu::Kind::Drop(BarPart::Desktop));
                } else if self.desk.open && self.config.icons.on {
                    self.desk.held = Some(Held::Box { from: at });
                }
            }
        }
        self.queue_redraw();
    }

    /// Something else has the user's attention now.
    pub fn leave_icons(&mut self) {
        if !std::mem::take(&mut self.desk.picked).is_empty() || std::mem::take(&mut self.desk.keys) {
            self.queue_redraw();
        }
    }

    pub fn holds_desk(&self) -> bool {
        self.desk.held.is_some()
    }

    /// The pointer moved with something in its hand.
    pub fn pull_desk(&mut self, at: Point<i32, Logical>) {
        let far = |a: Point<i32, Logical>| (at.x - a.x).abs().max((at.y - a.y).abs()) > 5;
        let (slots, room) = (self.slots(), widget_room(self.menu_room(), &self.config));
        match &mut self.desk.held {
            Some(Held::Icons { from, moved }) => if far(*from) {
                *moved = true;
                // not the first half of a double click
                self.desk.click = None;
            },
            Some(Held::Widget { grab, at: place, moved, .. }) => {
                *moved |= !self.config.widgets.fixed && far(place.loc + *grab);
                if *moved {
                    let to = at - *grab;
                    // never so far that it can't be found again
                    place.loc.x = to.x.clamp(room.loc.x, (room.loc.x + room.size.w - place.size.w).max(room.loc.x));
                    place.loc.y = to.y.clamp(room.loc.y, (room.loc.y + room.size.h - place.size.h).max(room.loc.y));
                }
            }
            Some(Held::Box { from }) => {
                let around = between(*from, at);
                let inside = |p: &Option<(i32, i32)>| p.is_some_and(|p| slots.rect(p).overlaps(around));
                self.desk.picked = self.desk.found.files.iter().zip(&self.desk.places).filter(|(_, p)| inside(p)).map(|(f, _)| f.path.clone()).collect();
                self.desk.keys = !self.desk.picked.is_empty();
            }
            None => {}
        }
    }

    /// The button is up again.
    pub fn drop_desk(&mut self) {
        let at = self.pointer.current_location().to_i32_floor::<i32>();
        match self.desk.held.take() {
            Some(Held::Icons { from, moved: true }) => self.drop_icons(from, at),
            Some(Held::Icons { .. }) if self.config.icons.open == Clicks::Single => {
                if let Some(Hit::Icon(i)) = self.desk_hit(at) && let Some(file) = self.desk.found.files.get(i).cloned() {
                    self.open_icon(&file);
                }
            }
            Some(Held::Widget { which, at: place, moved: true, .. }) => self.put_widget(which, widgets::place_at(place, widget_room(self.menu_room(), &self.config))),
            Some(Held::Widget { which, .. }) => self.use_widget(which),
            Some(Held::Box { .. }) if !self.desk.picked.is_empty() => self.set_focus(None),
            _ => {}
        }
        self.queue_redraw();
    }

    pub fn put_widget(&mut self, which: Which, place: Place) {
        let place = crate::config::Field::text(&place);
        match which {
            Which::Own(i) => {
                let Some(name) = self.config.widgets.own.get(i).map(|o| o.name.clone()) else { return };
                let lines: Vec<String> = self.config.values("widget").into_iter().map(|line| {
                    let mut words: Vec<&str> = line.splitn(3, char::is_whitespace).collect();
                    if words.len() == 3 && words[0] == name {
                        words[1] = &place;
                    }
                    words.join(" ")
                }).collect();
                let saved = self.config.save_lines("widget", &lines).map_err(|err| err.to_string());
                self.settle(saved);
            }
            which => if let Some((key, ..)) = WIDGETS.iter().find(|(.., w)| *w == which) { self.change(key, &place) },
        }
    }

    /// A click on a widget that isn't on one of its buttons.
    fn use_widget(&mut self, which: Which) {
        match which {
            Which::Notes => {
                let path = full(&self.config.widgets.notes_file);
                // there has to be something to open
                if !path.exists() && let Err(err) = std::fs::write(&path, "") {
                    return self.say("The notes can't be opened", &format!("{}: {err}", path.display()));
                }
                self.spawn(&format!("xdg-open {}", word(&path)));
            }
            Which::Own(i) => if let Some(own) = self.config.widgets.own.get(i).filter(|o| !o.click.is_empty()) { self.spawn(&own.click) },
            _ => {}
        }
    }

    fn drop_icons(&mut self, from: Point<i32, Logical>, at: Point<i32, Logical>) {
        // over a window, or the bar: there is nothing they could do there
        let over = match self.hit(self.pointer.current_location()) {
            Hit::Icon(i) => self.desk.found.files.get(i).filter(|f| !self.desk.picked.contains(&f.path)).cloned(),
            Hit::Nothing | Hit::Widget(..) => None,
            _ => return,
        };
        let real: Vec<PathBuf> = self.picked().into_iter().filter(|f| f.real()).map(|f| f.path.clone()).collect();
        match over {
            Some(File { kind: Kind::Trash, .. }) => return self.desk_job(Job::Trash(real)),
            Some(File { kind: Kind::Folder | Kind::Home, path, .. }) => return self.desk_job(Job::Into(real, path)),
            // an app opens them, but not one that nobody has allowed
            Some(File { kind: Kind::App, command: Some(command), strange: false, .. }) if !real.is_empty() => {
                let files: Vec<String> = real.iter().map(|p| word(p)).collect();
                return self.spawn(&format!("{command} {}", files.join(" ")));
            }
            _ => {}
        }
        let slots = self.slots();
        let (start, end) = (slots.at(from), slots.at(at));
        let by = (end.0 - start.0, end.1 - start.1);
        if by == (0, 0) {
            return;
        }
        let moving = |f: &File| self.desk.picked.contains(&f.path);
        let all: Vec<(String, (i32, i32), bool)> = self.desk.found.files.iter().zip(&self.desk.places).filter_map(|(f, p)| Some((f.key(), (*p)?, moving(f)))).collect();
        let mut kept: HashMap<String, (i32, i32)> = all.iter().filter(|(.., moves)| !moves).map(|(key, at, _)| (key.clone(), *at)).collect();
        let mut taken: HashSet<(i32, i32)> = kept.values().copied().collect();
        for (key, at, _) in all.into_iter().filter(|(.., moves)| *moves) {
            let to = ((at.0 + by.0).clamp(0, slots.many.0 - 1), (at.1 + by.1).clamp(0, slots.many.1 - 1));
            // the nearest one that is free
            let near = slots.all().filter(|p| !taken.contains(p)).min_by_key(|p| (p.0 - to.0).pow(2) + (p.1 - to.1).pow(2)).unwrap_or(at);
            taken.insert(near);
            kept.insert(key, near);
        }
        // what isn't there now, or has no room on this screen, keeps its place for later
        self.desk.kept.extend(kept);
        self.keep_places();
        if self.config.icons.order != IconOrder::Own {
            self.change("icons_order", "own");
        }
        self.place_icons();
    }

    fn keep_places(&mut self) {
        let mut lines: Vec<String> = self.desk.kept.iter().filter(|(k, _)| !k.contains('\n')).map(|(key, (c, r))| format!("{c} {r} {key}\n")).collect();
        lines.sort();
        let file = kept_file();
        let new = file.with_extension("new");
        let folder = file.parent().map_or(Ok(()), std::fs::create_dir_all);
        if let Err(err) = folder.and_then(|()| std::fs::write(&new, lines.concat())).and_then(|()| std::fs::rename(&new, &file)) {
            tracing::warn!("{}: {err}", file.display());
        }
    }

    pub fn open_icon(&mut self, file: &File) {
        self.desk.click = None;
        let path = word(&file.path);
        match (file.kind, &file.command) {
            (Kind::Trash, _) => self.spawn(&format!("{} trash:///", self.config.files)),
            (Kind::Home | Kind::Folder, _) => self.spawn(&format!("{} {path}", self.config.files)),
            (Kind::App, _) if file.strange => {
                self.open_menu(menu::Kind::Drop(BarPart::Icon));
            }
            (Kind::App, Some(command)) => self.spawn(command),
            (Kind::App, None) => self.say("This app can't start", &format!("{} has nothing to run, or the program isn't installed", file.name)),
            _ => self.spawn(&format!("xdg-open {path}")),
        }
    }

    /// The folder of the icons, whether they are shown or not.
    pub fn desk_folder(&self) -> PathBuf {
        let folder = if self.config.icons.folder.is_empty() { files::usual_folder() } else { full(&self.config.icons.folder) };
        if folder.is_dir() { folder } else { files::home() }
    }

    /// Goes on to another picture of the folder with the wallpapers: next, previous, random, or as the settings say.
    pub fn next_wallpaper(&mut self, way: &str) {
        self.paper_since = self.time();
        if self.config.paper_folder.is_empty() {
            return self.say("There is no folder with wallpapers", "Choose one in the settings, on the page about the wallpaper.");
        }
        let folder = full(&self.config.paper_folder);
        let random = way == "random" || way.is_empty() && self.config.paper_order == PaperOrder::Random;
        let ends = ["png", "jpg", "jpeg", "webp", "avif", "txt"];
        let fits = |p: &PathBuf| p.extension().is_some_and(|e| ends.contains(&e.to_string_lossy().to_lowercase().as_str()));
        let mut all: Vec<PathBuf> = std::fs::read_dir(&folder).into_iter().flatten().flatten().map(|e| e.path()).filter(fits).collect();
        all.sort();
        let now = full(&self.config.look.wallpaper);
        let here = all.iter().position(|p| *p == now);
        let next = match here {
            // any of the others
            Some(i) if random && all.len() > 1 => (i + 1 + (noise(self.time().as_millis() as i32, 0, 7) * (all.len() - 1) as f32) as usize % (all.len() - 1)) % all.len(),
            None if random && !all.is_empty() => self.time().as_millis() as usize % all.len(),
            Some(i) => (i + if way == "previous" { all.len() - 1 } else { 1 }) % all.len(),
            None => 0,
        };
        match all.get(next) {
            Some(path) if *path != now => self.change("wallpaper", &path.to_string_lossy()),
            Some(_) => {}
            None => self.say("There are no wallpapers", &format!("{} has no pictures in it.", folder.display())),
        }
    }

    /// Does what the corner is for that the pointer was pushed into.
    pub fn feel_corner(&mut self, at: Point<f64, Logical>) {
        let size = self.output_size();
        let (left, top) = (at.x < 1.0, at.y < 1.0);
        let (right, bottom) = (at.x >= size.w as f64 - 1.0, at.y >= size.h as f64 - 1.0);
        let corner = match (left, top, right, bottom) { (true, true, ..) => 0, (_, true, true, _) => 1, (_, _, true, true) => 2, (true, _, _, true) => 3, _ => 4 };
        let was = std::mem::replace(&mut self.corner, corner < 4);
        let Some(text) = self.config.corners.get(corner).filter(|t| !was && !t.is_empty()) else { return };
        // not in the middle of something else, and not in a game
        if self.lock.on || self.drag.is_some() || self.holds_desk() || self.pointer.is_grabbed() || self.wm.has_fullscreen() || !self.held_buttons.is_empty() {
            return;
        }
        if let Ok(action) = crate::keys::action(text) {
            self.run(action);
        }
    }

    /// Whether a key is for the icons now.
    pub fn desk_wants(&self, sym: Option<Keysym>, plain: bool, ctrl: bool) -> bool {
        if !self.desk.keys || !self.desk.open || self.desk.picked.is_empty() || self.keyboard.current_focus().is_some() || self.lock.on {
            return false;
        }
        match sym {
            Some(Keysym::a | Keysym::c) => ctrl,
            Some(Keysym::Return | Keysym::KP_Enter | Keysym::Delete | Keysym::F2 | Keysym::Escape | Keysym::Left | Keysym::Right | Keysym::Up | Keysym::Down) => plain,
            _ => false,
        }
    }

    pub fn desk_key(&mut self, sym: Keysym) {
        let picked: Vec<File> = self.picked().into_iter().cloned().collect();
        match sym {
            Keysym::Return | Keysym::KP_Enter => picked.iter().for_each(|f| self.open_icon(f)),
            Keysym::Delete => self.act(Act::Desk(Do::Trash)),
            Keysym::c => self.act(Act::Desk(Do::Copy)),
            Keysym::F2 => if picked.len() == 1 && picked[0].real() && picked[0].kind != Kind::App {
                self.open_menu(menu::Kind::Drop(BarPart::Icon));
                self.turn_page(Page::Rename);
            },
            Keysym::Escape => self.leave_icons(),
            Keysym::a => self.desk.picked = self.desk.found.files.iter().filter(|f| f.real()).map(|f| f.path.clone()).collect(),
            _ => {
                let place = |f: &File| self.desk.found.files.iter().position(|o| o.path == f.path).and_then(|i| self.desk.places[i]);
                let Some((c, r)) = picked.first().and_then(place) else { return };
                let out = if self.slots().right { -1 } else { 1 };
                let (x, y) = match sym { Keysym::Left => (-out, 0), Keysym::Right => (out, 0), Keysym::Up => (0, -1), _ => (0, 1) };
                // the nearest one on that side; a little aside is better than far away
                let next = self.desk.found.files.iter().zip(&self.desk.places).filter_map(|(f, p)| {
                    let (dc, dr) = (*p).map(|p| (p.0 - c, p.1 - r))?;
                    let (ahead, aside) = (dc * x + dr * y, (dc * y).abs() + (dr * x).abs());
                    (ahead > 0).then_some((ahead + 3 * aside, f.path.clone()))
                }).min_by_key(|(far, _)| *far);
                if let Some((_, path)) = next {
                    self.desk.picked = HashSet::from([path]);
                }
            }
        }
        self.queue_redraw();
    }

    /// Paints what is new on the desktop. Tells whether something moves.
    pub fn ready_desk(&mut self, now: Duration) -> bool {
        let open = !self.wm.visible().iter().any(|w| !w.floating || w.maximized || w.fullscreen);
        if open != self.desk.open {
            self.desk.open = open;
            self.desk.faded = Some(Run::new(now, 220, &self.config.look));
            if !open {
                self.desk.held = None;
            }
        }
        self.desk.faded.take_if(|run| run.over(now));
        if !self.desk.open && self.desk.faded.is_none() {
            return false;
        }
        let room = self.menu_room();
        let facts = Facts {
            config: &self.config, stats: &self.ui.stats, player: self.player.as_ref(), notes: &self.desk.found.notes, art: self.desk.found.art.as_ref(), own: &self.widgets,
        };
        let set = &self.config.widgets;
        // a clock that shows seconds
        let ticks = ["%S", "%T", "%s", "%c", "%r", "%X"].iter().any(|s| set.clock_text.contains(s)) && set.places[0] != Place::Off;
        let on = WIDGETS.iter().map(|(.., which)| *which).zip(set.places).chain(set.own.iter().enumerate().map(|(i, o)| (Which::Own(i), o.place)));
        let on: Vec<(Which, Place)> = on.filter(|(_, place)| *place != Place::Off).collect();
        let mut sizes = Vec::new();
        for (which, place) in &on {
            let (picture, buttons) = self.desk.pictures.entry(*which).or_default();
            picture.show((self.config.look.stamp, facts.stamp(*which)), || {
                let sheet = facts.sheet(*which);
                let rim = widgets::rim(&self.config);
                *buttons = sheet.buttons.iter().map(|(row, from, to, act)| (px(rim.0 + from * CW, rim.1 + row * CH - 4, (to - from) * CW, CH + 8), act.clone())).collect();
                widgets::paint(&sheet, &self.config, &mut self.fonts)
            });
            sizes.push((*place, picture.size()));
        }
        let places = widgets::places(&sizes, widget_room(room, &self.config));
        self.desk.shown = on.iter().zip(places).map(|((which, _), place)| {
            let place = match &self.desk.held { Some(Held::Widget { which: held, at, moved: true, .. }) if held == which => *at, _ => place };
            Shown { which: *which, place, buttons: self.desk.pictures[which].1.clone() }
        }).collect();

        let slots = self.slots();
        if self.desk.places.iter().flatten().any(|(c, r)| *c >= slots.many.0 || *r >= slots.many.1) {
            // the screen got smaller
            self.place_icons();
        }
        let hot = if let Hit::Icon(i) = self.hover { Some(i) } else { None };
        for (i, file) in self.desk.found.files.iter().enumerate().filter(|(i, _)| self.desk.places[*i].is_some()) {
            let picked = self.desk.picked.contains(&file.path);
            let what = (self.config.look.stamp, &file.name, file.kind, file.full, file.strange, picked, hot == Some(i), file.picture.as_ref().map(|p| (p.len(), std::sync::Arc::as_ptr(p) as usize)));
            self.desk.icons.entry(file.path.clone()).or_default()
                .show(what, || icon(file, picked, hot == Some(i), slots.size, &self.config.icons, &self.config.look, &mut self.fonts));
        }
        if ticks {
            self.wake_in(4, Duration::from_millis(1000 - now.subsec_millis() as u64 % 1000));
        }
        self.desk.faded.is_some()
    }
}

/// Widgets keep away from the edge of the screen, and from the name in the corner of the wallpaper.
fn widget_room(room: Px, config: &Config) -> Px {
    // a sigil at the top or at the bottom has a line of its own
    let look = &config.look;
    let tall = 24 + if look.signature.is_empty() { 0 } else { (CH as f32 * look.signature_size) as i32 + 4 };
    let (above, below) = match look.signature_place {
        Place::At(_, 100.0) => (24, tall),
        Place::At(_, 0.0) => (tall, 24),
        _ => (24, 24),
    };
    px(room.loc.x + 24, room.loc.y + above, room.size.w - 48, room.size.h - above - below)
}

/// The box between two points.
fn between(a: Point<i32, Logical>, b: Point<i32, Logical>) -> Px {
    px(a.x.min(b.x), a.y.min(b.y), (a.x - b.x).abs().max(1), (a.y - b.y).abs().max(1))
}

impl Desk {
    /// Puts everything on the screen, the front first.
    pub fn draw(&mut self, renderer: &mut GlesRenderer, config: &Config, room: Px, pointer: Point<i32, Logical>, now: Duration, out: &mut Vec<Elem>) {
        let t = self.faded.map_or(1.0, |run| run.eased(now));
        let alpha = if self.open { t } else { 1.0 - t };
        if alpha <= 0.0 {
            return;
        }
        let slots = Slots::new(&config.icons, room);
        if let Some(Held::Box { from }) = &self.held {
            let r = between(*from, pointer);
            if r.size.w > 3 || r.size.h > 3 {
                let ids = self.ids.get_or_insert_with(|| [(); 2].map(|()| smithay::backend::renderer::element::Id::new()));
                let t = &config.look.theme;
                out.push(render::solid(&ids[0], r, t.accent, 0.18, config.look.stamp as usize));
            }
        }
        let carried = match &self.held { Some(Held::Icons { from, moved: true }) => pointer - *from, _ => (0, 0).into() };
        for front in [true, false] {
            for (file, place) in self.found.files.iter().zip(&self.places) {
                let moves = carried != (0, 0).into() && self.picked.contains(&file.path);
                let (Some(place), Some(picture)) = (place, self.icons.get(&file.path)) else { continue };
                if moves == front {
                    let at = slots.rect(*place).loc + if moves { carried } else { (0, 0).into() };
                    render::picture(renderer, &picture.buffer, at, None, alpha * if moves { 0.8 } else { 1.0 }, out);
                }
            }
        }
        for widget in self.shown.iter().rev() {
            if let Some((picture, _)) = self.pictures.get(&widget.which) {
                render::picture(renderer, &picture.buffer, widget.place.loc, None, alpha * config.widgets.opacity as f32 / 100.0, out);
            }
        }
    }

    /// For tests and scripts.
    pub fn says(&self, config: &Config, room: Px) -> Vec<String> {
        let slots = Slots::new(&config.icons, room);
        let rect = |r: Px| format!("{} {} {} {}", r.loc.x, r.loc.y, r.size.w, r.size.h);
        let icons = self.found.files.iter().zip(&self.places).filter_map(|(f, p)| {
            let sign = if self.picked.contains(&f.path) { '*' } else { '-' };
            Some(format!("{} {sign} {}", rect(slots.rect((*p)?)), f.name))
        });
        let icons = icons.enumerate().map(|(i, says)| format!("icon{i} {says}"));
        let widgets = self.shown.iter().map(|w| format!("widget-{} {}", format!("{:?}", w.which).to_lowercase().replace(['(', ')'], ""), rect(w.place)));
        let buttons = self.shown.iter().flat_map(|w| w.buttons.iter().map(|(r, _)| px(r.loc.x + w.place.loc.x, r.loc.y + w.place.loc.y, r.size.w, r.size.h)));
        if !self.open { Vec::new() } else { icons.chain(widgets).chain(buttons.enumerate().map(|(i, r)| format!("widget-button{i} {}", rect(r)))).collect() }
    }
}

/// Four lines of eight letters.
fn drawing(file: &File) -> [String; 4] {
    let lines = |l: [&str; 4]| l.map(String::from);
    let middle = |text: &str, cols: i32| {
        let left = (cols - text_cols(text)).max(0);
        format!("{}{text}{}", " ".repeat((left / 2) as usize), " ".repeat((left - left / 2) as usize))
    };
    let sign = match file.kind {
        Kind::Home => return lines(["   /\\   ", "  /  \\  ", " │ ┌┐ │ ", " └─┘└─┘ "]),
        Kind::Trash if file.full => return lines([" ╶─┴┴─╴ ", " │░▒▒░│ ", " │▒▓▓▒│ ", " ╰────╯ "]),
        Kind::Trash => return lines([" ╶─┴┴─╴ ", " │ ││ │ ", " │ ││ │ ", " ╰────╯ "]),
        Kind::Folder => return lines(["╭──╮    ", "│  ╰───╮", "│      │", "╰──────╯"]),
        Kind::App => {
            let short: String = file.name.chars().filter(|c| c.is_alphanumeric()).scan(0, |w, c| { *w += char_cols(c); (*w <= 2).then_some(c) }).collect();
            return ["┏━━━━━━┓".into(), "┃ >_   ┃".into(), format!("┃{}┃", middle(&short, 6)), "┗━━━━━━┛".into()];
        }
        Kind::Document => "═══",
        Kind::Text => "≡≡≡",
        Kind::Code => "{ }",
        Kind::Picture => "▲ •",
        Kind::Music => "♪",
        Kind::Video => "►",
        Kind::Archive => "▒▒▒",
        Kind::Other => "",
    };
    let end = file.path.extension().map(|e| e.to_string_lossy().to_uppercase()).filter(|e| text_cols(e) <= 4).unwrap_or_default();
    ["╭─────╮ ".into(), format!("│{}╰╮", middle(sign, 5)), format!("│{}│", middle(&end, 6)), "╰──────╯".into()]
}

fn symbol(file: &File) -> char {
    match file.kind {
        Kind::Home => '\u{f02dc}',
        Kind::Trash if file.full => '\u{f0a79}',
        Kind::Trash => '\u{f0a7a}',
        Kind::Folder => '\u{f024b}',
        Kind::App => '\u{f08c6}',
        Kind::Document => '\u{f0219}',
        Kind::Text => '\u{f09ee}',
        Kind::Code => '\u{f022e}',
        Kind::Picture => '\u{f021f}',
        Kind::Music => '\u{f0223}',
        Kind::Video => '\u{f022b}',
        Kind::Archive => '\u{f05c4}',
        Kind::Other => '\u{f0214}',
    }
}

/// A name in at most two lines.
fn split(name: &str, cols: i32) -> Vec<String> {
    if text_cols(name) <= cols {
        return vec![name.into()];
    }
    let mut width = 0;
    let end = name.char_indices().find(|(_, c)| { width += char_cols(*c); width > cols }).map_or(name.len(), |(i, _)| i);
    // rather between two words
    let cut = name[..end].char_indices().filter(|(i, c)| *i > 0 && " -_.".contains(*c)).map(|(i, c)| if c == ' ' { i } else { i + c.len_utf8() }).next_back().filter(|i| *i * 2 > end).unwrap_or(end);
    vec![name[..cut].trim().into(), fit(name[cut..].trim(), cols)]
}

fn icon(file: &File, picked: bool, hot: bool, (w, h): (i32, i32), set: &Icons, look: &Look, fonts: &mut Fonts) -> Canvas {
    let t = &look.theme;
    let mut c = Canvas::new(w, h);
    if picked || hot {
        c.strength = if picked { 0.32 } else { 0.14 };
        c.round(px(1, 1, w - 2, h - 2), if look.frame.written() { 0 } else { 8 }, t.accent);
        c.strength = 1.0;
    }
    let size = set.size;
    let (left, top) = ((w - size) / 2, if set.names { PAD } else { (h - size) / 2 });
    let main: Rgb = match file.kind {
        Kind::Home | Kind::Trash | Kind::Folder => t.accent,
        Kind::App => t.accent2,
        _ => mix(t.dim, t.text, 0.7),
    };
    match (set.look, &file.picture) {
        (IconLook::Pictures, Some(picture)) => {
            let mut inner = Canvas::new(size, size);
            inner.fill(picture.to_vec());
            c.paste(&inner, left, top);
        }
        (IconLook::Symbols, _) => c.icon(fonts, symbol(file), (w / 2, top + size / 2), size, main),
        _ => {
            let (cell, lines) = ((size / 8, size / 4), drawing(file));
            for (row, line) in lines.iter().enumerate() {
                // the wallpaper doesn't show through; the frame goes through the middle of its letters
                let first = line.chars().take_while(|c| *c == ' ').count() as i32;
                let wide = text_cols(line.trim_end()) - first;
                let (from, to) = (if row == 0 { cell.1 / 2 } else { 0 }, if row == 3 { cell.1 / 2 } else { cell.1 });
                if file.kind != Kind::Home || row > 1 {
                    c.rect(px(left + first * cell.0 + cell.0 / 2, top + row as i32 * cell.1 + from, (wide - 1) * cell.0, to - from), t.surface);
                }
            }
            for (row, line) in lines.iter().enumerate() {
                let (mut x, y) = (left, top + row as i32 * cell.1);
                for ch in line.chars() {
                    // what tells them apart stands out
                    let own = ch.is_alphanumeric() || "≡═{}▲•♪►▒>_".contains(ch) && row > 0 && row < 3 && file.real();
                    // thin lines get lost on a wallpaper
                    for (dx, dy) in [(0, 0), (1, 0), (0, 1)].into_iter().take(if own { 1 } else { 3 }) {
                        c.letters(fonts, (x + dx, y + dy), &ch.to_string(), if own { t.accent } else { main }, own, cell);
                    }
                    x += char_cols(ch) * cell.0;
                }
            }
        }
    }
    if file.strange {
        let at = px(left + size - CW - 4, top - 2, CW + 6, CH);
        c.rect(at, t.alert);
        c.text(fonts, at.loc.x + 3, at.loc.y, "?", crate::theme::ink(t.alert), true);
    }
    if set.names {
        for (i, line) in split(&file.name, (w - 2 * PAD) / CW).iter().enumerate() {
            let (x, y) = ((w - text_cols(line) * CW) / 2, top + size + PAD + i as i32 * CH);
            if !picked {
                widgets::backing(&mut c, px(x, y, text_cols(line) * CW, CH), look);
            }
            c.text(fonts, x, y, line, t.text, picked);
        }
    }
    c
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(name: &str, kind: Kind, size: u64) -> File {
        File { path: format!("/d/{name}").into(), name: name.into(), kind, size, changed: None, command: None, strange: false, full: false, picture: None }
    }

    #[test]
    fn everything_has_its_place() {
        let slots = Slots::new(&Icons::default(), px(0, 0, 420, 420));
        assert_eq!(slots.many, (3, 3));
        let mut files: Vec<File> = (0..10).map(|i| file(&format!("f{i}"), Kind::Text, i)).collect();
        files[4].kind = Kind::Folder;
        let kept = read_kept("2 2 f0\n9 9 f1\n2 2 f2\n-1 0 f3\nx\n0 0\n1 1 with some spaces\n");
        assert_eq!(kept["with some spaces"], (1, 1));
        let places = arrange(&files, &kept, true, slots);
        // its own place, or the next that is free; the last one finds none
        assert_eq!((places[0], places[1], places[2], places[9]), (Some((2, 2)), Some((0, 0)), Some((0, 1)), None));
        assert_eq!(places.iter().flatten().collect::<HashSet<_>>().len(), 9);
        assert_eq!(arrange(&files, &kept, false, slots)[0], Some((0, 0)));
        sort(&mut files, IconOrder::Size);
        assert_eq!(files.iter().map(|f| f.name.as_str()).take(3).collect::<Vec<_>>(), ["f4", "f9", "f8"]);
        // back and forth, on both sides of the screen
        for side in [Side::Left, Side::Right] {
            let slots = Slots::new(&Icons { side, ..Default::default() }, px(30, 40, 1000, 700));
            for at in slots.all() {
                let r = slots.rect(at);
                assert_eq!(slots.at((r.loc.x + 3, r.loc.y + 3).into()), at);
            }
        }
    }

    #[test]
    fn names_and_drawings() {
        assert_eq!(split("short", 12), ["short"]);
        assert_eq!(split("a-long-name-of-a-file.txt", 12), ["a-long-name-", "of-a-file.t…"]);
        assert_eq!(split("Screenshot 2026", 12), ["Screenshot", "2026"]);
        assert_eq!(split("雪風雪風雪風雪風", 12), ["雪風雪風雪風", "雪風"]);
        for kind in [Kind::Home, Kind::Trash, Kind::Folder, Kind::App, Kind::Document, Kind::Text, Kind::Code, Kind::Picture, Kind::Music, Kind::Video, Kind::Archive, Kind::Other] {
            for name in ["x.png", "雪風", "", "a.verylongend", "Ünï.ÿ"] {
                assert!(drawing(&file(name, kind, 0)).iter().all(|l| text_cols(l) == 8), "{kind:?} {name}");
            }
        }
    }
}
