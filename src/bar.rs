//! The bar: its place, its parts, and how they are drawn along any side of the screen.

use std::{rc::Rc, time::Duration};

use crate::{
    canvas::{Canvas, Px, px},
    config::{Bar, BarStyle, Look, Module},
    motion::{Run, lerp},
    shell::{WORKSPACES, Wm},
    state::Rune,
    stats::clock,
    text::{CH, CW, Fonts, Rgb, char_cols, fit, text_cols},
    theme::{ink, mix},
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
    Ime,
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
    Widget(crate::widgets::Which),
}

/// What the parts show that isn't a number.
#[derive(Default)]
pub struct Signs {
    /// the input method that is on
    pub ime: String,
    pub tray: Vec<(u32, Rc<Canvas>)>,
    /// an icon and the name of the network; nothing on a computer without any
    pub net: Option<(char, String)>,
    /// whether it is on, and what is connected
    pub blue: Option<(bool, String)>,
    /// whether it plays, and what
    pub media: Option<(bool, String)>,
    /// notifications nobody has seen
    pub missed: usize,
    pub quiet: bool,
    /// free windows, and not tiles
    pub free: bool,
}

pub fn on_side(look: &Look) -> bool {
    matches!(look.bar, Bar::Left | Bar::Right)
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
    match look.bar {
        Bar::Left => px(out, out, thick, h),
        Bar::Right => px(screen.0 - thick - out, out, thick, h),
        Bar::Bottom => px(out, screen.1 - thick - out, w, thick),
        _ => px(out, out, w, thick),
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

/// A part, what is in it, and what a click on it is for.
type Part = (Module, Vec<Bit>, Option<BarPart>);

const ICON: i32 = 18;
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
    /// before and after what is in a part
    pad: i32,
    tight: i32,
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
            Bit::Icon(..) => ICON,
            Bit::Space(n) => if self.side { n / 2 } else { *n },
            Bit::Graph(_) if self.side => CH,
            Bit::Graph(all) => all.len() as i32 * BARS,
            Bit::Workspaces => self.slots * SLOT,
            Bit::Button(_, s, ..) if !self.side => text_cols(s) * CW + 16,
            Bit::Button(..) | Bit::Picture(..) => SLOT,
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

    fn all(&self, parts: &[Part], apart: i32) -> i32 {
        (parts.iter().map(|p| self.part(p) + apart).sum::<i32>() - apart).max(0)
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

    /// How many workspaces the bar shows: the first few, and all up to the last one in use.
    fn slots(wm: &Wm, few: usize, all: bool) -> usize {
        if all { return WORKSPACES }
        (0..WORKSPACES).rev().find(|ws| *ws == wm.ws || wm.occupied(*ws)).map_or(few, |ws| (ws + 1).max(few))
    }

    fn part(&self, module: Module, wm: &Wm, look: &Look, slots: usize) -> Option<Part> {
        use Bit::*;
        let (t, s) = (&look.theme, &self.stats);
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
            Module::Apps => (vec![Icon('❄', t.accent)], Some(BarPart::Apps)),
            Module::Workspaces if slots > 0 => (vec![Workspaces], None),
            Module::Workspaces => return None,
            // these are cut to size later, when it is known how much room there is
            Module::Title if side => return None,
            Module::Title => (vec![Text(wm.focused().and_then(|id| wm.get(id))?.title(), t.text, false)], None),
            Module::Windows => {
                let mut here: Vec<_> = wm.wins.iter().filter(|w| w.ws == wm.ws && w.pocket.is_none()).collect();
                here.sort_by_key(|w| w.id);
                let on = wm.focused();
                (here.iter().map(|w| Button(BarPart::Window(w.id), w.title(), if w.minimized { t.dim } else { t.text }, on == Some(w.id))).collect(), None)
            }
            Module::Tray => (self.signs.tray.iter().map(|(id, icon)| Picture(BarPart::Tray(*id), icon.clone())).collect(), None),
            Module::Clock if side => (format(&look.clock_side)?.split_whitespace().map(|w| Text(w.into(), t.text, true)).collect(), Some(BarPart::Clock)),
            Module::Clock => (vec![Text(format(&look.clock)?, t.text, true)], Some(BarPart::Clock)),
            Module::Cpu => {
                let now = s.cpu.back().copied().unwrap_or(0);
                (vec![Icon('\u{f0ee0}', t.accent), Space(8), Graph(s.cpu.iter().copied().collect()), Space(8), Text(format!("{now:>3}%"), t.text, false)], Some(BarPart::System))
            }
            Module::Ram => (sign('\u{efc5}', s.ram_text(), true), Some(BarPart::System)),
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
                let (plays, what) = self.signs.media.as_ref()?;
                (sign(if *plays { '\u{f075a}' } else { '\u{f03e4}' }, name(what), *plays), Some(BarPart::Media))
            }
            Module::Brightness => (sign('\u{f00df}', format!("{:>3}%", s.light?), true), Some(BarPart::Brightness)),
            Module::Notifications => {
                let (n, quiet) = (self.signs.missed, self.signs.quiet);
                let icon = match n { _ if quiet => '\u{f009b}', 0 => '\u{f009a}', _ => '\u{f009e}' };
                (sign(icon, if n > 0 { n.min(99).to_string() } else { String::new() }, !quiet && n > 0), Some(BarPart::Notifications))
            }
            Module::WindowMode => (vec![Icon(if self.signs.free { '\u{f05b2}' } else { '\u{f0574}' }, t.text)], Some(BarPart::WindowMode)),
            Module::Ime if self.signs.ime.is_empty() => return None,
            Module::Ime => (vec![Text(self.signs.ime.clone(), t.accent, true)], Some(BarPart::Ime)),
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
    pub fn draw_bar(&mut self, wm: &Wm, look: &Look, screen: (i32, i32), hot: Option<BarPart>, dragging: bool, fonts: &mut Fonts, now: Duration) -> bool {
        self.parts.clear();
        let strip = bar_strip(look, screen);
        if strip.size.h == 0 {
            return false;
        }
        if self.chip.1 != wm.ws {
            self.chip = (self.chip_at(now), wm.ws, Some(Run::new(now, 260, look)));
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
        let apart = match style { BarStyle::Slim | BarStyle::Island => 0, _ => 6 };
        let margin = if style == BarStyle::Pills { (look.gaps / 2).max(4) } else { 4 };
        let slots = Self::slots(wm, look.bar_workspaces as usize, dragging);
        let pad = match style { BarStyle::Slim => 8, BarStyle::Boxes => CW + 4, _ => 11 };
        let tight = match style { BarStyle::Slim => 0, BarStyle::Boxes => CW, _ => 3 };
        let ruler = Ruler { side, cols: (across - 2) / CW, slots: slots as i32, pad: if side { 8 } else { pad }, tight: if side { 4 } else { tight } };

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
        self.squeeze(&mut groups, &ruler, long - 2 * margin, apart, island);

        let whole: Vec<i32> = groups.iter().map(|g| ruler.all(g, apart)).collect();
        let middle = (long - whole[1]) / 2;
        let ends = [margin, long - margin - whole[2]];
        // what is at the ends may need some of the middle
        let middle = if whole[1] > 0 && !island { middle.min(ends[1] - apart - whole[1]).max(ends[0] + whole[0] + apart) } else { middle };
        let starts = [ends[0], middle, ends[1]];
        let place = |along: i32, from: i32, length: i32, wide: i32| if side { px(from, along, wide, length) } else { px(along, from, length, wide) };
        let top = (thick - across) / 2;
        let mut spots = Vec::new();
        for (group, start) in groups.iter().zip(starts) {
            let mut at = start;
            for part in group {
                let length = ruler.part(part);
                let spot = place(at, top, length, across);
                spots.push(spot);
                self.parts.extend(part.2.map(|p| (spot, p)));
                let mut inner = at + ruler.pad(part.0);
                for bit in &part.1 {
                    match bit {
                        Bit::Workspaces => self.parts.extend((0..slots).map(|ws| (place(inner + ws as i32 * SLOT, top, SLOT, across), BarPart::Workspace(ws)))),
                        Bit::Button(p, ..) | Bit::Picture(p, _) => self.parts.push((place(inner, top, ruler.bit(bit), across), *p)),
                        _ => {}
                    }
                    inner += ruler.bit(bit);
                }
                at += length + apart;
            }
        }
        for (r, _) in &mut self.parts {
            r.loc += strip.loc;
        }
        let on_screen = |r: &Px| Px::new(r.loc + strip.loc, r.size);
        self.spots = spots.iter().map(on_screen).zip(groups.iter().flatten().map(|p| p.0)).collect();

        let t = look.theme;
        let used: Vec<bool> = (0..slots).map(|ws| wm.occupied(ws)).collect();
        let shown: Vec<String> = groups.iter().flatten().flat_map(|p| &p.1).map(|bit| match bit {
            Bit::Text(s, c, _) => format!("{s}{c}"),
            Bit::Icon(ch, c) => format!("{ch}{c}"),
            Bit::Graph(all) => format!("{all:?}"),
            Bit::Button(p, s, c, on) => format!("{p:?}{s}{c}{on}"),
            Bit::Picture(p, icon) => format!("{p:?}{:p}", Rc::as_ptr(icon)),
            _ => String::new(),
        }).collect();
        let what = (look.stamp, (strip.size.w, strip.size.h), &shown, wm.ws, (chip * SLOT as f32) as i32, used.as_slice(), hot, glow.map(|(ws, g)| (ws, (g * 50.0) as i32)));
        self.bar.show(what, || {
            let mut c = Canvas::new(strip.size.w, strip.size.h);
            c.strength = look.bar_opacity as f32 / 100.0;
            match style {
                BarStyle::Pills => spots.iter().for_each(|spot| c.round(*spot, 8, t.surface)),
                BarStyle::Boxes => spots.iter().for_each(|spot| c.rect(*spot, t.surface)),
                BarStyle::Island => c.round(place(middle - 4, top, whole[1] + 8, across), look.radius.clamp(0, across / 2), t.surface),
                // a bar away from the edges is a pill itself
                _ => c.round(px(0, 0, strip.size.w, strip.size.h), if look.bar_margin > 0 && !slim { look.radius.min(thick / 2) } else { 0 }, t.surface),
            }
            c.strength = 1.0;
            let radius = match style { BarStyle::Slim => 4, BarStyle::Boxes => 0, _ => 8 };
            // the middle of the bar
            let axis = thick / 2;
            for ((module, bits, part), spot) in groups.iter().flatten().zip(&spots) {
                if part.is_some() && *part == hot {
                    c.round(*spot, radius, t.raised);
                }
                if style == BarStyle::Boxes && *module != Module::Line {
                    brackets(&mut c, fonts, *spot, side, if part.is_some() && *part == hot { t.accent } else { t.line });
                }
                let mut at = if side { spot.loc.y } else { spot.loc.x } + ruler.pad(*module);
                for bit in bits {
                    let length = ruler.bit(bit);
                    let spot = place(at, top, length, across);
                    let centre = (spot.loc.x + spot.size.w / 2, spot.loc.y + spot.size.h / 2);
                    let inset = if slim { 0 } else { 3 };
                    // the same, for something that can be marked by itself
                    let slot = |at: i32| place(at, top + inset, SLOT, across - 2 * inset);
                    let round = if style == BarStyle::Boxes { 0 } else { 6 };
                    match bit {
                        Bit::Text(s, colour, bold) if side => for (i, line) in ruler.lines(s).iter().enumerate() {
                            c.text(fonts, axis - text_cols(line) * CW / 2, at + i as i32 * CH, line, *colour, *bold);
                        },
                        Bit::Text(s, colour, bold) => { c.text(fonts, at, axis - CH / 2, s, *colour, *bold); }
                        Bit::Icon(ch, colour) => c.icon(fonts, *ch, centre, ICON - 2, *colour),
                        Bit::Space(_) => {}
                        Bit::Line => c.rect(if side { px(top + 6, at, across - 12, 1) } else { px(at, top + 4, 1, across - 8) }, t.line),
                        Bit::Graph(all) => {
                            // a narrow bar shows the last of it
                            let all = &all[all.len().saturating_sub((across / BARS) as usize).min(if side { all.len() } else { 0 })..];
                            let (left, foot) = if side { (axis - all.len() as i32 * BARS / 2, at + 17) } else { (at, axis - CH / 2 + 17) };
                            for (i, percent) in all.iter().enumerate() {
                                let tall = 2 + *percent as i32 * 12 / 100;
                                c.rect(px(left + i as i32 * BARS, foot - tall, BARS - 1, tall), mix(t.accent2, t.accent, *percent as f32 / 60.0));
                            }
                        }
                        Bit::Button(p, text, colour, on) => {
                            let r = place(at + 1, top + inset, length - 2, across - 2 * inset);
                            if *on || hot == Some(*p) {
                                c.round(r, round, if *on { t.accent } else { t.raised });
                            }
                            let text = if side { short(text, ruler.cols.min(3)) } else { text.clone() };
                            c.text(fonts, centre.0 - text_cols(&text) * CW / 2, centre.1 - CH / 2, &text, if *on { ink(t.accent) } else { *colour }, *on);
                        }
                        Bit::Picture(p, icon) => {
                            if hot == Some(*p) {
                                c.round(slot(at), round, t.raised);
                            }
                            c.paste(icon, centre.0 - TRAY / 2, centre.1 - TRAY / 2);
                        }
                        Bit::Workspaces => {
                            for ws in 0..slots {
                                let r = slot(at + ws as i32 * SLOT);
                                if hot == Some(BarPart::Workspace(ws)) {
                                    c.round(r, round, t.raised);
                                }
                                if let Some((_, much)) = glow.filter(|(at, _)| *at == ws) {
                                    c.round(r, round, mix(t.surface, t.accent2, much));
                                }
                            }
                            c.round(slot(at + (chip * SLOT as f32).round() as i32), round, t.accent);
                            for (ws, used) in used.iter().enumerate() {
                                let r = slot(at + ws as i32 * SLOT);
                                let (x, y) = (r.loc.x + r.size.w / 2, r.loc.y + r.size.h / 2);
                                let number = look.workspace_letters.chars().nth(ws).map_or(String::new(), String::from);
                                let from = (x - text_cols(&number) * CW / 2, y - CH / 2);
                                if ws == wm.ws {
                                    c.text(fonts, from.0, from.1, &number, ink(t.accent), true);
                                } else if *used {
                                    c.text(fonts, from.0, from.1, &number, t.text, false);
                                } else {
                                    c.round(px(x - 2, y - 2, 4, 4), 2, t.dim);
                                }
                            }
                        }
                    }
                    at += length;
                }
            }
            c
        });
        moving
    }

    /// Makes everything fit: names get shorter first, then parts keep only their icon.
    fn squeeze(&self, groups: &mut [Vec<Part>], ruler: &Ruler, long: i32, apart: i32, island: bool) {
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
        let fixed: Vec<i32> = groups.iter().map(|g| ruler.all(g, apart)).collect();
        for (g, at, mut part) in names.into_iter().rev() {
            let own = ruler.all(&groups[g], apart);
            // the middle moves over if the right side needs a lot
            let middle = ((long - fixed[1]) / 2).min(long - fixed[2] - fixed[1] - apart);
            let room = match g {
                0 => if fixed[1] == 0 { long - fixed[2] - own } else { middle - own },
                1 if island => long - own,
                1 => long - 2 * fixed[0].max(fixed[2]) - own,
                _ => (long / 4).min(long - fixed[0] - fixed[1]) - own,
            } - 2 * ruler.pad(part.0) - 3 * apart;
            match (&mut part.1[..], part.0) {
                ([Bit::Text(text, ..)], _) => {
                    let cols = (room / CW).min(if island { NAME as i32 } else { 60 });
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
        let there = !look.bar_hide || menu || edge <= if self.ui.bar_shown.0 { thick + 12 } else { 1 };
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

/// How big the icons of programs are.
pub const TRAY: i32 = 18;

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
