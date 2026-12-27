//! Turns the state into a picture, and decides when to draw the next one.

use std::time::Duration;

use smithay::{
    backend::{
        allocator::Fourcc,
        renderer::{
            Bind, ExportMem, Offscreen,
            damage::OutputDamageTracker,
            element::{
                Id, Kind, RenderElementStates, default_primary_scanout_output_compare,
                memory::{MemoryRenderBuffer, MemoryRenderBufferRenderElement},
                solid::SolidColorRenderElement,
                surface::{WaylandSurfaceRenderElement, render_elements_from_surface_tree},
                utils::CropRenderElement,
            },
            gles::{GlesRenderer, GlesTexture},
            utils::CommitCounter,
        },
    },
    desktop::{
        PopupKind, PopupManager, layer_map_for_output,
        utils::{
            OutputPresentationFeedback, bbox_from_surface_tree, send_frames_surface_tree, surface_presentation_feedback_flags_from_states,
            surface_primary_scanout_output, take_presentation_feedback_surface_tree,
            update_surface_primary_scanout_output, with_surfaces_surface_tree,
        },
    },
    input::pointer::{CursorImageStatus, CursorImageSurfaceData},
    output::Output,
    reexports::{
        calloop::{channel, timer::{TimeoutAction, Timer}},
        wayland_server::protocol::wl_surface::WlSurface,
    },
    render_elements,
    utils::{IsAlive, Logical, Physical, Point, Rectangle, Size, Transform},
    wayland::{compositor::with_states, seat::WaylandFocus, shell::wlr_layer::Layer},
};
use tracing::warn;

use crate::{
    art,
    backend::Backend,
    canvas::{Px, px},
    config::{Effect, Look, Switch},
    frame::{self, Part},
    input::{Drag, Hit},
    menu::Kind as MenuKind,
    motion::{Fx, Ghost, Glass, Run, ease, pose},
    shell::Win,
    state::Rune,
    text::{CH, CW, Fonts, Grid, Rgb, Style, color},
    theme,
    ui::{Intro, bar_strip},
};

render_elements! {
    pub Elem<=GlesRenderer>;
    Surface=WaylandSurfaceRenderElement<GlesRenderer>,
    Cropped=CropRenderElement<WaylandSurfaceRenderElement<GlesRenderer>>,
    Text=MemoryRenderBufferRenderElement<GlesRenderer>,
    Solid=SolidColorRenderElement,
    Glass=Glass,
}

/// Only to be seen when there is nothing at all, such as a lock that shows nothing.
pub const BACKGROUND: u32 = theme::THEMES[0].1.background;

/// Frames are only drawn when something changed, and never faster than the screen shows them.
#[derive(Debug, PartialEq)]
pub enum Redraw {
    Idle,
    Queued,
    /// A frame is on its way to the screen; `again` if something changed since.
    Waiting { again: bool },
}

pub enum Outcome {
    /// The screen will tell when it has shown it.
    Shown,
    /// Nothing changed on screen; apps still get their next frame tick.
    Unchanged,
    /// There is no screen to draw on right now.
    Paused,
}

/// Puts a picture of ours on screen, stretched if a size is given.
pub fn picture(
    renderer: &mut GlesRenderer, buffer: &MemoryRenderBuffer, at: Point<i32, Logical>, size: Option<Size<i32, Logical>>,
    alpha: f32, out: &mut Vec<Elem>,
) {
    let at = at.to_physical(1).to_f64();
    match MemoryRenderBufferRenderElement::from_buffer(renderer, at, buffer, Some(alpha), None, size, Kind::Unspecified) {
        Ok(elem) => out.push(elem.into()),
        Err(err) => warn!("could not upload a picture: {err}"),
    }
}

/// A rectangle of one colour. `commit` has to change with the colour.
fn solid(id: &Id, area: Px, colour: Rgb, alpha: f32, commit: usize) -> Elem {
    SolidColorRenderElement::new(id.clone(), area.to_physical(1), CommitCounter::from(commit), color(colour) * alpha, Kind::Unspecified).into()
}

/// What it takes to draw one of our things.
struct Pen<'a> {
    renderer: &'a mut GlesRenderer,
    fonts: &'a mut Fonts,
    fx: &'a Fx,
    look: &'a Look,
    now: Duration,
    screen: Size<i32, Logical>,
}

