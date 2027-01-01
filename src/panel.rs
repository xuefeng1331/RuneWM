//! The settings: a page for each kind of thing. Every value can be picked, turned, typed or pulled with the mouse, and shows at once.

use std::{cell::RefCell, collections::HashMap, path::{Path, PathBuf}, time::Duration};

use crate::{
    apps,
    art::{self, noise},
    browse::{Browse, Want},
    canvas::{self, Canvas, Px, px},
    config::{Config, Look},
    display::{self, Mode, Screen},
    frame,
    keys,
    lists::{self, Choices},
    looks,
    menu::{Choice, Key},
    motion::{Run, lerp},
    notes::wrap,
    resets::{self, Reset},
    settings::{self, List, PAGES, Setting, What},
    me::Me,
    sound::Sound,
    stats::clock,
    text::{CH, CW, Fonts, Rgb, char_cols, fit, text_cols},
    theme::{self, ink, mix},
    typing::{Inks, Typed},
};

/// a line without a description
const ROW: i32 = 34;
const HEAD: i32 = 58;
const PAD: i32 = 12;
/// the part of a line that changes the setting
const CONTROL: i32 = 340;
const BUTTON: i32 = 28;
/// from the edge of a field to its text
const FIELD: i32 = 9;
/// where a number is written, right of its track
const COUNT: i32 = 104;
/// one line of a list to pick from
const PICK: i32 = 28;
/// how high a folder is
const FOLDER: i32 = 36;
/// a small picture in a line
const THUMB: i32 = 26;
/// in a list: a picture that isn't in it
const OTHER: &str = "\0other";
/// `Row::Mix`
const MIXES: [(&str, f32); 3] = [("Hue", 360.0), ("Strength", 100.0), ("Light", 100.0)];
/// programs for what isn't the job of a window manager; the first that is there gets a button
const OTHERS: [(&str, &[(&str, &str)]); 3] = [
    ("Wi-Fi and network", &[("nm-connection-editor", ""), ("plasma-open-settings", "kcm_networkmanagement"), ("nmtui", "terminal"), ("iwgtk", "")]),
    ("Bluetooth", &[("blueman-manager", ""), ("overskride", ""), ("plasma-open-settings", "kcm_bluetooth"), ("bluetui", "terminal")]),
    ("Printers", &[("system-config-printer", ""), ("plasma-open-settings", "kcm_printer_manager")]),
];

/// A picture for the gallery.
enum Small {
    Coming,
    Wrong,
    Is(Canvas),
}

/// The same picture has other pixels on a screen with another scale.
fn zoom() -> i32 {
    (canvas::zoom() * 100.0) as i32
}

