//! The bar: its place, its parts, and how they are drawn along any side of the screen.

use std::{rc::Rc, time::Duration};

use smithay::reexports::calloop::timer::{TimeoutAction, Timer};

use crate::{
    canvas::{Canvas, Px, px},
    config::{Align, Bar, BarStyle, CpuShows, Empty, GraphStyle, ImeShows, Look, Marker, Module, RamShows, Shows, TitleShows},
    motion::{Run, lerp},
    shell::{WORKSPACES, Wm},
    state::Rune,
    stats::clock,
    text::{CH, CW, Fonts, Rgb, char_cols, fit, text_cols},
    theme::{Theme, ink, light, mix},
    ui::Ui,
};

/// Things in the bar that do something.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum BarPart {
    Apps,
    Workspace(usize),
    Window(u64),
    /// one of the icons programs put there
    Tray(u32),
    Clock,
    /// how busy the computer is
    System,
    Media,
    Volume,
    Mic,
    Network,
    Bluetooth,
    Brightness,
    Notifications,
    WindowMode,
    Tiling,
    Overview,
    Ime,
    /// tiles, sliders and more in one menu
    Control,
    Settings,
    Power,
    Sharing,
    /// leaves the key mode
    Mode,
    Language,
    /// one of the user's own
    Own(usize),
    /// these have a menu, too, but are on the desktop
    Desktop,
    Icon,
    /// something in the dock
    Dock(u64),
    /// the title of a window
    Title(u64),
    Widget(crate::widgets::Which),
}

/// What the parts show that isn't a number.
#[derive(Default)]
pub struct Signs {
    /// the input method that is on
    pub ime: String,
    /// with what they are called
    pub tray: Vec<(u32, Rc<Canvas>, String)>,
    /// the one of them that is the input method's
    pub ime_icon: Option<u32>,
    /// an icon and the name of the network; nothing on a computer without any
    pub net: Option<(char, String)>,
    /// whether it is on, and what is connected
    pub blue: Option<(bool, String)>,
    /// whether it plays, what and by whom, and only what
    pub media: Option<(bool, String, String)>,
    /// notifications nobody has seen
    pub missed: usize,
    pub quiet: bool,
    /// free windows, and not tiles
    pub free: bool,
    /// how tiles share the screen, in letters and in words
    pub tiling: (&'static str, &'static str),
}

pub fn on_side(look: &Look) -> bool {
    matches!(look.bar, Bar::Left | Bar::Right)
}

/// The colours of the bar, which may be others than those of the theme.
pub fn dress(look: &Look, along: f32) -> Theme {
    let (mut t, set) = (look.theme, &look.bars);
    if !set.colors.is_empty() {
        t.surface = set.colors.at(along);
        // colours of the theme that can't be seen on it
        let on = |c: Rgb| if (light(c) - light(t.surface)).abs() < 0.3 { ink(t.surface) } else { c };
        (t.text, t.accent, t.accent2) = (on(t.text), on(t.accent), on(t.accent2));
    }
    if !set.text.is_empty() {
        t.text = set.text.at(along);
    }
    if !set.icons.is_empty() {
        (t.accent, t.accent2) = (set.icons.at(along), set.icons.at(along));
    }
    if !set.colors.is_empty() || !set.text.is_empty() {
        (t.raised, t.dim, t.line) = (mix(t.surface, t.text, 0.14), mix(t.surface, t.text, 0.55), mix(t.surface, t.text, 0.25));
    }
    t
}

/// The strip of the screen the bar has to itself.
pub fn bar_strip(look: &Look, screen: (i32, i32)) -> Px {
    let thick = match (look.bar, look.bar_style) {
        (Bar::Off, _) => return px(0, 0, 0, 0),
        (Bar::Left | Bar::Right, _) => look.bar_width,
        (_, BarStyle::Slim) => CH,
        _ => look.bar_height,
    };
    let out = look.bar_margin;
    let (w, h) = (screen.0 - 2 * out, screen.1 - 2 * out);
    let long = |all: i32| {
        let own = all * look.bars.length.clamp(10, 100) / 100;
        (out + match look.bars.align { Align::Start => 0, Align::Middle => (all - own) / 2, Align::End => all - own }, own)
    };
    let ((x, w), (y, h)) = (long(w), long(h));
    match look.bar {
        Bar::Left => px(out, y, thick, h),
        Bar::Right => px(screen.0 - thick - out, y, thick, h),
        Bar::Bottom => px(x, screen.1 - thick - out, w, thick),
        _ => px(x, out, w, thick),
    }
}

/// The screen for windows. A bar that hides leaves all of it.
pub fn beside_bar(look: &Look, screen: (i32, i32)) -> Px {
    if look.bar_hide { px(0, 0, screen.0, screen.1) } else { free_of_bar(look, screen) }
}

/// The screen without the bar.
pub fn free_of_bar(look: &Look, (w, h): (i32, i32)) -> Px {
    let strip = bar_strip(look, (w, h));
    let taken = if on_side(look) { strip.size.w } else { strip.size.h } + look.bar_margin;
    match look.bar {
        Bar::Off => px(0, 0, w, h),
        Bar::Top => px(0, taken, w, h - taken),
        Bar::Bottom => px(0, 0, w, h - taken),
        Bar::Left => px(taken, 0, w - taken, h),
        Bar::Right => px(0, 0, w - taken, h),
    }
}

#[derive(Clone)]
enum Bit {
    Text(String, Rgb, bool),
    Icon(char, Rgb),
    Space(i32),
    /// percent, the newest last
    Graph(Vec<u8>),
    Workspaces,
    /// something to click on by itself; `true` for the one that is on
    Button(BarPart, String, Rgb, bool),
    Picture(BarPart, Rc<Canvas>),
    Line,
}

/// The user's own words around what a part says. Some say it in several pieces, such as down and up.
fn around(bits: &mut Vec<Bit>, pattern: &str) {
    let is_text = |b: &Bit| matches!(b, Bit::Text(..));
    let (Some(first), Some(last)) = (bits.iter().position(is_text), bits.iter().rposition(is_text)) else { return };
    let mut change = |i: usize, new: &dyn Fn(&str) -> String| if let Bit::Text(text, ..) = &mut bits[i] { *text = new(text) };
    match (pattern.find("{}"), pattern.rfind("{}")) {
        (Some(from), Some(to)) if first < last => {
            change(first, &|text| pattern[..from].to_string() + text);
            change(last, &|text| text.to_string() + &pattern[to + 2..]);
        }
        (Some(_), _) => change(first, &|text| pattern.replace("{}", text)),
        _ => {
            change(first, &|_| pattern.into());
            bits.drain(first + 1..=last);
        }
    }
}

/// A part, what is in it, and what a click on it is for.
type Part = (Module, Vec<Bit>, Option<BarPart>);

