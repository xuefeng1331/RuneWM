//! The gate: what stands between you and the desktop while the screen is locked, and before anybody has logged in.

use std::{
    collections::HashMap,
    hash::{BuildHasher, Hasher, RandomState},
    io::{BufRead, BufReader, Read, Write},
    os::unix::process::CommandExt,
    path::PathBuf,
    process::{Command, Stdio},
    rc::Rc,
    sync::atomic::{AtomicU32, Ordering},
    time::Duration,
};

use smithay::{
    backend::renderer::{element::Id, gles::GlesRenderer},
    reexports::calloop::channel::{self, Sender},
    utils::{Logical, Point, Rectangle, Size},
};
use tracing::{info, warn};

use crate::{
    canvas::{Canvas, Picture, Px, px},
    config::{ClockStyle, Config, Effect, Look, Place, WidgetFrame, Widgets, named},
    frame, launch,
    menu::{Key, Power},
    motion::{Run, pose},
    render::{Elem, picture, solid},
    session::Session,
    state::Rune,
    text::{CH, CW, Fonts, Rgb, fit, text_cols},
    theme::mix,
    ways::Way,
    widgets::{self, Sheet},
};

named!(/// What stands for you.
    Face { Picture = "picture", Rune = "rune", Off = "off" });

/// How the gate looks: the settings that begin with `lock_`.
#[derive(Clone, PartialEq, Debug)]
pub struct GateLook {
    /// or as windows do
    pub open: Option<Effect>,
    pub close: Option<Effect>,
    pub from: Way,
    pub time: i32,
    /// `same` as the desktop, or a drawing of ours
    pub wallpaper: String,
    /// percent
    pub dim: i32,
    pub clock: ClockStyle,
    pub clock_size: i32,
    pub clock_text: String,
    pub clock_date: String,
    pub clock_place: Place,
    pub place: Place,
    pub mask: String,
    pub face: Face,
    pub text: String,
    pub title: String,
    pub power: bool,
    /// seconds
    pub grace: i32,
    pub sleep: bool,
    /// minutes until the screen goes off while it is locked
    pub off: f32,
}

impl Default for GateLook {
    fn default() -> Self {
        Self {
            open: None, close: None, from: Way::Auto, time: 520, wallpaper: "same".into(), dim: 35,
            clock: ClockStyle::Blocks, clock_size: 2, clock_text: "%H:%M".into(), clock_date: "%A, %d %B".into(),
            clock_place: Place::At(50.0, 14.0), place: Place::At(50.0, 66.0), mask: "runes".into(), face: Face::Picture,
            text: String::new(), title: String::new(), power: true, grace: 0, sleep: false, off: 0.0,
        }
    }
}

/// Most letters a password can have here. The room for them is taken at the start, so nothing of it is left behind when it grows.
const LONGEST: usize = 512;
const WIDE: i32 = 440;
const FACE: i32 = 96;
const EDGE: i32 = 40;
/// one line in a list
const LINE: i32 = 32;
/// how long one rune stays while they are cast
const TURN: u128 = 70;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Why {
    Lock,
    Login,
    /// a program needs more rights: see `asks`
    Ask,
}

/// There can be two of them: the lock, and a question that waits behind it.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Door {
    Lock,
    Ask,
}

#[derive(Clone, PartialEq, Debug)]
enum State {
    /// somebody may type
    Waiting,
    Checking(Duration),
    Wrong,
    Open,
}

/// What can be clicked, and what the keys can go to.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Spot {
    Word,
    /// the one before, or the one after
    Person(i32),
    Desktop,
    Mode,
    Power(Power),
    /// of the list that is open
    Line(usize),
    Cancel,
    Allow,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Person {
    /// the one they log in with
    pub name: String,
    /// the one they like to be called
    pub says: String,
    pub picture: Option<PathBuf>,
}

/// Something to choose from.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Choice {
    /// what it is for us, and what it says
    pub all: Vec<(String, String)>,
    pub at: usize,
}

impl Choice {
    fn says(&self) -> &str {
        self.all.get(self.at).map_or("", |(_, says)| says)
    }

    pub fn id(&self) -> &str {
        self.all.get(self.at).map_or("", |(id, _)| id)
    }
}

/// What the one who checks the password has to say.
#[derive(Clone, PartialEq, Debug)]
pub enum Word {
    Ask { secret: bool, text: String },
    Tell(String),
    Warn(String),
    Yes,
    No(String),
    /// it isn't there anymore
    Gone,
    /// the desktop didn't start, so here we are again
    Back(String),
}

impl Word {
    pub fn read(line: &str) -> Option<Self> {
        let (word, rest) = line.split_once(' ').unwrap_or((line, ""));
        let text = |t: &str| t.trim().to_string();
        Some(match word {
            "ask" => {
                let (kind, what) = rest.split_once(' ').unwrap_or((rest, ""));
                Self::Ask { secret: kind != "plain", text: text(what).trim_end_matches([':', ' ']).to_string() }
            }
            "tell" => Self::Tell(text(rest)),
            "warn" => Self::Warn(text(rest)),
            "ok" => Self::Yes,
            "no" => Self::No(text(rest)),
            "back" => Self::Back(text(rest)),
            _ => return None,
        })
    }
}

/// The way to whoever knows whether the password is right.
struct Guard {
    to: Box<dyn Write>,
    /// goes before every answer
    head: String,
    /// it waits for an answer
    asked: bool,
    /// it has got an answer from us
    given: bool,
}

pub struct Gate {
    pub why: Why,
    typed: String,
    /// which rune stands for which letter; nothing to do with the letters
    dice: Vec<u32>,
    state: State,
    /// something to read, and whether it is bad news
    says: (String, bool),
    /// what is wanted, for the empty field
    asks: String,
    secret: bool,
    /// Enter was pressed before anybody could listen
    eager: bool,
    guard: Option<Guard>,
    /// which conversation this is; what comes late from another one means nothing
    number: u32,
    /// the one `says` is from
    said: u32,
    shade: Id,
    /// what its own wallpaper was made for
    paper_key: Option<(u64, (i32, i32))>,
    hear: Sender<(u32, Word)>,
    pub came: Run,
    /// only at the login: everything but the wallpaper goes
    leaves: Option<Run>,
    /// nobody has seen it yet
    fresh: bool,
    shaken: Option<Run>,
    struck: Option<Run>,
    focus: Spot,
    hot: Option<Spot>,
    open: Option<(Spot, usize)>,
    sure: Option<Power>,
    pub people: Vec<Person>,
    pub who: usize,
    /// somebody is asked at once, not only when there is a password. polkit's helper counts a question without an answer
    /// as a wrong password, and a few of those lock the account
    pub early: bool,
    /// what a program wants to do, and which one it is
    pub message: String,
    pub wanted: String,
    pub desktops: Choice,
    pub modes: Choice,
    faces: HashMap<String, Option<Rc<Canvas>>>,
    /// how many of them have come, or are others now
    new_faces: u32,
    /// until then nobody has to say anything
    pub free: Duration,
    pub clock: (Picture, Point<i32, Logical>),
    pub panel: (Picture, Point<i32, Logical>),
    pub list: (Picture, Point<i32, Logical>),
    pub paper: crate::text::Panel,
    paper_is: PaperIs,
    under: Id,
    spots: Vec<(Px, Spot)>,
}

/// How far the wallpaper of a lock screen is. A picture file has to be made into one first.
#[derive(Clone, Copy)]
enum PaperIs {
    There,
    Awaited,
    Coming(Run),
}