#[derive(Clone, Debug, PartialEq)]
enum Row {
    /// what the lines below are, and a word about them; it can't be marked
    Head(&'static str, &'static str),
    One(&'static Setting),
    /// one of many, by its place
    Line(&'static Setting, usize),
    Add(&'static Setting),
    /// keys, and what they do
    Bind(String, String),
    /// hue, saturation and lightness of the colour that is being mixed
    Mix(usize),
    SaveTheme,
    File,
    /// something else that opens
    Open(&'static str, String),
    /// only to be read
    Fact(&'static str, String),
    /// some of the looks or wallpapers beside each other, from this one on
    Looks(usize),
    /// there are this many pictures, and only the first ones are seen
    AllPapers(usize),
    /// out of this folder
    Up,
    SaveLook,
    /// the look before this one
    LookBack,
    /// this many more were found, but only runesmiths see them
    Hidden(usize),
    /// there is nothing here, and why
    Nothing(&'static str),
}

impl Row {
    fn can_be_marked(&self) -> bool {
        !matches!(self, Self::Head(..) | Self::Fact(..) | Self::Nothing(_))
    }
}

/// Things the mouse can do something with; the number is a place in `rows`.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Spot {
    Page(usize),
    Row(usize),
    Less(usize),
    More(usize),
    Track(usize),
    Field(usize),
    Press(usize),
    Remove(usize),
    /// what a shortcut does
    What(usize),
    /// back to what it was at first: opens the list of what can go back
    Reset,
    /// a line of the open list
    Pick(usize),
    /// a switch at the top, by the key of its setting
    Top(&'static str),
    /// one of the looks
    Look(usize),
    /// takes a picture out of the gallery
    Away(usize),
    /// takes what was clicked, or this folder
    Take,
    Search,
    /// closes the window
    Close,
}

/// How pictures look and where they are stands beside them in the gallery, not further down.
const WITH_PAPERS: [&str; 3] = ["wallpaper_as", "picture", "picture_folder"];

/// Text that is being typed, for the marked line.
struct Edit {
    line: Typed,
    /// what a shortcut does, not its keys
    what: bool,
    /// nothing was typed yet
    fresh: bool,
    /// there is a sign at the end that closes the list again
    lists: bool,
}

impl Edit {
    fn new(text: &str, what: bool) -> Self {
        Self { line: Typed::new(text), what, fresh: true, lists: false }
    }

    /// All of it is marked, so the first letter takes its place.
    fn whole(text: &str, lists: bool) -> Self {
        let mut new = Self { lists, ..Self::new(text, false) };
        new.line.mark_all();
        new
    }
}

/// The list under a field: what there is to pick from.
struct Pick {
    all: Choices,
    /// what fits to what was typed, as places in `all`
    shown: Vec<usize>,
    /// the marked line, as a place in `shown`; without one, what was typed counts
    at: Option<usize>,
    top: usize,
    /// the letters that were typed to get to a line, where nothing can be written
    begins: String,
    /// what each line does if this is the list of what can go back; nothing leaves all as it is
    resets: Vec<Option<Reset>>,
    open: Option<Run>,
}

impl Pick {
    const MOST: usize = 9;

    fn look_for(&mut self, text: &str) {
        let text = text.trim().to_lowercase();
        self.shown = (0..self.all.len()).filter(|i| text.is_empty() || [&self.all[*i].0, &self.all[*i].1].iter().any(|t| t.to_lowercase().contains(&text))).collect();
        self.at = None;
        self.top = 0;
    }

    fn step(&mut self, by: i32) {
        let many = self.shown.len() as i32;
        if many > 0 {
            let at = self.at.map_or(if by > 0 { 0 } else { many - 1 }, |at| (at as i32 + by).rem_euclid(many));
            self.mark(at as usize);
        }
    }

    fn page(&mut self, by: i32) {
        if !self.shown.is_empty() {
            self.mark((self.at.unwrap_or(0) as i32 + by * Self::MOST as i32).clamp(0, self.shown.len() as i32 - 1) as usize);
        }
    }

    /// Goes to the next line that begins with what was typed, or at least has it in it.
    fn jump(&mut self, letter: char) {
        let letter = letter.to_lowercase().to_string();
        let find = |text: &str, from: usize| {
            let says = |line: &usize| self.all[self.shown[*line]].1.to_lowercase();
            let around = || (0..self.shown.len()).map(|n| (n + from) % self.shown.len());
            around().find(|line| says(line).starts_with(text)).or_else(|| around().find(|line| says(line).contains(text)))
        };
        let more = format!("{}{letter}", self.begins);
        // the same letter again is the next line with it, and one that leads nowhere begins anew
        let next = self.at.map_or(0, |at| at + 1);
        let (begins, at) = match find(&more, self.at.unwrap_or(0)).filter(|_| more != letter) {
            Some(at) => (more, Some(at)),
            None => (letter.clone(), find(&letter, next)),
        };
        self.begins = begins;
        if let Some(at) = at {
            self.mark(at);
        }
    }

    fn mark(&mut self, at: usize) {
        self.at = Some(at);
        self.top = self.top.clamp((at + 1).saturating_sub(Self::MOST), at);
    }
}

pub struct Panel {
    config: Config,
    /// how everything is at first, with the colours of this theme
    usual: Config,
    modes: Vec<Mode>,
    themes: Vec<String>,
    fonts: Vec<String>,
    facts: Vec<(&'static str, String)>,
    sound: Sound,
    me: Me,
    /// what the gallery of this page shows, ours first: whole looks, or wallpapers
    looks: Vec<String>,
    /// so many of them are ours
    ours: usize,
    /// which of them is on, and which is marked
    worn: Option<usize>,
    look: usize,
    /// not only the first pictures of the user
    all: bool,
    /// small pictures of them, painted when they are seen
    small: RefCell<HashMap<(String, i32), Small>>,
    /// pictures that have to be made smaller first, and how small
    wanted: RefCell<Vec<(String, (i32, i32))>>,
    /// what was looked up already
    lists: RefCell<HashMap<List, Choices>>,
    /// the app that was in front, for a rule about it
    app: String,
    /// it looks for a picture, and has no settings in it
    browse: Option<Browse>,
    page: usize,
    query: Typed,
    /// the search was clicked, so the arrows are for it
    seeks: bool,
    /// the mouse is marking text
    marks: bool,
    rows: Vec<Row>,
    at: usize,
    top: usize,
    edit: Option<Edit>,
    pick: Option<Pick>,
    /// a shortcut waits for its keys: the ones it had, and what it does
    listen: Option<(Option<String>, String)>,
    /// a colour is being mixed; hue and strength are kept, because grey has none
    mixing: Option<(&'static Setting, [f32; 3])>,
    /// the line whose track the mouse holds
    pulls: Option<usize>,
    /// what went wrong, or what else changed
    says: Option<(String, bool)>,
    pub size: (i32, i32),
    spots: Vec<(Px, Spot)>,
    hot: Option<Spot>,
    /// another number each time something here changes
    pub stamp: u64,
    /// the mark on its way, in pixels from the first line of the page
    glide: (f32, f32, Option<Run>),
    /// a new page writes itself
    turn: Option<Run>,
    turned: bool,
}

/// What the window has to know about the computer.
#[derive(Default)]
pub struct Around {
    pub modes: Vec<Mode>,
    pub fonts: Vec<String>,
    /// a name and what it is, only to be read
    pub facts: Vec<(&'static str, String)>,
    /// the app in front
    pub app: String,
}

fn quoted(value: &str) -> String {
    if value.trim() == value { value.into() } else { format!("\"{value}\"") }
}

impl Panel {
    pub fn new(config: &Config, around: Around, room: Px) -> Self {
        Self::with(config, around, None, room)
    }

    /// The window that looks for a picture or a folder.
    pub fn browsing(config: &Config, browse: Browse, room: Px) -> Self {
        Self::with(config, Around::default(), Some(browse), room)
    }

    fn with(config: &Config, around: Around, browse: Option<Browse>, room: Px) -> Self {
        let size = Self::fits(config, browse.is_some(), room);
        let Around { modes, fonts, facts, app } = around;
        let mut panel = Self {
            config: config.clone(), usual: usual(config), modes, themes: theme::all(), fonts, facts, sound: Sound::default(), me: Me::default(), lists: Default::default(), app, browse,
            looks: Vec::new(), ours: 0, worn: None, look: 0, all: false, small: Default::default(), wanted: Default::default(),
            page: 0, query: Typed::default(), seeks: false, marks: false, rows: Vec::new(), at: 0, top: 0,
            edit: None, pick: None, listen: None, mixing: None, pulls: None, says: None, size, spots: Vec::new(), hot: None,
            stamp: 0, glide: (0.0, 0.0, None), turn: None, turned: false,
        };
        panel.looked();
        panel.fill();
        panel.mark_look(panel.worn.unwrap_or(0));
        panel.stay();
        panel
    }

    /// The room for the keys of a shortcut: three to hold, and one to press.
    const KEYS: i32 = 4 * (5 * CW + 12) + 15;

    fn fits(config: &Config, browses: bool, room: Px) -> (i32, i32) {
        // whole letters, for the frames that are made of them
        let whole = |n: i32, one: i32| (n / one * one).max(1);
        let (wide, high) = if browses { (900, 620) } else { (config.panel_width, config.panel_height) };
        (whole(wide.min(room.size.w - 2 * PAD), CW), whole(high.min(room.size.h - 2 * PAD), CH))
    }

    /// Shows the settings as they are now, on a screen that may have changed with them.
    pub fn refresh(&mut self, config: &Config, room: Px) {
        if self.config.look.theme != config.look.theme || self.config.look.letters != config.look.letters {
            // our wallpapers have the colours of the theme
            self.small.borrow_mut().retain(|(name, _), _| !name.starts_with('\0'));
        }
        if (&self.config.picture_folders, &self.config.pictures) != (&config.picture_folders, &config.pictures) {
            self.lists.borrow_mut().retain(|list, _| !matches!(list, List::Pictures | List::Locked | List::Folders));
        }
        (self.config, self.usual) = (config.clone(), usual(config));
        if self.on_papers() {
            self.looked();
        }
        self.themes = theme::all();
        self.size = Self::fits(config, self.browse.is_some(), room);
        // the marked line stays marked, even if others came or went above it
        let (marked, at) = (self.rows.get(self.at).cloned(), self.at);
        self.fill();
        if let Some(place) = marked.and_then(|m| self.rows.iter().position(|r| *r == m)).filter(|place| *place != at) {
            self.top = (self.top + place).saturating_sub(at);
            self.mark(place, 1);
            self.stay();
        }
    }

    /// Looks up which looks or wallpapers there are, and which one is on.
    pub fn looked(&mut self) {
        if let Some(browse) = &self.browse {
            let (home, query) = (crate::files::home(), self.query.text().trim().to_lowercase());
            let fits = |p: &&PathBuf| query.is_empty() || p.file_name().is_some_and(|n| n.to_string_lossy().to_lowercase().contains(&query));
            let now = settings::find(browse.key).map(|s| self.value(s)).unwrap_or_default();
            self.looks = browse.inside.0.iter().filter(fits).map(|f| format!("{}/", lists::tidy(f, &home))).collect();
            self.ours = self.looks.len();
            self.looks.extend(browse.inside.1.iter().filter(fits).map(|p| lists::tidy(p, &home)));
            self.worn = self.looks.iter().position(|file| *file == now);
            return;
        }
        if self.on_papers() {
            let (now, before) = (self.config.value("wallpaper"), self.looks.len());
            self.ours = art::OWN.len();
            self.look_up(List::Pictures);
            self.looks = self.lists.borrow_mut().entry(List::Pictures).or_default().iter().map(|(file, _)| file.clone()).collect();
            // the one that is on comes first, wherever it is from
            if !self.looks[..self.ours].contains(&now) {
                self.looks.retain(|file| *file != now);
                self.looks.insert(self.ours, now.clone());
            }
            self.worn = self.looks.iter().position(|file| *file == now);
            if self.looks.len() != before {
                self.fill();
            }
            return;
        }
        self.ours = looks::OURS.len();
        self.looks = looks::OURS.iter().map(|(n, _)| n.to_string()).chain(looks::own()).collect();
        self.worn = looks::on(&self.config).and_then(|on| self.looks.iter().position(|name| *name == on));
        // one of the user's own may be another one now
        self.small.borrow_mut().retain(|(name, _), _| !looks::own().contains(name));
        if self.on_looks() {
            self.fill();
        }
    }

    /// A look was put on; at night not all of it can be seen.
    pub fn dressed(&mut self) {
        self.looked();
        if let Some(until) = self.config.dawn() {
            self.says = Some((format!("The theme of the night stays until {until}"), false));
            self.stamp += 1;
        }
    }

    fn on_looks(&self) -> bool {
        self.browse.is_none() && PAGES[self.page].name == "Looks" && self.query.is_empty() && self.mixing.is_none()
    }

    fn on_papers(&self) -> bool {
        self.browse.is_none() && PAGES[self.page].name == "Wallpaper" && self.query.is_empty() && self.mixing.is_none()
    }

    /// So many of the gallery can be marked.
    fn seen(&self) -> usize {
        if self.on_papers() && !self.all { self.looks.len().min(self.ours + 3 * self.beside() as usize) } else { self.looks.len() }
    }

    /// The pictures that have to be made smaller, each only once.
    pub fn wanted(&self) -> Vec<(String, (i32, i32))> {
        self.wanted.take()
    }

    /// One of them is there, or can't be read.
    pub fn small_one(&mut self, name: &str, size: (i32, i32), data: Option<&[u8]>) {
        let mut small = self.small.borrow_mut();
        // another window may have asked for it
        let Some(place) = small.get_mut(&(name.to_string(), size.0 * zoom())) else { return };
        let mut canvas = Canvas::new(size.0, size.1);
        let fits = data.filter(|d| d.len() == canvas.data().len()).map(|d| canvas.fill(d.to_vec()));
        *place = fits.map_or(Small::Wrong, |()| Small::Is(canvas));
        self.stamp += 1;
    }

    /// The speakers and microphones there are.
    pub fn hear(&mut self, sound: Sound) {
        let first = |rows: &[Row]| rows.iter().position(Row::can_be_marked).unwrap_or(0);
        let new = self.at == first(&self.rows);
        self.sound = sound;
        self.fill();
        // the speakers come a moment after the page, and above what was its first line
        if new && self.pick.is_none() && self.edit.is_none() {
            (self.at, self.top) = (first(&self.rows), 0);
            self.lay();
            self.stay();
        }
    }

    pub fn meet(&mut self, me: Me) {
        // another picture can have the same name
        self.small.borrow_mut().retain(|(_, wide), _| *wide != THUMB * zoom());
        self.me = me;
        self.fill();
    }

    pub fn wrong(&mut self, why: String) {
        self.says = Some((why, true));
        self.stamp += 1;
    }

    // ---- what is on the page

    fn value(&self, s: &Setting) -> String {
        match s.live {
            true if Me::knows(s.key) => self.me.value(s.key, &self.config),
            true => self.sound.value(s.key),
            false => self.config.value(s.key),
        }
    }

    /// Whether it is another one than at first.
    fn changed(&self, s: &Setting) -> bool {
        match s.what {
            _ if s.live => false,
            What::Lines => self.config.values(s.key) != self.usual.values(s.key),
            // the usual one has the colours of the theme that is on
            What::Theme if s.key == "theme" => self.config.look.theme_name != Config::default().look.theme_name,
            _ => self.config.value(s.key) != self.usual.value(s.key),
        }
    }

    /// Opens the list of what can go back to how it was at first.
    fn offer_resets(&mut self) {
        let changed = |page: &settings::Page| page.groups.iter().flat_map(|g| g.all).filter(|s| self.changed(s)).map(|s| s.key).collect::<Vec<_>>();
        let marked = match (&self.mixing, self.rows.get(self.at)) {
            (Some((s, _)), _) | (_, Some(Row::One(s) | Row::Line(s, _) | Row::Add(s))) => Some(*s),
            (_, Some(Row::Bind(..))) => settings::find("bind"),
            _ => None,
        };
        let mut all = Vec::new();
        if let Some(s) = marked.filter(|s| self.changed(s)) {
            all.push((format!("Only {}", settings::full_name(s)), Reset::Of(vec![s.key])));
        }
        let page = &PAGES[self.page];
        let here = if self.query.is_empty() && self.mixing.is_none() { changed(page) } else { Vec::new() };
        if !here.is_empty() {
            all.push((format!("The page {}  ({} changed)", page.name, here.len()), Reset::Of(here)));
        }
        let many: usize = PAGES.iter().map(|page| changed(page).len()).sum();
        if many > 0 {
            all.push((format!("Everything  ({many} changed)"), Reset::All));
        }
        if resets::can_undo() {
            all.push(("Undo the last reset".into(), Reset::Undo));
        }
        if all.is_empty() {
            self.says = Some(("Everything is as it was at first".into(), false));
            return;
        }
        self.offer_all(all.into_iter().map(|(says, which)| (says, Some(which))).collect());
    }

    fn offer_all(&mut self, all: Vec<(String, Option<Reset>)>) {
        let (all, resets): (Choices, _) = all.into_iter().map(|(says, which)| ((String::new(), says), which)).unzip();
        self.pick = Some(Pick { shown: (0..all.len()).collect(), all, at: Some(0), top: 0, begins: String::new(), resets, open: None });
        self.lay();
    }

    fn resetting(&self) -> bool {
        self.pick.as_ref().is_some_and(|p| !p.resets.is_empty())
    }

    /// The marked line of that list was chosen.
    fn take_reset(&mut self) -> Option<Choice> {
        let pick = self.pick.take()?;
        let which = pick.at.and_then(|at| pick.resets.get(at).cloned()).flatten();
        // everything is a lot, so it asks; the second list has nothing but the question
        if which == Some(Reset::All) && !pick.resets.contains(&None) {
            self.offer_all(vec![("No, leave it as it is".into(), None), ("Yes, shortcuts and programs too".into(), Some(Reset::All))]);
            return None;
        }
        if which.is_some() && self.mixing.is_some() {
            self.back();
        }
        self.lay();
        which.map(Choice::Reset)
    }

    fn fill(&mut self) {
        let c = &self.config;
        // what was changed is always there to be found again
        let smith = |s: &Setting| (c.runesmith || !s.expert || self.changed(s)) && (!Me::knows(s.key) || self.me.can(s.key));
        let mut rows = Vec::new();
        let query = self.query.text().trim().to_lowercase();
        if let Some(browse) = &self.browse {
            let many = self.beside() as usize;
            rows.extend(browse.dir.parent().map(|_| Row::Up));
            rows.extend((0..self.ours).step_by(many).map(Row::Looks));
            rows.extend((self.ours..self.looks.len()).step_by(many).map(Row::Looks));
            if self.looks.is_empty() {
                rows.push(Row::Nothing(match () {
                    () if browse.silent => "This folder can't be opened",
                    () if !query.is_empty() => "Nothing here has a name like that",
                    () => "No pictures here",
                }));
            }
        } else if self.mixing.is_some() {
            rows.extend((0..3).map(Row::Mix));
            rows.extend(self.mixing.iter().map(|(s, _)| Row::One(s)));
        } else if query.is_empty() {
            let page = &PAGES[self.page];
            if self.on_looks() {
                let (ours, many) = (self.ours, self.beside() as usize);
                rows.push(Row::Head("Ready-made", "What you have set yourself stays, unless a look is about just that"));
                rows.extend((0..ours).step_by(many).map(Row::Looks));
                rows.push(Row::Head("Your own", "Files in the folder looks beside the settings, easy to share"));
                rows.extend((ours..self.looks.len()).step_by(many).map(Row::Looks));
                rows.push(Row::SaveLook);
                if looks::has_before() {
                    rows.push(Row::LookBack);
                }
            }
            if self.on_papers() {
                let many = self.beside() as usize;
                rows.push(Row::Head("Drawings", "Painted in letters, with the colors of your theme"));
                rows.extend((0..self.ours).step_by(many).map(Row::Looks));
                rows.push(Row::Head("Your pictures", ""));
                rows.extend(settings::find(WITH_PAPERS[0]).map(Row::One));
                rows.extend((self.ours..self.seen()).step_by(many).map(Row::Looks));
                if self.looks.len() == self.ours {
                    rows.push(Row::Nothing("No pictures yet"));
                } else if self.seen() < self.looks.len() {
                    rows.push(Row::AllPapers(self.looks.len() - self.ours));
                }
                rows.extend(settings::find(WITH_PAPERS[1]).map(Row::Add));
                let folders = settings::find(WITH_PAPERS[2]);
                rows.extend((0..c.picture_folders.len()).filter_map(|i| Some(Row::Line(folders?, i))).chain(folders.map(Row::Add)));
            }
            for group in page.groups {
                let mut lines = Vec::new();
                for s in group.all.iter().filter(|s| smith(s) && s.matters(|key| c.value(key)) && !(self.on_papers() && WITH_PAPERS.contains(&s.key))) {
                    match s.what {
                        What::Lines if s.key == "bind" => {
                            lines.push(Row::Add(s));
                            lines.extend(c.binds.list().map(|(keys, what)| Row::Bind(keys, what.into())));
                        }
                        What::Lines => {
                            lines.extend((0..c.values(s.key).len()).map(|i| Row::Line(s, i)));
                            lines.push(Row::Add(s));
                        }
                        What::Pick(list @ (List::Speakers | List::Microphones)) if self.sound.choices(list).is_empty() => {
                            lines.push(Row::Nothing(if list == List::Speakers { "No speakers were found" } else { "No microphone was found" }));
                            break;
                        }
                        _ => lines.push(Row::One(s)),
                    }
                }
                if group.name == "Colors" {
                    lines.push(Row::SaveTheme);
                }
                if group.name == "This window" {
                    lines.push(Row::File);
                }
                if lines.is_empty() {
                    continue;
                }
                // one thing that can be there many times says what it is above all of them
                let about = group.all.first().filter(|s| s.what == What::Lines && group.all.len() == 1).map_or("", |s| s.about);
                // nor does it say again what page this is
                let said = rows.is_empty() && about.is_empty() && group.name == page.name;
                if !said && (page.groups.len() > 1 || !about.is_empty() || matches!(page.name, "System" | "Looks")) {
                    rows.push(Row::Head(group.name, about));
                }
                rows.extend(lines);
            }
            if rows.is_empty() {
                rows.push(Row::Nothing("Everything here is for runesmiths"));
                rows.push(Row::Hidden(page.groups.iter().map(|g| g.all.len()).sum()));
            }
            if page.name == "System" {
                let others: Vec<Row> = OTHERS.iter().filter_map(|(name, programs)| {
                    let (program, with) = programs.iter().find(|(p, _)| crate::config::installed(p))?;
                    Some(Row::Open(name, if *with == "terminal" { format!("{} {program}", c.terminal) } else { format!("{program} {with}").trim().into() }))
                }).collect();
                if !others.is_empty() {
                    rows.push(Row::Head("Other settings", ""));
                    rows.extend(others);
                }
                rows.push(Row::Head("This computer", ""));
                rows.extend(self.facts.iter().map(|(name, what)| Row::Fact(name, what.clone())));
            }
        } else {
            let all = PAGES.iter().flat_map(|p| p.groups.iter().flat_map(move |g| g.all.iter().map(move |s| (p, g, s)))).filter(|(_, _, s)| s.key != "bind");
            let mut hidden = 0;
            let mut found: Vec<(u8, Row)> = Vec::new();
            for (p, g, s) in all {
                let words = format!("{} {} {} {}", s.key.replace('_', " "), p.name, g.name, s.about).to_lowercase();
                let every = || {
                    let all = format!("{} {words}", s.name.to_lowercase());
                    query.split_whitespace().all(|w| all.contains(w)).then_some(4)
                };
                // "pointer size" is the size in the group of the pointer
                let whole = || format!("{} {}", g.name, s.name).to_lowercase().starts_with(query.trim()).then_some(0);
                let Some(rank) = whole().or_else(|| apps::rank(s.name, &words, &query)).or_else(every) else { continue };
                match s.what {
                    _ if !smith(s) => hidden += 1,
                    // with a name of their own, and not among the others, which would seem to belong to them
                    What::Lines => {
                        let rank = if rank < 2 { 0 } else { 16 };
                        found.push((rank, Row::Head(s.name, "")));
                        found.extend((0..c.values(s.key).len()).map(|i| (rank, Row::Line(s, i))));
                        found.push((rank, Row::Add(s)));
                    }
                    _ => found.push((2 * rank + 1 + settings::minor(s.key) as u8, Row::One(s))),
                }
            }
            found.extend(c.binds.list().filter(|(keys, what)| keys.contains(&query) || what.contains(&query) || keys::words(what).to_lowercase().contains(&query))
                .map(|(keys, what)| (14, Row::Bind(keys, what.into()))));
            found.sort_by_key(|(rank, _)| *rank);
            if let Some(n) = found.iter().position(|(rank, _)| *rank > 0).filter(|n| *n > 0) {
                found.insert(n, (0, Row::Head("Also found", "")));
            }
            rows.extend(found.into_iter().map(|(_, row)| row));
            if rows.is_empty() {
                rows.push(Row::Nothing("Nothing here has a name like that"));
            }
            if hidden > 0 {
                rows.push(Row::Hidden(hidden));
            }
        }
        self.rows = rows;
        self.mark(self.at, 1);
    }

    // ---- how tall everything is

    /// How many letters fit on a line of a description.
    fn cols(&self) -> i32 {
        ((self.size.0 - self.side() - 2 * PAD - 24) / CW).max(8)
    }

    fn about(&self, row: &Row) -> Vec<String> {
        let text = match row {
            Row::One(s) if self.mixing.is_none() => s.about,
            Row::Add(s) if !self.query.is_empty() || !PAGES.iter().flat_map(|p| p.groups).any(|g| g.all.len() == 1 && g.all[0].key == s.key) => s.about,
            Row::Head(_, about) => about,
            _ => "",
        };
        if self.config.descriptions && !text.is_empty() { wrap(text, self.cols()) } else { Vec::new() }
    }

    fn tall(&self, i: usize) -> i32 {
        let about = self.about(&self.rows[i]).len() as i32 * CH;
        match &self.rows[i] {
            // more room above it than below, so it belongs to what follows
            Row::Head(..) => ROW + about + if i == 0 { 0 } else { 14 },
            Row::Nothing(_) => 3 * ROW,
            Row::Looks(from) => self.card(*from, *from).size.h + 10,
            _ if about > 0 => ROW + about + 2,
            _ => ROW,
        }
    }

    /// How many looks stand beside each other.
    fn beside(&self) -> i32 {
        ((self.size.0 - self.side() - 2 * PAD) / 190).clamp(1, 4)
    }

    /// Where one of them is in the line that begins with `from`.
    fn card(&self, from: usize, n: usize) -> Px {
        let (many, n) = (self.beside(), n - from);
        let wide = ((self.size.0 - self.side() - 2 * PAD - 8 - (many - 1) * 10) / many).max(40);
        px(4 + n as i32 % many * (wide + 10), 4, wide, if self.browse.is_some() && from < self.ours { FOLDER } else { wide * 9 / 16 + CH + 14 })
    }

    /// The looks in a line.
    fn in_line(&self, from: usize) -> std::ops::Range<usize> {
        let end = if from < self.ours { self.ours } else { self.seen() };
        from..(from + self.beside() as usize).min(end)
    }

    /// From the first line to this one.
    fn above(&self, i: usize) -> i32 {
        (0..i.min(self.rows.len())).map(|i| self.tall(i)).sum()
    }

    fn room(&self) -> i32 {
        (self.size.1 - HEAD - PAD).max(ROW)
    }

    /// How many lines are seen whole, from this one on; one is always there.
    fn shown_from(&self, top: usize) -> usize {
        let mut left = self.room();
        (top..self.rows.len()).take_while(|i| { left -= self.tall(*i); left >= 0 }).count().max(1)
    }

    /// Where the page is at its end.
    fn last_top(&self) -> usize {
        let mut left = self.room();
        let fit = (0..self.rows.len()).rev().take_while(|i| { left -= self.tall(*i); left >= 0 }).count().max(1);
        self.rows.len().saturating_sub(fit)
    }

    /// Marks a line, or the next one that can be marked.
    fn mark(&mut self, at: usize, way: i32) {
        let at = at.min(self.rows.len().saturating_sub(1));
        let can = |i: &usize| self.rows[*i].can_be_marked();
        let (mut after, mut before) = ((at..self.rows.len()).filter(can), (0..self.rows.len().min(at + 1)).rev().filter(can));
        let found = if way < 0 { before.next().or_else(|| after.next()) } else { after.next().or_else(|| before.next()) };
        let Some(at) = found else {
            // a page that is only there to be read
            (self.at, self.top) = (0, self.top.min(self.last_top()));
            return self.lay();
        };
        self.at = at;
        if let Row::Looks(from) = self.rows[at] {
            // the same place in the line as in the one before
            let (line, many) = (self.in_line(from), self.beside() as usize);
            if !line.contains(&self.look) {
                let ours = self.ours;
                let column = if self.look < ours { self.look % many } else { (self.look - ours) % many };
                self.look = (from + column).min(line.end - 1);
            }
        }
        // the head comes into view with its first line
        let first = self.at.checked_sub(1).filter(|i| !self.rows[*i].can_be_marked()).unwrap_or(self.at);
        self.top = self.top.min(first);
        // and what can only be read after the last one comes with it
        let tail = (self.at + 1..self.rows.len()).all(|i| !self.rows[i].can_be_marked());
        let last = if tail { self.rows.len().saturating_sub(1) } else { self.at };
        while self.top < first && self.top + self.shown_from(self.top) <= last {
            self.top += 1;
        }
        while self.top < self.at && self.top + self.shown_from(self.top) <= self.at {
            self.top += 1;
        }
        self.top = self.top.min(self.last_top());
        self.lay();
    }

    /// The mark is where it is, without a way to go.
    fn stay(&mut self) {
        self.glide = (self.above(self.at) as f32, self.above(self.at) as f32, None);
    }

    /// Opens the page with this name.
    pub fn page_name(&self) -> &'static str {
        if self.browse.is_some() { "" } else { PAGES[self.page].name }
    }

    /// The folder it looks into.
    pub fn folder(&self) -> Option<PathBuf> {
        self.browse.as_ref().map(|b| b.dir.clone())
    }

    /// Goes into a folder, and marks the one it came from.
    fn enter(&mut self, dir: PathBuf) {
        let Some(browse) = &mut self.browse else { return };
        let from = lists::tidy(&browse.dir, &crate::files::home()) + "/";
        browse.go(dir);
        // a picture takes room, and nobody may come back to it
        self.small.borrow_mut().clear();
        self.wanted.borrow_mut().clear();
        self.query.clear();
        (self.at, self.top, self.look, self.says) = (0, 0, 0, None);
        self.looked();
        self.fill();
        self.mark_look(self.looks.iter().position(|l| *l == from).or(self.worn).unwrap_or(0));
        self.stay();
        self.turned = true;
    }

    /// What the button of this window does.
    fn take(&mut self) -> Option<Choice> {
        let browse = self.browse.as_ref()?;
        let (key, here, taken) = (browse.key, browse.here(), browse.taken.clone());
        if !browse.button().is_some_and(|(_, ready)| ready) {
            return None;
        }
        if key == "wallpaper_folder" {
            return self.set(key, &here);
        }
        let mut lines = self.config.values(key);
        for new in if browse.want == Want::Folder { vec![here] } else { taken } {
            if !lines.contains(&new) {
                lines.push(new);
            }
        }
        self.set_lines(key, lines)
    }

    /// How many pages there are at the side, or places.
    fn pages(&self) -> usize {
        self.browse.as_ref().map_or(PAGES.len(), |b| b.places.len())
    }

    pub fn go_to(&mut self, name: &str) {
        if let Some(page) = PAGES.iter().position(|p| p.name == name) {
            self.go(page);
        }
    }

    pub fn page(&self) -> usize {
        self.page
    }

    /// Opens with this page. The window appears with it, so its words don't have to.
    pub fn begin_at(&mut self, page: usize) {
        self.go(page);
        self.turned = false;
    }

    fn go(&mut self, page: usize) {
        if let Some(browse) = &self.browse {
            return self.enter(browse.places[page].2.clone());
        }
        self.page = page % PAGES.len();
        self.query.clear();
        self.seeks = false;
        (self.at, self.top, self.mixing, self.edit, self.pick, self.listen, self.says) = (0, 0, None, None, None, None, None);
        self.all = false;
        if self.on_looks() || self.on_papers() {
            self.looked();
        }
        self.fill();
        self.top = 0;
        self.lay();
        if self.on_looks() || self.on_papers() {
            self.mark_look(self.worn.filter(|n| *n < self.seen()).unwrap_or(0));
        }
        self.stay();
        self.turned = true;
    }

    // ---- where everything is

    /// The pages get their names only where there is room.
    fn side(&self) -> i32 {
        if self.size.0 >= 760 { 206 } else { 52 }
    }

    fn line(&self, i: usize) -> Px {
        let left = self.side() + PAD;
        px(left, HEAD + self.above(i) - self.above(self.top), (self.size.0 - left - PAD).max(1), self.tall(i))
    }

    fn tab(&self, page: usize) -> Px {
        let tall = ((self.size.1 - HEAD - PAD) / self.pages() as i32).clamp(20, 40);
        px(PAD, HEAD + page as i32 * tall, self.side() - PAD - 4, tall)
    }

    fn control(r: Px) -> Px {
        let wide = CONTROL.min(r.size.w * 3 / 5);
        px(r.loc.x + r.size.w - wide - 8, r.loc.y + 4, wide, ROW - 8)
    }

    /// minus, the track, plus, and the number
    fn number(r: Px) -> [Px; 4] {
        let c = Self::control(r);
        let count = COUNT.min(c.size.w / 3);
        let track = (c.size.w - count - 2 * BUTTON).max(CW) / CW * CW;
        let at = |x: i32, w: i32| px(c.loc.x + x, c.loc.y, w, c.size.h);
        [at(0, BUTTON), at(BUTTON, track), at(BUTTON + track, BUTTON), at(c.size.w - count, count)]
    }

    /// Where the value of a setting is. A long text has all the room beside its name.
    fn place(&self, s: &Setting, r: Px) -> Px {
        let c = Self::control(r);
        let needs = match s.what {
            What::Text | What::Lines => (text_cols(&self.value(s)) + 2) * CW + 18,
            // these have a sign and two arrows, too
            What::Pick(List::Photo) => 0,
            What::Ideas(_) | What::Pick(_) => (text_cols(&self.says_of(s, &self.value(s))) + 6) * CW + 2 * BUTTON,
            _ => 0,
        };
        if needs <= c.size.w {
            return c;
        }
        let end = c.loc.x + c.size.w;
        let wide = needs.min(end - r.loc.x - 12 - (text_cols(s.name) + 2) * CW).max(c.size.w);
        px(end - wide, c.loc.y, wide, c.size.h)
    }

    /// what is picked, between its two arrows
    fn between(c: Px) -> Px {
        px(c.loc.x + BUTTON, c.loc.y, (c.size.w - 2 * BUTTON).max(1), c.size.h)
    }

    fn remove(r: Px) -> Px {
        px(r.loc.x + r.size.w - 8 - BUTTON, r.loc.y + 4, BUTTON, ROW - 8)
    }

    /// the text of a line, or of what a shortcut does, and how much room its keys have
    fn wide_field(&self, i: usize, r: Px) -> Px {
        let keys = if matches!(self.rows[i], Row::Bind(..)) { (r.size.w / 2).min(CONTROL) } else { 0 };
        px(r.loc.x + 6, r.loc.y + 4, r.size.w - 6 - BUTTON - 16 - keys, ROW - 8)
    }

    fn mix_track(r: Px) -> Px {
        let c = Self::control(r);
        px(c.loc.x, c.loc.y, (c.size.w - 60).max(CW) / CW * CW, c.size.h)
    }

    /// The switches at the top: what they are called and where they are. They go before the search gets too small.
    fn reset_at(&self) -> Px {
        px(self.close_at().loc.x - 8 - 100, (HEAD - 10 - 28) / 2, 100, 28)
    }

    fn close_at(&self) -> Px {
        px(self.size.0 - PAD - 8 - 28, (HEAD - 10 - 28) / 2, 28, 28)
    }

    /// The button that takes what was chosen.
    fn take_at(&self) -> Option<Px> {
        let (says, _) = self.browse.as_ref()?.button()?;
        let wide = text_cols(&says) * CW + 30;
        Some(px(self.close_at().loc.x - 8 - wide, self.close_at().loc.y, wide, 28))
    }

    fn tops(&self) -> Vec<(&'static Setting, Px)> {
        if self.browse.is_some() {
            return Vec::new();
        }
        let mut right = self.reset_at().loc.x - 8;
        let left = self.side() + PAD + 260;
        let mut out = Vec::new();
        for s in ["runesmith", "descriptions"].iter().filter_map(|key| settings::find(key)) {
            let wide = text_cols(s.name) * CW + 58;
            right -= wide;
            if right < left {
                break;
            }
            out.push((s, px(right, (HEAD - 10 - 28) / 2, wide, 28)));
            right -= 8;
        }
        out
    }

    /// The field that is typed in.
    fn typing_at(&self) -> Px {
        let r = self.line(self.at);
        match &self.rows[self.at] {
            Row::One(s) => self.place(s, r),
            Row::Bind(..) | Row::Line(..) => self.wide_field(self.at, r),
            _ => px(r.loc.x + 6, r.loc.y + 4, r.size.w - 14, ROW - 8),
        }
    }

    /// The field that is being written in. Some have buttons at their ends.
    fn field_at(&self) -> Px {
        match &self.rows[self.at] {
            Row::One(Setting { what: What::Number(..), .. }) => Self::number(self.line(self.at))[3],
            Row::One(Setting { what: What::Text | What::Lines | What::Colour, .. }) => self.typing_at(),
            Row::One(s) => Self::between(self.place(s, self.line(self.at))),
            _ => self.typing_at(),
        }
    }

    /// The open list, and whether it opens upwards.
    fn pick_at(&self) -> Option<(Px, bool)> {
        let pick = self.pick.as_ref().filter(|p| !p.shown.is_empty())?;
        let button = self.reset_at();
        // as wide as what it says, up to the edge of the button
        let wide = pick.all.iter().map(|(_, says)| text_cols(says) * CW + 28).max().unwrap_or(0).min(self.size.0 - 2 * PAD);
        let field = if self.resetting() { px(button.loc.x + button.size.w - wide, button.loc.y, wide, button.size.h) } else { self.typing_at() };
        let under = self.size.1 - PAD - (field.loc.y + field.size.h + 4);
        let over = field.loc.y - 4 - HEAD;
        let wanted = pick.shown.len().min(Pick::MOST) as i32 * PICK + 8;
        let up = under < wanted && over > under;
        let tall = wanted.min(if up { over } else { under }).max(PICK + 8);
        Some((px(field.loc.x, if up { field.loc.y - 4 - tall } else { field.loc.y + field.size.h + 4 }, field.size.w, tall), up))
    }

    fn lay(&mut self) {
        let mut spots: Vec<(Px, Spot)> = (0..self.pages()).map(|i| (self.tab(i), Spot::Page(i))).collect();
        spots.extend(self.tops().into_iter().map(|(s, r)| (r, Spot::Top(s.key))));
        spots.push((self.close_at(), Spot::Close));
        spots.push(match self.take_at() { Some(r) => (r, Spot::Take), None => (self.reset_at(), Spot::Reset) });
        if self.browse.as_ref().is_some_and(|b| b.want == Want::Picture) {
            // nothing to reset, and a click is enough
            spots.pop();
        }
        spots.extend(self.search_at().map(|r| (r, Spot::Search)));
        for i in (self.top..self.rows.len()).take(self.shown_from(self.top)) {
            let r = self.line(i);
            let c = if let Row::One(s) = &self.rows[i] { self.place(s, r) } else { Self::control(r) };
            let end = |right: bool| px(if right { c.loc.x + c.size.w - BUTTON } else { c.loc.x }, c.loc.y, BUTTON, c.size.h);
            if self.rows[i].can_be_marked() {
                spots.push((r, Spot::Row(i)));
            }
            match &self.rows[i] {
                Row::Head(..) | Row::Fact(..) | Row::Nothing(_) => {}
                Row::One(s) => {
                    match s.what {
                        What::Pick(List::Photo) => {
                            spots.push((c, Spot::Press(i)));
                            if !self.value(s).is_empty() {
                                spots.push((end(true), Spot::Remove(i)));
                            }
                        }
                        What::Switch => spots.push((px(c.loc.x + c.size.w - 100, c.loc.y, 100, c.size.h), Spot::Press(i))),
                        What::Number(..) => {
                            let [less, track, more, count] = Self::number(r);
                            spots.extend([(less, Spot::Less(i)), (track, Spot::Track(i)), (more, Spot::More(i)), (count, Spot::Field(i))]);
                        }
                        What::Text | What::Colour | What::Lines => spots.push((c, Spot::Field(i))),
                        _ => spots.extend([(Self::between(c), Spot::Field(i)), (end(false), Spot::Less(i)), (end(true), Spot::More(i))]),
                    }
                }
                Row::Line(..) => spots.extend([(self.wide_field(i, r), Spot::Field(i)), (Self::remove(r), Spot::Remove(i))]),
                Row::Bind(..) => {
                    let what = self.wide_field(i, r);
                    let keys = px(what.loc.x + what.size.w + 8, what.loc.y, Self::remove(r).loc.x - what.loc.x - what.size.w - 16, what.size.h);
                    spots.extend([(what, Spot::What(i)), (keys, Spot::Field(i)), (Self::remove(r), Spot::Remove(i))]);
                }
                Row::Mix(_) => spots.push((Self::mix_track(r), Spot::Track(i))),
                Row::Looks(from) => for n in self.in_line(*from) {
                    let card = at(self.card(*from, n), r);
                    spots.push((card, Spot::Look(n)));
                    if self.single(n) {
                        spots.push((Self::away_at(card), Spot::Away(n)));
                    }
                },
                Row::Up | Row::Add(_) | Row::SaveTheme | Row::SaveLook | Row::LookBack | Row::File | Row::Open(..) | Row::Hidden(_) | Row::AllPapers(_) => spots.push((r, Spot::Press(i))),
            }
        }
        if let (Some((r, _)), Some(pick)) = (self.pick_at(), &self.pick) {
            // nothing under the list can be reached through it
            spots.push((r, Spot::Row(self.at)));
            let many = ((r.size.h - 8) / PICK) as usize;
            spots.extend((0..many.min(pick.shown.len() - pick.top)).map(|n| (px(r.loc.x + 4, r.loc.y + 4 + n as i32 * PICK, r.size.w - 8, PICK), Spot::Pick(pick.top + n))));
        }
        self.spots = spots;
        self.stamp += 1;
    }

    /// The thing at a place in the panel, as a number for `point_at`.
    pub fn at(&self, at: (i32, i32)) -> Option<usize> {
        self.spots.iter().rposition(|(r, _)| r.contains(at))
    }

    pub fn point_at(&mut self, spot: Option<usize>) {
        let spot = spot.and_then(|i| self.spots.get(i)).map(|(_, s)| *s);
        if spot != self.hot {
            self.hot = spot;
            self.stamp += 1;
            if let (Some(Spot::Pick(n)), Some(pick)) = (spot, &mut self.pick) {
                pick.at = Some(n);
            }
        }
    }

    // ---- what the keyboard does

    /// Closes what is open in here; false when it is all of it that should close.
    pub fn back(&mut self) -> bool {
        self.stamp += 1;
        self.says = None;
        let listed = self.pick.take().is_some();
        if self.edit.take().is_some() || self.listen.take().is_some() || listed {
            self.lay();
            return true;
        }
        if let Some((s, _)) = self.mixing.take() {
            self.fill();
            self.mark(self.rows.iter().position(|r| *r == Row::One(s)).unwrap_or(0), 1);
            self.stay();
            return true;
        }
        false
    }

    pub fn listening(&self) -> bool {
        self.listen.is_some()
    }

    /// The keys a shortcut was waiting for.
    pub fn heard(&mut self, pressed: &str) -> Option<Choice> {
        let (old, what) = self.listen.take()?;
        self.stamp += 1;
        if pressed == "esc" {
            return None;
        }
        let before = self.config.binds.what(pressed).filter(|_| old.as_deref() != Some(pressed));
        self.says = before.map(|before| (format!("{pressed} did this before: {before}"), false));
        Some(Choice::Lines("bind", keys::edited(self.config.values("bind"), old.as_deref(), Some((pressed, &what)))))
    }

    pub fn key(&mut self, key: Key) -> Option<Choice> {
        self.stamp += 1;
        if let Some(browse) = &self.browse {
            let file = self.looks.get(self.look).filter(|f| matches!(self.rows.get(self.at), Some(Row::Looks(_))) && !f.ends_with('/')).cloned();
            match key {
                Key::More => return self.take(),
                // a path that was typed
                Key::Choose if self.query.text().starts_with(['/', '~']) => {
                    let dir = crate::source::path(self.query.text().trim(), Path::new("/"));
                    if dir.is_dir() { self.enter(dir) } else { self.wrong(format!("there is no folder {}", self.query.text())) }
                    return None;
                }
                // Space marks one more, and Enter is the last word
                Key::Choose if browse.want == Want::Pictures && file.is_some() => {
                    if let (Some(browse), Some(file)) = (&mut self.browse, file) && !browse.taken.contains(&file) {
                        browse.turn(&file);
                    }
                    return self.take();
                }
                Key::Erase if self.query.is_empty() => {
                    if let Some(up) = browse.dir.parent().map(Path::to_path_buf) {
                        self.enter(up);
                    }
                    return None;
                }
                _ => {}
            }
        }
        if !matches!(key, Key::Close) {
            self.says = None;
        }
        if self.edit.is_some() {
            return self.typed(key);
        }
        if self.pick.is_none() && self.for_search(key) {
            if self.query.key(key) == Some(true) {
                self.sought();
            }
            return None;
        }
        let key = key.plain();
        self.seeks = false;
        if let Some(pick) = &mut self.pick {
            match key {
                Key::Move(by) => pick.step(by),
                Key::Page(by) => pick.page(by),
                Key::Home => pick.mark(0),
                Key::End => pick.mark(pick.shown.len().saturating_sub(1)),
                Key::Choose if pick.resets.is_empty() => return self.commit(),
                Key::Choose | Key::Type(' ') if !pick.resets.is_empty() => return self.take_reset(),
                Key::Type(c) if pick.resets.is_empty() => pick.jump(c),
                Key::Erase | Key::Clear => pick.begins.clear(),
                _ => self.pick = None,
            }
            self.lay();
            return None;
        }
        match key {
            Key::Tab(by) => {
                let now = self.browse.as_ref().map_or(Some(self.page), |b| b.places.iter().position(|p| p.2 == b.dir));
                self.go(now.map_or(0, |now| (now as i32 + by).rem_euclid(self.pages() as i32) as usize));
            }
            Key::Move(by) => self.step(by),
            Key::Page(by) => {
                let far = self.shown_from(self.top) as i32;
                self.mark((self.at as i32 + by * far).max(0) as usize, by);
            }
            Key::Home => {
                self.mark(0, 1);
                self.top = 0;
                self.lay();
            }
            Key::End => {
                self.mark(usize::MAX, -1);
                self.top = self.last_top();
                self.lay();
            }
            Key::Side(by) if matches!(self.rows.get(self.at), Some(Row::Looks(_))) => {
                let to = (self.look as i32 + by).rem_euclid(self.seen() as i32) as usize;
                self.mark_look(to);
            }
            Key::Side(by) => return self.turn(self.at, by),
            Key::Type(' ') | Key::Choose => return self.press(self.at),
            Key::Delete => return self.undo(self.at),
            _ => {}
        }
        None
    }

    /// Whether a key is for the search. The arrows are only after a click on it, as they also turn what is marked.
    fn for_search(&self, key: Key) -> bool {
        let empty = self.query.is_empty();
        self.mixing.is_none() && match key {
            Key::Type(c) => c != ' ' || !empty,
            Key::Erase | Key::EraseWord | Key::Clear | Key::All => !empty,
            Key::Side(_) | Key::Word(_) | Key::Mark(_) | Key::Home | Key::End | Key::Delete | Key::DeleteWord => self.seeks && !empty,
            _ => false,
        }
    }

    /// Something else is in the search.
    fn sought(&mut self) {
        (self.at, self.top) = (0, 0);
        if self.browse.is_some() {
            self.look = 0;
            self.looked();
        }
        self.fill();
    }

    /// What is marked where somebody writes.
    pub fn marked(&self) -> Option<String> {
        self.line_now().marked()
    }

    /// The field that somebody writes in, or the search.
    pub fn line_now(&self) -> &Typed {
        self.edit.as_ref().map_or(&self.query, |e| &e.line)
    }

    /// The field that letters go to.
    pub fn writing(&mut self) -> Option<&mut Typed> {
        match &mut self.edit {
            Some(edit) => Some(&mut edit.line),
            None => (self.pick.is_none() && self.listen.is_none() && self.mixing.is_none()).then_some(&mut self.query),
        }
    }

    /// The word an input method is at.
    pub fn word(&mut self, word: &str, at: usize) {
        if !self.writing().is_some_and(|line| line.set_word(word, at)) {
            return;
        }
        self.stamp += 1;
        self.says = None;
        if self.edit.is_some() { self.wrote() } else { self.sought() }
    }

    /// Puts a text where somebody writes, in place of what is marked.
    pub fn put(&mut self, text: &str) {
        self.stamp += 1;
        self.says = None;
        if let Some(edit) = &mut self.edit {
            edit.line.put(text);
            self.wrote();
        } else if self.pick.is_none() && self.listen.is_none() && self.mixing.is_none() {
            self.query.put(text);
            self.sought();
        }
    }

    /// A press on text that is being written already.
    pub fn press_text(&mut self, at: (i32, i32), times: u32) -> bool {
        let field = self.edit.as_ref().map(|e| (self.field_at(), e.lists));
        // its list may lie over something else, but never over the field
        let line = match (&mut self.edit, field) {
            (Some(edit), Some((r, lists))) => Some(&mut edit.line).filter(|_| r.contains(at) && !(lists && at.0 >= r.loc.x + r.size.w - 3 * CW)),
            _ if self.pick.is_none() && self.hot == Some(Spot::Search) => {
                (self.seeks, self.listen) = (true, None);
                Some(&mut self.query)
            }
            _ => None,
        };
        let Some(line) = line else { return false };
        line.press(at.0, times);
        self.marks = true;
        self.stamp += 1;
        true
    }

    /// Whether the mouse is where something can be written.
    pub fn on_text(&self) -> bool {
        match self.hot {
            Some(Spot::Search) => true,
            Some(Spot::Field(i)) => match self.rows.get(i) {
                Some(Row::One(s)) => matches!(s.what, What::Text | What::Lines) || self.edit.is_some() && i == self.at,
                Some(Row::Line(..)) => true,
                _ => false,
            },
            _ => false,
        }
    }

    /// What was typed looks for something to pick.
    fn wrote(&mut self) {
        let Some(edit) = &mut self.edit else { return };
        edit.fresh = false;
        if let Some(pick) = &mut self.pick {
            pick.look_for(&edit.line.text());
        }
        self.lay();
    }

    /// Marks one of the looks, and its line.
    fn mark_look(&mut self, n: usize) {
        self.look = n;
        if let Some(line) = self.rows.iter().position(|r| matches!(r, Row::Looks(from) if self.in_line(*from).contains(&n))) {
            self.mark(line, 1);
        }
    }

    fn typed(&mut self, key: Key) -> Option<Choice> {
        if let (Some(pick), Key::Move(by)) = (&mut self.pick, key) {
            pick.step(by);
            self.lay();
            return None;
        }
        if let (Some(pick), Key::Page(by)) = (&mut self.pick, key) {
            pick.page(by);
            self.lay();
            return None;
        }
        if let Some(wrote) = self.edit.as_mut()?.line.key(key) {
            if wrote {
                self.wrote();
            }
            return None;
        }
        match key {
            Key::Choose => return self.commit(),
            Key::Move(by) => {
                let done = self.commit();
                if self.edit.is_none() && self.listen.is_none() {
                    self.step(by);
                }
                return done;
            }
            _ => {}
        }
        None
    }

    /// Goes around at the ends.
    pub fn step(&mut self, by: i32) {
        let many = self.rows.len() as i32;
        if many == 0 {
            return;
        }
        let mut to = self.at as i32;
        // heads are stepped over, around the ends too
        for _ in 0..by.abs() {
            for _ in 0..many {
                to = (to + by.signum()).rem_euclid(many);
                if self.rows[to as usize].can_be_marked() {
                    break;
                }
            }
        }
        if to < self.at as i32 && by > 0 {
            self.top = 0;
        }
        self.mark(to as usize, by);
    }

    /// The wheel moves the page, the open list, or goes through the pages when it is over them.
    pub fn wheel(&mut self, by: i32) {
        if let Some(pick) = &mut self.pick {
            pick.top = (pick.top as i32 + by).clamp(0, pick.shown.len().saturating_sub(Pick::MOST) as i32) as usize;
            return self.lay();
        }
        if matches!(self.hot, Some(Spot::Page(_))) && self.browse.is_none() {
            return self.go((self.page as i32 + by).clamp(0, PAGES.len() as i32 - 1) as usize);
        }
        self.top = (self.top as i32 + 2 * by).clamp(0, self.last_top() as i32) as usize;
        // the mark comes along if there is a line for it; the page stays where the wheel put it
        let seen = self.top..self.top + self.shown_from(self.top);
        let near = seen.filter(|i| self.rows.get(*i).is_some_and(Row::can_be_marked)).min_by_key(|i| i.abs_diff(self.at));
        self.at = near.unwrap_or(self.at);
        self.lay();
    }

    // ---- what becomes of a setting

    fn set(&mut self, key: &'static str, value: &str) -> Option<Choice> {
        if Me::knows(key) {
            return Some(Choice::Account(key, value.into()));
        }
        if self.sound.knows(key) {
            return Some(Choice::Sound(key, value.into()));
        }
        if let Some(until) = self.config.dawn().filter(|_| key == "wallpaper" && !self.config.night_wallpaper.is_empty()
            || !self.config.night_theme.is_empty() && self.config.is_colour(key))
        {
            self.says = Some((format!("It is night now. This one is for the day, from {until} on."), false));
        }
        match self.config.checked(key, value) {
            Ok(value) => Some(Choice::Set(key, value)),
            Err(why) => {
                self.wrong(why);
                None
            }
        }
    }

    /// The sound page shows the new value before the sound server has it.
    pub fn sound(&mut self, key: &str, value: &str) -> Option<Vec<String>> {
        let ask = self.sound.set(key, value);
        self.lay();
        ask
    }

    fn set_lines(&mut self, key: &'static str, lines: Vec<String>) -> Option<Choice> {
        match self.config.check_lines(key, &lines) {
            Ok(()) => Some(Choice::Lines(key, lines)),
            Err(why) => {
                self.wrong(why);
                None
            }
        }
    }

    /// The resolution, or the refresh rate, that `best` stands for.
    fn best(&self, what: What) -> Option<String> {
        let screen = Screen { resolution: self.config.screen.resolution.filter(|_| what == What::Refresh), ..Screen::default() };
        let mode = &self.modes[display::choose(&self.modes, &screen)?];
        Some(if what == What::Refresh { hertz(mode).to_string() } else { format!("{}x{}", mode.size.0, mode.size.1) })
    }

    /// Looks for what there is of a kind, once. What takes too long is tried again the next time.
    fn look_up(&self, list: List) {
        let own = || [&self.config.pictures[..], &self.config.picture_folders].concat();
        if !self.lists.borrow().contains_key(&list) && let Some(found) = lists::find(list, &own()) {
            self.lists.borrow_mut().insert(list, found);
        }
    }

    /// Everything a setting can be, and how to say it.
    fn choices(&self, s: &Setting) -> Choices {
        let own = |values: Vec<String>| values.into_iter().map(|v| (v.clone(), self.says_of(s, &v))).collect();
        match s.what {
            What::Names(names) => own(names.iter().map(|n| n.to_string()).collect()),
            What::Ideas(ideas) => own(ideas.iter().map(|i| quoted(i)).collect()),
            What::Theme => own(self.themes.clone()),
            What::Resolution | What::Refresh => {
                let best = self.best(s.what);
                let mut all: Vec<(i32, String)> = if s.what == What::Resolution {
                    self.modes.iter().map(|m| (m.size.0 * m.size.1, format!("{}x{}", m.size.0, m.size.1))).collect()
                } else {
                    let size = self.config.screen.resolution.map(|(w, h)| format!("{w}x{h}")).or_else(|| self.best(What::Resolution));
                    self.modes.iter().filter(|m| size.as_ref() == Some(&format!("{}x{}", m.size.0, m.size.1))).map(|m| (hertz(m), hertz(m).to_string())).collect()
                };
                all.sort_by(|a, b| b.0.cmp(&a.0).then(b.1.cmp(&a.1)));
                all.dedup();
                own(std::iter::once("best".into()).chain(all.into_iter().map(|(_, v)| v).filter(|v| Some(v) != best.as_ref())).collect())
            }
            What::Pick(List::Fonts) => std::iter::once((String::new(), s.empty.into())).chain(self.fonts.iter().map(|f| (f.clone(), f.clone()))).collect(),
            What::Pick(List::Themes) => std::iter::once((String::new(), s.empty.into())).chain(self.themes.iter().map(|t| (t.clone(), t.clone()))).collect(),
            What::Pick(list @ (List::Speakers | List::Microphones)) => self.sound.choices(list),
            What::Pick(list) => {
                self.look_up(list);
                self.lists.borrow().get(&list).cloned().unwrap_or_default()
            }
            _ => Vec::new(),
        }
    }

    /// A value the way people would say it.
    fn says_of(&self, s: &Setting, value: &str) -> String {
        if value.is_empty() {
            return s.empty.into();
        }
        let plain = value.strip_prefix('"').and_then(|v| v.strip_suffix('"')).unwrap_or(value);
        match s.what {
            What::Resolution | What::Refresh => {
                let best = self.best(s.what);
                let unit = if s.what == What::Refresh { " Hz" } else { "" };
                match best {
                    Some(best) if value == "best" || value == best => format!("{best}{unit}  (best)"),
                    None if value == "best" => "whatever the monitor wants".into(),
                    _ => format!("{value}{unit}"),
                }
            }
            What::Number(from, _, _, unit) => {
                let (unit, zero) = unit.split_once('|').unwrap_or((unit, ""));
                // on a scale around zero the word is its middle
                if value == "0" && !zero.is_empty() && from <= 0.0 {
                    return zero.into();
                }
                format!("{value}{}{unit}", settings::space(unit))
            }
            What::Pick(List::Locks) if value == "own" => "RuneWM".into(),
            What::Pick(List::Locked) if value == "same" => "as the desktop".into(),
            What::Pick(List::Pictures | List::Locked | List::Photo | List::Shaders) => value.rsplit('/').next().unwrap_or(value).into(),
            What::Pick(List::Layouts) => {
                let all = self.choices(s);
                let named = |code: &str| all.iter().find(|(c, _)| c == code).map_or(code.to_string(), |(_, name)| name.clone());
                value.split(',').map(|code| named(code.trim())).collect::<Vec<_>>().join(" + ")
            }
            What::Pick(List::KeyOptions) => self.choices(s).into_iter().find(|(v, _)| v == value).map_or(value.into(), |(_, l)| l),
            _ if s.key == "clock" => std::ffi::CString::new(plain).map_or(value.into(), |f| clock(&f)),
            _ => settings::word(s.key, plain).map_or(plain.into(), String::from),
        }
    }

    /// One step to the left or to the right.
    fn turn(&mut self, i: usize, by: i32) -> Option<Choice> {
        match self.rows.get(i)?.clone() {
            Row::One(s) => match s.what {
                What::Switch => self.set(s.key, if self.value(s) == "on" { "off" } else { "on" }),
                What::Number(from, to, step, _) => {
                    let now: f32 = self.value(s).parse().unwrap_or(from);
                    self.number_to(s, now + by as f32 * step, from, to)
                }
                What::Colour => {
                    let hsl = theme::to_hsl(theme::parse(&self.config.value(s.key))?);
                    self.set(s.key, &format!("#{:06x}", theme::from_hsl((hsl.0 + 6.0 * by as f32, hsl.1, hsl.2))))
                }
                _ => {
                    let (values, now) = (self.choices(s), self.value(s));
                    if values.is_empty() {
                        return None;
                    }
                    // a value of the user's own isn't in the list
                    let next = self.place_of(&values, s, &now).map_or(0, |i| (i as i32 + by).rem_euclid(values.len() as i32) as usize);
                    self.set(s.key, &values[next].0)
                }
            },
            Row::Mix(part) => {
                let (_, hsl) = self.mixing.as_ref()?;
                let (now, most) = (hsl[part], MIXES[part].1);
                self.mix(part, now + by as f32 * most / 60.0)
            }
            // the keys are on Enter
            Row::Bind(_, what) if by > 0 => {
                self.edit = Some(Edit::new(&what, true));
                self.offer(keys::ideas(), &what);
                None
            }
            _ => None,
        }
    }

    /// Where a value is in a list. The best resolution can be there by its number too.
    fn place_of(&self, all: &Choices, s: &Setting, value: &str) -> Option<usize> {
        let by_name = matches!(s.what, What::Resolution | What::Refresh).then(|| self.says_of(s, value));
        all.iter().position(|(v, says)| v == value || Some(says) == by_name.as_ref())
    }

    /// Opens the list under the field.
    fn offer(&mut self, all: Choices, now: &str) {
        if all.is_empty() {
            return self.lay();
        }
        let at = all.iter().position(|(v, _)| v == now);
        let mut pick = Pick { shown: (0..all.len()).collect(), all, at: None, top: 0, begins: String::new(), resets: Vec::new(), open: None };
        if let Some(at) = at {
            pick.mark(at);
            // with some of what comes after it
            pick.top = (at.saturating_sub(Pick::MOST / 2)).min(pick.shown.len().saturating_sub(Pick::MOST));
        }
        self.pick = Some(pick);
        self.lay();
    }

    fn number_to(&mut self, s: &'static Setting, value: f32, from: f32, to: f32) -> Option<Choice> {
        let value = ((value * 1000.0).round() / 1000.0).clamp(from, to);
        self.set(s.key, &value.to_string())
    }

    fn mix(&mut self, part: usize, value: f32) -> Option<Choice> {
        let (s, hsl) = self.mixing.as_mut()?;
        let most = MIXES[part].1;
        hsl[part] = if part == 0 { value.rem_euclid(most) } else { value.clamp(0.0, most) };
        let (key, colour) = (s.key, theme::from_hsl((hsl[0], hsl[1], hsl[2])));
        self.set(key, &format!("#{colour:06x}"))
    }

    /// Enter, or a click on it.
    fn press(&mut self, i: usize) -> Option<Choice> {
        self.mark(i, 1);
        match self.rows.get(i)?.clone() {
            Row::One(s) => match s.what {
                What::Colour if self.mixing.is_none() => {
                    let (h, l, light) = theme::to_hsl(theme::parse(&self.config.value(s.key))?);
                    self.mixing = Some((s, [h, l, light]));
                    (self.at, self.top, self.turned) = (0, 0, true);
                    self.fill();
                    self.stay();
                }
                What::Switch => return self.turn(i, 1),
                What::Number(..) | What::Colour => {
                    self.edit = Some(Edit::whole(&self.value(s), false));
                    self.lay();
                }
                What::Text | What::Lines => {
                    self.edit = Some(Edit::new(&self.value(s), false));
                    self.lay();
                }
                What::Pick(List::Photo) => return Some(Choice::Browse(s.key)),
                _ => {
                    let (mut all, now) = (self.choices(s), self.value(s));
                    match s.what {
                        What::Pick(List::Pictures | List::Locked) => all.insert(0, (OTHER.into(), "+ Choose a picture".into())),
                        What::Pick(List::Folders) => all.insert(0, (OTHER.into(), "+ Choose a folder".into())),
                        _ => {}
                    }
                    let now = self.place_of(&all, s, &now).map_or(now, |at| all[at].0.clone());
                    if s.what.can_be_written() {
                        self.edit = Some(Edit::whole(&now, true));
                    }
                    self.offer(all, &now);
                }
            },
            Row::Line(s, n) => {
                self.edit = Some(Edit::new(self.config.values(s.key).get(n)?, false));
                self.lay();
            }
            Row::Add(s) if s.key.starts_with("picture") => return Some(Choice::Browse(s.key)),
            Row::Add(s) => {
                let own: Vec<&str> = self.config.look.own.iter().map(|o| o.name.as_str()).collect();
                let app = self.app.split_whitespace().next().filter(|a| !a.is_empty()).unwrap_or("mpv").to_string();
                let rules = || ["float", "tile", "top", "maximize", "fullscreen", "workspace 2", "opacity 90", "size 60% 60%", "frame=double accent=#ff5555"]
                    .iter().zip(["always floats", "is always a tile", "stays on top of everything", "opens as big as possible", "opens fullscreen", "opens on workspace 2",
                        "lets a little of the wallpaper through", "floats, with 60% of the screen", "gets its own frame and color"])
                    .map(|(rule, says)| (format!("app:{app} {rule}"), format!("{app} {says}"))).collect();
                let (start, ideas): (String, Choices) = match s.key {
                    "bind" => (String::new(), keys::ideas()),
                    "rule" => (String::new(), rules()),
                    "start" => (String::new(), apps::installed(&self.config.terminal).into_iter().map(|a| (a.command, a.name)).collect()),
                    "module" => (String::new(), vec![
                        ("disk 60 df -h --output=avail / | tail -1".into(), "disk: the room that is left on it".into()),
                        ("up 60 uptime -p | cut -c4-".into(), "up: how long the computer is on".into()),
                        ("kernel 3600 uname -r".into(), "kernel: its version".into()),
                        ("song 2 playerctl metadata title".into(), "song: what is playing (playerctl)".into()),
                    ]),
                    "on" => (String::new(), vec![
                        ("open notify-send \"$RUNEWM_APP\"".into(), "a window opens: say which one".into()),
                        ("lock playerctl pause".into(), "the screen is locked: pause the music".into()),
                        ("quit notify-send Bye".into(), "RuneWM ends".into()),
                    ]),
                    "widget" => (String::new(), vec![
                        ("system bottomright 300 fastfetch --logo none".into(), "system: what is in your computer (fastfetch)".into()),
                        ("busy topright 3 ps -eo comm,%cpu --sort=-%cpu | head -8".into(), "busy: the apps that work the most".into()),
                        ("space bottomleft 60 df -h -x tmpfs -x devtmpfs".into(), "space: every disk and what is left".into()),
                        ("fortune bottom 600 fortune -s".into(), "fortune: a wise word (fortune)".into()),
                    ]),
                    "tile" => (String::new(), vec![
                        ("Steam ᛋ run steam".into(), "Steam: start it".into()),
                        ("Fog ᚠ set snow_over toggle".into(), "Fog: snow in front of the windows".into()),
                        ("Music ᛗ pocket music spotify".into(), "Music: take it out of its pocket".into()),
                        ("Good_night ᚾ screen off then lock".into(), "Good night: dark, and locked".into()),
                    ]),
                    "dock_icon" => (String::new(), vec![
                        (format!("{app} ᚱ"), format!("{app}: a rune")),
                        (format!("{app} >_ #a6e3a1"), format!("{app}: two green letters")),
                        ("Trash ᛏ #ff5555".into(), "Trash: a red rune".into()),
                    ]),
                    "widget_click" => (self.config.widgets.own.first().map_or(String::new(), |o| format!("{} ", o.name)), Vec::new()),
                    "module_click" => (own.first().map_or(String::new(), |o| format!("{o} ")), Vec::new()),
                    "env" => ("NAME=value".into(), Vec::new()),
                    _ => (String::new(), Vec::new()),
                };
                self.edit = Some(Edit::new(&start, false));
                self.offer(ideas, "");
            }
            Row::Bind(keys, what) => self.listen = Some((Some(keys), what)),
            Row::SaveTheme | Row::SaveLook => self.edit = Some(Edit::new("", false)),
            Row::Up => {
                let up = self.folder()?.parent()?.to_path_buf();
                self.enter(up);
            }
            Row::Looks(_) if self.browse.is_some() => {
                let file = self.looks.get(self.look)?.clone();
                let browse = self.browse.as_mut()?;
                match browse.want {
                    _ if file.ends_with('/') => self.enter(crate::source::path(file.trim_end_matches('/'), Path::new("/"))),
                    Want::Picture => return self.set(self.browse.as_ref()?.key, &file),
                    Want::Pictures => browse.turn(&file),
                    // the pictures only show what is in here
                    Want::Folder => {}
                }
                self.lay();
            }
            Row::Looks(_) if self.on_papers() => {
                let file = self.looks.get(self.look)?.clone();
                return self.set("wallpaper", &file);
            }
            Row::Looks(_) => return self.looks.get(self.look).cloned().map(Choice::Look),
            Row::AllPapers(_) => {
                self.all = true;
                // the mark stays where it is, on the first new line
                self.fill();
                self.lay();
            }
            Row::LookBack => return Some(Choice::Look(looks::BACK.into())),
            Row::File => return Some(Choice::EditConfig),
            Row::Open(_, command) => return Some(Choice::Run(command)),
            Row::Hidden(_) => return self.set("runesmith", "on"),
            Row::Head(..) | Row::Mix(_) | Row::Fact(..) | Row::Nothing(_) => {}
        }
        None
    }

    /// Whether it was added to the gallery on its own, and not with its folder.
    fn single(&self, n: usize) -> bool {
        self.on_papers() && n >= self.ours && self.looks.get(n).is_some_and(|file| self.config.pictures.contains(file))
    }

    fn put_away(&mut self, n: usize) -> Option<Choice> {
        let mut lines = self.config.values("picture");
        lines.retain(|l| *l != self.looks[n]);
        self.set_lines("picture", lines)
    }

    /// Where the sign is that takes it out of the gallery.
    fn away_at(card: Px) -> Px {
        px(card.loc.x + card.size.w - 30, card.loc.y + 8, 22, 22)
    }

    /// Takes a line away, or asks what should have its first value again.
    fn undo(&mut self, i: usize) -> Option<Choice> {
        match self.rows.get(i)?.clone() {
            Row::Line(s, n) => {
                let mut lines = self.config.values(s.key);
                lines.remove(n);
                self.set_lines(s.key, lines)
            }
            Row::Looks(_) if self.single(self.look) => self.put_away(self.look),
            Row::One(s) if s.what == What::Pick(List::Photo) => self.set(s.key, ""),
            Row::Bind(keys, _) => Some(Choice::Lines("bind", keys::edited(self.config.values("bind"), Some(&keys), None))),
            _ => {
                self.offer_resets();
                None
            }
        }
    }

    /// Takes what was typed or picked, if it is any good.
    fn commit(&mut self) -> Option<Choice> {
        let picked = self.pick.as_ref().and_then(|p| p.all.get(*p.shown.get(p.at?)?)).map(|(value, _)| value.clone());
        let what = self.edit.as_ref().is_some_and(|e| e.what);
        let Some(text) = picked.or_else(|| Some(self.edit.as_ref()?.line.text().trim().to_string())) else {
            // a list with nothing marked in it
            self.pick = None;
            self.lay();
            return None;
        };
        let done = match self.rows.get(self.at)?.clone() {
            Row::One(s) if text == OTHER => Some(Choice::Browse(s.key)),
            Row::One(s) => self.set(s.key, &text),
            Row::Line(s, n) => {
                let mut lines = self.config.values(s.key);
                if text.is_empty() { lines.remove(n); } else { lines[n] = text }
                self.set_lines(s.key, lines)
            }
            Row::Add(_) if text.is_empty() => {
                self.edit = None;
                self.pick = None;
                self.lay();
                return None;
            }
            Row::Bind(..) | Row::Add(Setting { key: "bind", .. }) if let Err(why) = keys::action(&text) => {
                self.wrong(why);
                None
            }
            Row::Bind(keys, _) if what => Some(Choice::Lines("bind", keys::edited(self.config.values("bind"), Some(&keys), Some((&keys, &text))))),
            Row::Add(s) if s.key == "bind" => {
                (self.edit, self.pick, self.listen) = (None, None, Some((None, text)));
                self.lay();
                return None;
            }
            Row::Add(s) => {
                let mut lines = self.config.values(s.key);
                lines.push(text);
                self.set_lines(s.key, lines)
            }
            Row::SaveTheme | Row::SaveLook if text.is_empty() => {
                self.edit = None;
                return None;
            }
            Row::SaveTheme => Some(Choice::SaveTheme(text)),
            Row::SaveLook => Some(Choice::Look(format!("save {text}"))),
            _ => None,
        };
        // a mistake stays where it can be corrected
        if done.is_some() {
            (self.edit, self.pick) = (None, None);
        }
        self.lay();
        done
    }

    // ---- what the mouse does

    /// A click on nothing. Gives nothing back if there was nothing to leave, or else what comes of it.
    pub fn leave(&mut self) -> Option<Option<Choice>> {
        let listened = self.listen.take().is_some();
        if !listened && self.edit.is_none() && self.pick.is_none() {
            return None;
        }
        self.stamp += 1;
        self.says = None;
        let mut done = None;
        // looking into a list changes nothing; what was typed counts
        if self.edit.as_ref().is_some_and(|e| !e.fresh) {
            if let Some(pick) = &mut self.pick {
                pick.at = None;
            }
            done = self.commit();
        }
        (self.edit, self.pick) = (None, None);
        self.lay();
        Some(done)
    }

    pub fn click(&mut self, x: i32) -> Option<Choice> {
        let Some(spot) = self.hot else { return self.leave().flatten() };
        if spot == Spot::Close {
            return Some(Choice::Close);
        }
        self.stamp += 1;
        self.says = None;
        if let (Spot::Pick(n), Some(pick)) = (spot, &mut self.pick) {
            pick.at = Some(n);
            return if self.resetting() { self.take_reset() } else { self.commit() };
        }
        if self.edit.is_none() && self.pick.is_some() {
            // looking into a list changes nothing, and a second click on what opened it closes it
            let opener = if self.resetting() { Spot::Reset } else { Spot::Field(self.at) };
            self.pick = None;
            self.lay();
            if spot == opener {
                return None;
            }
        }
        // whatever was being typed counts, unless it is clicked itself
        let same = matches!(spot, Spot::Field(i) | Spot::What(i) | Spot::Row(i) | Spot::Press(i) if i == self.at);
        if let Some(edit) = &self.edit {
            if same {
                // a second click closes the list again
                if edit.fresh && self.pick.is_some() {
                    self.leave();
                }
                return None;
            }
            // looking into a list changes nothing
            if edit.fresh || spot == Spot::Remove(self.at) {
                (self.edit, self.pick) = (None, None);
                self.lay();
            } else {
                if let Some(pick) = &mut self.pick {
                    pick.at = None;
                }
                let done = self.commit();
                match spot {
                    // a mistake stays where it can be corrected
                    _ if self.edit.is_some() => {}
                    Spot::Page(i) => self.go(i),
                    Spot::Look(n) => self.mark_look(n),
                    Spot::Pick(_) | Spot::Top(_) | Spot::Reset | Spot::Search | Spot::Close | Spot::Take | Spot::Away(_) => {}
                    Spot::Row(i) | Spot::Less(i) | Spot::More(i) | Spot::Track(i) | Spot::Field(i) | Spot::Press(i) | Spot::Remove(i) | Spot::What(i) => self.mark(i, 1),
                }
                return done;
            }
        }
        self.listen = None;
        self.seeks = spot == Spot::Search;
        match spot {
            Spot::Search => {
                self.query.point(x, false);
                self.marks = true;
            }
            Spot::Page(i) => self.go(i),
            Spot::Row(i) => self.mark(i, 1),
            Spot::Reset => self.offer_resets(),
            Spot::Top(key) => return self.set(key, if self.config.value(key) == "on" { "off" } else { "on" }),
            Spot::Less(i) | Spot::More(i) => {
                self.mark(i, 1);
                return self.turn(i, if spot == Spot::More(i) { 1 } else { -1 });
            }
            Spot::Track(i) => {
                self.mark(i, 1);
                self.pulls = Some(i);
                return self.pull(x);
            }
            Spot::Field(i) | Spot::Press(i) => {
                let done = self.press(i);
                // the caret is where the click was
                let plain = match self.rows.get(i) { Some(Row::One(s)) => matches!(s.what, What::Text | What::Lines), row => matches!(row, Some(Row::Line(..))) };
                let from = self.typing_at().loc.x + FIELD;
                if let Some(edit) = self.edit.as_mut().filter(|_| plain) {
                    edit.line.begins_at(from);
                    edit.line.point(x, false);
                    self.marks = true;
                }
                return done;
            }
            Spot::Look(n) => {
                self.mark_look(n);
                return self.press(self.at);
            }
            Spot::What(i) => {
                self.mark(i, 1);
                return self.turn(i, 1);
            }
            Spot::Remove(i) => {
                self.mark(i, 1);
                return self.undo(i);
            }
            Spot::Away(n) => return self.put_away(n),
            Spot::Take => return self.take(),
            Spot::Pick(_) | Spot::Close => {}
        }
        None
    }

    /// The mouse moves while it holds a track; `x` counts from the left of the panel.
    pub fn pull(&mut self, x: i32) -> Option<Choice> {
        if self.marks {
            self.edit.as_mut().map_or(&mut self.query, |e| &mut e.line).point(x, true);
            self.stamp += 1;
            return None;
        }
        let i = self.pulls.filter(|i| *i < self.rows.len())?;
        let r = self.line(i);
        let part = |track: Px| ((x - track.loc.x) as f32 / (track.size.w - 1).max(1) as f32).clamp(0.0, 1.0);
        match self.rows.get(i)?.clone() {
            Row::One(s) => {
                let What::Number(from, to, step, _) = s.what else { return None };
                let value = from + ((part(Self::number(r)[1]) * (to - from)) / step).round() * step;
                let same = self.value(s).parse::<f32>().is_ok_and(|now| (now - value).abs() < step / 2.0);
                if same { None } else { self.number_to(s, value, from, to) }
            }
            Row::Mix(n) => {
                let value = part(Self::mix_track(r)) * MIXES[n].1.min(359.0);
                self.mix(n, value)
            }
            _ => None,
        }
    }

    pub fn holds(&self) -> bool {
        self.pulls.is_some() || self.marks
    }

    pub fn release(&mut self) {
        (self.pulls, self.marks) = (None, false);
    }

    // ---- what it looks like

    /// Gets everything that moves on its way. Returns whether something does, and what the picture depends on.
    pub fn prepare(&mut self, look: &Look, now: Duration) -> (bool, (u64, i32, i32, i32)) {
        if std::mem::take(&mut self.turned) {
            self.turn = Some(Run::new(now, 320, look));
        }
        let to = self.above(self.at) as f32;
        if self.glide.1 != to {
            self.glide = (self.mark_at(now), to, Some(Run::new(now, 130, look)));
        }
        if let Some(pick) = &mut self.pick {
            pick.open.get_or_insert_with(|| Run::new(now, 160, look));
        }
        let opens = self.pick.as_ref().and_then(|p| p.open);
        let moving = [self.glide.2, self.turn, opens].into_iter().flatten().any(|run| !run.over(now));
        let steps = |part: f32| (part * 200.0) as i32;
        (moving, (self.stamp, self.mark_at(now) as i32, steps(self.written(now)), steps(opens.map_or(1.0, |run| run.at(now)))))
    }

    fn mark_at(&self, now: Duration) -> f32 {
        let (from, to, run) = self.glide;
        lerp(from as f64, to as f64, run.map_or(1.0, |run| run.eased(now))) as f32
    }

    fn written(&self, now: Duration) -> f32 {
        self.turn.map_or(1.0, |run| run.at(now))
    }

    pub fn paint(&self, look: &Look, fonts: &mut Fonts, now: Duration) -> Canvas {
        let t = &look.theme;
        let (w, h) = self.size;
        let mut pen = Pen { c: frame::sheet(look, w, h), fonts, look, written: self.written(now), magic: look.magic().into_iter().filter(|ch| char_cols(*ch) == 1).collect() };
        self.paint_pages(&mut pen);
        self.paint_head(&mut pen);
        let shown = self.shown_from(self.top);
        // one of the looks has its own mark
        if self.rows.get(self.at).is_some_and(|r| r.can_be_marked() && !matches!(r, Row::Looks(_))) && (self.top..self.top + shown).contains(&self.at) {
            let line = self.line(self.at);
            let y = (HEAD + self.mark_at(now) as i32 - self.above(self.top)).clamp(HEAD, (HEAD + self.room() - line.size.h).max(HEAD));
            pen.c.round(px(line.loc.x, y, line.size.w, line.size.h), 8, mix(t.surface, t.accent, 0.14));
        }
        for i in (self.top..self.rows.len()).take(shown) {
            self.paint_row(&mut pen, i, self.line(i));
        }
        if self.rows.len() > shown {
            let (all, tall) = (self.above(self.rows.len()), self.room());
            let size = (tall * tall / all.max(1)).clamp(24, tall);
            let from = self.top as i32 * (tall - size) / self.last_top().max(1) as i32;
            pen.c.round(px(w - 8, HEAD + from, 4, size), 2, t.dim);
        }
        self.paint_pick(&mut pen, now);
        if let Some((text, wrong)) = &self.says {
            let mut lines = wrap(text, (w - 4 * PAD) / CW);
            lines.truncate(3);
            let tall = lines.len() as i32 * CH + 12;
            let back = if *wrong { t.alert } else { t.accent };
            pen.c.round(px(PAD, h - PAD - tall, w - 2 * PAD, tall), 8, back);
            for (i, line) in lines.iter().enumerate() {
                pen.c.text(pen.fonts, 2 * PAD, h - PAD - tall + 6 + i as i32 * CH, line, ink(back), true);
            }
        }
        pen.c
    }

    /// The open list grows out of its field.
    fn paint_pick(&self, pen: &mut Pen, now: Duration) {
        let t = pen.look.theme;
        let (Some((r, up)), Some(pick)) = (self.pick_at(), &self.pick) else { return };
        let part = pick.open.map_or(1.0, |run| run.eased(now));
        let lines = (r.size.h - 8) / PICK;
        let seen = ((lines as f32 * part).ceil() as i32).clamp(1, lines);
        let tall = seen * PICK + 8;
        let r = px(r.loc.x, if up { r.loc.y + r.size.h - tall } else { r.loc.y }, r.size.w, tall);
        pen.c.round(r, 9, t.raised);
        pen.c.ring(r, 9, 1, |_, _| mix(t.line, t.accent, 0.5));
        for n in 0..seen as usize {
            // upwards the lowest ones come first
            let line = pick.top + if up { n + (lines - seen) as usize } else { n };
            let Some((value, says)) = pick.shown.get(line).map(|i| &pick.all[*i]) else { continue };
            let at = px(r.loc.x + 4, r.loc.y + 4 + n as i32 * PICK, r.size.w - 8, PICK);
            let on = pick.at == Some(line);
            if on {
                pen.c.round(at, 7, t.accent);
            }
            let (front, y) = (if on { ink(t.accent) } else { t.text }, at.loc.y + (PICK - CH) / 2);
            let dots = theme::named(value).filter(|_| matches!(self.rows.get(self.at), Some(Row::One(Setting { what: What::Theme, .. }))));
            pen.c.text(pen.fonts, at.loc.x + 8, y, &fit(says, (at.size.w - 16) / CW - if dots.is_some() { 6 } else { 0 }), front, on);
            for (i, colour) in dots.iter().flat_map(|t| [t.accent, t.accent2, t.alert]).enumerate() {
                pen.c.round(px(at.loc.x + at.size.w - 56 + i as i32 * 16, at.loc.y + PICK / 2 - 6, 12, 12), 6, colour);
            }
        }
        if pick.shown.len() as i32 > lines {
            let (all, tall) = (pick.shown.len() as i32, r.size.h - 12);
            let size = (tall * lines / all).max(16);
            pen.c.round(px(r.loc.x + r.size.w - 6, r.loc.y + 6 + pick.top as i32 * (tall - size) / (all - lines), 3, size), 1, t.dim);
        }
    }

    fn paint_pages(&self, pen: &mut Pen) {
        let t = &pen.look.theme;
        let named = self.side() > 100;
        let all: Vec<(char, &str, bool)> = match &self.browse {
            Some(browse) => browse.places.iter().map(|(icon, name, dir)| (*icon, name.as_str(), *dir == browse.dir)).collect(),
            None => PAGES.iter().enumerate().map(|(i, page)| (page.icon, page.name, i == self.page)).collect(),
        };
        for (i, (sign, name, on)) in all.into_iter().enumerate() {
            let r = self.tab(i);
            let on = on && self.query.is_empty();
            if on || self.hot == Some(Spot::Page(i)) {
                pen.c.round(px(r.loc.x, r.loc.y + 1, r.size.w, r.size.h - 2), 8, if on { t.accent } else { t.raised });
            }
            let (front, icon) = if on { (ink(t.accent), ink(t.accent)) } else { (t.text, t.accent) };
            let x = if named { r.loc.x + 20 } else { r.loc.x + r.size.w / 2 };
            pen.c.icon(pen.fonts, sign, (x, r.loc.y + r.size.h / 2), 17, icon);
            if named {
                pen.c.text(pen.fonts, r.loc.x + 42, r.loc.y + (r.size.h - CH) / 2, &fit(name, (r.size.w - 46) / CW), front, on);
            }
        }
        pen.c.rect(px(self.side() + 2, HEAD, 1, self.size.1 - HEAD - PAD), t.line);
    }

    fn paint_head(&self, pen: &mut Pen) {
        let t = pen.look.theme;
        let y = (HEAD - 10 - CH) / 2;
        pen.c.rect(px(PAD, HEAD - 9, self.size.0 - 2 * PAD, 1), t.line);
        // a frame of letters says it already
        let titled = frame::rim(pen.look).1 > 0;
        if self.side() > 100 && !titled {
            pen.c.text(pen.fonts, PAD + 10, y, self.browse.as_ref().map_or("Settings", |b| crate::browse::Browse::title(b.key)), t.text, true);
        }
        let tops = self.tops();
        for (s, r) in &tops {
            let is = self.config.value(s.key) == "on";
            let hot = self.hot == Some(Spot::Top(s.key));
            if hot {
                pen.c.round(*r, 8, t.raised);
            }
            pen.switch(px(r.loc.x + 6, r.loc.y + 5, 34, 18), is, hot);
            pen.c.text(pen.fonts, r.loc.x + 48, y, s.name, if is || hot { t.text } else { quiet(&t) }, false);
        }
        let (reset, open) = (self.reset_at(), self.resetting());
        pen.cross(self.close_at(), self.hot == Some(Spot::Close), false);
        if let Some((says, ready)) = self.browse.as_ref().and_then(Browse::button) && let Some(r) = self.take_at() {
            let back = if !ready { mix(t.surface, t.raised, 0.6) } else if self.hot == Some(Spot::Take) { mix(t.accent, t.text, 0.25) } else { t.accent };
            pen.c.round(r, 8, back);
            pen.c.text(pen.fonts, r.loc.x + 15, y, &says, if ready { ink(back) } else { quiet(&t) }, ready);
        } else if self.browse.is_none() {
            let lit = open || self.hot == Some(Spot::Reset);
            pen.c.round(reset, 8, if lit { t.raised } else { mix(t.surface, t.raised, 0.6) });
            pen.c.text(pen.fonts, reset.loc.x + 15, y, "↺ Reset", if lit { t.accent } else { t.text }, open);
        }
        let Some(field) = self.search_at() else {
            let left = if titled { PAD } else { self.side() + PAD };
            pen.say(left + 10, y, self.mixing.as_ref().map_or("", |(s, _)| s.name), t.text, true);
            return;
        };
        let (left, cols, on) = (field.loc.x, (field.size.w - 46) / CW, self.seeks || !self.query.is_empty());
        pen.c.round(field, 8, t.background);
        if on {
            pen.c.ring(field, 8, 2, |_, _| t.accent);
        }
        pen.c.icon(pen.fonts, '\u{f0349}', (left + 18, y + CH / 2), 16, if on { t.accent } else { quiet(&t) });
        if self.query.is_empty() {
            let none = self.browse.as_ref().map_or("Type to search".into(), Browse::here);
            pen.c.text(pen.fonts, left + 36, y, &crate::text::fit_end(&none, cols), quiet(&t), false);
        }
        if on {
            self.query.paint(&mut pen.c, pen.fonts, (left + 36, y), cols, &inks(&t), true);
        }
    }

    /// Where the search is. There is none while a color is mixed.
    fn search_at(&self) -> Option<Px> {
        let left = if frame::rim(&self.config.look).1 > 0 { PAD } else { self.side() + PAD };
        let right = self.tops().last().map_or(self.take_at().unwrap_or(if self.browse.is_some() { self.close_at() } else { self.reset_at() }).loc.x, |(_, r)| r.loc.x) - 12;
        self.mixing.is_none().then(|| px(left, (HEAD - 10 - CH) / 2 - 5, (right - left).min(if self.browse.is_some() { 560 } else { 330 }), CH + 10))
    }

    fn paint_row(&self, pen: &mut Pen, i: usize, r: Px) {
        let t = pen.look.theme;
        let (on, y, left) = (i == self.at, r.loc.y + (ROW - CH) / 2, r.loc.x + 12);
        let edit = self.edit.as_ref().filter(|_| on);
        let c = if let Row::One(s) = &self.rows[i] { self.place(s, r) } else { Self::control(r) };
        let room = (c.loc.x - left) / CW - 1;
        let about = self.about(&self.rows[i]);
        if !matches!(self.rows[i], Row::Head(..)) {
            for (n, line) in about.iter().enumerate() {
                pen.say(left, r.loc.y + ROW - 5 + n as i32 * CH, line, quiet(&t), false);
            }
        }
        match &self.rows[i] {
            Row::Head(name, _) => {
                // it stands on the lines it belongs to
                let y = r.loc.y + r.size.h - about.len() as i32 * CH - CH - 4;
                pen.say(left, y, name, t.accent, true);
                for (n, line) in about.iter().enumerate() {
                    pen.say(left, y + (n as i32 + 1) * CH, line, quiet(&t), false);
                }
            }
            Row::One(s) => {
                let x = pen.say(left, y, &fit(s.name, room), t.text, on);
                if !self.query.is_empty() && self.mixing.is_none() {
                    let page = crate::settings::lives(s.key);
                    pen.c.text(pen.fonts, x + 2 * CW, y, &fit(&page, room - (x - left) / CW - 2), quiet(&t), false);
                }
                self.paint_control(pen, i, s, r, edit);
            }
            Row::Line(s, n) => {
                let lines = self.config.values(s.key);
                pen.field(self.wide_field(i, r), lines.get(*n).map_or("", |l| l), "", edit, on);
                pen.cross(Self::remove(r), self.hot == Some(Spot::Remove(i)), on);
            }
            Row::Bind(keys, what) => {
                let field = self.wide_field(i, r);
                match edit {
                    Some(edit) => pen.field(field, "", "", Some(edit), true),
                    None => { pen.say(left, y, &fit(&keys::words(what), field.size.w / CW - 1), if self.hot == Some(Spot::What(i)) { t.accent } else { t.text }, on); }
                }
                let end = Self::remove(r).loc.x - 8;
                if on && self.listen.is_some() {
                    pen.press(end, y);
                } else {
                    pen.caps(keys, end, y, self.hot == Some(Spot::Field(i)));
                }
                pen.cross(Self::remove(r), self.hot == Some(Spot::Remove(i)), on);
            }
            Row::Mix(part) => {
                pen.say(left, y, MIXES[*part].0, t.text, on);
                let Some((_, hsl)) = &self.mixing else { return };
                let (track, most) = (Self::mix_track(r), MIXES[*part].1);
                let cells = track.size.w / CW;
                let here = (hsl[*part] / most * (cells - 1) as f32).round() as i32;
                for n in 0..cells {
                    let mut there = *hsl;
                    there[*part] = n as f32 / (cells - 1).max(1) as f32 * most.min(359.0);
                    let colour = theme::from_hsl((there[0], there[1], there[2]));
                    pen.c.text(pen.fonts, track.loc.x + n * CW, y, "█", colour, false);
                    if n == here {
                        pen.c.text(pen.fonts, track.loc.x + n * CW, y, "◆", ink(colour), true);
                    }
                }
                pen.count(&format!("{:.0}{}", hsl[*part], if *part == 0 { "°" } else { "%" }), c.loc.x + c.size.w, y, if on { t.text } else { quiet(&t) }, on);
            }
            Row::Add(_) | Row::SaveTheme | Row::SaveLook if let Some(edit) = edit => pen.field(self.typing_at(), "", "", Some(edit), true),
            Row::Add(s) if on && self.listen.is_some() && s.key == "bind" => {
                let what = self.listen.as_ref().map_or(String::new(), |l| keys::words(&l.1));
                pen.say(left, y, &fit(&what, room), t.text, on);
                pen.press(r.loc.x + r.size.w - 8, y);
            }
            Row::Fact(name, what) => {
                pen.say(left, y, name, quiet(&t), false);
                pen.say(left + 18 * CW, y, &fit(what, (r.size.w - 24) / CW - 18), t.text, false);
            }
            Row::Nothing(why) => { pen.say(r.loc.x + (r.size.w - text_cols(why) * CW) / 2, r.loc.y + (r.size.h - CH) / 2, why, quiet(&t), false); }
            Row::Looks(from) => self.in_line(*from).for_each(|n| self.paint_look(pen, n, at(self.card(*from, n), r), on)),
            Row::Up | Row::Add(_) | Row::SaveTheme | Row::SaveLook | Row::LookBack | Row::File | Row::Open(..) | Row::Hidden(_) | Row::AllPapers(_) => {
                let (sign, text) = match &self.rows[i] {
                    Row::SaveTheme => ("+", "Save the colors as a theme".into()),
                    Row::SaveLook => ("+", "Save how it looks now".into()),
                    Row::LookBack => ("↺", "Back to the look before".into()),
                    Row::Up => ("‹", "Back".into()),
                    Row::File => ("≡", "Open the file with all settings".into()),
                    Row::Open(name, _) => ("›", name.to_string()),
                    Row::AllPapers(many) => ("+", format!("Show all {many} pictures")),
                    Row::Hidden(many) => ("ᚱ", format!("Show {many} more for runesmiths")),
                    Row::Add(s) => ("+", add(s.key).into()),
                    _ => ("+", "Add".into()),
                };
                let lit = on || self.hot == Some(Spot::Press(i));
                pen.say(left, y, sign, t.accent, true);
                pen.say(left + 2 * CW, y, &text, if lit { t.text } else { quiet(&t) }, on);
            }
        }
    }

    /// A small desktop, its name below, and a line around the marked one.
    fn paint_look(&self, pen: &mut Pen, n: usize, r: Px, on: bool) {
        let (t, name) = (pen.look.theme, &self.looks[n]);
        let size = (r.size.w - 8, (r.size.w - 8) * 9 / 16);
        let (on, hot, papers) = (on && n == self.look, [Some(Spot::Look(n)), Some(Spot::Away(n))].contains(&self.hot), self.on_papers() || self.browse.is_some());
        if let Some(folder) = name.strip_suffix('/') {
            pen.c.round(r, 8, mix(t.surface, t.accent, if on { 0.3 } else if hot { 0.16 } else { 0.06 }));
            pen.c.icon(pen.fonts, '\u{f024b}', (r.loc.x + 20, r.loc.y + r.size.h / 2), 17, t.accent);
            pen.say(r.loc.x + 38, r.loc.y + (r.size.h - CH) / 2, &fit(folder.rsplit('/').next().unwrap_or(folder), (r.size.w - 46) / CW), if on || hot { t.text } else { quiet(&t) }, on);
            return;
        }
        let mut small = self.small.borrow_mut();
        // a look of the user may have the name of a wallpaper of ours
        let key = if papers && art::ours(name) { format!("\0{name}") } else { name.clone() };
        let picture = small.entry((key, size.0 * zoom())).or_insert_with(|| {
            if !papers {
                return looks::picture(name, size, pen.fonts).map_or(Small::Wrong, Small::Is);
            }
            if art::ours(name) || name.ends_with(".txt") {
                return Small::Is(looks::paper(&Look { wallpaper: name.clone(), signature: String::new(), wallpaper_dim: 0, ..self.config.look.clone() }, size, pen.fonts));
            }
            self.wanted.borrow_mut().push((name.clone(), size));
            Small::Coming
        });
        if on || hot {
            pen.c.round(r, 8, mix(t.surface, t.accent, if on { 0.3 } else { 0.16 }));
        }
        match picture {
            Small::Is(picture) => pen.c.paste(picture, r.loc.x + 4, r.loc.y + 4),
            Small::Coming => pen.c.rect(px(r.loc.x + 4, r.loc.y + 4, size.0, size.1), t.raised),
            Small::Wrong => {
                pen.c.rect(px(r.loc.x + 4, r.loc.y + 4, size.0, size.1), t.raised);
                let why = if papers { "it can't be read" } else { "it has a mistake" };
                pen.say(r.loc.x + (r.size.w - text_cols(why) * CW) / 2, r.loc.y + (size.1 - CH) / 2, why, t.alert, false);
            }
        }
        let y = r.loc.y + size.1 + 4 + (r.size.h - size.1 - 4 - CH) / 2;
        let worn = self.worn == Some(n);
        let name = if papers { std::path::Path::new(name).file_stem().and_then(|s| s.to_str()).unwrap_or(name) } else { name };
        pen.say(r.loc.x + 10, y, &fit(name, (r.size.w - 20) / CW - 2), if on || hot || worn { t.text } else { quiet(&t) }, on);
        if worn {
            pen.say(r.loc.x + r.size.w - 10 - CW, y, "●", t.accent, true);
        }
        if self.browse.as_ref().is_some_and(|b| b.taken.contains(&self.looks[n])) {
            let sign = Self::away_at(r);
            pen.c.round(sign, 11, t.accent);
            pen.c.text(pen.fonts, sign.loc.x + (sign.size.w - CW) / 2, sign.loc.y + (sign.size.h - CH) / 2, "✓", ink(t.accent), true);
        } else if hot && self.single(n) {
            let sign = Self::away_at(r);
            pen.c.round(sign, 7, t.surface);
            pen.cross(sign, self.hot == Some(Spot::Away(n)), true);
        }
    }

    fn paint_control(&self, pen: &mut Pen, i: usize, s: &Setting, r: Px, edit: Option<&Edit>) {
        let t = pen.look.theme;
        let (c, on, y) = (self.place(s, r), i == self.at, r.loc.y + (ROW - CH) / 2);
        let value = self.value(s);
        let hot = |spot: Spot| self.hot == Some(spot);
        let front = if on { t.text } else { mix(t.dim, t.text, 0.6) };
        match s.what {
            What::Switch => {
                let is = value == "on";
                let pill = px(c.loc.x + c.size.w - 48, y - 1, 48, CH + 2);
                pen.switch(pill, is, hot(Spot::Press(i)));
                pen.count(&value, pill.loc.x - CW, y, front, on);
            }
            What::Number(from, to, _, _) => {
                let [less, track, more, count] = Self::number(r);
                pen.sign(less, "−", hot(Spot::Less(i)), on);
                pen.sign(more, "+", hot(Spot::More(i)), on);
                let cells = track.size.w / CW;
                let part = value.parse::<f32>().map_or(0.0, |n| ((n - from) / (to - from)).clamp(0.0, 1.0));
                let here = (part * (cells - 1) as f32).round() as i32;
                for n in 0..cells {
                    let (ch, colour) = match n.cmp(&here) {
                        std::cmp::Ordering::Less => ("━", mix(t.accent2, t.accent, n as f32 / cells as f32)),
                        std::cmp::Ordering::Equal => ("◆", if hot(Spot::Track(i)) || self.pulls == Some(i) { t.text } else { t.accent }),
                        _ => ("─", t.line),
                    };
                    pen.c.text(pen.fonts, track.loc.x + n * CW, y, ch, colour, true);
                }
                match edit {
                    Some(edit) => pen.field(count, "", "", Some(edit), true),
                    None => pen.count(&self.says_of(s, &value), c.loc.x + c.size.w, y, if hot(Spot::Field(i)) { t.accent } else { front }, on),
                }
            }
            What::Colour => {
                if let Some(edit) = edit {
                    return pen.field(c, "", "", Some(edit), true);
                }
                let colour = theme::parse(&value).unwrap_or_default();
                let end = c.loc.x + c.size.w;
                pen.c.round(px(end - 48, y - 1, 48, CH + 2), 6, colour);
                pen.c.ring(px(end - 48, y - 1, 48, CH + 2), 6, 1, |_, _| t.line);
                pen.count(&value, end - 60, y, if hot(Spot::Field(i)) { t.accent } else { front }, on);
            }
            What::Text | What::Lines => pen.field(c, &value, s.empty, edit, on),
            What::Pick(List::Photo) => {
                let lit = hot(Spot::Press(i));
                pen.c.round(c, 7, if lit { t.raised } else { mix(t.surface, t.raised, 0.6) });
                let (x, high) = (c.loc.x + 4, (c.size.h - THUMB) / 2);
                let mut small = self.small.borrow_mut();
                let seen = (!value.is_empty()).then(|| small.entry((value.clone(), THUMB * zoom())).or_insert_with(|| {
                    self.wanted.borrow_mut().push((value.clone(), (THUMB, THUMB)));
                    Small::Coming
                }));
                match seen {
                    Some(Small::Is(picture)) => pen.c.paste(picture, x, c.loc.y + high),
                    // what stands for somebody without a picture
                    _ => { pen.c.text(pen.fonts, x + (THUMB - CW) / 2, y, if s.key == "account_picture" { "ᚱ" } else { "+" }, t.accent, true); }
                }
                pen.say(x + THUMB + 10, y, "Choose a picture", if lit { t.accent } else { front }, on);
                if !value.is_empty() {
                    pen.cross(px(c.loc.x + c.size.w - BUTTON, c.loc.y, BUTTON, c.size.h), hot(Spot::Remove(i)), on);
                }
            }
            _ => {
                let end = |right: bool| px(if right { c.loc.x + c.size.w - BUTTON } else { c.loc.x }, c.loc.y, BUTTON, c.size.h);
                pen.sign(end(false), "‹", hot(Spot::Less(i)), on);
                pen.sign(end(true), "›", hot(Spot::More(i)), on);
                let field = Self::between(c);
                let arrow = |pen: &mut Pen| pen.c.text(pen.fonts, field.loc.x + field.size.w - 2 * CW, y, "▾", quiet(&t), false);
                if s.what.can_be_written() {
                    // the sign says that there are ideas, too
                    // with room for the sign
                    pen.field(field, &fit(&self.says_of(s, &value), field.size.w / CW - 5), s.empty, edit, on);
                    arrow(pen);
                    return;
                }
                if self.pick.is_some() && on && !self.resetting() {
                    pen.c.ring(field, 7, 1, |_, _| t.accent);
                }
                pen.c.round(field, 7, if hot(Spot::Field(i)) { t.raised } else { mix(t.surface, t.raised, 0.6) });
                let dots = if s.what == What::Theme { 3 } else { 0 };
                // the sign at the end says that there is a list
                let room = field.size.w - 3 * CW;
                let text = fit(&self.says_of(s, &value), room / CW - 1 - 2 * dots);
                let x = field.loc.x + 10 + (room - 10 - text_cols(&text) * CW - dots * 16).max(0) / 2;
                let after = pen.say(x, y, &text, if hot(Spot::Field(i)) { t.accent } else { front }, on);
                if let Some(theme) = self.config.look.base(&value).ok().filter(|_| dots > 0) {
                    for (n, colour) in [theme.accent, theme.accent2, theme.alert].into_iter().enumerate() {
                        pen.c.round(px(after + 8 + n as i32 * 16, r.loc.y + ROW / 2 - 6, 12, 12), 6, colour);
                    }
                }
                arrow(pen);
            }
        }
    }

    /// What it says, each with its middle in the panel, for tests and scripts.
    pub fn lines(&self) -> Vec<(i32, i32, String)> {
        let middle = |r: Px| (r.loc.x + r.size.w / 2, r.loc.y + r.size.h / 2);
        let mut out: Vec<(i32, i32, String)> = Vec::new();
        for i in (self.top..self.rows.len()).take(self.shown_from(self.top)) {
            let text = match &self.rows[i] {
                Row::Head(name, _) => format!("# {name}"),
                Row::One(s) => format!("{} {}", s.name, self.value(s)),
                Row::Line(s, n) => format!("{} {}", s.key, self.config.values(s.key).get(*n).map_or("", |l| l)),
                Row::Add(s) => format!("Add {}", s.key),
                Row::Bind(keys, what) => format!("{keys} = {what}"),
                Row::Mix(part) => format!("{} {:.0}", MIXES[*part].0, self.mixing.as_ref().map_or(0.0, |(_, hsl)| hsl[*part])),
                Row::SaveTheme => "Save the colors as a theme".into(),
                Row::Looks(from) => self.in_line(*from).map(|n| format!("{}{}{}", if n == self.look { ">" } else { "" }, self.looks[n], if self.worn == Some(n) { "!" } else { "" })).collect::<Vec<_>>().join(", "),
                Row::AllPapers(many) => format!("All {many} pictures"),
                Row::Up => "Back".into(),
                Row::SaveLook => "Save the look".into(),
                Row::LookBack => "Look before".into(),
                Row::File => "Open the file".into(),
                Row::Open(name, _) => format!("Open {name}"),
                Row::Fact(name, what) => format!("{name}: {what}"),
                Row::Hidden(many) => format!("{many} more"),
                Row::Nothing(why) => why.to_string(),
            };
            let (x, y) = middle(self.line(i));
            out.push((x, y, format!("{} {text}", if i == self.at { '*' } else { '-' })));
        }
        if let Some(pick) = &self.pick {
            let marked = pick.at.and_then(|at| pick.shown.get(at)).map_or("nothing", |i| pick.all[*i].1.as_str());
            out.push((0, 0, format!("list of {}: {marked}", pick.shown.len())));
        }
        if let Some(edit) = &self.edit {
            let (before, after) = edit.line.halves();
            out.push((0, 0, format!("typing {before}|{after}")));
            out.extend(edit.line.marked().map(|text| (0, 0, format!("marked {text}"))));
        }
        if let Some((_, what)) = &self.listen {
            out.push((0, 0, format!("listening for {what}")));
        }
        out.extend(self.says.iter().map(|(text, wrong)| (0, 0, format!("{} {text}", if *wrong { "wrong" } else { "says" }))));
        out
    }

    /// Everything that can be clicked on the marked line, the open list and the pages, with its middle.
    pub fn buttons(&self) -> Vec<(i32, i32, String)> {
        let mark = |i: usize| i == self.at;
        self.spots.iter().filter_map(|(r, spot)| {
            let name = match spot {
                Spot::Page(i) => match &self.browse { Some(b) => format!("place {}", b.places[*i].1), None => format!("page {}", PAGES[*i].name) },
                Spot::Away(n) => format!("away {}", self.looks[*n]),
                Spot::Take => "take".into(),
                Spot::Top(key) => format!("top {key}"),
                Spot::Look(n) => format!("look {}", self.looks[*n]),
                Spot::Pick(n) => format!("pick {}", self.pick.as_ref().and_then(|p| Some(p.all[*p.shown.get(*n)?].1.clone()))?),
                Spot::Less(i) if mark(*i) => "less".into(),
                Spot::More(i) if mark(*i) => "more".into(),
                Spot::Track(i) if mark(*i) => format!("track {}", r.size.w),
                Spot::Field(i) if mark(*i) => "field".into(),
                Spot::Press(i) if mark(*i) => "press".into(),
                Spot::Remove(i) if mark(*i) => "remove".into(),
                Spot::What(i) if mark(*i) => "what".into(),
                Spot::Reset => "reset".into(),
                Spot::Close => "close".into(),
                Spot::Search => "search".into(),
                _ => return None,
            };
            Some((r.loc.x + r.size.w / 2, r.loc.y + r.size.h / 2, name))
        }).collect()
    }
}

/// Everything as it is at first, except for the theme.
fn usual(config: &Config) -> Config {
    let mut usual = Config::default();
    (usual.look.theme, usual.look.theme_name) = (config.look.base(&config.look.theme_name).unwrap_or(usual.look.theme), config.look.theme_name.clone());
    usual
}

fn hertz(mode: &Mode) -> i32 {
    (mode.refresh + 500) / 1000
}

fn at(r: Px, inside: Px) -> Px {
    px(inside.loc.x + r.loc.x, inside.loc.y + r.loc.y, r.size.w, r.size.h)
}

/// For what is less important, but still has to be read.
fn quiet(t: &theme::Theme) -> Rgb {
    mix(t.dim, t.text, 0.35)
}

/// What the button says that adds a line to one of the lists.
fn add(key: &str) -> &'static str {
    match key {
        "bind" => "Add a shortcut",
        "rule" => "Add a rule",
        "start" => "Add a program",
        "picture" => "Add pictures",
        "picture_folder" => "Add a folder",
        "module" => "Add a part",
        "tile" => "Add a tile",
        "module_click" | "widget_click" => "Add a click",
        "widget" => "Add a widget",
        "dock_icon" => "Add an icon",
        "env" => "Add a variable",
        _ => "Add",
    }
}

fn inks(t: &theme::Theme) -> Inks {
    Inks { text: t.text, marked: mix(t.background, t.accent, 0.35), caret: t.accent }
}

struct Pen<'a> {
    c: Canvas,
    fonts: &'a mut Fonts,
    look: &'a Look,
    /// how much of a new page has been written
    written: f32,
    magic: Vec<char>,
}

impl Pen<'_> {
    /// Text that writes itself, letter by letter out of runes, while a page is new.
    fn say(&mut self, mut x: i32, y: i32, text: &str, colour: Rgb, bold: bool) -> i32 {
        if self.written >= 1.0 || self.magic.is_empty() {
            return self.c.text(self.fonts, x, y, text, colour, bold);
        }
        for ch in text.chars() {
            let turn = noise(x, y, 3) * 0.55 + (y as f32 / self.c.h.max(1) as f32) * 0.25;
            let step = (self.written - turn) / 0.2;
            if step >= 1.0 {
                self.c.text(self.fonts, x, y, &ch.to_string(), colour, bold);
            } else if step > 0.0 && ch != ' ' {
                let rune = self.magic[(noise(x, y, (self.written * 14.0) as u32) * self.magic.len() as f32) as usize % self.magic.len()];
                self.c.text(self.fonts, x, y, &rune.to_string(), self.look.theme.accent, true);
            }
            x += char_cols(ch) * CW;
        }
        x
    }

    /// Text that ends at `x`.
    fn count(&mut self, text: &str, x: i32, y: i32, colour: Rgb, bold: bool) {
        self.say(x - text_cols(text) * CW, y, text, colour, bold);
    }

    fn switch(&mut self, r: Px, is: bool, hot: bool) {
        let t = &self.look.theme;
        self.c.round(r, r.size.h / 2, if is { t.accent } else { t.raised });
        if !is {
            self.c.ring(r, r.size.h / 2, 1, |_, _| t.line);
        }
        let knob = r.size.h - 4;
        let x = if is { r.loc.x + r.size.w - knob - 2 } else { r.loc.x + 2 };
        self.c.round(px(x, r.loc.y + 2, knob, knob), knob / 2, if is { ink(t.accent) } else if hot { t.text } else { t.dim });
    }

    fn sign(&mut self, r: Px, sign: &str, hot: bool, on: bool) {
        let t = &self.look.theme;
        if hot {
            self.c.round(r, 7, t.accent);
        }
        let colour = if hot { ink(t.accent) } else if on { t.accent } else { t.dim };
        self.c.text(self.fonts, r.loc.x + (r.size.w - CW) / 2, r.loc.y + (r.size.h - CH) / 2, sign, colour, true);
    }

    fn cross(&mut self, r: Px, hot: bool, on: bool) {
        let t = &self.look.theme;
        if hot {
            self.c.round(r, 7, t.alert);
        }
        let colour = if hot { ink(t.alert) } else if on { t.text } else { t.dim };
        let (x, y) = ((r.loc.x + r.size.w / 2) as f32, (r.loc.y + r.size.h / 2) as f32);
        self.c.stroke((x - 4.0, y - 4.0), (x + 4.0, y + 4.0), 1.6, colour);
        self.c.stroke((x - 4.0, y + 4.0), (x + 4.0, y - 4.0), 1.6, colour);
    }

    /// A box with text in it, and a caret while it is being typed. `none` stands for no text at all.
    fn field(&mut self, r: Px, text: &str, none: &str, edit: Option<&Edit>, on: bool) {
        let t = &self.look.theme;
        // darker than a choice, as the search is: here something can be written
        self.c.round(r, 7, t.background);
        if edit.is_none() {
            self.c.ring(r, 7, 1, |_, _| if on { t.dim } else { t.line });
        }
        let (x, y, cols) = (r.loc.x + FIELD, r.loc.y + (r.size.h - CH) / 2, (r.size.w - 2 * FIELD) / CW);
        let Some(edit) = edit else {
            let (text, colour) = if text.is_empty() { (none, quiet(t)) } else { (text, if on { t.text } else { mix(t.dim, t.text, 0.6) }) };
            self.say(x, y, &fit(text, cols), colour, on && !text.is_empty());
            return;
        };
        self.c.ring(r, 7, 2, |_, _| t.accent);
        edit.line.paint(&mut self.c, self.fonts, (x, y), cols - if edit.lists { 2 } else { 0 }, &inks(t), false);
    }

    /// Keys, each on its own cap, ending at `x`.
    fn caps(&mut self, keys: &str, end: i32, y: i32, hot: bool) {
        let t = &self.look.theme;
        // all as wide as the longest of super, shift, ctrl and alt, so they stand in columns
        let wide = |key: &str| text_cols(key).max(5) * CW + 12;
        let all = keys.split('+').map(|key| wide(key) + 5).sum::<i32>() - 5;
        let mut x = end - all.max(Panel::KEYS);
        for key in keys.split('+') {
            let r = px(x, y - 1, wide(key), CH + 2);
            self.c.round(r, 6, if hot { t.accent } else { t.raised });
            self.say(x + (r.size.w - text_cols(key) * CW) / 2, y, key, if hot { ink(t.accent) } else { t.text }, false);
            x += r.size.w + 5;
        }
    }

    /// In place of the keys, while waiting for them.
    fn press(&mut self, x: i32, y: i32) {
        let t = &self.look.theme;
        let text = "press the keys";
        let wide = text_cols(text) * CW + 16;
        self.c.round(px(x - wide, y - 1, wide, CH + 2), 6, t.accent);
        self.c.text(self.fonts, x - wide + 8, y, text, ink(t.accent), true);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Effect;

    fn panel(text: &str) -> Panel {
        let mode = |w, h, hz| Mode { size: (w, h), refresh: hz * 1000, wanted: false };
        let config = Config::default();
        let around = Around { modes: vec![mode(1920, 1080, 60), mode(1920, 1080, 100), mode(1280, 720, 60)], fonts: vec!["A Mono".into()], facts: vec![("Card", "x".into())], app: "org.kde.dolphin".into() };
        let mut p = Panel::new(&config, around, px(0, 40, 1920, 1040));
        text.chars().for_each(|c| assert_eq!(p.key(Key::Type(c)), None));
        p
    }

    fn write(p: &mut Panel, text: &str) -> Option<Choice> {
        p.key(Key::Clear);
        text.chars().for_each(|c| assert_eq!(p.key(Key::Type(c)), None));
        p.key(Key::Choose)
    }

    fn set(key: &'static str, value: &str) -> Option<Choice> {
        Some(Choice::Set(key, value.into()))
    }

    #[test]
    fn turning_and_typing() {
        let mut p = panel("");
        p.go_to("Theme");
        assert_eq!((p.key(Key::Side(1)), p.key(Key::Side(-1))), (set("theme", "mocha"), set("theme", "paper")));
        // what is typed looks for a setting, wherever it is
        let mut p = panel("gap between windows");
        assert_eq!((p.key(Key::Side(1)), p.key(Key::Side(-1))), (set("gaps", "10"), set("gaps", "6")));
        assert_eq!((p.key(Key::Choose), write(&mut p, "17")), (None, set("gaps", "17")));
        // a mistake stays there to be corrected
        p.key(Key::Choose);
        assert_eq!(write(&mut p, "-3"), None);
        assert!(p.edit.is_some() && p.says.as_ref().is_some_and(|(_, wrong)| *wrong));
        assert_eq!(write(&mut p, "3"), set("gaps", "3"));
        let mut p = panel("resolution");
        // what is best has a number, and isn't there twice
        assert_eq!(p.choices(settings::find("resolution").unwrap()).iter().map(|c| c.1.as_str()).collect::<Vec<_>>(), ["1920x1080  (best)", "1280x720"]);
        assert_eq!((p.key(Key::Side(1)), p.key(Key::Side(-1))), (set("resolution", "1280x720"), set("resolution", "1280x720")));
        p.config.screen.resolution = Some((1280, 720));
        assert_eq!(p.key(Key::Side(1)), set("resolution", "best"));
        let refresh = settings::find("refresh").unwrap();
        assert_eq!(p.says_of(refresh, "best"), "60 Hz  (best)", "the best that this size can do");
        p.config.screen.resolution = None;
        assert_eq!(p.choices(refresh).iter().map(|c| c.1.as_str()).collect::<Vec<_>>(), ["100 Hz  (best)", "60 Hz"]);
        assert_eq!(p.says_of(refresh, "100"), "100 Hz  (best)");
        let mut p = panel("snow");
        assert_eq!(p.key(Key::Choose), set("snow", "off"));
        // letters of your own
        let mut p = panel("runeframe");
        assert_eq!(p.key(Key::Choose), None);
        assert_eq!(write(&mut p, "<=>|>=<|"), set("frame_text", "<=>|>=<|"));
    }

    #[test]
    fn editing_text() {
        let mut p = panel("sigil");
        p.key(Key::Choose);
        write(&mut p, "");
        p.key(Key::Choose);
        for key in [Key::Clear, Key::Type('a'), Key::Type('c'), Key::Side(-1), Key::Type('雪'), Key::End, Key::Type('d'), Key::Erase, Key::Home, Key::Delete, Key::Side(-1), Key::Erase] {
            assert_eq!(p.key(key), None);
        }
        assert_eq!(p.edit.as_ref().unwrap().line.text(), "雪c");
        assert!(p.back() && p.edit.is_none(), "one step back leaves it as it was");
        assert!(!p.back(), "a search alone keeps nothing open");
    }

    #[test]
    fn colours_are_mixed() {
        let mut p = panel("accent");
        assert_eq!(p.key(Key::Choose), None);
        assert_eq!(p.rows.len(), 4);
        let Some(Choice::Set("accent", first)) = p.key(Key::Side(1)) else { panic!() };
        assert_ne!(first, "#9fd8ff");
        // grey and back again doesn't lose the colour
        p.key(Key::Move(1));
        for _ in 0..70 { p.key(Key::Side(-1)); }
        assert!(p.mixing.unwrap().1[0] > 100.0 && p.mixing.unwrap().1[1] == 0.0);
        p.key(Key::Move(2));
        p.key(Key::Choose);
        assert_eq!(write(&mut p, "ff0000"), set("accent", "#ff0000"));
        // it goes back to what the theme says, and to the list it came from
        p.config = p.config.with("accent", "#ff0000").unwrap();
        assert_eq!((p.key(Key::Delete), p.key(Key::Choose)), (None, Some(Choice::Reset(Reset::Of(vec!["accent"])))));
        assert!(p.mixing.is_none());
    }

    #[test]
    fn lists_grow_and_shrink() {
        let mut p = panel("");
        p.config.runesmith = true;
        p.go(PAGES.iter().position(|p| p.name == "Rules").unwrap());
        p.key(Key::Choose);
        // rules for the app in front are there to be picked
        p.key(Key::Move(1));
        assert_eq!(p.key(Key::Choose), Some(Choice::Lines("rule", vec!["app:org.kde.dolphin float".into()])));
        p.key(Key::Choose);
        assert_eq!(write(&mut p, "nonsense"), None);
        assert!(p.edit.is_some());

        let mut p = panel("super+q");
        assert_eq!(p.rows[0], Row::Bind("super+q".into(), "close".into()));
        p.key(Key::Choose);
        assert!(p.listening());
        assert_eq!(p.heard("super+w"), Some(Choice::Lines("bind", vec!["super+q =".into(), "super+w = close".into()])));
        assert!(p.says.as_ref().unwrap().0.contains("browser"));
        assert_eq!(p.key(Key::Delete), Some(Choice::Lines("bind", vec!["super+q =".into()])));
        p.key(Key::Side(1));
        assert_eq!(write(&mut p, "kill"), Some(Choice::Lines("bind", vec!["super+q = kill".into()])));
        p.key(Key::Choose);
        assert_eq!((p.heard("esc"), p.listening()), (None, false));
    }

    #[test]
    fn the_mouse_reaches_everything() {
        let mut p = panel("gap between windows");
        let at = |p: &mut Panel, what: Spot, dx: i32| {
            let (r, _) = *p.spots.iter().find(|(_, s)| *s == what).unwrap();
            let (x, y) = (r.loc.x + dx, r.loc.y + r.size.h / 2);
            let spot = p.at((x, y)).unwrap();
            p.point_at(Some(spot));
            assert_eq!(p.hot, Some(what));
            p.click(x)
        };
        assert_eq!(at(&mut p, Spot::More(0), 3), set("gaps", "10"));
        assert_eq!(at(&mut p, Spot::Track(0), 0), set("gaps", "0"));
        assert_eq!(p.pull(5000), set("gaps", "40"));
        p.release();
        assert_eq!(p.pull(0), None);
        // what was typed counts when something else is clicked, but not if nothing was
        assert_eq!(at(&mut p, Spot::Field(0), 3), None);
        assert_eq!((at(&mut p, Spot::More(0), 3), p.edit.is_none()), (set("gaps", "10"), true));
        at(&mut p, Spot::Field(0), 3);
        p.key(Key::Clear);
        p.key(Key::Type('5'));
        assert_eq!(at(&mut p, Spot::Page(3), 3), set("gaps", "5"));
        assert!(p.page == 3 && p.query.is_empty());
        // back to what it was at first, and the switches at the top
        let mut p = panel("gap between windows");
        assert_eq!(at(&mut p, Spot::Reset, 3), None);
        assert!(p.pick.is_none() && p.says.as_ref().is_some_and(|(_, wrong)| !wrong), "there is nothing to do");
        p.config.look.gaps = 3;
        p.fill();
        let back = |which| Some(Choice::Reset(which));
        assert_eq!((at(&mut p, Spot::Reset, 3), at(&mut p, Spot::Pick(0), 3)), (None, back(Reset::Of(vec!["gaps"]))));
        // a click beside the list, and one on the button again, only close it
        for other in [Spot::Row(0), Spot::Reset] {
            at(&mut p, Spot::Reset, 3);
            assert!(p.resetting() && at(&mut p, other, 3).is_none() && !p.resetting());
        }
        // with the keyboard; everything asks first, and Enter twice is not enough
        assert_eq!((p.key(Key::Delete), p.key(Key::Move(1)), p.key(Key::Choose), p.key(Key::Choose)), (None, None, None, None));
        assert!(!p.resetting());
        assert_eq!((p.key(Key::Delete), p.key(Key::Move(1)), p.key(Key::Choose), p.key(Key::Move(1)), p.key(Key::Choose)), (None, None, None, None, back(Reset::All)));
        p.config.look.radius = 3;
        p.go_to("Windows");
        p.key(Key::Delete);
        assert_eq!(p.pick.as_ref().unwrap().all.iter().map(|(_, says)| says.as_str()).collect::<Vec<_>>(), ["The page Windows  (2 changed)", "Everything  (2 changed)"]);
        assert!(p.back() && !p.resetting());
        assert_eq!(at(&mut p, Spot::Top("descriptions"), 9), set("descriptions", "off"));
    }

    #[test]
    fn lists_to_pick_from() {
        let mut p = panel("open with");
        p.key(Key::Choose);
        assert!(p.edit.is_none() && p.pick.as_ref().is_some_and(|l| l.at == Some(0) && l.shown.len() == Effect::NAMES.len()));
        assert_eq!((p.key(Key::Move(1)), p.key(Key::Choose)), (None, set("open", "unroll")));
        // nothing can be written there: letters go to the line that begins with them, and the list stays whole
        let marked = |p: &Panel| p.pick.as_ref().map(|l| l.all[l.shown[l.at.unwrap()]].0.clone()).unwrap();
        p.key(Key::Choose);
        "sl".chars().for_each(|c| assert_eq!(p.key(Key::Type(c)), None));
        assert_eq!((marked(&p).as_str(), p.edit.is_none(), p.pick.as_ref().unwrap().shown.len()), ("slide", true, Effect::NAMES.len()));
        // one that leads nowhere begins anew, and the same one again is the next line with it
        "xf".chars().for_each(|c| assert_eq!(p.key(Key::Type(c)), None));
        assert_eq!(p.key(Key::Choose), set("open", "fade"));
        assert!(p.pick.is_none() && p.edit.is_none());
        // one step back closes the list, the next one the settings
        p.key(Key::Choose);
        assert!(p.back() && p.pick.is_none() && !p.back());
        let mut p = panel("font");
        p.key(Key::Choose);
        p.key(Key::Type('a'));
        assert_eq!((marked(&p).as_str(), p.key(Key::Choose)), ("A Mono", set("font", "A Mono")));
        // the mouse, and a click elsewhere changes nothing
        p.key(Key::Choose);
        let (r, spot) = *p.spots.iter().find(|(_, s)| *s == Spot::Pick(1)).unwrap();
        p.point_at(p.at((r.loc.x + 9, r.loc.y + 9)));
        assert_eq!((p.hot, p.click(r.loc.x + 9)), (Some(spot), set("font", "A Mono")));
        for (_ , other) in [(0, Spot::Field(0)), (1, Spot::Page(2))] {
            p.key(Key::Choose);
            assert!(p.pick.is_some());
            p.point_at(p.spots.iter().position(|(_, s)| *s == other));
            assert_eq!((p.click(20), p.pick.is_none(), p.edit.is_none()), (None, true, true));
        }
        assert_eq!(p.page, 2);
        // where anything goes, what was typed counts, and finds what is like it
        let mut p = panel("snowflakes");
        p.key(Key::Choose);
        "x y".chars().for_each(|c| assert_eq!(p.key(Key::Type(c)), None));
        assert_eq!(p.key(Key::Choose), set("snow_letters", "x y"));
        p.key(Key::Choose);
        p.key(Key::Type('♥'));
        assert_eq!((p.pick.as_ref().unwrap().shown.len(), p.key(Key::Move(1)), p.key(Key::Choose)), (1, None, set("snow_letters", "♥ ♡ ·")));
    }

    #[test]
    fn only_runesmiths_see_it_all() {
        let mut p = panel("");
        let shown = |p: &Panel, key: &str| p.rows.iter().any(|r| matches!(r, Row::One(s) if s.key == key));
        p.go(PAGES.iter().position(|p| p.name == "Windows").unwrap());
        assert!(shown(&p, "gaps") && !shown(&p, "frame_colors_inactive") && !shown(&p, "frame_text"));
        p.config.runesmith = true;
        p.config.look.frame = crate::config::Frame::Own;
        p.fill();
        assert!(shown(&p, "frame_colors_inactive") && shown(&p, "frame_text") && !shown(&p, "radius"));
        // a page with nothing for others says so
        let mut p = panel("");
        p.go(PAGES.iter().position(|p| p.name == "Rules").unwrap());
        assert_eq!(p.rows, [Row::Nothing("Everything here is for runesmiths"), Row::Hidden(1)]);
        // by the name of their group, in any order, and lists too
        for (query, first) in [("pockets", "pocket_at"), ("width pocket", "pocket_wide"), ("pointer size", "cursor_size"), ("do not disturb", "quiet"), ("windows open", "open"), ("float remember", "float_remember")] {
            assert!(matches!(panel(query).rows[0], Row::One(s) if s.key == first), "{query}: {:?}", panel(query).rows);
        }
        let rows = panel("start").rows;
        let add = rows.iter().position(|r| matches!(r, Row::Add(s) if s.key == "start")).unwrap();
        assert!(matches!((&rows[0], &rows[add + 1], &rows[add + 2]), (Row::Head("Own programs", _), Row::Head("Also found", _), Row::One(_))), "{rows:?}");
        // looking for one tells that there is more
        let mut p = panel("graph length");
        assert_eq!(p.rows, [Row::Nothing("Nothing here has a name like that"), Row::Hidden(1)]);
        assert_eq!((p.at, p.key(Key::Choose)), (1, set("runesmith", "on")));
        // lines get lower without their descriptions
        let mut p = panel("gap between windows");
        let tall = p.tall(0);
        p.config.descriptions = false;
        assert!(p.tall(0) == ROW && tall > ROW);
    }

    #[test]
    fn sound_is_live() {
        let mut p = panel("");
        p.go(PAGES.iter().position(|p| p.name == "Sound").unwrap());
        assert!(p.rows.iter().filter(|r| matches!(r, Row::Nothing(_))).count() == 2);
        let device = |id, on| crate::sound::Device { id, name: format!("Box {id}"), muted: false, volume: 40, on };
        p.hear(Sound { speakers: vec![device(5, true), device(6, false)], microphones: Vec::new(), apps: Vec::new() });
        assert_eq!(p.key(Key::Side(1)), Some(Choice::Sound("speakers", "Box 6".into())));
        p.key(Key::Move(1));
        assert_eq!(p.key(Key::Side(1)), Some(Choice::Sound("speakers_volume", "45".into())));
        assert_eq!(p.sound("speakers_volume", "45").unwrap(), ["set-volume", "5", "45%"]);
        assert!(p.lines().iter().any(|l| l.2 == "* Volume 45"), "{:?}", p.lines());
    }

    /// Any page on any screen has to be drawable, however far a new page has written itself.
    #[test]
    fn draws_everywhere() {
        let (look, mut fonts) = (Look::default(), Fonts::load("").unwrap());
        for room in [px(0, 0, 320, 200), px(0, 0, 640, 360), px(0, 40, 1920, 1040)] {
            let mut p = panel("");
            p.refresh(&Config::default(), room);
            // everything runesmiths see is only looked at on the smallest screen, where it is the hardest
            for page in 0..PAGES.len() * if room.size.w == 320 { 2 } else { 1 } {
                p.config.runesmith = page >= PAGES.len();
                p.go(page);
                for ms in [90, 5000] {
                    p.prepare(&look, Duration::from_millis(ms));
                    p.paint(&look, &mut fonts, Duration::from_millis(ms));
                }
                p.key(Key::End);
                assert!(p.top + p.shown_from(p.top) >= p.rows.len(), "{page}");
                p.key(Key::Choose);
                p.paint(&look, &mut fonts, Duration::from_secs(9));
                p.wheel(-90);
                let seen = p.top..p.top + p.shown_from(p.top);
                assert!(seen.contains(&p.at) || !p.rows[seen].iter().any(Row::can_be_marked), "{page}");
                p.back();
            }
        }
    }
}
