//! All workspaces at once, as small screens with their windows on them. It opens out of the workspace that is there, and
//! closes into the one that is picked.

use std::time::Duration;

use smithay::{
    backend::renderer::{element::{Id, memory::MemoryRenderBuffer}, gles::GlesRenderer},
    input::keyboard::Keysym,
    utils::{Logical, Point, Rectangle, Size},
};

use crate::{
    canvas::{Canvas, Picture, Px, px},
    config::{Look, Overview, OverviewShows},
    frame,
    motion::{Fx, Run, Shot},
    render::{Elem, Pen, between, picture, solid, squeeze},
    shell::{WORKSPACES, Wm},
    state::Rune,
    text::{CH, CW, Fonts, fit, text_cols},
    theme::mix,
};

/// The small picture of one workspace.
struct Small {
    ws: usize,
    /// where it is when all of them can be seen
    area: Px,
    label: Picture,
    names: Picture,
    shot: Option<Shot>,
    /// the picture is as big as the screen
    full: bool,
    /// something in there has changed
    stale: bool,
}

/// What the mouse took hold of.
struct Grab {
    id: Option<u64>,
    ws: usize,
    from: Point<i32, Logical>,
    moved: bool,
}

pub struct Map {
    all: Vec<Small>,
    run: Run,
    /// how far open it was when it started to move, and where it goes: 0 is a workspace as it is, 1 is all of them
    from: f32,
    to: f32,
    /// how far open fingers hold it
    pub hand: Option<f32>,
    /// the workspace it comes out of or goes into
    around: usize,
    /// what Enter would take: a workspace, and one of its windows
    pub picked: (usize, Option<u64>),
    grab: Option<Grab>,
    label: Picture,
    /// around a workspace, and around the picked one
    frames: [Picture; 2],
    ids: [Id; 7],
}

/// `count` small screens in a room, as big as they can be, and in as many columns as asked for (0 is what fits best).
/// `rim` is what the frame around each takes: on the sides, above and below. With `letters` they are whole letters big.
fn places(count: usize, screen: Size<i32, Logical>, room: Px, gap: i32, columns: i32, rim: (i32, i32, i32), letters: bool) -> Vec<Px> {
    let count = count.max(1) as i32;
    let size = |cols: i32| {
        let rows = (count + cols - 1) / cols;
        let (w, h) = ((room.size.w - gap * (cols + 1)) / cols - 2 * rim.0, (room.size.h - gap * (rows + 1)) / rows - rim.1 - rim.2);
        w.min(h * screen.w / screen.h.max(1)).max(16)
    };
    let cols = if columns > 0 { columns.min(count) } else { (1..=count).max_by_key(|cols| (size(*cols), -cols)).unwrap() };
    let (most, rows) = (size(cols), (count + cols - 1) / cols);
    let high = |w: i32| (w * screen.h / screen.w.max(1)).max(9);
    let (mut w, mut h) = (most, high(most));
    if letters && w > 24 * CW {
        // the size with the shape of the screen that is nearly right in both directions
        w = (w / CW - 12..=w / CW).map(|cols| cols * CW).min_by_key(|w| { let over = high(*w) % CH; (over.min(CH - over + (high(*w) + CH > high(most)) as i32 * CH), -w) }).unwrap_or(w);
        h = (high(w) + CH / 2) / CH * CH;
    }
    let (wide, tall) = (w + 2 * rim.0 + gap, h + rim.1 + rim.2 + gap);
    let top = room.loc.y + (room.size.h - rows * tall + gap) / 2;
    (0..count).map(|i| {
        let (col, row) = (i % cols, i / cols);
        // the last row is in the middle, too
        let here = if row == rows - 1 { count - row * cols } else { cols };
        let left = room.loc.x + (room.size.w - here * wide + gap) / 2;
        px(left + col * wide + rim.0, top + row * tall + rim.1, w, h)
    }).collect()
}

