//! What opens over everything: apps, windows, settings, power.

use std::time::Duration;

use smithay::input::keyboard::{Keysym, ModifiersState};

use crate::{
    apps::{self, App},
    canvas::{Canvas, Picture, Px, px},
    config::{Config, Look},
    motion::{Run, lerp},
    panel::Panel,
    share::What,
    shell::Wm,
    text::{CH, CW, Fonts, fit, text_cols},
    theme::{ink, mix},
};

const ROW: i32 = 34;
const HEAD: i32 = 50;
const PAD: i32 = 12;
const CARD: i32 = 124;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Apps,
    Windows,
    Settings,
    Power,
    /// what an app may see of the screen
    Share,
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
}

struct Item {
    label: String,
    note: String,
    words: String,
    icon: char,
    choice: Choice,
}

impl Item {
    fn new(label: impl Into<String>, note: impl Into<String>, choice: Choice) -> Self {
        Self { label: label.into(), note: note.into(), words: String::new(), icon: ' ', choice }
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
    /// on screen, in pixels
    pub rect: Px,
    pub picture: Picture,
    pub open: Run,
    /// the mark on its way to `at`: from where, to where
    glide: (f32, usize, Option<Run>),
    /// the settings are more than a list
    pub panel: Option<Box<Panel>>,
}

impl Menu {
    fn new(kind: Kind, items: Vec<Item>, width: i32, screen: Px, open: Run) -> Self {
        let wanted = if kind == Kind::Apps { 12 } else { items.len().max(1) };
        let (w, h, rows) = if kind == Kind::Power {
            let n = items.len().max(1) as i32;
            // narrower where they wouldn't fit side by side
            let wide = CARD.min((screen.size.w - 4 * PAD) / n);
            (n * wide + 2 * PAD, CARD + 2 * PAD, items.len())
        } else {
            let rows = (wanted as i32).min((screen.size.h - HEAD - 6 * PAD) / ROW).max(1);
            (width.min(screen.size.w - 2 * PAD), HEAD + rows * ROW + PAD, rows as usize)
        };
        let at = (screen.loc.x + (screen.size.w - w) / 2, screen.loc.y + (screen.size.h - h) / 2);
        let mut menu = Self {
            kind, title: format!("{kind:?}"), query: String::new(), items, shown: Vec::new(), at: 0, top: 0, rows,
            rect: px(at.0, at.1, w, h), picture: Picture::default(), open, glide: (0.0, 0, None), panel: None,
        };
        menu.search();
        menu
    }

    pub fn apps(all: Vec<App>, screen: Px, open: Run) -> Self {
        let item = |a: App| Item { words: a.words().into(), ..Item::new(a.name, "", Choice::Run(a.command)) };
        Self::new(Kind::Apps, all.into_iter().map(item).collect(), 600, screen, open)
    }

    /// All windows, the last used first, with the one before the current one marked.
    pub fn windows(wm: &Wm, screen: Px, open: Run) -> Self {
        let note = |w: &crate::shell::Win| if w.minimized { "hidden".into() } else { ((w.ws + 1) % 10).to_string() };
        let items = wm.by_last_use().map(|w| Item::new(w.title(), note(w), Choice::Window(w.id)));
        let mut menu = Self::new(Kind::Windows, items.collect(), 760, screen, open);
        if wm.focused().is_some() {
            menu.step(1);
        }
        menu.glide.0 = menu.at as f32;
        menu.glide.1 = menu.at;
        menu
    }

    pub fn share(title: String, choices: Vec<(String, String, Option<What>)>, screen: Px, open: Run) -> Self {
        let items = choices.into_iter().map(|(label, note, what)| Item::new(label, note, Choice::Share(what))).collect();
        Self { title, ..Self::new(Kind::Share, items, 640, screen, open) }
    }

    pub fn power(screen: Px, open: Run) -> Self {
        let all = [
            ("Lock", '\u{f033e}', Power::Lock), ("Suspend", '\u{f0904}', Power::Suspend), ("Log out", '\u{f0343}', Power::LogOut),
            ("Restart", '\u{f0709}', Power::Restart), ("Shut down", '\u{f0425}', Power::ShutDown),
        ];
        let item = |(label, icon, power)| Item { icon, ..Item::new(label, "", Choice::Power(power)) };
        Self::new(Kind::Power, all.into_iter().map(item).collect(), 0, screen, open)
    }

