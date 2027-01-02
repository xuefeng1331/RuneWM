//! The dock: the apps you always need and those that are open, along one side of the screen.

use std::{cell::RefCell, collections::HashMap, f32::consts::PI, rc::Rc, time::Duration};

use smithay::{
    backend::renderer::gles::GlesRenderer,
    reexports::calloop::{channel, timer::{TimeoutAction, Timer}},
    utils::{Logical, Point},
};

use crate::{
    apps::{App, installed},
    canvas::{Canvas, Picture, Px, px, zoom},
    config::{Align, Config, Effect, Look, named},
    control::TILES,
    drops::Act,
    frame,
    input::{Action, Hit},
    launch::{self, Used},
    menu::{Form, Item, Kind},
    motion::{Run, ease},
    render::{Elem, Pen, picture},
    state::Rune,
    text::{CH, CW, Fonts, Rgb, fit, text_cols},
    theme::{ink, mix},
    ui::BarPart,
    ways::Way,
};

named!(DockAt { Bottom = "bottom", Left = "left", Right = "right", Top = "top" });
named!(DockHide { Never = "never", Windows = "windows", Always = "always" });
named!(DockLook { Frame = "frame", Plain = "plain", Line = "line", Nothing = "nothing" });
named!(DockIcons { Letters = "letters", Pictures = "pictures", Runes = "runes", Signs = "signs" });
named!(DockMarks { Dots = "dots", Line = "line", Number = "number", Tile = "tile", Off = "off" });
named!(DockStart { Hop = "hop", Runes = "runes", Off = "off" });
named!(DockOpen { All = "all", Here = "here", Off = "off" });
named!(DockAgain { Next = "next", Hide = "hide", Nothing = "nothing" });

/// What the settings say about it.
#[derive(Clone, Debug, PartialEq)]
pub struct Set {
    pub on: bool,
    pub items: String,
    pub at: DockAt,
    pub align: Align,
    pub hide: DockHide,
    /// how it appears and disappears; as menus do if it isn't said
    pub comes: Option<Effect>,
    pub goes: Option<Effect>,
    /// how long the pointer may be away before it hides, in thousandths of a second
    pub hide_after: i32,
    pub open: DockOpen,
    pub icons: DockIcons,
    pub size: i32,
    /// percent, right under the pointer
    pub grow: i32,
    pub space: i32,
    pub gap: i32,
    pub look: DockLook,
    pub marks: DockMarks,
    pub names: bool,
    pub start: DockStart,
    pub again: DockAgain,
    pub counts: bool,
    /// a name, letters for it, and colours from the top down
    pub own: Vec<(String, String, Vec<Rgb>)>,
}

impl Default for Set {
    fn default() -> Self {
        Self {
            on: false, items: "menu, terminal, files, browser, open, trash".into(), at: DockAt::Bottom, align: Align::Middle, hide: DockHide::Never, comes: None, goes: None, hide_after: 300,
            open: DockOpen::All, icons: DockIcons::Letters, size: 48, grow: 140, space: 8, gap: 6, look: DockLook::Frame, marks: DockMarks::Dots,
            names: true, start: DockStart::Hop, again: DockAgain::Next, counts: true, own: Vec::new(),
        }
    }
}

impl Set {
    fn moves(&self, look: &Look, there: bool) -> Effect {
        let (open, close) = look.menus();
        look.calmed(if there { self.comes.unwrap_or(open) } else { self.goes.unwrap_or(close) })
    }

    fn upright(&self) -> bool {
        matches!(self.at, DockAt::Left | DockAt::Right)
    }

    /// Between the icons and the edge of the box they are in.
    fn pad(&self) -> i32 {
        match self.look { DockLook::Frame | DockLook::Plain => 8, DockLook::Line => 4, DockLook::Nothing => 0 }
    }
}

/// For the marks of what is open.
const MARK: i32 = 8;
/// A line between two groups needs this much.
const LINE: i32 = 10;
/// An app that hasn't shown a window by then won't.
const PATIENCE: Duration = Duration::from_secs(8);

/// An own icon, as in `Firefox ᚠ #ff8800`: a name, letters, and colours if there are any.
pub fn own_icon(line: &str) -> Result<(String, String, Vec<Rgb>), String> {
    let mut words: Vec<&str> = line.split_whitespace().collect();
    let first = words.iter().position(|w| crate::theme::parse(w).is_some()).unwrap_or(words.len());
    let colours: Option<Vec<Rgb>> = words.split_off(first).into_iter().map(crate::theme::parse).collect();
    match (words.pop(), colours) {
        (Some(letters), Some(colours)) if !words.is_empty() => Ok((words.join(" "), letters.into(), colours)),
        _ => Err("it needs a name, letters, and colors if you like, such as Firefox ᚠ #ff8800".into()),
    }
}

fn words(items: &str) -> Vec<&str> {
    items.split(',').map(str::trim).filter(|w| !w.is_empty()).collect()
}

/// The list with one of its words, or a new one, before another; at the end without one.
fn moved(items: &str, from: Option<usize>, word: &str, before: Option<usize>) -> String {
    let mut all: Vec<Option<&str>> = words(items).into_iter().map(Some).collect();
    if let Some(gone) = from.and_then(|i| all.get_mut(i)) {
        *gone = None;
    }
    all.insert(before.unwrap_or(all.len()).min(all.len()), Some(word));
    all.into_iter().flatten().collect::<Vec<_>>().join(", ")
}

/// The list without one of its words.
fn without(items: &str, which: usize) -> String {
    words(items).into_iter().enumerate().filter(|(i, _)| *i != which).map(|(_, w)| w).collect::<Vec<_>>().join(", ")
}

/// Which of all apps a window belongs to, by what it calls itself.
fn app_of(apps: &[Rc<App>], id: &str) -> Option<usize> {
    let id = id.to_lowercase();
    if id.is_empty() {
        return None;
    }
    let program = |a: &App| {
        // with something after it, it may be one of many things the same program can do
        let mut words = a.command.split_whitespace();
        words.next().filter(|_| words.next().is_none()).and_then(|p| p.rsplit('/').next()).map(str::to_lowercase)
    };
    let by = |same: &dyn Fn(&App) -> bool| apps.iter().position(|a| same(a));
    by(&|a| a.id.to_lowercase() == id)
        .or_else(|| by(&|a| a.class.to_lowercase() == id))
        .or_else(|| by(&|a| launch::is(a, &id)))
        .or_else(|| by(&|a| program(a).as_ref() == Some(&id)))
}

/// How the things in a row share it.
#[derive(Clone, Copy)]
struct Cell {
    long: i32,
    /// lines don't
    grows: bool,
    /// less than 1 while it comes or goes
    there: f32,
}

/// Where each of them begins, and how long it is, from where the first one rests. The things near the pointer are bigger, and
/// what is below it stays below it. `near`: the pointer, how much bigger, and how far that reaches.
fn row(cells: &[Cell], space: i32, near: Option<(f32, f32, f32)>) -> Vec<(f32, f32)> {
    let put = |grow: &dyn Fn(usize) -> f32| {
        let mut x = 0.0;
        cells.iter().enumerate().map(|(i, cell)| {
            x += if i > 0 { space as f32 * cell.there } else { 0.0 };
            let (from, long) = (x, cell.long as f32 * cell.there * grow(i));
            x += long;
            (from, long)
        }).collect::<Vec<_>>()
    };
    let rest = put(&|_| 1.0);
    let (Some((at, more, reach)), Some(last)) = (near, rest.last()) else { return rest };
    let at = at.clamp(0.0, last.0 + last.1);
    let grown = put(&|i| {
        let far = ((rest[i].0 + rest[i].1 / 2.0 - at).abs() / reach).min(1.0);
        if cells[i].grows { 1.0 + more * (far * PI / 2.0).cos().powi(2) } else { 1.0 }
    });
    // the place that was below the pointer
    let i = rest.iter().rposition(|(from, _)| *from <= at).unwrap_or(0);
    let into = at - rest[i].0;
    let now = grown[i].0 + if into <= rest[i].1 { into / rest[i].1.max(0.001) * grown[i].1 } else { grown[i].1 + into - rest[i].1 };
    grown.into_iter().map(|(from, long)| (from + at - now, long)).collect()
}

