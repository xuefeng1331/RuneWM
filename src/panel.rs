//! The settings: a page for each kind of thing. Every value can be turned, typed or pulled with the mouse, and shows at once.

use std::time::Duration;

use crate::{
    apps,
    art::noise,
    canvas::{Canvas, Px, px},
    config::{Config, Look},
    display::Mode,
    keys,
    menu::{Choice, Key},
    motion::{Run, lerp},
    notes::wrap,
    settings::{PAGES, Setting, What},
    text::{CH, CW, Fonts, Rgb, char_cols, fit, text_cols},
    theme::{self, ink, mix},
};

const ROW: i32 = 34;
const HEAD: i32 = 54;
const PAD: i32 = 12;
/// the part of a line that changes the setting
const CONTROL: i32 = 340;
const BUTTON: i32 = 28;
/// where a number is written, right of its track
const COUNT: i32 = 84;
/// `Row::Mix`
const MIXES: [(&str, f32); 3] = [("Hue", 360.0), ("Strength", 100.0), ("Light", 100.0)];

#[derive(Clone, Debug, PartialEq)]
enum Row {
    /// what the lines below are; it can't be marked
    Head(&'static Setting),
    One(&'static Setting),
    /// one of many, by its place
    Line(&'static Setting, usize),
    Add(&'static Setting),
    /// keys, and what they do
    Bind(String, String),
    /// hue, saturation and lightness of the colour that is being mixed
    Mix(usize),
    /// the colour goes back to what the theme says
    AsTheme,
    SaveTheme,
    File,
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
}

/// Text that is being typed, for the marked line.
struct Edit {
    text: Vec<char>,
    at: usize,
    /// what a shortcut does, not its keys
    what: bool,
    /// nothing was typed yet
    fresh: bool,
}

impl Edit {
    fn new(text: &str, what: bool) -> Self {
        let text: Vec<char> = text.chars().collect();
        Self { at: text.len(), text, what, fresh: true }
    }

    fn text(&self) -> String {
        self.text.iter().collect()
    }
}

pub struct Panel {
    config: Config,
    modes: Vec<Mode>,
    themes: Vec<String>,
    /// the app that was in front, for a rule about it
    app: String,
    page: usize,
    query: String,
    rows: Vec<Row>,
    at: usize,
    top: usize,
    edit: Option<Edit>,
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
    glide: (f32, f32, Option<Run>),
    /// a new page writes itself
    turn: Option<Run>,
    turned: bool,
}

impl Panel {
    pub fn new(config: &Config, modes: Vec<Mode>, app: String, room: Px) -> Self {
        let mut panel = Self {
            config: config.clone(), modes, themes: theme::all(), app, page: 0, query: String::new(), rows: Vec::new(), at: 0, top: 0,
            edit: None, listen: None, mixing: None, pulls: None, says: None, size: Self::fits(room), spots: Vec::new(), hot: None,
            stamp: 0, glide: (0.0, 0.0, None), turn: None, turned: false,
        };
        panel.fill();
        panel
    }

    pub fn fits(room: Px) -> (i32, i32) {
        (980.min(room.size.w - 2 * PAD).max(1), 660.min(room.size.h - 2 * PAD).max(1))
    }

    /// Shows the settings as they are now, on a screen that may have changed with them.
    pub fn refresh(&mut self, config: &Config, room: Px) {
        self.config = config.clone();
        self.themes = theme::all();
        self.size = Self::fits(room);
        self.fill();
    }

    pub fn wrong(&mut self, why: String) {
        self.says = Some((why, true));
        self.stamp += 1;
    }

    // ---- what is on the page

    fn fill(&mut self) {
        let c = &self.config;
        let mut rows = Vec::new();
        let list = |rows: &mut Vec<Row>, s: &'static Setting| {
            if s.key == "bind" {
                rows.extend(c.binds.list().map(|(keys, what)| Row::Bind(keys, what.into())));
            } else {
                rows.extend((0..c.values(s.key).len()).map(|i| Row::Line(s, i)));
            }
            rows.push(Row::Add(s));
        };
        let query = self.query.trim();
        if self.mixing.is_some() {
            rows.extend((0..3).map(Row::Mix));
            rows.extend(self.mixing.iter().map(|(s, _)| Row::One(s)));
            rows.push(Row::AsTheme);
        } else if query.is_empty() {
            let page = &PAGES[self.page];
            for s in page.all {
                if s.what != What::Lines {
                    rows.push(Row::One(s));
                    continue;
                }
                if page.all.len() > 1 {
                    rows.push(Row::Head(s));
                }
                list(&mut rows, s);
            }
            if page.name == "Look" {
                rows.push(Row::SaveTheme);
            }
            if page.name == "Programs" {
                rows.push(Row::File);
            }
        } else {
            let mut found: Vec<(u8, Row)> = PAGES.iter().flat_map(|p| p.all.iter().map(move |s| (p, s))).filter(|(_, s)| s.what != What::Lines)
                .filter_map(|(p, s)| Some((apps::rank(s.name, &format!("{} {}", s.key.replace('_', " "), p.name.to_lowercase()), query)?, Row::One(s)))).collect();
            found.extend(c.binds.list().filter(|(keys, what)| [keys.as_str(), what].iter().any(|t| t.contains(&query.to_lowercase())))
                .map(|(keys, what)| (9, Row::Bind(keys, what.into()))));
            found.sort_by_key(|(rank, _)| *rank);
            rows.extend(found.into_iter().map(|(_, row)| row));
        }
        self.rows = rows;
        self.mark(self.at, 1);
    }

    fn shown(&self) -> usize {
        ((self.size.1 - HEAD - PAD) / ROW).max(1) as usize
    }

    /// Marks a line, or the next one that can be marked.
    fn mark(&mut self, at: usize, way: i32) {
        let last = self.rows.len().saturating_sub(1);
        let mut at = at.min(last);
        if matches!(self.rows.get(at), Some(Row::Head(_))) {
            // a head always has something under it
            at = if way < 0 && at > 0 { at - 1 } else { at + 1 };
        }
        self.at = at.min(last);
        // the head comes into view with its first line
        let head = self.at.checked_sub(1).filter(|i| matches!(self.rows.get(*i), Some(Row::Head(_)))).unwrap_or(self.at);
        self.top = self.top.clamp((self.at + 1).saturating_sub(self.shown()), head).min(self.rows.len().saturating_sub(self.shown()));
        self.lay();
    }

    fn go(&mut self, page: usize) {
        self.page = page % PAGES.len();
        self.query.clear();
        (self.at, self.top, self.mixing, self.edit, self.listen, self.says) = (0, 0, None, None, None, None);
        self.fill();
        self.glide = (self.at as f32, self.at as f32, None);
        self.turned = true;
    }

    // ---- where everything is

    /// The pages get their names only where there is room.
    fn side(&self) -> i32 {
        if self.size.0 >= 760 { 190 } else { 52 }
    }

    fn line(&self, row: f32) -> Px {
        let left = self.side() + PAD;
        px(left, HEAD + (row * ROW as f32) as i32, (self.size.0 - left - PAD).max(1), ROW)
    }

    fn tab(&self, page: usize) -> Px {
        let tall = ((self.size.1 - HEAD - PAD) / PAGES.len() as i32).clamp(20, 40);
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

    fn lay(&mut self) {
        let mut spots: Vec<(Px, Spot)> = (0..PAGES.len()).map(|i| (self.tab(i), Spot::Page(i))).collect();
        for (place, i) in (self.top..self.rows.len()).take(self.shown()).enumerate() {
            let r = self.line(place as f32);
            let c = Self::control(r);
            let end = |right: bool| px(if right { c.loc.x + c.size.w - BUTTON } else { c.loc.x }, c.loc.y, BUTTON, c.size.h);
            let half = |right: bool| px(if right { c.loc.x + c.size.w / 2 } else { c.loc.x }, c.loc.y, c.size.w / 2, c.size.h);
            spots.push((r, Spot::Row(i)));
            match &self.rows[i] {
                Row::Head(_) => { spots.pop(); }
                Row::One(s) => match s.what {
                    What::Switch => spots.push((c, Spot::Press(i))),
                    What::Names(_) | What::Theme | What::Resolution | What::Refresh => spots.extend([(half(false), Spot::Less(i)), (half(true), Spot::More(i))]),
                    What::Ideas(_) => spots.extend([(c, Spot::Field(i)), (end(false), Spot::Less(i)), (end(true), Spot::More(i))]),
                    What::Number(..) => {
                        let [less, track, more, count] = Self::number(r);
                        spots.extend([(less, Spot::Less(i)), (track, Spot::Track(i)), (more, Spot::More(i)), (count, Spot::Field(i))]);
                    }
                    What::Text | What::Colour | What::Lines => spots.push((c, Spot::Field(i))),
                },
                Row::Line(..) => spots.extend([(self.wide_field(i, r), Spot::Field(i)), (Self::remove(r), Spot::Remove(i))]),
                Row::Bind(..) => {
                    let what = self.wide_field(i, r);
                    let keys = px(what.loc.x + what.size.w + 8, what.loc.y, Self::remove(r).loc.x - what.loc.x - what.size.w - 16, what.size.h);
                    spots.extend([(what, Spot::What(i)), (keys, Spot::Field(i)), (Self::remove(r), Spot::Remove(i))]);
                }
                Row::Mix(_) => spots.push((Self::mix_track(r), Spot::Track(i))),
                Row::Add(_) | Row::AsTheme | Row::SaveTheme | Row::File => spots.push((r, Spot::Press(i))),
            }
        }
        self.spots = spots;
        self.stamp += 1;
    }

    /// The thing at a place in the panel, as a number for `point_at`.
    pub fn at(&self, at: (i32, i32)) -> Option<usize> {
        self.spots.iter().rposition(|(r, _)| r.contains(at))
    }

    pub fn point_at(&mut self, spot: usize) {
        let spot = self.spots.get(spot).map(|(_, s)| *s);
        if spot != self.hot {
            self.hot = spot;
            self.stamp += 1;
        }
    }

    // ---- what the keyboard does

    /// One step back; false when there is nothing left to go back from.
    pub fn back(&mut self) -> bool {
        self.stamp += 1;
        self.says = None;
        if self.edit.take().is_some() || self.listen.take().is_some() {
            return true;
        }
        if let Some((s, _)) = self.mixing.take() {
            self.fill();
            self.mark(self.rows.iter().position(|r| *r == Row::One(s)).unwrap_or(0), 1);
            return true;
        }
        if !self.query.is_empty() {
            self.query.clear();
            self.at = 0;
            self.fill();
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
        if !matches!(key, Key::Close) {
            self.says = None;
        }
        if self.edit.is_some() {
            return self.typed(key);
        }
        match key {
            Key::Tab(by) => self.go((self.page as i32 + by).rem_euclid(PAGES.len() as i32) as usize),
            Key::Move(by) => self.step(by),
            Key::Page(by) => self.mark((self.at as i32 + by * self.shown() as i32).max(0) as usize, by),
            Key::Home => self.mark(0, 1),
            Key::End => self.mark(usize::MAX, -1),
            Key::Side(by) => return self.turn(self.at, by),
            Key::Type(' ') if self.query.is_empty() => return self.press(self.at),
            Key::Choose => return self.press(self.at),
            Key::Delete => return self.undo(self.at),
            Key::Type(c) if self.mixing.is_none() => {
                self.query.push(c);
                (self.at, self.top) = (0, 0);
                self.fill();
            }
            Key::Erase | Key::Clear if !self.query.is_empty() => {
                if key == Key::Clear { self.query.clear() } else { self.query.pop(); }
                (self.at, self.top) = (0, 0);
                self.fill();
            }
            _ => {}
        }
        None
    }

    fn typed(&mut self, key: Key) -> Option<Choice> {
        let edit = self.edit.as_mut()?;
        edit.fresh &= !matches!(key, Key::Type(_) | Key::Erase | Key::Delete | Key::Clear);
        match key {
            Key::Type(c) => {
                edit.text.insert(edit.at, c);
                edit.at += 1;
            }
            Key::Erase if edit.at > 0 => {
                edit.at -= 1;
                edit.text.remove(edit.at);
            }
            Key::Delete if edit.at < edit.text.len() => { edit.text.remove(edit.at); }
            Key::Clear => { edit.text.drain(..std::mem::take(&mut edit.at)); }
            Key::Side(by) => edit.at = (edit.at as i32 + by).clamp(0, edit.text.len() as i32) as usize,
            Key::Home => edit.at = 0,
            Key::End => edit.at = edit.text.len(),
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
        if !self.rows.is_empty() {
            self.mark((self.at as i32 + by).rem_euclid(self.rows.len() as i32) as usize, by);
        }
    }

    /// The wheel moves the page, or goes through the pages when it is over them.
    pub fn wheel(&mut self, by: i32) {
        if matches!(self.hot, Some(Spot::Page(_))) {
            return self.go((self.page as i32 + by).clamp(0, PAGES.len() as i32 - 1) as usize);
        }
        let last = self.rows.len().saturating_sub(self.shown());
        self.top = (self.top as i32 + 2 * by).clamp(0, last as i32) as usize;
        self.mark(self.at.clamp(self.top, self.top + self.shown() - 1), by);
    }

    // ---- what becomes of a setting

    fn set(&mut self, key: &'static str, value: &str) -> Option<Choice> {
        match self.config.checked(key, value) {
            Ok(value) => Some(Choice::Set(key, value)),
            Err(why) => {
                self.wrong(why);
                None
            }
        }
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

    /// Everything a setting can be turned to.
    fn values(&self, s: &Setting) -> Vec<String> {
        let own = |names: &[&str]| names.iter().map(|n| n.to_string()).collect();
        let best = || vec!["best".to_string()];
        match s.what {
            What::Names(names) => own(names),
            What::Ideas(ideas) => own(ideas).into_iter().map(|i: String| if i.trim() == i { i } else { format!("\"{i}\"") }).collect(),
            What::Theme => self.themes.clone(),
            What::Resolution => {
                let mut sizes: Vec<_> = self.modes.iter().map(|m| m.size).collect();
                sizes.sort_by_key(|(w, h)| std::cmp::Reverse((w * h, *w)));
                sizes.dedup();
                best().into_iter().chain(sizes.into_iter().map(|(w, h)| format!("{w}x{h}"))).collect()
            }
            What::Refresh => {
                let size = self.config.screen.resolution;
                let mut rates: Vec<_> = self.modes.iter().filter(|m| size.is_none_or(|s| m.size == s)).map(|m| (m.refresh + 500) / 1000).collect();
                rates.sort_by_key(|r| std::cmp::Reverse(*r));
                rates.dedup();
                best().into_iter().chain(rates.into_iter().map(|r| r.to_string())).collect()
            }
            _ => Vec::new(),
        }
    }

    /// One step to the left or to the right.
    fn turn(&mut self, i: usize, by: i32) -> Option<Choice> {
        match self.rows.get(i)?.clone() {
            Row::One(s) => match s.what {
                What::Switch => self.set(s.key, if self.config.value(s.key) == "on" { "off" } else { "on" }),
                What::Number(from, to, step, _) => {
                    let now: f32 = self.config.value(s.key).parse().unwrap_or(from);
                    self.number_to(s, now + by as f32 * step, from, to)
                }
                What::Colour => {
                    let hsl = theme::to_hsl(theme::parse(&self.config.value(s.key))?);
                    self.set(s.key, &format!("#{:06x}", theme::from_hsl((hsl.0 + 6.0 * by as f32, hsl.1, hsl.2))))
                }
                _ => {
                    let (values, now) = (self.values(s), self.config.value(s.key));
                    if values.is_empty() {
                        return None;
                    }
                    let now = values.iter().position(|v| *v == now);
                    // a value of the user's own isn't in the list
                    let next = now.map_or(0, |i| (i as i32 + by).rem_euclid(values.len() as i32) as usize);
                    self.set(s.key, &values[next].clone())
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
                None
            }
            _ => None,
        }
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
                }
                What::Number(..) | What::Text | What::Ideas(_) | What::Colour | What::Lines => self.edit = Some(Edit::new(&self.config.value(s.key), false)),
                _ => return self.turn(i, 1),
            },
            Row::Line(s, n) => self.edit = Some(Edit::new(self.config.values(s.key).get(n)?, false)),
            Row::Add(s) => {
                let first = self.config.look.own.first().map_or("", |o| o.name.as_str());
                let start = match s.key {
                    "bind" => "run ".into(),
                    "rule" if !self.app.is_empty() => format!("app:{} float", self.app.split_whitespace().next().unwrap_or("")),
                    "rule" => "app:mpv float".into(),
                    "module" => "disk 60 df -h --output=avail / | tail -1".into(),
                    "on" => "open notify-send \"$RUNEWM_APP\"".into(),
                    "module_click" if !first.is_empty() => format!("{first} "),
                    "env" => "NAME=value".into(),
                    _ => String::new(),
                };
                self.edit = Some(Edit::new(&start, false));
            }
            Row::Bind(keys, what) => self.listen = Some((Some(keys), what)),
            Row::AsTheme => {
                let key = self.mixing.as_ref()?.0.key;
                self.back();
                return Some(Choice::Set(key, String::new()));
            }
            Row::SaveTheme => self.edit = Some(Edit::new("", false)),
            Row::File => return Some(Choice::EditConfig),
            Row::Head(_) | Row::Mix(_) => {}
        }
        None
    }

    /// Takes a line away, or gives a setting its first value again.
    fn undo(&mut self, i: usize) -> Option<Choice> {
        match self.rows.get(i)?.clone() {
            Row::One(s) if s.what == What::Colour => Some(Choice::Set(s.key, String::new())),
            Row::One(s) => {
                let usual = Config::default().value(s.key);
                self.set(s.key, &usual)
            }
            Row::Line(s, n) => {
                let mut lines = self.config.values(s.key);
                lines.remove(n);
                self.set_lines(s.key, lines)
            }
            Row::Bind(keys, _) => Some(Choice::Lines("bind", keys::edited(self.config.values("bind"), Some(&keys), None))),
            _ => None,
        }
    }

    /// Takes what was typed, if it is any good.
    fn commit(&mut self) -> Option<Choice> {
        let edit = self.edit.as_ref()?;
        let (text, what) = (edit.text().trim().to_string(), edit.what);
        let done = match self.rows.get(self.at)?.clone() {
            Row::One(s) => self.set(s.key, &text),
            Row::Line(s, n) => {
                let mut lines = self.config.values(s.key);
                if text.is_empty() { lines.remove(n); } else { lines[n] = text }
                self.set_lines(s.key, lines)
            }
            Row::Bind(..) | Row::Add(Setting { key: "bind", .. }) if let Err(why) = keys::action(&text) => {
                self.wrong(why);
                None
            }
            Row::Bind(keys, _) if what => Some(Choice::Lines("bind", keys::edited(self.config.values("bind"), Some(&keys), Some((&keys, &text))))),
            Row::Add(s) if s.key == "bind" => {
                (self.edit, self.listen) = (None, Some((None, text)));
                return None;
            }
            Row::Add(_) if text.is_empty() => {
                self.edit = None;
                return None;
            }
            Row::Add(s) => {
                let mut lines = self.config.values(s.key);
                lines.push(text);
                self.set_lines(s.key, lines)
            }
            Row::SaveTheme if text.is_empty() => {
                self.edit = None;
                return None;
            }
            Row::SaveTheme => Some(Choice::SaveTheme(text)),
            _ => None,
        };
        // a mistake stays where it can be corrected
        if done.is_some() {
            self.edit = None;
        }
        done
    }

    // ---- what the mouse does

    pub fn click(&mut self, x: i32) -> Option<Choice> {
        self.stamp += 1;
        self.says = None;
        let spot = self.hot?;
        // whatever was being typed counts, unless it is clicked itself
        let same = matches!(spot, Spot::Field(i) | Spot::What(i) | Spot::Row(i) | Spot::Press(i) if i == self.at);
        if let Some(edit) = &self.edit {
            if same {
                return None;
            }
            if edit.fresh || spot == Spot::Remove(self.at) {
                self.edit = None;
            } else {
                let done = self.commit();
                match spot {
                    // a mistake stays where it can be corrected
                    _ if self.edit.is_some() => {}
                    Spot::Page(i) => self.go(i),
                    Spot::Row(i) | Spot::Less(i) | Spot::More(i) | Spot::Track(i) | Spot::Field(i) | Spot::Press(i) | Spot::Remove(i) | Spot::What(i) => self.mark(i, 1),
                }
                return done;
            }
        }
        self.listen = None;
        match spot {
            Spot::Page(i) => self.go(i),
            Spot::Row(i) => self.mark(i, 1),
            Spot::Less(i) | Spot::More(i) => {
                self.mark(i, 1);
                return self.turn(i, if spot == Spot::More(i) { 1 } else { -1 });
            }
            Spot::Track(i) => {
                self.mark(i, 1);
                self.pulls = Some(i);
                return self.pull(x);
            }
            Spot::Field(i) | Spot::Press(i) => return self.press(i),
            Spot::What(i) => {
                self.mark(i, 1);
                return self.turn(i, 1);
            }
            Spot::Remove(i) => {
                self.mark(i, 1);
                return self.undo(i);
            }
        }
        None
    }

    /// The mouse moves while it holds a track; `x` counts from the left of the panel.
    pub fn pull(&mut self, x: i32) -> Option<Choice> {
        let i = self.pulls?;
        let r = self.line(i as f32 - self.top as f32);
        let part = |track: Px| ((x - track.loc.x) as f32 / (track.size.w - 1).max(1) as f32).clamp(0.0, 1.0);
        match self.rows.get(i)?.clone() {
            Row::One(s) => {
                let What::Number(from, to, step, _) = s.what else { return None };
                let value = from + ((part(Self::number(r)[1]) * (to - from)) / step).round() * step;
                let same = self.config.value(s.key).parse::<f32>().is_ok_and(|now| (now - value).abs() < step / 2.0);
                if same { None } else { self.number_to(s, value, from, to) }
            }
            Row::Mix(n) => {
                let value = part(Self::mix_track(r)) * MIXES[n].1.min(359.0);
                self.mix(n, value)
            }
            _ => None,
        }
    }

    pub fn release(&mut self) {
        self.pulls = None;
    }

    // ---- what it looks like

    /// Gets everything that moves on its way. Returns whether something does, and what the picture depends on.
    pub fn prepare(&mut self, look: &Look, now: Duration) -> (bool, (u64, i32, i32)) {
        if std::mem::take(&mut self.turned) {
            self.turn = Some(Run::new(now, 320, look));
        }
        if self.glide.1 != self.at as f32 {
            self.glide = (self.mark_at(now), self.at as f32, Some(Run::new(now, 130, look)));
        }
        let moving = [self.glide.2, self.turn].into_iter().flatten().any(|run| !run.over(now));
        (moving, (self.stamp, (self.mark_at(now) * 200.0) as i32, (self.written(now) * 200.0) as i32))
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
        let mut c = Canvas::new(w, h);
        c.round(px(0, 0, w, h), 14, t.surface);
        c.ring(px(0, 0, w, h), 14, 1, |_, _| t.line);
        let mut pen = Pen { c, fonts, look, written: self.written(now), magic: look.magic().into_iter().filter(|ch| char_cols(*ch) == 1).collect() };
        self.paint_pages(&mut pen);
        self.paint_head(&mut pen);
        let mark = self.mark_at(now) - self.top as f32;
        if (0.0..self.shown() as f32).contains(&mark) && !self.rows.is_empty() {
            pen.c.round(self.line(mark), 8, mix(t.surface, t.accent, 0.16));
        }
        for (place, i) in (self.top..self.rows.len()).take(self.shown()).enumerate() {
            self.paint_row(&mut pen, i, self.line(place as f32));
        }
        if self.rows.len() > self.shown() {
            let (all, tall) = (self.rows.len() as i32, self.shown() as i32 * ROW);
            let size = (tall * self.shown() as i32 / all).max(24);
            let from = self.top as i32 * (tall - size) / (all - self.shown() as i32);
            pen.c.round(px(w - 8, HEAD + from, 4, size), 2, t.dim);
        }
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

    fn paint_pages(&self, pen: &mut Pen) {
        let t = &pen.look.theme;
        let named = self.side() > 100;
        for (i, page) in PAGES.iter().enumerate() {
            let r = self.tab(i);
            let on = i == self.page && self.query.is_empty();
            if on || self.hot == Some(Spot::Page(i)) {
                pen.c.round(px(r.loc.x, r.loc.y + 1, r.size.w, r.size.h - 2), 8, if on { t.accent } else { t.raised });
            }
            let (front, icon) = if on { (ink(t.accent), ink(t.accent)) } else { (t.text, t.accent) };
            let x = if named { r.loc.x + 20 } else { r.loc.x + r.size.w / 2 };
            pen.c.icon(pen.fonts, page.icon, (x, r.loc.y + r.size.h / 2), 17, icon);
            if named {
                pen.c.text(pen.fonts, r.loc.x + 42, r.loc.y + (r.size.h - CH) / 2, page.name, front, on);
            }
        }
        pen.c.rect(px(self.side() + 2, HEAD, 1, self.size.1 - HEAD - PAD), t.line);
    }

    fn paint_head(&self, pen: &mut Pen) {
        let t = &pen.look.theme;
        let y = (HEAD - CH) / 2 - 2;
        pen.c.rect(px(PAD, HEAD - 9, self.size.0 - 2 * PAD, 1), t.line);
        if self.side() > 100 {
            pen.c.text(pen.fonts, PAD + 10, y, "Settings", t.text, true);
        }
        let left = self.side() + PAD + 10;
        if let Some((s, _)) = &self.mixing {
            pen.say(left, y, s.name, t.text, true);
            return;
        }
        pen.c.icon(pen.fonts, '\u{f0349}', (left + 9, y + CH / 2), 17, t.accent);
        if self.query.is_empty() {
            pen.say(left + 32, y, PAGES[self.page].name, t.text, true);
        } else {
            let x = pen.c.text(pen.fonts, left + 32, y, &tail(&self.query, (self.size.0 - left - 80) / CW), t.text, true);
            pen.c.round(px(x + 1, y + 1, 2, CH - 2), 1, t.accent);
        }
    }

    fn paint_row(&self, pen: &mut Pen, i: usize, r: Px) {
        let t = &pen.look.theme;
        let (on, y, left) = (i == self.at, r.loc.y + (ROW - CH) / 2, r.loc.x + 12);
        let edit = self.edit.as_ref().filter(|_| on);
        let c = Self::control(r);
        let room = (c.loc.x - left) / CW - 1;
        match &self.rows[i] {
            Row::Head(s) => { pen.say(left, y, s.name, t.accent, true); }
            Row::One(s) => {
                let x = pen.say(left, y, &fit(s.name, room), t.text, on);
                if !self.query.is_empty() && self.mixing.is_none() {
                    let page = PAGES.iter().find(|p| p.all.iter().any(|o| o.key == s.key)).map_or("", |p| p.name);
                    pen.c.text(pen.fonts, x + 2 * CW, y, &fit(page, room - (x - left) / CW - 2), t.dim, false);
                }
                self.paint_control(pen, i, s, r, edit);
            }
            Row::Line(s, n) => {
                let lines = self.config.values(s.key);
                pen.field(self.wide_field(i, r), lines.get(*n).map_or("", |l| l), edit, on);
                pen.cross(Self::remove(r), self.hot == Some(Spot::Remove(i)), on);
            }
            Row::Bind(keys, what) => {
                let field = self.wide_field(i, r);
                match edit {
                    Some(edit) => pen.field(field, "", Some(edit), true),
                    None => { pen.say(left, y, &fit(what, field.size.w / CW - 1), if self.hot == Some(Spot::What(i)) { t.accent } else { t.text }, on); }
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
                pen.count(&format!("{:.0}", hsl[*part]), c.loc.x + c.size.w, y, if on { t.text } else { t.dim }, on);
            }
            Row::Add(_) | Row::SaveTheme if let Some(edit) = edit => pen.field(px(r.loc.x + 6, r.loc.y + 4, r.size.w - 14, ROW - 8), "", Some(edit), true),
            Row::Add(s) if on && self.listen.is_some() && s.key == "bind" => {
                let what = self.listen.as_ref().map_or("", |l| l.1.as_str());
                pen.say(left, y, &fit(what, room), t.text, on);
                pen.press(r.loc.x + r.size.w - 8, y);
            }
            Row::Add(_) | Row::AsTheme | Row::SaveTheme | Row::File => {
                let (sign, text) = match &self.rows[i] {
                    Row::AsTheme => ("↺", "As in the theme"),
                    Row::SaveTheme => ("+", "Save the colors as a theme"),
                    Row::File => ("≡", "Open the file"),
                    _ => ("+", "Add"),
                };
                let lit = on || self.hot == Some(Spot::Press(i));
                pen.say(left, y, sign, t.accent, true);
                pen.say(left + 2 * CW, y, text, if lit { t.text } else { t.dim }, on);
            }
        }
    }

    fn paint_control(&self, pen: &mut Pen, i: usize, s: &Setting, r: Px, edit: Option<&Edit>) {
        let t = &pen.look.theme;
        let (c, on, y) = (Self::control(r), i == self.at, r.loc.y + (ROW - CH) / 2);
        let value = self.config.value(s.key);
        let hot = |spot: Spot| self.hot == Some(spot);
        let quiet = if on { t.text } else { mix(t.dim, t.text, 0.4) };
        match s.what {
            What::Switch => {
                let is = value == "on";
                let pill = px(c.loc.x + c.size.w - 48, y - 1, 48, CH + 2);
                pen.c.round(pill, 11, if is { t.accent } else { t.raised });
                let knob = px(pill.loc.x + if is { 28 } else { 2 }, pill.loc.y + 2, 18, 18);
                pen.c.round(knob, 9, if is { ink(t.accent) } else { if hot(Spot::Press(i)) { t.text } else { t.dim } });
                pen.count(&value, pill.loc.x - CW, y, quiet, on);
            }
            What::Number(from, to, _, unit) => {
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
                    Some(edit) => pen.field(count, "", Some(edit), true),
                    None => pen.count(&format!("{value}{}{unit}", if unit.len() > 1 { " " } else { "" }), c.loc.x + c.size.w, y, if hot(Spot::Field(i)) { t.accent } else { quiet }, on),
                }
            }
            What::Colour => {
                if let Some(edit) = edit {
                    return pen.field(c, "", Some(edit), true);
                }
                let colour = theme::parse(&value).unwrap_or_default();
                let end = c.loc.x + c.size.w;
                pen.c.round(px(end - 48, y - 1, 48, CH + 2), 6, colour);
                pen.c.ring(px(end - 48, y - 1, 48, CH + 2), 6, 1, |_, _| t.line);
                pen.count(&value, end - 60, y, if hot(Spot::Field(i)) { t.accent } else { quiet }, on);
            }
            What::Text | What::Lines => pen.field(c, &value, edit, on),
            _ if edit.is_some() => pen.field(c, "", edit, true),
            _ => {
                let end = |right: bool| px(if right { c.loc.x + c.size.w - BUTTON } else { c.loc.x }, c.loc.y, BUTTON, c.size.h);
                pen.sign(end(false), "‹", hot(Spot::Less(i)), on);
                pen.sign(end(true), "›", hot(Spot::More(i)), on);
                let dots = if s.what == What::Theme { 3 } else { 0 };
                let text = fit(if value.is_empty() { "—" } else { &value }, (c.size.w - 2 * BUTTON) / CW - 2 * dots);
                let x = c.loc.x + (c.size.w - text_cols(&text) * CW - dots * 16) / 2;
                let after = pen.say(x, y, &text, if hot(Spot::Field(i)) { t.accent } else { quiet }, on);
                if let Some(theme) = theme::load(&value).ok().filter(|_| dots > 0) {
                    for (n, colour) in [theme.accent, theme.accent2, theme.alert].into_iter().enumerate() {
                        pen.c.round(px(after + 8 + n as i32 * 16, r.loc.y + ROW / 2 - 6, 12, 12), 6, colour);
                    }
                }
            }
        }
    }

    /// What it says, each with its middle in the panel, for tests and scripts.
    pub fn lines(&self) -> Vec<(i32, i32, String)> {
        let middle = |r: Px| (r.loc.x + r.size.w / 2, r.loc.y + r.size.h / 2);
        let mut out: Vec<(i32, i32, String)> = Vec::new();
        for (place, i) in (self.top..self.rows.len()).take(self.shown()).enumerate() {
            let text = match &self.rows[i] {
                Row::Head(s) => format!("# {}", s.name),
                Row::One(s) => format!("{} {}", s.name, self.config.value(s.key)),
                Row::Line(s, n) => format!("{} {}", s.key, self.config.values(s.key).get(*n).map_or("", |l| l)),
                Row::Add(s) => format!("Add {}", s.key),
                Row::Bind(keys, what) => format!("{keys} = {what}"),
                Row::Mix(part) => format!("{} {:.0}", MIXES[*part].0, self.mixing.as_ref().map_or(0.0, |(_, hsl)| hsl[*part])),
                Row::AsTheme => "As in the theme".into(),
                Row::SaveTheme => "Save the colors as a theme".into(),
                Row::File => "Open the file".into(),
            };
            let (x, y) = middle(self.line(place as f32));
            out.push((x, y, format!("{} {text}", if i == self.at { '*' } else { '-' })));
        }
        if let Some(edit) = &self.edit {
            out.push((0, 0, format!("typing {}|{}", edit.text[..edit.at].iter().collect::<String>(), edit.text[edit.at..].iter().collect::<String>())));
        }
        if let Some((_, what)) = &self.listen {
            out.push((0, 0, format!("listening for {what}")));
        }
        out.extend(self.says.iter().map(|(text, wrong)| (0, 0, format!("{} {text}", if *wrong { "wrong" } else { "says" }))));
        out
    }

    /// Everything that can be clicked on the marked line, and the pages, with its middle.
    pub fn buttons(&self) -> Vec<(i32, i32, String)> {
        let mark = |i: usize| i == self.at;
        self.spots.iter().filter_map(|(r, spot)| {
            let name = match spot {
                Spot::Page(i) => format!("page {}", PAGES[*i].name),
                Spot::Less(i) if mark(*i) => "less".into(),
                Spot::More(i) if mark(*i) => "more".into(),
                Spot::Track(i) if mark(*i) => format!("track {}", r.size.w),
                Spot::Field(i) if mark(*i) => "field".into(),
                Spot::Press(i) if mark(*i) => "press".into(),
                Spot::Remove(i) if mark(*i) => "remove".into(),
                Spot::What(i) if mark(*i) => "what".into(),
                _ => return None,
            };
            Some((r.loc.x + r.size.w / 2, r.loc.y + r.size.h / 2, name))
        }).collect()
    }
}

/// The end of a text that is too long: that is where it is being typed.
fn tail(text: &str, cols: i32) -> String {
    let mut tail = text;
    while text_cols(tail) > cols {
        tail = &tail[tail.chars().next().map_or(0, char::len_utf8)..];
    }
    tail.into()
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

    /// A box with text in it, and a caret while it is being typed.
    fn field(&mut self, r: Px, text: &str, edit: Option<&Edit>, on: bool) {
        let t = &self.look.theme;
        self.c.round(r, 7, if edit.is_some() { t.background } else { mix(t.surface, t.raised, 0.6) });
        let (x, y, cols) = (r.loc.x + 9, r.loc.y + (r.size.h - CH) / 2, (r.size.w - 18) / CW);
        let Some(edit) = edit else {
            let text = if text.is_empty() { "—" } else { text };
            self.say(x, y, &fit(text, cols), if on { t.text } else { mix(t.dim, t.text, 0.4) }, on);
            return;
        };
        self.c.ring(r, 7, 2, |_, _| t.accent);
        // the caret is always in sight
        let before = tail(&edit.text[..edit.at].iter().collect::<String>(), cols - 1);
        let caret = self.c.text(self.fonts, x, y, &before, t.text, false);
        let after: String = edit.text[edit.at..].iter().collect();
        self.c.text(self.fonts, caret, y, &fit(&after, cols - text_cols(&before)), t.text, false);
        self.c.round(px(caret - 1, y + 1, 2, CH - 2), 1, t.accent);
    }

    /// Keys, each on its own cap, ending at `x`.
    fn caps(&mut self, keys: &str, mut x: i32, y: i32, hot: bool) {
        let t = &self.look.theme;
        for key in keys.split('+').rev() {
            let wide = text_cols(key) * CW + 12;
            x -= wide;
            self.c.round(px(x, y - 1, wide, CH + 2), 6, if hot { t.accent } else { t.raised });
            self.say(x + 6, y, key, if hot { ink(t.accent) } else { t.text }, false);
            x -= 5;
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

    fn panel(text: &str) -> Panel {
        let mode = |w, h, hz| Mode { size: (w, h), refresh: hz * 1000, wanted: false };
        let config = Config::default();
        let mut p = Panel::new(&config, vec![mode(1920, 1080, 60), mode(1920, 1080, 100), mode(1280, 720, 60)], "org.kde.dolphin".into(), px(0, 40, 1920, 1040));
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
        assert_eq!((p.key(Key::Side(1)), p.key(Key::Side(-1))), (set("theme", "mocha"), set("theme", "paper")));
        // what is typed looks for a setting, wherever it is
        let mut p = panel("gaps");
        assert_eq!((p.key(Key::Side(1)), p.key(Key::Side(-1))), (set("gaps", "10"), set("gaps", "6")));
        assert_eq!((p.key(Key::Choose), write(&mut p, "17")), (None, set("gaps", "17")));
        // a mistake stays there to be corrected
        p.key(Key::Choose);
        assert_eq!(write(&mut p, "-3"), None);
        assert!(p.edit.is_some() && p.says.as_ref().is_some_and(|(_, wrong)| *wrong));
        assert_eq!(write(&mut p, "3"), set("gaps", "3"));
        assert_eq!(p.key(Key::Delete), set("gaps", "8"), "back to the usual");
        let mut p = panel("resolution");
        assert_eq!((p.key(Key::Side(1)), p.key(Key::Side(-1))), (set("resolution", "1920x1080"), set("resolution", "1280x720")));
        let mut p = panel("falling");
        assert_eq!(p.key(Key::Choose), set("snow", "off"));
        // letters of your own
        let mut p = panel("own frame");
        p.key(Key::Choose);
        assert_eq!(write(&mut p, "<=>|>=<|"), set("frame_text", "<=>|>=<|"));
    }

    #[test]
    fn editing_text() {
        let mut p = panel("signature");
        p.key(Key::Choose);
        write(&mut p, "");
        p.key(Key::Choose);
        for key in [Key::Clear, Key::Type('a'), Key::Type('c'), Key::Side(-1), Key::Type('雪'), Key::End, Key::Type('d'), Key::Erase, Key::Home, Key::Delete, Key::Side(-1), Key::Erase] {
            assert_eq!(p.key(key), None);
        }
        assert_eq!(p.edit.as_ref().unwrap().text(), "雪c");
        assert!(p.back() && p.edit.is_none(), "one step back leaves it as it was");
        assert!(p.back() && p.query.is_empty() && !p.back());
    }

    #[test]
    fn colours_are_mixed() {
        let mut p = panel("accent");
        assert_eq!(p.key(Key::Choose), None);
        assert_eq!(p.rows.len(), 5);
        let Some(Choice::Set("accent", first)) = p.key(Key::Side(1)) else { panic!() };
        assert_ne!(first, "#9fd8ff");
        // grey and back again doesn't lose the colour
        p.key(Key::Move(1));
        for _ in 0..70 { p.key(Key::Side(-1)); }
        assert!(p.mixing.unwrap().1[0] > 100.0 && p.mixing.unwrap().1[1] == 0.0);
        p.key(Key::Move(2));
        p.key(Key::Choose);
        assert_eq!(write(&mut p, "ff0000"), set("accent", "#ff0000"));
        p.key(Key::End);
        assert_eq!(p.key(Key::Choose), set("accent", ""));
    }

    #[test]
    fn lists_grow_and_shrink() {
        let mut p = panel("");
        p.go(PAGES.iter().position(|p| p.name == "Rules").unwrap());
        p.key(Key::Choose);
        assert_eq!(p.edit.as_ref().unwrap().text(), "app:org.kde.dolphin float");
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
        let mut p = panel("gaps");
        let at = |p: &mut Panel, what: Spot, dx: i32| {
            let (r, _) = *p.spots.iter().find(|(_, s)| *s == what).unwrap();
            let (x, y) = (r.loc.x + dx, r.loc.y + r.size.h / 2);
            let spot = p.at((x, y)).unwrap();
            p.point_at(spot);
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
        assert_eq!((p.page, p.query.as_str()), (3, ""));
    }

    /// Any page on any screen has to be drawable, however far a new page has written itself.
    #[test]
    fn draws_everywhere() {
        let (look, mut fonts) = (Look::default(), Fonts::load("").unwrap());
        for room in [px(0, 0, 320, 200), px(0, 0, 640, 360), px(0, 40, 1920, 1040)] {
            let mut p = panel("");
            p.refresh(&Config::default(), room);
            for page in 0..PAGES.len() {
                p.go(page);
                for ms in [0, 90, 200, 5000] {
                    p.prepare(&look, Duration::from_millis(ms));
                    p.paint(&look, &mut fonts, Duration::from_millis(ms));
                }
                p.key(Key::End);
                p.key(Key::Choose);
                assert!(p.top + p.shown() >= p.rows.len() && (p.rows.len() <= p.shown() || p.at >= p.top), "{page}");
                p.paint(&look, &mut fonts, Duration::from_secs(9));
                p.wheel(-90);
                assert!(p.at < p.top + p.shown());
            }
        }
    }
}
