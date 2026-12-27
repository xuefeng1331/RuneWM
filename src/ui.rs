//! The bar, and everything else the WM shows by itself.

use std::time::Duration;

use smithay::{backend::renderer::element::Id, utils::{Logical, Point}};

use crate::{
    snap::Preview,
    canvas::{Canvas, Picture, Px, px},
    config::{Bar, BarStyle, Look, Module},
    menu::Menu,
    motion::{Run, Shot, lerp},
    notes::{Note, Leaving},
    shell::{WORKSPACES, Wm},
    snow::Snow,
    stats::{Stats, clock},
    text::{CH, CW, Fonts, Panel, Rgb, fit, text_cols},
    theme::{ink, mix},
};

/// Things in the bar that do something.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum BarPart {
    Apps,
    Workspace(usize),
    Volume,
    Settings,
    Power,
    Sharing,
    /// leaves the key mode
    Mode,
    Language,
    /// one of the user's own
    Own(usize),
}

/// A new wallpaper on its way.
pub struct Intro {
    pub run: Run,
    pub new: Option<Shot>,
    pub old: Option<Shot>,
}

/// The look, the size in cells, whether it is a picture.
type PaperKey = (u64, (i32, i32), bool);
/// One end of the bar, or its middle.
type Group = Vec<(Module, (Vec<Bit>, Option<BarPart>))>;

pub struct Ui {
    pub bar: Picture,
    /// where on screen each part of the bar was drawn
    pub parts: Vec<(Px, BarPart)>,
    /// the workspace a window has just been sent to
    pub landed: Option<(usize, Run)>,
    /// the chip on the current workspace: where it came from, where it goes
    chip: (f32, usize, Option<Run>),
    pub wallpaper: Panel,
    /// a picture turned into letters, once it is ready
    pub paper: Option<crate::art::Made>,
    /// what that was made of, or is being made of
    pub paper_of: Option<crate::art::Source>,
    /// what the wallpaper was made for, and the step of a moving one
    pub paper_key: Option<(PaperKey, u64)>,
    pub intro: Option<Intro>,
    /// told apart from other plain rectangles: what lies under a menu, and under a new wallpaper
    pub shade: Id,
    pub under: Id,
    pub tint: Id,
    /// where a dragged window would land
    pub preview: Option<Preview>,
    pub pane: Id,
    pub snow: Snow,
    pub menu: Option<Menu>,
    pub menu_gone: Option<(Menu, Run)>,
    pub notes: Vec<Note>,
    pub notes_gone: Vec<Leaving>,
    pub stats: Stats,
    /// what the user's own parts of the bar say
    says: Vec<String>,
    /// somebody sees the screen, or a part of it
    /// where each part of the bar is
    pub spots: Vec<(Px, Module)>,
    /// the widest each of them has been
    wide: Vec<i32>,
    pub sharing: bool,
    pub mode: String,
    /// the keyboard layout that is on, if there are more
    pub language: String,
}

impl Default for Ui {
    fn default() -> Self {
        Self {
            bar: Picture::default(), parts: Vec::new(), landed: None, chip: (0.0, 0, None), wallpaper: Panel::new(), paper: None, paper_of: None,
            paper_key: None, intro: None, shade: Id::new(), under: Id::new(), tint: Id::new(), preview: None, pane: Id::new(),
            snow: Snow::default(), menu: None, menu_gone: None, notes: Vec::new(), notes_gone: Vec::new(), stats: Stats::default(), says: Vec::new(), spots: Vec::new(), wide: Vec::new(), sharing: false, language: String::new(), mode: String::new(),
        }
    }
}

pub fn cell_at(at: Point<f64, Logical>) -> (i32, i32) {
    ((at.x / CW as f64).floor() as i32, (at.y / CH as f64).floor() as i32)
}