#[derive(Clone)]
enum What {
    App(Rc<App>),
    /// it has windows, and that is all anybody knows
    Stranger,
    /// one of the tiles of the control center
    Tile(Box<Item>),
    Menu,
    Desktop,
    Trash,
    Line,
}

/// Something that should be in the dock.
struct Want {
    key: String,
    name: String,
    what: What,
    /// which word of the setting it is
    word: Option<usize>,
    windows: Vec<u64>,
}

struct Thing {
    id: u64,
    want: Want,
    came: Run,
    going: Option<Run>,
    /// as it is painted, and the same for when it is bigger
    small: Picture,
    big: Picture,
    /// where it is now
    rect: Px,
    /// how far that is from its place, and how long it needs to get there
    away: ((f32, f32), Option<Run>),
    /// it was pulled out, and stays where the mouse left it
    out: bool,
}

impl Thing {
    fn there(&self, now: Duration) -> f32 {
        self.going.map_or(ease(self.came.at(now)), |run| 1.0 - ease(run.at(now)))
    }

    fn is_line(&self) -> bool {
        matches!(self.want.what, What::Line)
    }
}

/// Something that is being moved with the mouse, or only pressed so far.
struct Grip {
    id: u64,
    from: Point<i32, Logical>,
    moved: bool,
}

#[derive(Default)]
pub struct Dock {
    apps: Vec<Rc<App>>,
    /// which of them a window or a word of the setting is about, so nobody has to look for it in every picture
    found: RefCell<HashMap<String, Option<Rc<App>>>>,
    /// the list was asked for, with this terminal
    asked: Option<String>,
    /// windows whose app isn't in the list, so nobody looks again and again
    unknown: Vec<String>,
    icons: HashMap<String, Option<Vec<u8>>>,
    /// how many pixels those have on each side
    icons_are: i32,
    things: Vec<Thing>,
    next: u64,
    /// all of it, up to the edge of the screen; nothing if it isn't there
    zone: Option<Px>,
    /// where it is when it is there
    pub rest: Px,
    /// whether it is there, and since when
    out: (bool, Option<Run>),
    left: Option<Duration>,
    /// a shortcut wants to see it
    called: bool,
    /// whether the pointer is on it, since when, and where it was
    near: (bool, Option<Run>, f32),
    back: Picture,
    back_at: Px,
    label: Picture,
    label_at: Option<Px>,
    pub says: String,
    /// what is being started, since when, and how many windows it had
    starts: Vec<(String, Duration, usize)>,
    grip: Option<Grip>,
    /// the order of all of them, and which one is carried, as it was in the last picture
    order: (Vec<u64>, Option<u64>, bool),
}

/// How much of the screen it needs, from the edge.
fn thick(config: &Config) -> i32 {
    let set = &config.dock;
    set.gap + inside(set, &config.look, set.size) + 2 * rim(set, &config.look, set.upright())
}

fn rim(set: &Set, look: &Look, upright: bool) -> i32 {
    let (across, up) = frame::rim(look);
    if set.look != DockLook::Frame { 0 } else if upright { across } else { up }
}

fn needs(set: &Set, size: i32) -> i32 {
    size + MARK + set.pad() + set.pad() / 4
}

/// The box without its frame, from one long side to the other.
fn inside(set: &Set, look: &Look, size: i32) -> i32 {
    let high = needs(set, size);
    let letter = if set.upright() { CW } else { CH };
    // a frame of letters needs whole ones
    if rim(set, look, set.upright()) > 0 { (high + letter - 1) / letter * letter } else { high }
}

/// What is left of a room beside a dock that is always there; for the desktop also beside one that hides from windows.
pub fn beside(config: &Config, room: Px, desktop: bool) -> Px {
    let set = &config.dock;
    if !set.on || set.hide == DockHide::Always || set.hide == DockHide::Windows && !desktop {
        return room;
    }
    next_to(config, room)
}

/// The room on the other side of it, whether it is there or not.
pub fn next_to(config: &Config, room: Px) -> Px {
    let (set, taken) = (&config.dock, thick(config).min(room.size.w.min(room.size.h) / 2));
    let (x, y, w, h) = (room.loc.x, room.loc.y, room.size.w, room.size.h);
    match set.at {
        DockAt::Bottom => px(x, y, w, h - taken),
        DockAt::Top => px(x, y + taken, w, h - taken),
        DockAt::Left => px(x + taken, y, w - taken, h),
        DockAt::Right => px(x, y, w - taken, h),
    }
}

impl Dock {
    /// The apps there are, whenever somebody has made a list of them.
    pub fn learn(&mut self, apps: Vec<App>) {
        self.apps = apps.into_iter().map(Rc::new).collect();
        self.found.take();
    }

    /// The app behind something, looked for only once.
    fn app(&self, key: String, look: impl FnOnce(&[Rc<App>]) -> Option<Rc<App>>) -> Option<Rc<App>> {
        self.found.borrow_mut().entry(key).or_insert_with(|| look(&self.apps)).clone()
    }

    /// What is there: nothing, the dock itself, or something in it.
    pub fn at(&self, x: i32, y: i32) -> Option<Option<u64>> {
        self.zone.filter(|z| z.contains((x, y)))?;
        // the last ones are in front
        Some(self.things.iter().rev().find(|t| !t.is_line() && t.going.is_none() && t.rect.contains((x, y))).map(|t| t.id))
    }

    fn get(&self, id: u64) -> Option<&Thing> {
        self.things.iter().find(|t| t.id == id)
    }

    /// Where a menu of this thing hangs: as long as its icon, and as deep as the whole dock.
    pub fn place_of(&self, id: u64) -> Option<Px> {
        let (at, rest) = (self.get(id)?.rect, self.rest);
        let upright = rest.size.h > rest.size.w;
        Some(if upright { px(rest.loc.x, at.loc.y, rest.size.w, at.size.h) } else { px(at.loc.x, rest.loc.y, at.size.w, rest.size.h) })
    }

    /// Where this window is in the dock.
    pub fn of_window(&self, window: u64) -> Option<Px> {
        self.zone?;
        self.things.iter().find(|t| t.want.windows.contains(&window)).map(|t| t.rect)
    }

    pub fn held(&self) -> bool {
        self.grip.is_some()
    }

    pub fn carries(&self) -> bool {
        self.grip.as_ref().is_some_and(|g| g.moved)
    }

    /// The key that changes its mind.
    pub fn let_go(&mut self) {
        self.grip = None;
    }

