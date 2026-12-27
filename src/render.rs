//! Turns the state into a picture, and decides when to draw the next one.

use std::time::Duration;

use smithay::{
    backend::{
        allocator::Fourcc,
        renderer::{
            Bind, ExportMem, Offscreen,
            damage::OutputDamageTracker,
            element::{
                Kind, RenderElementStates, default_primary_scanout_output_compare,
                memory::MemoryRenderBufferRenderElement,
                solid::SolidColorRenderElement,
                surface::{WaylandSurfaceRenderElement, render_elements_from_surface_tree},
                utils::CropRenderElement,
            },
            gles::{GlesRenderer, GlesTexture},
        },
    },
    desktop::{
        PopupManager, layer_map_for_output,
        utils::{
            OutputPresentationFeedback, send_frames_surface_tree, surface_presentation_feedback_flags_from_states,
            surface_primary_scanout_output, take_presentation_feedback_surface_tree,
            update_surface_primary_scanout_output, with_surfaces_surface_tree,
        },
    },
    input::pointer::{CursorImageStatus, CursorImageSurfaceData},
    output::Output,
    reexports::{
        calloop::timer::{TimeoutAction, Timer},
        wayland_server::protocol::wl_surface::WlSurface,
    },
    render_elements,
    utils::{IsAlive, Physical, Point, Rectangle, Size, Transform},
    wayland::{compositor::with_states, seat::WaylandFocus, shell::wlr_layer::Layer},
};
use tracing::warn;

use crate::{
    backend::Backend,
    input::Hit,
    state::Glyph,
    text::{CH, CW, Panel, color},
    ui::{self, frame_places},
};

render_elements! {
    pub Elem<=GlesRenderer>;
    Surface=WaylandSurfaceRenderElement<GlesRenderer>,
    Cropped=CropRenderElement<WaylandSurfaceRenderElement<GlesRenderer>>,
    Text=MemoryRenderBufferRenderElement<GlesRenderer>,
    Solid=SolidColorRenderElement,
}

pub const BACKGROUND: u32 = ui::theme::BG;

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

fn text(renderer: &mut GlesRenderer, panel: &Panel, (x, y): (i32, i32), out: &mut Vec<Elem>) {
    let at: Point<f64, Physical> = ((x * CW) as f64, (y * CH) as f64).into();
    match MemoryRenderBufferRenderElement::from_buffer(renderer, at, &panel.buffer, None, None, None, Kind::Unspecified) {
        Ok(elem) => out.push(elem.into()),
        Err(err) => warn!("could not upload text: {err}"),
    }
}

impl Glyph {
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
        drop(elements);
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