    pub fn settings(panel: Panel, screen: Px, open: Run) -> Self {
        let mut menu = Self { title: "Settings".into(), panel: Some(Box::new(panel)), ..Self::new(Kind::Settings, Vec::new(), 0, screen, open) };
        menu.centre(screen);
        menu
    }

    fn centre(&mut self, room: Px) {
        if let Some(panel) = &self.panel {
            let (w, h) = panel.size;
            self.rect = px(room.loc.x + (room.size.w - w) / 2, room.loc.y + (room.size.h - h) / 2, w, h);
        }
    }

    /// Shows the settings as they are now.
    pub fn refresh(&mut self, config: &Config, room: Px) {
        if let Some(panel) = &mut self.panel {
            panel.refresh(config, room);
            self.centre(room);
        }
    }

    fn search(&mut self) {
        let mut hits: Vec<(u8, usize)> = self.items.iter().enumerate()
            .filter_map(|(i, item)| Some((apps::rank(&item.label, &item.words, &self.query)?, i)))
            .collect();
        // stable, so equal matches stay in their order
        hits.sort_by_key(|(rank, _)| *rank);
        self.shown = hits.into_iter().map(|(_, i)| i).collect();
        (self.at, self.top) = (0, 0);
    }

    /// Goes around at the ends.
    pub fn step(&mut self, by: i32) {
        if let Some(panel) = &mut self.panel {
            return panel.wheel(by);
        }
        if !self.shown.is_empty() {
            self.mark((self.at as i32 + by).rem_euclid(self.shown.len() as i32) as usize);
        }
    }

    fn mark(&mut self, at: usize) {
        self.at = at.min(self.shown.len().saturating_sub(1));
        self.top = self.top.clamp((self.at + 1).saturating_sub(self.rows), self.at);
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
            Key::Erase if self.query.pop().is_some() => self.search(),
            Key::Clear if !self.query.is_empty() => {
                self.query.clear();
                self.search();
            }
            Key::Move(by) | Key::Tab(by) => self.step(by),
            Key::Side(by) if self.kind == Kind::Power => self.step(by),
            Key::Page(by) => self.mark((self.at as i32 + by * self.rows as i32).max(0) as usize),
            Key::Choose => return self.chosen(),
            _ => {}
        }
        None
    }

    pub fn chosen(&self) -> Option<Choice> {
        self.shown.get(self.at).map(|i| self.items[*i].choice.clone())
    }

    /// Where a line is in the picture; `row` counts from the top of what is shown.
    fn spot(&self, row: f32) -> Px {
        if self.kind == Kind::Power {
            let wide = (self.rect.size.w - 2 * PAD) / self.rows as i32;
            px(PAD + (row * wide as f32) as i32, PAD, wide, CARD)
        } else {
            px(PAD, HEAD + (row * ROW as f32) as i32, self.rect.size.w - 2 * PAD, ROW)
        }
    }

    /// The line at a pixel of the screen.
    pub fn line_at(&self, x: i32, y: i32) -> Option<usize> {
        let at = (x - self.rect.loc.x, y - self.rect.loc.y);
        if let Some(panel) = &self.panel {
            return panel.at(at);
        }
        (0..self.rows).find(|row| self.spot(*row as f32).contains(at)).map(|row| self.top + row).filter(|line| *line < self.shown.len())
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
        match &mut self.panel {
            Some(panel) => panel.click(x - self.rect.loc.x),
            None => self.chosen(),
        }
    }

    /// Paints it. Returns whether something in it is still moving.
    pub fn draw(&mut self, look: &Look, fonts: &mut Fonts, now: Duration) -> bool {
        if let Some(panel) = &mut self.panel {
            let (moving, what) = panel.prepare(look, now);
            self.picture.show((look.stamp, what), || panel.paint(look, fonts, now));
            return moving;
        }
        if self.glide.1 != self.at {
            self.glide = (self.mark_at(now), self.at, Some(Run::new(now, 130, look)));
        }
        let mark = (self.mark_at(now) - self.top as f32).clamp(0.0, self.rows as f32 - 1.0);
        let lines: Vec<(usize, &Item)> = self.shown.iter().enumerate().skip(self.top).take(self.rows)
            .map(|(place, i)| (place, &self.items[*i])).collect();
        let texts: Vec<_> = lines.iter().map(|(place, item)| (place, &item.label, &item.note)).collect();
        let what = (look.stamp, &self.query, self.at, (mark * 200.0) as i32, texts, self.shown.len());
        // painted aside, because it needs the rest of the menu to look at
        let mut picture = std::mem::take(&mut self.picture);
        picture.show(what, || self.paint(&lines, mark, look, fonts));
        self.picture = picture;
        self.glide.2.is_some_and(|run| !run.over(now))
    }