const SLOT: i32 = 26;
const BARS: i32 = 5;
/// the longest a name in the bar gets, in letters
const NAME: usize = 24;

/// Sizes along the bar.
struct Ruler {
    side: bool,
    /// how much room there is across it, in letters
    cols: i32,
    slots: i32,
    /// how big a workspace, an icon and one of a program are
    slot: i32,
    icon: i32,
    tray: i32,
    /// how wide a step of the graph is
    step: i32,
    /// before and after what is in a part
    pad: i32,
    tight: i32,
    /// small parts are in one box, but not those with a color of their own behind them
    join: bool,
    alone: Vec<Module>,
}

impl Ruler {
    fn lines(&self, text: &str) -> Vec<String> {
        let text = text.trim();
        if text_cols(text) <= self.cols {
            return vec![text.into()];
        }
        // a time that is too wide goes below each other, too
        let words = text.split_whitespace().flat_map(|word| word.split(if text_cols(word) > self.cols { ':' } else { ' ' }));
        words.map(|word| fit(word, self.cols)).collect()
    }

    fn bit(&self, bit: &Bit) -> i32 {
        match bit {
            Bit::Text(s, ..) if self.side => self.lines(s).len() as i32 * CH,
            Bit::Text(s, ..) => text_cols(s) * CW,
            Bit::Icon(..) => self.icon,
            Bit::Space(n) => if self.side { n / 2 } else { *n },
            Bit::Graph(_) if self.side => CH,
            Bit::Graph(all) => all.len() as i32 * self.step,
            Bit::Workspaces => self.slots * self.slot,
            Bit::Button(_, s, ..) if !self.side => text_cols(s) * CW + 16,
            Bit::Button(..) => SLOT,
            Bit::Picture(..) => self.tray + 8,
            Bit::Line => 1,
        }
    }

    fn pad(&self, module: Module) -> i32 {
        match module {
            Module::Workspaces | Module::Windows | Module::Tray => self.tight,
            Module::Line => 2,
            _ => self.pad,
        }
    }

    fn part(&self, (module, bits, _): &Part) -> i32 {
        bits.iter().map(|b| self.bit(b)).sum::<i32>() + 2 * self.pad(*module)
    }

    /// Whether a part is in the same box as the one before it. It says what they are and not how wide, or boxes would come and go.
    fn joins(&self, parts: &[Part], i: usize) -> bool {
        use Module as M;
        let small = |p: &Part| {
            let sign = matches!(p.0, M::Apps | M::Tray | M::Ime | M::Language | M::Notifications | M::Control | M::Settings | M::Power | M::Overview | M::Tiling | M::WindowMode);
            (sign || matches!(p.1[..], [Bit::Icon(..)])) && !self.alone.contains(&p.0)
        };
        self.join && i > 0 && parts.get(i).is_some_and(small) && small(&parts[i - 1])
    }

    /// The room before and after what is in a part.
    fn sides(&self, parts: &[Part], i: usize) -> (i32, i32) {
        let pad = self.pad(parts[i].0);
        let side = |joined: bool| if joined { pad / 2 } else { pad };
        (side(self.joins(parts, i)), side(self.joins(parts, i + 1)))
    }

    fn all(&self, parts: &[Part], apart: i32) -> i32 {
        (0..parts.len()).map(|i| {
            let (before, after) = self.sides(parts, i);
            self.part(&parts[i]) - 2 * self.pad(parts[i].0) + before + after + if i > 0 && !self.joins(parts, i) { apart } else { 0 }
        }).sum()
    }
}

/// The first letters of a name, for a narrow bar.
fn short(name: &str, cols: i32) -> String {
    let mut used = 0;
    name.chars().filter(|c| c.is_alphanumeric()).take_while(|c| { used += char_cols(*c); used <= cols }).collect()
}

impl Ui {
    pub fn bar_part(&self, at: (i32, i32)) -> Option<BarPart> {
        // the small ones are inside of a big one, and come after it
        self.parts.iter().rfind(|(r, _)| r.contains(at)).map(|(_, part)| *part)
    }

    /// Where a part is. Processor and memory open the same menu, so the one at the pointer counts first.
    pub fn place_of(&self, part: BarPart, at: (i32, i32)) -> Option<Px> {
        let all = || self.parts.iter().filter(|(_, p)| *p == part).map(|(r, _)| *r);
        all().find(|r| r.contains(at)).or_else(|| all().next())
    }

    /// What the user's own parts say now.
    pub fn set_says(&mut self, says: Vec<String>) {
        if says.len() != self.wide.len() {
            self.wide = vec![0; says.len()];
        }
        for (wide, text) in self.wide.iter_mut().zip(&says) {
            let now = text_cols(&fit(text, 40));
            // something else altogether, not only a digit less
            *wide = if now + 3 < *wide { now } else { now.max(*wide) };
        }
        self.says = says;
    }

    /// The workspaces the bar shows: the first few, and all up to the last one in use. Or only those in use.
    fn slots(wm: &Wm, look: &Look, all: bool) -> Vec<usize> {
        let few = look.bar_workspaces as usize;
        let used = |ws: &usize| *ws == wm.ws || wm.occupied(*ws);
        match look.bars.empty {
            _ if all => (0..WORKSPACES).collect(),
            Empty::Hidden => (0..WORKSPACES).filter(used).collect(),
            _ => (0..(0..WORKSPACES).rev().find(used).map_or(few, |ws| (ws + 1).max(few))).collect(),
        }
    }

    /// A part as the user wants it.
    fn part(&self, module: Module, wm: &Wm, look: &Look, slots: usize) -> Option<Part> {
        let (set, own) = (&look.bars, look.part_look(module));
        let mut t = dress(look, 0.5);
        if let Some(own) = own {
            t.accent = own.colours.first().copied().unwrap_or(t.accent);
            t.text = own.colours.get(1).copied().unwrap_or(t.text);
        }
        let (module, mut bits, part) = self.plain_part(module, wm, look, &t, slots)?;
        // an icon can become a text as well, so these come first
        if let Some(pattern) = own.and_then(|o| o.text.as_ref()) {
            around(&mut bits, pattern);
        }
        if let (Some(icon), Some(at)) = (own.and_then(|o| o.icon.as_ref()), bits.iter().position(|b| matches!(b, Bit::Icon(..)))) {
            let Bit::Icon(_, colour) = bits[at] else { unreachable!() };
            match icon.chars().count() {
                // without an icon there is still something to click on
                0 if bits.len() > 1 => bits.drain(at..=at + matches!(bits.get(at + 1), Some(Bit::Space(_))) as usize).for_each(drop),
                0 => {}
                1 => bits[at] = Bit::Icon(icon.chars().next().unwrap(), colour),
                _ => bits[at] = Bit::Text(icon.clone(), colour, true),
            }
        }
        // these mean nothing without the other half
        let whole = matches!(module, Module::Sharing | Module::Mode | Module::Traffic | Module::Notifications);
        if let ([Bit::Icon(..), Bit::Space(_), ..], false) = (&bits[..], whole) {
            match set.shows {
                Shows::Icons => bits.truncate(1),
                Shows::Text => bits.drain(..2).for_each(drop),
                Shows::Both => {}
            }
        }
        if set.bold {
            bits.iter_mut().for_each(|b| if let Bit::Text(_, _, bold) = b { *bold = true });
        }
        Some((module, bits, part))
    }

