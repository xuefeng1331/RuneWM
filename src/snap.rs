//! Where a dragged window goes when it is let go, and the picture of that place while it is still in the air.

use smithay::utils::{Logical, Point};

use crate::{
    art::noise,
    canvas::{Canvas, Picture, Px, px},
    config::{Bar, Look},
    input::Drag,
    motion::{Moves, Run},
    layout::{Dir, MIN_H, MIN_W, Rect, Tree},
    shell::fixed_size,
    state::Rune,
    text::{CH, CW, Fonts, char_cols},
    theme::mix,
    ui::{BarPart, cell_at},
};

/// The parts of the screen's edge a window can be thrown at.
pub const EDGES: [&str; 8] = ["left", "right", "top", "bottom", "topleft", "topright", "bottomleft", "bottomright"];

/// What a window becomes there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Zone {
    Off,
    Maximize,
    /// left, top, width and height in percent of the room there is
    Part([f32; 4]),
}

impl Zone {
    pub fn parse(text: &str) -> Option<Self> {
        match text {
            "off" => return Some(Self::Off),
            "maximize" => return Some(Self::Maximize),
            _ => {}
        }
        let n: Vec<f32> = text.split_whitespace().map(|n| n.trim_end_matches('%').parse().ok()).collect::<Option<_>>()?;
        let part: [f32; 4] = n.try_into().ok()?;
        let [x, y, w, h] = part;
        let inside = |from: f32, len: f32| from >= 0.0 && len >= 5.0 && from + len <= 100.0;
        (inside(x, w) && inside(y, h)).then_some(Self::Part(part))
    }

    pub fn text(self) -> String {
        match self {
            Self::Off => "off".into(),
            Self::Maximize => "maximize".into(),
            Self::Part([x, y, w, h]) => format!("{x} {y} {w} {h}"),
        }
    }