/// Where something this big goes.
fn stand(place: Place, (w, h): (i32, i32), screen: Size<i32, Logical>) -> Point<i32, Logical> {
    let (x, y) = if let Place::At(x, y) = place { (x, y) } else { (50.0, 50.0) };
    let along = |room: i32, size: i32, at: f32| {
        let edge = EDGE.min((room - size).max(0) / 2);
        edge + ((room - size - 2 * edge) as f32 * at / 100.0) as i32
    };
    (along(screen.w, w, x), along(screen.h, h, y)).into()
}

impl Gate {
    pub fn new(why: Why, hear: Sender<(u32, Word)>, came: Run) -> Self {
        Self {
            why, typed: String::with_capacity(LONGEST * 4), dice: Vec::new(), state: State::Waiting, says: Default::default(), asks: "Password".into(), secret: true, eager: false,
            guard: None, number: 0, said: 0, shade: Id::new(), paper_key: None, hear, came, leaves: None, fresh: true, shaken: None, struck: None, focus: Spot::Word, hot: None, open: None, sure: None, people: Vec::new(), who: 0, early: true, message: String::new(), wanted: String::new(),
            desktops: Choice::default(), modes: Choice::default(), faces: HashMap::new(), new_faces: 0, free: Duration::ZERO, clock: Default::default(), panel: Default::default(),
            list: Default::default(), paper: crate::text::Panel::new(), paper_is: PaperIs::There, under: Id::new(), spots: Vec::new(),
        }
    }

    pub fn number(&self) -> u32 {
        self.number
    }

    pub fn is_open(&self) -> bool {
        self.state == State::Open
    }

    /// Nobody is asked anymore, and nothing of what was typed is left.
    pub fn close(&mut self) {
        self.forget();
        (self.guard, self.state) = (None, State::Open);
    }

    /// It was the right password.
    pub fn open_up(&mut self, run: Run) {
        self.forget();
        (self.state, self.leaves, self.open, self.says) = (State::Open, Some(run), None, Default::default());
    }

    pub fn person(&self) -> Option<&Person> {
        self.people.get(self.who)
    }

    /// For the tests, and for programs that want to know.
    pub fn report(&self) -> String {
        let state = match self.state { State::Waiting => "waiting", State::Checking(_) => "checking", State::Wrong => "wrong", State::Open => "open" };
        let mut out = format!("gate {state} {} {}\n", self.dice.len(), self.says.0);
        out += &format!("comes {} {} {}\n", self.person().map_or("", |p| &p.name), self.desktops.id(), self.modes.id());
        for (r, spot) in &self.spots {
            let name = match spot {
                Spot::Power(p) => p.says().0.replace(' ', "-").to_lowercase(),
                Spot::Person(by) => format!("person{by}"),
                Spot::Line(n) => format!("line{n}"),
                spot => format!("{spot:?}").to_lowercase(),
            };
            out += &format!("gate-{name} {} {} {} {}\n", r.loc.x, r.loc.y, r.size.w, r.size.h);
        }
        out
    }

    pub fn spot_at(&self, x: i32, y: i32) -> Option<Spot> {
        // the lines of a list that just closed are only gone in the next picture
        let there = |spot: &Spot| self.open.is_some() || !matches!(spot, Spot::Line(_));
        self.spots.iter().rev().find(|(r, spot)| there(spot) && r.contains((x, y))).map(|(_, spot)| *spot)
    }

    /// What was typed is gone, and if it was on its way already, it doesn't go.
    fn call_off(&mut self) {
        self.forget();
        self.dice.clear();
        self.eager = false;
        if matches!(self.state, State::Checking(_)) && self.guard.as_ref().is_none_or(|g| !g.given) {
            self.state = State::Waiting;
        }
    }

    fn forget(&mut self) {
        // SAFETY: zeros are valid text
        crate::pam::wipe(unsafe { self.typed.as_mut_vec() });
        self.typed.clear();
    }

    fn list_of(&self, spot: Spot) -> Option<&Choice> {
        match spot { Spot::Desktop => Some(&self.desktops), Spot::Mode => Some(&self.modes), _ => None }
    }

    /// Everything the keys can go to, in order.
    fn stops(&self) -> Vec<Spot> {
        if self.why == Why::Ask {
            return vec![Spot::Word, Spot::Cancel, Spot::Allow];
        }
        let chips = [Spot::Desktop, Spot::Mode].into_iter().filter(|s| self.list_of(*s).is_some_and(|c| c.all.len() > 1));
        std::iter::once(Spot::Word).chain(chips).chain(self.spots.iter().map(|(_, s)| *s).filter(|s| matches!(s, Spot::Power(_)))).collect()
    }

    fn step(&mut self, by: i32) {
        let stops = self.stops();
        let at = stops.iter().position(|s| *s == self.focus).unwrap_or(0) as i32;
        self.focus = stops[(at + by).rem_euclid(stops.len() as i32) as usize];
        self.sure = None;
    }

    // ---- painting

    /// Paints whatever has changed. Tells whether something is still moving.
    #[allow(clippy::too_many_arguments)]
    pub fn draw(&mut self, config: &Config, fonts: &mut Fonts, screen: Size<i32, Logical>, now: Duration, caps: bool, language: &str) -> bool {
        let look = &config.look;
        let lively = look.animations && !look.calm;
        self.shaken.take_if(|run| run.over(now));
        self.struck.take_if(|run| run.over(now));
        let turn = match self.state { State::Checking(since) if lively => Some((now.saturating_sub(since).as_millis() / TURN) as u32), _ => None };
        let lit = self.struck.map_or(0, |run| 6 - (run.at(now) * 6.0) as u32);
        let who = (self.who, &self.people, self.new_faces);
        let what = (
            (look.stamp, screen.w, screen.h, self.dice.len(), &self.dice, &self.typed.is_empty()), (turn, lit, &self.says, &self.asks, self.secret), (self.focus, self.hot, self.sure, self.open),
            (caps, language, matches!(self.state, State::Wrong)), (who.0, who.2, who.1.len()), (self.desktops.at, self.modes.at, self.desktops.all.len(), self.modes.all.len()),
        );
        let mut picture = std::mem::take(&mut self.panel.0);
        let mut spots = Vec::new();
        let ask = self.why == Why::Ask;
        picture.show(what, || if ask { self.paint_ask(look, fonts, turn, lit, caps, language, &mut spots) } else { self.paint(look, fonts, turn, lit, caps, language, &mut spots) });
        let size = picture.size();
        self.panel.0 = picture;
        let at = stand(if ask { look.ask.place } else { look.gate.place }, size, screen);
        if !spots.is_empty() {
            let (across, down) = frame::rim(look);
            self.spots = spots.into_iter().map(|(r, s): (Px, Spot)| (px(at.x + across + r.loc.x, at.y + down + r.loc.y, r.size.w, r.size.h), s)).collect();
        }
        self.panel.1 = at;
        if !ask {
            self.draw_list(look, fonts, screen);
            self.draw_clock(config, fonts, screen, px(at.x, at.y, size.0, size.1));
        }
        if let Some(run) = self.shaken {
            let t = run.at(now);
            self.panel.1.x += ((t * std::f32::consts::TAU * 3.0).sin() * (1.0 - t) * 12.0) as i32;
        }
        self.shaken.is_some() || self.struck.is_some() || turn.is_some()
    }