impl Map {
    /// The small pictures are gone.
    pub fn forget(&mut self) {
        self.all.iter_mut().for_each(|s| (s.shot, s.stale) = (None, true));
    }

    fn new(wm: &Wm, set: &Overview, usual: usize, screen: Size<i32, Logical>, room: Px, look: &Look, run: Run) -> Self {
        let last = (0..WORKSPACES).rev().find(|ws| wm.occupied(*ws)).unwrap_or(0);
        // with an empty one at the end, to put something there
        let count = (last + 2).max(usual).max(wm.ws + 1).min(WORKSPACES);
        let shown: Vec<usize> = (0..count).filter(|ws| set.empty || *ws == wm.ws || wm.occupied(*ws)).collect();
        let areas = places(shown.len(), screen, room, set.gap, set.columns, rim(look), look.frame.written());
        let all = shown.into_iter().zip(areas).map(|(ws, area)| Small {
            ws, area, label: Picture::default(), names: Picture::default(), shot: None, full: false, stale: true,
        }).collect();
        Self {
            all, run, from: 0.0, to: 1.0, hand: None, around: wm.ws, picked: (wm.ws, wm.front()), grab: None, label: Picture::default(), frames: Default::default(),
            ids: std::array::from_fn(|_| Id::new()),
        }
    }

    fn at(&self, now: Duration) -> f32 {
        self.hand.unwrap_or_else(|| self.from + (self.to - self.from) * self.run.eased(now))
    }

    pub fn open(&self) -> bool {
        self.to > 0.0
    }

    pub fn over(&self, now: Duration) -> bool {
        !self.open() && self.run.over(now)
    }

    fn moving(&self, now: Duration) -> bool {
        self.hand.is_some() || !self.run.over(now)
    }

    pub fn turn(&mut self, to: f32, run: Run, now: Duration) {
        (self.from, self.to, self.run, self.hand) = (self.at(now), to, run, None);
    }

    pub fn changed(&mut self, ws: Option<usize>) {
        self.all.iter_mut().filter(|s| ws.is_none_or(|ws| ws == s.ws)).for_each(|s| s.stale = true);
    }

    /// The part of the grid that fills the screen now.
    fn camera(&self, now: Duration, screen: Px) -> Px {
        let from = self.all.iter().find(|s| s.ws == self.around).map_or(screen, |s| s.area);
        between(from, screen, self.at(now))
    }

    /// The workspace at a place, and the window that is seen there.
    pub fn under(&self, at: Point<i32, Logical>, wm: &Wm, screen: Size<i32, Logical>, look: &Look) -> Option<(usize, Option<u64>)> {
        let here = self.all.iter().find(|s| s.area.contains(at))?;
        let window = windows(wm, here.ws, screen, look).into_iter().find(|(_, r)| squeeze(*r, Rectangle::from_size(screen), here.area).contains(at));
        Some((here.ws, window.map(|(id, _)| id)))
    }

    /// For tests and scripts: where everything is, once it has opened.
    pub fn says(&self, wm: &Wm, screen: Size<i32, Logical>, look: &Look) -> String {
        let mut out = format!("map {} {} {}\n", self.open(), self.picked.0 + 1, self.picked.1.unwrap_or(0));
        for small in &self.all {
            let mut line = |name: String, r: Px| out += &format!("{name} {} {} {} {}\n", r.loc.x, r.loc.y, r.size.w, r.size.h);
            line(format!("map-ws{}", small.ws + 1), small.area);
            for (id, r) in windows(wm, small.ws, screen, look) {
                line(format!("map-win{id}"), squeeze(r, Rectangle::from_size(screen), small.area));
            }
        }
        out
    }