    fn plain_part(&self, module: Module, wm: &Wm, look: &Look, t: &Theme, slots: usize) -> Option<Part> {
        use Bit::*;
        let (s, set) = (&self.stats, &look.bars);
        let side = on_side(look);
        // an icon, and what there is to say about it
        let sign = |icon, text: String, on: bool| {
            let mut bits = vec![Icon(icon, if on { t.accent } else { t.dim })];
            if !text.is_empty() {
                bits.extend([Space(8), Text(text, if on { t.text } else { t.dim }, false)]);
            }
            bits
        };
        let name = |text: &str| if side { String::new() } else { fit(text, NAME as i32) };
        let level = |(percent, muted): (u32, bool)| if muted { "mute".into() } else { format!("{percent:>3}%") };
        let format = |text: &str| std::ffi::CString::new(text).ok().map(|f| clock(&f));
        let (bits, part) = match module {
            Module::Apps => {
                let mut letters = set.apps_icon.chars();
                let bit = match (letters.next(), letters.next()) { (Some(one), None) => Icon(one, t.accent), _ => Text(set.apps_icon.clone(), t.accent, true) };
                (vec![bit], Some(BarPart::Apps))
            }
            Module::Workspaces if slots > 0 => (vec![Workspaces], None),
            Module::Workspaces => return None,
            // these are cut to size later, when it is known how much room there is
            Module::Title if side => return None,
            Module::Title if self.typing_in_settings() => (vec![Text("Settings".into(), t.text, false)], None),
            Module::Title => {
                let win = wm.front().and_then(|id| wm.get(id))?;
                let (title, app) = (win.name(look), win.app_id());
                // org.kde.dolphin is dolphin
                let app = app.rsplit('.').next().unwrap_or("").to_string();
                let text = match set.title { TitleShows::App if !app.is_empty() => app, TitleShows::Both if !app.is_empty() && app != title => format!("{app}  {title}"), _ => title };
                (vec![Text(fit(&text, set.title_length), t.text, false)], None)
            }
            Module::Windows => {
                let mut here: Vec<_> = wm.wins.iter().filter(|w| w.ws == wm.ws && w.listed()).collect();
                here.sort_by_key(|w| w.id);
                let on = wm.front();
                (here.iter().map(|w| Button(BarPart::Window(w.id), w.name(look), if w.calls.is_some() { t.alert } else if w.minimized { t.dim } else { t.text }, on == Some(w.id))).collect(), None)
            }
            Module::Tray => {
                // the input method has a part of its own, and two buttons for one thing are one too many
                let twice = !self.signs.ime.is_empty() && look.modules.iter().flatten().any(|m| *m == Module::Ime);
                let own = self.signs.ime_icon.filter(|_| twice);
                (self.signs.tray.iter().filter(|(id, ..)| Some(*id) != own).map(|(id, icon, _)| Picture(BarPart::Tray(*id), icon.clone())).collect(), None)
            }
            Module::Clock if side => (format(&look.clock_side)?.split_whitespace().map(|w| Text(w.into(), t.text, true)).collect(), Some(BarPart::Clock)),
            Module::Clock => (vec![Text(format(&look.clock)?, t.text, true)], Some(BarPart::Clock)),
            Module::Cpu => {
                let now = s.cpu.back().copied().unwrap_or(0);
                let mut bits = vec![Icon('\u{f0ee0}', t.accent)];
                if set.cpu != CpuShows::Number {
                    bits.extend([Space(8), Graph(s.cpu.iter().skip(s.cpu.len().saturating_sub(set.graph_length as usize)).copied().collect())]);
                }
                if set.cpu != CpuShows::Graph {
                    bits.extend([Space(8), Text(format!("{now:>3}%"), t.text, false)]);
                }
                (bits, Some(BarPart::System))
            }
            Module::Ram => (sign('\u{efc5}', match set.ram {
                RamShows::Used => s.ram_text(),
                RamShows::Total if side => s.ram_text(),
                RamShows::Total => format!("{}/{:.0}G", s.ram_text().trim_end_matches('G'), s.ram_total),
                RamShows::Percent => format!("{:>3.0}%", 100.0 * s.ram_gib / s.ram_total.max(0.1)),
                RamShows::Free => format!("{:>4.1}G", (s.ram_total - s.ram_gib).max(0.0)),
            }, true), Some(BarPart::System)),
            Module::Temp => (sign('\u{f050f}', format!("{:>3}°", s.temp?), true), Some(BarPart::System)),
            Module::Disk => (sign('\u{f02ca}', format!("{:>3}%", s.disk.as_ref()?.percent()), true), Some(BarPart::System)),
            Module::Traffic => {
                let (down, up) = s.traffic;
                (vec![Icon('\u{f0045}', t.accent), Text(rate(down), t.text, false), Space(8), Icon('\u{f005d}', t.accent), Text(rate(up), t.text, false)], Some(BarPart::System))
            }
            Module::Volume => {
                let (now, muted) = s.volume()?;
                let icon = match now { _ if muted => '\u{f075f}', 0..34 => '\u{f057f}', 34..67 => '\u{f0580}', _ => '\u{f057e}' };
                (sign(icon, level((now, muted)), !muted), Some(BarPart::Volume))
            }
            Module::Mic => {
                let (now, muted) = s.mic()?;
                (sign(if muted { '\u{f036d}' } else { '\u{f036c}' }, level((now, muted)), !muted), Some(BarPart::Mic))
            }
            Module::Network => {
                let (icon, text) = self.signs.net.as_ref()?;
                (sign(*icon, name(text), !text.is_empty()), Some(BarPart::Network))
            }
            Module::Bluetooth => {
                let (on, with) = self.signs.blue.as_ref()?;
                let icon = match (on, with.is_empty()) { (false, _) => '\u{f00b2}', (_, true) => '\u{f00af}', _ => '\u{f00b1}' };
                (sign(icon, name(with), *on), Some(BarPart::Bluetooth))
            }
            Module::Media => {
                let (plays, what, title) = self.signs.media.as_ref()?;
                // the title of the window says it already, as with films in a browser
                let twice = !title.is_empty() && set.title != TitleShows::App && look.modules.iter().flatten().any(|m| *m == Module::Title)
                    && wm.front().and_then(|id| wm.get(id)).is_some_and(|w| w.title().contains(title.as_str()));
                (sign(if *plays { '\u{f075a}' } else { '\u{f03e4}' }, if twice { String::new() } else { name(what) }, *plays), Some(BarPart::Media))
            }
            Module::Brightness => (sign('\u{f00df}', format!("{:>3}%", s.light?), true), Some(BarPart::Brightness)),
            Module::Notifications => {
                let (n, quiet) = (self.signs.missed, self.signs.quiet);
                let icon = match n { _ if quiet => '\u{f009b}', 0 => '\u{f009a}', _ => '\u{f009e}' };
                (sign(icon, if n > 0 { n.min(99).to_string() } else { String::new() }, !quiet && n > 0), Some(BarPart::Notifications))
            }
            Module::Overview => (vec![Icon('\u{f0570}', t.text)], Some(BarPart::Overview)),
            Module::Tiling => (vec![Text(self.signs.tiling.0.into(), t.text, true)], Some(BarPart::Tiling)),
            Module::WindowMode => (vec![Icon(if self.signs.free { '\u{f05b2}' } else { '\u{f0574}' }, t.text)], Some(BarPart::WindowMode)),
            Module::Ime if self.signs.ime.is_empty() => return None,
            Module::Ime if look.ime_shows == ImeShows::Icon => (vec![Icon('\u{f05ca}', t.accent)], Some(BarPart::Ime)),
            Module::Ime => (vec![Text(self.signs.ime.clone(), t.accent, true)], Some(BarPart::Ime)),
            Module::Control => (vec![Icon('\u{f062e}', t.text)], Some(BarPart::Control)),
            Module::Settings => (vec![Icon('\u{f0493}', t.text)], Some(BarPart::Settings)),
            Module::Power => (vec![Icon('\u{f0425}', t.text)], Some(BarPart::Power)),
            Module::Line => (vec![Line], None),
            Module::Sharing if self.sharing => (vec![Icon('\u{f0118}', t.alert), Space(8), Text(if side { "live" } else { "sharing" }.into(), t.alert, true)], Some(BarPart::Sharing)),
            Module::Mode if !self.mode.is_empty() => (vec![Icon('\u{f030c}', t.accent), Space(8), Text(fit(&self.mode, 20), t.accent, true)], Some(BarPart::Mode)),
            Module::Sharing | Module::Mode => return None,
            Module::Battery => {
                let (level, charging) = s.battery?;
                let icon = match level { _ if charging => '\u{f0084}', 0..16 => '\u{f0083}', 16..41 => '\u{f007c}', 41..71 => '\u{f007f}', _ => '\u{f0079}' };
                let low = level <= 15 && !charging;
                (vec![Icon(icon, if low { t.alert } else { t.accent }), Space(8), Text(format!("{level:>3}%"), if low { t.alert } else { t.text }, low)], Some(BarPart::System))
            }
            Module::Language if !self.language.is_empty() => (vec![Icon('\u{f05ca}', t.accent), Space(8), Text(self.language.clone(), t.text, false)], Some(BarPart::Language)),
            Module::Language => return None,
            Module::Own(i) => {
                let says = &self.says.get(i).filter(|s| !s.is_empty())?;
                // numbers that get shorter leave a gap instead of moving everything beside them
                let (says, wide) = (fit(says, 40), self.wide.get(i).copied().unwrap_or(0) as usize);
                let gap = wide.saturating_sub(text_cols(&says) as usize);
                (vec![Text(" ".repeat(if gap <= 3 { gap } else { 0 }) + &says, t.text, false)], (!look.own[i].click.is_empty()).then_some(BarPart::Own(i)))
            }
        };
        (!bits.is_empty()).then_some((module, bits, part))
    }