impl Pen<'_> {
    /// A picture that comes (`t` from 0 to 1) or goes (from 1 to 0).
    fn appear(&mut self, effect: Effect, buffer: &MemoryRenderBuffer, area: Px, t: f32, out: &mut Vec<Elem>) {
        if t >= 1.0 || effect == Effect::Off {
            return picture(self.renderer, buffer, area.loc, None, 1.0, out);
        }
        if effect == Effect::Runes {
            let mut whole = Vec::new();
            picture(self.renderer, buffer, (0, 0).into(), None, 1.0, &mut whole);
            if let Some(shot) = self.fx.shoot(self.renderer, area.size, whole, None, None) {
                return out.push(self.fx.letters(&shot, area, t, self.look, self.now));
            }
        }
        let (at, alpha) = pose(effect, area, ease(t));
        picture(self.renderer, buffer, at.loc, Some(at.size), alpha.min(ease(t)), out);
    }

    /// The pieces of a frame, squeezed from the area they were made for into another.
    fn frame(&mut self, pieces: &[(MemoryRenderBuffer, Px)], from: Px, to: Px, alpha: f32, out: &mut Vec<Elem>) {
        for (buffer, piece) in pieces {
            let r = squeeze(*piece, from, to);
            picture(self.renderer, buffer, r.loc, (from.size != to.size).then_some(r.size), alpha, out);
        }
    }

    /// Everything of a window, front to back. Returns whether it is on the move.
    fn window(&mut self, win: &mut Win, offset: Point<i32, Logical>, hot: Option<Part>, out: &mut Vec<Elem>) -> bool {
        let now = self.now;
        let coming = win.open.map_or(1.0, |run| run.at(now));
        let gliding = win.moves.moving(now);
        let mut area = win.moves.shown(now);
        area.loc += offset;
        let surface = win.window.wl_surface().map(|s| s.into_owned());
        if win.fullscreen && coming >= 1.0 && !gliding && offset == Point::default() {
            // left whole, so it can go to the screen without being copied
            if let Some(surface) = surface {
                out.extend(tree(self.renderer, &surface, win.origin(self.screen).to_physical(1), Kind::Unspecified));
            }
            return false;
        }

        let lit = win.lit.map_or(1.0, |run| run.at(now));
        let info = frame::Info {
            size: (area.size.w, area.size.h), title: &win.title(), focused: win.had_focus, maximized: win.maximized, lit, hot,
        };
        win.places = frame::draw(&mut win.frame, &info, self.look, self.fonts);
        let (at, alpha) = pose(self.look.open, area, ease(coming));
        let alpha = if self.look.open == Effect::Runes { (coming * 5.0).min(1.0) } else { alpha };
        self.frame(&pieces(win), area, at, alpha, out);

        let content = win.geo.content(area);
        let back = self.look.theme.background;
        let geo = win.window.geometry();
        let pulled = gliding && win.stretch;
        if coming >= 1.0 {
            win.open = None;
        }
        // drawn aside first, then as a picture
        if (coming < 1.0 || pulled) && let Some(surface) = &surface {
            let size = if pulled && geo.size.w > 0 && geo.size.h > 0 { geo.size } else { content.size };
            let elems = cut(tree(self.renderer, surface, (-geo.loc.x, -geo.loc.y).into(), Kind::Unspecified), Rectangle::from_size(size));
            if let Some(live) = self.fx.shoot(self.renderer, size, elems, Some(color(back)), win.live.take()) {
                let to = squeeze(px(content.loc.x - area.loc.x, content.loc.y - area.loc.y, content.size.w, content.size.h), area, at);
                if coming < 1.0 && self.look.open == Effect::Runes {
                    out.push(self.fx.letters(&live, to, coming, self.look, now));
                    win.live = Some(live);
                    return true;
                }
                if let Some(old) = win.old.as_ref().filter(|_| pulled) {
                    out.push(self.fx.plain(old, to, 1.0 - win.moves.progress(now)));
                }
                out.push(self.fx.plain(&live, to, alpha));
                // the first one is how it looked before
                if pulled && win.old.is_none() { win.old = Some(live) } else { win.live = Some(live) }
                return true;
            }
        }
        if !pulled {
            (win.old, win.live) = (None, None);
        }
        if let Some(surface) = &surface {
            let mut from = content.loc - geo.loc;
            if win.fullscreen {
                from += Point::from((((content.size.w - geo.size.w) / 2).max(0), ((content.size.h - geo.size.h) / 2).max(0)));
            }
            out.extend(cut(tree(self.renderer, surface, from.to_physical(1), Kind::Unspecified), content));
        }
        out.push(solid(&win.back, content, back, 1.0, self.look.stamp as usize));
        gliding || lit < 1.0
    }

    fn ghost(&mut self, ghost: &Ghost, offset: Point<i32, Logical>, out: &mut Vec<Elem>) {
        let (effect, left) = (self.look.close, 1.0 - ghost.run.at(self.now));
        let area = Px::new(ghost.area.loc + offset, ghost.area.size);
        let (at, alpha) = pose(effect, area, left);
        self.frame(&ghost.frame, area, at, if effect == Effect::Runes { (left * 1.6 - 0.2).clamp(0.0, 1.0) } else { alpha }, out);
        let to = squeeze(px(ghost.content.loc.x - ghost.area.loc.x, ghost.content.loc.y - ghost.area.loc.y, ghost.content.size.w, ghost.content.size.h), area, at);
        out.push(match effect {
            Effect::Runes => self.fx.letters(&ghost.shot, to, left, self.look, self.now),
            _ => self.fx.plain(&ghost.shot, to, alpha),
        });
    }
}