    /// The workspace beside the picked one, by columns and rows.
    fn beside(&self, dx: i32, dy: i32) -> usize {
        let middle = |r: Px| (2 * r.loc.x + r.size.w, 2 * r.loc.y + r.size.h);
        let Some(here) = self.all.iter().find(|s| s.ws == self.picked.0) else { return self.around };
        let (x, y) = middle(here.area);
        let ahead = |s: &&Small| {
            let (ox, oy) = middle(s.area);
            if dx != 0 { oy == y && (ox - x).signum() == dx } else { (oy - y).signum() == dy }
        };
        self.all.iter().filter(ahead).min_by_key(|s| { let (ox, oy) = middle(s.area); (oy - y).abs() * 4 + (ox - x).abs() }).map_or(here.ws, |s| s.ws)
    }
}

/// What the frame of a small screen takes on each side, above and below. Its number is above it.
fn rim(look: &Look) -> (i32, i32, i32) {
    if look.frame.written() { (CW, CH, CH) } else { let line = frame::width(look) + 2; (line, CH, line) }
}

/// The windows of a workspace as they are on the screen, front to back, without the gaps around them.
fn windows(wm: &Wm, ws: usize, screen: Size<i32, Logical>, look: &Look) -> Vec<(u64, Px)> {
    wm.stack(ws, false).into_iter().filter(|w| w.bare.is_none()).map(|w| {
        let area = w.area(screen);
        let seen = frame::whole(w.look(look), area.size.w, area.size.h);
        let seen = if w.fullscreen { Rectangle::from_size(screen) } else { Px::new(area.loc + seen.loc, seen.size) };
        (w.id, seen)
    }).collect()
}

/// A workspace in letters: a box for each window, with its name.
fn names(wm: &Wm, ws: usize, picked: Option<u64>, area: Px, screen: Size<i32, Logical>, look: &Look, fonts: &mut Fonts) -> Canvas {
    let t = &look.theme;
    let mut c = Canvas::new(area.size.w, area.size.h);
    for (id, r) in windows(wm, ws, screen, look).into_iter().rev() {
        let r = squeeze(r, Rectangle::from_size(screen), Rectangle::from_size(area.size));
        // on whole letters
        let whole = |from: i32, len: i32, cell: i32, room: i32, least: i32| {
            let (first, last) = ((from + cell / 2).div_euclid(cell), ((from + len + cell / 2).div_euclid(cell)).min(room / cell));
            (first.min(last - least) * cell, (last - first).max(least))
        };
        let ((x, cols), (y, rows)) = (whole(r.loc.x, r.size.w, CW, area.size.w, 3), whole(r.loc.y, r.size.h, CH, area.size.h, 2));
        let ink = if picked == Some(id) { t.accent } else { t.dim };
        c.rect(px(x, y, cols * CW, rows * CH), t.surface);
        for row in 0..rows {
            let line: String = match row {
                0 => format!("┌{}┐", "─".repeat(cols as usize - 2)),
                _ if row == rows - 1 => format!("└{}┘", "─".repeat(cols as usize - 2)),
                _ => format!("│{}│", " ".repeat(cols as usize - 2)),
            };
            c.text(fonts, x, y + row * CH, &line, ink, false);
        }
        if let Some(win) = wm.get(id) {
            let name = fit(&win.name(look), cols - 2);
            c.text(fonts, x + (cols - text_cols(&name)) / 2 * CW, y + (rows - 1) / 2 * CH, &name, if picked == Some(id) { t.text } else { t.dim }, picked == Some(id));
        }
    }
    c
}

/// Half as big again and again, until it is near the size it is shown in. Shrunk in one go it would flicker.
pub fn shrink(fx: &Fx, renderer: &mut GlesRenderer, mut shot: Shot, to: Size<i32, Logical>) -> Option<Shot> {
    while shot.size().w >= 2 * to.w {
        let half: Size<i32, Logical> = (shot.size().w / 2, shot.size().h / 2).into();
        shot = fx.paint(renderer, half, (half.w, half.h).into(), &[fx.plain(&shot, Rectangle::from_size(half), 1.0, None)], None)?.0;
    }
    Some(shot)
}