/// The strip of the screen the bar has to itself.
pub fn bar_strip(look: &Look, screen: (i32, i32)) -> Px {
    let h = match (look.bar, look.bar_style) {
        (Bar::Off, _) => 0,
        (_, BarStyle::Slim) => CH,
        _ => look.bar_height,
    };
    let out = look.bar_margin;
    px(out, if look.bar == Bar::Bottom { screen.1 - h - out } else { out }, screen.0 - 2 * out, h)
}

/// The rest of the screen.
pub fn beside_bar(look: &Look, screen: (i32, i32)) -> Px {
    let taken = match look.bar { Bar::Off => 0, _ => bar_strip(look, screen).size.h + look.bar_margin };
    px(0, if look.bar == Bar::Top { taken } else { 0 }, screen.0, screen.1 - taken)
}

enum Bit {
    Text(String, Rgb, bool),
    Icon(char, Rgb),
    Space(i32),
    /// percent, the newest last
    Graph(Vec<u8>),
    Workspaces,
}

const ICON: i32 = 18;
const SLOT: i32 = 26;
const BARS: i32 = 5;

impl Ui {
    /// Whether something of ours has the keyboard to itself.
    pub fn modal(&self) -> bool {
        self.menu.is_some()
    }

    pub fn bar_part(&self, at: (i32, i32)) -> Option<BarPart> {
        self.parts.iter().find(|(r, _)| r.contains(at)).map(|(_, part)| *part)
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

    fn bits(&self, module: Module, wm: &Wm, look: &Look, slots: usize) -> Option<(Vec<Bit>, Option<BarPart>)> {
        use Bit::*;
        let t = &look.theme;
        Some(match module {
            Module::Apps => (vec![Icon('❄', t.accent)], Some(BarPart::Apps)),
            Module::Workspaces if slots > 0 => (vec![Workspaces], None),
            Module::Workspaces => return None,
            // cut to size later, when it is known how much room there is
            Module::Title => (vec![Text(wm.focused().and_then(|id| wm.get(id))?.title(), t.text, false)], None),
            Module::Clock => {
                let format = std::ffi::CString::new(look.clock.as_str()).ok()?;
                (vec![Text(clock(&format), t.text, true)], None)
            }
            Module::Cpu => {
                let now = self.stats.cpu.back().copied().unwrap_or(0);
                (vec![Icon('\u{f0ee0}', t.accent), Space(8), Graph(self.stats.cpu.iter().copied().collect()), Space(8), Text(format!("{now:>3}%"), t.text, false)], None)
            }
            Module::Ram => (vec![Icon('\u{efc5}', t.accent), Space(8), Text(self.stats.ram_text(), t.text, false)], None),
            Module::Volume => {
                let (level, muted) = self.stats.volume?;
                let icon = match level { _ if muted => '\u{f075f}', 0..34 => '\u{f057f}', 34..67 => '\u{f0580}', _ => '\u{f057e}' };
                let text = if muted { "mute".into() } else { format!("{level:>3}%") };
                (vec![Icon(icon, if muted { t.dim } else { t.accent }), Space(8), Text(text, if muted { t.dim } else { t.text }, false)], Some(BarPart::Volume))
            }
            Module::Settings => (vec![Icon('\u{f0493}', t.text)], Some(BarPart::Settings)),
            Module::Power => (vec![Icon('\u{f0425}', t.text)], Some(BarPart::Power)),
            Module::Sharing if self.sharing => (vec![Icon('\u{f0118}', t.alert), Space(8), Text("sharing".into(), t.alert, true)], Some(BarPart::Sharing)),
            Module::Mode if !self.mode.is_empty() => (vec![Icon('\u{f030c}', t.accent), Space(8), Text(fit(&self.mode, 20), t.accent, true)], Some(BarPart::Mode)),
            Module::Sharing | Module::Mode => return None,
            Module::Battery => {
                let (level, charging) = self.stats.battery?;
                let icon = match level { _ if charging => '\u{f0084}', 0..16 => '\u{f0083}', 16..41 => '\u{f007c}', 41..71 => '\u{f007f}', _ => '\u{f0079}' };
                let low = level <= 15 && !charging;
                (vec![Icon(icon, if low { t.alert } else { t.accent }), Space(8), Text(format!("{level:>3}%"), if low { t.alert } else { t.text }, low)], None)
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
        })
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

        let slim = look.bar_style == BarStyle::Slim;
        let (pad, apart, high) = if slim { (8, 0, CH) } else { (11, 6, (strip.size.h - 12).max(CH)) };
        let wide = strip.size.w;
        let margin = if look.bar_style == BarStyle::Pills { (look.gaps / 2).max(4) } else { 4 };
        let slots = Self::slots(wm, look.bar_workspaces as usize, dragging);
        let width = |bit: &Bit| match bit {
            Bit::Text(s, ..) => text_cols(s) * CW,
            Bit::Icon(..) => ICON,
            Bit::Space(n) => *n,
            Bit::Graph(all) => all.len() as i32 * BARS,
            Bit::Workspaces => slots as i32 * SLOT,
        };
        let inside = |m: &Module| if *m == Module::Workspaces { if slim { 0 } else { 3 } } else { pad };
        let mut groups: Vec<Group> = look.modules.iter()
            .map(|group| group.iter().filter_map(|m| Some((*m, self.bits(*m, wm, look, slots)?))).collect())
            .collect();
        // nobody should miss it because their bar is an older one
        for sign in [Module::Mode, Module::Sharing] {
            if !look.modules.iter().flatten().any(|m| *m == sign) && let Some(bits) = self.bits(sign, wm, look, slots) {
                groups[2].insert(0, (sign, bits));
            }
        }
        let whole = |group: &Group| -> i32 {
            group.iter().map(|(m, (bits, _))| bits.iter().map(width).sum::<i32>() + 2 * inside(m) + apart).sum::<i32>() - apart
        };
        // the title gets what is left over
        for i in 0..3 {
            let Some(at) = groups[i].iter().position(|(m, _)| *m == Module::Title) else { continue };
            let title = groups[i].remove(at);
            let own = whole(&groups[i]).max(0);
            let room = match i {
                0 if groups[1].is_empty() => wide - whole(&groups[2]).max(0) - own,
                0 => (wide - whole(&groups[1])) / 2 - own,
                1 => wide / 3 - own,
                _ => wide / 4 - own,
            } - 2 * pad - 3 * apart - margin;
            if let (_, (mut bits, part)) = title && room >= 4 * CW && let Bit::Text(text, ..) = &mut bits[0] {
                *text = fit(text, (room / CW).min(60));
                groups[i].insert(at, (Module::Title, (bits, part)));
            }
        }
        let starts = [margin, (wide - whole(&groups[1])) / 2, wide - margin - whole(&groups[2])];
        let top = (strip.size.h - high) / 2;
        let mut spots = Vec::new();
        for (group, start) in groups.iter().zip(starts) {
            let mut x = start;
            for (module, (bits, part)) in group {
                let w = bits.iter().map(width).sum::<i32>() + 2 * inside(module);
                let spot = px(x, top, w, high);
                spots.push(spot);
                if let Some(part) = part {
                    self.parts.push((spot, *part));
                }
                if *module == Module::Workspaces {
                    let from = x + inside(module);
                    self.parts.extend((0..slots).map(|ws| (px(from + ws as i32 * SLOT, top, SLOT, high), BarPart::Workspace(ws))));
                }
                x += w + apart;
            }
        }
        for (r, _) in &mut self.parts {
            r.loc += strip.loc;
        }
        let on_screen = |r: &Px| Px::new(r.loc + strip.loc, r.size);
        self.spots = spots.iter().map(on_screen).zip(groups.iter().flatten().map(|(m, _)| *m)).collect();
        // a bar away from the edges is a pill itself
        let bend = if look.bar_margin > 0 && !slim { look.radius.min(strip.size.h / 2) } else { 0 };
        let pills = look.bar_style == BarStyle::Pills;

        let t = look.theme;
        let used: Vec<bool> = (0..slots).map(|ws| wm.occupied(ws)).collect();
        let shown: Vec<String> = groups.iter().flatten().flat_map(|(_, (bits, _))| bits).map(|bit| match bit {
            Bit::Text(s, c, _) => format!("{s}{c}"),
            Bit::Icon(ch, c) => format!("{ch}{c}"),
            Bit::Graph(all) => format!("{all:?}"),
            _ => String::new(),
        }).collect();
        let what = (look.stamp, strip.size.w, &shown, wm.ws, (chip * SLOT as f32) as i32, used.as_slice(), hot, glow.map(|(ws, g)| (ws, (g * 50.0) as i32)));
        self.bar.show(what, || {
            let mut c = Canvas::new(strip.size.w, strip.size.h);
            c.strength = look.bar_opacity as f32 / 100.0;
            if !pills {
                c.round(px(0, 0, strip.size.w, strip.size.h), bend, t.surface);
            } else {
                spots.iter().for_each(|spot| c.round(*spot, 8, t.surface));
            }
            c.strength = 1.0;
            let radius = if slim { 4 } else { 8 };
            for ((module, (bits, part)), spot) in groups.iter().flatten().zip(&spots) {
                let lit = part.is_some() && *part == hot;
                if lit {
                    c.round(*spot, radius, t.raised);
                }
                let (mut x, y) = (spot.loc.x + inside(module), strip.size.h / 2 - CH / 2);
                for bit in bits {
                    match bit {
                        Bit::Text(s, colour, bold) => { c.text(fonts, x, y, s, *colour, *bold); }
                        Bit::Icon(ch, colour) => c.icon(fonts, *ch, (x + ICON / 2, strip.size.h / 2), ICON - 2, *colour),
                        Bit::Space(_) => {}
                        Bit::Graph(all) => for (i, percent) in all.iter().enumerate() {
                            let tall = 2 + *percent as i32 * 12 / 100;
                            c.rect(px(x + i as i32 * BARS, y + 17 - tall, BARS - 1, tall), mix(t.accent2, t.accent, *percent as f32 / 60.0));
                        },
                        Bit::Workspaces => {
                            let inset = if slim { 0 } else { 3 };
                            for ws in 0..slots {
                                let slot = px(x + ws as i32 * SLOT, top + inset, SLOT, high - 2 * inset);
                                if hot == Some(BarPart::Workspace(ws)) {
                                    c.round(slot, 6, t.raised);
                                }
                                if let Some((_, much)) = glow.filter(|(at, _)| *at == ws) {
                                    c.round(slot, 6, mix(t.surface, t.accent2, much));
                                }
                            }
                            c.round(px(x + (chip * SLOT as f32).round() as i32, top + inset, SLOT, high - 2 * inset), 6, t.accent);
                            for (ws, used) in used.iter().enumerate() {
                                let (left, number) = (x + ws as i32 * SLOT, look.workspace_letters.chars().nth(ws).map_or(String::new(), String::from));
                                let at = left + (SLOT - text_cols(&number) * CW) / 2;
                                if ws == wm.ws {
                                    c.text(fonts, at, y, &number, ink(t.accent), true);
                                } else if *used {
                                    c.text(fonts, at, y, &number, t.text, false);
                                } else {
                                    c.round(px(left + SLOT / 2 - 2, strip.size.h / 2 - 2, 4, 4), 2, t.dim);
                                }
                            }
                        }
                    }
                    x += width(bit);
                }
            }
            c
        });
        moving
    }

    fn chip_at(&self, now: Duration) -> f32 {
        let (from, to, run) = self.chip;
        lerp(from as f64, to as f64, run.map_or(1.0, |run| run.eased(now))) as f32
    }
}