    /// Everything on screen, front to back.
    pub fn elements(&mut self, renderer: &mut GlesRenderer, with_cursor: bool) -> Vec<Elem> {
        let Some(output) = self.output.clone() else { return Vec::new() };
        let screen = self.output_size();
        let (cols, rows) = (screen.w / CW, screen.h / CH);
        let fullscreen = self.wm.has_fullscreen();
        let focused = self.wm.focused();
        let hot = self.hot_part();
        let hot_bar = if let Hit::Bar(part) = self.hover { part } else { None };
        self.ui.draw(&self.wm, (cols, rows), hot_bar, &mut self.fonts);
        let seen: Vec<u64> = self.wm.visible().iter().map(|w| w.id).collect();
        for win in self.wm.wins.iter_mut().filter(|w| seen.contains(&w.id) && !w.fullscreen) {
            let hot = hot.and_then(|(id, part)| (id == win.id).then_some(part));
            ui::draw_frame(win, focused == Some(win.id), hot, &mut self.fonts);
        }

        let hot_note = if let Hit::Note(id, part) = self.hover { Some((id, part)) } else { None };
        crate::notes::draw(&mut self.ui.notes, cols, hot_note, &mut self.fonts);

        let mut out = Vec::new();
        if with_cursor {
            self.cursor_elements(renderer, &mut out);
        }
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
        if let Some(menu) = &self.ui.menu {
            text(renderer, &menu.panel, (menu.rect.x, menu.rect.y), &mut out);
        }
        layers(renderer, Layer::Overlay, &mut out);
        for note in &self.ui.notes {
            text(renderer, &note.panel, (note.rect.x, note.rect.y), &mut out);
        }
        // menus go over every window, whichever they belong to
        for window in self.x11.loose.iter().rev() {
            if let Some(surface) = window.wl_surface() {
                out.extend(tree(renderer, &surface, window.geometry().loc.to_physical(1), Kind::Unspecified));
            }
        }
        for win in seen.iter().filter_map(|id| self.wm.get(*id)) {
            let Some(surface) = win.window.wl_surface() else { continue };
            let base = win.origin(screen) + win.window.geometry().loc;
            for (popup, at) in PopupManager::popups_for_surface(&surface) {
                let at = base + at - popup.geometry().loc;
                out.extend(tree(renderer, popup.wl_surface(), at.to_physical(1), Kind::Unspecified));
            }
        }
        if !fullscreen {
            layers(renderer, Layer::Top, &mut out);
            text(renderer, &self.ui.bar, (0, 0), &mut out);
        }
        for win in seen.iter().filter_map(|id| self.wm.get(*id)) {
            if !win.fullscreen {
                for (panel, at) in win.frame.iter().zip(frame_places(win.rect)) {
                    text(renderer, panel, at, &mut out);
                }
            }
            let content = win.content(screen).to_physical(1);
            if let Some(surface) = win.window.wl_surface() {
                let elems = tree(renderer, &surface, win.origin(screen).to_physical(1), Kind::Unspecified);
                if win.fullscreen {
                    // left whole, so it can go to the screen without being copied
                    out.extend(elems);
                } else {
                    let cut = |e| CropRenderElement::from_element(e, 1.0, content).map(Elem::from);
                    out.extend(elems.into_iter().filter_map(|e| if let Elem::Surface(e) = e { cut(e) } else { None }));
                }
            }
            if win.fullscreen {
                return out;
            }
            out.push(SolidColorRenderElement::from_buffer(&win.back, content.loc, 1.0, 1.0, Kind::Unspecified).into());
        }
        layers(renderer, Layer::Bottom, &mut out);
        layers(renderer, Layer::Background, &mut out);
        text(renderer, &self.ui.wallpaper, (0, 0), &mut out);
        out
    }

    fn cursor_elements(&mut self, renderer: &mut GlesRenderer, out: &mut Vec<Elem>) {
        if matches!(&self.cursor_status, CursorImageStatus::Surface(s) if !s.alive()) {
            self.cursor_status = CursorImageStatus::default_named();
        }
        let at = self.pointer.current_location();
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
                    self.wake_for_cursor(next);
                }
            }
        }
        if let Some((icon, offset)) = &self.dnd_icon {
            let at = (at + offset.to_f64()).to_physical(1.0).to_i32_round();
            out.extend(tree(renderer, icon, at, Kind::Unspecified));
        }
    }

    /// Draws again when an animated cursor is due for its next picture.
    fn wake_for_cursor(&mut self, after: Duration) {
        if !std::mem::replace(&mut self.cursor_timer, true) {
            let _ = self.handle.insert_source(Timer::from_duration(after), |_, _, state| {
                state.cursor_timer = false;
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
            send_frames_surface_tree(surface, output, now, slow, surface_primary_scanout_output);
        });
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

fn paint(renderer: &mut GlesRenderer, size: Size<i32, Physical>, elements: &[Elem]) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    let buffer = size.to_logical(1).to_buffer(1, Transform::Normal);
    let mut texture: GlesTexture = renderer.create_buffer(Fourcc::Xrgb8888, buffer)?;
    let mut target = renderer.bind(&mut texture)?;
    OutputDamageTracker::new(size, 1.0, Transform::Normal)
        .render_output(renderer, &mut target, 0, elements, color(BACKGROUND))
        .map_err(|err| err.to_string())?;
    let mapping = renderer.copy_framebuffer(&target, Rectangle::from_size(buffer), Fourcc::Xrgb8888)?;
    Ok(renderer.map_texture(&mapping)?.to_vec())
}

fn tree(renderer: &mut GlesRenderer, surface: &WlSurface, at: Point<i32, Physical>, kind: Kind) -> Vec<Elem> {
    render_elements_from_surface_tree(renderer, surface, at, 1.0, 1.0, kind)
}