    /// New ones come, old ones go, and all others stay what they are.
    fn take(&mut self, wants: Vec<Want>, now: Duration, look: &Look) {
        let first = self.things.is_empty();
        let mut old: Vec<Option<Thing>> = std::mem::take(&mut self.things).into_iter().map(Some).collect();
        for want in wants {
            let known = old.iter_mut().find(|t| t.as_ref().is_some_and(|t| t.want.key == want.key)).and_then(Option::take);
            let run = |t: f32| Run::new(now, 240, look).after(t);
            self.things.push(match known {
                Some(mut thing) => {
                    if thing.going.is_some() {
                        (thing.came, thing.going) = (run(1.0 - thing.there(now)), None);
                    }
                    Thing { want, ..thing }
                }
                None => {
                    self.next += 1;
                    let nowhere = px(0, 0, 0, 0);
                    Thing { id: self.next, want, came: run(if first { 0.0 } else { 1.0 }), going: None, small: Picture::default(), big: Picture::default(), rect: nowhere, away: ((0.0, 0.0), None), out: false }
                }
            });
        }
        for (i, thing) in old.into_iter().enumerate() {
            let Some(mut thing) = thing else { continue };
            let there = thing.there(now);
            let going = *thing.going.get_or_insert_with(|| Run::new(now, 240, look).after(there));
            if !going.over(now) {
                thing.want.windows.clear();
                self.things.insert(i.min(self.things.len()), thing);
            }
        }
    }

    pub fn draw(&self, pen: &mut Pen, set: &Set, out: &mut Vec<Elem>) {
        if self.zone.is_none() {
            return;
        }
        if let Some(at) = self.label_at {
            picture(pen.renderer, &self.label.buffer, at.loc, None, 1.0, out);
        }
        let effect = set.moves(pen.look, self.out.0);
        let Some(run) = self.out.1.filter(|run| !run.over(pen.now) && ![Effect::Slide, Effect::Off].contains(&effect)) else {
            return self.pieces(pen.renderer, (0, 0).into(), out);
        };
        // all of it in one picture, and that one comes or goes
        let area = self.things.iter().map(|t| t.rect).filter(|r| r.size.w > 0 && r.size.h > 0).fold(self.back_at, |all, r| all.merge(r));
        let mut all = Vec::new();
        self.pieces(pen.renderer, area.loc, &mut all);
        let Some(shot) = pen.fx.shoot(pen.renderer, area.size, all, None, None) else { return };
        let (w, h) = (pen.screen.w, pen.screen.h);
        let edge = match set.at { DockAt::Bottom => px(0, h + 1, w, 1), DockAt::Top => px(0, -2, w, 1), DockAt::Left => px(-2, 0, 1, h), DockAt::Right => px(w + 1, 0, 1, h) };
        let (course, t) = (pen.course(Way::Auto, area, Some(edge), Some(run)), run.at(pen.now));
        pen.appear_shot(effect, course, &shot, area, if self.out.0 { t } else { 1.0 - t }, out);
    }

    /// The icons and the box behind them, as seen from a place on the screen.
    fn pieces(&self, renderer: &mut GlesRenderer, from: Point<i32, Logical>, out: &mut Vec<Elem>) {
        let carried = self.grip.as_ref().filter(|g| g.moved).map(|g| g.id);
        let (hand, rest): (Vec<_>, Vec<_>) = self.things.iter().partition(|t| Some(t.id) == carried);
        for thing in hand.into_iter().chain(rest) {
            let (r, whole) = (thing.rect, thing.small.size());
            let sharp = if r.size.w > whole.0 || r.size.h > whole.1 { &thing.big } else { &thing.small };
            if r.size.w > 0 && r.size.h > 0 {
                picture(renderer, &sharp.buffer, r.loc - from, Some(r.size), if thing.going.is_some() { 0.6 } else { 1.0 }, out);
            }
        }
        if self.back_at.size.w > 0 {
            picture(renderer, &self.back.buffer, self.back_at.loc - from, None, 1.0, out);
        }
    }

    /// For the tests and for scripts.
    pub fn tell(&self) -> Vec<String> {
        let rect = |r: Px| format!("{} {} {} {}", r.loc.x, r.loc.y, r.size.w, r.size.h);
        let Some(zone) = self.zone else { return Vec::new() };
        let mut out = vec![format!("dock {}", rect(zone))];
        for t in self.things.iter().filter(|t| t.going.is_none()) {
            out.push(format!("dock-thing {} {} {}", rect(t.rect), t.want.windows.len(), if t.is_line() { "|" } else { &t.want.name }));
        }
        if self.label_at.is_some() {
            out.push(format!("dock-says {}", self.says));
        }
        out
    }
}

/// All there is to know to paint one of them.
struct Face<'a> {
    set: &'a Set,
    look: &'a Look,
    size: i32,
    icon: Option<&'a [u8]>,
    icon_is: i32,
    /// it is open, and has the keyboard
    front: bool,
    /// one of its windows wants the user
    calls: bool,
    count: usize,
    /// a rune instead of the icon, while it starts
    rune: Option<char>,
}