    fn draw_clock(&mut self, config: &Config, fonts: &mut Fonts, screen: Size<i32, Logical>, panel: Px) {
        let (look, set) = (&config.look, &config.look.gate);
        if set.clock_place == Place::Off {
            // it may have been there a moment ago
            self.clock.1 = (-20_000, 0).into();
            return;
        }
        let said = |text: &str| crate::stats::filled(text);
        let (time, date) = (said(&set.clock_text), said(&set.clock_date));
        // smaller on a small screen, and rather none than one behind the panel
        for size in (0..=set.clock_size).rev() {
            let own = Widgets {
                clock_style: if size == 0 { ClockStyle::Plain } else { set.clock }, clock_size: size.max(1), frame: WidgetFrame::None, colors: Default::default(), ..config.widgets.clone()
            };
            let what = (look.stamp, size, &time, &date);
            let mut picture = std::mem::take(&mut self.clock.0);
            picture.show(what, || {
                let sheet = Sheet { lines: widgets::big_clock(&time, &date, &own, look), ..Default::default() };
                widgets::paint_as(&sheet, look, &own, 1.0, fonts)
            });
            let at = stand(set.clock_place, picture.size(), screen);
            let area = px(at.x, at.y, picture.size().0, picture.size().1);
            self.clock = (picture, at);
            if !area.overlaps(panel) && area.size.w <= screen.w && area.size.h <= screen.h {
                return;
            }
        }
        self.clock.1 = (-20_000, 0).into();
    }

    fn draw_list(&mut self, look: &Look, fonts: &mut Fonts, screen: Size<i32, Logical>) {
        self.spots.retain(|(_, s)| !matches!(s, Spot::Line(_)));
        let Some((spot, at)) = self.open else { return };
        let (Some(all), Some(chip)) = (self.list_of(spot).cloned(), self.spots.iter().find(|(_, s)| *s == spot).map(|(r, _)| *r)) else { return };
        let t = &look.theme;
        let (w, (across, down)) = (chip.size.w, frame::rim(look));
        let most = ((screen.h - 2 * EDGE) / LINE - 1).max(1) as usize;
        let top = at.saturating_sub(most - 1);
        let rows = all.all.len().min(most);
        let mut picture = std::mem::take(&mut self.list.0);
        picture.show((look.stamp, &all.all, all.at, at, w, top), || {
            let mut c = frame::sheet(look, w, rows as i32 * LINE + 8);
            for (row, (n, (_, says))) in all.all.iter().enumerate().skip(top).take(rows).enumerate() {
                let y = 4 + row as i32 * LINE;
                if n == at {
                    c.round(px(4, y, w - 8, LINE), 6, mix(t.surface, t.accent, 0.2));
                }
                let mark = if n == all.at { "•" } else { " " };
                c.text(fonts, 12, y + (LINE - CH) / 2, mark, t.accent, true);
                c.text(fonts, 12 + 2 * CW, y + (LINE - CH) / 2, &fit(says, (w - 24) / CW - 2), if n == at { t.text } else { t.dim }, n == at);
            }
            frame::framed(c, "", None, look, fonts)
        });
        let size = picture.size();
        // below its button, or above it where there is no room
        let below = chip.loc.y + chip.size.h + 4;
        let y = if below + size.1 <= screen.h { below } else { (chip.loc.y - 4 - size.1).max(0) };
        let x = (chip.loc.x - across).clamp(0, (screen.w - size.0).max(0));
        self.list = (picture, (x, y).into());
        self.spots.extend((0..rows).map(|row| (px(x + across, y + down + 4 + row as i32 * LINE, w, LINE), Spot::Line(top + row))));
    }

    /// Whether there is a list to show.
    pub fn list_open(&self) -> bool {
        self.open.is_some()
    }

    #[allow(clippy::too_many_arguments)]
    fn paint_face(&self, c: &mut Canvas, who: &Person, middle: i32, top: i32, size: i32, look: &Look, fonts: &mut Fonts) {
        let (x, y) = (middle - size / 2, top + (FACE - size) / 2);
        let round = if look.gate_frame_written() { 0 } else { size / 6 };
        // the small ones are only there to say that there are more
        c.strength = if size < FACE { 0.45 } else { 1.0 };
        match self.faces.get(&who.name) {
            Some(Some(face)) if look.gate.face == Face::Picture && size == FACE => {
                c.paste(face, x, y);
                c.ring(px(x, y, size, size), 0, 1, |_, _| look.theme.line);
            }
            _ => {
                let (back, front) = launch::tile(&who.name, &look.theme);
                c.round(px(x, y, size, size), round, back);
                c.icon(fonts, launch::rune_of(&who.says), (middle, top + FACE / 2), size * 3 / 5, front);
            }
        }
        c.strength = 1.0;
    }