/// A part of `from`, given from its corner, as it lies on screen when all of it is drawn as `to`.
fn squeeze(part: Px, from: Px, to: Px) -> Px {
    let x = |n: i32| to.loc.x + (n as f64 * to.size.w as f64 / from.size.w.max(1) as f64).round() as i32;
    let y = |n: i32| to.loc.y + (n as f64 * to.size.h as f64 / from.size.h.max(1) as f64).round() as i32;
    let (left, top) = (x(part.loc.x), y(part.loc.y));
    px(left, top, x(part.loc.x + part.size.w) - left, y(part.loc.y + part.size.h) - top)
}

fn pieces(win: &Win) -> Vec<(MemoryRenderBuffer, Px)> {
    win.frame.iter().zip(win.places).map(|(p, (x, y))| (p.buffer.clone(), px(x, y, p.size().0, p.size().1))).collect()
}

/// Only what lies inside `area`.
fn cut(elems: Vec<Elem>, area: Px) -> impl Iterator<Item = Elem> {
    elems.into_iter().filter_map(move |e| match e {
        Elem::Surface(e) => CropRenderElement::from_element(e, 1.0, area.to_physical(1)).map(Elem::from),
        _ => None,
    })
}

impl Rune {
    pub fn queue_redraw(&mut self) {
        match &mut self.redraw {
            Redraw::Idle => {
                self.redraw = Redraw::Queued;
            }
            Redraw::Queued => {}
            Redraw::Waiting { again } => *again = true,
        }
    }

    /// Runs once per turn of the event loop.
    pub fn redraw_if_needed(&mut self) {
        if self.redraw != Redraw::Queued {
            return;
        }
        // changes made while drawing ask for another frame
        self.redraw = Redraw::Waiting { again: false };
        match self.render() {
            Outcome::Shown => {}
            Outcome::Unchanged => {
                let frame = self.frame_time();
                let timer = Timer::from_duration(frame);
                let _ = self.handle.insert_source(timer, |_, _, state| {
                    state.frame_done();
                    TimeoutAction::Drop
                });
            }
            Outcome::Paused => self.redraw = Redraw::Idle,
        }
    }

    /// The last frame has been shown (or would have been).
    pub fn frame_done(&mut self) {
        let again = self.redraw == Redraw::Waiting { again: true };
        if matches!(self.redraw, Redraw::Waiting { .. }) {
            self.redraw = Redraw::Idle;
        }
        if again {
            self.queue_redraw();
        }
    }

    pub fn frame_time(&self) -> Duration {
        let refresh = self.output.as_ref().and_then(|o| o.current_mode()).map_or(60_000, |m| m.refresh.max(1));
        Duration::from_secs_f64(1000.0 / refresh as f64)
    }