impl Pen<'_> {
    /// A workspace with all of its windows, as big as the screen.
    fn workspace(&mut self, wm: &mut Wm, ws: usize) -> Option<Shot> {
        let (mut here, mut below) = (Vec::new(), Vec::new());
        let ids: Vec<u64> = wm.stack(ws, false).iter().map(|w| w.id).collect();
        let tabs = wm.tabs(ws, self.look);
        for id in ids {
            let Some(win) = wm.get_mut(id) else { continue };
            win.tabs = if tabs.iter().any(|(tab, _)| *tab == id) { tabs.clone() } else { Default::default() };
            self.window(win, Point::default(), None, &mut here, &mut below);
        }
        here.append(&mut below);
        self.fx.shoot(self.renderer, self.screen, here, None, None)
    }

    /// All of it, front to back, over the whole screen. Returns whether it is still moving.
    pub fn map(&mut self, map: &mut Map, wm: &mut Wm, paper: Option<&MemoryRenderBuffer>, whole_paper: Size<i32, Logical>, set: &Overview, out: &mut Vec<Elem>) -> bool {
        let (now, look, t) = (self.now, self.look, &self.look.theme);
        let screen = Rectangle::from_size(self.screen);
        let (camera, moving) = (map.camera(now, screen), map.moving(now));
        let there = |r: Px| squeeze(r, camera, screen);
        let (picked, around) = (map.picked, map.around);
        let dragged = map.grab.as_ref().filter(|g| g.moved).and_then(|g| Some((g.id?, g.ws)));
        let (mut top, mut cells) = (Vec::new(), Vec::new());
        let ids = map.ids.clone();
        let line = |r: Px, wide: i32, out: &mut Vec<Elem>| {
            let sides = [px(r.loc.x, r.loc.y, r.size.w, wide), px(r.loc.x, r.loc.y + r.size.h - wide, r.size.w, wide), px(r.loc.x, r.loc.y, wide, r.size.h), px(r.loc.x + r.size.w - wide, r.loc.y, wide, r.size.h)];
            out.extend(ids.iter().zip(sides).map(|(id, r)| solid(id, r, t.accent, 1.0, look.stamp as usize)));
        };
        for small in &mut map.all {
            let place = there(small.area);
            let own = picked.0 == small.ws;
            let inside = |r: Px| squeeze(r, screen, place);
            let windows = windows(wm, small.ws, self.screen, look);
            if own && !moving && map.to > 0.0 && set.shows == OverviewShows::Windows && let Some((id, r)) = windows.iter().find(|(id, _)| Some(*id) == picked.1) && dragged.is_none() {
                let r = inside(*r);
                line(r, 2, &mut top);
                let title = wm.get(*id).map(|w| w.name(look)).unwrap_or_default();
                let title = fit(&title, (r.size.w / CW - 4).max(12));
                let wide = (text_cols(&title) + 2) * CW;
                map.label.show((look.stamp, &title), || {
                    let mut c = Canvas::new(wide, CH + 4);
                    c.round(px(0, 0, wide, CH + 4), 6, t.accent);
                    c.text(self.fonts, CW, 2, &title, crate::theme::ink(t.accent), true);
                    c
                });
                let at = (r.loc.x + (r.size.w - wide) / 2, r.loc.y + r.size.h - CH - 12);
                picture(self.renderer, &map.label.buffer, at.into(), None, 1.0, &mut top);
            }
            if let Some((id, _)) = dragged.filter(|d| d.1 == small.ws) && let Some((_, r)) = windows.iter().find(|(w, _)| *w == id) {
                let r = inside(*r);
                if let Some(shot) = &small.shot && set.shows == OverviewShows::Windows {
                    // the piece of the picture that is this window
                    let part = squeeze(windows.iter().find(|(w, _)| *w == id).unwrap().1, screen, Rectangle::from_size(shot.size()));
                    let by = self.pointer - map.grab.as_ref().unwrap().from;
                    top.push(self.fx.part(shot, part, Px::new(r.loc + by, r.size), 1.0));
                    line(Px::new(r.loc + by, r.size), 2, &mut top);
                } else {
                    line(Px::new(r.loc + self.pointer - map.grab.as_ref().unwrap().from, r.size), 2, &mut top);
                }
                cells.push(solid(&ids[4], r, t.background, 0.7, look.stamp as usize));
            }
            if set.shows == OverviewShows::Names && (!moving || small.ws != around) {
                let says: Vec<_> = windows.iter().map(|(id, r)| (*id, r.loc.x, r.loc.y, r.size.w, r.size.h, wm.get(*id).map(|w| w.title()))).collect();
                small.names.show((look.stamp, &says, small.area.size.w, picked.1), || names(wm, small.ws, picked.1, small.area, self.screen, look, self.fonts));
                picture(self.renderer, &small.names.buffer, place.loc, Some(place.size), 1.0, &mut cells);
            } else {
                // the one that grows or shrinks is sharp all the way
                let full = moving && small.ws == around;
                if !wm.occupied(small.ws) {
                    (small.shot, small.full, small.stale) = (None, false, false);
                } else if small.stale || small.shot.is_none() || full && !small.full {
                    let shot = self.workspace(wm, small.ws);
                    small.shot = if full { shot } else { shot.and_then(|shot| shrink(self.fx, self.renderer, shot, small.area.size)) };
                    (small.full, small.stale) = (full, false);
                } else if small.full && !full {
                    small.shot = small.shot.take().and_then(|shot| shrink(self.fx, self.renderer, shot, small.area.size));
                    small.full = false;
                }
                cells.extend(small.shot.as_ref().map(|shot| self.fx.plain(shot, place, 1.0, None)));
            }
            if let Some(paper) = paper {
                // it may reach over the edge of the screen by part of a letter
                let size = squeeze(Rectangle::from_size(whole_paper), screen, place).size;
                picture(self.renderer, paper, place.loc, Some(size), 1.0, &mut cells);
            }
            let letter = look.workspace_name(small.ws);
            let (side, above, below) = rim(look);
            let frame = &mut map.frames[own as usize];
            frame.show((look.stamp, small.area.size.w, small.area.size.h), || {
                let extra = frame::rim_as(look);
                let c = frame::sheet_as(look, small.area.size.w + 2 * (side - extra.0), small.area.size.h + above + below - 2 * extra.1, crate::canvas::zoom());
                let other = (!own).then_some(if look.frame.written() { t.dim } else { t.line });
                frame::framed_as(c, "", other, look, self.fonts)
            });
            let text = format!(" {letter} ");
            let wide = text_cols(&text) * CW;
            small.label.show((look.stamp, own, &text), || {
                let mut c = Canvas::new(wide, CH);
                let (front, back) = if own { (crate::theme::ink(t.accent), t.accent) } else { (t.text, t.surface) };
                c.rect(px(0, 0, wide, CH), back);
                c.text(self.fonts, 0, 0, &text, front, true);
                c
            });
            let around = px(small.area.loc.x - side, small.area.loc.y - above, small.area.size.w + 2 * side, small.area.size.h + above + below);
            let label = there(px(around.loc.x + 2 * CW, around.loc.y, wide, CH));
            picture(self.renderer, &small.label.buffer, label.loc, Some(label.size), 1.0, &mut cells);
            let around = there(around);
            picture(self.renderer, &frame.buffer, around.loc, Some(around.size), 1.0, &mut cells);
        }
        out.extend(top);
        out.extend(cells);
        let dark = set.dim as f32 / 100.0;
        if let Some(paper) = paper {
            out.push(solid(&ids[5], screen, t.background, dark, look.stamp as usize));
            picture(self.renderer, paper, (0, 0).into(), Some(whole_paper), 1.0, out);
        }
        out.push(solid(&ids[6], screen, mix(t.background, 0, 0.3), 1.0, look.stamp as usize));
        moving
    }
}

