//! Turns the state into a picture, and decides when to draw the next one.

use std::{collections::HashMap, time::Duration};

use smithay::{
    backend::{
        allocator::Fourcc,
        renderer::{
            Bind, ExportMem, Offscreen, Renderer, TextureFilter,
            damage::OutputDamageTracker,
            element::{
                Element, Id, Kind, RenderElement, RenderElementStates, UnderlyingStorage, default_primary_scanout_output_compare,
                memory::{MemoryRenderBuffer, MemoryRenderBufferRenderElement},
                solid::SolidColorRenderElement,
                surface::{WaylandSurfaceRenderElement, render_elements_from_surface_tree},
                utils::{CropRenderElement, Relocate, RelocateRenderElement, RescaleRenderElement},
            },
            gles::{GlesError, GlesFrame, GlesRenderer, GlesTexture},
            utils::CommitCounter,
        },
    },
    desktop::{
        LayerSurface, PopupKind, PopupManager, layer_map_for_output,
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
    utils::{IsAlive, Logical, Physical, Point, Rectangle, Scale, Size, Transform},
    wayland::{compositor::with_states, seat::WaylandFocus, shell::wlr_layer::Layer},
};
use tracing::{error, info, warn};

use crate::{
    art,
    backend::Backend,
    canvas::{Picture, Px, px},
    config::{Behind, Corner, Effect, Look, Paper, ShadowOf, Switch},
    frame::{self, Part},
    input::{Drag, Hit},
    menu::Kind as MenuKind,
    motion::{Fx, Ghost, Moves, Run, Shot, Shown, ease, lerp, pose},
    shapes::{self, Blend, Clip, Paint, Rounded, Shape, Trim, inset},
    shell::{Win, Wm, picks},
    ways::{Course, Place, Way},
    snap::{self, Preview},
    state::Rune,
    text::{Panel, CH, CW, Fonts, Grid, Rgb, Style, color},
    theme,
    ui::{Intro, bar_strip, beside_bar},
};

render_elements! {
    pub Elem<=GlesRenderer>;
    Surface=WaylandSurfaceRenderElement<GlesRenderer>,
    Cropped=CropRenderElement<WaylandSurfaceRenderElement<GlesRenderer>>,
    Rounded=Rounded,
    Text=MemoryRenderBufferRenderElement<GlesRenderer>,
    Solid=SolidColorRenderElement,
    Shown=Shown,
    Shape=Shape,
}

render_elements! {
    /// What goes to the monitor: everything as big as the user wants it, in the light the user wants.
    pub Final<=GlesRenderer>;
    Elem=RescaleRenderElement<Elem>,
    Tint=Tint,
}

/// Colours the light of the whole screen, as a colour filter would: each part of it is multiplied.
pub struct Tint {
    id: Id,
    area: Rectangle<i32, Physical>,
    light: [f32; 3],
}

impl Element for Tint {
    fn id(&self) -> &Id {
        &self.id
    }
    fn current_commit(&self) -> CommitCounter {
        // the same light, the same number
        CommitCounter::from(self.light.iter().fold(0, |n, part| n * 1001 + (part * 1000.0) as usize))
    }
    fn src(&self) -> Rectangle<f64, smithay::utils::Buffer> {
        Rectangle::from_size((1.0, 1.0).into())
    }
    fn geometry(&self, _: Scale<f64>) -> Rectangle<i32, Physical> {
        self.area
    }
}

impl RenderElement<GlesRenderer> for Tint {
    fn draw(
        &self, frame: &mut GlesFrame<'_, '_>, _: Rectangle<f64, smithay::utils::Buffer>, dst: Rectangle<i32, Physical>,
        damage: &[Rectangle<i32, Physical>], _: &[Rectangle<i32, Physical>],
    ) -> Result<(), GlesError> {
        use smithay::backend::renderer::gles::ffi;
        // SAFETY: only how colours are mixed, and it is put back
        frame.with_context(|gl| unsafe { gl.BlendFunc(ffi::ZERO, ffi::SRC_COLOR) })?;
        let [r, g, b] = self.light;
        // not quite solid, or nothing would be mixed at all
        let drawn = frame.draw_solid(dst, damage, [r, g, b, 0.999].into());
        // SAFETY: as above
        frame.with_context(|gl| unsafe { gl.BlendFunc(ffi::ONE, ffi::ONE_MINUS_SRC_ALPHA) })?;
        drawn
    }
    fn underlying_storage(&self, _: &mut GlesRenderer) -> Option<UnderlyingStorage<'_>> {
        None
    }
}

/// Elements given in our own pixels, for a picture in real ones.
pub fn zoomed(elements: Vec<Elem>, zoom: f64) -> Vec<Final> {
    elements.into_iter().map(|e| RescaleRenderElement::from_element(e, (0, 0).into(), zoom).into()).collect()
}

/// Only to be seen when there is nothing at all, such as a lock that shows nothing.
/// A frame that takes longer than this to get to the monitor is lost.
const LATE: Duration = Duration::from_secs(2);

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

/// Puts a picture of ours on screen, stretched if a size is given. Without one it is as big as it was painted.
pub fn picture(
    renderer: &mut GlesRenderer, buffer: &MemoryRenderBuffer, at: Point<i32, Logical>, size: Option<Size<i32, Logical>>,
    alpha: f32, out: &mut Vec<Elem>,
) {
    let (at, real) = (at.to_physical(1).to_f64(), buffer.size());
    let (own, painted) = crate::canvas::unzoomed(real.w, real.h);
    let (whole, size) = (Rectangle::from_size(painted), size.unwrap_or(own));
    match MemoryRenderBufferRenderElement::from_buffer(renderer, at, buffer, Some(alpha.clamp(0.0, 1.0)), Some(whole), Some(size), Kind::Unspecified) {
        Ok(elem) => out.push(elem.into()),
        Err(err) => warn!("could not upload a picture: {err}"),
    }
}

/// A rectangle of one colour. `commit` has to change with the colour.
pub fn solid(id: &Id, area: Px, colour: Rgb, alpha: f32, commit: usize) -> Elem {
    SolidColorRenderElement::new(id.clone(), area.to_physical(1), CommitCounter::from(commit), color(colour) * alpha, Kind::Unspecified).into()
}

/// What it takes to draw one of our things.
pub struct Pen<'a> {
    pub renderer: &'a mut GlesRenderer,
    pub fonts: &'a mut Fonts,
    pub fx: &'a Fx,
    pub look: &'a Look,
    pub now: Duration,
    pub screen: Size<i32, Logical>,
    pub pointer: Point<i32, Logical>,
    /// the colours of a frame go around
    pub turning: bool,
    /// a window that is moved by hand, and how solid it is then
    pub carried: Option<(u64, f32)>,
}