    fn render(&mut self) -> Outcome {
        let Some(output) = self.output.clone() else { return Outcome::Paused };
        let mut backend = std::mem::replace(&mut self.backend, Backend::Busy);
        let elements = backend.renderer().map(|r| self.elements(r, true)).unwrap_or_default();
        let result = backend.draw(&elements);
        if result.is_some() && let Some(renderer) = backend.renderer() {
            self.send_casts(renderer, &elements, self.pointer_parts);
        }
        drop(elements);
        if self.moving {
            self.queue_redraw();
        }
        let drew = matches!(result, Some((true, _)));
        let outcome = match result {
            Some((changed, states)) => {
                self.note_shown(&output, &states);
                if changed {
                    let feedback = self.feedback(&output, &states);
                    if backend.submit(feedback, &self.clock, self.frame_time()) { Outcome::Shown } else { Outcome::Unchanged }
                } else {
                    Outcome::Unchanged
                }
            }
            None => Outcome::Paused,
        };
        if backend.take_failed() {
            self.redraw = Redraw::Waiting { again: true };
        }
        self.backend = backend;
        if !matches!(outcome, Outcome::Paused) {
            self.send_frames(&output);
        }
        // a screen that shows nothing at all hides everything too
        self.confirm_lock();
        if drew {
            self.finish_copies();
        }
        outcome
    }

    /// Input methods leave it to us where their list of words goes.
    pub fn place_lists(&self) {
        let Some(output) = &self.output else { return };
        let screen = Rectangle::from_size(self.output_size());
        let mut roots: Vec<_> = self.wm.visible().iter().filter_map(|w| Some(w.window.wl_surface()?.into_owned())).collect();
        roots.extend(layer_map_for_output(output).layers().map(|l| l.wl_surface().clone()));
        for root in roots {
            let Some(content) = self.root_origin(&root) else { continue };
            for (popup, at) in PopupManager::popups_for_surface(&root) {
                let PopupKind::InputMethod(list) = &popup else { continue };
                let origin = content + at - list.location() - popup.geometry().loc;
                let mut text = list.text_input_rectangle();
                text.loc += origin;
                let size = bbox_from_surface_tree(list.wl_surface(), (0, 0)).size;
                list.set_location(beside(text, size, screen) - origin);
            }
        }
    }