    fn cells(self, area: Rect) -> Option<Rect> {
        let Self::Part([x, y, w, h]) = self else { return None };
        let at = |from: i32, len: i32, percent: f32| from + (len as f32 * percent / 100.0).round() as i32;
        let (left, top) = (at(area.x, area.w, x), at(area.y, area.h, y));
        let (right, bottom) = (at(area.x, area.w, x + w), at(area.y, area.h, y + h));
        Some(Rect::new(left, top, (right - left).max(MIN_W), (bottom - top).max(MIN_H)).clamp_to(area))
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Snap {
    pub on: bool,
    /// pixels from which edges pull at a window
    pub reach: i32,
    /// in the order of `EDGES`
    pub zones: [Zone; 8],
}

impl Default for Snap {
    fn default() -> Self {
        let part = |x, y, w, h| Zone::Part([x, y, w, h]);
        Self {
            on: true, reach: 16,
            zones: [
                part(0.0, 0.0, 50.0, 100.0), part(50.0, 0.0, 50.0, 100.0), Zone::Maximize, part(0.0, 50.0, 100.0, 50.0),
                part(0.0, 0.0, 50.0, 50.0), part(50.0, 0.0, 50.0, 50.0), part(0.0, 50.0, 50.0, 50.0), part(50.0, 50.0, 50.0, 50.0),
            ],
        }
    }
}

/// Where a window would be if it was let go now.
pub enum Landing {
    /// what the tiles would look like, and its own place
    Tiles(Tree, Rect),
    Zone(Rect),
    Maximize(Rect),
}

impl Landing {
    pub fn rect(&self) -> Rect {
        match self {
            Self::Tiles(_, r) | Self::Zone(r) | Self::Maximize(r) => *r,
        }
    }
}

/// Moves a pair of edges onto the nearest line, if one is near enough.
fn pull(from: i32, len: i32, lines: impl Iterator<Item = i32>, reach: i32) -> i32 {
    let ways = lines.flat_map(|line| [line - from, line - from - len]).filter(|way| way.abs() <= reach);
    from + ways.min_by_key(|way| way.abs()).unwrap_or(0)
}

/// The edge of `room` the pointer is thrown at, as a place in `EDGES`. Near a corner it is the corner.
fn edge(at: (i32, i32), room: Px) -> Option<usize> {
    const NEAR: i32 = 8;
    let (right, bottom) = (room.loc.x + room.size.w, room.loc.y + room.size.h);
    let corner = (room.size.w.min(room.size.h) / 6).min(160);
    let near = |deep: i32| (at.0 < room.loc.x + deep, at.0 >= right - deep, at.1 < room.loc.y + deep, at.1 >= bottom - deep);
    let (l, r, t, b) = near(NEAR);
    let (cl, cr, ct, cb) = near(corner);
    let side = l || r || t || b;
    Some(match () {
        _ if !side => return None,
        _ if ct && cl => 4,
        _ if ct && cr => 5,
        _ if cb && cl => 6,
        _ if cb && cr => 7,
        _ if l => 0,
        _ if r => 1,
        _ if t => 2,
        _ => 3,
    })
}

impl Rune {
    /// The other workspace whose number the pointer is on.
    pub fn over_workspace(&self) -> Option<usize> {
        let at = self.pointer.current_location();
        if self.config.look.bar == Bar::Off || self.wm.has_fullscreen() {
            return None;
        }
        match self.ui.bar_part((at.x as i32, at.y as i32)) {
            Some(BarPart::Workspace(to)) if to != self.wm.ws => Some(to),
            _ => None,
        }
    }

    /// Where the window in the air would land.
    pub fn landing(&self) -> Option<Landing> {
        let Some(Drag::Move { id, tiled, moved: true, .. }) = self.drag else { return None };
        if self.over_workspace().is_some() {
            return None;
        }
        let at = self.pointer.current_location();
        let (area, edge) = (self.usable(), edge((at.x as i32, at.y as i32), self.room()).filter(|_| self.config.snap.on));
        if !tiled {
            // one that can't change its size has nothing from a zone
            fixed_size(&self.wm.get(id)?.window).is_none().then_some(())?;
            return self.zone(edge?);
        }
        let tree = &self.wm.trees[self.wm.ws];
        if let Some(side) = edge.and_then(|e| [Dir::Left, Dir::Right, Dir::Up, Dir::Down].get(e).copied()) {
            let mut new = tree.clone();
            if new.insert_beside(id, side, area) {
                new.shape(self.plan(self.wm.ws), area);
                let rect = new.place(id, area)?;
                return Some(Landing::Tiles(new, rect));
            }
        }
        let (x, y) = cell_at(at);
        let target = tree.arrange(area).into_iter().find(|(_, r)| r.contains(x, y));
        let side = target.map(|(_, r)| {
            // which side of the middle, counted in halves of the tile
            let (fx, fy) = ((x - r.x) as f32 / r.w as f32 - 0.5, (y - r.y) as f32 / r.h as f32 - 0.5);
            if fx.abs() > fy.abs() {
                if fx < 0.0 { Dir::Left } else { Dir::Right }
            } else if fy < 0.0 { Dir::Up } else { Dir::Down }
        });
        let mut new = tree.clone();
        new.insert(id, target.map(|t| t.0), side, area).then_some(())?;
        new.shape(self.plan(self.wm.ws), area);
        let rect = new.place(id, area)?;
        Some(Landing::Tiles(new, rect))
    }

    fn zone(&self, edge: usize) -> Option<Landing> {
        let area = self.usable();
        match self.config.snap.zones[edge] {
            Zone::Off => None,
            Zone::Maximize => Some(Landing::Maximize(area)),
            zone => zone.cells(area).map(Landing::Zone),
        }
    }

    pub fn land(&mut self, id: u64, landing: Landing) {
        let ws = self.wm.ws;
        let Some(win) = self.wm.get_mut(id) else { return };
        match landing {
            Landing::Tiles(tree, _) => {
                (win.floating, win.top) = (false, false);
                self.wm.trees[ws] = tree;
            }
            Landing::Maximize(_) => win.maximized = true,
            Landing::Zone(rect) => {
                win.maximized = false;
                if win.unsnapped.is_none() {
                    win.unsnapped = win.float_rect.map(|r| (r, win.slack));
                }
                (win.float_rect, win.slack) = (Some(rect), (0, 0));
            }
        }
    }

    /// Edges of the screen and of other windows pull at a floating window that is dragged past them.
    pub fn magnets(&self, id: u64, at: Point<i32, Logical>, (w, h): (i32, i32)) -> Point<i32, Logical> {
        let Some(reach) = Some(self.config.snap.reach).filter(|reach| self.config.snap.on && *reach > 0) else { return at };
        let room = self.room();
        let others: Vec<Px> = self.wm.visible().iter().filter(|w| w.id != id && !w.fullscreen)
            .map(|w| px(w.rect.x * CW, w.rect.y * CH, w.rect.w * CW, w.rect.h * CH)).collect();
        // a window at the other end of the screen has nothing to do with it
        let beside = |r: &&Px| r.loc.y < at.y + h + reach && at.y < r.loc.y + r.size.h + reach;
        let above = |r: &&Px| r.loc.x < at.x + w + reach && at.x < r.loc.x + r.size.w + reach;
        let all = || std::iter::once(&room).chain(&others);
        let x = pull(at.x, w, all().filter(beside).flat_map(|r| [r.loc.x, r.loc.x + r.size.w]), reach);
        let y = pull(at.y, h, all().filter(above).flat_map(|r| [r.loc.y, r.loc.y + r.size.h]), reach);
        (x, y).into()
    }

    /// The same from the keyboard. A second time takes it back.
    pub fn snap_to(&mut self, id: u64, edge: usize) {
        let area = self.usable();
        let Some(win) = self.wm.get_mut(id).filter(|w| !w.fullscreen) else { return };
        if !win.floating {
            let ws = win.ws;
            win.maximized = false;
            let Some(side) = [Dir::Left, Dir::Right, Dir::Up, Dir::Down].get(edge).copied() else { return };
            let mut tree = self.wm.trees[ws].clone();
            tree.remove(id);
            if tree.insert_beside(id, side, area) {
                self.wm.trees[ws] = tree;
            }
        } else if fixed_size(&win.window).is_none() && let Some(landing) = self.zone(edge) {
            let win = self.wm.get_mut(id).unwrap();
            let there = match landing {
                Landing::Maximize(_) => win.maximized,
                // the app may have taken a bit less than it was given
                _ => !win.maximized && win.unsnapped.is_some() && win.float_rect.is_some_and(|r| {
                    let zone = landing.rect();
                    (r.x, r.y) == (zone.x, zone.y) && (zone.w - r.w).abs() < 4 && (zone.h - r.h).abs() < 3
                }),
            };
            if there {
                win.maximized = false;
                if let Some((rect, slack)) = win.unsnapped.take() {
                    (win.float_rect, win.slack) = (Some(rect), slack);
                }
            } else {
                self.land(id, landing);
            }
        }
        self.arrange();
    }
}

/// The picture of the place, while a window is on its way there.
pub struct Preview {
    pub picture: Picture,
    pub moves: Moves,
    pub came: Run,
    /// it was let go
    pub going: Option<Run>,
}

/// An empty pane with runes along its edge.
pub fn preview(size: (i32, i32), look: &Look, fonts: &mut Fonts) -> Canvas {
    let (w, h) = size;
    let (t, gap) = (&look.theme, look.gaps / 2);
    let pane = px(gap, gap, w - 2 * gap, h - 2 * gap);
    let mut c = Canvas::new(w, h);
    c.ring(pane, crate::frame::radius(look), 2, |x, y| mix(t.accent, t.accent2, (x + y) as f32 / (w + h) as f32));
    let letters = look.magic();
    let step = letters.iter().map(|ch| char_cols(*ch)).max().unwrap_or(1);
    let (cols, rows) = ((pane.size.w - 2 * CW) / CW, (pane.size.h - CH) / CH);
    let (left, top) = (pane.loc.x + (pane.size.w - cols * CW) / 2, pane.loc.y + (pane.size.h - rows * CH) / 2);
    for y in 0..rows {
        for x in (0..cols - step + 1).step_by(step as usize) {
            // thick at the edge, and gone a few letters in
            let deep = x.min(cols - 1 - x).min(2 * y.min(rows - 1 - y));
            let strength = 0.75 - deep as f32 * 0.11;
            if strength > 0.0 && noise(x, y, 5) < 0.62 {
                let ch = letters[(noise(x, y, 6) * letters.len() as f32) as usize % letters.len()];
                c.strength = strength;
                c.text(fonts, left + x * CW, top + y * CH, &ch.to_string(), t.accent, false);
            }
        }
    }
    c
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zones() {
        let area = Rect::new(0, 2, 192, 52);
        assert_eq!(Zone::parse("0 0 50 100").unwrap().cells(area), Some(Rect::new(0, 2, 96, 52)));
        assert_eq!(Zone::parse("50% 50% 50% 50%").unwrap().cells(area), Some(Rect::new(96, 28, 96, 26)));
        assert_eq!(Zone::parse("0 0 33.3 100").unwrap().text(), "0 0 33.3 100");
        // even the smallest one leaves a window that can be used
        assert_eq!(Zone::parse("95 95 5 5").unwrap().cells(area), Some(Rect::new(180, 50, 12, 4)));
        assert_eq!((Zone::parse("off"), Zone::parse("maximize")), (Some(Zone::Off), Some(Zone::Maximize)));
        for bad in ["", "0 0 50", "0 0 50 101", "60 0 50 50", "-1 0 50 50", "a b c d", "0 0 0 50", "0 0 NaN 50"] {
            assert_eq!(Zone::parse(bad), None, "{bad}");
        }
    }

    #[test]
    fn edges_and_corners() {
        let room = px(0, 40, 1920, 1040);
        let at = |x, y| edge((x, y), room).map(|e| EDGES[e]);
        assert_eq!((at(0, 500), at(1919, 500), at(900, 10), at(900, 1079)), (Some("left"), Some("right"), Some("top"), Some("bottom")));
        assert_eq!((at(0, 60), at(1900, 41), at(0, 1000), at(1919, 1079)), (Some("topleft"), Some("topright"), Some("bottomleft"), Some("bottomright")));
        assert_eq!((at(900, 500), at(60, 100), at(9, 500)), (None, None, None));
    }

    #[test]
    fn magnets_pull_to_the_nearest() {
        let lines = || [0, 500, 1920].into_iter();
        assert_eq!((pull(12, 300, lines(), 16), pull(17, 300, lines(), 16)), (0, 17));
        assert_eq!((pull(195, 300, lines(), 16), pull(1630, 300, lines(), 16)), (200, 1620));
        assert_eq!(pull(490, 300, lines(), 0), 490);
    }
}