impl Pen<'_> {
    /// Where something on the screen comes from or goes to.
    pub fn course(&self, way: Way, area: Px, button: Option<Px>, run: Option<Run>) -> Course {
        way.course(&Place { area, room: Rectangle::from_size(self.screen), button, pointer: self.pointer, dice: run.map_or(0, |run| run.dice()) })
    }

    /// The settings among the windows. Returns whether they are still moving.
    fn settings(&mut self, menu: &crate::menu::Menu, offset: Point<i32, Logical>, out: &mut Vec<Elem>) -> bool {
        let (look, now) = (self.look, self.now);
        let (t, effect, way, run) = match menu.demo.filter(|(.., run)| !run.over(now)) {
            Some((effect, way, true, run)) => (1.0 - run.at(now), effect, way, run),
            Some((effect, way, false, run)) => (run.at(now), effect, way, run),
            None => (menu.open.at(now), look.menus().0, look.menu_from, menu.open),
        };
        let area = Px::new(menu.rect.loc + offset, menu.rect.size);
        let course = self.course(way, area, menu.button, Some(run));
        self.appear(effect, course, &menu.picture.buffer, area, t, out);
        t < 1.0
    }

    /// A picture that comes (`t` from 0 to 1) or goes (from 1 to 0).
    pub fn appear(&mut self, effect: Effect, course: Course, buffer: &MemoryRenderBuffer, area: Px, t: f32, out: &mut Vec<Elem>) {
        if t >= 1.0 || effect == Effect::Off {
            return picture(self.renderer, buffer, area.loc, None, 1.0, out);
        }
        if effect.magic() {
            let mut whole = Vec::new();
            picture(self.renderer, buffer, (0, 0).into(), None, 1.0, &mut whole);
            if let Some(shot) = self.fx.shoot(self.renderer, area.size, whole, None, None) {
                return out.push(self.fx.magic(effect, course, false, &shot, area, t, 1.0, self.look, self.now));
            }
        }
        let (at, alpha) = pose(effect, course, area, self.look.curve.at(t), self.look);
        picture(self.renderer, buffer, at.loc, Some(at.size), alpha.min(ease(t)), out);
    }

    /// The same for something that is more than one picture, put together in a shot.
    pub fn appear_shot(&mut self, effect: Effect, course: Course, shot: &Shot, area: Px, t: f32, out: &mut Vec<Elem>) {
        out.push(if effect.magic() {
            self.fx.magic(effect, course, false, shot, area, t, 1.0, self.look, self.now)
        } else {
            let (at, alpha) = pose(effect, course, area, self.look.curve.at(t), self.look);
            self.fx.plain(shot, at, alpha.min(ease(t)), None)
        });
    }

    /// What is painted on a frame and the line around it, squeezed from the area they were made for into another.
    /// Returns what the app has to stay inside of.
    #[allow(clippy::too_many_arguments)]
    fn frame(&mut self, look: &Look, trim: &Trim, pieces: &[(MemoryRenderBuffer, Px)], line: Paint, from: Px, to: Px, (alpha, solid_part): (f32, f32), out: &mut Vec<Elem>) -> Option<Clip> {
        // the line would shine through the title that sits on it
        let own = if look.frame.written() { alpha * solid_part } else { alpha };
        for (buffer, piece) in pieces {
            let r = squeeze(*piece, from, to);
            picture(self.renderer, buffer, r.loc, (from.size != to.size).then_some(r.size), own, out);
        }
        // without a frame there is no line, either
        if look.frame.written() || frame::width(look) == 0 {
            return None;
        }
        let area = squeeze(frame::line(look, from.size.w, from.size.h), from, to);
        let width = frame::width(look);
        let line = Paint { area, radius: line.radius * to.size.w as f32 / from.size.w.max(1) as f32, ..line };
        self.shape(&trim.ring, shapes::around(area, inset(area, (line.radius.ceil() as i32).max(width) + 1)), &line, alpha * solid_part, out);
        Some(Clip { area: inset(area, width), radius: (line.radius - width as f32).max(0.0) })
    }

    /// Parts of a shape, in as many pieces.
    fn shape(&self, ids: &[Id], parts: impl IntoIterator<Item = Px>, paint: &Paint, alpha: f32, out: &mut Vec<Elem>) {
        let Some(program) = &self.fx.shape else { return };
        for (id, at) in ids.iter().zip(parts).filter(|(_, at)| !at.is_empty()) {
            out.push(Shape::new(program, id, at, paint, alpha.clamp(0.0, 1.0)).into());
        }
    }

    /// What a window throws on those behind it. `focus` is how much it has the keyboard.
    #[allow(clippy::too_many_arguments)]
    fn shadow(&self, look: &Look, trim: &Trim, whole: Px, radius: f32, (focus, floats): (f32, bool), alpha: f32, out: &mut Vec<Elem>) {
        let soft = look.shadow;
        // retro is flat
        let wanted = match look.shadow_of { ShadowOf::All => true, ShadowOf::Active => focus > 0.0, ShadowOf::Floating => floats };
        if soft == 0 || !wanted || look.shadow_strength == 0 || look.frame == crate::config::Frame::Retro {
            return;
        }
        let area = Px::new(whole.loc + Point::from((soft * look.shadow_right / 100, soft * look.shadow_down / 100)), whole.size);
        let paint = Paint { area, hole: whole, radius, soft: soft as f32, blend: Blend::of(&[look.shadow_color], 0.0), ..Paint::default() };
        let strength = look.shadow_strength as f32 / 100.0 * (0.6 + 0.4 * focus);
        self.shape(&trim.shadow, shapes::around(inset(area, -soft), inset(whole, radius.ceil() as i32)), &paint, alpha * strength, out);
    }

    /// Everything of a window, front to back; the shadow of a tile goes into `under`. Returns whether it is on the move.
    /// A small picture of a window, in the middle of a place.
    fn portrait(&mut self, shots: &mut HashMap<u64, (Shot, bool)>, wm: &mut Wm, id: u64, at: Px, alpha: f32) -> Option<Elem> {
        let win = wm.get_mut(id)?;
        let place = if win.fullscreen { Rectangle::from_size(self.screen) } else { win.moves.shown(self.now) };
        if !shots.get(&id).is_some_and(|(_, fresh)| *fresh) {
            let (mut here, mut below) = (Vec::new(), Vec::new());
            // as it is, not as it comes
            let open = win.open.take();
            self.window(win, Point::default() - place.loc, None, &mut here, &mut below);
            win.open = open;
            here.append(&mut below);
            let whole = self.fx.shoot(self.renderer, place.size, here, None, None)?;
            shots.insert(id, (crate::overview::shrink(self.fx, self.renderer, whole, at.size)?, true));
        }
        let shot = &shots.get(&id)?.0;
        let much = (at.size.w as f32 / place.size.w as f32).min(at.size.h as f32 / place.size.h as f32).min(1.0);
        let size = ((place.size.w as f32 * much) as i32, (place.size.h as f32 * much) as i32);
        let at = px(at.loc.x + (at.size.w - size.0) / 2, at.loc.y + (at.size.h - size.1) / 2, size.0.max(1), size.1.max(1));
        Some(self.fx.plain(shot, at, alpha, None))
    }

    /// What an app draws and nothing else, as see-through as it wants to be.
    fn bare(&mut self, win: &Win, offset: Point<i32, Logical>, out: &mut Vec<Elem>) {
        let Some(surface) = win.window.wl_surface() else { return };
        let at = win.content(self.screen).loc + offset - win.window.geometry().loc;
        let solid = win.solid() * win.opacity.map_or(1.0, |o| o as f32 / 100.0);
        out.extend(see_through(self.renderer, &surface, at.to_physical(1), solid));
    }

    /// Where such a window lets something through that is better out of focus: all of it is see-through, or it covers the
    /// window it belongs to and takes the clicks, such as a web page in a game. `drawn` is what there is of it.
    fn veil(&self, win: &Win, under: Px, offset: Point<i32, Logical>, drawn: &[Elem]) -> Option<Px> {
        let (at, solid) = (win.content(self.screen), win.solid());
        // one that can't be seen is only there to catch clicks
        if win.bare.is_none() || !self.look.popup_blur || solid < 0.05 {
            return None;
        }
        let covers = || at.size.w as i64 * at.size.h as i64 * 10 >= under.size.w as i64 * under.size.h as i64 * 9;
        let clicks = || win.window.surface_under((at.size.w as f64 / 2.0, at.size.h as f64 / 2.0), smithay::desktop::WindowSurfaceType::ALL).is_some();
        let at = Px::new(at.loc + offset, at.size);
        let holes = || {
            let solid = drawn.iter().flat_map(|e| e.opaque_regions(1.0.into()).into_iter().map(|mut r| (r.loc += e.geometry(1.0.into()).loc, r).1));
            !Rectangle::subtract_rects_many([at.to_physical(1)], solid).is_empty()
        };
        (solid < 1.0 || covers() && clicks() && holes()).then_some(at)
    }

    /// What lies there, out of focus. `under` is front to back; `small` are the pictures of the last time, to paint over.
    fn unfocused(&mut self, under: &[Elem], at: Px, small: &mut Vec<Shot>) -> Option<Elem> {
        let at = at.intersection(Rectangle::from_size(self.screen))?;
        let there = Point::from((-at.loc.x, -at.loc.y));
        let size = |step: i32| Size::<i32, Logical>::from(((at.size.w >> step).max(1), (at.size.h >> step).max(1)));
        let half = Scale::from((size(1).w as f64 / at.size.w as f64, size(1).h as f64 / at.size.h as f64));
        let under: Vec<_> = under.iter().map(|e| RelocateRenderElement::from_element(e, there, Relocate::Relative))
            .map(|e| RescaleRenderElement::from_element(e, Point::default(), half)).collect();
        // half as big four times: shrunk in one go it would flicker
        let mut had = std::mem::take(small).into_iter();
        for step in 1..=4 {
            let (to, old) = (size(step), had.next());
            let full = (to.w, to.h).into();
            let (shot, _) = match small.last() {
                None => self.fx.paint(self.renderer, to, full, &under, old),
                Some(last) => self.fx.paint(self.renderer, to, full, &[self.fx.plain(last, Rectangle::from_size(to), 1.0, None)], old),
            }?;
            small.push(shot);
        }
        small.last_mut().map(|last| self.fx.soft(last, at))
    }

    pub fn window(&mut self, win: &mut Win, offset: Point<i32, Logical>, hot: Option<Part>, out: &mut Vec<Elem>, under: &mut Vec<Elem>) -> bool {
        if win.bare.is_some() {
            self.bare(win, offset, out);
            return false;
        }
        let own = win.look.clone();
        let look = own.as_deref().unwrap_or(self.look);
        let coming = win.open.map_or(1.0, |run| run.at(self.now));
        if coming >= 1.0 {
            (win.whole, win.from) = (None, None);
            return self.body(win, offset, hot, out, under);
        }
        let place = win.moves.shown(self.now);
        let course = self.course(look.open_from, place, win.from, win.open);
        win.course = course;
        if !look.opens().magic() {
            return self.body(win, offset, hot, out, under);
        }
        // all of it is drawn aside as if it were there already, frame included, and written as one picture
        let (open, mut all) = (win.open.take(), Vec::new());
        self.body(win, Point::default() - place.loc, hot, &mut all, &mut Vec::new());
        win.open = open;
        let area = Px::new(place.loc + offset, place.size);
        match self.fx.shoot(self.renderer, area.size, all, None, win.whole.take()) {
            Some(whole) => {
                out.push(self.fx.magic(look.opens(), course, false, &whole, area, coming, 1.0, look, self.now));
                win.whole = Some(whole);
            }
            None => return self.body(win, offset, hot, out, under),
        }
        let line = frame::line(look, area.size.w, area.size.h);
        let below = if win.floating && !win.maximized { out } else { under };
        self.shadow(look, &win.trim, Px::new(area.loc + line.loc, line.size), frame::radius(look) as f32, (win.had_focus as u8 as f32, win.floating), coming * coming, below);
        true
    }

    /// The window itself, wherever it is on its way.
    fn body(&mut self, win: &mut Win, offset: Point<i32, Logical>, hot: Option<Part>, out: &mut Vec<Elem>, under: &mut Vec<Elem>) -> bool {
        let own = win.look.clone();
        let look = own.as_deref().unwrap_or(self.look);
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
            size: (area.size.w, area.size.h), title: &win.headline(look), tabs: (&win.tabs, win.tabs.iter().position(|(id, _)| *id == win.id).unwrap_or(0)), focused: win.had_focus, maximized: win.maximized, wants: win.hangs || win.calls.is_some(), lit, hot,
        };
        win.places = frame::draw(&mut win.frame, &info, look, self.fonts);
        // a shader does its part afterwards
        let effect = if look.opens().magic() { Effect::Fade } else { look.opens() };
        let (at, alpha) = pose(effect, win.course, area, look.open_curve.unwrap_or(look.curve).at(coming), look);
        let focus = if win.had_focus { lit } else { 1.0 - lit };
        let (solid_part, dark) = look.seen(focus, win.opacity);
        let solid_part = solid_part * self.carried.filter(|(id, _)| *id == win.id).map_or(1.0, |(_, part)| part);
        self.turning |= win.had_focus && look.frame_spin > 0.0 && look.endless();
        let whole = squeeze(frame::line(look, area.size.w, area.size.h), area, at);
        let radius = frame::radius(look) as f32 * at.size.w as f32 / area.size.w.max(1) as f32;
        let edge = Clip { area: whole, radius };
        let clip = self.frame(look, &win.trim, &pieces(win), frame::paint(look, win.had_focus, lit, now), area, at, (alpha, solid_part), out);
        let content = win.geo.content(area);
        let geo = win.window.geometry();
        let pulled = gliding && win.stretch;
        if coming >= 1.0 {
            win.open = None;
        }
        let to = squeeze(px(content.loc.x - area.loc.x, content.loc.y - area.loc.y, content.size.w, content.size.h), area, at);
        if dark > 0.0 {
            // on the app alone: the frame shows by itself who has the keyboard
            let inner = clip.unwrap_or(Clip { area: to, radius: 0.0 });
            let paint = Paint { area: inner.area, radius: inner.radius, blend: Blend::of(&[0], 0.0), ..Paint::default() };
            self.shape(std::slice::from_ref(&win.trim.shade), [to], &paint, dark * alpha.clamp(0.0, 1.0) * coming, out);
        }
        let moving = 'app: {
            // drawn aside first, then as a picture
            if (coming < 1.0 || pulled) && let Some(surface) = &surface {
                let size = if pulled && geo.size.w > 0 && geo.size.h > 0 { geo.size } else { content.size };
                let elems = cut(tree(self.renderer, surface, (-geo.loc.x, -geo.loc.y).into(), Kind::Unspecified), Rectangle::from_size(size));
                if let Some(live) = self.fx.shoot(self.renderer, size, elems, Some(color(look.theme.background)), win.live.take()) {
                    if let Some(old) = win.old.as_ref().filter(|_| pulled) {
                        out.push(self.fx.plain(old, to, (1.0 - win.moves.progress(now)) * solid_part, clip));
                    }
                    out.push(self.fx.plain(&live, to, alpha * solid_part, clip));
                    // the first one is how it looked before
                    if pulled && win.old.is_none() { win.old = Some(live) } else { win.live = Some(live) }
                    break 'app true;
                }
            }
            if !pulled {
                (win.old, win.live) = (None, None);
            }
            let mut open = vec![to.to_physical(1)];
            if let Some(surface) = &surface {
                let mut from = content.loc - geo.loc;
                if win.fullscreen {
                    from += Point::from((((content.size.w - geo.size.w) / 2).max(0), ((content.size.h - geo.size.h) / 2).max(0)));
                }
                for elem in cut(see_through(self.renderer, surface, from.to_physical(1), solid_part), content) {
                    let at = elem.geometry(1.0.into()).loc;
                    open = Rectangle::subtract_rects_many(open, elem.opaque_regions(1.0.into()).into_iter().map(|mut r| {
                        r.loc += at;
                        r
                    }));
                    out.push(match (elem, clip, &self.fx.clip) {
                        (Elem::Cropped(elem), Some(clip), Some(program)) => Rounded::new(elem, program, clip).map_or_else(Elem::from, Elem::from),
                        (elem, ..) => elem,
                    });
                }
            }
            // where one can see through it, and where the app leaves something empty
            if !open.is_empty() {
                self.behind(look, &win.trim, to, edge, solid_part, geo.size.w < content.size.w || geo.size.h < content.size.h, out);
            }
            gliding || lit < 1.0
        };
        // behind the title
        if !look.frame.written() && frame::has_row(look) {
            let row = px(whole.loc.x, whole.loc.y, whole.size.w, to.loc.y - whole.loc.y);
            let paint = Paint { area: whole, radius, blend: Blend::of(&[look.theme.background], 0.0), ..Paint::default() };
            self.shape(std::slice::from_ref(&win.trim.row), [row], &paint, alpha * solid_part, out);
        }
        // on tiles a shadow would only make the others dirty
        let below = if win.floating && !win.maximized { out } else { under };
        if look.snow && look.snow_depth > 0.0 && look.endless() && !look.calm && coming >= 1.0 && !win.maximized && !win.fullscreen {
            if let Some((snow, at, alpha)) = win.drift.lie(whole, look, self.fonts, now, win.id as u32) {
                picture(self.renderer, &snow, at, None, alpha, below);
            }
        } else {
            win.drift = Default::default();
        }
        let moving = moving || win.drift.falls();
        self.shadow(look, &win.trim, whole, radius, (focus, win.floating), alpha * coming, below);
        moving
    }

    /// What shows through a window.
    #[allow(clippy::too_many_arguments)]
    fn behind(&self, look: &Look, trim: &Trim, at: Px, edge: Clip, solid_part: f32, empty: bool, out: &mut Vec<Elem>) {
        let paint = Paint { area: edge.area, radius: edge.radius, blend: Blend::of(&[look.theme.background], 0.0), ..Paint::default() };
        let plain = |alpha: f32, out: &mut Vec<Elem>| self.shape(std::slice::from_ref(&trim.back), [at], &paint, alpha, out);
        if look.behind == Behind::Colour {
            plain(1.0, out);
        } else if empty {
            plain(solid_part, out);
        }
    }

    fn ghost(&mut self, ghost: &mut Ghost, offset: Point<i32, Logical>, out: &mut Vec<Elem>) {
        let own = ghost.look.clone();
        let look = own.as_deref().unwrap_or(self.look);
        let left = 1.0 - ghost.run.at(self.now);
        let area = Px::new(ghost.area.loc + offset, ghost.area.size);
        let effect = look.closes();
        if ghost.into.is_none() && effect.magic() {
            if ghost.whole.is_none() {
                let mut all = Vec::new();
                let (at, alpha) = (Rectangle::from_size(area.size), std::mem::replace(&mut ghost.alpha, 1.0));
                self.left_over(ghost, look, at, at, 1.0, &mut all);
                ghost.alpha = alpha;
                ghost.whole = self.fx.shoot(self.renderer, area.size, all, None, None);
            }
            if let Some(whole) = &ghost.whole {
                let course = self.course(look.close_to, ghost.area, None, Some(ghost.run));
                out.push(self.fx.magic(effect, course, true, whole, area, left, ghost.alpha, look, self.now));
                let line = frame::line(look, area.size.w, area.size.h);
                let shown = ghost.alpha * left * left;
                return self.shadow(look, &ghost.trim, Px::new(area.loc + line.loc, line.size), frame::radius(look) as f32, (ghost.focused as u8 as f32, ghost.floats), shown, out);
            }
        }
        let (at, alpha) = match ghost.into {
            // it gets faster on the way, as if something pulled it in
            Some(to) => (between(area, to, (1.0 - left).powi(2)), (left * 4.0).min(1.0)),
            None => {
                let course = self.course(look.close_to, ghost.area, None, Some(ghost.run));
                pose(effect, course, area, 1.0 - look.close_curve.map_or(1.0 - left, |curve| curve.at(1.0 - left)), look)
            }
        };
        self.left_over(ghost, look, area, at, alpha, out);
        let whole = squeeze(frame::line(look, area.size.w, area.size.h), area, at);
        let radius = frame::radius(look) as f32 * at.size.w as f32 / area.size.w.max(1) as f32;
        self.shadow(look, &ghost.trim, whole, radius, (ghost.focused as u8 as f32, ghost.floats), ghost.alpha * alpha, out);
    }

    /// What there is to see of a window that is gone, without its shadow.
    fn left_over(&mut self, ghost: &Ghost, look: &Look, area: Px, at: Px, alpha: f32, out: &mut Vec<Elem>) {
        let shown = ghost.alpha * alpha;
        let clip = self.frame(look, &ghost.trim, &ghost.frame, frame::paint(look, ghost.focused, 1.0, self.now), area, at, (shown, 1.0), out);
        let to = squeeze(px(ghost.content.loc.x - ghost.area.loc.x, ghost.content.loc.y - ghost.area.loc.y, ghost.content.size.w, ghost.content.size.h), area, at);
        out.push(self.fx.plain(&ghost.shot, to, shown, clip));
        let whole = squeeze(frame::line(look, area.size.w, area.size.h), area, at);
        let radius = frame::radius(look) as f32 * at.size.w as f32 / area.size.w.max(1) as f32;
        if !look.frame.written() && frame::has_row(look) {
            let row = px(whole.loc.x, whole.loc.y, whole.size.w, to.loc.y - whole.loc.y);
            let paint = Paint { area: whole, radius, blend: Blend::of(&[look.theme.background], 0.0), ..Paint::default() };
            self.shape(std::slice::from_ref(&ghost.trim.row), [row], &paint, shown, out);
        }
    }
}

