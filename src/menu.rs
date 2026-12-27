//! What opens over everything: apps, windows, settings, power, and the small menus of the bar.

use std::time::Duration;

use smithay::input::keyboard::{Keysym, ModifiersState};

use crate::{
    apps::{self, App},
    canvas::{Canvas, Picture, Px, px},
    config::{Config, Effect, Look},
    drops::Act,
    frame,
    motion::{Run, lerp},
    panel::Panel,
    share::What,
    shell::Wm,
    text::{CH, CW, Fonts, fit, text_cols},
    theme::{ink, mix},
    ui::BarPart,
    ways::Way,
};

const ROW: i32 = 34;
const HEAD: i32 = 50;
const PAD: i32 = 12;
const CARD: i32 = 124;
/// the names in front of something to pull, in letters
const NAME: i32 = 18;
/// from the bar to a menu of it
const APART: i32 = 6;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Apps,
    Windows,
    Settings,
    Power,
    /// what an app may see of the screen
    Share,
    /// belongs to something in the bar
    Drop(BarPart),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Power {
    Lock,
    Suspend,
    LogOut,
    Restart,
    ShutDown,
}

#[derive(Clone, PartialEq, Debug)]
pub enum Choice {
    Run(String),
    Window(u64),
    Power(Power),
    /// a setting and its new value
    Set(&'static str, String),
    /// the same, for the speakers and microphones
    Sound(&'static str, String),
    /// all lines of a setting that can be there many times
    Lines(&'static str, Vec<String>),
    SaveTheme(String),
    EditConfig,
    /// or nothing at all
    Share(Option<What>),
    /// something in a menu of the bar, which stays open
    Act(Act),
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
}

#[derive(Clone, PartialEq, Debug)]
pub struct Item {
    pub form: Form,
    pub label: String,
    pub note: String,
    words: String,
    pub icon: char,
    pub choice: Choice,
}

impl Item {
    pub fn new(label: impl Into<String>, note: impl Into<String>, choice: Choice) -> Self {
        Self { form: Form::Line, label: label.into(), note: note.into(), words: String::new(), icon: ' ', choice }
    }

    pub fn act(form: Form, icon: char, label: impl Into<String>, note: impl Into<String>, act: Act) -> Self {
        Self { form, icon, ..Self::new(label, note, Choice::Act(act)) }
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

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Key {
    Type(char),
    Erase,
    Clear,
    Move(i32),
    Tab(i32),
    /// left or right
    Side(i32),
    Page(i32),
    Home,
    End,
    Delete,
    Choose,
    Close,
}

impl Key {
    pub fn from(mods: ModifiersState, sym: Keysym) -> Option<Self> {
        Some(match sym {
            Keysym::Escape => Self::Close,
            Keysym::Return | Keysym::KP_Enter => Self::Choose,
            Keysym::Up => Self::Move(-1),
            Keysym::ISO_Left_Tab => Self::Tab(-1),
            Keysym::Down => Self::Move(1),
            Keysym::Left => Self::Side(-1),
            Keysym::Right => Self::Side(1),
            Keysym::Tab => Self::Tab(if mods.shift { -1 } else { 1 }),
            Keysym::Home => Self::Home,
            Keysym::End => Self::End,
            Keysym::Delete => Self::Delete,
            Keysym::Page_Up => Self::Page(-1),
            Keysym::Page_Down => Self::Page(1),
            Keysym::BackSpace if mods.ctrl => Self::Clear,
            Keysym::BackSpace => Self::Erase,
            Keysym::u if mods.ctrl => Self::Clear,
            _ if mods.ctrl || mods.alt || mods.logo => return None,
            _ => Self::Type(sym.key_char().filter(|c| !c.is_control())?),
        })
    }

    pub fn repeats(self) -> bool {
        !matches!(self, Self::Choose | Self::Close)
    }
}

pub struct Menu {
    pub kind: Kind,
    title: String,
    query: String,
    items: Vec<Item>,
    /// what matches the query, as places in `items`
    shown: Vec<usize>,
    /// the marked line, as a place in `shown`
    at: usize,
    top: usize,
    rows: usize,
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
    pub picture: Picture,
    pub open: Run,
    /// shows how things come or go (true) while it is being chosen
    pub demo: Option<(Effect, Way, bool, Run)>,
    /// the mark on its way to `at`: from where, to where
    glide: (f32, usize, Option<Run>),
    /// the settings are more than a list
    pub panel: Option<Box<Panel>>,
}

impl Menu {
    fn new(kind: Kind, title: &str, items: Vec<Item>, width: i32, look: &Look, screen: Px, open: Run) -> Self {
        let rim = frame::rim(look);
        let mut menu = Self {
            kind, title: title.into(), query: String::new(), items, shown: Vec::new(), at: 0, top: 0, rows: 1,
            rect: px(0, 0, width, 0), rim, head: if kind == Kind::Apps || rim.1 == 0 { HEAD } else { PAD / 2 }, anchor: None, button: None, pulls: None,
            picture: Picture::default(), open, demo: None, glide: (0.0, 0, None), panel: None,
        };
        menu.search();
        menu.lay(width, screen);
        menu
    }

    /// Finds its size, and its place on the screen.
    fn lay(&mut self, width: i32, screen: Px) {
        let room = (screen.size.w - 2 * PAD - 2 * self.rim.0, screen.size.h - 2 * PAD - 2 * self.rim.1);
        let wanted = if self.kind == Kind::Apps { 12 } else { self.items.len().max(1) };
        let (w, h) = if let Some(panel) = &self.panel {
            panel.size
        } else if self.kind == Kind::Power {
            let n = self.items.len().max(1) as i32;
            self.rows = self.items.len().max(1);
            // narrower where they wouldn't fit side by side
            (n * CARD.min((room.0 - 2 * PAD) / n) + 2 * PAD, CARD + 2 * PAD)
        } else {
            let rows = (wanted as i32).min((room.1 - self.head - PAD) / ROW).max(1);
            self.rows = rows as usize;
            (width.min(room.0), self.head + rows * ROW + PAD / 2)
        };
        // whole letters, for the frames that are made of them
        let whole = |n: i32, one: i32| (n.max(1) + one - 1) / one * one;
        let (w, h) = (whole(w, CW) + 2 * self.rim.0, whole(h, CH) + 2 * self.rim.1);
        let middle = (screen.loc.x + (screen.size.w - w) / 2, screen.loc.y + (screen.size.h - h) / 2);
        let (x, y) = self.anchor.map_or(middle, |a| {
            let end = (screen.loc.x + screen.size.w, screen.loc.y + screen.size.h);
            let (along_x, along_y) = (a.loc.x + (a.size.w - w) / 2, a.loc.y + (a.size.h - h) / 2);
            let (x, y) = if a.size.w == 0 { (a.loc.x, a.loc.y) }
                else if a.loc.y >= end.1 { (along_x, end.1 - h - APART) }
                else if a.loc.x >= end.0 { (end.0 - w - APART, along_y) }
                else if a.loc.x + a.size.w <= screen.loc.x { (screen.loc.x + APART, along_y) }
                else { (along_x, screen.loc.y + APART) };
            (x.min(end.0 - w - APART).max(screen.loc.x + APART), y.min(end.1 - h - APART).max(screen.loc.y + APART))
        });
        self.rect = px(x, y, w, h);
    }

    pub fn apps(all: Vec<App>, look: &Look, screen: Px, open: Run) -> Self {
        let item = |a: App| Item { words: a.words().into(), ..Item::new(a.name, "", Choice::Run(a.command)) };
        Self::new(Kind::Apps, "Apps", all.into_iter().map(item).collect(), 600, look, screen, open)
    }

    /// All windows, the last used first, with the one before the current one marked.
    pub fn windows(wm: &Wm, look: &Look, screen: Px, open: Run) -> Self {
        let note = |w: &crate::shell::Win| if w.minimized { "hidden".into() } else { ((w.ws + 1) % 10).to_string() };
        let items = wm.by_last_use().map(|w| Item::new(w.title(), note(w), Choice::Window(w.id)));
        let mut menu = Self::new(Kind::Windows, "Windows", items.collect(), 760, look, screen, open);
        if wm.focused().is_some() {
            menu.step(1);
        }
        menu.glide.0 = menu.at as f32;
        menu.glide.1 = menu.at;
        menu
    }

    pub fn share(title: String, choices: Vec<(String, String, Option<What>)>, look: &Look, screen: Px, open: Run) -> Self {
        let items = choices.into_iter().map(|(label, note, what)| Item::new(label, note, Choice::Share(what))).collect();
        Self::new(Kind::Share, &title, items, 640, look, screen, open)
    }

    pub fn power(look: &Look, screen: Px, open: Run) -> Self {
        let all = [
            ("Lock", '\u{f033e}', Power::Lock), ("Suspend", '\u{f0904}', Power::Suspend), ("Log out", '\u{f0343}', Power::LogOut),
            ("Restart", '\u{f0709}', Power::Restart), ("Shut down", '\u{f0425}', Power::ShutDown),
        ];
        let item = |(label, icon, power)| Item { icon, ..Item::new(label, "", Choice::Power(power)) };
        Self::new(Kind::Power, "Power", all.into_iter().map(item).collect(), 0, look, screen, open)
    }

    pub fn settings(panel: Panel, look: &Look, screen: Px, open: Run) -> Self {
        let mut menu = Self::new(Kind::Settings, "Settings", Vec::new(), 0, look, screen, open);
        menu.panel = Some(Box::new(panel));
        menu.lay(0, screen);
        menu
    }

    /// Hangs on the part of the bar at `anchor`.
    pub fn drop(part: BarPart, anchor: Px, (title, items): (String, Vec<Item>), look: &Look, screen: Px, open: Run) -> Self {
        let mut menu = Self::new(Kind::Drop(part), &title, items, Self::DROP, look, screen, open);
        (menu.anchor, menu.button) = (Some(anchor), Some(anchor));
        menu.lay(Self::DROP, screen);
        // what can only be read is above the first line that can be marked
        menu.top = 0;
        menu.mark(menu.at);
        menu.glide = (menu.at as f32, menu.at, None);
        menu
    }

    const DROP: i32 = 480;

    /// Shows what is there now, with the mark where it was.
    pub fn renew(&mut self, (title, items): (String, Vec<Item>), screen: Px) {
        if (&title, &items) == (&self.title, &self.items) {
            return;
        }
        // whatever is marked stays marked, even if others came or went above it
        let marked = self.items.get(self.at).map(|i| (i.label.clone(), i.form == Form::Line));
        let (at, top, wrote) = (self.at, self.top, self.asks_for_text());
        (self.title, self.items) = (title, items);
        self.shown = (0..self.items.len()).collect();
        self.lay(Self::DROP, screen);
        self.top = top.min(self.shown.len().saturating_sub(self.rows));
        let same = marked.and_then(|(label, _)| self.items.iter().position(|i| i.can_be_marked() && i.label == label));
        // a line to type into that just came is what the next key is for
        self.mark(self.written().filter(|_| !wrote).or(same).unwrap_or(at));
    }

    /// Where what is in it begins on the screen.
    pub fn inside(&self) -> (i32, i32) {
        (self.rect.loc.x + self.rim.0, self.rect.loc.y + self.rim.1)
    }

    fn wide(&self) -> i32 {
        self.rect.size.w - 2 * self.rim.0
    }

    /// Shows the settings as they are now.
    pub fn refresh(&mut self, config: &Config, room: Px) {
        self.rim = frame::rim(&config.look);
        if let Some(panel) = &mut self.panel {
            panel.refresh(config, Self::less(room, self.rim));
            self.lay(0, room);
        }
    }

    /// The room for what is in a frame.
    pub fn less(room: Px, rim: (i32, i32)) -> Px {
        px(room.loc.x + rim.0, room.loc.y + rim.1, room.size.w - 2 * rim.0, room.size.h - 2 * rim.1)
    }

    fn search(&mut self) {
        let mut hits: Vec<(u8, usize)> = self.items.iter().enumerate()
            .filter_map(|(i, item)| Some((apps::rank(&item.label, &item.words, &self.query)?, i)))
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
        if let Some(panel) = &mut self.panel {
            return panel.wheel(by);
        }
        let all = self.shown.len() as i32;
        let next = (1..=all).map(|n| (self.at as i32 + by + (n - 1) * by.signum()).rem_euclid(all) as usize);
        if let Some(line) = next.into_iter().find(|line| by != 0 && self.item(*line).is_some_and(Item::can_be_marked)) {
            self.mark(line);
        }
    }

    /// Marks this line, or the nearest one that can be.
    fn mark(&mut self, at: usize) {
        let at = at.min(self.shown.len().saturating_sub(1));
        let nearest = (0..self.shown.len()).filter(|i| self.item(*i).is_some_and(Item::can_be_marked)).min_by_key(|i| i.abs_diff(at));
        self.at = nearest.unwrap_or(at);
        self.top = self.top.clamp((self.at + 1).saturating_sub(self.rows), self.at);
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
        match key {
            Key::Type(c) if self.kind == Kind::Apps => {
                self.query.push(c);
                self.search();
            }
            Key::Type(c) if self.asks_for_text() => self.query.push(c),
            Key::Erase if self.kind != Kind::Apps => { self.query.pop(); }
            Key::Clear if self.kind != Kind::Apps => self.query.clear(),
            Key::Erase if self.query.pop().is_some() => self.search(),
            Key::Clear if !self.query.is_empty() => {
                self.query.clear();
                self.search();
            }
            Key::Move(by) | Key::Tab(by) => self.step(by),
            Key::Side(by) if self.kind == Kind::Power => self.step(by),
            Key::Side(by) => if let Some(Item { form: Form::Slide(now), choice, .. }) = self.item(self.at) {
                return Self::slid(choice, now + 5 * by);
            },
            Key::Page(by) => self.mark((self.at as i32 + by * self.rows as i32).max(0) as usize),
            Key::Choose => {
                // whatever is marked, this is what was typed for
                if let Some(at) = self.written().filter(|_| !self.query.is_empty()) {
                    self.mark(at);
                }
                return self.chosen();
            }
            _ => {}
        }
        None
    }

    /// The line that something is typed into.
    fn written(&self) -> Option<usize> {
        self.shown.iter().position(|i| matches!(self.items[*i].form, Form::Secret | Form::Write))
    }

    fn asks_for_text(&self) -> bool {
        self.written().is_some()
    }

    /// Lets the user type, with this to begin with.
    pub fn ask_for_text(&mut self, before: &str) {
        self.query = before.into();
    }

    fn slid(choice: &Choice, to: i32) -> Option<Choice> {
        let Choice::Act(act) = choice else { return None };
        Some(Choice::Act(act.at(to.clamp(0, 100))))
    }

    /// What a press on the marked line means. On something to pull it is what its icon does.
    pub fn chosen(&self) -> Option<Choice> {
        let item = self.item(self.at).filter(|i| i.can_be_marked())?;
        match (&item.form, &item.choice) {
            (Form::Slide(_), Choice::Act(act)) => act.other().map(Choice::Act),
            (Form::Secret | Form::Write, Choice::Act(act)) => Some(Choice::Act(act.with(&self.query))),
            (_, choice) => Some(choice.clone()),
        }
    }

    /// Where a line is in the picture; `row` counts from the top of what is shown.
    fn spot(&self, row: f32) -> Px {
        if self.kind == Kind::Power {
            let wide = (self.wide() - 2 * PAD) / self.rows.max(1) as i32;
            px(PAD + (row * wide as f32) as i32, PAD, wide, CARD)
        } else {
            px(PAD, self.head + (row * ROW as f32) as i32, self.wide() - 2 * PAD, ROW)
        }
    }

    /// What can be pulled in a line, in whole letters.
    fn track(&self) -> Px {
        let from = PAD + 12 + 28 + NAME * CW + CW;
        let to = self.wide() - PAD - 12 - 6 * CW;
        px(from, 0, ((to - from) / CW).max(1) * CW, ROW)
    }

    /// The line at a pixel of the screen.
    pub fn line_at(&self, x: i32, y: i32) -> Option<usize> {
        let inside = self.inside();
        let at = (x - inside.0, y - inside.1);
        if let Some(panel) = &self.panel {
            return panel.at(at);
        }
        (0..self.rows).find(|row| self.spot(*row as f32).contains(at)).map(|row| self.top + row)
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
        self.chosen()
    }

    /// The mouse went to a pixel of the screen while a button was down.
    pub fn pull(&mut self, x: i32) -> Option<Choice> {
        let x = x - self.inside().0;
        if let Some(panel) = &mut self.panel {
            return panel.pull(x);
        }
        let (track, Item { form: Form::Slide(now), choice, .. }) = (self.track(), self.item(self.pulls?)?) else { return None };
        let to = ((x - track.loc.x) * 100 / track.size.w).clamp(0, 100);
        if to == *now { None } else { Self::slid(choice, to) }
    }

    pub fn release(&mut self) {
        self.pulls = None;
        if let Some(panel) = &mut self.panel {
            panel.release();
        }
    }

    /// Paints it. Returns whether something in it is still moving.
    pub fn draw(&mut self, look: &Look, fonts: &mut Fonts, now: Duration) -> bool {
        if let Some(panel) = &mut self.panel {
            let (moving, what) = panel.prepare(look, now);
            self.picture.show((look.stamp, what), || {
                let inside = panel.paint(look, fonts, now);
                frame::framed(inside, &self.title, None, look, fonts)
            });
            return moving;
        }
        if self.glide.1 != self.at {
            self.glide = (self.mark_at(now), self.at, Some(Run::new(now, 130, look)));
        }
        let mark = (self.mark_at(now) - self.top as f32).clamp(0.0, self.rows as f32 - 1.0);
        let lines: Vec<(usize, &Item)> = self.shown.iter().enumerate().skip(self.top).take(self.rows)
            .map(|(place, i)| (place, &self.items[*i])).collect();
        let texts: Vec<_> = lines.iter().map(|(place, item)| (place, item.form, item.icon, &item.label, &item.note)).collect();
        let what = (look.stamp, &self.query, &self.title, self.at, (mark * 200.0) as i32, texts, self.shown.len(), self.rows);
        // painted aside, because it needs the rest of the menu to look at
        let mut picture = std::mem::take(&mut self.picture);
        picture.show(what, || {
            let inside = self.paint(&lines, mark, look, fonts);
            frame::framed(inside, &self.title, None, look, fonts)
        });
        self.picture = picture;
        self.glide.2.is_some_and(|run| !run.over(now))
    }

    fn mark_at(&self, now: Duration) -> f32 {
        let (from, to, run) = self.glide;
        lerp(from as f64, to as f64, run.map_or(1.0, |run| run.eased(now))) as f32
    }

    fn paint(&self, lines: &[(usize, &Item)], mark: f32, look: &Look, fonts: &mut Fonts) -> Canvas {
        let t = &look.theme;
        let w = self.wide();
        let mut c = frame::sheet(look, w, self.rect.size.h - 2 * self.rim.1);
        let marked = mix(t.surface, t.accent, 0.2);
        if self.item(self.at).is_some_and(Item::can_be_marked) {
            c.round(self.spot(mark), if self.rim.1 > 0 { 0 } else if self.kind == Kind::Power { 12 } else { 8 }, marked);
        }
        if self.kind == Kind::Power {
            for (row, (place, item)) in lines.iter().enumerate() {
                let r = self.spot(row as f32);
                let (on, middle) = (*place == self.at, r.loc.x + r.size.w / 2);
                c.icon(fonts, item.icon, (middle, r.loc.y + 48), 38, if on { t.accent } else { t.text });
                c.text(fonts, middle - text_cols(&item.label) * CW / 2, r.loc.y + 84, &item.label, if on { t.text } else { t.dim }, on);
            }
            return c;
        }

        let (left, right, y) = (PAD + 12, w - PAD - 12, (HEAD - CH) / 2);
        if self.kind == Kind::Apps {
            c.icon(fonts, '\u{f0349}', (left + 9, HEAD / 2), 18, t.accent);
            let count = self.shown.len().to_string();
            let end = right - text_cols(&count) * CW;
            c.text(fonts, end, y, &count, t.dim, false);
            // the end of a long search is what matters
            let mut tail = self.query.as_str();
            while text_cols(tail) > (end - left) / CW - 6 {
                tail = &tail[tail.chars().next().map_or(0, char::len_utf8)..];
            }
            let x = c.text(fonts, left + 32, y, tail, t.text, true);
            c.round(px(x + 1, y + 1, 2, CH - 2), 1, t.accent);
        } else if self.head == HEAD {
            c.text(fonts, left, y, &fit(&self.title, (right - left) / CW), t.text, true);
        }
        if self.head == HEAD {
            c.rect(px(PAD, HEAD - 5, w - 2 * PAD, 1), t.line);
        }

        let query = if self.kind == Kind::Apps { self.query.trim().to_lowercase() } else { String::new() };
        // names begin at the same place, whether they have a picture or not
        let icons = self.items.iter().any(|i| i.icon != ' ');
        for (row, (place, item)) in lines.iter().enumerate() {
            let r = self.spot(row as f32);
            let (y, on) = (r.loc.y + (ROW - CH) / 2, *place == self.at && item.can_be_marked());
            if item.form == Form::Head {
                let x = c.text(fonts, left, y, &item.label, t.accent, true);
                c.rect(px(x + CW, y + CH / 2, (right - x - CW).max(0), 1), t.line);
                continue;
            }
            if let Form::Week(today) = item.form {
                // in the middle, and the names of the days stand back
                let x = (w - 26 * CW) / 2;
                if let Some(column) = today {
                    c.round(px(x + column as i32 * 4 * CW - 6, r.loc.y + 3, 2 * CW + 12, ROW - 6), if self.rim.1 > 0 { 0 } else { 6 }, t.accent);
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
            let from = if icons { left + 28 } else { left };
            let front = if item.form == Form::Text { t.dim } else { t.text };
            if item.icon != ' ' {
                c.icon(fonts, item.icon, (left + 9, r.loc.y + ROW / 2), 18, if item.form == Form::Text { t.dim } else { t.accent });
            }
            if let Form::Slide(level) = item.form {
                c.text(fonts, from, y, &fit(&item.label, NAME), front, on);
                let track = self.track();
                let cells = track.size.w / CW;
                let full = (level * cells + 50) / 100;
                let bar = |ch: char, n: i32| ch.to_string().repeat(n.max(0) as usize);
                let quiet = !item.note.is_empty();
                let x = c.text(fonts, track.loc.x, y, &bar('■', full), if quiet { t.dim } else { t.accent }, false);
                c.text(fonts, x, y, &bar('·', cells - full), t.dim, false);
                let says = if quiet { item.note.clone() } else { format!("{level}%") };
                c.text(fonts, right - text_cols(&says) * CW, y, &says, if quiet { t.dim } else { t.text }, on);
                continue;
            }
            if matches!(item.form, Form::Secret | Form::Write) {
                let x = c.text(fonts, from, y, &item.label, t.text, on) + CW;
                c.rect(px(x, y + CH + 2, right - x, 1), t.accent);
                let room = ((right - x) / CW - 1).max(1) as usize;
                let mut says = if item.form == Form::Write { self.query.clone() } else { "•".repeat(self.query.chars().count()) };
                // the end is where the typing is
                while text_cols(&says) > room as i32 {
                    says.remove(0);
                }
                let x = c.text(fonts, x, y, &says, t.text, false);
                c.rect(px(x + 1, y + 1, 2, CH - 2), t.accent);
                continue;
            }
            let switch = match item.form { Form::Switch(true) => "[■]", Form::Switch(false) => "[ ]", _ => "" };
            let end = if switch.is_empty() { right } else {
                let x = right - text_cols(switch) * CW;
                c.text(fonts, x, y, switch, if item.form == Form::Switch(true) { t.accent } else { t.dim }, true);
                x - CW
            };
            let note = fit(&item.note, (end - from) / CW / 2);
            let label = fit(&item.label, (end - from - text_cols(&note) * CW - 24) / CW);
            c.text(fonts, from, y, &label, front, on);
            // the letters that were typed
            if let Some(at) = label.to_lowercase().find(&query).filter(|_| !query.is_empty())
                && let (Some(before), Some(hit)) = (label.get(..at), label.get(at..at + query.len()))
            {
                let x = from + text_cols(before) * CW;
                c.rect(px(x, y, text_cols(hit) * CW, CH), if on { marked } else { t.surface });
                c.text(fonts, x, y, hit, t.accent, true);
            }
            if !note.is_empty() && item.form == Form::Text {
                c.text(fonts, end - text_cols(&note) * CW, y, &note, t.text, false);
            } else if !note.is_empty() {
                let wide = text_cols(&note) * CW + 14;
                c.round(px(end - wide, y - 1, wide, CH + 2), if self.rim.1 > 0 { 0 } else { 6 }, if on { t.accent } else { t.raised });
                c.text(fonts, end - wide + 7, y, &note, if on { ink(t.accent) } else { t.text }, on);
            }
        }
        // where this page is in the whole list
        if self.shown.len() > self.rows {
            let (all, tall) = (self.shown.len() as i32, self.rows as i32 * ROW);
            let size = (tall * self.rows as i32 / all).max(24);
            let from = self.top as i32 * (tall - size) / (all - self.rows as i32);
            c.round(px(w - 8, self.head + from, 4, size), 2, t.dim);
        }
        c
    }

    /// What it says, line by line, each with its middle on screen; the first is the search or the title.
    pub fn lines(&self) -> Vec<(i32, i32, String)> {
        let head = if self.kind == Kind::Apps { format!("> {}", self.query) } else { self.title.clone() };
        let (left, top) = self.inside();
        let at = |r: Px| (left + r.loc.x + r.size.w / 2, top + r.loc.y + r.size.h / 2);
        let mut out = vec![(self.rect.loc.x + self.rect.size.w / 2, if self.head == HEAD { top + HEAD / 2 } else { self.rect.loc.y + CH / 2 }, head)];
        if let Some(panel) = &self.panel {
            out.extend(panel.lines().into_iter().map(|(x, y, text)| (left + x, top + y, text)));
        }
        for (row, (place, i)) in self.shown.iter().enumerate().skip(self.top).take(self.rows).enumerate() {
            let (item, (x, y)) = (&self.items[*i], at(self.spot(row as f32)));
            let sign = match item.form {
                Form::Head => '#',
                Form::Text | Form::Week(_) => ' ',
                _ if place == self.at => '*',
                _ => '-',
            };
            let state = match item.form {
                Form::Switch(on) => if on { "on".into() } else { "off".into() },
                Form::Secret => "•".repeat(self.query.chars().count()),
                Form::Write => self.query.clone(),
                Form::Week(Some(day)) => format!("today {day}"),
                Form::Slide(level) => {
                    let track = self.track();
                    format!("{level}% {} {}", left + track.loc.x, track.size.w)
                }
                _ => String::new(),
            };
            let says = [&item.label, &item.note, &state].into_iter().filter(|s| !s.is_empty()).cloned().collect::<Vec<_>>().join(" ");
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
        assert_eq!(menu(1).line_at(x + 50, y + HEAD + ROW), None);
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