    /// Draws the bar and notes where everything is. Returns whether something in it is still moving.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_bar(&mut self, wm: &Wm, look: &Look, screen: (i32, i32), hot: Option<(BarPart, (i32, i32))>, dragging: bool, fonts: &mut Fonts, now: Duration) -> bool {
        self.parts.clear();
        let strip = bar_strip(look, screen);
        if strip.size.h == 0 {
            return false;
        }
        let shown = Self::slots(wm, look, dragging);
        let current = shown.iter().position(|ws| *ws == wm.ws).unwrap_or(0);
        if self.chip.1 != current {
            self.chip = (self.chip_at(now), current, Some(Run::new(now, 260, look)));
        }
        let chip = self.chip_at(now);
        self.landed.take_if(|(_, run)| run.over(now));
        // it lights up as the window gets there
        let glow = self.landed.map(|(ws, run)| (ws, ((run.at(now) * 1.25 - 0.25).clamp(0.0, 1.0) * std::f32::consts::PI).sin()));
        let moving = self.landed.is_some() || self.chip.2.is_some_and(|run| !run.over(now));

        let side = on_side(look);
        let style = look.bar_style;
        let slim = style == BarStyle::Slim;
        // along the bar, and across it
        let (long, thick) = if side { (strip.size.h, strip.size.w) } else { (strip.size.w, strip.size.h) };
        let across = match style { BarStyle::Slim => thick, BarStyle::Island => thick - 8, _ if side => thick - 8, _ => (thick - 12).max(CH) };
        let set = &look.bars;
        let gap = match style { BarStyle::Slim | BarStyle::Island => 0, _ => set.gap };
        let between = if side { (!set.separator.is_empty()) as i32 * CH } else { text_cols(&set.separator) * CW };
        let apart = gap + between + if between > 0 { gap } else { 0 };
        let margin = if style == BarStyle::Pills { (look.gaps / 2).max(4) } else { 4 };
        let slots = shown.len();
        let pad = match style { BarStyle::Slim => 8, BarStyle::Boxes => CW + 4, _ => 11 };
        let tight = match style { BarStyle::Slim => 0, BarStyle::Boxes => CW, _ => 3 };
        // names need more room than letters
        let named = shown.iter().map(|ws| text_cols(&look.workspace_name(*ws)) * CW).max().filter(|w| *w > 2 * CW && !side && set.marker != Marker::Dots);
        let pad = if set.pad > 0 { set.pad } else if side { 8 } else { pad };
        let ruler = Ruler { side, cols: (across - 2) / CW, slots: slots as i32, slot: set.slot.max(named.map_or(0, |w| w + 12)), icon: set.icon.min(across), tray: set.tray.min(across),
            step: if set.graph == GraphStyle::Letters { CW } else { BARS }, pad, tight: if side { 4 } else { tight },
            join: set.join && between == 0 && matches!(style, BarStyle::Pills | BarStyle::Boxes),
            alone: look.modules.iter().flatten().filter(|m| look.part_look(**m).is_some_and(|o| o.colours.len() > 2)).copied().collect() };

