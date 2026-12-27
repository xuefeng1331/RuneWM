//! What the WM itself draws: window frames, the bar, the wallpaper.

use std::ops::Range;

use smithay::utils::{Logical, Point};

use crate::{
    art::landscape,
    layout::Rect,
    menu::Menu,
    notes::Note,
    shell::{WORKSPACES, Win, Wm},
    stats::{Stats, clock},
    text::{CH, CW, Fonts, Grid, Panel, Style, fit, text_cols},
};

pub mod theme {
    use crate::text::Rgb;
    pub const BG: Rgb = 0x0b0e14;
    pub const BAR: Rgb = 0x111722;
    pub const TEXT: Rgb = 0xc8d3e0;
    pub const DIM: Rgb = 0x5a6780;
    pub const ICE: Rgb = 0x9fd8ff;
    pub const WARM: Rgb = 0xffb38a;
}
use theme::*;

const BUTTONS: &str = "[_][+][x]";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Part {
    Title,
    Minimize,
    Maximize,
    Close,
    /// left, right, bottom
    Edge { left: bool, right: bool, bottom: bool },
}

/// Which part of a window's frame a cell is, if any.
pub fn frame_part(r: Rect, x: i32, y: i32) -> Option<Part> {
    if !r.contains(x, y) || r.inner().contains(x, y) {
        return None;
    }
    let (from_right, top) = (r.x + r.w - 1 - x, y == r.y);
    Some(match from_right {
        // ...[_][+][x]╗
        1..=3 if top => Part::Close,
        4..=6 if top => Part::Maximize,
        7..=9 if top => Part::Minimize,
        _ if top => Part::Title,
        _ => {
            let bottom = y == r.y + r.h - 1;
            // the corners take a few cells so they can be hit
            let (left, right) = if bottom { (x < r.x + 3, from_right < 3) } else { (x == r.x, from_right == 0) };
            Part::Edge { left, right, bottom }
        }
    })
}

/// Draws a frame's four sides.
pub fn draw_frame(win: &mut Win, focused: bool, hot: Option<Part>, fonts: &mut Fonts) {
    let title = win.title();
    let r = win.rect;
    let line = Style::new(if focused { ICE } else { DIM }, BG);
    let row = |ends: [char; 2]| {
        let mut g = Grid::new(r.w, 1, line);
        g.fill(0, 0, r.w, 1, if focused { '═' } else { '─' }, line);
        g.put(0, 0, ends[0], line);
        g.put(r.w - 1, 0, ends[1], line);
        g
    };
    let bottom_row = row(if focused { ['╚', '╝'] } else { ['└', '┘'] });
    let mut top_row = row(if focused { ['╔', '╗'] } else { ['┌', '┐'] });
    let button = |part| if hot == Some(part) { Style::new(BG, if part == Part::Close { WARM } else { ICE }) } else { line };
    let at = r.w - 1 - text_cols(BUTTONS);
    for (i, part) in [Part::Minimize, Part::Maximize, Part::Close].into_iter().enumerate() {
        top_row.text(at + i as i32 * 3, 0, &BUTTONS[i * 3..i * 3 + 3], button(part));
    }
    let room = at - 2 - 4;
    if room > 2 {
        let title = fit(&title, room);
        let x = top_row.text(2, 0, "[ ", line);
        let x = top_row.text(x, 0, &title, if focused { Style::new(TEXT, BG).bold() } else { line });
        top_row.text(x, 0, " ]", line);
    }
    let side = {
        let mut g = Grid::new(1, r.h - 2, line);
        g.fill(0, 0, 1, r.h - 2, if focused { '║' } else { '│' }, line);
        g
    };
    let [top, bottom, left, right] = &mut win.frame;
    top.update(top_row, fonts);
    bottom.update(bottom_row, fonts);
    left.update(side.clone(), fonts);
    right.update(side, fonts);
}

pub fn frame_places(r: Rect) -> [(i32, i32); 4] {
    [(r.x, r.y), (r.x, r.y + r.h - 1), (r.x, r.y + 1), (r.x + r.w - 1, r.y + 1)]
}

/// Things in the bar that do something.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BarPart {
    Apps,
    Workspace(usize),
    Volume,
    Power,
}

pub struct Ui {
    pub bar: Panel,
    /// where each part of the bar was drawn
    pub parts: Vec<(Range<i32>, BarPart)>,
    pub wallpaper: Panel,
    pub menu: Option<Menu>,
    pub notes: Vec<Note>,
    pub stats: Stats,
}

impl Default for Ui {
    fn default() -> Self {
        Self { bar: Panel::new(), parts: Vec::new(), wallpaper: Panel::new(), menu: None, notes: Vec::new(), stats: Stats::default() }
    }
}