impl Rune {
    /// Opens it, or closes it into the workspace it came from.
    pub fn toggle_map(&mut self) {
        let now = self.time();
        let run = self.map_run(now);
        if self.ui.map.as_ref().is_some_and(|m| m.open()) {
            return self.leave_map(self.wm.ws);
        }
        if self.output.is_none() || self.barred() {
            return;
        }
        self.close_menu();
        self.park(true);
        self.show_desktop(false);
        self.drop_drag();
        self.wm.settle();
        match &mut self.ui.map {
            // it was on its way out
            Some(map) => {
                map.turn(1.0, run, now);
                map.picked = (self.wm.ws, self.wm.front());
            }
            None => {
                let (screen, look) = (self.output_size(), &self.config.look);
                let room = crate::ui::beside_bar(look, (screen.w, screen.h));
                self.ui.map = Some(Map::new(&self.wm, &self.config.overview, look.bar_workspaces as usize, screen, room, look, run));
            }
        }
        self.arrange();
        self.refocus();
        self.pointer_moved();
    }

    /// Calm is without the way there.
    fn map_run(&self, now: Duration) -> Run {
        let look = &self.config.look;
        Run::new(now, if look.calm { 0 } else { self.config.overview.time as u32 }, look)
    }

    /// Closes it into a workspace.
    pub fn leave_map(&mut self, ws: usize) {
        let now = self.time();
        let run = self.map_run(now);
        let Some(map) = self.ui.map.as_mut().filter(|m| m.open()) else { return };
        let start = map.at(now);
        // it can only change its mind about the way when it is all there
        if start > 0.98 || map.around == ws {
            map.around = ws;
        }
        map.grab = None;
        map.turn(0.0, run, now);
        self.wm.set_workspace(ws);
        self.arrange();
        self.refocus();
        self.pointer_moved();
    }