    /// Everything on screen, front to back.
    pub fn elements(&mut self, renderer: &mut GlesRenderer, with_cursor: bool) -> Vec<Elem> {
        let Some(output) = self.output.clone() else { return Vec::new() };
        let (now, screen) = (self.time(), self.output_size());
        let size = (screen.w, screen.h);
        self.moving = false;
        if self.fx.is_none() {
            self.fx = Some(Fx::new(renderer, &mut self.fonts));
        }
        self.fx.as_mut().unwrap().next_frame();
        self.ghosts.retain(|g| !g.run.over(now));
        self.ui.notes_gone.retain(|n| !n.run.over(now));
        self.ui.menu_gone.take_if(|(_, run)| run.over(now));

        self.place_lists();

        let mut out = Vec::new();
        if with_cursor {
            self.cursor_elements(renderer, self.pointer.current_location(), &mut out);
        }
        self.pointer_parts = out.len();
        if self.lock.on {
            // nothing else, whatever happens to the lock; an empty screen is the background colour
            if let Some(lock) = self.lock.surface.as_ref().filter(|s| s.alive()) {
                out.extend(tree(renderer, lock.wl_surface(), (0, 0).into(), Kind::Unspecified));
            }
            return out;
        }
        let layers = |renderer: &mut GlesRenderer, layer: Layer, out: &mut Vec<Elem>| {
            let map = layer_map_for_output(&output);
            for surface in map.layers_on(layer).rev() {
                let Some(geo) = map.layer_geometry(surface) else { continue };
                for (popup, at) in PopupManager::popups_for_surface(surface.wl_surface()) {
                    let at = geo.loc + at - popup.geometry().loc;
                    out.extend(tree(renderer, popup.wl_surface(), at.to_physical(1), Kind::Unspecified));
                }
                out.extend(tree(renderer, surface.wl_surface(), geo.loc.to_physical(1), Kind::Unspecified));
            }
        };
        let hot = self.hot_part();
        let hot_bar = if let Hit::Bar(part) = self.hover { part } else { None };
        let hot_note = if let Hit::Note(id, part) = self.hover { Some((id, part)) } else { None };
        let carrying = matches!(self.drag, Some(Drag::Move { moved: true, .. }));
        let focused = self.wm.focused();
        let (scene, changing) = (self.wm.scene(now, screen), self.wm.changing(now));
        let Self { ui, wm, fonts, fx, config, ghosts, moving, share, .. } = self;
        let look = &config.look;
        *moving |= changing || !ghosts.is_empty() || !ui.notes_gone.is_empty() || ui.menu_gone.is_some();
        ui.sharing = share.active();
        *moving |= ui.draw_bar(wm, look, size, hot_bar, carrying, fonts, now);
        let bar = bar_strip(look, size);
        let room = px(0, if bar.loc.y == 0 { bar.size.h } else { 0 }, screen.w, screen.h - bar.size.h);
        crate::notes::draw(&mut ui.notes, room, hot_note, look, fonts, now);
        if let Some(menu) = &mut ui.menu {
            *moving |= menu.draw(look, fonts, now);
        }
        let mut pen = Pen { renderer, fonts, fx: fx.as_ref().unwrap(), look, now, screen };

        // the menu, the one that just went, and the shade under them
        let mut shade = 0.0f32;
        let menus = ui.menu.iter().map(|m| (m, m.open.at(now), look.open))
            .chain(ui.menu_gone.iter().map(|(m, run)| (m, 1.0 - run.at(now), look.close)));
        for (menu, t, effect) in menus {
            *moving |= t < 1.0;
            pen.appear(effect, &menu.picture.buffer, menu.rect, t, &mut out);
            // switching windows is quick; the screen shouldn't flicker for it
            if menu.kind != MenuKind::Windows {
                shade = shade.max(t);
            }
        }
        if shade > 0.0 {
            out.push(solid(&ui.shade, Rectangle::from_size(screen), 0x000000, 0.45 * shade, (shade * 1000.0) as usize));
        }
        layers(pen.renderer, Layer::Overlay, &mut out);
        for note in &ui.notes {
            let t = note.came.at(now);
            *moving |= t < 1.0 || note.moves.moving(now);
            pen.appear(look.open, &note.picture.buffer, Px::new(note.moves.shown(now).loc, note.rect.size), t, &mut out);
        }
        for note in &ui.notes_gone {
            pen.appear(look.close, &note.picture.buffer, note.rect, 1.0 - note.run.at(now), &mut out);
        }
        // menus go over every window, whichever they belong to
        for window in self.x11.loose.iter().rev() {
            if let Some(surface) = window.wl_surface() {
                out.extend(tree(pen.renderer, &surface, window.geometry().loc.to_physical(1), Kind::Unspecified));
            }
        }

        let on_the_way = |w: &Win| w.moves.moving(now) || w.open.is_some_and(|run| !run.over(now));
        // a fullscreen window hides the rest, but not before it is there
        let covered = !changing && ghosts.is_empty() && wm.has_fullscreen()
            && wm.visible().iter().any(|w| w.fullscreen && !on_the_way(w));
        let mut windows = Vec::new();
        let mut open_desktop = true;
        for (ws, offset, amount) in &scene {
            let (offset, mut here) = (Point::from(*offset), Vec::new());
            for ghost in ghosts.iter().filter(|g| g.ws == *ws) {
                pen.ghost(ghost, offset, &mut here);
            }
            let ids: Vec<u64> = wm.stack(*ws, !covered).iter().map(|w| w.id).collect();
            for id in ids {
                let Some(win) = wm.get_mut(id) else { continue };
                let focus = focused == Some(id);
                if win.had_focus != focus {
                    (win.had_focus, win.lit) = (focus, Some(Run::new(now, if focus { 450 } else { 220 }, look)));
                }
                open_desktop &= win.floating && !win.maximized && !win.fullscreen;
                // its menus are above every window
                if let Some(surface) = win.window.wl_surface() {
                    let base = win.geo.content(win.moves.shown(now)).loc + offset;
                    let base = if win.fullscreen { win.origin(screen) + win.window.geometry().loc + offset } else { base };
                    for (popup, at) in PopupManager::popups_for_surface(&surface) {
                        let at = base + at - popup.geometry().loc;
                        out.extend(tree(pen.renderer, popup.wl_surface(), at.to_physical(1), Kind::Unspecified));
                    }
                }
                let hot = hot.and_then(|(at, part)| (at == id).then_some(part));
                *moving |= pen.window(win, offset, hot, &mut here);
            }
            if *amount >= 1.0 {
                windows.extend(here);
            } else if let Some(shot) = pen.fx.shoot(pen.renderer, screen, here, None, None) {
                let whole = Rectangle::from_size(screen);
                windows.push(match look.switch {
                    Switch::Runes => pen.fx.letters(&shot, whole, *amount, look, now),
                    _ => pen.fx.plain(&shot, whole, *amount),
                });
            }
        }
        if covered {
            out.extend(windows);
            return out;
        }
        // a window that is about to cover everything goes over the bar already
        let under = scene.iter().any(|(ws, ..)| wm.stack(*ws, false).iter().any(|w| w.fullscreen));
        let mut chrome = Vec::new();
        layers(pen.renderer, Layer::Top, &mut chrome);
        if bar.size.h > 0 {
            picture(pen.renderer, &ui.bar.buffer, bar.loc, None, 1.0, &mut chrome);
        }
        let (first, second) = if under { (windows, chrome) } else { (chrome, windows) };
        out.extend(first);
        out.extend(second);
        layers(pen.renderer, Layer::Bottom, &mut out);
        layers(pen.renderer, Layer::Background, &mut out);

        // ---- the wallpaper
        let hidden = !open_desktop || layer_map_for_output(&output).layers_on(Layer::Background).next().is_some();
        let raining = look.animations && look.wallpaper == "runes";
        let falling = look.animations && !hidden && (look.snow || raining);
        ui.snow.go(now, falling);
        if look.snow && look.animations && !hidden {
            for (flake, at) in ui.snow.flakes(look, size, pen.fonts) {
                picture(pen.renderer, &flake, at, None, 1.0, &mut out);
            }
        }
        let cells = ((screen.w + CW - 1) / CW, (screen.h + CH - 1) / CH);
        let tick = if raining { ui.snow.ticks() } else { 0 };
        let key = (look.stamp, cells, ui.paper.is_some());
        if ui.paper_key != Some((key, tick)) {
            let grid = match &ui.paper {
                Some(grid) => grid.clone(),
                None if art::ours(&look.wallpaper) => art::paper(look, cells.0, cells.1, tick),
                // still being made
                None => Grid::new(cells.0, cells.1, Style::new(look.theme.dim, look.theme.background)),
            };
            let new = ui.paper_key.is_none_or(|(old, _)| old != key) && grid != *ui.wallpaper.grid();
            let mut old = None;
            if new && look.animations && ui.paper_key.is_some() {
                let mut before = Vec::new();
                picture(pen.renderer, &ui.wallpaper.buffer, (0, 0).into(), None, 1.0, &mut before);
                old = pen.fx.shoot(pen.renderer, screen, before, None, None);
            }
            ui.wallpaper.update(grid, pen.fonts);
            if new {
                ui.intro = Some(Intro { run: Run::new(now, 1200, look), new: None, old });
            }
            ui.paper_key = Some((key, tick));
        }
        ui.intro.take_if(|intro| intro.run.over(now));
        let mut paper = Vec::new();
        picture(pen.renderer, &ui.wallpaper.buffer, (0, 0).into(), None, 1.0, &mut paper);
        match &mut ui.intro {
            // it writes itself over the one before
            Some(intro) => {
                *moving = true;
                let whole = Rectangle::from_size(screen);
                intro.new = pen.fx.shoot(pen.renderer, screen, paper, None, intro.new.take());
                out.extend(intro.new.as_ref().map(|new| pen.fx.letters(new, whole, intro.run.at(now), look, now)));
                match &intro.old {
                    Some(old) => out.push(pen.fx.plain(old, whole, 1.0)),
                    None => out.push(solid(&ui.under, whole, look.theme.background, 1.0, look.stamp as usize)),
                }
            }
            None => out.extend(paper),
        }
        if falling && !*moving {
            self.wake_in(1, Duration::from_millis(33));
        }
        out
    }

