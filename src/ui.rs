//! What the WM itself draws: window frames, the bar, the wallpaper.

use smithay::utils::{Logical, Point};

use crate::{
    layout::Rect,
    shell::{WORKSPACES, Win, Wm},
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

pub struct Ui {
    pub bar: Panel,
    pub wallpaper: Panel,
}

impl Default for Ui {
    fn default() -> Self {
        Self { bar: Panel::new(), wallpaper: Panel::new() }
    }
}

pub fn cell_at(at: Point<f64, Logical>) -> (i32, i32) {
    ((at.x / CW as f64).floor() as i32, (at.y / CH as f64).floor() as i32)
}

impl Ui {
    /// Whether something of ours has the keyboard to itself.
    pub fn modal(&self) -> bool {
        false
    }

    pub fn draw(&mut self, wm: &Wm, cols: i32, rows: i32, fonts: &mut Fonts) {
        let base = Style::new(TEXT, BAR);
        let mut bar = Grid::new(cols, 1, base);
        for ws in 0..WORKSPACES {
            let style = if ws == wm.ws {
                Style::new(BAR, ICE).bold()
            } else if wm.occupied(ws) {
                Style::new(TEXT, BAR)
            } else {
                Style::new(DIM, BAR)
            };
            bar.text(ws as i32 * 3, 0, &format!(" {} ", (ws + 1) % 10), style);
        }
        self.bar.update(bar, fonts);
        let ground = Style::new(DIM, BG);
        self.wallpaper.update(Grid::new(cols, rows, ground), fonts);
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