impl Face<'_> {
    fn paint(&self, want: &Want, real: f32, fonts: &mut Fonts) -> Canvas {
        let (set, look, size) = (self.set, self.look, self.size);
        let t = &look.theme;
        let upright = set.upright();
        let long = if matches!(want.what, What::Line) { LINE } else { size };
        let (w, h) = if upright { (size + MARK, long) } else { (long, size + MARK) };
        let mut c = Canvas::zoomed(w, h, real);
        // the marks are on the side of the edge
        let (x, y) = match set.at { DockAt::Left => (MARK, 0), DockAt::Top => (0, MARK), _ => (0, 0) };
        if long == LINE {
            let r = if upright { px(x + size / 5, LINE / 2 - 1, size * 3 / 5, 2) } else { px(LINE / 2 - 1, y + size / 5, 2, size * 3 / 5) };
            c.rect(r, t.line);
            return c;
        }
        let radius = if look.frame.written() { 0 } else { size / 5 };
        let middle = (x + size / 2, y + size / 2);
        let open = want.windows.len();
        if set.marks == DockMarks::Tile && open > 0 {
            c.round(px(x, y, size, size), radius, if self.front { mix(t.surface, t.accent, 0.3) } else { t.raised });
        }
        let small = if set.marks == DockMarks::Tile { size * 4 / 5 } else { size };
        let corner = (middle.0 - small / 2, middle.1 - small / 2);
        let sign = |c: &mut Canvas, fonts: &mut Fonts, sign: char, on: bool| c.icon(fonts, sign, middle, small * 2 / 3, if on { t.accent } else { t.dim });
        let own = set.own.iter().find(|(name, ..)| name.eq_ignore_ascii_case(&want.name) || matches!(&want.what, What::App(app) if launch::is(app, &name.to_lowercase())));
        match (&want.what, own) {
            _ if self.rune.is_some() => c.icon(fonts, self.rune.unwrap(), middle, small * 4 / 5, t.accent),
            (_, Some((_, letters, colours))) => {
                let hue = |along: f32| match colours.as_slice() { [] => t.accent, all => all[((along * all.len() as f32) as usize).min(all.len() - 1)] };
                if letters.chars().count() == 1 { c.icon(fonts, letters.chars().next().unwrap(), middle, small * 4 / 5, hue(0.0)) } else { c.drawing(fonts, letters, middle, small, hue) }
            }
            (What::Menu, _) => sign(&mut c, fonts, '\u{f003b}', true),
            (What::Desktop, _) => sign(&mut c, fonts, '\u{f072c}', true),
            (What::Trash, _) => sign(&mut c, fonts, '\u{f0a7a}', true),
            (What::Tile(item), _) => sign(&mut c, fonts, item.icon, item.form != Form::Tile(Some(false))),
            (What::App(app), _) if set.icons == DockIcons::Signs => {
                c.icon(fonts, launch::sign_of(&app.categories), middle, small * 4 / 5, launch::tile(&app.name, t).1);
            }
            _ => match self.icon.filter(|_| set.icons != DockIcons::Runes) {
                Some(data) if set.icons == DockIcons::Letters => {
                    // letters alone are mostly holes, and nobody can tell what it is
                    let back = [t.surface as u8, (t.surface >> 8) as u8, (t.surface >> 16) as u8];
                    let faded: Vec<u8> = data.as_chunks::<4>().0.iter().flat_map(|p| {
                        let part = |i: usize| (p[i] as u32 * 6 / 10 + back[i] as u32 * p[3] as u32 / 255 * 4 / 10) as u8;
                        [part(0), part(1), part(2), p[3]]
                    }).collect();
                    crate::notes::show(&mut c, fonts, (&faded, self.icon_is), corner, small, None, look);
                    crate::notes::show(&mut c, fonts, (data, self.icon_is), corner, small, Some(3), look);
                }
                Some(data) => crate::notes::show(&mut c, fonts, (data, self.icon_is), corner, small, None, look),
                None => launch::rune_tile(&mut c, &want.name, corner, small, if radius > 0 { small / 5 } else { 0 }, t, fonts),
            },
        }
        self.mark(&mut c, open);
        let mut badge = |n: usize, down: i32, back: Rgb, front: Rgb| {
            let text = if n > 9 { "9+".into() } else { n.to_string() };
            let wide = text_cols(&text) * 8 + 8;
            let r = px(x + size - wide, y + down, wide, 16);
            c.round(r, if radius > 0 { 8 } else { 0 }, back);
            c.letters(fonts, (r.loc.x + 4, r.loc.y), &text, front, true, (8, 16));
        };
        if self.count > 0 {
            badge(self.count, 0, t.alert, ink(t.alert));
        }
        if set.marks == DockMarks::Number && open > 0 {
            let (back, front) = if self.calls { (t.alert, ink(t.alert)) } else if self.front { (t.accent, ink(t.accent)) } else { (t.line, t.text) };
            badge(open, size - 16, back, front);
        }
        c
    }

    /// Shows how many windows there are.
    fn mark(&self, c: &mut Canvas, open: usize) {
        let (set, t, size) = (self.set, &self.look.theme, self.size);
        if open == 0 {
            return;
        }
        let hue = if self.calls { t.alert } else if self.front { t.accent } else { t.dim };
        // a rectangle in the strip for marks: from where along the icon, how far off it, how long and how thick
        let strip = |along: i32, off: i32, long: i32, thick: i32| match set.at {
            DockAt::Bottom => px(along, size + off, long, thick),
            DockAt::Top => px(along, MARK - off - thick, long, thick),
            DockAt::Right => px(size + off, along, thick, long),
            DockAt::Left => px(MARK - off - thick, along, thick, long),
        };
        match set.marks {
            DockMarks::Dots => {
                let many = open.min(4) as i32;
                for i in 0..many {
                    c.round(strip((size - many * 8 + 4) / 2 + i * 8, 3, 4, 4), 2, hue);
                }
            }
            DockMarks::Line => {
                let long = if self.front { size * 2 / 3 } else { size / 4 };
                c.rect(strip((size - long) / 2, 4, long, 3), hue);
            }
            // they are in a corner of the icon
            DockMarks::Number | DockMarks::Tile | DockMarks::Off => {}
        }
    }
}

/// How often this app has said something that nobody has seen.
fn said(past: &std::collections::VecDeque<crate::notes::Past>, want: &Want) -> usize {
    let What::App(app) = &want.what else { return 0 };
    past.iter().filter(|p| !p.app.is_empty() && launch::is(app, &p.app.to_lowercase())).count()
}

impl Rune {
    /// The desktop, for icons and widgets.
    pub fn desk_room(&self) -> Px {
        beside(&self.config, self.menu_room(), true)
    }

    /// Reads the list of apps, which takes a while.
    fn look_for_apps(&mut self) {
        self.dock.asked = Some(self.config.terminal.clone());
        let (out, news) = channel::channel::<Vec<App>>();
        let added = self.handle.insert_source(news, |event, _, state| {
            if let channel::Event::Msg(apps) = event {
                state.dock.learn(apps);
                state.queue_redraw();
            }
        });
        if added.is_ok() {
            let terminal = self.config.terminal.clone();
            std::thread::spawn(move || out.send(installed(&terminal)));
        }
    }

    /// What should be in the dock now.
    fn wants(&self) -> Vec<Want> {
        let (set, dock) = (&self.config.dock, &self.dock);
        let own = |apps: &[Rc<App>], name: &str| app_of(apps, name).map(|i| apps[i].clone());
        // the windows of each app; those that belong to another window aren't counted
        let mut open: Vec<(String, Option<Rc<App>>, Vec<u64>)> = Vec::new();
        let mut windows: Vec<_> = self.wm.wins.iter().filter(|w| w.pocket.is_none() && self.wm.parent_of(&w.window).is_none() && (set.open != DockOpen::Here || w.ws == self.wm.ws)).collect();
        windows.sort_by_key(|w| w.id);
        for win in windows {
            let id = win.app_id();
            let app = dock.app(format!("window {id}"), |apps| own(apps, &id));
            let key = app.as_ref().map_or_else(|| id.to_lowercase(), |a| a.id.clone());
            match open.iter_mut().find(|(k, ..)| *k == key) {
                Some((.., all)) => all.push(win.id),
                None => open.push((key, app, vec![win.id])),
            }
        }
        let mut out: Vec<Want> = Vec::new();
        let mut others = None;
        for (i, word) in words(&set.items).into_iter().enumerate() {
            let one = |name: &str, what| Some(Want { key: format!("own {word}"), name: name.into(), what, word: Some(i), windows: Vec::new() });
            let started_by = |command: &str| dock.app(format!("command {command}"), |apps| {
                let program = command.split_whitespace().next().unwrap_or(command).rsplit('/').next().unwrap_or(command).to_string();
                let unknown = || (!program.is_empty()).then(|| Rc::new(App { id: program.clone(), name: program.clone(), command: command.into(), ..App::default() }));
                own(apps, &program).or_else(unknown)
            });
            let app = match word {
                "open" => { others = Some(out.len()); continue }
                "|" => { out.push(Want { key: format!("line {i}"), name: "|".into(), what: What::Line, word: Some(i), windows: Vec::new() }); continue }
                "menu" => { out.extend(one("Apps", What::Menu)); continue }
                "desktop" => { out.extend(one("Desktop", What::Desktop)); continue }
                "trash" => { out.extend(one("Trash", What::Trash)); continue }
                "terminal" => started_by(&self.config.terminal),
                "files" => started_by(&self.config.files),
                "browser" => started_by(&self.config.browser),
                word => match self.knob(word) {
                    Some(item) => { out.extend(one(&item.label.clone(), What::Tile(Box::new(item)))); continue }
                    None => dock.app(format!("word {word}"), |apps| apps.iter().find(|a| launch::is(a, &word.to_lowercase())).cloned()),
                },
            };
            let Some(app) = app.filter(|a| !out.iter().any(|w| w.key == a.id)) else { continue };
            let windows = open.iter().position(|(key, ..)| key.eq_ignore_ascii_case(&app.id)).map_or(Vec::new(), |at| open.remove(at).2);
            out.push(Want { key: app.id.clone(), name: app.name.clone(), what: What::App(app), word: Some(i), windows });
        }
        if set.open != DockOpen::Off {
            let at = others.unwrap_or(out.len());
            let rest = open.into_iter().map(|(key, app, windows)| {
                let name = app.as_ref().map(|a| a.name.clone()).or_else(|| Some(self.wm.get(windows[0])?.app_id()).filter(|id| !id.is_empty()));
                Want { key, name: name.unwrap_or_else(|| "Window".into()), what: app.map_or(What::Stranger, What::App), word: None, windows }
            });
            out.splice(at..at, rest);
        }
        // a line with nothing on one of its sides divides nothing
        let is_line = |w: &Want| matches!(w.what, What::Line);
        out.dedup_by(|b, a| is_line(a) && is_line(b));
        while out.last().is_some_and(is_line) {
            out.pop();
        }
        if out.first().is_some_and(is_line) {
            out.remove(0);
        }
        out
    }