    /// Leaves a picture of a window behind, which goes away by itself.
    pub fn leave(&mut self, id: u64) {
        if !self.config.look.leaves() || self.lock.on || !self.wm.visible().iter().any(|w| w.id == id) {
            return;
        }
        self.remember_window(id);
        let now = self.time();
        let Some(win) = self.wm.get_mut(id) else { return };
        let Some(shot) = win.last.take() else { return };
        let area = win.moves.shown(now);
        let (ws, content, frame) = (win.ws, win.geo.content(area), pieces(win));
        self.ghosts.push(Ghost { ws, area, content, shot, frame, run: Run::new(now, 420, &self.config.look) });
    }

    /// Called when a surface is about to lose its picture.
    pub fn remember(&mut self, surface: &WlSurface) {
        if let Some(id) = self.wm.id_of(surface)
            && self.config.look.leaves()
            && self.wm.visible().iter().any(|w| w.id == id)
        {
            self.remember_window(id);
        }
    }

    fn remember_window(&mut self, id: u64) {
        let now = self.time();
        let mut backend = std::mem::replace(&mut self.backend, Backend::Busy);
        if let (Some(renderer), Some(fx), Some(win)) = (backend.renderer(), &self.fx, self.wm.get_mut(id))
            && let Some(surface) = win.window.wl_surface()
        {
            let (geo, size) = (win.window.geometry(), win.geo.content(win.moves.shown(now)).size);
            let elems = tree(renderer, &surface, (-geo.loc.x, -geo.loc.y).into(), Kind::Unspecified);
            // nothing left of it: what was remembered before is better
            if !elems.is_empty() {
                let elems = cut(elems, Rectangle::from_size(size));
                win.last = fx.shoot(renderer, size, elems, Some(color(self.config.look.theme.background)), None);
            }
        }
        self.backend = backend;
    }