    fn mark_at(&self, now: Duration) -> f32 {
        let (from, to, run) = self.glide;
        lerp(from as f64, to as f64, run.map_or(1.0, |run| run.eased(now))) as f32
    }

    fn paint(&self, lines: &[(usize, &Item)], mark: f32, look: &Look, fonts: &mut Fonts) -> Canvas {
        let t = &look.theme;
        let (w, h) = (self.rect.size.w, self.rect.size.h);
        let mut c = Canvas::new(w, h);
        c.round(px(0, 0, w, h), 14, t.surface);
        c.ring(px(0, 0, w, h), 14, 1, |_, _| t.line);
        if !lines.is_empty() {
            c.round(self.spot(mark), if self.kind == Kind::Power { 12 } else { 8 }, mix(t.surface, t.accent, 0.2));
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
        match self.kind {
            Kind::Apps => {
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
            }
            _ => { c.text(fonts, left, y, &fit(&self.title, (right - left) / CW), t.text, true); }
        }
        c.rect(px(PAD, HEAD - 5, w - 2 * PAD, 1), t.line);

        let query = self.query.trim().to_lowercase();
        for (row, (place, item)) in lines.iter().enumerate() {
            let r = self.spot(row as f32);
            let (y, on) = (r.loc.y + (ROW - CH) / 2, *place == self.at);
            let note = text_cols(&item.note) * CW + 24;
            let label = fit(&item.label, (right - left - note) / CW);
            c.text(fonts, left, y, &label, t.text, on);
            // the letters that were typed
            if let Some(at) = label.to_lowercase().find(&query).filter(|_| !query.is_empty())
                && let (Some(before), Some(hit)) = (label.get(..at), label.get(at..at + query.len()))
            {
                let x = left + text_cols(before) * CW;
                c.rect(px(x, y, text_cols(hit) * CW, CH), if on { mix(t.surface, t.accent, 0.2) } else { t.surface });
                c.text(fonts, x, y, hit, t.accent, true);
            }
            if !item.note.is_empty() {
                let wide = text_cols(&item.note) * CW + 14;
                c.round(px(right - wide, y - 1, wide, CH + 2), 6, if on { t.accent } else { t.raised });
                c.text(fonts, right - wide + 7, y, &item.note, if on { ink(t.accent) } else { t.text }, on);
            }
        }
        // where this page is in the whole list
        if self.shown.len() > self.rows {
            let (all, tall) = (self.shown.len() as i32, self.rows as i32 * ROW);
            let size = (tall * self.rows as i32 / all).max(24);
            let from = self.top as i32 * (tall - size) / (all - self.rows as i32);
            c.round(px(w - 8, HEAD + from, 4, size), 2, t.dim);
        }
        c
    }

    /// What it says, line by line, each with its middle on screen; the first is the search or the title.
    pub fn lines(&self) -> Vec<(i32, i32, String)> {
        let head = if self.kind == Kind::Apps { format!("> {}", self.query) } else { self.title.clone() };
        let at = |r: Px| (self.rect.loc.x + r.loc.x + r.size.w / 2, self.rect.loc.y + r.loc.y + r.size.h / 2);
        let mut out = vec![(self.rect.loc.x + self.rect.size.w / 2, self.rect.loc.y + HEAD / 2, head)];
        if let Some(panel) = &self.panel {
            out.extend(panel.lines().into_iter().map(|(x, y, text)| (self.rect.loc.x + x, self.rect.loc.y + y, text)));
        }
        for (row, (place, i)) in self.shown.iter().enumerate().skip(self.top).take(self.rows).enumerate() {
            let (item, (x, y)) = (&self.items[*i], at(self.spot(row as f32)));
            out.push((x, y, format!("{} {} {}", if place == self.at { '*' } else { '-' }, item.label, item.note).trim_end().into()));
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
        Menu::new(Kind::Apps, (0..n).map(item).collect(), 600, screen(), now())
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
            for mut m in [Menu::power(screen, now()), menu(0), menu(3), menu(400)] {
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