    /// Puts what is carried where the pointer is. Tells the word it would be in front of, or nothing if it is far away: then it is the last one.
    fn carry(&self, dock: &Dock, wants: &mut Vec<Want>, pointer: Point<i32, Logical>) -> Option<Option<usize>> {
        let grip = dock.grip.as_ref().filter(|g| g.moved)?;
        let key = &dock.get(grip.id)?.want.key;
        let one = wants.remove(wants.iter().position(|w| w.key == *key)?);
        let (set, rest) = (&self.config.dock, dock.rest);
        let far = 2 * set.size;
        let around = px(rest.loc.x - far, rest.loc.y - far, rest.size.w + 2 * far, rest.size.h + 2 * far);
        if !around.contains(pointer) {
            wants.push(one);
            return None;
        }
        // where all the others are without it
        let cells: Vec<Cell> = wants.iter().map(|w| Cell { long: if matches!(w.what, What::Line) { LINE } else { set.size }, grows: false, there: 1.0 }).collect();
        let places = row(&cells, set.space, None);
        let total = places.last().map_or(0.0, |(from, long)| from + long);
        let (from, long, at) = if set.upright() { (rest.loc.y, rest.size.h, pointer.y) } else { (rest.loc.x, rest.size.w, pointer.x) };
        let start = from as f32 + (long as f32 - total) / 2.0;
        let place = places.iter().filter(|(from, long)| start + from + long / 2.0 < at as f32).count();
        // those that are only open are where the word for them is
        let marker = || words(&set.items).iter().position(|w| *w == "open");
        let before = wants.get(place).and_then(|w| w.word.or_else(marker));
        wants.insert(place, one);
        Some(before)
    }

    /// Gets everything ready to be drawn. Returns whether something moves.
    pub fn ready_dock(&mut self, now: Duration) -> bool {
        // turned off, it still has to go
        if !self.config.dock.on && !(self.dock.out.0 || self.dock.out.1.is_some_and(|run| !run.over(now))) {
            if self.dock.asked.is_some() {
                self.dock = Dock::default();
            }
            return false;
        }
        if self.dock.asked.as_ref() != Some(&self.config.terminal) {
            self.look_for_apps();
        }
        let wants = self.wants();
        let mut dock = std::mem::take(&mut self.dock);
        let moving = self.lay_dock(&mut dock, wants, now);
        self.dock = dock;
        self.fetch_dock_icons();
        moving
    }

