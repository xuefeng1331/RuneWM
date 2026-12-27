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
    text::{CH, CW, Fonts, Grid, Panel, Rgb, fit, text_cols},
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
    /// the chip on the current workspace: where it came from, where it goes
    chip: (f32, usize, Option<Run>),
    pub wallpaper: Panel,
    /// a picture turned into letters, once it is ready
    pub paper: Option<Grid>,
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
    pub says: Vec<String>,
    /// somebody sees the screen, or a part of it
    pub sharing: bool,
}

impl Default for Ui {
    fn default() -> Self {
        Self {
            bar: Picture::default(), parts: Vec::new(), chip: (0.0, 0, None), wallpaper: Panel::new(), paper: None, paper_of: None,
            paper_key: None, intro: None, shade: Id::new(), under: Id::new(), tint: Id::new(), preview: None, pane: Id::new(),
            snow: Snow::default(), menu: None, menu_gone: None, notes: Vec::new(), notes_gone: Vec::new(), stats: Stats::default(), says: Vec::new(), sharing: false,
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
        _ => 2 * CH,
    };
    px(0, if look.bar == Bar::Bottom { screen.1 - h } else { 0 }, screen.0, h)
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

    /// How many workspaces the bar shows: the first few, and all up to the last one in use.
    fn slots(wm: &Wm, all: bool) -> usize {
        if all { return WORKSPACES }
        (0..WORKSPACES).rev().find(|ws| *ws == wm.ws || wm.occupied(*ws)).map_or(5, |ws| (ws + 1).max(5))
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
                let now = *self.stats.cpu.back()?;
                (vec![Icon('\u{f0ee0}', t.accent), Space(8), Graph(self.stats.cpu.iter().copied().collect()), Space(8), Text(format!("{now:>2}%"), t.text, false)], None)
            }
            Module::Ram => (vec![Icon('\u{efc5}', t.accent), Space(8), Text(format!("{:.1}G", self.stats.ram_gib), t.text, false)], None),
            Module::Volume => {
                let (level, muted) = self.stats.volume?;
                let icon = match level { _ if muted => '\u{f075f}', 0..34 => '\u{f057f}', 34..67 => '\u{f0580}', _ => '\u{f057e}' };
                let text = if muted { "mute".into() } else { format!("{level:>2}%") };
                (vec![Icon(icon, if muted { t.dim } else { t.accent }), Space(8), Text(text, if muted { t.dim } else { t.text }, false)], Some(BarPart::Volume))
            }
            Module::Settings => (vec![Icon('\u{f0493}', t.text)], Some(BarPart::Settings)),
            Module::Power => (vec![Icon('\u{f0425}', t.text)], Some(BarPart::Power)),
            Module::Sharing if self.sharing => (vec![Icon('\u{f0118}', t.alert), Space(8), Text("sharing".into(), t.alert, true)], Some(BarPart::Sharing)),
            Module::Sharing => return None,
            Module::Own(i) => {
                let says = &self.says.get(i).filter(|s| !s.is_empty())?;
                (vec![Text(fit(says, 40), t.text, false)], (!look.own[i].click.is_empty()).then_some(BarPart::Own(i)))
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
        let moving = self.chip.2.is_some_and(|run| !run.over(now));

        let slim = look.bar_style == BarStyle::Slim;
        let (pad, apart, high) = if slim { (8, 0, CH) } else { (11, 6, 28) };
        let margin = if look.bar_style == BarStyle::Pills { (look.gaps / 2).max(4) } else { 4 };
        let slots = Self::slots(wm, dragging);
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
        if !look.modules.iter().flatten().any(|m| *m == Module::Sharing) && let Some(bits) = self.bits(Module::Sharing, wm, look, slots) {
            groups[2].insert(0, (Module::Sharing, bits));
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
                0 if groups[1].is_empty() => screen.0 - whole(&groups[2]).max(0) - own,
                0 => (screen.0 - whole(&groups[1])) / 2 - own,
                1 => screen.0 / 3 - own,
                _ => screen.0 / 4 - own,
            } - 2 * pad - 3 * apart - margin;
            if let (_, (mut bits, part)) = title && room >= 4 * CW && let Bit::Text(text, ..) = &mut bits[0] {
                *text = fit(text, (room / CW).min(60));
                groups[i].insert(at, (Module::Title, (bits, part)));
            }
        }
        let starts = [margin, (screen.0 - whole(&groups[1])) / 2, screen.0 - margin - whole(&groups[2])];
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
            r.loc.y += strip.loc.y;
        }

        let t = look.theme;
        let used: Vec<bool> = (0..slots).map(|ws| wm.occupied(ws)).collect();
        let shown: Vec<String> = groups.iter().flatten().flat_map(|(_, (bits, _))| bits).map(|bit| match bit {
            Bit::Text(s, c, _) => format!("{s}{c}"),
            Bit::Icon(ch, c) => format!("{ch}{c}"),
            Bit::Graph(all) => format!("{all:?}"),
            _ => String::new(),
        }).collect();
        let what = (look.stamp, strip.size.w, &shown, wm.ws, (chip * SLOT as f32) as i32, used.as_slice(), hot);
        self.bar.show(what, || {
            let mut c = Canvas::new(strip.size.w, strip.size.h);
            if look.bar_style != BarStyle::Pills {
                c.rect(px(0, 0, strip.size.w, strip.size.h), t.surface);
            }
            let radius = if slim { 4 } else { 8 };
            for ((module, (bits, part)), spot) in groups.iter().flatten().zip(&spots) {
                let lit = part.is_some() && *part == hot;
                if lit || look.bar_style == BarStyle::Pills {
                    c.round(*spot, radius, if lit { t.raised } else { t.surface });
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
                                if hot == Some(BarPart::Workspace(ws)) {
                                    c.round(px(x + ws as i32 * SLOT, top + inset, SLOT, high - 2 * inset), 6, t.raised);
                                }
                            }
                            c.round(px(x + (chip * SLOT as f32).round() as i32, top + inset, SLOT, high - 2 * inset), 6, t.accent);
                            for (ws, used) in used.iter().enumerate() {
                                let (left, number) = (x + ws as i32 * SLOT, ((ws + 1) % 10).to_string());
                                let at = left + (SLOT - CW) / 2;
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