    /// The letters that stand for the password.
    fn masked(&self, look: &Look, turn: Option<u32>) -> Vec<char> {
        let count = self.dice.len();
        match look.gate.mask.as_str() {
            "nothing" => Vec::new(),
            "runes" => {
                let all: Vec<char> = look.magic().into_iter().filter(|c| crate::text::char_cols(*c) == 1).collect();
                let all = if all.is_empty() { vec!['*'] } else { all };
                self.dice.iter().enumerate().map(|(i, dice)| all[(dice.wrapping_add(turn.unwrap_or(0).wrapping_mul(7 + i as u32 * 3))) as usize % all.len()]).collect()
            }
            own => {
                let all: Vec<char> = own.chars().filter(|c| crate::text::char_cols(*c) == 1).collect();
                (0..count).map(|i| all.get(i % all.len().max(1)).copied().unwrap_or('•')).collect()
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn paint(&self, look: &Look, fonts: &mut Fonts, turn: Option<u32>, lit: u32, caps: bool, language: &str, spots: &mut Vec<(Px, Spot)>) -> Canvas {
        let (t, set) = (&look.theme, &look.gate);
        let faces = set.face != Face::Off;
        let text = crate::stats::filled(&set.text);
        let chips: Vec<(Spot, &Choice)> = [Spot::Desktop, Spot::Mode].into_iter().filter_map(|s| Some((s, self.list_of(s)?))).filter(|(_, c)| c.all.len() > 1).collect();
        let high = 24 + if faces { FACE + 12 } else { 0 } + CH + if text.is_empty() { 0 } else { CH + 4 } + 14 + 42 + 8 + 2 * CH
            + if chips.is_empty() { 0 } else { 6 + 36 } + if set.power { 8 + LINE } else { 0 } + 18;
        let mut c = frame::sheet(look, WIDE, high);
        let (middle, inner) = (WIDE / 2, WIDE - 2 * EDGE);
        let hot = |spot: Spot| self.hot == Some(spot) || self.focus == spot && spot != Spot::Word;
        let mut y = 24;
        let count = self.people.len() as i32;
        let beside = |by: i32| (count > 1).then(|| &self.people[(self.who as i32 + by).rem_euclid(count) as usize]);
        if faces {
            for by in [-1, 1] {
                if let Some(who) = beside(by).filter(|_| count > 2 || by == 1) {
                    self.paint_face(&mut c, who, middle + by * 120, y, 56, look, fonts);
                }
            }
            if let Some(who) = self.person() {
                self.paint_face(&mut c, who, middle, y, FACE, look, fonts);
            }
            y += FACE + 12;
        }
        if count > 1 {
            for (by, sign) in [(-1, "‹"), (1, "›")] {
                let x = if by < 0 { EDGE } else { WIDE - EDGE - LINE };
                c.text(fonts, x + (LINE - CW) / 2, y, sign, if hot(Spot::Person(by)) { t.accent } else { t.dim }, true);
                // the arrow, and the face above it
                let top = if faces { 24 } else { y - 6 };
                spots.push((px(x, top, if faces { 92 } else { LINE }, y + CH + 6 - top), Spot::Person(by)));
            }
        }
        centred(&mut c, fonts, y, self.person().map_or("", |p| &p.says), t.text, true);
        y += CH;
        if !text.is_empty() {
            centred(&mut c, fonts, y + 4, &text, t.dim, false);
            y += CH + 4;
        }
        y += 14;
        self.paint_field(&mut c, y, look, fonts, turn, lit, language, spots);
        y += 42 + 8;
        self.paint_says(&mut c, y, look, fonts, turn.is_some(), caps);
        y += 2 * CH;

        if !chips.is_empty() {
            y += 6;
            let wide = (inner - 12 * (chips.len() as i32 - 1)) / chips.len() as i32;
            for (i, (spot, choice)) in chips.iter().enumerate() {
                let r = px(EDGE + i as i32 * (wide + 12), y, wide, 36);
                let on = hot(*spot) || self.open.is_some_and(|(s, _)| s == *spot);
                c.round(r, 8, if on { mix(t.surface, t.accent, 0.2) } else { t.raised });
                c.ring(r, 8, 1, |_, _| if self.focus == *spot { t.accent } else { t.line });
                c.text(fonts, r.loc.x + 12, y + 8, &fit(choice.says(), wide / CW - 5), t.text, false);
                c.text(fonts, r.loc.x + wide - 12 - CW, y + 8, "▾", t.dim, false);
                spots.push((r, *spot));
            }
            y += 36;
        }
        if set.power {
            y += 8;
            let all = [Power::Suspend, Power::Restart, Power::ShutDown];
            let wide = inner / all.len() as i32;
            for (i, power) in all.into_iter().enumerate() {
                let r = px(EDGE + i as i32 * wide + 4, y, wide - 8, LINE);
                let (spot, sure) = (Spot::Power(power), self.sure == Some(power));
                let on = hot(spot);
                if on {
                    c.round(r, 8, mix(t.surface, if sure { t.alert } else { t.accent }, 0.2));
                }
                let label = if sure { "Sure?" } else { power.says().0 };
                c.text(fonts, r.loc.x + (r.size.w - text_cols(label) * CW) / 2, y + (LINE - CH) / 2, label, if sure { t.alert } else if on { t.text } else { t.dim }, on || sure);
                spots.push((r, spot));
            }
        }
        frame::framed(c, &crate::stats::filled(&set.title), matches!(self.state, State::Wrong).then_some(t.alert), look, fonts)
    }

    /// Where the password goes, as wide as the panel lets it.
    #[allow(clippy::too_many_arguments)]
    fn paint_field(&self, c: &mut Canvas, y: i32, look: &Look, fonts: &mut Fonts, turn: Option<u32>, lit: u32, language: &str, spots: &mut Vec<(Px, Spot)>) {
        let (t, inner) = (&look.theme, WIDE - 2 * EDGE);
        let field = px(EDGE, y, inner, 42);
        let bad = matches!(self.state, State::Wrong);
        c.round(field, 8, t.raised);
        c.ring(field, 8, 2, |_, _| if bad { t.alert } else if self.focus == Spot::Word { t.accent } else { t.line });
        spots.push((field, Spot::Word));
        c.icon(fonts, '\u{f033e}', (field.loc.x + 22, y + 21), 18, if bad { t.alert } else { t.accent });
        let end = field.loc.x + inner - 14 - if language.is_empty() { 0 } else { (text_cols(language) + 1) * CW };
        if !language.is_empty() {
            c.text(fonts, end + CW, y + 11, language, t.dim, false);
        }
        let start = field.loc.x + 42;
        let letters: Vec<char> = if self.secret { self.masked(look, turn) } else { self.typed.chars().collect() };
        let step = if self.secret { 14 } else { CW };
        // the end of it is what matters
        let room = ((end - start - 6) / step).max(1) as usize;
        let hidden = letters.len().saturating_sub(room);
        let mut x = start;
        for (i, letter) in letters.iter().enumerate().skip(hidden) {
            let newest = i + 1 == letters.len() && lit > 0;
            let colour = if turn.is_some() { mix(t.accent, t.accent2, crate::art::noise(i as i32, turn.unwrap_or(0) as i32, 3)) } else if newest { mix(t.text, t.accent, lit as f32 / 6.0) } else { t.text };
            c.text(fonts, x, y + 11, &letter.to_string(), colour, true);
            x += step * if self.secret { 1 } else { crate::text::char_cols(*letter).max(1) };
        }
        // a question has it above the field
        if letters.is_empty() && self.dice.is_empty() && self.why != Why::Ask {
            c.text(fonts, start + 6, y + 11, &fit(&self.asks, room as i32), t.dim, false);
        }
        if self.focus == Spot::Word && turn.is_none() {
            c.round(px(x, y + 11, 2, CH - 1), 1, t.accent);
        }
    }

    /// Two lines for what there is to say. There is always room for them, so nothing jumps.
    fn paint_says(&self, c: &mut Canvas, y: i32, look: &Look, fonts: &mut Fonts, turning: bool, caps: bool) {
        let t = &look.theme;
        let (says, bad) = match &self.says {
            (says, bad) if !says.is_empty() => (says.as_str(), *bad),
            _ if matches!(self.state, State::Checking(_)) && !turning => ("Checking", false),
            _ if caps => ("Caps Lock is on", false),
            _ => ("", false),
        };
        for (row, line) in crate::notes::wrap(says, (WIDE - 2 * EDGE) / CW).iter().take(2).enumerate() {
            centred(c, fonts, y + row as i32 * CH, line, if bad { t.alert } else { t.dim }, false);
        }
    }

    /// A program wants something: what it is, whose password that takes, and the two answers.
    #[allow(clippy::too_many_arguments)]
    fn paint_ask(&self, look: &Look, fonts: &mut Fonts, turn: Option<u32>, lit: u32, caps: bool, language: &str, spots: &mut Vec<(Px, Spot)>) -> Canvas {
        const SIGN: i32 = 52;
        const BUTTON: i32 = 40;
        let (t, set, inner) = (&look.theme, &look.ask, WIDE - 2 * EDGE);
        let lines = |text: &str, most: usize| -> Vec<String> {
            let mut all = crate::notes::wrap(text, inner / CW);
            if all.len() > most {
                all.truncate(most);
                let last = all.pop().unwrap_or_default();
                all.push(fit(&format!("{last}…"), inner / CW));
            }
            all.into_iter().filter(|l| !l.is_empty()).collect()
        };
        let (message, wanted) = (lines(&self.message, 6), lines(&self.wanted, 3));
        let sign = set.sign.trim();
        let high = 24 + if sign.is_empty() { 0 } else { SIGN + 14 } + message.len() as i32 * CH + if wanted.is_empty() { 0 } else { 6 + wanted.len() as i32 * CH }
            + 18 + CH + 6 + 42 + 8 + 2 * CH + 8 + BUTTON + 20;
        let mut c = frame::sheet(look, WIDE, high);
        let mut y = 24;
        if !sign.is_empty() {
            match sign.chars().next().filter(|_| sign.chars().count() == 1) {
                Some(one) => c.icon(fonts, one, (WIDE / 2, y + SIGN / 2), SIGN, t.accent),
                None => centred(&mut c, fonts, y + (SIGN - CH) / 2, sign, t.accent, true),
            }
            y += SIGN + 14;
        }
        for line in &message {
            centred(&mut c, fonts, y, line, t.text, true);
            y += CH;
        }
        for (row, line) in wanted.iter().enumerate() {
            y += if row == 0 { 6 } else { 0 };
            centred(&mut c, fonts, y, line, t.dim, false);
            y += CH;
        }
        y += 18;

        // what goes into the field, and whose it is
        let several = self.people.len() > 1;
        let room = (inner - if several { 2 * LINE + CW } else { 0 }) / CW;
        c.text(fonts, EDGE, y, &fit(&format!("{} of {}", self.asks, self.person().map_or("", |p| &p.says)), room), t.dim, false);
        if several {
            for (n, (by, sign)) in [(-1, "‹"), (1, "›")].into_iter().enumerate() {
                let r = px(WIDE - EDGE - (2 - n as i32) * LINE, y - 6, LINE, CH + 12);
                c.text(fonts, r.loc.x + (LINE - CW) / 2, y, sign, if self.hot == Some(Spot::Person(by)) { t.accent } else { t.text }, true);
                spots.push((r, Spot::Person(by)));
            }
        }
        y += CH + 6;
        self.paint_field(&mut c, y, look, fonts, turn, lit, language, spots);
        y += 42 + 8;
        self.paint_says(&mut c, y, look, fonts, turn.is_some(), caps);
        y += 2 * CH + 8;

        let wide = (inner - 12) / 2;
        for (n, (spot, label)) in [(Spot::Cancel, "Cancel"), (Spot::Allow, "Allow")].into_iter().enumerate() {
            let r = px(EDGE + n as i32 * (wide + 12), y, wide, BUTTON);
            let (hot, main) = (self.hot == Some(spot), spot == Spot::Allow);
            // it stands out as soon as there is something to send
            let ready = main && (!self.dice.is_empty() || !self.secret);
            c.round(r, 8, if ready { mix(t.surface, t.accent, if hot { 0.45 } else { 0.3 }) } else if hot { mix(t.raised, t.text, 0.1) } else { t.raised });
            c.ring(r, 8, if self.focus == spot { 2 } else { 1 }, |_, _| if self.focus == spot || ready { t.accent } else { t.line });
            c.text(fonts, r.loc.x + (wide - text_cols(label) * CW) / 2, y + (BUTTON - CH) / 2, label, if main && !ready { t.dim } else { t.text }, main);
            spots.push((r, spot));
        }
        frame::framed(c, &crate::stats::filled(&set.title), matches!(self.state, State::Wrong).then_some(t.alert), look, fonts)
    }
}

/// One line in the middle of a panel.
fn centred(c: &mut Canvas, fonts: &mut Fonts, y: i32, text: &str, colour: Rgb, bold: bool) {
    let text = fit(text, (WIDE - 2 * EDGE) / CW);
    c.text(fonts, (WIDE - text_cols(&text) * CW) / 2, y, &text, colour, bold);
}

impl Look {
    /// Whether the frame of our own panels is made of letters. Those have no round corners.
    fn gate_frame_written(&self) -> bool {
        frame::rim(self).1 > 0
    }
}

/// Reads what is said on one of these ends, line by line, until nobody is there anymore.
pub fn listen(from: impl Read + Send + 'static, mut tell: impl FnMut(Option<&str>) -> bool + Send + 'static) {
    std::thread::spawn(move || {
        // nobody has this much to say in one line
        let mut from = BufReader::new(from);
        let mut line = Vec::new();
        // in the middle of one that is too long
        let mut skip = false;
        loop {
            line.clear();
            match (&mut from).take(4096).read_until(b'\n', &mut line) {
                Ok(1..) if line.last() == Some(&b'\n') => {
                    if !std::mem::take(&mut skip) && !tell(Some(String::from_utf8_lossy(&line).trim())) {
                        return;
                    }
                }
                Ok(4096) => skip = true,
                _ => {
                    tell(None);
                    return;
                }
            }
        }
    });
}

impl Rune {
    /// Locks the screen ourselves. `alone`: nobody asked for it, it is only that nobody was here for a while.
    pub fn lock_up(&mut self, alone: bool) {
        if self.lock.on {
            return;
        }
        // a lock that nobody can open would be a trap
        let someone = if self.session == Session::Test { std::env::var_os("RUNEWM_PAM").is_some() } else { crate::pam::rules().is_some() && crate::pam::me().is_some() };
        if !someone {
            warn!("there are no rules for PAM, so nobody could check the password");
            self.say("The screen isn't locked", "Nothing on this computer could check your password. Installing PAM's rules for RuneWM fixes that.");
            return;
        }
        let (hear, heard) = channel::channel();
        if self.handle.insert_source(heard, |event, _, state| {
            if let channel::Event::Msg((number, word)) = event {
                state.gate_hears(number, word);
            }
        }).is_err() {
            return;
        }
        info!("locking");
        let now = self.time();
        let mut gate = Gate::new(Why::Lock, hear, Run::new(now, self.config.look.gate.time as u32, &self.config.look));
        let me = self.myself();
        // a picture that is gone, or was made for another scale, is of no use
        let wide = Canvas::new(FACE, FACE).data().len();
        gate.faces = self.lock.faces.iter().filter(|(name, face)| me.picture.is_some() && **name == me.name && face.as_ref().is_some_and(|f| f.data().len() == wide))
            .map(|(name, face)| (name.clone(), face.clone())).collect();
        gate.people = vec![me];
        if alone {
            gate.free = now + Duration::from_secs(self.config.look.gate.grace as u64);
        }
        self.shut();
        self.lock.gate = Some(gate);
        self.lock.gone = None;
        // the mouse isn't needed to type
        self.cursor_away = true;
        self.ask_guard(Door::Lock);
        self.fetch_faces();
        self.refocus();
        self.pointer_moved();
        self.queue_redraw();
    }

    /// Opens the gate, and the desktop is there again.
    pub fn unlock_own(&mut self) {
        let Some(mut gate) = self.lock.gate.take() else { return };
        info!("unlocked");
        gate.close();
        let look = &self.config.look;
        // it turns back where it is
        let there = gate.came.at(self.time());
        let gone = (gate, Run::new(self.time(), look.gate.time as u32, look).after(there));
        self.tell_lock(false);
        self.lock.open();
        self.lock.gone = Some(gone);
        self.last_touch = self.time();
        self.left_alone = false;
        self.refocus();
        self.pointer_moved();
        self.queue_redraw();
    }

    fn gate_at(&mut self, door: Door) -> Option<&mut Gate> {
        match door {
            Door::Lock => self.lock.gate.as_mut(),
            Door::Ask => self.asks.gate.as_mut(),
        }
    }

    /// The one that hears the keys and the mouse.
    fn front(&self) -> Door {
        if self.lock.on { Door::Lock } else { Door::Ask }
    }

    /// Whether something stands in front of the desktop, and nothing else gets a key or a click.
    pub fn barred(&self) -> bool {
        self.lock.on || self.asks.gate.is_some()
    }

    /// Our own program that checks the password of whoever sits here.
    fn own_guard(&self) -> std::io::Result<crate::asks::Ends> {
        let test = (self.session == Session::Test).then(|| std::env::var_os("RUNEWM_PAM")).flatten();
        // a program of its own: a broken PAM module mustn't take the desktop down, or worse, open it
        let mut command = match test {
            Some(program) => Command::new(program),
            None => { let mut c = Command::new("/proc/self/exe"); c.arg("--ask-pam"); c }
        };
        // SAFETY: prctl may be called between fork and exec
        unsafe { command.pre_exec(|| { libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL); Ok(()) }) };
        let mut child = command.stdin(Stdio::piped()).stdout(Stdio::piped()).process_group(0).spawn()?;
        let gone = std::io::ErrorKind::BrokenPipe;
        let (to, from) = (child.stdin.take().ok_or(gone)?, child.stdout.take().ok_or(gone)?);
        Ok((Box::new(to), Box::new(from), Some(child)))
    }

    /// Somebody begins to ask for the password.
    pub fn ask_guard(&mut self, door: Door) {
        let Some(gate) = self.gate_at(door) else { return };
        // never the same twice: a late answer to an older lock mustn't open this one
        static COUNT: AtomicU32 = AtomicU32::new(1);
        gate.number = COUNT.fetch_add(1, Ordering::Relaxed);
        gate.guard = None;
        let (number, hear, why, name) = (gate.number, gate.hear.clone(), gate.why, gate.person().map_or(String::new(), |p| p.name.clone()));
        if why == Why::Login {
            let to = self.ask_service(&format!("login {number} {name}"));
            if let (Ok(to), Some(gate)) = (to, &mut self.lock.gate) {
                gate.guard = Some(Guard { to: Box::new(to), head: format!("answer {number} "), asked: false, given: false });
            }
            return;
        }
        let ask = why == Why::Ask;
        let ends = if ask { self.ask_helper(&name) } else { self.own_guard() };
        let Some(gate) = self.gate_at(door) else { return };
        let (to, from, mut child) = match ends {
            Ok(ends) => ends,
            Err(err) => {
                warn!("nobody checks the password: {err}");
                gate.says = ("The password can't be checked right now".into(), true);
                if matches!(gate.state, State::Checking(_)) {
                    (gate.state, gate.eager) = (State::Wrong, false);
                }
                return;
            }
        };
        gate.guard = Some(Guard { to, head: String::new(), asked: false, given: false });
        let read = if ask { crate::asks::word } else { Word::read };
        listen(from, move |line| {
            let word = line.map_or(Some(Word::Gone), read);
            let going = word.is_none_or(|word| hear.send((number, word)).is_ok()) && line.is_some();
            if !going && let Some(child) = &mut child {
                let _ = child.kill();
                let _ = child.wait();
            }
            going
        });
    }

    pub fn gate_hears(&mut self, number: u32, word: Word) {
        let (now, look) = (self.time(), self.config.look.clone());
        if let (Word::Back(text), Some(gate)) = (&word, self.lock.gate.as_mut().filter(|g| g.number == number && g.why == Why::Login)) {
            gate.dice.clear();
            (gate.state, gate.leaves, gate.says) = (State::Waiting, None, (text.clone(), true));
            gate.came = Run::new(now, look.gate.time as u32, &look);
            self.ask_guard(Door::Lock);
            return self.queue_redraw();
        }
        let door = if self.lock.gate.as_ref().is_some_and(|g| g.number == number) { Door::Lock } else { Door::Ask };
        let Some(gate) = self.gate_at(door).filter(|g| g.number == number && g.state != State::Open) else { return };
        match word {
            Word::Ask { secret, text } => {
                // the usual question needs no other words
                let text = if text.is_empty() || secret && text.eq_ignore_ascii_case("password") { "Password".into() } else { text };
                // a password was typed before anybody asked, and that mustn't be the answer to a question everybody can read
                if gate.eager && !secret {
                    gate.call_off();
                    gate.state = State::Waiting;
                }
                (gate.asks, gate.secret) = (text, secret);
                if let Some(guard) = &mut gate.guard {
                    guard.asked = true;
                }
                if gate.eager {
                    return self.hand_over(door);
                }
                // one more question, after the password
                if matches!(gate.state, State::Checking(_)) {
                    (gate.state, gate.dice) = (State::Waiting, Vec::new());
                }
            }
            Word::Tell(_) | Word::Warn(_) if matches!(&word, Word::Tell(t) | Word::Warn(t) if t.is_empty()) => {}
            Word::Tell(ref text) | Word::Warn(ref text) => {
                // PAM likes to say one thing in two parts
                let before = if gate.said == number && !gate.says.0.is_empty() { format!("{} ", gate.says.0) } else { String::new() };
                gate.says = (before + text, matches!(word, Word::Warn(_)) || gate.said == number && gate.says.1);
                gate.said = number;
            }
            Word::Back(_) => return,
            Word::Yes => return self.gate_opens(door),
            Word::No(_) | Word::Gone => {
                let tried = matches!(gate.state, State::Checking(_));
                // it left before it took what was typed, and that mustn't go to the next one by itself
                if gate.guard.take().is_none_or(|g| !g.given) {
                    gate.eager = false;
                    if tried {
                        gate.forget();
                    }
                }
                if tried {
                    gate.state = State::Wrong;
                    gate.shaken = (look.animations && !look.calm).then(|| Run::new(now, 420, &look));
                    if gate.typed.is_empty() {
                        gate.dice.clear();
                    }
                    if gate.says.0.is_empty() {
                        let no = if gate.why == Why::Ask { "That didn't work. Try again" } else { "That doesn't open it. Try again" };
                        gate.says = (if word == Word::Gone { "The password can't be checked right now" } else { no }.into(), true);
                    }
                }
                // not again and again by itself, if it can't even ask; the next letter starts it
                if tried && gate.early && word != Word::Gone {
                    self.ask_guard(door);
                }
            }
        }
        self.queue_redraw();
    }

    fn gate_opens(&mut self, door: Door) {
        match self.gate_at(door).map(|g| g.why) {
            Some(Why::Lock) => self.unlock_own(),
            Some(Why::Login) => self.come_in(),
            Some(Why::Ask) => self.stop_asking(true),
            None => {}
        }
    }

    /// Hands over what was typed.
    fn hand_over(&mut self, door: Door) {
        let now = self.time();
        let Some(gate) = self.gate_at(door) else { return };
        gate.says = Default::default();
        gate.sure = None;
        if gate.guard.is_none() {
            gate.eager = true;
            gate.state = State::Checking(now);
            return self.ask_guard(door);
        }
        let guard = gate.guard.as_mut().unwrap();
        gate.state = State::Checking(now);
        gate.eager = !guard.asked;
        if guard.asked {
            (guard.asked, guard.given) = (false, true);
            // in pieces, so there is no other copy of it
            let sent = guard.to.write_all(guard.head.as_bytes()).and_then(|()| guard.to.write_all(gate.typed.as_bytes())).and_then(|()| guard.to.write_all(b"\n")).and_then(|()| guard.to.flush());
            if sent.is_err() {
                gate.guard = None;
            }
            gate.forget();
        }
        self.queue_redraw();
    }

    pub fn gate_key(&mut self, key: Key) {
        // half a password that nobody sees helps nobody
        let key = match key { Key::More => Key::Choose, Key::EraseWord | Key::DeleteWord => Key::Clear, key => key.plain() };
        let (now, look, door) = (self.time(), self.config.look.clone(), self.front());
        let Some(gate) = self.gate_at(door) else { return };
        if gate.state == State::Open {
            return;
        }
        // something new begins
        if matches!(gate.state, State::Wrong) && matches!(key, Key::Type(_) | Key::Erase | Key::Clear | Key::Close) {
            gate.state = State::Waiting;
            gate.says = Default::default();
        }
        // what is shown belongs to the try before, until something is typed
        let stale = matches!(gate.state, State::Checking(_)) && gate.typed.is_empty();
        let mut asleep = false;
        match key {
            _ if gate.open.is_some() && matches!(key, Key::Move(_) | Key::Side(_) | Key::Tab(_) | Key::Choose | Key::Close) => {
                let (spot, at) = gate.open.unwrap();
                let most = gate.list_of(spot).map_or(1, |c| c.all.len()) as i32;
                match key {
                    Key::Choose => return self.gate_picks(spot, at),
                    Key::Close => gate.open = None,
                    Key::Move(by) | Key::Tab(by) | Key::Side(by) => gate.open = Some((spot, (at as i32 + by).rem_euclid(most) as usize)),
                    _ => {}
                }
            }
            Key::Close if gate.why == Why::Ask => return self.stop_asking(false),
            Key::Type(' ') | Key::Choose if gate.focus != Spot::Word => {
                let spot = gate.focus;
                return self.gate_click(spot);
            }
            Key::Type(c) => {
                gate.focus = Spot::Word;
                asleep = gate.early && gate.guard.is_none() && gate.typed.is_empty() && gate.state == State::Waiting;
                if stale {
                    gate.dice.clear();
                }
                if gate.dice.len() < LONGEST {
                    gate.typed.push(c);
                    gate.dice.push(RandomState::new().build_hasher().finish() as u32);
                    gate.struck = (look.animations && !look.calm).then(|| Run::new(now, 220, &look));
                }
            }
            Key::Erase if !stale => {
                if let Some(last) = gate.typed.pop() {
                    let from = gate.typed.len();
                    // SAFETY: what pop left behind is still in the room this has
                    crate::pam::wipe(unsafe { std::slice::from_raw_parts_mut(gate.typed.as_mut_ptr().add(from), last.len_utf8()) });
                    gate.dice.pop();
                }
            }
            Key::Clear | Key::Delete if !stale => gate.call_off(),
            Key::Close => {
                (gate.sure, gate.focus) = (None, Spot::Word);
                if !stale {
                    gate.call_off();
                }
            }
            Key::Choose => {
                if matches!(gate.state, State::Checking(_)) {
                    gate.eager = true;
                } else if !gate.typed.is_empty() || !gate.secret {
                    return self.hand_over(door);
                }
            }
            Key::Tab(by) | Key::Move(by) => gate.step(by),
            Key::Side(by) if gate.focus != Spot::Word => gate.step(by),
            Key::Side(by) if gate.typed.is_empty() => return self.other_person(by),
            _ => {}
        }
        if asleep {
            self.ask_guard(door);
        }
        self.queue_redraw();
    }

    fn gate_picks(&mut self, spot: Spot, at: usize) {
        let Some(gate) = &mut self.lock.gate else { return };
        gate.open = None;
        let choice = if spot == Spot::Desktop { &mut gate.desktops } else { &mut gate.modes };
        choice.at = at.min(choice.all.len().saturating_sub(1));
        if let (Spot::Mode, Some(line)) = (spot, &self.lines.profiles) {
            line.ask(choice.id().to_string());
        }
        self.queue_redraw();
    }

    fn other_person(&mut self, by: i32) {
        let door = self.front();
        let Some(gate) = self.gate_at(door).filter(|g| g.people.len() > 1 && !matches!(g.state, State::Checking(_) | State::Open)) else { return };
        gate.who = (gate.who as i32 + by).rem_euclid(gate.people.len() as i32) as usize;
        gate.forget();
        gate.dice.clear();
        (gate.state, gate.says, gate.asks, gate.secret, gate.eager) = (State::Waiting, Default::default(), "Password".into(), true, false);
        gate.guard = None;
        let early = gate.early;
        self.usual_desktop();
        if early {
            self.ask_guard(door);
        }
        self.queue_redraw();
    }

    pub fn gate_click(&mut self, spot: Spot) {
        let (now, door) = (self.time(), self.front());
        let Some(gate) = self.gate_at(door) else { return };
        if gate.state == State::Open {
            return;
        }
        let sure = gate.sure.take();
        match spot {
            Spot::Word => (gate.focus, gate.open) = (Spot::Word, None),
            Spot::Person(by) => {
                gate.open = None;
                return self.other_person(by);
            }
            Spot::Desktop | Spot::Mode => {
                gate.focus = spot;
                let at = gate.list_of(spot).map_or(0, |c| c.at);
                gate.open = if gate.open.is_some_and(|(s, _)| s == spot) { None } else { Some((spot, at)) };
            }
            Spot::Line(at) => if let Some((spot, _)) = gate.open { return self.gate_picks(spot, at) },
            Spot::Cancel => return self.stop_asking(false),
            Spot::Allow => {
                // without a password it shows where that goes
                gate.focus = Spot::Word;
                return self.gate_key(Key::Choose);
            }
            Spot::Power(power) => {
                (gate.focus, gate.open) = (spot, None);
                // at the login too: somebody else's desktop may still be open behind it
                if power != Power::Suspend && sure != Some(power) {
                    gate.sure = Some(power);
                } else {
                    self.last_touch = now;
                    self.spawn(match power { Power::Suspend => "systemctl suspend", Power::Restart => "systemctl reboot", _ => "systemctl poweroff" });
                }
            }
        }
        self.queue_redraw();
    }

    /// The pointer is on something else now.
    pub fn gate_points(&mut self, spot: Option<Spot>) {
        let door = self.front();
        let Some(gate) = self.gate_at(door) else { return };
        if let (Some(Spot::Line(n)), Some((of, _))) = (spot, gate.open) {
            gate.open = Some((of, n));
        }
        if std::mem::replace(&mut gate.hot, spot) != spot {
            self.queue_redraw();
        }
    }

    /// Draws the gate, if it is there. Tells whether it hides everything else.
    pub fn gate_elements(&mut self, renderer: &mut GlesRenderer, now: Duration, out: &mut Vec<Elem>) -> bool {
        self.lock.gone.take_if(|(_, run)| run.over(now));
        let (mut gate, going) = match (self.lock.gate.take(), self.lock.gone.take()) {
            (Some(gate), _) => (gate, None),
            (None, Some((gate, run))) => (gate, Some(run)),
            _ => return false,
        };
        let (screen, language) = (self.output_size(), self.ui.language.clone());
        self.moving |= gate.draw(&self.config, &mut self.fonts, screen, now, self.ui.caps, &language);
        let mut scene = Vec::new();
        if gate.list_open() {
            picture(renderer, &gate.list.0.buffer, gate.list.1, None, 1.0, &mut scene);
        }
        for (what, at) in [&gate.panel, &gate.clock] {
            picture(renderer, &what.buffer, *at, None, 1.0, &mut scene);
        }
        let whole = Rectangle::from_size(screen);
        let (dim, stamp) = (self.config.look.gate.dim, self.config.look.stamp);
        let login = gate.why == Why::Login;
        if login && std::mem::take(&mut gate.fresh) {
            gate.came = Run::new(now, self.config.look.gate.time as u32, &self.config.look);
        }
        let away = going.or(gate.leaves);
        let there = away.map_or(gate.came.at(now), |run| 1.0 - run.at(now));
        let effect = {
            let look = &self.config.look;
            look.calmed(if away.is_some() { look.gate.close.unwrap_or(look.close) } else { look.gate.open.unwrap_or(look.open) })
        };
        if login {
            // the wallpaper stays, because the desktop that comes next begins with it; only what stands in front of it comes and goes
            let front = std::mem::take(&mut scene);
            let still = there >= 1.0 || effect == Effect::Off;
            if still && away.is_none() {
                scene = front;
            } else if there > 0.0 && !still && let Some(fx) = &self.fx && let Some(shot) = fx.shoot(renderer, screen, front, None, None) {
                scene.push(self.screen_moves(fx, effect, self.config.look.gate.from, away.unwrap_or(gate.came), away.is_some(), &shot, whole, there, now));
            }
            self.moving |= !still && (there > 0.0 || away.is_none());
        }
        let shade = dim as f32 / 100.0 * if login { there } else { 1.0 };
        if shade > 0.0 {
            scene.push(solid(&gate.shade, whole, self.config.look.theme.background, shade, stamp as usize));
        }
        let own = self.config.look.gate.wallpaper.clone();
        if own == "same" {
            let over = scene.len();
            self.paper_elements(renderer, now, false, over, &mut scene);
        } else {
            let look = Look { wallpaper: own, wallpaper_size: 1.0, ..self.config.look.clone() };
            let real = self.pixels();
            let cells = ((real.w + CW - 1) / CW, (real.h + CH - 1) / CH);
            let before = gate.paper_key.replace((stamp, cells));
            if before != Some((stamp, cells)) {
                if crate::art::ours(&look.wallpaper) {
                    // shortcut: it stands still, give it the ticks of the desktop's if somebody wants it to move
                    gate.paper.update(crate::art::paper(&look, cells.0, cells.1, 0), &mut self.fonts);
                    gate.paper_is = PaperIs::There;
                } else {
                    if before.is_none() {
                        gate.paper_is = PaperIs::Awaited;
                    }
                    self.make_gate_paper(look, (stamp, cells));
                }
            }
            let zoom = self.zoom();
            let size = Size::from(((cells.0 * CW) as f64 / zoom, (cells.1 * CH) as f64 / zoom)).to_i32_round();
            let seen = match gate.paper_is { PaperIs::There => 1.0, PaperIs::Awaited => 0.0, PaperIs::Coming(run) => run.at(now) };
            if seen > 0.0 {
                picture(renderer, &gate.paper.buffer, (0, 0).into(), Some(size), seen, &mut scene);
            }
            if seen < 1.0 {
                self.moving |= seen > 0.0;
                scene.push(solid(&gate.under, whole, self.config.look.theme.background, 1.0, stamp as usize));
            }
        }
        if login {
            out.append(&mut scene);
            self.lock.gate = Some(gate);
            return true;
        }
        let shot = if there >= 1.0 || effect == Effect::Off { None } else { self.fx.as_ref().and_then(|fx| fx.shoot(renderer, screen, std::mem::take(&mut scene), None, None)) };
        let covers = shot.is_none() && going.is_none();
        if let (Some(shot), Some(fx)) = (shot, &self.fx) {
            self.moving = true;
            out.push(self.screen_moves(fx, effect, self.config.look.gate.from, going.unwrap_or(gate.came), going.is_some(), &shot, whole, there, now));
        } else if covers {
            out.append(&mut scene);
        }
        match going {
            Some(run) => self.lock.gone = Some((gate, run)),
            None => self.lock.gate = Some(gate),
        }
        covers
    }

    /// A picture as big as the screen on its way in or out.
    #[allow(clippy::too_many_arguments)]
    pub fn screen_moves(&self, fx: &crate::motion::Fx, effect: Effect, from: crate::ways::Way, run: Run, away: bool, shot: &crate::motion::Shot, whole: Px, there: f32, now: Duration) -> Elem {
        let look = &self.config.look;
        let course = from.course(&crate::ways::Place { area: whole, room: whole, button: None, pointer: self.pointer.current_location().to_i32_floor(), dice: run.dice() });
        if effect.magic() {
            return fx.magic(effect, course, away, shot, whole, there, 1.0, look, now);
        }
        let far = Look { slide_by: if course.slides().0 == 0.0 { whole.size.h } else { whole.size.w }, ..look.clone() };
        let (at, alpha) = pose(effect, course, whole, look.curve.at(there), &far);
        fx.plain(shot, at, alpha, None)
    }

    /// The picture this lock screen has for itself. Until it is there, the color behind it is all there is to see.
    fn make_gate_paper(&self, look: Look, key: (u64, (i32, i32))) {
        let spare = Look { wallpaper: crate::art::OWN[0].into(), ..look.clone() };
        self.make_paper(look, key.1, move |state, made| {
            let (now, Rune { lock, fonts, config, .. }) = (state.time(), &mut *state);
            // it may be open by now, or have another one
            let Some(gate) = lock.gate.as_mut().filter(|g| g.paper_key == Some(key)) else { return };
            match made {
                Ok(crate::art::Made::Photo(data)) => gate.paper.show_photo(&data, key.1),
                Ok(crate::art::Made::Letters(grid)) => { gate.paper.update(grid, fonts); }
                Err(why) => {
                    warn!("the lock screen has another wallpaper now: {why}");
                    gate.paper.update(crate::art::paper(&spare, key.1.0, key.1.1, 0), fonts);
                }
            }
            if matches!(gate.paper_is, PaperIs::Awaited) {
                gate.paper_is = PaperIs::Coming(Run::new(now, 300, &config.look));
            }
            state.queue_redraw();
        });
    }

    /// Clicks anywhere else close what is open.
    pub fn gate_aside(&mut self) {
        let door = self.front();
        if let Some(gate) = self.gate_at(door) {
            (gate.open, gate.sure) = (None, None);
        }
        self.queue_redraw();
    }

    /// Whose screen this is.
    fn myself(&self) -> Person {
        let (name, nickname) = (crate::pam::me().unwrap_or_default(), &self.config.nickname);
        Person { says: if nickname.is_empty() { real_name(&name) } else { nickname.clone() }, picture: picture_of(&name), name }
    }

    /// Makes the pictures of the people as big as they are shown. Without a lock it is only ours, for the next one.
    pub fn fetch_faces(&mut self) {
        if self.config.look.gate.face != Face::Picture {
            return;
        }
        let people = self.lock.gate.as_ref().map_or_else(|| vec![self.myself()], |g| g.people.clone());
        let all: Vec<(String, PathBuf)> = people.into_iter().filter_map(|p| Some((p.name, p.picture?))).collect();
        let real = (FACE as f32 * crate::canvas::zoom()).ceil() as i32;
        let (out, news) = channel::channel::<(String, Option<Vec<u8>>)>();
        let added = self.handle.insert_source(news, |event, _, state| {
            if let channel::Event::Msg((name, data)) = event {
                let mut canvas = Canvas::new(FACE, FACE);
                let face = data.filter(|d| d.len() == canvas.data().len()).map(|d| { canvas.fill(d); Rc::new(canvas) });
                let data = |face: &Option<Rc<Canvas>>| face.as_ref().map(|c| c.data().to_vec());
                if let Some(gate) = &mut state.lock.gate && gate.faces.get(&name).map(data) != Some(data(&face)) {
                    gate.faces.insert(name.clone(), face.clone());
                    gate.new_faces += 1;
                    state.queue_redraw();
                }
                state.lock.faces.insert(name, face);
            }
        });
        if added.is_err() || all.is_empty() {
            return;
        }
        std::thread::spawn(move || for (name, file) in all {
            if out.send((name, launch::smaller(&file, (real, real)))).is_err() {
                return;
            }
        });
    }
}

/// What somebody is called, out of the line about them in /etc/passwd.
pub fn real_name(name: &str) -> String {
    let all = std::fs::read_to_string("/etc/passwd").unwrap_or_default();
    all.lines().find_map(|line| line.strip_prefix(name)?.strip_prefix(':')).and_then(|rest| rest.split(':').nth(3)?.split(',').next())
        .map(str::trim).filter(|n| !n.is_empty()).unwrap_or(name).to_string()
}

/// The picture somebody has chosen for themselves.
pub fn picture_of(name: &str) -> Option<PathBuf> {
    let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
    [PathBuf::from("/var/lib/AccountsService/icons").join(name), home.join(".face"), home.join(".face.icon")].into_iter().find(|p| p.is_file())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words() {
        assert_eq!(Word::read("ask secret Password:"), Some(Word::Ask { secret: true, text: "Password".into() }));
        assert_eq!(Word::read("ask plain Code from your phone: "), Some(Word::Ask { secret: false, text: "Code from your phone".into() }));
        assert_eq!(Word::read("ask"), Some(Word::Ask { secret: true, text: String::new() }), "what isn't clear is kept secret");
        assert_eq!((Word::read("ok"), Word::read("no Authentication failure")), (Some(Word::Yes), Some(Word::No("Authentication failure".into()))));
        assert_eq!((Word::read("okay"), Word::read(""), Word::read("OK")), (None, None, None), "only the right word opens it");
    }

    #[test]
    fn stands_on_the_screen() {
        for (w, h) in [(1920, 1080), (640, 360), (320, 200)] {
            for place in [Place::At(0.0, 0.0), Place::At(100.0, 100.0), Place::Off, Place::At(50.0, 62.0)] {
                let at = stand(place, (300, 180), (w, h).into());
                assert!(at.x >= 0 && at.y >= 0 && at.x + 300 <= w && at.y + 180 <= h, "{place:?} on {w}x{h}: {at:?}");
            }
        }
    }
}