pub fn cell_at(at: Point<f64, Logical>) -> (i32, i32) {
    ((at.x / CW as f64).floor() as i32, (at.y / CH as f64).floor() as i32)
}

impl Ui {
    /// Whether something of ours has the keyboard to itself.
    pub fn modal(&self) -> bool {
        self.menu.is_some()
    }

    pub fn bar_part(&self, x: i32) -> Option<BarPart> {
        self.parts.iter().find(|(cols, _)| cols.contains(&x)).map(|(_, part)| *part)
    }

    pub fn draw(&mut self, wm: &Wm, (cols, rows): (i32, i32), hot: Option<BarPart>, fonts: &mut Fonts) {
        let have = self.wallpaper.grid();
        if (have.w, have.h) != (cols, rows) {
            self.wallpaper.update(landscape(cols, rows), fonts);
        }
        self.draw_bar(wm, cols, hot, fonts);
        if let Some(menu) = &mut self.menu {
            menu.draw(fonts);
        }
    }

    fn draw_bar(&mut self, wm: &Wm, cols: i32, hot: Option<BarPart>, fonts: &mut Fonts) {
        let (plain, dim) = (Style::new(TEXT, BAR), Style::new(DIM, BAR));
        let mut g = Grid::new(cols, 1, plain);
        self.parts.clear();
        let mut part = |g: &mut Grid, x: i32, text: &str, style: Style, part: BarPart| {
            let style = if hot == Some(part) { Style::new(BG, ICE) } else { style };
            let end = g.text(x, 0, text, style);
            self.parts.push((x..end, part));
            end
        };

        let mut x = part(&mut g, 0, " ❄ ", Style::new(ICE, BAR), BarPart::Apps);
        for ws in 0..WORKSPACES {
            let style = if ws == wm.ws {
                Style::new(BAR, ICE).bold()
            } else if wm.occupied(ws) {
                plain
            } else {
                dim
            };
            x = part(&mut g, x, &format!(" {} ", (ws + 1) % 10), style, BarPart::Workspace(ws));
        }
        let left = g.text(x, 0, " │ ", dim);

        // from the right edge inwards
        let mut end = cols - 3;
        part(&mut g, end, " ⏻ ", plain, BarPart::Power);
        let mut before = |g: &mut Grid, text: &str| {
            end -= 3;
            g.text(end, 0, " │ ", dim);
            end -= text_cols(text);
            end
        };
        let time = clock(c"%a %d %b  %H:%M");
        let x = before(&mut g, &time);
        g.text(x, 0, &time, plain.bold());
        if let Some((level, muted)) = self.stats.volume {
            let text = if muted { "vol mute".into() } else { format!("vol {level:>3}%") };
            let x = before(&mut g, &text);
            part(&mut g, x, &text, if muted { dim } else { plain }, BarPart::Volume);
        }
        let ram = format!("ram {:.1}G", self.stats.ram_gib);
        let x = before(&mut g, &ram);
        g.text(x, 0, &ram, plain);
        if let Some(now) = self.stats.cpu.back() {
            let graph: String = self.stats.cpu.iter().map(|p| char::from_u32('▁' as u32 + *p as u32 * 7 / 100).unwrap()).collect();
            let text = format!("cpu {graph:>8} {now:>3}%");
            let x = before(&mut g, &text);
            let x = g.text(x, 0, "cpu ", plain);
            let x = g.text(x, 0, &format!("{graph:>8}"), Style::new(ICE, BAR));
            g.text(x, 0, &format!(" {now:>3}%"), plain);
        }
        let room = end - 3 - left;
        if room > 4 && let Some(win) = wm.focused().and_then(|id| wm.get(id)) {
            g.text(left, 0, &fit(&win.title(), room), plain);
        }
        self.bar.update(g, fonts);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frame_parts_match_what_is_drawn() {
        let r = Rect::new(10, 5, 40, 10);
        // the columns the buttons are drawn at
        let at = r.x + r.w - 1 - 9;
        for (i, want) in [Part::Minimize, Part::Maximize, Part::Close].into_iter().enumerate() {
            for c in 0..3 {
                assert_eq!(frame_part(r, at + i as i32 * 3 + c, 5), Some(want));
            }
        }
        assert_eq!(frame_part(r, 12, 5), Some(Part::Title));
        assert_eq!(frame_part(r, 11, 6), None);
        assert_eq!(frame_part(r, 9, 6), None);
        assert_eq!(frame_part(r, 10, 8), Some(Part::Edge { left: true, right: false, bottom: false }));
        assert_eq!(frame_part(r, 49, 14), Some(Part::Edge { left: false, right: true, bottom: true }));
        assert_eq!(frame_part(r, 30, 14), Some(Part::Edge { left: false, right: false, bottom: true }));
    }
}