    /// Takes it away at once if it has closed.
    pub fn sweep_map(&mut self) {
        let now = self.time();
        self.ui.map.take_if(|m| m.over(now));
    }

    /// The pointer is somewhere on it.
    pub fn point_at_map(&mut self, at: Point<i32, Logical>) {
        let (screen, now) = (self.output_size(), self.time());
        let Some(mut map) = self.ui.map.take() else { return };
        if map.open() {
            let under = map.under(at, &self.wm, screen, &self.config.look);
            if let Some(grab) = &mut map.grab {
                grab.moved |= grab.id.is_some() && (at.x - grab.from.x).abs().max((at.y - grab.from.y).abs()) > 6;
                if grab.moved {
                    map.picked = (under.map_or(grab.ws, |u| u.0), None);
                    self.queue_redraw();
                }
            }
            if map.grab.is_none() && !map.moving(now) && let Some(under) = under && under != map.picked {
                map.picked = under;
                self.queue_redraw();
            }
        }
        self.ui.map = Some(map);
    }

    pub fn press_map(&mut self, button: u32, at: Point<i32, Logical>) {
        use crate::input::{LEFT, MIDDLE};
        let screen = self.output_size();
        let Some(map) = &mut self.ui.map else { return };
        if !map.open() {
            return;
        }
        let under = map.under(at, &self.wm, screen, &self.config.look);
        match (button, under) {
            (LEFT, Some((ws, id))) => map.grab = Some(Grab { id, ws, from: at, moved: false }),
            (LEFT, None) => self.leave_map(self.wm.ws),
            (MIDDLE, Some((_, Some(id)))) => self.close(id),
            _ => {}
        }
    }

    pub fn release_map(&mut self, at: Point<i32, Logical>) {
        let screen = self.output_size();
        let Some(map) = &mut self.ui.map else { return };
        let Some(grab) = map.grab.take() else { return };
        let to = map.under(at, &self.wm, screen, &self.config.look).map(|u| u.0);
        match (grab, to) {
            (Grab { id: Some(id), ws, moved: true, .. }, Some(to)) if to != ws => {
                self.send_to(id, to, false);
                // nothing flies there: it was carried
                self.ghosts.clear();
            }
            (Grab { moved: true, .. }, _) => {}
            (Grab { id, ws, .. }, _) => self.take_from_map((ws, id)),
        }
        self.queue_redraw();
    }