    fn lay_dock(&mut self, dock: &mut Dock, mut wants: Vec<Want>, now: Duration) -> bool {
        let (config, look) = (&self.config, &self.config.look);
        let set = &config.dock;
        let pointer = self.pointer.current_location().to_i32_floor::<i32>();
        let gone = dock.carries() && self.carry(dock, &mut wants, pointer).is_none();
        dock.take(wants, now, look);
        let room = self.menu_room();
        let upright = set.upright();
        let (room_from, room_long) = if upright { (room.loc.y, room.size.h) } else { (room.loc.x, room.size.w) };
        let rims = (rim(set, look, !upright), rim(set, look, upright));
        // everything has to fit, so many apps make all of them smaller
        let ends = 2 * (set.pad() + rims.0 + set.gap);
        let lines = dock.things.iter().filter(|t| t.is_line()).count() as i32;
        let icons = dock.things.len() as i32 - lines;
        let left = room_long - ends - lines * LINE - (icons + lines - 1).max(0) * set.space;
        let size = set.size.min(left / icons.max(1)).max(12);

        let carried = dock.grip.as_ref().filter(|g| g.moved).map(|g| g.id);
        for thing in &mut dock.things {
            thing.out = if Some(thing.id) == carried { gone } else { thing.out && thing.going.is_some() };
        }
        let cells: Vec<Cell> = dock.things.iter().map(|t| Cell { long: if t.is_line() { LINE } else { size }, grows: !t.is_line(), there: if t.out { 0.0 } else { t.there(now) } }).collect();
        let order = (dock.things.iter().map(|t| t.id).collect(), carried, gone);
        let anew = order != dock.order;
        dock.order = order;
        let rest = row(&cells, set.space, None);
        let total = rest.last().map_or(0.0, |(from, long)| from + long);
        let slack = room_long as f32 - total - ends as f32;
        let start = room_from as f32 + ends as f32 / 2.0 + match set.align { Align::Start => 0.0, Align::Middle => slack / 2.0, Align::End => slack };

        // bigger below the pointer
        let on = matches!(self.hover, Hit::Dock(_)) && !self.ui.busy() && carried.is_none();
        if on != dock.near.0 {
            let run = Run::new(now, 160, look);
            dock.near = (on, Some(dock.near.1.map_or(run, |old| run.after(old.at(now)))), dock.near.2);
        }
        if on {
            dock.near.2 = if upright { pointer.y } else { pointer.x } as f32 - start;
        }
        let near = dock.near.1.map_or(0.0, |run| if on { ease(run.at(now)) } else { 1.0 - ease(run.at(now)) });
        let more = (set.grow.max(100) - 100) as f32 / 100.0 * near;
        let shown = row(&cells, set.space, (more > 0.0).then_some((dock.near.2, more, 2.5 * (size + set.space) as f32)));

        // how much of it is out, if it hides
        let out = dock.out.1.map_or(1.0, |run| ease(run.at(now)));
        let out = if dock.out.0 { out } else { 1.0 - out };
        let deep = inside(set, look, size) + 2 * rims.1;
        // the other ways to come and go happen where it is
        let far = if set.moves(look, dock.out.0) == Effect::Slide { 1.0 - out } else { 0.0 };
        let hidden = ((deep + set.gap + MARK) as f32 * far).round() as i32;
        // from the edge of the room to the box, and to the icons
        let off = set.gap - hidden;
        let up = off + rims.1 + set.pad() / 4 + (inside(set, look, size) - needs(set, size)) / 2;
        let across = |from: i32, deep: i32| match set.at {
            DockAt::Bottom => room.loc.y + room.size.h - from - deep,
            DockAt::Right => room.loc.x + room.size.w - from - deep,
            DockAt::Top => room.loc.y + from,
            DockAt::Left => room.loc.x + from,
        };
        let turned = |along: i32, long: i32, from: i32, deep: i32| if upright { px(across(from, deep), along, deep, long) } else { px(along, across(from, deep), long, deep) };

        let mut moving = !dock.near.1.is_none_or(|run| run.over(now)) || !dock.out.1.is_none_or(|run| run.over(now));
        dock.starts.retain(|(key, since, had)| {
            let open = dock.things.iter().find(|t| t.want.key == *key).map_or(0, |t| t.want.windows.len());
            open <= *had && now.saturating_sub(*since) < PATIENCE
        });
        let focused = self.wm.front();
        let real = zoom() * set.grow.max(100) as f32 / 100.0;
        for (thing, (from, long)) in dock.things.iter_mut().zip(&shown) {
            moving |= !thing.came.over(now) || thing.going.is_some();
            let since = dock.starts.iter().find(|(key, ..)| *key == thing.want.key).map(|(_, since, _)| now.saturating_sub(*since).as_secs_f32());
            let since = since.filter(|_| look.animations && !look.calm && set.start != DockStart::Off);
            moving |= since.is_some();
            let hop = if set.start == DockStart::Hop { since.map_or(0.0, |s| (s * PI / 0.45).sin().abs() * size as f32 * 0.35) as i32 } else { 0 };
            let rune = since.filter(|_| set.start == DockStart::Runes).map(|s| {
                let all: Vec<char> = crate::text::runes().collect();
                all[((s * 11.0) as usize * 7 + thing.id as usize) % all.len()]
            });
            let grown = if thing.is_line() { 1.0 } else { long / size as f32 };
            let thick = ((size + MARK) as f32 * grown).round() as i32;
            let (a, b) = ((start + from).round() as i32, (start + from + long).round() as i32);
            let middle = |r: Px| (r.loc.x as f32 + r.size.w as f32 / 2.0, r.loc.y as f32 + r.size.h as f32 / 2.0);
            let around = |(x, y): (f32, f32), (w, h): (i32, i32)| px((x - w as f32 / 2.0).round() as i32, (y - h as f32 / 2.0).round() as i32, w, h);
            let place = turned(a, b - a, up + hop, thick);
            if carried == Some(thing.id) || thing.out {
                let at = if carried == Some(thing.id) { (pointer.x as f32, pointer.y as f32) } else { middle(thing.rect) };
                let there = thing.there(now);
                let part = |n: i32| (n as f32 * there).round() as i32;
                thing.rect = around(at, if upright { (part(size + MARK), part(size)) } else { (part(size), part(size + MARK)) });
            } else {
                // what has a new place moves there
                let (is, to) = (middle(thing.rect), middle(place));
                if anew && thing.rect.size.w > 0 && ((is.0 - to.0).abs() > 1.0 || (is.1 - to.1).abs() > 1.0) {
                    thing.away = ((is.0 - to.0, is.1 - to.1), Some(Run::new(now, 200, look)));
                }
                let left = thing.away.1.map_or(0.0, |run| 1.0 - ease(run.at(now)));
                moving |= left > 0.0;
                thing.rect = px(place.loc.x + (thing.away.0.0 * left).round() as i32, place.loc.y + (thing.away.0.1 * left).round() as i32, place.size.w, place.size.h);
            }
            let icon = match &thing.want.what { What::App(app) => dock.icons.get(&app.icon).and_then(Option::as_deref), _ => None };
            let tile = match &thing.want.what { What::Tile(item) => Some((item.icon, item.form == Form::Tile(Some(false)))), _ => None };
            let face = Face {
                set, look, size, icon, icon_is: dock.icons_are, rune,
                front: focused.is_some_and(|id| thing.want.windows.contains(&id)),
                calls: thing.want.windows.iter().any(|id| self.wm.get(*id).is_some_and(|w| w.calls.is_some())),
                count: if set.counts { said(&self.past, &thing.want) } else { 0 },
            };
            let key = (look.stamp, size, thing.want.windows.len(), (face.front, face.calls), face.count, rune, icon.map(<[u8]>::len), tile);
            thing.small.show(key, || face.paint(&thing.want, zoom(), &mut self.fonts));
            if grown > 1.0 {
                thing.big.show(key, || face.paint(&thing.want, real, &mut self.fonts));
            }
        }

        // the box around them, in whole letters if its frame is made of those
        let (first, last) = (shown.first().map_or(0.0, |s| s.0), shown.last().map_or(0.0, |(from, long)| from + long));
        let letter = if rims.0 > 0 { if upright { CH } else { CW } } else { 1 };
        let long = ((last - first).round() as i32 + 2 * set.pad() + letter - 1) / letter * letter + 2 * rims.0;
        let from = (start + (first + last) / 2.0).round() as i32 - long / 2;
        dock.back_at = turned(from, long, off, deep);
        dock.rest = turned((start + total / 2.0) as i32 - long / 2, long, set.gap, deep);
        let size_of_box = (dock.back_at.size.w, dock.back_at.size.h);
        dock.back.show((look.stamp, size_of_box), || {
            let (w, h) = size_of_box;
            match set.look {
                DockLook::Frame => {
                    let (x, y) = frame::rim(look);
                    frame::framed(frame::sheet(look, w - 2 * x, h - 2 * y), "", None, look, &mut self.fonts)
                }
                DockLook::Plain => {
                    let mut c = Canvas::new(w, h);
                    c.round(px(0, 0, w, h), if look.frame.written() { 0 } else { 14 }, look.theme.surface);
                    c
                }
                _ => {
                    let mut c = Canvas::new(w, h);
                    if set.look == DockLook::Line {
                        c.rect(match set.at { DockAt::Bottom => px(0, h - 2, w, 2), DockAt::Top => px(0, 0, w, 2), DockAt::Left => px(0, 0, 2, h), DockAt::Right => px(w - 2, 0, 2, h) }, look.theme.accent);
                    }
                    c
                }
            }
        });
        // up to the edge, so nobody has to aim
        dock.zone = (out > 0.0).then(|| {
            let deep = dock.things.iter().filter(|t| Some(t.id) != carried && !t.out).map(|t| if upright { t.rect.size.w } else { t.rect.size.h }).max().unwrap_or(0);
            turned(from, long, 0, (up + deep).max(off + if upright { size_of_box.0 } else { size_of_box.1 }).max(1))
        });
        self.name_thing(dock, room, carried, gone);
        moving
    }

    /// Writes the name of what is below the pointer beside it.
    fn name_thing(&mut self, dock: &mut Dock, room: Px, carried: Option<u64>, gone: bool) {
        let (look, set) = (&self.config.look, &self.config.dock);
        dock.label_at = None;
        let hot = match self.hover { _ if carried.is_some() => carried, Hit::Dock(id) if !self.ui.busy() => id, _ => None };
        let Some(thing) = hot.and_then(|id| dock.get(id)).filter(|_| set.names || carried.is_some()) else { return };
        let says = match thing.want.windows.len() {
            _ if gone && thing.want.word.is_some() => "Let go to take it out".into(),
            n @ 2.. => format!("{}, {n} windows", thing.want.name),
            _ => thing.want.name.clone(),
        };
        let r = thing.rect;
        dock.says = fit(&says, 60);
        let (w, h) = ((text_cols(&dock.says) + 2) * CW, CH + 10);
        let middle = (r.loc.x + (r.size.w - w) / 2, r.loc.y + (r.size.h - h) / 2);
        let (x, y) = match set.at {
            _ if carried.is_some() => (middle.0, r.loc.y - h - 8),
            // the icon may be taller than the box around it, or not
            DockAt::Bottom => (middle.0, r.loc.y.min(dock.back_at.loc.y) - h - 6),
            DockAt::Top => (middle.0, (r.loc.y + r.size.h).max(dock.back_at.loc.y + dock.back_at.size.h) + 6),
            DockAt::Left => ((r.loc.x + r.size.w).max(dock.back_at.loc.x + dock.back_at.size.w) + 6, middle.1),
            DockAt::Right => (r.loc.x.min(dock.back_at.loc.x) - w - 6, middle.1),
        };
        let within = |at: i32, own: i32, from: i32, long: i32| at.min(from + long - own - 4).max(from + 4);
        dock.label_at = Some(px(within(x, w, room.loc.x, room.size.w), within(y, h, room.loc.y, room.size.h), w, h));
        let says = &dock.says;
        dock.label.show((look.stamp, says), || crate::tips::note(says, look, &mut self.fonts));
    }