/// On the way from one place to another.
pub fn between(a: Px, b: Px, t: f32) -> Px {
    let on = |a: i32, b: i32| lerp(a as f64, b as f64, t).round() as i32;
    px(on(a.loc.x, b.loc.x), on(a.loc.y, b.loc.y), on(a.size.w, b.size.w).max(1), on(a.size.h, b.size.h).max(1))
}

/// A part of `from`, given from its corner, as it lies on screen when all of it is drawn as `to`.
pub fn squeeze(part: Px, from: Px, to: Px) -> Px {
    let x = |n: i32| to.loc.x + (n as f64 * to.size.w as f64 / from.size.w.max(1) as f64).round() as i32;
    let y = |n: i32| to.loc.y + (n as f64 * to.size.h as f64 / from.size.h.max(1) as f64).round() as i32;
    let (left, top) = (x(part.loc.x), y(part.loc.y));
    px(left, top, x(part.loc.x + part.size.w) - left, y(part.loc.y + part.size.h) - top)
}

fn pieces(win: &Win) -> Vec<(MemoryRenderBuffer, Px)> {
    win.frame.iter().zip(win.places).filter(|(p, _)| p.size().0 > 0).map(|(p, (x, y))| (p.buffer.clone(), px(x, y, p.size().0, p.size().1))).collect()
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
        self.look_below();
        self.sort_scribe();
        // changes made while drawing ask for another frame
        self.redraw = Redraw::Waiting { again: false };
        match self.render() {
            Outcome::Shown => self.expect_frame(),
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
        self.sent = None;
        let again = self.redraw == Redraw::Waiting { again: true };
        if matches!(self.redraw, Redraw::Waiting { .. }) {
            self.redraw = Redraw::Idle;
        }
        if again {
            self.queue_redraw();
        }
    }

    /// The monitor says when it shows a frame, and the next one waits for that. After sleep or trouble with the card it may
    /// never say so, and nothing would move anymore.
    fn expect_frame(&mut self) {
        self.sent = Some(self.time());
        if std::mem::replace(&mut self.expects, true) {
            return;
        }
        let _ = self.handle.insert_source(Timer::from_duration(LATE), |_, _, state| {
            let since = state.sent.map(|at| state.time().saturating_sub(at));
            if let Some(since) = since.filter(|since| *since < LATE) {
                return TimeoutAction::ToDuration(LATE - since);
            }
            state.expects = false;
            if since.is_some()
                && let Backend::Drm(drm) = &mut state.backend
                && drm.start_over()
            {
                warn!("a frame never got to the screen");
                state.frame_done();
                state.queue_redraw();
            }
            TimeoutAction::Drop
        });
    }

    /// Everything on the graphics card is gone, or the user thinks it looks like that: makes all of it again.
    pub fn renew(&mut self) {
        self.renewed = self.time();
        match self.backend.renew(self.pixels()) {
            Ok(()) => info!("started the graphics again"),
            Err(err) => return error!("can't start the graphics again: {err}"),
        }
        self.fx = None;
        self.ghosts.clear();
        (self.ui.intro, self.ui.shed) = (None, None);
        self.ui.shots.clear();
        // this one is only kept on the card
        (self.ui.wallpaper, self.ui.paper_key) = (Panel::new(), None);
        if matches!(self.ui.paper, Some(art::Made::Photo(_))) {
            self.ui.paper_of = None;
            self.load_paper();
        }
        if let Some(map) = &mut self.ui.map {
            map.forget();
        }
        for win in &mut self.wm.wins {
            win.small.clear();
            (win.old, win.live, win.whole, win.last) = (None, None, None, None);
        }
        self.queue_redraw();
    }

    pub fn frame_time(&self) -> Duration {
        let refresh = self.output.as_ref().and_then(|o| o.current_mode()).map_or(60_000, |m| m.refresh.max(1));
        Duration::from_secs_f64(1000.0 / refresh as f64)
    }

    fn render(&mut self) -> Outcome {
        let Some(output) = self.output.clone() else { return Outcome::Paused };
        if self.dark {
            self.confirm_lock();
            return Outcome::Paused;
        }
        let (now, zoom) = (self.time(), self.zoom());
        if now < self.patience && self.ui.paper_of.is_some() && self.ui.paper.is_none() {
            self.wake_in(2, self.patience - now);
            return Outcome::Paused;
        }
        let turning = self.turn_light(now) | self.step_lens();
        let mut backend = std::mem::replace(&mut self.backend, Backend::Busy);
        let mut elements = zoomed(backend.renderer().map(|r| self.elements(r, true)).unwrap_or_default(), zoom);
        let shown = self.through_screen(&mut backend, &elements, now);
        let whole = shown.is_some();
        // only the eyes in front of the monitor get to see these
        let (real, seen) = shown.map(|(shown, seen)| (std::mem::replace(&mut elements, vec![shown]), seen)).unzip();
        let light = self.light();
        if light != [1.0; 3] {
            elements.insert(0, Tint { id: self.ui.tint.clone(), area: Rectangle::from_size(self.pixels()), light }.into());
        }
        let sharp = self.lens.zoom > 1.0 && self.config.zoom.sharp;
        if let Some(renderer) = backend.renderer().filter(|_| sharp) {
            let _ = renderer.upscale_filter(TextureFilter::Nearest);
        }
        let result = backend.draw(&elements);
        if let Some(renderer) = backend.renderer().filter(|_| sharp) {
            let _ = renderer.upscale_filter(TextureFilter::Linear);
        }
        if light != [1.0; 3] {
            elements.remove(0);
        }
        if let Some(real) = real {
            elements = real;
        }
        if whole && self.config.look.endless() && self.config.look.screen_code.contains("time") {
            self.wake_in(3, Duration::from_millis(33));
        }
        if result.is_some() && let Some(renderer) = backend.renderer() {
            self.send_casts(renderer, &elements, self.pointer_parts);
        }
        drop(elements);
        if self.moving || turning {
            self.queue_redraw();
        }
        // asking would take the window away from the renderer before the frame is in it
        if !matches!(backend, Backend::Winit(_)) && backend.renderer().is_some_and(|r| r.lost()) {
            self.backend = backend;
            self.queue_redraw();
            // not over and over, if it stays like that
            if now >= self.renewed + Duration::from_secs(1) {
                warn!("the graphics card was reset");
                self.renew();
            }
            return Outcome::Unchanged;
        }
        let drew = matches!(result, Some((true, _)));
        let outcome = match result {
            Some((changed, states)) => {
                // the monitor shows one picture then, and the apps are on that one
                let states = seen.unwrap_or(states);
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
            self.frames += 1;
            self.finish_copies();
        }
        outcome
    }

    /// The screen as a shader of the user's shows it, or the magnifier, if one of them is on.
    fn through_screen(&mut self, backend: &mut Backend, elements: &[Final], now: Duration) -> Option<(Final, RenderElementStates)> {
        let view = self.lens_view();
        let (size, fx) = (self.pixels(), self.fx.as_mut()?);
        let old = fx.screen_shot.take();
        let renderer = backend.renderer().filter(|_| fx.screen.is_some() || view.is_some())?;
        let (shot, seen) = fx.paint(renderer, (size.w, size.h).into(), (size.w, size.h).into(), elements, old)?;
        let elem = fx.through_screen(shot, view, &self.config.look, now);
        Some((RescaleRenderElement::from_element(elem, (0, 0).into(), 1.0).into(), seen))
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
        let (now, screen, pixels, zoom) = (self.time(), self.output_size(), self.pixels(), self.zoom());
        let size = (screen.w, screen.h);
        crate::canvas::set_zoom(zoom as f32);
        self.moving = false;
        if self.fx.is_none() {
            let fx = Fx::new(renderer, &self.config.look, &mut self.fonts);
            for name in &fx.wrong {
                let file = self.config.value(name);
                self.say(&format!("{file} doesn't work"), &format!("The graphics card can't read the shader. What it says is in {}", crate::log_path().display()));
            }
            self.fx = Some(fx);
            // from this moment on: making the shaders took a while
            let look = &self.config.look;
            self.curtain = (look.curtain().0 != Effect::Off).then(|| (Run::new(self.time(), look.welcome_time as u32, look), false));
        }
        self.fx.as_mut().unwrap().next_frame();
        self.ghosts.retain(|g| !g.run.over(now));
        self.ui.notes_gone.retain(|n| !n.run.over(now));
        self.ui.menu_gone.take_if(|(_, run)| run.over(now));

        self.place_lists();
        self.sweep_map();

        let fading = !self.lock.on && self.ready_desk(now);
        self.moving |= fading | self.gathers(now);
        self.moving |= !self.lock.on && self.ui.map.is_none() && self.ready_dock(now);

        let mut out = Vec::new();
        if with_cursor {
            self.pick_elements(renderer, &mut out);
            self.cursor_elements(renderer, self.pointer.current_location(), &mut out);
            if !self.lock.on {
                self.trail_elements(renderer, &mut out);
            }
        }
        self.pointer_parts = out.len();
        if !self.lock.on {
            let (room, pointer) = (self.desk_room(), self.pointer.current_location().to_i32_floor());
            self.desk.draw_carried(renderer, &self.config, room, pointer, now, &mut self.fonts, &mut out);
        }
        if self.lock.on && self.lock.gate.is_none() {
            // nothing else, whatever happens to the lock; an empty screen is the background colour
            if let Some(lock) = self.lock.surface.as_ref().filter(|s| s.alive()) {
                out.extend(tree(renderer, lock.wl_surface(), (0, 0).into(), Kind::Unspecified));
            }
            return out;
        }
        if self.gate_elements(renderer, now, &mut out) {
            return out;
        }
        self.ask_elements(renderer, now, &mut out);
        let some_layers = |renderer: &mut GlesRenderer, layer: Layer, which: &dyn Fn(&LayerSurface) -> bool, out: &mut Vec<Elem>| {
            let map = layer_map_for_output(&output);
            for surface in map.layers_on(layer).rev().filter(|l| which(l)) {
                let Some(geo) = map.layer_geometry(surface) else { continue };
                for (popup, at) in PopupManager::popups_for_surface(surface.wl_surface()) {
                    let at = geo.loc + at - popup.geometry().loc;
                    out.extend(tree(renderer, popup.wl_surface(), at.to_physical(1), Kind::Unspecified));
                }
                out.extend(tree(renderer, surface.wl_surface(), geo.loc.to_physical(1), Kind::Unspecified));
            }
        };
        let layers = |renderer: &mut GlesRenderer, layer: Layer, out: &mut Vec<Elem>| some_layers(renderer, layer, &|l| !picks(l), out);
        some_layers(renderer, Layer::Overlay, &picks, &mut out);
        let hot = self.hot_part();
        let hot_bar = match (self.walking(), &self.hover) {
            (Some((_, part)), _) => Some((part, self.bar_point().into())),
            (None, Hit::Bar(Some(part))) => Some((*part, self.bar_point().into())),
            _ => None,
        };
        let hot_note = if let Hit::Note(id, part) = self.hover { Some((id, part)) } else { None };
        let carried = self.drag.as_ref().filter(|d| matches!(d, Drag::Move { moved: true, .. })).map(|d| d.id());
        let carrying = carried.is_some();
        let landing = self.landing_place();
        let quiet = self.quiet_now();
        let tiling = self.plan(self.wm.ws).kind;
        // the settings may have the keyboard instead
        let focused = self.wm.front().filter(|_| !self.ui.typing_in_settings());
        let (scene, changing) = (self.wm.scene(now, screen, self.config.look.downwards()), self.wm.changing(now));
        let pointer = self.pointer.current_location().to_i32_floor();
        let Self { desk, dock, ui, wm, fonts, fx, config, ghosts, moving, share, modules, mode, .. } = self;
        let look = &config.look;
        *moving |= changing || !ghosts.is_empty() || !ui.notes_gone.is_empty() || ui.menu_gone.is_some();
        ui.sharing = share.active();
        (ui.signs.quiet, ui.signs.free) = (quiet, config.window_mode == crate::config::WindowMode::Free);
        ui.signs.tiling = (tiling.sign(), crate::settings::word("tiling", tiling.name()).unwrap_or(tiling.name()));
        ui.mode.clone_from(mode);
        ui.set_says(modules.iter().map(|m| m.says.clone()).collect());
        *moving |= ui.draw_bar(wm, look, size, hot_bar, carrying, fonts, now);
        let (bar, room) = (bar_strip(look, size), crate::dock::beside(config, beside_bar(look, size), false));
        *moving |= ui.draw_quick(config, size, wm.ws, fonts, now);
        let tip = ui.draw_tip(wm, look, bar, screen, fonts, now);
        let beside = ui.menu.as_ref().filter(|m| matches!(m.kind, crate::menu::Kind::Drop(_))).map(|m| m.rect);
        crate::notes::draw(&mut ui.notes, crate::notes::clear_of(room, beside, config), config, hot_note, fonts, now);
        for menu in ui.menu.iter_mut().chain(&mut ui.parked) {
            *moving |= menu.draw(look, fonts, now);
        }
        let shelf = ui.draw_words(look, screen, fonts);
        match (landing, &mut ui.preview) {
            (Some(place), preview) => {
                let new = || Preview { picture: Picture::default(), moves: Moves::default(), came: Run::new(now, 300, look), going: None };
                let p = preview.take_if(|p| p.going.is_none()).unwrap_or_else(new);
                let p = preview.insert(p);
                p.moves.go(place, now, look.move_time as u32 * 3 / 4, look);
                let size = (place.size.w, place.size.h);
                p.picture.show((look.stamp, size), || snap::preview(size, look, fonts));
            }
            (None, Some(p)) if p.going.is_none() => p.going = Some(Run::new(now, 220, look)),
            _ => {}
        }
        ui.preview.take_if(|p| p.going.is_some_and(|run| run.over(now)));
        let mut pen = Pen { renderer, fonts, fx: fx.as_ref().unwrap(), look, now, screen, turning: false, carried: carried.map(|id| (id, config.drag_opacity as f32 / 100.0)), pointer };
        let mut pane = Vec::new();
        if let Some(p) = &ui.preview {
            let (t, shown) = (p.came.at(now), p.moves.shown(now));
            *moving |= t < 1.0 || p.going.is_some() || p.moves.moving(now);
            let there = p.going.map_or(ease(t), |run| 1.0 - run.at(now));
            if t < 1.0 && look.opens().magic() {
                let course = pen.course(look.open_from, shown, None, Some(p.came));
                pen.appear(look.opens(), course, &p.picture.buffer, shown, t, &mut pane);
            } else {
                picture(pen.renderer, &p.picture.buffer, shown.loc, Some(shown.size), there, &mut pane);
            }
            let inset = look.gaps / 2 + 3;
            let glass = px(shown.loc.x + inset, shown.loc.y + inset, (shown.size.w - 2 * inset).max(1), (shown.size.h - 2 * inset).max(1));
            pane.push(solid(&ui.pane, glass, look.theme.accent, 0.16 * there, look.stamp as usize * 1001 + (there * 1000.0) as usize));
        }

        // the side of the screen they are at
        let edge = match config.notes {
            Corner::TopLeft | Corner::BottomLeft => px(-2, 0, 1, screen.h),
            Corner::TopRight | Corner::BottomRight => px(screen.w + 1, 0, 1, screen.h),
            Corner::Top => px(0, -2, screen.w, 1),
            Corner::Bottom => px(0, screen.h + 1, screen.w, 1),
        };
        for note in &ui.notes {
            let t = note.came.at(now);
            *moving |= t < 1.0 || note.moves.moving(now);
            let area = Px::new(note.moves.shown(now).loc, note.rect.size);
            let course = pen.course(look.notes_from, area, Some(edge), Some(note.came));
            pen.appear(look.cards().0, course, &note.picture.buffer, area, t, &mut out);
        }
        for note in &ui.notes_gone {
            let course = pen.course(look.notes_from, note.rect, Some(edge), Some(note.run));
            pen.appear(look.cards().1, course, &note.picture.buffer, note.rect, 1.0 - note.run.at(now), &mut out);
        }
        // over the field it is for
        if shelf {
            picture(pen.renderer, &ui.shelf.picture.buffer, ui.shelf.rect.loc, None, 1.0, &mut out);
        }
        if ui.menu.is_none() && ui.menu_gone.is_none() {
            ui.shots.clear();
        }
        // the menu, the one that just went, and the shade under them
        let mut shade = 0.0f32;
        let menus = ui.menu.iter().filter(|m| !m.is_window()).map(|m| (m, m.open.at(now), look.menus().0, look.menu_from)).chain(ui.menu_gone.iter().map(|(m, run)| (m, 1.0 - run.at(now), look.menus().1, look.menu_from)));
        for (menu, t, effect, way) in menus {
            *moving |= t < 1.0;
            // small windows, once the menu is there
            let there = ((t - 0.5) * 2.0).clamp(0.0, 1.0);
            for (id, r) in menu.pictures() {
                out.extend(pen.portrait(&mut ui.shots, wm, id, r, there));
            }
            // it goes back to where it came from
            let area = menu.shown(now);
            let course = pen.course(way, area, menu.button, Some(menu.open));
            pen.appear(effect, course, &menu.picture.buffer, area, t, &mut out);
            // switching windows is quick; the screen shouldn't flicker for it
            if !matches!(menu.kind, MenuKind::Windows | MenuKind::Drop(_) | MenuKind::Settings | MenuKind::Choose) {
                shade = shade.max(t);
            }
        }
        if let Some(gauge) = &ui.gauge {
            let edge = crate::quick::edge(config.quick.at, size);
            let (effect, t, run) = match gauge.going {
                Some(run) => (look.cards().1, 1.0 - run.at(now), run),
                None => (look.cards().0, gauge.came.at(now), gauge.came),
            };
            let course = pen.course(look.notes_from, gauge.rect, Some(edge), Some(run));
            pen.appear(effect, course, &gauge.picture.buffer, gauge.rect, t, &mut out);
        }
        if let Some(tip) = ui.tip.as_ref().filter(|_| tip) {
            picture(pen.renderer, &tip.picture.buffer, tip.rect.loc, None, 1.0, &mut out);
        }
        if shade > 0.0 {
            out.push(solid(&ui.shade, Rectangle::from_size(screen), 0x000000, look.lists.dim as f32 / 100.0 * shade, (shade * 1000.0) as usize));
        }
        ui.over = out.len();
        ui.shed.take_if(|(_, run)| run.over(now));
        if let Some((shot, run)) = &ui.shed {
            *moving = true;
            let (whole, left, effect) = (Rectangle::from_size(screen), 1.0 - run.at(now), look.changes());
            let course = pen.course(look.wallpaper_from, whole, None, Some(*run));
            out.push(if effect.magic() {
                pen.fx.magic(effect, course, true, shot, whole, left, 1.0, look, now)
            } else {
                let far = Look { slide_by: if course.slides().0 == 0.0 { screen.h } else { screen.w }, ..look.clone() };
                let (at, _) = pose(effect, course.back(), whole, look.curve.at(left), &far);
                // what shows through is the new one, and that comes the way everything comes: fast at first
                pen.fx.plain(shot, at, if effect == Effect::Fade { (1.0 - look.curve.at(1.0 - left)).clamp(0.0, 1.0) } else { 1.0 }, None)
            });
        }
        layers(pen.renderer, Layer::Overlay, &mut out);
        let snow_at = out.len();
        // menus go over every window, whichever they belong to
        for window in self.x11.loose.iter().rev() {
            if let Some(surface) = window.wl_surface() {
                out.extend(see_through(pen.renderer, &surface, window.geometry().loc.to_physical(1), window.opacity()));
            }
        }

        if let Some(map) = &mut ui.map {
            layers(pen.renderer, Layer::Top, &mut out);
            if bar.size.h > 0 {
                picture(pen.renderer, &ui.bar.buffer, bar.loc, None, 1.0, &mut out);
            }
            let cells = paper_cells(look, pixels);
            let letter = letter_size(look) as f64;
            let paper_size = Size::from((((cells.0 * CW) as f64 * letter / zoom), ((cells.1 * CH) as f64 * letter / zoom))).to_i32_round();
            let paper = (config.overview.paper && ui.paper_key.is_some()).then_some(&ui.wallpaper.buffer);
            *moving |= pen.map(map, wm, paper, paper_size, &config.overview, &mut out);
            if !*moving {
                // the small windows go on living, a bit slower
                self.wake_in(5, Duration::from_millis(100));
            }
            return out;
        }

        let on_the_way = |w: &Win| w.moves.moving(now) || w.open.is_some_and(|run| !run.over(now));
        // a fullscreen window hides the rest, but not before it is there
        let covered = !changing && ghosts.is_empty() && wm.has_fullscreen()
            && wm.visible().iter().any(|w| w.fullscreen && !on_the_way(w));
        let desk_room = crate::dock::beside(config, crate::bar::free_of_bar(look, size), true);
        let (mut windows, mut behind) = (Vec::new(), Vec::new());
        let mut open_desktop = true;
        // the new one is written from the side it lies on
        let travel = match (wm.ws > wm.before, look.downwards()) {
            (true, false) => Way::Right, (false, false) => Way::Left, (true, true) => Way::Bottom, (false, true) => Way::Top,
        };
        let travel = pen.course(travel, Rectangle::from_size(screen), None, None);
        // the settings stand among the windows
        let mut own = ui.window().filter(|m| !(m.stand.parked && wm.wins.iter().any(|w| w.ws == m.stand.ws && w.fullscreen && !w.minimized)));
        for (ws, offset, amount) in &scene {
            let (offset, mut here, mut below, mut veils) = (Point::from(*offset), Vec::new(), Vec::new(), Vec::new());
            for ghost in ghosts.iter_mut().filter(|g| g.ws == *ws) {
                pen.ghost(ghost, offset, &mut here);
            }
            // it goes out over the window that has landed there
            if carried.is_none() && *ws == wm.ws {
                here.append(&mut pane);
            }
            let ids: Vec<u64> = wm.stack(*ws, !covered).iter().map(|w| w.id).collect();
            let tabs = wm.tabs(*ws, look);
            for id in ids {
                // without a frame it moves exactly as the window it lies on
                let on = Some(wm.holder(id)).filter(|on| *on != id).and_then(|on| wm.get(on));
                let on = on.map(|on| (on.content(screen), on.moves.shown(now).loc - on.area(screen).loc));
                let offset = offset + on.map_or_else(Point::default, |(_, by)| by);
                let Some(win) = wm.get_mut(id) else { continue };
                if let Some(menu) = own.take_if(|m| m.stand.ws == *ws && !m.stand.is_under(win)) {
                    *moving |= pen.settings(menu, offset, &mut here);
                }
                win.tabs = if tabs.iter().any(|(tab, _)| *tab == id) { tabs.clone() } else { Default::default() };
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
                let first = here.len();
                *moving |= pen.window(win, offset, hot, &mut here, &mut below);
                if let Some(at) = on.and_then(|(under, _)| pen.veil(win, under, offset, &here[first..])) {
                    veils.push((here.len(), at, id));
                }
                if carried == Some(id) {
                    here.append(&mut pane);
                }
            }
            if let Some(menu) = own.take_if(|m| m.stand.ws == *ws) {
                *moving |= pen.settings(menu, offset, &mut here);
            }
            here.append(&mut below);
            // from the back to the front; once is enough where one lies on another
            let mut soft: Option<Px> = None;
            for (i, at, id) in veils.into_iter().rev() {
                let Some(win) = wm.get_mut(id).filter(|_| !soft.is_some_and(|soft| soft.contains_rect(at))) else { continue };
                if let Some(elem) = pen.unfocused(&here[i..], at, &mut win.small) {
                    here.insert(i, elem);
                    soft = Some(at);
                }
            }
            if *amount >= 1.0 {
                windows.extend(here);
                continue;
            }
            let mut icons = Vec::new();
            if desk.with == Some(*ws) {
                desk.draw(pen.renderer, config, desk_room, pointer, now, &mut icons);
            }
            // the icons change the same way, but behind both workspaces
            for (all, to) in [(here, &mut windows), (icons, &mut behind)] {
                let Some(shot) = (!all.is_empty()).then(|| pen.fx.shoot(pen.renderer, screen, all, None, None)).flatten() else { continue };
                let whole = Rectangle::from_size(screen);
                let effect = match look.switches() {
                    Switch::Unroll => Some(Effect::Unroll),
                    Switch::Glitch => Some(Effect::Glitch),
                    Switch::Runes => Some(Effect::Runes),
                    _ => None,
                };
                // the old one makes room where the new one is
                let course = if *ws == wm.ws { travel } else { travel.back() };
                to.push(match effect {
                    Some(effect) => pen.fx.magic(effect, course, *ws != wm.ws, &shot, whole, *amount, 1.0, look, now),
                    _ => pen.fx.plain(&shot, whole, look.switch_curve.map_or(*amount, |curve| curve.at(*amount)), None),
                });
            }
        }
        windows.append(&mut behind);
        if covered {
            out.extend(windows);
            return out;
        }
        // a window that is about to cover everything goes over the bar already
        let under = scene.iter().any(|(ws, ..)| wm.stack(*ws, false).iter().any(|w| w.fullscreen));
        let mut chrome = Vec::new();
        layers(pen.renderer, Layer::Top, &mut chrome);
        let (out_by, sliding) = ui.bar_out(now);
        *moving |= sliding;
        if bar.size.h > 0 && out_by > 0.0 {
            let aside = crate::bar::aside(look, bar, out_by);
            picture(pen.renderer, &ui.bar.buffer, bar.loc + smithay::utils::Point::from(aside), None, 1.0, &mut chrome);
        }
        dock.draw(&mut pen, &config.dock, &mut chrome);
        let (first, second) = if under { (windows, chrome) } else { (chrome, windows) };
        out.extend(first);
        out.extend(second);
        layers(pen.renderer, Layer::Bottom, &mut out);
        if desk.with.is_none() {
            desk.draw(pen.renderer, config, desk_room, pointer, now, &mut out);
        }
        layers(pen.renderer, Layer::Background, &mut out);

        let hidden = !open_desktop || layer_map_for_output(&output).layers_on(Layer::Background).next().is_some();
        let turning = pen.turning;
        let snow_at = if self.curtain_elements(renderer, now, &mut out) { self.pointer_parts } else { snow_at };
        self.paper_elements(renderer, now, hidden, snow_at, &mut out);
        for files in self.ui.panels_mut().map(|p| p.wanted()).filter(|files| !files.is_empty()).collect::<Vec<_>>() {
            self.fetch_papers(files);
        }
        if turning && !self.moving {
            self.wake_in(2, Duration::from_millis(33));
        }
        out
    }

    /// The wallpaper, the name on it, and what falls down in front of it. `hidden`: nobody sees it anyway.
    pub fn paper_elements(&mut self, renderer: &mut GlesRenderer, now: Duration, hidden: bool, snow_at: usize, out: &mut Vec<Elem>) {
        let (screen, pixels, zoom, pointer) = (self.output_size(), self.pixels(), self.zoom(), self.pointer.current_location().to_i32_floor());
        let size = (screen.w, screen.h);
        let Self { ui, fonts, fx, config, moving, seamless, .. } = self;
        let look = &config.look;
        let Some(fx) = fx.as_ref() else { return };
        let pen = Pen { renderer, fonts, fx, look, now, screen, turning: false, carried: None, pointer };
        let raining = art::moves(look);
        let snowing = look.snow && look.endless() && !look.calm;
        let falling = snowing && (!hidden || look.snow_over) || raining && !hidden;
        ui.snow.go(now, falling, look);
        if snowing && falling {
            let mut flakes = Vec::new();
            for (flake, at) in ui.snow.flakes(look, size, pen.fonts) {
                picture(pen.renderer, &flake, at, None, 1.0, &mut flakes);
            }
            if look.snow_over { out.splice(snow_at..snow_at, flakes); } else { out.extend(flakes) }
        }
        if !look.signature.is_empty() {
            let room = crate::bar::free_of_bar(look, size);
            let at = ui.sigil(look, room, pen.fonts);
            picture(pen.renderer, &ui.sigil.buffer, at, None, 1.0, out);
        }
        let cells = paper_cells(look, pixels);
        let letter = letter_size(look) as f64;
        let tall = |cells: (i32, i32)| ((cells.0 * CW) as f64 * letter / zoom, (cells.1 * CH) as f64 * letter / zoom);
        let paper_size = Size::from(tall(cells)).to_i32_round();
        let tick = if raining { ui.snow.ticks() } else { 0 };
        let key = (look.stamp, cells, ui.paper.is_some());
        if ui.paper_key != Some((key, tick)) {
            let mut photo: Option<Vec<u8>> = None;
            let grid = match &mut ui.paper {
                Some(art::Made::Letters(grid)) => grid.clone(),
                // it is only here until it is shown
                Some(art::Made::Photo(data)) => {
                    photo = Some(std::mem::take(data)).filter(|d| !d.is_empty());
                    Grid::default()
                }
                None if art::ours(&look.wallpaper) => art::paper(look, cells.0, cells.1, tick),
                // still being made
                None => Grid::new(cells.0, cells.1, Style::new(look.theme.dim, look.theme.background)),
            };
            let new = ui.paper_key.is_none_or(|(old, _)| old != key) && if grid.w == 0 { photo.is_some() } else { grid != *ui.wallpaper.grid() };
            let mut old = None;
            // the old wallpaper goes with everything else
            let new = new && ui.shed.is_none() && !(ui.paper_key.is_none() && *seamless);
            if new && look.changes() != Effect::Off && ui.paper_key.is_some() {
                let mut before = Vec::new();
                picture(pen.renderer, &ui.wallpaper.buffer, (0, 0).into(), Some(paper_size), 1.0, &mut before);
                old = pen.fx.shoot(pen.renderer, screen, before, None, None);
            }
            if let Some(data) = photo {
                ui.wallpaper.show_photo(&data, cells);
            }
            ui.wallpaper.update(grid, pen.fonts);
            if new && look.changes() != Effect::Off {
                ui.intro = Some(Intro { run: Run::new(now, look.wallpaper_time as u32, look), new: None, old });
            }
            ui.paper_key = Some((key, tick));
        }
        ui.intro.take_if(|intro| intro.run.over(now));
        let mut paper = Vec::new();
        picture(pen.renderer, &ui.wallpaper.buffer, (0, 0).into(), Some(paper_size), 1.0, &mut paper);
        if !raining {
            ui.wallpaper.let_go();
        }
        match &mut ui.intro {
            // it writes itself over the one before
            Some(intro) => {
                *moving = true;
                let (whole, t, effect) = (Rectangle::from_size(screen), intro.run.at(now), look.changes());
                let course = pen.course(look.wallpaper_from, whole, None, Some(intro.run));
                intro.new = pen.fx.shoot(pen.renderer, screen, paper, None, intro.new.take());
                out.extend(intro.new.as_ref().map(|new| {
                    if effect.magic() {
                        return pen.fx.magic(effect, course, false, new, whole, t, 1.0, look, now);
                    }
                    // it slides in all the way, and pushes nothing
                    let far = Look { slide_by: if course.slides().0 == 0.0 { screen.h } else { screen.w }, ..look.clone() };
                    let (at, alpha) = pose(effect, course, whole, look.curve.at(t), &far);
                    pen.fx.plain(new, at, if effect == Effect::Fade { alpha } else { 1.0 }, None)
                }));
                match &intro.old {
                    Some(old) => out.push(pen.fx.plain(old, whole, 1.0, None)),
                    None => out.push(solid(&ui.under, whole, look.theme.background, 1.0, look.stamp as usize)),
                }
            }
            None => out.extend(paper),
        }
        if falling && !*moving {
            self.wake_in(1, Duration::from_millis(33));
        }
    }

    /// The desktop comes when it starts, and goes when it ends. Whether it is doing that now.
    fn curtain_elements(&mut self, renderer: &mut GlesRenderer, now: Duration, out: &mut Vec<Elem>) -> bool {
        self.curtain.take_if(|(run, leaving)| !*leaving && run.over(now));
        let (Some((run, leaving)), Some(fx)) = (self.curtain, &self.fx) else { return false };
        let (screen, look) = (self.output_size(), &self.config.look);
        let there = if leaving { 1.0 - run.at(now) } else { run.at(now) };
        let effect = if leaving { look.curtain().1 } else { look.curtain().0 };
        let front = out.split_off(self.pointer_parts);
        if there > 0.0 && let Some(shot) = fx.shoot(renderer, screen, front, None, None) {
            out.push(self.screen_moves(fx, effect, look.welcome_from, run, leaving, &shot, Rectangle::from_size(screen), there, now));
        }
        self.moving |= !(leaving && run.over(now));
        true
    }

    /// Ends the desktop, but not before it has said goodbye. Whoever can't wait asks twice.
    pub fn say_goodbye(&mut self) {
        let look = &self.config.look;
        if look.curtain().1 == Effect::Off || self.lock.on || self.output.is_none() || matches!(self.curtain, Some((_, true))) {
            self.running = false;
            return;
        }
        let run = Run::new(self.time(), look.welcome_time as u32, look);
        let wait = Duration::from_secs_f32(look.welcome_time as f32 / 1000.0 / look.speed) + Duration::from_millis(30);
        self.curtain = Some((run, true));
        let _ = self.handle.insert_source(Timer::from_duration(wait), |_, _, state| {
            state.running = false;
            TimeoutAction::Drop
        });
        self.queue_redraw();
    }

    /// Leaves a picture of a window behind, which goes away by itself.
    pub fn leave(&mut self, id: u64, into: Option<Px>) {
        if !self.config.look.animations || self.lock.on || !self.wm.visible().iter().any(|w| w.id == id) {
            return;
        }
        self.remember_window(id);
        let now = self.time();
        let Some(win) = self.wm.get_mut(id) else { return };
        let Some(shot) = win.last.take() else { return };
        let area = win.moves.shown(now);
        let (ws, content, frame, focused, floats, own) = (win.ws, win.geo.content(area), pieces(win), win.had_focus, win.floating, win.look.clone());
        let look = own.as_deref().unwrap_or(&self.config.look);
        if look.closes() == Effect::Off && into.is_none() {
            return;
        }
        // one that was still coming turns back where it is
        let there = win.open.map_or(1.0, |run| run.at(now));
        let alpha = look.seen(focused as u8 as f32, win.opacity).0;
        let run = Run::new(now, if into.is_some() { 380 } else { look.close_time as u32 }, look).after(there);
        self.ghosts.push(Ghost { ws, area, content, shot, frame, alpha, focused, floats, look: own, trim: Trim::default(), run, into, whole: None });
    }

    /// Called when a surface is about to lose its picture.
    pub fn remember(&mut self, surface: &WlSurface) {
        if let Some(id) = self.wm.id_of(surface)
            && self.config.look.animations
            && self.wm.visible().iter().any(|w| w.id == id)
        {
            self.remember_window(id);
        }
    }

    /// Keeps a picture of the desktop as it is, which turns into what it will be.
    pub fn shed(&mut self) {
        let (now, screen, look) = (self.time(), self.output_size(), &self.config.look);
        if look.changes() == Effect::Off || self.lock.on || self.wm.has_fullscreen() {
            return;
        }
        let run = Run::new(now, look.wallpaper_time as u32, look);
        let back = Some(color(look.theme.background));
        let mut backend = std::mem::replace(&mut self.backend, Backend::Busy);
        if let Some(renderer) = backend.renderer() {
            let mut all = self.elements(renderer, false);
            // menus stay on top, the settings above all
            let desktop = all.split_off(self.ui.over.min(all.len()));
            self.ui.shed = self.fx.as_ref().and_then(|fx| fx.shoot(renderer, screen, desktop, back, None)).map(|shot| (shot, run));
        }
        self.backend = backend;
    }

    fn remember_window(&mut self, id: u64) {
        // what lies on a window goes when its app says so, without a show
        if self.wm.get(id).is_some_and(|w| w.bare.is_some()) {
            return;
        }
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
        let look = self.config.look.clone();
        let cells = paper_cells(&look, self.pixels());
        if art::ours(&look.wallpaper) {
            (self.ui.paper, self.ui.paper_of) = (None, None);
            return;
        }
        if look.theme_match && !art::hue(&look).1 {
            let file = art::file_of(&look);
            let (out, incoming) = channel::channel::<()>();
            let added = self.handle.insert_source(incoming, |event, _, state| if let channel::Event::Msg(()) = event { state.reload() });
            if added.is_ok() {
                std::thread::spawn(move || (art::find_hue(file), out.send(())));
            }
        }
        let source = art::source(&look, cells);
        if self.ui.paper_of.as_ref() == Some(&source) {
            return;
        }
        self.ui.paper_of = Some(source.clone());
        self.make_paper(look, cells, move |state, made| {
            // the settings may have changed again meanwhile
            if state.ui.paper_of.as_ref() != Some(&source) {
                return;
            }
            match made {
                Ok(made) => {
                    // another key than before, so it is looked at again
                    (state.ui.paper, state.ui.paper_key) = (Some(made), state.ui.paper_key.map(|((_, cells, _), tick)| ((u64::MAX, cells, false), tick)));
                }
                Err(why) => {
                    (state.ui.paper, state.patience) = (None, Duration::ZERO);
                    state.say("The wallpaper can't be shown", &why);
                }
            }
            state.queue_redraw();
        });
    }

    /// Turns a picture file into a wallpaper on another thread, and says what became of it.
    pub fn make_paper(&self, look: Look, cells: (i32, i32), mut then: impl FnMut(&mut Rune, Result<art::Made, String>) + 'static) {
        let (out, incoming) = channel::channel();
        let added = self.handle.insert_source(incoming, move |event, _, state| if let channel::Event::Msg(made) = event { then(state, made) });
        if added.is_ok() {
            std::thread::spawn(move || out.send(art::picture(&look, cells.0, cells.1)));
        }
    }

    /// The pointer, or what is dragged with it, at a place in the picture.
    pub fn cursor_elements(&mut self, renderer: &mut GlesRenderer, at: Point<f64, Logical>, out: &mut Vec<Elem>) {
        if matches!(&self.cursor_status, CursorImageStatus::Surface(s) if !s.alive()) {
            self.cursor_status = CursorImageStatus::default_named();
        }
        // the monitor puts a cursor on top by itself, and that one wouldn't be tinted
        let kind = if self.light() == [1.0; 3] { Kind::Cursor } else { Kind::Unspecified };
        let zoom = self.zoom();
        let grown = self.lens.grown;
        match &self.pointer_now() {
            _ if self.cursor_away => {}
            CursorImageStatus::Named(icon) if grown > 1.0 => {
                let usual = self.cursor.frame(*icon, Duration::ZERO).0.image.size;
                let frame = self.big_cursor(*icon);
                let (real, scale) = (frame.buffer.size(), usual as f64 / frame.image.size.max(1) as f64 * grown / zoom);
                let hot = Point::from((frame.hot.0 as f64 * scale, frame.hot.1 as f64 * scale));
                let at = (at - hot).to_physical(1.0).to_i32_round::<i32>();
                let whole = Rectangle::from_size((real.w as f64, real.h as f64).into());
                let size = Size::from(((real.w as f64 * scale).round() as i32, (real.h as f64 * scale).round() as i32));
                match MemoryRenderBufferRenderElement::from_buffer(renderer, at.to_f64(), &frame.buffer, None, Some(whole), Some(size), Kind::Unspecified) {
                    Ok(elem) => out.push(elem.into()),
                    Err(err) => warn!("could not upload the cursor: {err}"),
                }
            }
            CursorImageStatus::Hidden => {}
            CursorImageStatus::Surface(surface) => {
                let hot = with_states(surface, |states| {
                    states.data_map.get::<CursorImageSurfaceData>().map(|d| d.lock().unwrap().hotspot).unwrap_or_default()
                });
                let at = (at - hot.to_f64()).to_physical(1.0).to_i32_round();
                out.extend(tree(renderer, surface, at, kind));
            }
            CursorImageStatus::Named(icon) => {
                let now = self.clock.now().into();
                let (frame, next) = self.cursor.frame(*icon, now);
                let (real, own) = (frame.buffer.size(), |n: i32| (n as f64 / zoom).round() as i32);
                let at = at.to_physical(1.0).to_i32_round::<i32>() - Point::from((own(frame.hot.0), own(frame.hot.1)));
                let whole = Rectangle::from_size((real.w as f64, real.h as f64).into());
                let size = Size::from((own(real.w), own(real.h)));
                match MemoryRenderBufferRenderElement::from_buffer(renderer, at.to_f64(), &frame.buffer, None, Some(whole), Some(size), kind) {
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

    /// Draws again after a while: `which` is 0 for the next picture of an animated cursor, 1 for the snow, 2 for frames that
    /// turn, 3 for a shader over the whole screen.
    pub fn wake_in(&mut self, which: usize, after: Duration) {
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
        if self.ui.map.is_some() {
            for surface in self.wm.wins.iter().filter_map(|w| w.window.wl_surface()) {
                send_frames_surface_tree(&surface, output, now, Some(Duration::from_millis(100)), |_, _| None);
            }
        }
        // somebody looks at these, even if the screen doesn't show them
        for surface in self.share.windows().filter_map(|id| self.wm.get(id)?.window.wl_surface()) {
            send_frames_surface_tree(&surface, output, now, None, |_, _| Some(output.clone()));
        }
    }

    /// The screen as tightly packed B, G, R, x rows.
    pub fn screenshot(&mut self, with_cursor: bool) -> Result<(Size<i32, Physical>, Vec<u8>), String> {
        let mut backend = std::mem::replace(&mut self.backend, Backend::Busy);
        let (size, zoom) = (self.pixels(), self.zoom());
        let result = backend.renderer().ok_or("no renderer".to_string()).and_then(|renderer| {
            let elements = self.elements(renderer, with_cursor);
            paint(renderer, size, &zoomed(elements, zoom)).map_err(|err| err.to_string())
        });
        self.backend = backend;
        result.map(|pixels| (size, pixels))
    }
}

pub fn paint(renderer: &mut GlesRenderer, size: Size<i32, Physical>, elements: &[Final]) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    let buffer = size.to_logical(1).to_buffer(1, Transform::Normal);
    let mut texture: GlesTexture = renderer.create_buffer(Fourcc::Xrgb8888, buffer)?;
    let mut target = renderer.bind(&mut texture)?;
    OutputDamageTracker::new(size, 1.0, Transform::Normal)
        .render_output(renderer, &mut target, 0, elements, color(BACKGROUND))
        .map_err(|err| err.to_string())?;
    let mapping = renderer.copy_framebuffer(&target, Rectangle::from_size(buffer), Fourcc::Xrgb8888)?;
    Ok(renderer.map_texture(&mapping)?.to_vec())
}

/// The wallpaper is letters too, and always as many as fit.
/// How many letters the wallpaper has. A photo is counted in letters as well, but it always has every pixel.
fn paper_cells(look: &Look, pixels: Size<i32, Physical>) -> (i32, i32) {
    let count = |pixels: i32, cell: i32| (pixels as f32 / (cell as f32 * letter_size(look))).ceil().max(1.0) as i32;
    (count(pixels.w, CW), count(pixels.h, CH))
}

fn letter_size(look: &Look) -> f32 {
    let photo = look.wallpaper_as == Paper::Picture && !art::ours(&look.wallpaper) && !look.wallpaper.to_lowercase().ends_with(".txt");
    if photo { 1.0 } else { look.wallpaper_size }
}

/// Under the text, or above it where there is no room, and never off the screen.
fn beside(text: Px, list: Size<i32, Logical>, screen: Px) -> Point<i32, Logical> {
    let (right, bottom) = (screen.loc.x + screen.size.w - list.w, screen.loc.y + screen.size.h - list.h);
    let under = text.loc.y + text.size.h;
    let y = if under > bottom { text.loc.y - list.h } else { under };
    (text.loc.x.min(right).max(screen.loc.x), y.min(bottom).max(screen.loc.y)).into()
}

fn see_through(renderer: &mut GlesRenderer, surface: &WlSurface, at: Point<i32, Physical>, alpha: f32) -> Vec<Elem> {
    render_elements_from_surface_tree(renderer, surface, at, 1.0, alpha, Kind::Unspecified)
}

pub fn tree(renderer: &mut GlesRenderer, surface: &WlSurface, at: Point<i32, Physical>, kind: Kind) -> Vec<Elem> {
    render_elements_from_surface_tree(renderer, surface, at, 1.0, 1.0, kind)
}