    fn take_from_map(&mut self, (ws, id): (usize, Option<u64>)) {
        match id.filter(|id| self.wm.get(*id).is_some()) {
            Some(id) => {
                self.leave_map(ws);
                self.show(id);
            }
            None => self.leave_map(ws),
        }
    }

    pub fn map_key(&mut self, sym: Keysym) {
        let Some(map) = self.ui.map.as_mut().filter(|m| m.open()) else { return };
        let ws = |map: &Map, dx, dy| (map.beside(dx, dy), None);
        match sym {
            Keysym::Escape => return self.leave_map(self.wm.ws),
            Keysym::Return | Keysym::KP_Enter | Keysym::space => {
                let picked = map.picked;
                return self.take_from_map(picked);
            }
            Keysym::Left | Keysym::h => map.picked = ws(map, -1, 0),
            Keysym::Right | Keysym::l => map.picked = ws(map, 1, 0),
            Keysym::Up | Keysym::k => map.picked = ws(map, 0, -1),
            Keysym::Down | Keysym::j => map.picked = ws(map, 0, 1),
            Keysym::Tab | Keysym::ISO_Left_Tab => {
                let all: Vec<(usize, u64)> = map.all.iter().flat_map(|s| self.wm.stack(s.ws, false).into_iter().filter(|w| w.bare.is_none()).map(|w| (s.ws, w.id))).collect();
                let at = all.iter().position(|(ws, id)| (*ws, Some(*id)) == map.picked);
                let from = || all.iter().position(|(ws, _)| *ws >= map.picked.0).unwrap_or(0);
                let by = if sym == Keysym::Tab { 1 } else { all.len().max(1) - 1 };
                if let Some((ws, id)) = all.get(at.map_or_else(from, |at| (at + by) % all.len().max(1))) {
                    map.picked = (*ws, Some(*id));
                }
            }
            Keysym::Delete => if let Some(id) = map.picked.1 { self.close(id) },
            _ => {
                let digit = (Keysym::_0.raw()..=Keysym::_9.raw()).contains(&sym.raw()).then(|| (sym.raw() - Keysym::_0.raw()) as usize);
                if let Some(digit) = digit {
                    return self.leave_map((digit + 9) % 10);
                }
            }
        }
        self.queue_redraw();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_fits() {
        for screen in [(1920, 1080), (1080, 1920), (3440, 1440), (640, 480)] {
            for (count, columns, gap) in (1..=10).flat_map(|n| [(n, 0, 24), (n, 0, 0), (n, 3, 40), (n, 9, 10)]) {
                let room = px(0, 44, screen.0, screen.1 - 44);
                let all = places(count, screen.into(), room, gap, columns, (10, 20, 20), gap != 10);
                assert_eq!(all.len(), count);
                for (i, a) in all.iter().enumerate() {
                    let whole = px(a.loc.x - 10, a.loc.y - 20, a.size.w + 20, a.size.h + 40);
                    assert!(room.contains_rect(whole), "{screen:?} {count} {columns} {gap}: {whole:?}");
                    let far = a.size.w * screen.1 - a.size.h * screen.0;
                    assert!(far.abs() <= screen.0.max(screen.1) * if gap == 10 { 1 } else { CH }, "{a:?}");
                    assert!(gap == 10 || a.size.w <= 24 * CW || a.size.w % CW == 0 && a.size.h % CH == 0, "{a:?}");
                    assert!(all[..i].iter().all(|b| !b.overlaps(*a)));
                }
            }
        }
        // three beside each other are bigger than three below each other
        let all = places(3, (1920, 1080).into(), px(0, 0, 1920, 1080), 20, 0, (10, 20, 20), true);
        assert!(all[0].size.w > 580, "{all:?}");
    }
}
