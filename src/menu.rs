//! What opens over everything: apps, windows, settings, power, and the small menus of the bar.

use std::{borrow::Cow, collections::HashMap, sync::Arc, time::Duration};

use smithay::{input::keyboard::{Keysym, ModifiersState}, utils::{Logical, Point}};

use crate::{
    apps::{self, App},
    canvas::{Canvas, Picture, Px, px},
    config::{AppIcons, AppsView, Config, Effect, LinesGo, Lists, Look, MenuAt, MenuMark, PowerLook, PowerView, WindowsOf, WindowsView},
    control::{self, TileStyle},
    drops::Act,
    frame, launch,
    motion::{Run, ease},
    panel::Panel,
    resets::Reset,
    share::What,
    signs,
    stats::filled,
    shell::Wm,
    text::{CH, CW, Fonts, fit, text_cols},
    theme::{ink, mix},
    typing::{Inks, Typed},
    ui::BarPart,
    ways::Way,
};

const HEAD: i32 = 50;
const PAD: i32 = 12;
/// the names in front of something to pull, in letters
const NAME: i32 = 18;
/// from the bar to a menu of it
const APART: i32 = 6;
/// how wide a power menu is that is a list
const POWER: i32 = 300;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Apps,
    Windows,
    Settings,
    Power,
    /// what was copied before
    Clips,
    /// what an app may see of the screen
    Share,
    /// looks for a picture or a folder
    Choose,
    /// belongs to something in the bar
    Drop(BarPart),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Power {
    Lock,
    Screen,
    Suspend,
    Hibernate,
    LogOut,
    Restart,
    Firmware,
    ShutDown,
    /// somebody else logs in, and nothing here is closed
    User,
}

impl Power {
    pub fn named(word: &str) -> Option<Self> {
        Some(match word {
            "lock" => Self::Lock,
            "screen" => Self::Screen,
            "suspend" => Self::Suspend,
            "hibernate" => Self::Hibernate,
            "logout" => Self::LogOut,
            "restart" => Self::Restart,
            "firmware" => Self::Firmware,
            "shutdown" => Self::ShutDown,
            "user" => Self::User,
            _ => return None,
        })
    }

    pub fn says(self) -> (&'static str, char) {
        match self {
            Self::Lock => ("Lock", '\u{f033e}'),
            Self::Screen => ("Screen off", '\u{f0d90}'),
            Self::Suspend => ("Suspend", '\u{f0904}'),
            Self::Hibernate => ("Hibernate", '\u{f0717}'),
            Self::LogOut => ("Log out", '\u{f0343}'),
            Self::Restart => ("Restart", '\u{f0709}'),
            Self::Firmware => ("Firmware", '\u{f061a}'),
            Self::ShutDown => ("Shut down", '\u{f0425}'),
            Self::User => ("Switch user", '\u{f0019}'),
        }
    }

    /// What is drawn for it when nothing but the letters of a drawing will do.
    fn drawn(self, set: &Lists) -> Option<String> {
        let own = set.power_signs.all()[self as usize];
        match set.power_look {
            PowerLook::Own if !own.is_empty() => Some(own.into()),
            PowerLook::Ascii | PowerLook::Own => Some(signs::TYPED[self as usize].into()),
            PowerLook::Lines => Some(signs::LINES[self as usize].into()),
            PowerLook::Runes => Some(signs::RUNES[self as usize].into()),
            PowerLook::Symbols => None,
        }
    }

    /// What is open would be gone.
    fn risky(self) -> bool {
        matches!(self, Self::LogOut | Self::Restart | Self::Firmware | Self::ShutDown)
    }
}