        let mut groups: Vec<Vec<Part>> = look.modules.iter().map(|group| group.iter().filter_map(|m| self.part(*m, wm, look, slots)).collect()).collect();
        // nobody should miss it because their bar is an older one
        for sign in [Module::Mode, Module::Sharing] {
            if !look.modules.iter().flatten().any(|m| *m == sign) && let Some(part) = self.part(sign, wm, look, slots) {
                groups[2].insert(0, part);
            }
        }
        let island = style == BarStyle::Island;
        if island {
            groups = vec![Vec::new(), groups.into_iter().flatten().collect(), Vec::new()];
        }
        let air = if island || side { 0 } else { long * set.air / 100 };
        self.squeeze(&mut groups, &ruler, long - 2 * margin, apart, air, island);

        let whole: Vec<i32> = groups.iter().map(|g| ruler.all(g, apart)).collect();
        let middle = match set.align {
            Align::Start if island => margin + 4,
            Align::End if island => long - margin - 4 - whole[1],
            _ => (long - whole[1]) / 2,
        };
        let ends = [margin, long - margin - whole[2]];
        // what is at the ends may need some of the middle
        let middle = if whole[1] > 0 && !island { middle.min(ends[1] - apart - whole[1]).max(ends[0] + whole[0] + apart) } else { middle };
        let starts = [ends[0], middle, ends[1]];
        let place = |along: i32, from: i32, length: i32, wide: i32| if side { px(from, along, wide, length) } else { px(along, from, length, wide) };
        let top = (thick - across) / 2;
        // the boxes around them, each with the number of its first part
        let (mut spots, mut gaps, mut boxes, mut insides) = (Vec::new(), Vec::new(), Vec::<(Px, usize)>::new(), Vec::new());
        for (group, start) in groups.iter().zip(starts) {
            let mut at = start;
            for (i, part) in group.iter().enumerate() {
                let (before, after) = ruler.sides(group, i);
                let length = ruler.part(part) - 2 * ruler.pad(part.0) + before + after;
                if i > 0 && between > 0 {
                    gaps.push(at - gap - between);
                }
                let spot = place(at, top, length, across);
                match boxes.last_mut().filter(|_| ruler.joins(group, i)) {
                    Some((all, _)) => *all = all.merge(spot),
                    None => boxes.push((spot, spots.len())),
                }
                spots.push(spot);
                self.parts.extend(part.2.map(|p| (spot, p)));
                let mut inner = at + before;
                insides.push(inner);
                for bit in &part.1 {
                    match bit {
                        Bit::Workspaces => self.parts.extend(shown.iter().enumerate().map(|(i, ws)| (place(inner + i as i32 * ruler.slot, top, ruler.slot, across), BarPart::Workspace(*ws)))),
                        Bit::Button(p, ..) | Bit::Picture(p, _) => self.parts.push((place(inner, top, ruler.bit(bit), across), *p)),
                        _ => {}
                    }
                    inner += ruler.bit(bit);
                }
                at += length + if ruler.joins(group, i + 1) { 0 } else { apart };
            }
        }
        for (r, _) in &mut self.parts {
            r.loc += strip.loc;
        }
        // in the bar, as all that is painted
        let ring = hot.filter(|_| self.walk.is_some()).and_then(|(part, at)| self.place_of(part, at)).map(|r| Px::new(r.loc - strip.loc, r.size));
        let hot = hot.and_then(|(part, at)| Some((part, self.place_of(part, at)?.loc - strip.loc)));
        let on_screen = |r: &Px| Px::new(r.loc + strip.loc, r.size);
        self.spots = spots.iter().map(on_screen).zip(groups.iter().flatten().map(|p| p.0)).collect();