    /// Asks for the icons that aren't there yet.
    fn fetch_dock_icons(&mut self) {
        let set = &self.config.dock;
        if !matches!(set.icons, DockIcons::Letters | DockIcons::Pictures) {
            return;
        }
        let real = (set.size as f32 * zoom() * set.grow.max(100) as f32 / 100.0).ceil() as i32;
        if self.dock.icons_are != real {
            self.dock.icons.clear();
            self.dock.icons_are = real;
        }
        let mut names = Vec::new();
        for thing in &self.dock.things {
            if let What::App(app) = &thing.want.what && !app.icon.is_empty() && !self.dock.icons.contains_key(&app.icon) && !names.contains(&app.icon) {
                names.push(app.icon.clone());
            }
        }
        // somebody opened an app that wasn't there when the list was made
        let strange: Vec<String> = self.dock.things.iter().filter(|t| matches!(t.want.what, What::Stranger) && !self.dock.unknown.contains(&t.want.key)).map(|t| t.want.key.clone()).collect();
        if !strange.is_empty() && !self.dock.apps.is_empty() {
            self.dock.unknown.extend(strange);
            self.look_for_apps();
        }
        if names.is_empty() {
            return;
        }
        // nothing until it is there, and nobody asks twice
        self.dock.icons.extend(names.iter().map(|n| (n.clone(), None)));
        self.icons_for(names, real, move |state, name, data| {
            if state.dock.icons_are == real {
                state.dock.icons.insert(name, data.filter(|d| d.len() == (real * real * 4) as usize));
                state.queue_redraw();
            }
        });
    }

    /// Shows a dock that hides when it is needed, and takes it away again. Runs every loop.
    pub fn watch_dock(&mut self) {
        let set = &self.config.dock;
        if !(set.on || self.dock.out.0) || self.output.is_none() {
            return;
        }
        let at = self.pointer.current_location().to_i32_floor::<i32>();
        let (screen, rest) = (self.output_size(), self.dock.rest);
        let edge = match set.at { DockAt::Bottom => screen.h - 1 - at.y, DockAt::Top => at.y, DockAt::Left => at.x, DockAt::Right => screen.w - 1 - at.x };
        let beside = if set.upright() { (rest.loc.y..rest.loc.y + rest.size.h).contains(&at.y) } else { (rest.loc.x..rest.loc.x + rest.size.w).contains(&at.x) };
        let shown = self.dock.out.0;
        let on_it = if shown { self.dock.at(at.x, at.y).is_some() } else { edge < 1 && beside };
        let menu = self.ui.menu.as_ref().is_some_and(|m| matches!(m.kind, Kind::Drop(BarPart::Dock(_))));
        let free = match set.hide {
            DockHide::Never => true,
            DockHide::Always => false,
            DockHide::Windows => !self.wm.visible().iter().any(|w| w.fullscreen || w.area(screen).overlaps(rest)),
        };
        let there = set.on && (free || on_it || menu || self.dock.called || self.dock.held() || !self.dock.starts.is_empty());
        let (now, wait) = (self.time(), Duration::from_millis(set.hide_after.max(0) as u64));
        if there {
            self.dock.left = None;
        } else if shown && set.on && !wait.is_zero() {
            let since = *self.dock.left.get_or_insert_with(|| {
                let _ = self.handle.insert_source(Timer::from_duration(wait), |_, _, state| {
                    state.watch_dock();
                    TimeoutAction::Drop
                });
                now
            });
            if now < since + wait {
                return;
            }
        }
        if there != shown {
            let look = &self.config.look;
            let run = Run::new(now, match set.moves(look, there) { Effect::Off => 0, Effect::Slide => 220, _ => look.menu_time as u32 }, look);
            self.dock.out = (there, Some(self.dock.out.1.map_or(run, |old| run.after(old.at(now)))));
            self.queue_redraw();
        }
    }

    /// A press on the dock. The left button waits until it is let go: it may be moved.
    pub fn press_dock(&mut self, id: Option<u64>, (left, middle): (bool, bool)) {
        let Some(id) = id else {
            return if !left && !middle { self.act(Act::Page("Dock")) };
        };
        if left {
            let from = self.pointer.current_location().to_i32_floor();
            self.dock.grip = Some(Grip { id, from, moved: false });
        } else if middle {
            self.start_thing(id);
        } else {
            self.open_menu(Kind::Drop(BarPart::Dock(id)));
        }
    }

    pub fn pull_dock(&mut self, at: Point<i32, Logical>) {
        let Some(grip) = &mut self.dock.grip else { return };
        let far = (at.x - grip.from.x).abs().max((at.y - grip.from.y).abs());
        // what nobody can start can't be kept either
        let fixed = self.dock.things.iter().any(|t| t.id == grip.id && matches!(t.want.what, What::Stranger));
        grip.moved |= far > 8 && !fixed;
        self.queue_redraw();
    }

    /// The button is let go: a click, or something has a new place.
    pub fn drop_dock(&mut self) {
        let at = self.pointer.current_location().to_i32_floor::<i32>();
        let Some(grip) = &self.dock.grip else { return };
        let (id, was_moved) = (grip.id, grip.moved);
        let before = self.carry(&self.dock, &mut self.wants(), at);
        self.dock.grip = None;
        self.queue_redraw();
        let Some(thing) = self.dock.get(id) else { return };
        if !was_moved {
            if self.dock.at(at.x, at.y) == Some(Some(id)) {
                self.use_thing(id);
            }
            return;
        }
        let items = &self.config.dock.items;
        let new = match (before, thing.want.word) {
            (Some(before), Some(i)) => moved(items, Some(i), words(items)[i], before),
            (Some(before), None) => moved(items, None, &self.word_for(thing), before),
            (None, Some(i)) => without(items, i),
            (None, None) => return,
        };
        if new != *items {
            self.change("dock_items", &new);
        }
    }

    /// What an app is called in the settings, so that it is found again.
    fn word_for(&self, thing: &Thing) -> String {
        let What::App(app) = &thing.want.what else { return thing.want.name.clone() };
        let name = app.name.trim();
        let mean = |w: &str| ["open", "|", "menu", "desktop", "trash", "terminal", "files", "browser"].contains(&w) || TILES.contains(&w);
        let one = self.dock.apps.iter().filter(|a| launch::is(a, &name.to_lowercase())).count() == 1;
        if one && !name.contains([',', '#', '"', '$']) && !mean(name) { name.into() } else { app.id.clone() }
    }

    /// Keeps an app in the dock, or doesn't anymore.
    pub fn keep_thing(&mut self, id: u64) {
        let Some(thing) = self.dock.get(id) else { return };
        let items = &self.config.dock.items;
        let new = match thing.want.word {
            Some(i) => without(items, i),
            // it stays where it is: before those that are only open
            None => moved(items, None, &self.word_for(thing), words(items).iter().position(|w| *w == "open")),
        };
        self.change("dock_items", &new);
    }

    /// Opens another window of it.
    pub fn start_thing(&mut self, id: u64) {
        let Some(thing) = self.dock.get(id) else { return };
        let What::App(app) = &thing.want.what else { return self.use_thing(id) };
        let (app, key, had) = (app.clone(), thing.want.key.clone(), thing.want.windows.len());
        self.dock.starts.retain(|(k, ..)| *k != key);
        self.dock.starts.push((key, self.time(), had));
        Used::note(&app.id);
        self.spawn(&app.command);
        self.queue_redraw();
    }