    /// Turns the user's picture into a wallpaper, aside, because it can take a while.
    pub fn load_paper(&mut self) {
        let (look, screen) = (self.config.look.clone(), self.output_size());
        if art::ours(&look.wallpaper) {
            self.ui.paper = None;
            return;
        }
        let (out, incoming) = channel::channel::<Result<Grid, String>>();
        let stamp = look.stamp;
        let added = self.handle.insert_source(incoming, move |event, _, state| {
            let channel::Event::Msg(made) = event else { return };
            // the settings may have changed again meanwhile
            if state.config.look.stamp != stamp {
                return;
            }
            match made {
                Ok(grid) => {
                    // another key than before, so it is looked at again
                    (state.ui.paper, state.ui.paper_key) = (Some(grid), state.ui.paper_key.map(|((_, cells, _), tick)| ((u64::MAX, cells, false), tick)));
                }
                Err(why) => {
                    state.ui.paper = None;
                    state.say("The wallpaper can't be shown", &why);
                }
            }
            state.queue_redraw();
        });
        if added.is_ok() {
            std::thread::spawn(move || out.send(art::picture(&look, (screen.w + CW - 1) / CW, (screen.h + CH - 1) / CH)));
        }
    }

    /// The pointer, or what is dragged with it, at a place in the picture.
    pub fn cursor_elements(&mut self, renderer: &mut GlesRenderer, at: Point<f64, Logical>, out: &mut Vec<Elem>) {
        if matches!(&self.cursor_status, CursorImageStatus::Surface(s) if !s.alive()) {
            self.cursor_status = CursorImageStatus::default_named();
        }
        match &self.cursor_status {
            CursorImageStatus::Hidden => {}
            CursorImageStatus::Surface(surface) => {
                let hot = with_states(surface, |states| {
                    states.data_map.get::<CursorImageSurfaceData>().map(|d| d.lock().unwrap().hotspot).unwrap_or_default()
                });
                let at = (at - hot.to_f64()).to_physical(1.0).to_i32_round();
                out.extend(tree(renderer, surface, at, Kind::Cursor));
            }
            CursorImageStatus::Named(icon) => {
                let now = self.clock.now().into();
                let (frame, next) = self.cursor.frame(*icon, now);
                let at = at.to_physical(1.0).to_i32_round::<i32>() - Point::from(frame.hot);
                match MemoryRenderBufferRenderElement::from_buffer(renderer, at.to_f64(), &frame.buffer, None, None, None, Kind::Cursor) {
                    Ok(elem) => out.push(elem.into()),
                    Err(err) => warn!("could not upload the cursor: {err}"),
                }
                if let Some(next) = next {
                    self.wake_in(0, next);
                }
            }
        }
        if let Some((icon, offset)) = &self.dnd_icon {
            let at = (at + offset.to_f64()).to_physical(1.0).to_i32_round();
            out.extend(tree(renderer, icon, at, Kind::Unspecified));
        }
    }

    /// Draws again after a while: `which` is 0 for the next picture of an animated cursor, 1 for the snow.
    fn wake_in(&mut self, which: usize, after: Duration) {
        if !std::mem::replace(&mut self.timers[which], true) {
            let _ = self.handle.insert_source(Timer::from_duration(after), move |_, _, state| {
                state.timers[which] = false;
                state.queue_redraw();
                TimeoutAction::Drop
            });
        }
    }