        let calls = |ws: usize| wm.wins.iter().any(|w| w.ws == ws && w.calls.is_some());
        let used: Vec<(usize, bool, bool)> = shown.iter().map(|ws| (*ws, wm.occupied(*ws), calls(*ws))).collect();
        let says: Vec<String> = groups.iter().flatten().flat_map(|p| &p.1).map(|bit| match bit {
            Bit::Text(s, c, _) => format!("{s}{c}"),
            Bit::Icon(ch, c) => format!("{ch}{c}"),
            Bit::Graph(all) => format!("{all:?}"),
            Bit::Button(p, s, c, on) => format!("{p:?}{s}{c}{on}"),
            Bit::Picture(p, icon) => format!("{p:?}{:p}", Rc::as_ptr(icon)),
            _ => String::new(),
        }).collect();
        let what = (look.stamp, (strip.size.w, strip.size.h), &says, wm.ws, (chip * ruler.slot as f32) as i32, used.as_slice(), hot.map(|(p, at)| (p, at.x, at.y)), ring.is_some(), glow.map(|(ws, g)| (ws, (g * 50.0) as i32)));
        self.bar.show(what, || {
            let mut c = Canvas::new(strip.size.w, strip.size.h);
            // where something is on its way from one end to the other
            let along = |r: Px| (if side { r.loc.y + r.size.h / 2 } else { r.loc.x + r.size.w / 2 }) as f32 / long as f32;
            // a bar that ends before the edges do, or is away from them, is a pill itself
            let loose = look.bar_margin > 0 || set.length < 100;
            // one thing with one colour after the other
            let blend = |c: &mut Canvas, r: Px, radius: i32| {
                let radius = radius.clamp(0, r.size.w.min(r.size.h) / 2);
                if set.colors.is_empty() {
                    return c.round(r, radius, look.theme.surface);
                }
                let (from, to) = if side { (r.loc.y, r.size.h) } else { (r.loc.x, r.size.w) };
                c.round_of(r, radius, |x, y| set.colors.at((if side { y } else { x } - from) as f32 / to.max(1) as f32));
            };
            let behind: Vec<Option<Rgb>> = groups.iter().flatten().map(|p| look.part_look(p.0).and_then(|o| o.colours.get(2)).copied()).collect();
            let round = if style == BarStyle::Boxes { 0 } else { set.radius };
            c.strength = look.bar_opacity as f32 / 100.0;
            let whole_bar = match style {
                BarStyle::Pills | BarStyle::Boxes => None,
                BarStyle::Island => Some((place(middle - 4, top, whole[1] + 8, across), look.radius)),
                _ => Some((px(0, 0, strip.size.w, strip.size.h), if loose && !slim { look.radius } else { 0 })),
            };
            match whole_bar {
                Some((r, radius)) => blend(&mut c, r, radius),
                None => for (spot, first) in &boxes {
                    c.round(*spot, round.clamp(0, spot.size.w.min(spot.size.h) / 2), behind[*first].unwrap_or(dress(look, along(*spot)).surface));
                }
            }
            c.strength = 1.0;
            if set.border > 0 && !matches!(style, BarStyle::Boxes | BarStyle::Slim) {
                let hues = if !set.border_colors.is_empty() { set.border_colors.clone() } else { crate::frame::blends(look)[0].clone() };
                let hue = |x: i32, y: i32| hues.at((if side { y } else { x }) as f32 / long as f32);
                match whole_bar {
                    Some((r, radius)) if loose || island => c.ring(r, radius.clamp(0, r.size.w.min(r.size.h) / 2), set.border, hue),
                    // only the side that windows are on
                    Some((r, _)) => {
                        let far = 2 * thick;
                        let (w, h) = (r.size.w + 2 * far, r.size.h + 2 * far);
                        let r = match look.bar { Bar::Top => px(-far, -far, w, far + thick), Bar::Bottom => px(-far, 0, w, h), Bar::Left => px(-far, -far, far + thick, h), _ => px(0, -far, w, h) };
                        c.ring(r, 0, set.border, hue);
                    }
                    None => boxes.iter().for_each(|(spot, _)| c.ring(*spot, round.clamp(0, spot.size.w.min(spot.size.h) / 2), set.border, hue)),
                }
            }
            if whole_bar.is_some() {
                for (spot, own) in spots.iter().zip(&behind) {
                    if let Some(own) = own {
                        c.round(*spot, if slim { 0 } else { round.clamp(0, spot.size.w.min(spot.size.h) / 2) }, *own);
                    }
                }
            }
            let over = hot.map(|h| h.0);
            let radius = match style { BarStyle::Slim => 4, BarStyle::Boxes => 0, _ => set.radius.clamp(0, across / 2) };
            // the middle of the bar
            let axis = thick / 2;
            let mid = dress(look, 0.5);
            for at in gaps {
                let t = dress(look, at as f32 / long as f32);
                let (x, y) = if side { (axis - text_cols(&set.separator) * CW / 2, at) } else { (at, axis - CH / 2) };
                c.text(fonts, x, y, &set.separator, t.dim, false);
            }
            let mut lights = None;
            for ((((module, bits, part), spot), own), inside) in groups.iter().flatten().zip(&spots).zip(&behind).zip(&insides) {
                let mut t = dress(look, along(*spot));
                if let Some(own) = own {
                    (t.surface, t.raised) = (*own, mix(*own, t.text, 0.14));
                }
                // it was made for the middle of the bar, the colours may be others here
                let hue = |c: &Rgb| match *c { c if c == mid.text => t.text, c if c == mid.accent => t.accent, c if c == mid.dim => t.dim, c => c };
                let lit = hot.is_some_and(|(p, at)| *part == Some(p) && at == spot.loc);
                if lit {
                    c.round(*spot, radius, t.raised);
                    lights = Some(spot.loc);
                }
                let mut at = *inside;
                for bit in bits {
                    let length = ruler.bit(bit);
                    let spot = place(at, top, length, across);
                    let centre = (spot.loc.x + spot.size.w / 2, spot.loc.y + spot.size.h / 2);
                    let inset = if slim { 0 } else { 3 };
                    // the same, for something that can be marked by itself
                    let slot = |at: i32, long: i32| place(at, top + inset, long, across - 2 * inset);
                    let round = if style == BarStyle::Boxes { 0 } else { (set.radius - 2).clamp(0, across / 2 - inset) };
                    match bit {
                        Bit::Text(s, colour, bold) if side => for (i, line) in ruler.lines(s).iter().enumerate() {
                            c.text(fonts, axis - text_cols(line) * CW / 2, at + i as i32 * CH, line, hue(colour), *bold);
                        },
                        Bit::Text(s, colour, bold) => { c.text(fonts, at, axis - CH / 2, s, hue(colour), *bold); }
                        Bit::Icon(ch, colour) => c.icon(fonts, *ch, centre, ruler.icon - 2, hue(colour)),
                        Bit::Space(_) => {}
                        Bit::Line => c.rect(if side { px(top + 6, at, across - 12, 1) } else { px(at, top + 4, 1, across - 8) }, t.line),
                        Bit::Graph(all) => {
                            // a narrow bar shows the last of it
                            let step = ruler.step;
                            let all = &all[all.len().saturating_sub((across / step) as usize).min(if side { all.len() } else { 0 })..];
                            let (left, foot) = if side { (axis - all.len() as i32 * step / 2, at + 17) } else { (at, axis - CH / 2 + 17) };
                            let accent = look.part_look(*module).and_then(|o| o.colours.first()).copied().unwrap_or(t.accent);
                            let mut before = None;
                            for (i, percent) in all.iter().enumerate() {
                                let (x, tall) = (left + i as i32 * step, 2 + *percent as i32 * 12 / 100);
                                let ink = mix(t.accent2, accent, *percent as f32 / 60.0);
                                match set.graph {
                                    GraphStyle::Bars => c.rect(px(x, foot - tall, step - 1, tall), ink),
                                    GraphStyle::Blocks => (0..=(tall - 2) / 3).for_each(|n| c.rect(px(x, foot - 2 - n * 3, step - 1, 2), ink)),
                                    GraphStyle::Dots => c.round(px(x, foot - tall - 1, 3, 3), 1, ink),
                                    GraphStyle::Line => {
                                        let to = (x as f32 + 2.0, (foot - tall) as f32);
                                        c.stroke(before.replace(to).unwrap_or(to), to, 1.6, ink);
                                    }
                                    GraphStyle::Letters => {
                                        let letter = [".", ":", "-", "=", "+", "*", "#", "%", "@"][(*percent as usize * 9 / 101).min(8)];
                                        c.text(fonts, x, foot - 17, letter, ink, false);
                                    }
                                }
                            }
                        }
                        Bit::Button(p, text, colour, on) => {
                            let r = place(at + 1, top + inset, length - 2, across - 2 * inset);
                            if *on || over == Some(*p) {
                                c.round(r, round, if *on { t.accent } else { t.raised });
                            }
                            let text = if side { short(text, ruler.cols.min(3)) } else { text.clone() };
                            c.text(fonts, centre.0 - text_cols(&text) * CW / 2, centre.1 - CH / 2, &text, if *on { ink(t.accent) } else { hue(colour) }, *on);
                        }
                        Bit::Picture(p, icon) => {
                            if over == Some(*p) {
                                c.round(slot(at, length), round, t.raised);
                            }
                            c.paste(icon, centre.0 - icon.w / 2, centre.1 - icon.h / 2);
                        }
                        Bit::Workspaces => {
                            for (i, (ws, ..)) in used.iter().enumerate() {
                                let (r, ws) = (slot(at + i as i32 * ruler.slot, ruler.slot), *ws);
                                if over == Some(BarPart::Workspace(ws)) {
                                    c.round(r, round, t.raised);
                                }
                                if let Some((_, much)) = glow.filter(|(at, _)| *at == ws) {
                                    c.round(r, round, mix(t.surface, t.accent2, much));
                                }
                            }
                            let own = |n: usize| set.workspace_colors.colours.get(n).map(|_| set.workspace_colors.nth(n));
                            let (current, busy, empty, wants) = (own(0).unwrap_or(t.accent), own(1).unwrap_or(t.text), own(2).unwrap_or(t.dim), own(3).unwrap_or(t.alert));
                            let chip = slot(at + (chip * ruler.slot as f32).round() as i32, ruler.slot);
                            let (mid, dots) = ((chip.loc.x + chip.size.w / 2, chip.loc.y + chip.size.h / 2), set.marker == Marker::Dots);
                            match set.marker {
                                Marker::Block => c.round(chip, round, current),
                                Marker::Frame => c.ring(chip, round, 2, |_, _| current),
                                Marker::Line if side => c.rect(px(top + 1, chip.loc.y + 3, 3, chip.size.h - 6), current),
                                Marker::Line => c.rect(px(chip.loc.x + 3, top + across - 3, chip.size.w - 6, 3), current),
                                Marker::Dots => {
                                    let long = (ruler.slot - 8).clamp(8, 24);
                                    let (w, h) = if side { (8, long) } else { (long, 8) };
                                    c.round(px(mid.0 - w / 2, mid.1 - h / 2, w, h), 4, current);
                                }
                                Marker::Letter => {}
                            }
                            for (i, (ws, used, calls)) in used.iter().enumerate() {
                                let busy = if *calls { wants } else { busy };
                                let (r, ws) = (slot(at + i as i32 * ruler.slot, ruler.slot), *ws);
                                let (x, y) = (r.loc.x + r.size.w / 2, r.loc.y + r.size.h / 2);
                                let number = look.workspace_name(ws);
                                let number = if side { fit(&number, ruler.cols.max(1)) } else { number };
                                let from = (x - text_cols(&number) * CW / 2, y - CH / 2);
                                if dots {
                                    let size = if *used { 8 } else { 4 };
                                    if ws != wm.ws {
                                        c.round(px(x - size / 2, y - size / 2, size, size), size / 2, if *used { busy } else { empty });
                                    }
                                } else if ws == wm.ws {
                                    c.text(fonts, from.0, from.1, &number, if set.marker == Marker::Block { ink(current) } else { current }, true);
                                } else if *used {
                                    c.text(fonts, from.0, from.1, &number, busy, *calls);
                                // a dot in the room for a whole word looks lost
                                } else if set.empty == Empty::Letter || text_cols(&number) > 2 {
                                    c.text(fonts, from.0, from.1, &number, empty, false);
                                } else {
                                    c.round(px(x - 2, y - 2, 4, 4), 2, empty);
                                }
                            }
                        }
                    }
                    at += length;
                }
            }
            if style == BarStyle::Boxes {
                let lines: Vec<bool> = groups.iter().flatten().map(|p| p.0 == Module::Line).collect();
                for (r, _) in boxes.iter().filter(|(_, first)| !lines[*first]) {
                    let t = dress(look, along(*r));
                    brackets(&mut c, fonts, *r, side, if lights.is_some_and(|at| r.contains(at)) { t.accent } else { t.line });
                }
            }
            // where the keys are; it has to be seen on every colour there is
            if let Some(r) = ring {
                c.ring(r, radius.min(r.size.h / 2), 2, |_, _| dress(look, along(r)).text);
            }
            c
        });
        moving
    }

    /// Makes everything fit: names get shorter first, then parts keep only their icon.
    fn squeeze(&self, groups: &mut [Vec<Part>], ruler: &Ruler, long: i32, apart: i32, air: i32, island: bool) {
        // names of windows take what the others leave
        let mut names = Vec::new();
        for (g, group) in groups.iter_mut().enumerate() {
            for module in [Module::Windows, Module::Title] {
                if let Some(at) = group.iter().position(|p| p.0 == module).filter(|_| !ruler.side) {
                    names.push((g, at, group.remove(at)));
                }
            }
        }
        let all = |groups: &[Vec<Part>]| groups.iter().map(|g| ruler.all(g, apart) + 2 * apart).sum::<i32>();
        while all(groups) > long {
            let longest = groups.iter_mut().flatten().filter(|p| p.1.len() > 1 && matches!(p.1[0], Bit::Icon(..)) && !matches!(p.0, Module::Sharing | Module::Mode))
                .max_by_key(|p| ruler.part(p));
            match longest {
                // half of it says nothing
                Some((Module::Traffic, bits, _)) => bits.clear(),
                Some(part) => part.1.truncate(1),
                None => break,
            }
        }
        groups.iter_mut().for_each(|g| g.retain(|p| !p.1.is_empty()));
        // even the icons are too many: those that are only nice to have go first
        use Module as M;
        for module in [M::Line, M::Disk, M::Temp, M::Cpu, M::Ram, M::Media, M::Mic, M::WindowMode, M::Ime, M::Brightness, M::Bluetooth, M::Volume, M::Network, M::Tray] {
            if all(groups) <= long {
                break;
            }
            groups.iter_mut().for_each(|g| g.retain(|p| p.0 != module));
        }
        // what is in the middle stays there, with some room beside it, if names can be shorter
        let middle = ruler.all(&groups[1], apart);
        if middle > 0 && air > 0 {
            for (g, module) in [0, 2].into_iter().flat_map(|g| [(g, M::Media), (g, M::Network), (g, M::Bluetooth)]) {
                let over = ruler.all(&groups[g], apart) - ((long - middle) / 2 - air);
                if let Some(Bit::Text(text, ..)) = groups[g].iter_mut().find(|p| p.0 == module && over > 0).and_then(|p| p.1.last_mut()) {
                    *text = fit(text, (text_cols(text) - (over + CW - 1) / CW).max(8));
                }
            }
        }
        let fixed: Vec<i32> = groups.iter().map(|g| ruler.all(g, apart)).collect();
        for (g, at, mut part) in names.into_iter().rev() {
            let own = ruler.all(&groups[g], apart);
            // the middle moves over if the right side needs a lot
            let middle = ((long - fixed[1]) / 2).min(long - fixed[2] - fixed[1] - apart);
            let room = match g {
                0 => if fixed[1] == 0 { long - fixed[2] - own } else { middle - own - air },
                1 if island => long - own,
                1 => long - 2 * fixed[0].max(fixed[2]) - own - 2 * air,
                _ => (long / 4).min(long - fixed[0] - fixed[1]) - own,
            } - 2 * ruler.pad(part.0) - 3 * apart;
            match (&mut part.1[..], part.0) {
                ([Bit::Text(text, ..)], _) => {
                    let cols = (room / CW).min(if island { NAME as i32 } else { i32::MAX });
                    if cols < 4 {
                        continue;
                    }
                    *text = fit(text, cols);
                }
                (buttons, _) => {
                    // each gets the same, and is at least as wide as two letters
                    let cols = ((room / buttons.len().max(1) as i32 - 16) / CW).clamp(2, 18);
                    let fits = (room / (cols * CW + 16)).max(0) as usize;
                    if fits == 0 {
                        continue;
                    }
                    for bit in buttons {
                        if let Bit::Button(_, text, ..) = bit {
                            *text = fit(text, cols);
                        }
                    }
                    part.1.truncate(fits);
                }
            }
            let at = at.min(groups[g].len());
            groups[g].insert(at, part);
        }
    }

    fn chip_at(&self, now: Duration) -> f32 {
        let (from, to, run) = self.chip;
        lerp(from as f64, to as f64, run.map_or(1.0, |run| run.eased(now))) as f32
    }
}