    fn use_thing(&mut self, id: u64) {
        let Some(thing) = self.dock.get(id) else { return };
        match &thing.want.what {
            What::App(_) | What::Stranger => {
                let mine = thing.want.windows.clone();
                let front = self.wm.front().filter(|id| mine.contains(id));
                match (front, self.config.dock.again) {
                    _ if mine.is_empty() => self.start_thing(id),
                    (None, _) => {
                        // the one that was used last, but one that can be seen before a hidden one
                        let last = |hidden: bool| self.wm.by_last_use().find(|w| mine.contains(&w.id) && w.minimized == hidden).map(|w| w.id);
                        if let Some(window) = last(false).or_else(|| last(true)) {
                            self.show(window);
                        }
                    }
                    (Some(_), DockAgain::Nothing) => {}
                    (Some(now), DockAgain::Next) if mine.len() > 1 => self.next_of(&mine, now, 1),
                    _ => mine.into_iter().for_each(|w| self.minimize(w)),
                }
            }
            What::Tile(item) => if let crate::menu::Choice::Act(act) = item.choice.clone() { self.act(act) },
            What::Menu => self.open_menu(Kind::Apps),
            What::Desktop => self.run(Action::Desktop),
            What::Trash => self.spawn(&format!("{} trash:///", self.config.files)),
            What::Line => {}
        }
    }

    fn next_of(&mut self, all: &[u64], now: u64, by: i32) {
        let at = all.iter().position(|w| *w == now).unwrap_or(0) as i32;
        self.show(all[(at + by).rem_euclid(all.len() as i32) as usize]);
    }

    /// The wheel goes through the windows of an app.
    pub fn wheel_dock(&mut self, id: Option<u64>, by: i32) {
        let Some(mine) = id.and_then(|id| self.dock.get(id)).map(|t| t.want.windows.clone()).filter(|w| !w.is_empty()) else { return };
        match self.wm.front().filter(|id| mine.contains(id)) {
            Some(now) => self.next_of(&mine, now, by),
            None => self.show(mine[0]),
        }
    }

    /// The shortcuts: `dock` brings one that hides, and takes it away; `dock 2` is a click on the second thing in it.
    pub fn dock_key(&mut self, which: usize) {
        if !self.config.dock.on {
            return self.say("The dock is off", "Turn it on in the settings, on the page Dock.");
        }
        if which == 0 {
            self.dock.called = !self.dock.called && !self.dock.out.0;
            self.watch_dock();
        } else if let Some(id) = self.dock.things.iter().filter(|t| !t.is_line() && t.going.is_none()).nth(which - 1).map(|t| t.id) {
            self.use_thing(id);
        }
    }

    /// The menu of something in the dock.
    pub fn dock_items(&self, id: u64) -> (String, Vec<Item>) {
        let Some(thing) = self.dock.get(id) else { return Default::default() };
        let line = |icon, label: &str, note: &str, act| Item::act(Form::Line, icon, label, note, act);
        let mut out: Vec<Item> = thing.want.windows.iter().filter_map(|w| self.wm.get(*w)).map(|w| {
            let note = if w.minimized { "hidden".into() } else { ((w.ws + 1) % 10).to_string() };
            line('\u{f08c6}', &fit(&w.name(&self.config.look), 34), &note, Act::Win(w.id, Action::Show(w.id)))
        }).collect();
        let open = out.len();
        if let What::App(app) = &thing.want.what {
            out.push(line('\u{f03cc}', if open > 0 { "New window" } else { "Open" }, "", Act::Start(id)));
            out.extend(app.more.iter().take(8).map(|(name, command)| line(' ', &fit(name, 34), "", Act::Run(command.clone()))));
            out.push(Item::act(Form::Switch(thing.want.word.is_some()), '\u{f0403}', "Keep in the dock", "", Act::Keep(id)));
        } else if thing.want.word.is_some() {
            out.push(line('\u{f0403}', "Take out of the dock", "", Act::Keep(id)));
        }
        if open > 0 {
            out.push(line('\u{f0156}', &if open == 1 { "Close".into() } else { format!("Close all {open} windows") }, "", Act::CloseAll(id)));
        }
        out.push(line('\u{f0493}', "Dock settings", "", Act::Page("Dock")));
        (thing.want.name.clone(), out)
    }

    pub fn close_things(&mut self, id: u64) {
        let all = self.dock.get(id).map_or(Vec::new(), |t| t.want.windows.clone());
        all.into_iter().for_each(|w| self.close(w));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_move() {
        let all = "menu, kitty, Visual Studio Code, open, trash";
        assert_eq!(moved(all, Some(1), "kitty", Some(3)), "menu, Visual Studio Code, kitty, open, trash");
        assert_eq!(moved(all, Some(2), "Visual Studio Code", Some(0)), "Visual Studio Code, menu, kitty, open, trash");
        // before itself, and before the one after it: nothing happens
        assert_eq!(moved(all, Some(1), "kitty", Some(1)), all);
        assert_eq!(moved(all, Some(1), "kitty", Some(2)), all);
        assert_eq!(moved(all, None, "Firefox", None), format!("{all}, Firefox"));
        assert_eq!(moved("", None, "Firefox", Some(4)), "Firefox");
        assert_eq!(without(" menu ,, kitty", 0), "kitty");
    }

    #[test]
    fn icons_of_your_own() {
        assert_eq!(own_icon("Visual Studio Code <> #ff8800 #ffffff"), Ok(("Visual Studio Code".into(), "<>".into(), vec![0xff8800, 0xffffff])));
        assert_eq!(own_icon("kitty >_"), Ok(("kitty".into(), ">_".into(), vec![])));
        for bad in ["", "kitty", "kitty #ff0000", "kitty >_ #ff0000 what"] {
            assert!(own_icon(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn whose_window() {
        let app = |id: &str, name: &str, command: &str, class: &str| Rc::new(App { id: id.into(), name: name.into(), command: command.into(), class: class.into(), ..App::default() });
        let all = [
            app("game", "A Game", "steam steam://rungameid/1", ""), app("steam", "Steam", "/usr/bin/steam", ""), app("org.kde.dolphin", "Dolphin", "dolphin", ""),
            app("code-oss", "Code", "/usr/bin/code --new", "code-url"), app("mine", "Mine", "/opt/thing", ""),
        ];
        let of = |id| app_of(&all, id).map(|i| all[i].name.as_str());
        assert_eq!((of("steam"), of("Steam"), of("org.kde.dolphin"), of("dolphin")), (Some("Steam"), Some("Steam"), Some("Dolphin"), Some("Dolphin")));
        assert_eq!((of("Code-URL"), of("thing"), of("nobody"), of("")), (Some("Code"), Some("Mine"), None, None));
    }

    /// Whatever is below the pointer stays below it when things grow, and nothing covers anything else.
    #[test]
    fn growing() {
        let cells: Vec<Cell> = (0..9).map(|i| Cell { long: if i == 4 { LINE } else { 48 }, grows: i != 4, there: 1.0 }).collect();
        let rest = row(&cells, 8, None);
        assert_eq!(rest.last(), Some(&(8.0 * 48.0 - 48.0 + 10.0 + 64.0, 48.0)));
        for at in 0..458 {
            let at = at as f32;
            for more in [0.1, 0.5, 2.0] {
                let now = row(&cells, 8, Some((at, more, 140.0)));
                assert!(now.windows(2).all(|w| w[0].0 + w[0].1 <= w[1].0 + 0.01), "{at}: {now:?}");
                let under = |row: &[(f32, f32)]| row.iter().position(|(from, long)| (from - 0.01..=from + long + 0.01).contains(&at));
                assert_eq!(under(&rest), under(&now), "{at} {more}");
            }
        }
        // far away, and nothing at all
        assert_eq!(row(&cells, 8, Some((-900.0, 1.0, 140.0)))[0].0, 0.0);
        assert!(row(&[], 8, Some((5.0, 1.0, 140.0))).is_empty());
    }
}
