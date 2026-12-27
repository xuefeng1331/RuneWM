//! The lists that open over everything: apps, windows, power.

use smithay::input::keyboard::{Keysym, ModifiersState};

use crate::{
    apps::{self, App},
    layout::Rect,
    shell::Wm,
    text::{Fonts, Grid, Panel, Style, fit, text_cols},
    ui::theme::*,
};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Apps,
    Windows,
    Power,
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
}

struct Item {
    label: String,
    note: String,
    words: String,
    choice: Choice,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Key {
    Type(char),
    Erase,
    Clear,
    Move(i32),
    Page(i32),
    Choose,
    Close,
}

impl Key {
    pub fn from(mods: ModifiersState, sym: Keysym) -> Option<Self> {
        Some(match sym {
            Keysym::Escape => Self::Close,
            Keysym::Return | Keysym::KP_Enter => Self::Choose,
            Keysym::Up | Keysym::ISO_Left_Tab => Self::Move(-1),
            Keysym::Down => Self::Move(1),
            Keysym::Tab => Self::Move(if mods.shift { -1 } else { 1 }),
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
    query: String,
    items: Vec<Item>,
    /// what matches the query, as places in `items`
    shown: Vec<usize>,
    /// the marked line, as a place in `shown`
    at: usize,
    top: usize,
    rows: usize,
    pub rect: Rect,
    pub panel: Panel,
}

impl Menu {
    fn new(kind: Kind, items: Vec<Item>, width: i32, screen: Rect) -> Self {
        let rows = match kind {
            Kind::Apps => 14,
            _ => items.len().clamp(1, 20),
        };
        let extra = if kind == Kind::Apps { 4 } else { 2 };
        let mut menu = Self {
            kind, query: String::new(), items, shown: Vec::new(), at: 0, top: 0, rows,
            rect: Rect::centred_in(width, rows as i32 + extra, screen), panel: Panel::new(),
        };
        menu.search();
        menu
    }

    pub fn apps(all: Vec<App>, screen: Rect) -> Self {
        let item = |a: App| Item { words: a.words().into(), label: a.name, note: String::new(), choice: Choice::Run(a.command) };
        Self::new(Kind::Apps, all.into_iter().map(item).collect(), 60, screen)
    }

    /// All windows, the last used first, with the one before the current one marked.
    pub fn windows(wm: &Wm, screen: Rect) -> Self {
        let items = wm.by_last_use().map(|w| Item {
            label: w.title(),
            note: if w.minimized { "hidden".into() } else { ((w.ws + 1) % 10).to_string() },
            words: String::new(),
            choice: Choice::Window(w.id),
        });
        let mut menu = Self::new(Kind::Windows, items.collect(), 80, screen);
        if wm.focused().is_some() {
            menu.step(1);
        }
        menu
    }

    pub fn power(screen: Rect) -> Self {
        let item = |(label, power): (&str, Power)| Item {
            label: label.into(), note: String::new(), words: String::new(), choice: Choice::Power(power),
        };
        let all = [
            ("Lock", Power::Lock), ("Suspend", Power::Suspend), ("Log out", Power::LogOut),
            ("Restart", Power::Restart), ("Shut down", Power::ShutDown),
        ];
        Self::new(Kind::Power, all.into_iter().map(item).collect(), 24, screen)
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
            Key::Move(by) => self.step(by),
            Key::Page(by) => self.mark((self.at as i32 + by * self.rows as i32).max(0) as usize),
            Key::Choose => return self.chosen(),
            _ => {}
        }
        None
    }

    pub fn chosen(&self) -> Option<Choice> {
        self.shown.get(self.at).map(|i| self.items[*i].choice.clone())
    }

    fn first_row(&self) -> i32 {
        if self.kind == Kind::Apps { 3 } else { 1 }
    }

    /// The line at a cell of the screen.
    pub fn line_at(&self, x: i32, y: i32) -> Option<usize> {
        let row = y - self.rect.y - self.first_row();
        let line = self.top + usize::try_from(row).ok().filter(|r| *r < self.rows)?;
        (self.rect.inner().contains(x, y) && line < self.shown.len()).then_some(line)
    }

    pub fn point_at(&mut self, line: usize) {
        self.mark(line);
    }

    pub fn draw(&mut self, fonts: &mut Fonts) {
        let (w, h) = (self.rect.w, self.rect.h);
        let (plain, line, dim) = (Style::new(TEXT, BAR), Style::new(ICE, BAR), Style::new(DIM, BAR));
        let mut g = Grid::new(w, h, plain);
        g.frame(0, 0, w, h, true, line);
        let name = match self.kind {
            Kind::Apps => "Apps",
            Kind::Windows => "Windows",
            Kind::Power => "Power",
        };
        g.text(2, 0, &format!("[ {name} ]"), line);
        if self.kind == Kind::Apps {
            let x = g.text(2, 1, "> ", line);
            // the end of a long search is what matters
            let mut tail = self.query.as_str();
            while text_cols(tail) > w - x - 3 {
                tail = &tail[tail.chars().next().map_or(0, char::len_utf8)..];
            }
            let x = g.text(x, 1, tail, plain.bold());
            g.put(x, 1, '█', line);
            let count = self.shown.len().to_string();
            if x + 3 + text_cols(&count) < w {
                g.text(w - 2 - text_cols(&count), 1, &count, dim);
            }
            g.fill(1, 2, w - 2, 1, '─', dim);
        }
        for (row, (place, i)) in self.shown.iter().enumerate().skip(self.top).take(self.rows).enumerate() {
            let (item, y) = (&self.items[*i], self.first_row() + row as i32);
            let (style, note) = if place == self.at { (Style::new(BG, ICE).bold(), Style::new(BG, ICE)) } else { (plain, dim) };
            g.fill(1, y, w - 2, 1, ' ', style);
            let cols = text_cols(&item.note);
            g.text(3, y, &fit(&item.label, w - 6 - cols), style);
            g.text(w - 2 - cols, y, &item.note, note);
        }
        // where this page is in the whole list
        if self.shown.len() > self.rows {
            let (all, rows) = (self.shown.len(), self.rows);
            let size = (rows * rows / all).max(1);
            let from = self.top * (rows - size) / (all - rows);
            g.fill(w - 1, self.first_row() + from as i32, 1, size as i32, '█', line);
        }
        self.panel.update(g, fonts);
    }

    #[cfg(test)]
    fn labels(&self) -> Vec<&str> {
        self.shown.iter().map(|i| self.items[*i].label.as_str()).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn menu(n: usize) -> Menu {
        let item = |i| Item { label: format!("app {i}"), note: String::new(), words: String::new(), choice: Choice::Window(i as u64) };
        Menu::new(Kind::Apps, (0..n).map(item).collect(), 60, Rect::new(0, 0, 192, 54))
    }

    #[test]
    fn typing_moving_choosing() {
        let mut m = menu(40);
        m.key(Key::Move(-1));
        assert_eq!(m.chosen(), Some(Choice::Window(39)));
        assert_eq!(m.top, 26);
        m.key(Key::Move(1));
        assert_eq!((m.at, m.top), (0, 0));
        m.key(Key::Page(1));
        m.key(Key::Page(1));
        m.key(Key::Page(1));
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
        let r = m.rect;
        assert_eq!(m.line_at(r.x + 5, r.y + 3), Some(26));
        assert_eq!(m.line_at(r.x + 5, r.y + 2), None);
        assert_eq!(m.line_at(r.x, r.y + 3), None);
        assert_eq!(m.line_at(r.x + 5, r.y + r.h - 1), None);
        assert_eq!(menu(1).line_at(r.x + 5, r.y + 4), None);
        assert_eq!(menu(0).chosen(), None);
    }
}