impl Rune {
    /// Whether the bar can be clicked.
    pub fn bar_there(&self) -> bool {
        !self.config.look.bar_hide || self.ui.bar_shown.0
    }

    /// Brings a hidden bar when the pointer is at its edge, and takes it away again.
    pub fn watch_bar(&mut self) {
        let look = &self.config.look;
        let size = self.output_size();
        let at = self.pointer.current_location().to_i32_floor::<i32>();
        let edge = match look.bar { Bar::Top => at.y, Bar::Bottom => size.h - 1 - at.y, Bar::Left => at.x, Bar::Right => size.w - 1 - at.x, Bar::Off => i32::MAX };
        let strip = bar_strip(look, (size.w, size.h));
        let thick = if on_side(look) { strip.size.w } else { strip.size.h } + look.bar_margin;
        let menu = self.ui.menu.as_ref().is_some_and(|m| matches!(m.kind, crate::menu::Kind::Drop(_)));
        // a little further than it is, so it doesn't go while somebody aims
        let there = !look.bar_hide || menu || self.ui.walk.is_some() || edge <= if self.ui.bar_shown.0 { thick + 12 } else { 1 };
        if there {
            self.ui.bar_left = None;
        } else if self.ui.bar_shown.0 && look.bars.hide_after > 0 {
            let (now, wait) = (self.time(), Duration::from_millis(look.bars.hide_after as u64));
            let since = *self.ui.bar_left.get_or_insert_with(|| {
                let _ = self.handle.insert_source(Timer::from_duration(wait), |_, _, state| {
                    state.watch_bar();
                    TimeoutAction::Drop
                });
                now
            });
            if now < since + wait {
                return;
            }
        }
        if there != self.ui.bar_shown.0 {
            self.ui.bar_shown = (there, Some(Run::new(self.time(), 200, look)));
            self.queue_redraw();
        }
    }
}