    /// Every app surface that is on screen now.
    fn each_surface(&self, output: &Output, mut f: impl FnMut(&WlSurface)) {
        if let CursorImageStatus::Surface(surface) = &self.cursor_status {
            f(surface);
        }
        if self.lock.on {
            if let Some(lock) = &self.lock.surface {
                f(lock.wl_surface());
            }
            return;
        }
        for surface in self.x11.loose.iter().filter_map(|w| w.wl_surface()) {
            f(&surface);
        }
        for win in self.wm.visible() {
            if let Some(surface) = win.window.wl_surface() {
                PopupManager::popups_for_surface(&surface).for_each(|(p, _)| f(p.wl_surface()));
                f(&surface);
            }
        }
        for layer in layer_map_for_output(output).layers() {
            PopupManager::popups_for_surface(layer.wl_surface()).for_each(|(p, _)| f(p.wl_surface()));
            f(layer.wl_surface());
        }
        if let Some((icon, _)) = &self.dnd_icon {
            f(icon);
        }
    }

    fn note_shown(&self, output: &Output, shown: &RenderElementStates) {
        self.each_surface(output, |surface| {
            with_surfaces_surface_tree(surface, |surface, states| {
                update_surface_primary_scanout_output(
                    surface, output, states, shown, default_primary_scanout_output_compare,
                );
            });
        });
    }

    fn feedback(&self, output: &Output, shown: &RenderElementStates) -> OutputPresentationFeedback {
        let mut feedback = OutputPresentationFeedback::new(output);
        self.each_surface(output, |surface| {
            take_presentation_feedback_surface_tree(
                surface, &mut feedback, surface_primary_scanout_output,
                |surface, _| surface_presentation_feedback_flags_from_states(surface, shown),
            );
        });
        feedback
    }

    fn send_frames(&self, output: &Output) {
        let now = self.time();
        // covered surfaces still get a tick a second, so nothing waits forever
        let slow = Some(Duration::from_secs(1));
        self.each_surface(output, |surface| {
            send_frames_surface_tree(surface, output, now, slow, |surface, states| {
                // a window on the move is on screen as a picture, which the lists of what is shown know nothing of
                if self.moving { Some(output.clone()) } else { surface_primary_scanout_output(surface, states) }
            });
        });
        // somebody looks at these, even if the screen doesn't show them
        for surface in self.share.windows().filter_map(|id| self.wm.get(id)?.window.wl_surface()) {
            send_frames_surface_tree(&surface, output, now, None, |_, _| Some(output.clone()));
        }
    }

    /// The screen as tightly packed B, G, R, x rows.
    pub fn screenshot(&mut self, with_cursor: bool) -> Result<(Size<i32, Physical>, Vec<u8>), String> {
        let mut backend = std::mem::replace(&mut self.backend, Backend::Busy);
        let size = self.output_size().to_physical(1);
        let result = backend.renderer().ok_or("no renderer".to_string()).and_then(|renderer| {
            let elements = self.elements(renderer, with_cursor);
            paint(renderer, size, &elements).map_err(|err| err.to_string())
        });
        self.backend = backend;
        result.map(|pixels| (size, pixels))
    }
}

pub fn paint(renderer: &mut GlesRenderer, size: Size<i32, Physical>, elements: &[Elem]) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    let buffer = size.to_logical(1).to_buffer(1, Transform::Normal);
    let mut texture: GlesTexture = renderer.create_buffer(Fourcc::Xrgb8888, buffer)?;
    let mut target = renderer.bind(&mut texture)?;
    OutputDamageTracker::new(size, 1.0, Transform::Normal)
        .render_output(renderer, &mut target, 0, elements, color(BACKGROUND))
        .map_err(|err| err.to_string())?;
    let mapping = renderer.copy_framebuffer(&target, Rectangle::from_size(buffer), Fourcc::Xrgb8888)?;
    Ok(renderer.map_texture(&mapping)?.to_vec())
}

/// Under the text, or above it where there is no room, and never off the screen.
fn beside(text: Px, list: Size<i32, Logical>, screen: Px) -> Point<i32, Logical> {
    let (right, bottom) = (screen.loc.x + screen.size.w - list.w, screen.loc.y + screen.size.h - list.h);
    let under = text.loc.y + text.size.h;
    let y = if under > bottom { text.loc.y - list.h } else { under };
    (text.loc.x.min(right).max(screen.loc.x), y.min(bottom).max(screen.loc.y)).into()
}

pub fn tree(renderer: &mut GlesRenderer, surface: &WlSurface, at: Point<i32, Physical>, kind: Kind) -> Vec<Elem> {
    render_elements_from_surface_tree(renderer, surface, at, 1.0, 1.0, kind)
}