#[derive(Clone, PartialEq, Debug)]
pub enum Choice {
    Run(String),
    /// the same in a terminal
    RunIn(String),
    /// an app from the list, and how it starts
    App(String, String),
    /// into the clipboard
    Copy(String),
    /// an address
    Web(String),
    Window(u64),
    Power(Power),
    /// a setting and its new value
    Set(&'static str, String),
    /// the same, for the speakers and microphones
    Sound(&'static str, String),
    /// the same, for the account and the login screen
    Account(&'static str, String),
    /// all lines of a setting that can be there many times
    Lines(&'static str, Vec<String>),
    SaveTheme(String),
    /// a look to put on, or `save` and a name
    Look(String),
    Reset(Reset),
    EditConfig,
    /// a text that was copied before
    Clip(Arc<str>),
    /// one of them, or all
    Forget(Option<Arc<str>>),
    /// begins to remember them
    Remember,
    /// or nothing at all
    Share(Option<What>),
    /// something in a menu of the bar, which stays open
    Act(Act),
    /// the settings aren't needed any more
    Close,
    /// looks for a picture or a folder for this setting
    Browse(&'static str),
}

/// What a line looks like, and what it is good for.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Form {
    Line,
    /// a title for the lines below it
    Head,
    /// only to read
    Text,
    Switch(bool),
    /// percent; can be pulled. Its choice gets the new number.
    Slide(i32),
    /// seven days, and the column of today
    Week(Option<u8>),
    /// something is typed here, and its choice gets it
    Write,
    /// the same for a password
    Secret,
    /// one of many beside each other: on, off, or something that can only be done
    Tile(Option<bool>),
    /// the same with nothing but a name
    Button,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Item {
    pub form: Form,
    pub label: String,
    pub note: String,
    words: String,
    pub icon: char,
    /// an app has a tile: its name, its icon and what it is good for
    tile: Option<Tile>,
    pub choice: Choice,
    /// what there is to see about it: a press on its end, or with the other button
    pub more: Option<Act>,
    /// it is the first of its kind, with a little room above
    pub begins: bool,
}

#[derive(Clone, PartialEq, Debug)]
struct Tile {
    name: String,
    icon: String,
    sign: char,
}

impl Item {
    pub fn new(label: impl Into<String>, note: impl Into<String>, choice: Choice) -> Self {
        Self { form: Form::Line, label: label.into(), note: note.into(), words: String::new(), icon: ' ', tile: None, choice, more: None, begins: false }
    }

    pub fn act(form: Form, icon: char, label: impl Into<String>, note: impl Into<String>, act: Act) -> Self {
        Self { form, icon, ..Self::new(label, note, Choice::Act(act)) }
    }

    pub fn with_icon(self, icon: char) -> Self {
        Self { icon, ..self }
    }

    /// Other words it can be found by.
    pub fn found_by(self, words: String) -> Self {
        Self { words, ..self }
    }

    pub fn head(label: &str) -> Self {
        Self::act(Form::Head, ' ', label, "", Act::Nothing)
    }

    pub fn text(icon: char, label: impl Into<String>, note: impl Into<String>) -> Self {
        Self::act(Form::Text, icon, label, note, Act::Nothing)
    }

    fn can_be_marked(&self) -> bool {
        !matches!(self.form, Form::Head | Form::Text | Form::Week(_))
    }
}

/// A line of a menu, whose place in what is shown it is, and where it is in the picture.
type Row<'a> = (usize, Cow<'a, Item>, Px);

/// Lines left a list, or came to it.
struct Flow {
    run: Run,
    /// those that left, where they were
    gone: Vec<(Px, Item)>,
    /// how far each line that is seen now was from its place; nothing for new ones
    from: Vec<Option<(i32, i32)>>,
    /// what the menu took of the screen
    was: Px,
}

impl Flow {
    /// The way to the new places begins once the old lines are nearly gone.
    const TURN: f32 = 0.45;

    fn moved(&self, now: Duration) -> f32 {
        let t = self.run.at(now);
        ease(if self.gone.is_empty() { t } else { ((t - Self::TURN) / (1.0 - Self::TURN)).clamp(0.0, 1.0) })
    }

    /// How much of the line at this place among those that left is gone. One goes after the other.
    fn left(&self, n: usize, now: Duration) -> f32 {
        let from = 0.3 * n as f32 / self.gone.len().max(1) as f32;
        ((self.run.at(now) - from) / 0.35).clamp(0.0, 1.0)
    }
}

/// A text of which a part from 0 to 1 is gone; its other letters stay where they are.
fn worn(text: &str, gone: f32, how: LinesGo, magic: &[char]) -> String {
    if gone <= 0.0 || how == LinesGo::Slide {
        return text.into();
    }
    let all = text_cols(text).max(1) as f32;
    let mut at = 0;
    text.chars().flat_map(|ch| {
        let wide = crate::text::char_cols(ch).max(0) as usize;
        at += wide;
        // each letter has a moment of its own, always the same one
        let dice = (at as u32).wrapping_mul(0x9E37_79B9) >> 16;
        let since = match how {
            LinesGo::Wipe => gone - (1.0 - at as f32 / all) * 0.8,
            _ => gone - (dice % 100) as f32 / 100.0 * 0.6,
        };
        let instead = match since {
            s if s <= 0.0 => None,
            s if s < 0.25 && !magic.is_empty() => Some(magic[(dice as usize + (s * 40.0) as usize) % magic.len()]),
            _ => Some(' '),
        };
        std::iter::repeat_n(instead.unwrap_or(ch), if instead.is_some() { wide } else { 1 })
    }).collect()
}

impl Item {
    /// The line while it goes, or comes.
    fn worn(&self, gone: f32, how: LinesGo, magic: &[char]) -> Self {
        let part = |text: &str| worn(text, gone, how, magic);
        let half = gone > 0.5 && how != LinesGo::Slide;
        Self { label: part(&self.label), note: if half { String::new() } else { part(&self.note) }, icon: if half { ' ' } else { self.icon }, ..self.clone() }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Key {
    Type(char),
    Erase,
    EraseWord,
    Clear,
    /// all that was typed is marked
    All,
    /// the caret moves, and what it passes is marked
    Mark(To),
    Copy,
    Cut,
    Paste,
    Move(i32),
    Tab(i32),
    /// left or right
    Side(i32),
    /// the same by whole words
    Word(i32),
    Page(i32),
    Home,
    End,
    Delete,
    DeleteWord,
    Choose,
    /// what else there is about it
    More,
    Close,
}

/// Where a caret can go.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum To {
    Side(i32),
    Word(i32),
    Home,
    End,
}

impl Key {
    /// `latin`: what the key is on a Latin keyboard, so Ctrl+C is the same key everywhere.
    pub fn from(mods: ModifiersState, sym: Keysym, latin: Option<Keysym>) -> Option<Self> {
        let caret = |to: To| match to {
            to if mods.shift => Self::Mark(to),
            To::Side(by) => Self::Side(by),
            To::Word(by) => Self::Word(by),
            To::Home => Self::Home,
            To::End => Self::End,
        };
        let aside = |by: i32| caret(if mods.ctrl { To::Word(by) } else { To::Side(by) });
        if mods.ctrl && !mods.alt && !mods.logo {
            match latin.unwrap_or(sym) {
                Keysym::a => return Some(Self::All),
                Keysym::c | Keysym::Insert => return Some(Self::Copy),
                Keysym::x => return Some(Self::Cut),
                Keysym::v => return Some(Self::Paste),
                Keysym::u => return Some(Self::Clear),
                _ => {}
            }
        }
        Some(match sym {
            Keysym::Escape => Self::Close,
            Keysym::Menu => Self::More,
            Keysym::Return | Keysym::KP_Enter if mods.shift => Self::More,
            Keysym::Return | Keysym::KP_Enter => Self::Choose,
            Keysym::Up => Self::Move(-1),
            Keysym::ISO_Left_Tab => Self::Tab(-1),
            Keysym::Down => Self::Move(1),
            Keysym::Left => aside(-1),
            Keysym::Right => aside(1),
            Keysym::Tab => Self::Tab(if mods.shift { -1 } else { 1 }),
            Keysym::Home => caret(To::Home),
            Keysym::End => caret(To::End),
            Keysym::Insert if mods.shift => Self::Paste,
            Keysym::Delete if mods.ctrl => Self::DeleteWord,
            Keysym::Delete => Self::Delete,
            Keysym::Page_Up => Self::Page(-1),
            Keysym::Page_Down => Self::Page(1),
            Keysym::BackSpace if mods.ctrl => Self::EraseWord,
            Keysym::BackSpace => Self::Erase,
            _ if mods.ctrl || mods.alt || mods.logo => return None,
            _ => Self::Type(sym.key_char().filter(|c| !c.is_control())?),
        })
    }

    pub fn repeats(self) -> bool {
        !matches!(self, Self::Choose | Self::More | Self::Close | Self::Copy | Self::Cut)
    }

    /// What it means where nothing is written: Shift and Ctrl change nothing there.
    pub fn plain(self) -> Self {
        match self {
            Self::Word(by) | Self::Mark(To::Side(by) | To::Word(by)) => Self::Side(by),
            Self::Mark(To::Home) => Self::Home,
            Self::Mark(To::End) => Self::End,
            Self::DeleteWord => Self::Delete,
            key => key,
        }
    }
}

/// How long it takes to see that something else is below the pointer.
const SETTLES: Duration = Duration::from_millis(400);

pub struct Menu {
    pub kind: Kind,
    title: String,
    query: Typed,
    items: Vec<Item>,
    /// what matches the query, as places in `items`
    shown: Vec<usize>,
    /// the marked line, as a place in `shown`
    at: usize,
    top: usize,
    /// how many of them can be seen at once
    rows: usize,
    /// how many are beside each other, and how big each is
    cells: (i32, i32, i32),
    /// where each of them is, if they aren't all the same
    places: Vec<Px>,
    /// how wide a menu of the bar is
    wide: i32,
    /// how it was set up when it opened
    set: Lists,
    /// the line of the power menu that needs another press
    sure: Option<usize>,
    /// what was not made from what is typed
    base: usize,
    /// pictures of apps, as they come
    pub icons: launch::Icons,
    /// on screen, in pixels, with its frame
    pub rect: Px,
    /// what the frame takes of that on each side, and above and below
    rim: (i32, i32),
    /// how far down the lines begin
    head: i32,
    /// the part of the bar it hangs on
    anchor: Option<Px>,
    /// what opened it, to come from there
    pub button: Option<Px>,
    /// a line that is being pulled
    pulls: Option<usize>,
    /// the mouse is marking text
    marks: bool,
    /// what was where before the lines changed, and when that was
    before: (Vec<(Px, String)>, Duration),
    flow: Option<Flow>,
    pub picture: Picture,
    pub open: Run,
    /// shows how things come or go (true) while it is being chosen
    pub demo: Option<(Effect, Way, bool, Run)>,
    /// the mark on its way to `at`: from where in the whole list, to where
    glide: (Px, usize, Option<Run>),
    /// Alt, Ctrl and Super, as they were when it opened
    pub held: (bool, bool, bool),
    /// the settings are more than a list
    pub panel: Option<Box<Panel>>,
    /// where they stand, as they are a window
    pub stand: crate::own::Stand,
}

impl Menu {
    fn new(kind: Kind, title: &str, items: Vec<Item>, width: i32, look: &Look, screen: Px, open: Run) -> Self {
        let rim = frame::rim(look);
        let base = items.len();
        let mut menu = Self {
            kind, title: title.into(), query: Typed::default(), items, shown: Vec::new(), at: 0, top: 0, rows: 1, cells: (1, 1, 1), places: Vec::new(), wide: Self::DROP, set: look.lists.clone(),
            sure: None, base, icons: HashMap::new(),
            rect: px(0, 0, width, 0), rim, head: HEAD, anchor: None, button: None, pulls: None, marks: false, before: Default::default(), flow: None,
            picture: Picture::default(), open, demo: None, glide: (Px::default(), 0, None), held: Default::default(), panel: None, stand: Default::default(),
        };
        menu.search();
        menu.lay(width, screen);
        menu.still();
        menu
    }

    /// The mark is where it belongs, without a way there.
    fn still(&mut self) {
        self.glide = (self.cell(self.at), self.at, None);
    }

    fn cards(&self) -> bool {
        match self.kind {
            Kind::Power => self.set.power_view == PowerView::Row,
            Kind::Apps => self.set.apps_view == AppsView::Grid,
            Kind::Windows => self.set.windows_view == WindowsView::Pictures,
            _ => false,
        }
    }

    /// Finds its size, and its place on the screen.
    fn lay(&mut self, width: i32, screen: Px) {
        let room = (screen.size.w - 2 * PAD - 2 * self.rim.0, screen.size.h - 2 * PAD - 2 * self.rim.1);
        let (set, count) = (&self.set, self.items.len().max(1) as i32);
        let row = set.row;
        self.places.clear();
        self.head = if matches!(self.kind, Kind::Apps | Kind::Clips) || self.rim.1 == 0 { HEAD } else { PAD / 2 };
        let (w, h) = if let Some(panel) = &self.panel {
            panel.size
        } else if self.kind == Kind::Drop(BarPart::Control) {
            let w = (set.control.width.min(room.0) + CW - 1) / CW * CW;
            let (places, high) = control::lay(&self.items, &set.control, (PAD, w - 2 * PAD), row, room.1 - self.head - PAD);
            // what there is no room for at all can't be marked either
            self.places = places.into_iter().take_while(|r| r.loc.y + r.size.h <= (room.1 - self.head - PAD).max(row)).map(|r| px(r.loc.x, r.loc.y + self.head, r.size.w, r.size.h)).collect();
            self.shown.truncate(self.places.len());
            (self.cells, self.rows) = ((1, w, row), self.places.len().max(1));
            (w, self.head + high.min(room.1 - self.head - PAD) + PAD)
        } else if self.cards() {
            let inner = room.0 - 2 * PAD;
            self.head = match self.kind {
                Kind::Power if self.title.is_empty() => PAD,
                Kind::Power => PAD + CH + 10,
                Kind::Windows if self.rim.1 > 0 => PAD / 2,
                _ => HEAD,
            };
            // one of them fits in any case
            let tall = (room.1 - self.head - PAD).max(1);
            let (cols, wide, high) = match self.kind {
                Kind::Power => {
                    let least = if set.power_names { 124 } else { 0 };
                    let below = if set.power_names { 86 } else { 48 };
                    let cols = if set.power_columns == 0 { count } else { set.power_columns.min(count) };
                    let size = set.power_size.min(tall / ((count + cols - 1) / cols) - below).max(8);
                    // narrower where they wouldn't fit side by side
                    (cols, (size + 44).max(least).min(inner / cols).max(1), size + below)
                }
                Kind::Windows => {
                    let wide = set.windows_size.min(inner).min((tall - CH - 3 * PAD) * 16 / 9 + 2 * PAD).max(40);
                    let fit = (inner / wide).max(1);
                    // a few are in one row, more of them as a block
                    let cols = if count <= fit.min(5) { count } else { (count as f32).sqrt().ceil() as i32 + 1 };
                    (cols.min(fit), wide, (wide - 2 * PAD) * 9 / 16 + CH + 3 * PAD)
                }
                _ => {
                    let wide = (width.min(room.0) - 2 * PAD) / set.apps_columns;
                    (set.apps_columns, wide.max(1), set.apps_icon_size.min(wide).min(tall - CH - 34).max(8) + CH + 34)
                }
            };
            let most = (tall / high).max(1);
            let lines = if self.kind == Kind::Apps { (set.apps_rows * row / high).max(1) } else { (count + cols - 1) / cols }.min(most);
            self.cells = (cols, wide, high);
            self.rows = (cols * lines) as usize;
            (cols * wide + 2 * PAD, self.head + lines * high + if self.kind == Kind::Power { PAD } else { PAD / 2 })
        } else {
            let wanted = match self.kind { Kind::Apps => set.apps_rows, Kind::Clips => set.clips_rows.min(count.max(3)), _ => count };
            let rows = wanted.min((room.1 - self.head - PAD) / row).max(1);
            self.rows = rows as usize;
            let w = width.min(room.0);
            self.cells = (1, w, row);
            (w, self.head + rows * row + PAD / 2)
        };
        // whole letters, for the frames that are made of them
        let whole = |n: i32, one: i32| (n.max(1) + one - 1) / one * one;
        let (wide, high) = (whole(w, CW), whole(h, CH));
        if self.cells.0 == 1 && !self.cards() {
            self.cells.1 = wide - 2 * PAD;
        }
        if self.cards() && self.kind != Kind::Apps || self.head < HEAD && self.panel.is_none() {
            // in the middle of what the whole letters left
            let down = (high - h) / 2;
            self.head += down;
            self.places.iter_mut().for_each(|r| r.loc.y += down);
        }
        let (w, h) = (wide + 2 * self.rim.0, high + 2 * self.rim.1);
        let end = (screen.loc.x + screen.size.w, screen.loc.y + screen.size.h);
        let middle = (screen.loc.x + (screen.size.w - w) / 2, screen.loc.y + (screen.size.h - h) / 2);
        let (x, y) = match (self.anchor, self.place()) {
            (Some(a), _) => {
                let (along_x, along_y) = (a.loc.x + (a.size.w - w) / 2, a.loc.y + (a.size.h - h) / 2);
                let (x, y) = if a.size.w == 0 { (a.loc.x, a.loc.y) }
                    else if a.loc.y >= end.1 { (along_x, end.1 - h - APART) }
                    else if a.loc.x >= end.0 { (end.0 - w - APART, along_y) }
                    else if a.loc.x + a.size.w <= screen.loc.x { (screen.loc.x + APART, along_y) }
                    else { (along_x, screen.loc.y + APART) };
                (x.min(end.0 - w - APART).max(screen.loc.x + APART), y.min(end.1 - h - APART).max(screen.loc.y + APART))
            }
            (None, MenuAt::Top) => (middle.0, screen.loc.y + PAD),
            (None, MenuAt::Bottom) => (middle.0, end.1 - h - PAD),
            (None, MenuAt::Left) => (screen.loc.x + PAD, middle.1),
            (None, MenuAt::Right) => (end.0 - w - PAD, middle.1),
            // without a button there is nothing to hang on
            (None, MenuAt::Middle | MenuAt::Button) => middle,
        };
        self.rect = px(x, y, w, h);
    }

    fn place(&self) -> MenuAt {
        match self.kind {
            Kind::Apps => self.set.apps_at,
            Kind::Power => self.set.power_at,
            Kind::Windows => self.set.windows_at,
            Kind::Clips => self.set.clips_at,
            Kind::Drop(BarPart::Control) => self.set.control.at,
            _ => MenuAt::Middle,
        }
    }

    /// The power menu and the app menu can hang on their button, if there is one.
    pub fn hang_on(&mut self, button: Option<Px>, screen: Px) {
        if self.place() == MenuAt::Button && button.is_some() {
            (self.anchor, self.button) = (button, button);
            self.lay(if self.kind == Kind::Apps { self.set.apps_width } else { POWER }, screen);
            self.still();
        }
    }

    pub fn apps(all: Vec<App>, look: &Look, screen: Px, open: Run) -> Self {
        let set = &look.lists;
        let mut items = Vec::new();
        for a in launch::listed(all, look) {
            let tiles = set.apps_icons != AppIcons::Off || set.apps_view == AppsView::Grid;
            let tile = tiles.then(|| Tile { name: a.name.clone(), icon: a.icon.clone(), sign: launch::sign_of(&a.categories) });
            let note = if set.apps_notes && a.note != a.name { a.note.clone() } else { String::new() };
            let words: String = a.words().into();
            for (name, command) in a.more.iter().filter(|_| set.apps_more) {
                items.push(Item { words: words.clone(), tile: tile.clone(), ..Item::new(format!("{}: {name}", a.name), "", Choice::App(a.id.clone(), command.clone())) });
            }
            let at = items.len() - if set.apps_more { a.more.len() } else { 0 };
            items.insert(at, Item { words, tile, ..Item::new(a.name, note, Choice::App(a.id, a.command)) });
        }
        Self::new(Kind::Apps, "Apps", items, set.apps_width, look, screen, open)
    }

    /// The icons that are needed, and how big.
    pub fn wanted_icons(&self) -> Option<(Vec<String>, i32)> {
        if self.kind != Kind::Apps || self.set.apps_icons != AppIcons::Pictures {
            return None;
        }
        let mut names: Vec<String> = self.items.iter().filter_map(|i| i.tile.as_ref()).map(|t| t.icon.clone()).filter(|n| !n.is_empty()).collect();
        // the same one three times would be made three times at once
        let mut seen = std::collections::HashSet::new();
        names.retain(|n| seen.insert(n.clone()));
        Some((names, self.tile_size()))
    }

    pub fn tile_size(&self) -> i32 {
        if self.cards() { self.set.apps_icon_size.min(self.cells.1 - 8).min(self.cells.2 - CH - 34).max(8) } else { self.set.row - 12 }
    }

    /// All windows, the last used first, with the one before the current one marked.
    pub fn windows(wm: &Wm, look: &Look, screen: Px, open: Run) -> Self {
        let note = |w: &crate::shell::Win| if w.minimized { "hidden".into() } else { ((w.ws + 1) % 10).to_string() };
        let here = |w: &&crate::shell::Win| look.lists.windows_of == WindowsOf::All || w.ws == wm.ws;
        let items = wm.by_last_use().filter(here).map(|w| Item::new(w.name(look), note(w), Choice::Window(w.id)));
        let mut menu = Self::new(Kind::Windows, "Windows", items.collect(), look.lists.windows_width, look, screen, open);
        if wm.focused().is_some() {
            menu.step(1);
        }
        menu.still();
        menu
    }

    /// Texts that were copied before, the newest first.
    pub fn clips(items: Vec<Item>, look: &Look, screen: Px, open: Run) -> Self {
        Self::new(Kind::Clips, "Clipboard", items, look.lists.clips_width, look, screen, open)
    }

    /// Other lines for the same menu; what was typed stays, and the mark as far as it can.
    pub fn other(&mut self, items: Vec<Item>, look: &Look, now: Duration) {
        let (at, was) = (self.at, self.seen_rows());
        (self.base, self.items) = (items.len(), items);
        self.search();
        self.mark(at);
        self.flows(was, self.rect, look, now);
    }

    /// Whether what is typed looks for a line.
    fn sifts(&self) -> bool {
        matches!(self.kind, Kind::Apps | Kind::Clips)
    }

    pub fn share(title: String, choices: Vec<(String, String, Option<What>)>, look: &Look, screen: Px, open: Run) -> Self {
        let items = choices.into_iter().map(|(label, note, what)| Item::new(label, note, Choice::Share(what))).collect();
        Self::new(Kind::Share, &title, items, 640, look, screen, open)
    }

    pub fn power(look: &Look, screen: Px, open: Run) -> Self {
        let names: Vec<&str> = look.lists.power_labels.split(',').map(str::trim).collect();
        let item = |(n, power): (usize, Power)| {
            let (label, icon) = power.says();
            Item { icon, ..Item::new(names.get(n).copied().filter(|l| !l.is_empty()).unwrap_or(label), "", Choice::Power(power)) }
        };
        let items = look.lists.power_items.split_whitespace().filter_map(Power::named).filter(|p| *p != Power::User || crate::me::others()).enumerate().map(item).collect();
        // a list has a heading in any case
        let title = if look.lists.power_title.is_empty() && look.lists.power_view == PowerView::List { "Power".into() } else { filled(&look.lists.power_title) };
        Self::new(Kind::Power, &title, items, POWER, look, screen, open)
    }

    pub fn settings(panel: Panel, stand: crate::own::Stand, look: &Look, screen: Px, open: Run) -> Self {
        let mut menu = Self::new(Kind::Settings, "Settings", Vec::new(), 0, look, screen, open);
        (menu.panel, menu.stand) = (Some(Box::new(panel)), stand);
        menu.lay(0, screen);
        menu.keep_in(screen);
        menu
    }

    /// Hangs on the part of the bar at `anchor`.
    pub fn drop(part: BarPart, anchor: Px, (title, items): (String, Vec<Item>), look: &Look, screen: Px, open: Run) -> Self {
        let mut menu = Self::new(Kind::Drop(part), &title, items, Self::DROP, look, screen, open);
        if part != BarPart::Control || menu.place() == MenuAt::Button {
            (menu.anchor, menu.button) = (Some(anchor), Some(anchor));
        }
        menu.lay(Self::DROP, screen);
        // what can only be read is above the first line that can be marked
        menu.top = 0;
        menu.mark(menu.at);
        menu.still();
        menu
    }

    const DROP: i32 = 480;

    /// Shows what is there now, with the mark where it was.
    pub fn renew(&mut self, (title, items): (String, Vec<Item>), screen: Px, look: &Look, now: Duration) {
        if (&title, &items) == (&self.title, &self.items) {
            return;
        }
        let (was, before) = (self.laid(), (self.seen_rows(), self.rect));
        // whatever is marked stays marked, even if others came or went above it
        let marked = self.items.get(self.at).map(|i| (i.label.clone(), i.form == Form::Line));
        let (at, top, wrote) = (self.at, self.top, self.written().is_some());
        (self.title, self.items) = (title, items);
        self.shown = (0..self.items.len()).collect();
        self.lay(self.wide, screen);
        self.top = top.min(self.shown.len().saturating_sub(self.rows));
        let same = marked.and_then(|(label, _)| self.items.iter().position(|i| i.can_be_marked() && i.label == label));
        // a line to type into that just came is what the next key is for
        self.mark(self.written().filter(|_| !wrote).or(same).unwrap_or(at));
        if was != self.laid() {
            // two changes at once count as one
            if now.saturating_sub(self.before.1) >= SETTLES {
                self.before.0 = was;
            }
            self.before.1 = now;
        }
        self.flows(before.0, before.1, look, now);
    }

    /// Every line that can be seen, and where in the picture.
    fn seen_rows(&self) -> Vec<(Px, Item)> {
        (0..self.rows).filter_map(|row| Some((self.spot(row), self.item(self.top + row)?.clone()))).collect()
    }

    /// Lets lines go and come one by one, if this is still the same list, only shorter or longer.
    fn flows(&mut self, mut was: Vec<(Px, Item)>, rect: Px, look: &Look, now: Duration) {
        let rows = self.seen_rows();
        let many = was.len();
        let from: Vec<_> = rows.iter().map(|(at, item)| {
            let same = was.iter().position(|(_, i)| (&i.label, i.icon) == (&item.label, item.icon))?;
            let (old, _) = was.remove(same);
            Some((old.loc.x - at.loc.x, old.loc.y - at.loc.y))
        }).collect();
        let stayed = from.iter().flatten().count();
        if self.set.lines_go == LinesGo::Off || rows.len() == many || stayed == 0 {
            return;
        }
        let time = look.menu_time as u32 * if was.is_empty() { 2 } else { 5 } / 2;
        self.flow = Some(Flow { run: Run::new(now, time, look), gone: was, from, was: rect });
    }

    /// Where it is on the screen now, on its way to `rect`.
    pub fn shown(&self, now: Duration) -> Px {
        let (Some(flow), to) = (&self.flow, self.rect) else { return self.rect };
        // frames of letters grow by whole letters
        let (one, far) = (if self.rim.1 > 0 { CH } else { 1 }, flow.was.size.h - to.size.h);
        let left = (far as f32 * (1.0 - flow.moved(now)) / one as f32).round() as i32 * one;
        let part = if far == 0 { 0.0 } else { left as f32 / far as f32 };
        px(to.loc.x, to.loc.y + ((flow.was.loc.y - to.loc.y) as f32 * part).round() as i32, to.size.w, to.size.h + left)
    }

    /// The lines as they are to be painted, those that are leaving among them.
    fn painted(&self, magic: &[char], now: Duration) -> Vec<Row<'_>> {
        let how = self.set.lines_go;
        let mut out: Vec<Row> = self.shown.iter().enumerate().skip(self.top).take(self.rows).enumerate()
            .map(|(row, (place, i))| (place, Cow::Borrowed(&self.items[*i]), self.spot(row))).collect();
        let Some(flow) = &self.flow else { return out };
        let aside = |r: Px, gone: f32| if how == LinesGo::Slide { px(r.loc.x + (r.size.w as f32 * gone * gone) as i32, r.loc.y, r.size.w, r.size.h) } else { r };
        let there = flow.moved(now);
        for ((_, item, at), from) in out.iter_mut().zip(&flow.from) {
            match from {
                Some((x, y)) => at.loc += Point::from(((*x as f32 * (1.0 - there)).round() as i32, (*y as f32 * (1.0 - there)).round() as i32)),
                None => {
                    *item = Cow::Owned(item.worn(1.0 - there, how, magic));
                    *at = aside(*at, 1.0 - there);
                }
            }
        }
        let gone = flow.gone.iter().enumerate().map(|(n, (at, item))| (at, item, flow.left(n, now))).filter(|(.., gone)| *gone < 1.0);
        out.extend(gone.map(|(at, item, gone)| (usize::MAX, Cow::Owned(item.worn(gone, how, magic)), aside(*at, gone))));
        out
    }

    /// Becomes the menu of another part of the bar, at the same place.
    pub fn turn_into(&mut self, part: BarPart) {
        // it opened somewhere on the screen, and stays there
        self.anchor = self.anchor.or(Some(px(self.rect.loc.x, self.rect.loc.y, 0, 0)));
        self.kind = Kind::Drop(part);
        self.wide = self.set.control.width;
        self.query.clear();
        self.items.clear();
        self.shown.clear();
    }

    /// Marks what leads to this, right away.
    pub fn mark_way(&mut self, to: &Act) {
        let leads = |i: &Item| i.more.as_ref() == Some(to) || i.choice == Choice::Act(to.clone());
        self.mark(self.shown.iter().position(|i| leads(&self.items[*i])).unwrap_or(0));
        self.still();
    }

    /// Which line is where on the screen.
    fn laid(&self) -> Vec<(Px, String)> {
        let line = |row| Some((row, self.item(self.top + row)?.label.clone()));
        (0..self.rows).filter_map(line).map(|(row, label)| (Px::new(self.spot(row).loc + Point::from(self.inside()), self.spot(row).size), label)).collect()
    }

    /// Whether something would be lost for good through a click that was meant for the line that was here a moment ago,
    /// such as the second half of a double click.
    pub fn slipped(&self, at: Point<i32, Logical>, now: Duration) -> bool {
        let here = self.item(self.at).filter(|i| matches!(i.choice, Choice::Act(Act::ForgetSpot(_) | Act::ForgetThing(_))));
        here.is_some_and(|i| now.saturating_sub(self.before.1) < SETTLES && !self.before.0.iter().any(|(r, label)| r.contains(at) && *label == i.label))
    }

    /// Where what is in it begins on the screen.
    pub fn inside(&self) -> (i32, i32) {
        (self.rect.loc.x + self.rim.0, self.rect.loc.y + self.rim.1)
    }

    fn wide(&self) -> i32 {
        self.rect.size.w - 2 * self.rim.0
    }

    pub fn choose(title: &str, panel: Panel, look: &Look, screen: Px, open: Run) -> Self {
        let mut menu = Self::new(Kind::Choose, title, Vec::new(), 0, look, screen, open);
        menu.panel = Some(Box::new(panel));
        menu.lay(0, screen);
        menu
    }

    /// Whether the mouse pulls or marks something in it, wherever it goes.
    pub fn holds(&self) -> bool {
        self.pulls.is_some() || self.marks || self.panel.as_ref().is_some_and(|p| p.holds())
    }

    /// No part of a window that was dragged is out of reach.
    pub fn keep_in(&mut self, room: Px) {
        if let Some((x, y)) = self.stand.put {
            let most = (room.loc.x + room.size.w - self.rect.size.w, room.loc.y + room.size.h - self.rect.size.h);
            self.rect.loc = (x.min(most.0).max(room.loc.x), y.min(most.1).max(room.loc.y)).into();
        }
    }

    /// Shows the settings as they are now.
    pub fn refresh(&mut self, config: &Config, room: Px) {
        self.rim = frame::rim(&config.look);
        if let Some(panel) = &mut self.panel {
            panel.refresh(config, Self::less(room, self.rim));
            self.lay(0, room);
            self.keep_in(room);
        }
    }

    /// The room for what is in a frame.
    pub fn less(room: Px, rim: (i32, i32)) -> Px {
        px(room.loc.x + rim.0, room.loc.y + rim.1, room.size.w - 2 * rim.0, room.size.h - 2 * rim.1)
    }

    /// What was typed may be more than a name.
    fn made_of_query(&self) -> Vec<Item> {
        let (query, set) = (self.query.text(), &self.set);
        let query = query.trim();
        let line = |icon, label: String, note: &str, choice| Item { icon, ..Item::new(label, note, choice) };
        let run = |command: &str| [
            line('\u{f040a}', command.into(), "run", Choice::Run(command.into())),
            line('\u{f018d}', command.into(), "run in a terminal", Choice::RunIn(command.into())),
        ];
        if let Some(command) = query.strip_prefix('>').map(str::trim).filter(|_| set.apps_commands) {
            return if command.is_empty() { Vec::new() } else { run(command).into() };
        }
        let mut out: Vec<Item> = launch::sum(query).filter(|_| set.apps_sums).map(|is| line('\u{f00ec}', format!("= {is}"), "copy", Choice::Copy(is))).into_iter().collect();
        let unknown = || self.items.iter().all(|i| apps::rank(&i.label, &i.words, query).is_none());
        let asked = query.strip_prefix('?').map(str::trim);
        let words = asked.unwrap_or(query);
        if !set.apps_web.is_empty() && !words.is_empty() && (asked.is_some() || out.is_empty() && unknown()) {
            out.push(line('\u{f059f}', words.into(), "search the web", Choice::Web(launch::web(&set.apps_web, words))));
        }
        // a program without an entry of its own
        if set.apps_commands && asked.is_none() && unknown() && query.split_whitespace().next().is_some_and(apps::in_path) {
            // after the web, as many a word is a program, too: "kill bill"
            out.extend(run(query));
        }
        out
    }

    fn search(&mut self) {
        self.sure = None;
        if self.kind == Kind::Apps {
            self.items.truncate(self.base);
            let made = self.made_of_query();
            if !made.is_empty() || self.query.text().starts_with('>') && self.set.apps_commands {
                self.shown = (self.base..self.base + made.len()).collect();
                self.items.extend(made);
                (self.at, self.top) = (0, 0);
                return self.mark(0);
            }
        }
        let query = self.query.text();
        let mut hits: Vec<(u8, usize)> = self.items.iter().enumerate()
            .filter_map(|(i, item)| Some((apps::rank(&item.label, &item.words, &query)?, i)))
            .collect();
        // stable, so equal matches stay in their order
        hits.sort_by_key(|(rank, _)| *rank);
        self.shown = hits.into_iter().map(|(_, i)| i).collect();
        (self.at, self.top) = (0, 0);
        self.mark(0);
    }

    fn item(&self, line: usize) -> Option<&Item> {
        self.shown.get(line).map(|i| &self.items[*i])
    }

    /// Goes around at the ends.
    pub fn step(&mut self, by: i32) {
        let all = self.shown.len() as i32;
        let next = (1..=all).map(|n| (self.at as i32 + by + (n - 1) * by.signum()).rem_euclid(all) as usize);
        if let Some(line) = next.into_iter().find(|line| by != 0 && self.item(*line).is_some_and(Item::can_be_marked)) {
            self.mark(line);
        }
    }

    /// A line up or down, where there may be many beside each other.
    fn step_down(&mut self, by: i32) {
        if !self.places.is_empty() {
            let to = control::next(&self.places, self.at, by > 0, |i| self.item(i).is_some_and(Item::can_be_marked));
            return self.mark(to.unwrap_or(self.at));
        }
        let (cols, all) = (self.cells.0, self.shown.len() as i32);
        if cols == 1 || all <= cols {
            return self.step(by);
        }
        let (at, last) = (self.at as i32, (all - 1) / cols);
        let to = at + by * cols;
        self.mark(if to < 0 {
            // the last one in the same column
            (last * cols + at % cols - if last * cols + at % cols >= all { cols } else { 0 }) as usize
        } else if to < all { to as usize } else if at / cols < last { all as usize - 1 } else { (at % cols) as usize });
    }

    pub fn wheel(&mut self, by: i32) {
        match &mut self.panel {
            Some(panel) => panel.wheel(by),
            None => self.step_down(by),
        }
    }

    /// Marks this line, or the nearest one that can be.
    fn mark(&mut self, at: usize) {
        let at = at.min(self.shown.len().saturating_sub(1));
        let nearest = (0..self.shown.len()).filter(|i| self.item(*i).is_some_and(Item::can_be_marked)).min_by_key(|i| i.abs_diff(at));
        let was = std::mem::replace(&mut self.at, nearest.unwrap_or(at));
        if was != self.at {
            self.sure = None;
        }
        let cols = self.cells.0 as usize;
        let line = self.at / cols;
        self.top = (self.top / cols).clamp((line + 1).saturating_sub(self.rows / cols), line) * cols;
        // a title that is only one line away should be seen, too
        if self.at == self.top && self.top > 0 && self.item(self.top - 1).is_some_and(|i| i.form == Form::Head) {
            self.top -= 1;
        }
    }

    /// What was chosen, if this key chose something.
    pub fn key(&mut self, key: Key) -> Option<Choice> {
        if let Some(panel) = &mut self.panel {
            return panel.key(key);
        }
        let writes = self.writes();
        let key = if writes { key } else { key.plain() };
        match key {
            Key::Type(_) | Key::Erase | Key::EraseWord | Key::DeleteWord | Key::Clear | Key::All | Key::Word(_) | Key::Mark(_) | Key::Home | Key::End if writes => self.write(|line| { line.key(key); }),
            // the first letter of a choice, and again for the next one with it
            Key::Type(c) if self.kind == Kind::Power => {
                let begins = |line: &usize| self.item(*line).is_some_and(|i| i.label.to_lowercase().starts_with(c.to_ascii_lowercase()));
                let next = (self.at + 1..self.shown.len()).chain(0..=self.at).find(begins);
                if let Some(line) = next {
                    self.mark(line);
                }
            }
            Key::Delete => match self.item(self.at).map(|i| i.choice.clone()) {
                Some(Choice::Clip(text)) => return Some(Choice::Forget(Some(text))),
                _ => self.write(|line| { line.key(key); }),
            },
            Key::Move(by) => self.step_down(by),
            Key::Tab(by) => self.step(by),
            Key::Side(by) if self.cards() => self.step(by),
            Key::Side(by) => match self.item(self.at) {
                Some(Item { form: Form::Slide(now), choice, .. }) => return Self::slid(choice, now + 5 * by),
                Some(Item { form: Form::Tile(_) | Form::Button, .. }) => self.step(by),
                _ => self.write(|line| { line.key(key); }),
            },
            Key::Type(' ') if !self.places.is_empty() => return self.take(),
            Key::Page(by) => self.mark((self.at as i32 + by * self.rows as i32).max(0) as usize),
            Key::Choose => {
                // whatever is marked, this is what was typed for
                if let Some(at) = self.written().filter(|_| !self.query.is_empty()) {
                    self.mark(at);
                }
                return self.take();
            }
            _ => {}
        }
        None
    }

    /// The line that something is typed into.
    fn written(&self) -> Option<usize> {
        self.shown.iter().position(|i| matches!(self.items[*i].form, Form::Secret | Form::Write))
    }

    fn writes(&self) -> bool {
        self.sifts() || self.written().is_some()
    }

    /// Lets the user type, with this to begin with.
    pub fn ask_for_text(&mut self, before: &str) {
        self.query = Typed::new(before);
    }

    /// Changes what is typed, and looks for it.
    fn write(&mut self, change: impl FnOnce(&mut Typed)) {
        self.query.secret = self.written().is_some_and(|line| self.item(line).is_some_and(|i| i.form == Form::Secret));
        let before = self.query.text();
        change(&mut self.query);
        if self.sifts() && self.query.text() != before {
            self.search();
        }
    }

    /// What is marked where somebody writes.
    pub fn marked(&self) -> Option<String> {
        match &self.panel {
            Some(panel) => panel.marked(),
            None => self.query.marked(),
        }
    }

    /// The field that letters go to, if everybody may see them.
    pub fn writing(&mut self) -> Option<&mut Typed> {
        let open = self.writes() && !self.written().is_some_and(|line| self.item(line).is_some_and(|i| i.form == Form::Secret));
        match &mut self.panel {
            Some(panel) => panel.writing(),
            None => open.then_some(&mut self.query),
        }
    }

    /// What somebody writes here, for the tests.
    pub fn typed(&self) -> String {
        self.panel.as_ref().map_or(&self.query, |p| p.line_now()).text()
    }

    /// The word an input method is at.
    pub fn word(&mut self, word: &str, at: usize) {
        if let Some(panel) = &mut self.panel {
            panel.word(word, at);
        } else if self.writing().is_some() {
            self.write(|line| { line.set_word(word, at); });
        }
    }

    /// That word stays as it is.
    pub fn settle(&mut self) {
        let word = self.writing().map(|line| line.unsure()).unwrap_or_default();
        if !word.is_empty() {
            self.word("", 0);
            self.put(&word);
        }
    }

    /// Where on the screen somebody writes.
    pub fn caret(&mut self) -> Option<(i32, i32)> {
        let (left, top) = self.inside();
        self.writing().map(|line| (left + line.caret().0, top + line.caret().1))
    }

    /// Puts a text where somebody writes, in place of what is marked. It goes nowhere if nobody does.
    pub fn put(&mut self, text: &str) {
        if let Some(panel) = &mut self.panel {
            panel.put(text);
        } else if self.writes() {
            self.write(|line| line.put(text));
        }
    }

    /// A press on the text that is being written, at a pixel of the screen. The second one marks a word, the third one all of it.
    pub fn press_text(&mut self, x: i32, y: i32, times: u32) -> bool {
        let (left, top) = self.inside();
        let (x, y) = (x - left, y - top);
        if let Some(panel) = &mut self.panel {
            return panel.press_text((x, y), times);
        }
        let on_it = if self.sifts() { self.head == HEAD && (0..HEAD).contains(&y) } else {
            self.written().and_then(|line| line.checked_sub(self.top)).is_some_and(|row| row < self.rows && self.spot(row).contains((x, y)))
        };
        if on_it {
            self.query.press(x, times);
            self.marks = true;
        }
        on_it
    }

    fn slid(choice: &Choice, to: i32) -> Option<Choice> {
        let Choice::Act(act) = choice else { return None };
        Some(Choice::Act(act.at(to.clamp(0, 100))))
    }

    /// What there is to see about the marked line.
    pub fn more(&self) -> Option<Choice> {
        self.item(self.at)?.more.clone().map(Choice::Act)
    }

    /// A press on the marked line. Some things want a second one.
    fn take(&mut self) -> Option<Choice> {
        let choice = self.chosen();
        if let Some(Choice::Power(power)) = &choice && power.risky() && self.set.power_ask && self.sure != Some(self.at) {
            self.sure = Some(self.at);
            return None;
        }
        choice
    }

    /// What a press on the marked line means. On something to pull it is what its icon does.
    pub fn chosen(&self) -> Option<Choice> {
        let item = self.item(self.at).filter(|i| i.can_be_marked())?;
        match (&item.form, &item.choice) {
            (Form::Slide(_), Choice::Act(act)) => act.other().map(Choice::Act),
            (Form::Secret | Form::Write, Choice::Act(act)) => Some(Choice::Act(act.with(&self.query.text()))),
            (_, choice) => Some(choice.clone()),
        }
    }

    /// Where one of them is in the whole list, as if all of it could be seen.
    fn cell(&self, line: usize) -> Px {
        if let Some(place) = self.places.get(line) {
            return *place;
        }
        let ((cols, w, h), line) = (self.cells, line as i32);
        px(PAD + line % cols * w, self.head + line / cols * h, w, h)
    }

    /// How far down the list has gone.
    fn down(&self) -> i32 {
        self.top as i32 / self.cells.0 * self.cells.2
    }

    /// Where a line is in the picture; `row` counts from the top of what is shown.
    fn spot(&self, row: usize) -> Px {
        let r = self.cell(self.top + row);
        px(r.loc.x, r.loc.y - self.down(), r.size.w, r.size.h)
    }

    /// What can be pulled in a line, in whole letters.
    fn track(&self) -> Px {
        let from = PAD + 12 + 28 + NAME * CW + CW;
        let to = self.wide() - PAD - 12 - 6 * CW;
        px(from, 0, ((to - from) / CW).max(1) * CW, self.set.row)
    }

    /// The line at a pixel of the screen.
    pub fn line_at(&self, x: i32, y: i32) -> Option<usize> {
        let inside = self.inside();
        let at = (x - inside.0, y - inside.1);
        if let Some(panel) = &self.panel {
            return panel.at(at);
        }
        (0..self.rows).find(|row| self.spot(*row).contains(at)).map(|row| self.top + row)
            .filter(|line| self.item(*line).is_some_and(Item::can_be_marked))
    }

    /// The mouse is on this line, or on none of them.
    pub fn point_at(&mut self, line: Option<usize>) {
        match (&mut self.panel, line) {
            (Some(panel), _) => panel.point_at(line),
            (None, Some(line)) => self.mark(line),
            // a list always has a marked line
            (None, None) => {}
        }
    }

    /// A click on the marked line, at a pixel of the screen.
    pub fn click(&mut self, x: i32) -> Option<Choice> {
        let x = x - self.inside().0;
        if let Some(panel) = &mut self.panel {
            return panel.click(x);
        }
        if matches!(self.item(self.at)?.form, Form::Slide(_)) && x >= self.track().loc.x - CW {
            self.pulls = Some(self.at);
            return self.pull(x + self.inside().0);
        }
        let end = self.cell(self.at);
        if x >= end.loc.x + end.size.w - control::MORE - CW && let Some(more) = self.more() {
            return Some(more);
        }
        self.take()
    }

    /// The mouse went to a pixel of the screen while a button was down.
    pub fn pull(&mut self, x: i32) -> Option<Choice> {
        let x = x - self.inside().0;
        if let Some(panel) = &mut self.panel {
            return panel.pull(x);
        }
        if self.marks {
            self.query.point(x, true);
            return None;
        }
        let (track, Item { form: Form::Slide(now), choice, .. }) = (self.track(), self.item(self.pulls?)?) else { return None };
        let to = ((x - track.loc.x) * 100 / track.size.w).clamp(0, 100);
        if to == *now { None } else { Self::slid(choice, to) }
    }

    pub fn release(&mut self) {
        (self.pulls, self.marks) = (None, false);
        if let Some(panel) = &mut self.panel {
            panel.release();
        }
    }

    /// Paints it. Returns whether something in it is still moving.
    pub fn draw(&mut self, look: &Look, fonts: &mut Fonts, now: Duration) -> bool {
        if let Some(panel) = &mut self.panel {
            let (moving, what) = panel.prepare(look, now);
            let quiet = self.stand.parked.then_some(look.theme.line);
            self.picture.show((look.stamp, what, quiet), || {
                let inside = panel.paint(look, fonts, now);
                frame::framed(inside, &self.title, quiet, look, fonts)
            });
            return moving;
        }
        if self.glide.1 != self.at {
            self.glide = (self.mark_at(now), self.at, Some(Run::new(now, 130, look)));
        }
        let mut mark = self.mark_at(now);
        // it never leaves what can be seen
        let (first, last) = (self.cell(self.top), self.cell(self.top + self.rows - 1));
        mark.loc.y = mark.loc.y.clamp(first.loc.y, last.loc.y.max(first.loc.y)) - self.down();
        self.flow.take_if(|flow| flow.run.over(now));
        // painted aside, because it needs the rest of the menu to look at
        let mut picture = std::mem::take(&mut self.picture);
        let lines = self.painted(&if self.flow.is_some() { look.magic() } else { Vec::new() }, now);
        let texts: Vec<_> = lines.iter().map(|(place, item, at)| (place, item.form, item.icon, &item.label, &item.note, at.loc.x, at.loc.y)).collect();
        let high = self.shown(now).size.h;
        let place = (mark.loc.x, mark.loc.y, self.rect.size.w, high);
        let what = (look.stamp, self.query.state(), &self.title, self.at, place, texts, self.shown.len(), self.rows, self.icons.len(), self.sure);
        picture.show(what, || {
            let inside = self.paint(&lines, high - 2 * self.rim.1, mark, look, fonts);
            frame::framed(inside, &self.title, None, look, fonts)
        });
        drop(lines);
        self.picture = picture;
        self.flow.is_some() || self.glide.2.is_some_and(|run| !run.over(now))
    }

    fn mark_at(&self, now: Duration) -> Px {
        let (from, to, run) = self.glide;
        crate::render::between(from, self.cell(to), run.map_or(1.0, |run| run.eased(now)))
    }

    /// Where the pictures of the windows go, on the screen.
    pub fn pictures(&self) -> Vec<(u64, Px)> {
        if self.kind != Kind::Windows || !self.cards() {
            return Vec::new();
        }
        let (left, top) = self.inside();
        self.shown.iter().skip(self.top).take(self.rows).enumerate().filter_map(|(row, i)| {
            let Choice::Window(id) = self.items[*i].choice else { return None };
            let r = self.spot(row);
            Some((id, px(left + r.loc.x + PAD, top + r.loc.y + PAD, r.size.w - 2 * PAD, r.size.h - CH - 3 * PAD)))
        }).collect()
    }

    /// The sign, the rune or the picture of an app.
    fn paint_tile(&self, c: &mut Canvas, tile: &Tile, (x, y): (i32, i32), size: i32, look: &Look, fonts: &mut Fonts) {
        let (back, front) = launch::tile(&tile.name, &look.theme);
        let middle = (x + size / 2, y + size / 2);
        match (self.set.apps_icons, self.icons.get(&tile.icon)) {
            (AppIcons::Pictures, Some(Some(picture))) => c.paste(picture, x, y),
            (AppIcons::Signs, _) => c.icon(fonts, tile.sign, middle, size * 4 / 5, front),
            // it is on its way: something is there already, so that nothing moves when it comes
            (AppIcons::Pictures, None) if !tile.icon.is_empty() => c.round(px(x, y, size, size), self.round(size / 5), back),
            _ => launch::rune_tile(c, &tile.name, (x, y), size, self.round(size / 5), &look.theme, fonts),
        }
    }

    /// Frames of letters have no round corners, and then nothing in them has.
    fn round(&self, radius: i32) -> i32 {
        if self.rim.1 > 0 { 0 } else { radius }
    }

    /// What shows which one is meant.
    fn paint_mark(&self, c: &mut Canvas, at: Px, look: &Look, fonts: &mut Fonts) {
        let t = &look.theme;
        let radius = self.round(if self.cards() { 12 } else { 8 });
        match self.set.mark {
            MenuMark::Panel => c.round(at, radius, mix(t.surface, t.accent, 0.2)),
            MenuMark::Invert => c.round(at, radius, t.accent),
            MenuMark::Line if self.cards() => c.round(px(at.loc.x + at.size.w / 4, at.loc.y + at.size.h - 5, at.size.w / 2, 3), 1, t.accent),
            MenuMark::Line => c.round(px(at.loc.x, at.loc.y + 4, 3, at.size.h - 8), 1, t.accent),
            MenuMark::Letter => {
                let y = if self.cards() { at.loc.y + 4 } else { at.loc.y + (at.size.h - CH) / 2 };
                c.text(fonts, at.loc.x + if self.cards() { 6 } else { 0 }, y, &self.set.letter, t.accent, true);
            }
        }
    }

    fn paint(&self, lines: &[Row], high: i32, mark: Px, look: &Look, fonts: &mut Fonts) -> Canvas {
        let t = &look.theme;
        let w = self.wide();
        let mut c = frame::sheet(look, w, high);
        let bright = self.set.mark == MenuMark::Invert;
        let marked = if bright { t.accent } else { mix(t.surface, t.accent, 0.2) };
        // tiles that are filled hide what is behind them
        let tiled = |i: &Item| matches!(i.form, Form::Tile(_) | Form::Button);
        let backs = |c: &mut Canvas, fonts: &mut Fonts| for (_, item, r) in lines.iter().filter(|(_, i, _)| tiled(i)) {
            control::paint_back(c, fonts, item, *r, self.round(8), look);
        };
        let (style, on_tile) = (self.set.control.style, self.item(self.at).is_some_and(tiled));
        if on_tile && style == TileStyle::Letters && self.item(self.at).is_some_and(|i| i.form != Form::Button) {
            // inside its frame
            c.rect(px(mark.loc.x + CW / 2, mark.loc.y + CH / 2, mark.size.w - CW, mark.size.h - CH), mix(t.surface, t.accent, 0.2));
            backs(&mut c, fonts);
        } else if on_tile && style != TileStyle::Plain {
            backs(&mut c, fonts);
            c.ring(mark, self.round(8), 2, |_, _| if self.item(self.at).is_some_and(|i| i.form == Form::Tile(Some(true))) { t.text } else { t.accent });
        } else {
            if self.item(self.at).is_some_and(Item::can_be_marked) {
                self.paint_mark(&mut c, mark, look, fonts);
            }
            backs(&mut c, fonts);
        }
        let own = |place: usize| (!self.set.power_colors.is_empty()).then(|| self.set.power_colors.at(place as f32 / (self.items.len() - 1).max(1) as f32));
        if self.kind == Kind::Power && self.cards() {
            if !self.title.is_empty() {
                let title = fit(&self.title, (w - 2 * PAD) / CW);
                c.text(fonts, (w - text_cols(&title) * CW) / 2, self.head - CH - 2, &title, t.text, true);
            }
            for (place, item, r) in lines {
                let below = if self.set.power_names { 86 } else { 48 };
                let (on, middle, size) = (*place == self.at, r.loc.x + r.size.w / 2, (r.size.h - below).min(r.size.w - 8).max(8));
                let (label, front) = if self.sure == Some(*place) { ("Sure?", t.alert) } else { (item.label.as_str(), if on && bright { ink(t.accent) } else if on { t.text } else { t.dim }) };
                let top = if self.set.power_names { 29 } else { 24 };
                let icon = if self.sure == Some(*place) { t.alert } else if on && bright { ink(t.accent) } else { own(*place).unwrap_or(if on { t.accent } else { t.text }) };
                let at = (middle, r.loc.y + top + size / 2);
                match if let Choice::Power(power) = &item.choice { power.drawn(&self.set) } else { None } {
                    Some(drawing) => c.drawing(fonts, &drawing, at, size, |_| icon),
                    None => c.icon(fonts, item.icon, at, size, icon),
                }
                if self.set.power_names {
                    let label = fit(label, r.size.w / CW);
                    c.text(fonts, middle - text_cols(&label) * CW / 2, r.loc.y + top + size + 17, &label, front, on);
                } else if self.sure == Some(*place) {
                    c.text(fonts, middle - 5 * CW / 2, r.loc.y + r.size.h - CH - 2, "Sure?", t.alert, true);
                }
            }
            return c;
        }

        let (left, right, y) = (PAD + 12, w - PAD - 12, (HEAD - CH) / 2);
        if self.sifts() {
            c.icon(fonts, '\u{f0349}', (left + 9, HEAD / 2), 18, t.accent);
            let count = (0..self.shown.len()).filter(|i| self.item(*i).is_some_and(|i| !matches!(i.choice, Choice::Forget(_)))).count().to_string();
            let end = right - text_cols(&count) * CW;
            c.text(fonts, end, y, &count, t.dim, false);
            let inks = Inks { text: t.text, marked: mix(t.background, t.accent, 0.35), caret: t.accent };
            let x = self.query.paint(&mut c, fonts, (left + 32, y), (end - left) / CW - 5, &inks, true);
            if self.query.is_empty() && self.kind == Kind::Apps {
                c.text(fonts, x + 6, y, &fit(&crate::stats::filled(&self.set.apps_prompt), (end - x) / CW - 2), t.dim, false);
            }
        } else if self.head == HEAD {
            c.text(fonts, left, y, &fit(&self.title, (right - left) / CW), t.text, true);
        }
        if self.head == HEAD {
            c.rect(px(PAD, HEAD - 5, w - 2 * PAD, 1), t.line);
        }

        let query = if self.sifts() { self.query.text().trim().to_lowercase() } else { String::new() };
        // names begin at the same place, whether they have a picture or not
        let icons = self.items.iter().any(|i| i.icon != ' ');
        let icons = icons || !self.cards() && self.items.iter().any(|i| i.tile.is_some());
        if self.shown.is_empty() && !self.query.text().starts_with('>') {
            let says = match self.kind {
                Kind::Apps => format!("No app is called {}", self.query.text().trim()),
                Kind::Windows => "No window is open".into(),
                Kind::Clips if self.items.is_empty() => "Nothing was copied yet".into(),
                Kind::Clips => format!("Nothing you copied has {}", self.query.text().trim()),
                _ => String::new(),
            };
            let says = fit(&says, (right - left) / CW);
            let tall = high - self.head;
            c.text(fonts, (w - text_cols(&says) * CW) / 2, self.head + (tall - CH) / 2, &says, t.dim, false);
        }
        for (place, item, r) in lines {
            let (r, item) = (*r, item.as_ref());
            let (y, on) = (r.loc.y + (r.size.h - CH) / 2, *place == self.at && item.can_be_marked());
            // a line on its way out takes what it says along
            let aside = if self.cells.0 == 1 && self.places.is_empty() { r.loc.x - PAD } else { 0 };
            let (left, right) = (left + aside, right + aside);
            if tiled(item) {
                // all buttons of a row have names, or none of them
                let named = lines.iter().filter(|(_, i, s)| s.loc.y == r.loc.y && i.form == Form::Button).all(|(_, i, s)| control::named(i, s.size.w));
                control::paint(&mut c, fonts, item, r, (on, named), look);
                continue;
            }
            if self.cards() {
                let front = if on && bright { ink(t.accent) } else if on { t.text } else { t.dim };
                let room = r.size.w / CW - 1;
                if self.kind == Kind::Windows {
                    // the picture itself is a window, and drawn over this
                    let note = &item.note;
                    let label = fit(&item.label, (r.size.w - 2 * PAD) / CW - text_cols(note) - 1);
                    let y = r.loc.y + r.size.h - CH - PAD;
                    c.text(fonts, r.loc.x + PAD, y, &label, front, on);
                    c.text(fonts, r.loc.x + r.size.w - PAD - text_cols(note) * CW, y, note, if on && bright { front } else { t.accent }, true);
                } else {
                    let (size, label) = (self.tile_size(), fit(&item.label, room));
                    let at = (r.loc.x + (r.size.w - size) / 2, r.loc.y + 12);
                    match &item.tile {
                        Some(tile) => self.paint_tile(&mut c, tile, at, size, look, fonts),
                        None => c.icon(fonts, item.icon, (at.0 + size / 2, at.1 + size / 2), size * 4 / 5, if on && bright { front } else { t.accent }),
                    }
                    c.text(fonts, r.loc.x + (r.size.w - text_cols(&label) * CW) / 2, at.1 + size + 8, &label, front, on);
                }
                continue;
            }
            if item.form == Form::Head {
                let x = c.text(fonts, left, y, &item.label, t.accent, true);
                c.rect(px(x + CW, y + CH / 2, (right - x - CW).max(0), 1), t.line);
                continue;
            }
            if let Form::Week(today) = item.form {
                // in the middle, and the names of the days stand back
                let x = (w - 26 * CW) / 2;
                if let Some(column) = today {
                    c.round(px(x + column as i32 * 4 * CW - 6, r.loc.y + 3, 2 * CW + 12, r.size.h - 6), self.round(6), t.accent);
                }
                let names = item.label.starts_with(|c: char| c.is_alphabetic());
                c.text(fonts, x, y, &item.label, if names { t.dim } else { t.text }, false);
                if let Some(column) = today {
                    let day: String = item.label.chars().skip(column as usize * 4).take(2).collect();
                    c.rect(px(x + column as i32 * 4 * CW, y, 2 * CW, CH), t.accent);
                    c.text(fonts, x + column as i32 * 4 * CW, y, &day, ink(t.accent), true);
                }
                continue;
            }
            let tiles = self.items.iter().any(|i| i.tile.is_some());
            let (from, size) = (left + if tiles { self.tile_size() + 12 } else if icons { 28 } else { 0 }, if tiles { self.tile_size() } else { 18 });
            let lit = on && bright;
            let sure = self.sure == Some(*place);
            let front = if lit { ink(t.accent) } else if sure { t.alert } else if item.form == Form::Text { t.dim } else { t.text };
            if let Some(tile) = &item.tile {
                self.paint_tile(&mut c, tile, (left, r.loc.y + (r.size.h - size) / 2), size, look, fonts);
            } else if item.icon != ' ' {
                let (at, hue) = ((left + size / 2, r.loc.y + r.size.h / 2), if item.form == Form::Text { t.dim } else if lit || sure { front } else { own(*place).filter(|_| self.kind == Kind::Power).unwrap_or(t.accent) });
                // a drawing of many letters would be nothing but dots here
                match if let Choice::Power(power) = &item.choice { power.drawn(&self.set) } else { None } {
                    Some(sign) if text_cols(&sign) <= 2 => c.drawing(fonts, &sign, at, 22, |_| hue),
                    Some(_) => c.drawing(fonts, signs::letters(item.icon).unwrap_or("·"), at, 22, |_| hue),
                    None => c.icon(fonts, item.icon, at, 18, hue),
                }
            }
            if let Form::Slide(level) = item.form {
                c.text(fonts, from, y, &fit(&item.label, NAME), front, on);
                let track = self.track();
                let cells = track.size.w / CW;
                let full = (level * cells + 50) / 100;
                let bar = |ch: char, n: i32| ch.to_string().repeat(n.max(0) as usize);
                let quiet = !item.note.is_empty();
                let x = c.text(fonts, track.loc.x, y, &bar('■', full), if lit { front } else if quiet { t.dim } else { t.accent }, false);
                c.text(fonts, x, y, &bar('·', cells - full), if lit { front } else { t.dim }, false);
                let says = if quiet { item.note.clone() } else { format!("{level}%") };
                c.text(fonts, right - text_cols(&says) * CW, y, &says, if lit { front } else if quiet { t.dim } else { t.text }, on);
                continue;
            }
            if matches!(item.form, Form::Secret | Form::Write) {
                let x = c.text(fonts, from, y, &item.label, front, on) + CW;
                c.rect(px(x, y + CH + 2, right - x, 1), if lit { front } else { t.accent });
                let inks = Inks { text: front, marked: mix(if lit { t.accent } else { t.surface }, if lit { front } else { t.accent }, 0.35), caret: if lit { front } else { t.accent } };
                self.query.paint(&mut c, fonts, (x, y), (right - x) / CW, &inks, false);
                continue;
            }
            let switch = match item.form { Form::Switch(true) => "[■]", Form::Switch(false) => "[ ]", _ => "" };
            let end = if switch.is_empty() { right } else {
                let x = right - text_cols(switch) * CW;
                c.text(fonts, x, y, switch, if lit { front } else if item.form == Form::Switch(true) { t.accent } else { t.dim }, true);
                x - CW
            };
            let note = fit(&item.note, (end - from) / CW / 2);
            let label = fit(if sure { "Sure?" } else { &item.label }, (end - from - text_cols(&note) * CW - 24) / CW);
            c.text(fonts, from, y, &label, front, on);
            // the letters that were typed
            if let Some(at) = label.to_lowercase().find(&query).filter(|_| !query.is_empty())
                && let (Some(before), Some(hit)) = (label.get(..at), label.get(at..at + query.len()))
            {
                let x = from + text_cols(before) * CW;
                c.rect(px(x, y, text_cols(hit) * CW, CH), if on { marked } else { t.surface });
                c.text(fonts, x, y, hit, if lit { front } else { t.accent }, true);
            }
            if !note.is_empty() && item.form == Form::Text {
                c.text(fonts, end - text_cols(&note) * CW, y, &note, t.text, false);
            } else if !note.is_empty() {
                let wide = text_cols(&note) * CW + 14;
                c.round(px(end - wide, y - 1, wide, CH + 2), self.round(6), if lit { front } else if on { t.accent } else { t.raised });
                c.text(fonts, end - wide + 7, y, &note, if lit { t.accent } else if on { ink(t.accent) } else { t.text }, on);
            }
        }
        // where this page is in the whole list
        if self.shown.len() > self.rows {
            // lines, of which each may have many
            let (cols, _, high) = self.cells;
            let (all, seen) = ((self.shown.len() as i32 + cols - 1) / cols, self.rows as i32 / cols);
            let tall = seen * high;
            let size = (tall * seen / all).max(24).min(tall);
            let from = self.top as i32 / cols * (tall - size) / (all - seen).max(1);
            c.round(px(w - 8, self.head + from, 4, size), 2, t.dim);
        }
        c
    }

    /// What it says, line by line, each with its middle on screen; the first is the search or the title.
    pub fn lines(&self) -> Vec<(i32, i32, String)> {
        let head = if self.sifts() { format!("> {}", self.query.text()) } else { self.title.clone() };
        let (left, top) = self.inside();
        let at = |r: Px| (left + r.loc.x + r.size.w / 2, top + r.loc.y + r.size.h / 2);
        let mut out = vec![(self.rect.loc.x + self.rect.size.w / 2, if self.head == HEAD { top + HEAD / 2 } else { self.rect.loc.y + CH / 2 }, head)];
        if let Some(panel) = &self.panel {
            out.extend(panel.lines().into_iter().map(|(x, y, text)| (left + x, top + y, text)));
        }
        for (row, (place, i)) in self.shown.iter().enumerate().skip(self.top).take(self.rows).enumerate() {
            let (item, (x, y)) = (&self.items[*i], at(self.spot(row)));
            let sign = match item.form {
                Form::Head => '#',
                Form::Text | Form::Week(_) => ' ',
                _ if place == self.at => '*',
                _ => '-',
            };
            let state = match item.form {
                Form::Switch(on) => if on { "on".into() } else { "off".into() },
                Form::Tile(Some(on)) => if on { "[on]".into() } else { "[off]".into() },
                Form::Secret => "•".repeat(self.query.text().chars().count()),
                Form::Write => self.query.text(),
                Form::Week(Some(day)) => format!("today {day}"),
                Form::Slide(level) => {
                    let track = self.track();
                    format!("{level}% {} {}", left + track.loc.x, track.size.w)
                }
                _ => String::new(),
            };
            let sure = "Sure?".to_string();
            let says = [if self.sure == Some(place) { &sure } else { &item.label }, &item.note, &state].into_iter().filter(|s| !s.is_empty()).cloned().collect::<Vec<_>>().join(" ");
            out.push((x, y, format!("{sign} {says}").trim_end().into()));
        }
        out
    }

    #[cfg(test)]
    fn labels(&self) -> Vec<&str> {
        self.shown.iter().map(|i| self.items[*i].label.as_str()).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn screen() -> Px {
        px(0, 40, 1920, 1040)
    }

    fn now() -> Run {
        Run::new(Duration::ZERO, 0, &Look::default())
    }

    fn menu(n: usize) -> Menu {
        let item = |i| Item::new(format!("app {i}"), "", Choice::Window(i as u64));
        Menu::new(Kind::Apps, "Apps", (0..n).map(item).collect(), 600, &Look::default(), screen(), now())
    }

    #[test]
    fn typing_moving_choosing() {
        let mut m = menu(40);
        m.key(Key::Move(-1));
        assert_eq!(m.chosen(), Some(Choice::Window(39)));
        assert_eq!(m.top, 28);
        m.key(Key::Move(1));
        assert_eq!((m.at, m.top), (0, 0));
        for _ in 0..4 {
            m.key(Key::Page(1));
        }
        assert_eq!(m.at, 39);
        for c in "app 7".chars() {
            m.key(Key::Type(c));
        }
        assert_eq!(m.labels(), ["app 7"]);
        assert_eq!(m.key(Key::Choose), Some(Choice::Window(7)));
        m.key(Key::Type('x'));
        assert_eq!(m.key(Key::Choose), None);
        m.key(Key::Move(1));
        m.key(Key::Erase);
        assert_eq!(m.labels(), ["app 7"]);
        m.key(Key::Clear);
        assert_eq!(m.shown.len(), 40);
    }

    #[test]
    fn lines_under_the_mouse() {
        let mut m = menu(40);
        m.key(Key::Move(-1));
        let (x, y) = (m.rect.loc.x, m.rect.loc.y);
        assert_eq!(m.line_at(x + 50, y + HEAD), Some(28));
        assert_eq!(m.line_at(x + 50, y + HEAD - 1), None);
        assert_eq!(m.line_at(x, y + HEAD), None);
        assert_eq!(m.line_at(x + 50, y + m.rect.size.h - 1), None);
        assert_eq!(menu(1).line_at(x + 50, y + HEAD + 34), None);
        assert_eq!(menu(0).chosen(), None);
    }

    /// Any menu on any screen has to be drawable, also while the mark is between two lines.
    #[test]
    fn draws_everywhere() {
        let (look, mut fonts) = (Look::default(), Fonts::load("").unwrap());
        for screen in [px(0, 0, 320, 200), screen()] {
            for mut m in [Menu::power(&Look::default(), screen, now()), menu(0), menu(3), menu(400)] {
                for c in "İp".chars() {
                    m.key(Key::Type(c));
                    m.draw(&look, &mut fonts, Duration::ZERO);
                }
                m.key(Key::Clear);
                m.key(Key::Move(-1));
                for ms in [0, 20, 60, 500] {
                    m.draw(&look, &mut fonts, Duration::from_millis(ms));
                }
                assert!(!m.draw(&look, &mut fonts, Duration::from_secs(5)));
            }
        }
    }
}