impl Ui {
    /// How much of a hiding bar is out, and whether that is changing.
    pub fn bar_out(&self, now: Duration) -> (f32, bool) {
        let (there, run) = self.bar_shown;
        let t = run.map_or(1.0, |run| run.eased(now));
        (if there { t } else { 1.0 - t }, run.is_some_and(|run| !run.over(now)))
    }
}

/// How far, and where to, the bar is off its place while that much of it is out.
pub fn aside(look: &Look, strip: Px, out: f32) -> (i32, i32) {
    let far = |thick: i32| ((thick + look.bar_margin) as f32 * (1.0 - out)).round() as i32;
    match look.bar {
        Bar::Left => (-far(strip.size.w), 0),
        Bar::Right => (far(strip.size.w), 0),
        Bar::Bottom => (0, far(strip.size.h)),
        _ => (0, -far(strip.size.h)),
    }
}

/// `[` and `]` around a part, or the same lying down.
fn brackets(c: &mut Canvas, fonts: &mut Fonts, r: Px, side: bool, colour: Rgb) {
    let (x, y, w, h) = (r.loc.x, r.loc.y, r.size.w, r.size.h);
    if !side {
        let y = y + (h - CH) / 2;
        c.text(fonts, x, y, "[", colour, true);
        c.text(fonts, x + w - CW, y, "]", colour, true);
        return;
    }
    for (line, tick) in [(y, y), (y + h - 2, y + h - 6)] {
        c.rect(px(x + 4, line, w - 8, 2), colour);
        c.rect(px(x + 4, tick, 2, 6), colour);
        c.rect(px(x + w - 6, tick, 2, 6), colour);
    }
}

/// Bytes a second in five letters, always as wide.
pub fn rate(bytes: u64) -> String {
    let (n, unit) = match bytes as f64 / 1024.0 {
        k if k < 1000.0 => (k, 'K'),
        k if k < 1000.0 * 1024.0 => (k / 1024.0, 'M'),
        k => (k / 1048576.0, 'G'),
    };
    if n < 10.0 && unit != 'K' { format!("{n:>4.1}{unit}") } else { format!("{n:>4.0}{unit}") }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rates_are_as_wide_as_each_other() {
        for (bytes, says) in [(0, "   0K"), (1536, "   2K"), (999 << 10, " 999K"), (1 << 20, " 1.0M"), (25 << 20, "  25M"), (3 << 30, " 3.0G")] {
            assert_eq!(rate(bytes), says);
        }
    }

    #[test]
    fn words_around_a_part() {
        let of = |pattern: &str, all: &[&str]| {
            let mut bits = vec![Bit::Icon('x', 0)];
            for text in all {
                bits.extend([Bit::Space(4), Bit::Text(text.to_string(), 0, false)]);
            }
            around(&mut bits, pattern);
            bits.iter().filter_map(|b| if let Bit::Text(text, ..) = b { Some(text.clone()) } else { None }).collect::<Vec<_>>()
        };
        assert_eq!(of("CPU {}", &["5%"]), ["CPU 5%"]);
        assert_eq!(of("[{}]", &["down", "up"]), ["[down", "up]"]);
        assert_eq!(of("net", &["down", "up"]), ["net"]);
        assert_eq!((of("{} {}", &["a"]), of("x", &[]).len()), (vec!["a a".to_string()], 0));
    }

    #[test]
    fn a_bar_on_each_side() {
        let mut look = crate::config::Config::default().look;
        for (bar, strip, rest) in [
            (Bar::Top, px(0, 0, 800, 40), px(0, 40, 800, 560)), (Bar::Bottom, px(0, 560, 800, 40), px(0, 0, 800, 560)),
            (Bar::Left, px(0, 0, 64, 600), px(64, 0, 736, 600)), (Bar::Right, px(736, 0, 64, 600), px(0, 0, 736, 600)),
            (Bar::Off, px(0, 0, 0, 0), px(0, 0, 800, 600)),
        ] {
            look.bar = bar;
            assert_eq!((bar_strip(&look, (800, 600)), beside_bar(&look, (800, 600))), (strip, rest), "{bar:?}");
        }
        look.bar_hide = true;
        look.bar = Bar::Left;
        assert_eq!(beside_bar(&look, (800, 600)), px(0, 0, 800, 600));
    }
}
