//! Movement: how things come, go and change places.

use std::{rc::Rc, time::Duration};

use smithay::{
    backend::{
        allocator::Fourcc,
        renderer::{
            Bind, Color32F, Offscreen,
            damage::OutputDamageTracker,
            element::{Element, Id, Kind, RenderElement, RenderElementStates, UnderlyingStorage, memory::MemoryRenderBuffer, solid::SolidColorRenderElement},
            gles::{
                GlesError, GlesFrame, GlesPixelProgram, GlesRenderer, GlesTexProgram, GlesTexture, Uniform, UniformName, UniformType,
                UniformValue,
            },
            utils::CommitCounter,
        },
    },
    utils::{Buffer, Logical, Physical, Point, Rectangle, Scale, Size, Transform},
};
use tracing::warn;

use crate::{
    canvas::{Canvas, Picture, Px},
    config::{Effect, Look},
    render::Elem,
    shapes::{self, Clip, Trim},
    text::{CH, CW, Fonts, char_cols},
    ways::Course,
};

/// Fast at first, then a soft landing.
pub fn ease(t: f32) -> f32 {
    1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(4)
}

/// How a movement spreads over its time: the soft landing, or a cubic bezier, which may swing too far and back.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Curve(Option<[f32; 4]>);

impl Curve {
    pub fn parse(text: &str) -> Option<Self> {
        if text == "soft" {
            return Some(Self(None));
        }
        let all: Vec<f32> = text.split(|c: char| c == ',' || c.is_whitespace()).filter(|w| !w.is_empty()).map(|w| w.parse().ok()).collect::<Option<_>>()?;
        let [a, b, c, d] = all[..] else { return None };
        // time can't run backwards
        let fine = [a, c].iter().all(|x| (0.0..=1.0).contains(x)) && [b, d].iter().all(|y| (-3.0..=4.0).contains(y));
        fine.then_some(Self(Some([a, b, c, d])))
    }

    pub fn text(&self) -> String {
        self.0.map_or("soft".into(), |[a, b, c, d]| format!("{a} {b} {c} {d}"))
    }

    pub fn at(&self, t: f32) -> f32 {
        let Some([a, b, c, d]) = self.0.filter(|_| t > 0.0 && t < 1.0) else { return ease(t) };
        let way = |p: f32, q: f32, s: f32| 3.0 * p * s * (1.0 - s).powi(2) + 3.0 * q * s * s * (1.0 - s) + s.powi(3);
        let (mut low, mut high) = (0.0, 1.0);
        for _ in 0..20 {
            let middle = (low + high) / 2.0;
            if way(a, c, middle) < t { low = middle } else { high = middle }
        }
        way(b, d, (low + high) / 2.0)
    }
}

pub fn lerp(a: f64, b: f64, t: f32) -> f64 {
    a + (b - a) * t as f64
}

/// Something that takes a while.
#[derive(Clone, Copy, Debug)]
pub struct Run {
    start: Duration,
    seconds: f32,
    curve: Curve,
}

impl Run {
    pub fn new(now: Duration, millis: u32, look: &Look) -> Self {
        Self { start: now, seconds: if look.animations { millis as f32 / 1000.0 / look.speed } else { 0.0 }, curve: look.curve }
    }

    /// One with a curve of its own, if there is one.
    pub fn along(self, curve: Option<Curve>) -> Self {
        Self { curve: curve.unwrap_or(self.curve), ..self }
    }

    /// How far it has got, 0 to 1.
    pub fn at(&self, now: Duration) -> f32 {
        if self.seconds <= 0.0 {
            return 1.0;
        }
        (now.saturating_sub(self.start).as_secs_f32() / self.seconds).min(1.0)
    }

    /// How far a movement has got along the curve; this can be a bit less than 0 or more than 1.
    pub fn eased(&self, now: Duration) -> f32 {
        self.curve.at(self.at(now))
    }

    pub fn over(&self, now: Duration) -> bool {
        self.at(now) >= 1.0
    }

    /// Takes over from something that ran the other way and had got as far as `there`, so nothing jumps.
    pub fn after(self, there: f32) -> Self {
        let gone = Duration::from_secs_f32(self.seconds * (1.0 - there.clamp(0.0, 1.0)));
        Self { start: self.start.saturating_sub(gone), ..self }
    }

    /// The same, but it waits so many milliseconds first.
    pub fn later(self, millis: u64) -> Self {
        Self { start: self.start + Duration::from_millis(if self.seconds > 0.0 { millis } else { 0 }), ..self }
    }

    /// A number that is its own, and stays the same.
    pub fn dice(&self) -> u32 {
        self.start.as_millis() as u32
    }
}

/// Something that glides to its place, and may be carried with the mouse.
#[derive(Default)]
pub struct Moves {
    /// where it belongs; nothing before it was first put somewhere
    target: Option<Px>,
    from: Px,
    run: Option<Run>,
    /// its corner while it is carried
    held: Option<Point<i32, Logical>>,
}

impl Moves {
    /// Sends it to a new place. Returns whether it sets off now, with another size.
    pub fn go(&mut self, to: Px, now: Duration, millis: u32, look: &Look) -> bool {
        let shown = self.shown(now);
        let Some(before) = self.target.replace(to) else { return false };
        if before == to || (self.held.is_some() && before.size == to.size) {
            return false;
        }
        (self.from, self.run) = (shown, Some(Run::new(now, millis, look).along(look.move_curve)));
        shown.size != to.size
    }

    /// Puts it there at once.
    pub fn jump(&mut self, to: Px) {
        (self.target, self.run, self.held) = (Some(to), None, None);
    }

    pub fn carry(&mut self, at: Point<i32, Logical>) {
        self.held = Some(at);
    }

    /// Lets go of it: it settles where it belongs.
    pub fn drop(&mut self, now: Duration, look: &Look) {
        if self.held.is_some() {
            self.from = self.shown(now);
            self.held = None;
            self.run = Some(Run::new(now, 160, look));
        }
    }

    pub fn progress(&self, now: Duration) -> f32 {
        self.run.map_or(1.0, |run| run.eased(now))
    }

    pub fn moving(&self, now: Duration) -> bool {
        self.run.is_some_and(|run| !run.over(now))
    }

    pub fn shown(&self, now: Duration) -> Px {
        let mut to = self.target.unwrap_or_default();
        if let Some(at) = self.held {
            to.loc = at;
        }
        if !self.moving(now) {
            return to;
        }
        let t = self.progress(now);
        let part = |a: i32, b: i32| lerp(a as f64, b as f64, t).round() as i32;
        crate::canvas::px(
            part(self.from.loc.x, to.loc.x), part(self.from.loc.y, to.loc.y),
            part(self.from.size.w, to.size.w).max(1), part(self.from.size.h, to.size.h).max(1),
        )
    }
}

/// A picture of something that is gone, or about to look different.
#[derive(Clone)]
pub struct Shot {
    id: Id,
    texture: GlesTexture,
    /// the part of the texture that is the picture; the letters lie below it
    size: Size<i32, Logical>,
}

impl Shot {
    pub fn size(&self) -> Size<i32, Logical> {
        self.size
    }
}

const SHADES: &str = " .:-=+*#%@";

/// What the shaders need besides the picture.
pub struct Fx {
    runes: Option<GlesTexProgram>,
    pub clip: Option<GlesTexProgram>,
    pub shape: Option<GlesPixelProgram>,
    soft: Option<GlesTexProgram>,
    /// the user's own, for windows and for the whole screen
    effect: Option<GlesTexProgram>,
    pub screen: Option<GlesTexProgram>,
    pub screen_shot: Option<Shot>,
    /// which of those two don't work
    pub wrong: Vec<&'static str>,
    /// all the letters it uses, in one row
    letters: Picture,
    /// how many come after the shades
    magic: usize,
    frame: usize,
}

/// Compiles a shader for pictures. All of them can cut round corners.
fn texture_shader(renderer: &mut GlesRenderer, code: &str, names: &[(&'static str, UniformType)]) -> Option<GlesTexProgram> {
    let names: Vec<_> = names.iter().chain(&shapes::CLIP).map(|(name, kind)| UniformName::new(*name, *kind)).collect();
    renderer.compile_custom_texture_shader(code.replace("//_CLIP_", include_str!("clip.glsl")), &names)
        .inspect_err(|err| warn!("a shader doesn't work: {err}")).ok()
}

fn pair(w: i32, h: i32) -> UniformValue {
    UniformValue::_2f(w as f32, h as f32)
}

impl Fx {
    pub fn new(renderer: &mut GlesRenderer, look: &Look, fonts: &mut Fonts) -> Self {
        use UniformType::{_1f, _2f, _3f};
        let runes = texture_shader(renderer, include_str!("runes.frag"),
            &[("full", _2f), ("size", _2f), ("amount", _1f), ("time", _1f), ("effect", _1f), ("course", _1f), ("way", _2f), ("pattern", _1f),
                ("ragged", _1f), ("trail", _1f), ("zoom", _1f), ("shuffle", _1f), ("runes", _1f), ("ink", _3f), ("ink2", _3f)]);
        let clip = texture_shader(renderer, include_str!("clip.frag"), &[]);
        let soft = texture_shader(renderer, include_str!("soft.frag"), &[("full", _2f)]);
        let shape = shapes::compile(renderer).inspect_err(|err| warn!("windows have no lines around them: {err}")).ok();
        let mut wrong = Vec::new();
        let mut own = |code: &str, name| {
            if code.is_empty() {
                return None;
            }
            let program = texture_shader(renderer, &include_str!("own.frag").replace("//_OWN_", code),
                &[("full", _2f), ("size", _2f), ("time", _1f), ("amount", _1f), ("closing", _1f), ("accent", _3f)]);
            if program.is_none() {
                wrong.push(name);
            }
            program
        };
        let (effect, screen) = (own(&look.effect_code, "effect_shader"), own(&look.screen_code, "screen_shader"));
        // the driver may clear away what it needed for that
        let _ = renderer.with_context(|gl| unsafe { gl.ReleaseShaderCompiler() });
        let mut letters = Picture::default();
        let magic = look.magic();
        letters.show((), || {
            // the shader knows how big they are
            let mut canvas = Canvas::zoomed((SHADES.len() + magic.len()) as i32 * CW, CH, 1.0);
            canvas.text(fonts, 0, 0, SHADES, 0xffffff, true);
            for (i, ch) in magic.iter().enumerate() {
                let x = (SHADES.len() + i) as i32 * CW;
                if char_cols(*ch) == 1 {
                    canvas.text(fonts, x, 0, &ch.to_string(), 0xffffff, true);
                } else {
                    // a wide one is made to fit
                    canvas.icon(fonts, *ch, (x + CW / 2, CH / 2), CW, 0xffffff);
                }
            }
            canvas
        });
        Self {
            runes, clip, shape, soft, effect, screen, screen_shot: None, wrong, letters, magic: magic.len(), frame: 0,
        }
    }

    pub fn next_frame(&mut self) {
        self.frame += 1;
    }

    /// Paints elements, given at (0, 0) and cut to `size`, into a picture of their own, on `back` if there is one.
    /// `into` is used again when it fits.
    pub fn shoot(
        &self, renderer: &mut GlesRenderer, size: Size<i32, Logical>, elements: impl IntoIterator<Item = Elem>, back: Option<Color32F>, into: Option<Shot>,
    ) -> Option<Shot> {
        let size: Size<i32, Logical> = (size.w.max(1), size.h.max(1)).into();
        let letters_wide = (SHADES.len() + self.magic) as i32 * CW;
        let mut all = Vec::new();
        crate::render::picture(renderer, &self.letters.buffer, (0, size.h).into(), None, 1.0, &mut all);
        all.extend(elements);
        if let Some(back) = back {
            let whole = Rectangle::from_size((size.w, size.h).into());
            all.push(SolidColorRenderElement::new(Id::new(), whole, CommitCounter::default(), back, Kind::Unspecified).into());
        }
        self.paint(renderer, size, (size.w.max(letters_wide), size.h + CH).into(), &all, into).map(|(shot, _)| shot)
    }

    /// The same without any extras, in a texture that is `full` big. Also says what can be seen on it.
    pub fn paint<E: RenderElement<GlesRenderer>>(
        &self, renderer: &mut GlesRenderer, size: Size<i32, Logical>, full: Size<i32, Buffer>, elements: &[E], into: Option<Shot>,
    ) -> Option<(Shot, RenderElementStates)> {
        let mut shot = match into.filter(|s| s.size == size) {
            Some(shot) => shot,
            None => {
                let texture = renderer.create_buffer(Fourcc::Abgr8888, full).inspect_err(|err| warn!("no picture: {err}")).ok()?;
                Shot { id: Id::new(), texture, size }
            }
        };
        let area: Size<i32, Physical> = (full.w, full.h).into();
        let drawn = renderer.bind(&mut shot.texture).map_err(|err| err.to_string()).and_then(|mut target| {
            OutputDamageTracker::new(area, 1.0, Transform::Normal)
                .render_output(renderer, &mut target, 0, elements, Color32F::TRANSPARENT)
                .map(|drawn| drawn.states).map_err(|err| err.to_string())
        });
        drawn.inspect_err(|err| warn!("no picture: {err}")).ok().map(|states| (shot, states))
    }

    /// The picture on its way, by a shader: `amount` 0 is nothing, 1 is the picture itself.
    #[allow(clippy::too_many_arguments)]
    pub fn magic(&self, effect: Effect, course: Course, closing: bool, shot: &Shot, at: Px, amount: f32, alpha: f32, look: &Look, time: Duration) -> Elem {
        let [r, g, b, _] = shapes::parts(look.theme.accent);
        let full = smithay::backend::renderer::Texture::size(&shot.texture);
        // small numbers, or the shader runs out of digits
        let time = UniformValue::_1f((time.as_millis() % 60_000) as f32 / 1000.0 * look.speed);
        let mut uniforms = vec![
            Uniform::new("full", pair(full.w, full.h)),
            Uniform::new("size", pair(shot.size.w, shot.size.h)),
            Uniform::new("amount", UniformValue::_1f(amount)),
            Uniform::new("time", time),
        ];
        if effect == Effect::Own && let Some(program) = &self.effect {
            uniforms.extend([Uniform::new("closing", UniformValue::_1f(closing as u8 as f32)), Uniform::new("accent", UniformValue::_3f(r, g, b))]);
            return self.element(shot, at, alpha, None, Some((program.clone(), uniforms)));
        }
        let Some(program) = &self.runes else { return self.plain(shot, at, amount * alpha, None) };
        let one = |name, n: f32| Uniform::new(name, UniformValue::_1f(n));
        let (kind, way) = course.numbers();
        // both together can't be more than there is time for
        let trail = (look.runes_trail as f32 / 100.0).clamp(0.02, 1.0);
        let ink = |along: f32| {
            let [r, g, b, _] = shapes::parts(if look.runes_colors.is_empty() { look.theme.accent } else { look.runes_colors.at(along) });
            UniformValue::_3f(r, g, b)
        };
        uniforms.extend([
            one("effect", match effect { Effect::Unroll => 1.0, Effect::Glitch => 2.0, _ => 0.0 }),
            one("course", kind), Uniform::new("way", UniformValue::_2f(way.0, way.1)),
            one("pattern", look.runes_pattern as u8 as f32),
            one("ragged", (look.runes_ragged as f32 / 100.0).min(1.0 - trail)), one("trail", trail),
            one("zoom", look.runes_size), one("shuffle", look.runes_shuffle as f32), one("runes", self.magic as f32),
            Uniform::new("ink", ink(0.0)), Uniform::new("ink2", ink(1.0)),
        ]);
        self.element(shot, at, alpha, None, Some((program.clone(), uniforms)))
    }

    /// The whole screen as the user's shader shows it. `size` is in pixels of the monitor.
    /// `view` is the part of it that fills the screen, if it isn't all of it.
    pub fn through_screen(&mut self, shot: Shot, view: Option<Rectangle<f64, Buffer>>, look: &Look, time: Duration) -> Elem {
        let [r, g, b, _] = shapes::parts(look.theme.accent);
        let uniforms = vec![
            Uniform::new("full", pair(shot.size.w, shot.size.h)), Uniform::new("size", pair(shot.size.w, shot.size.h)),
            Uniform::new("amount", UniformValue::_1f(1.0)), Uniform::new("closing", UniformValue::_1f(0.0)),
            Uniform::new("time", UniformValue::_1f((time.as_millis() % 60_000) as f32 / 1000.0)),
            Uniform::new("accent", UniformValue::_3f(r, g, b)),
        ];
        let src = view.unwrap_or(Rectangle::from_size((shot.size.w as f64, shot.size.h as f64).into()));
        let elem = Shown {
            id: shot.id.clone(), shot: shot.clone(), src, at: Rectangle::from_size(shot.size).to_physical(1), alpha: 1.0, clip: None,
            program: self.screen.clone().map(|program| (program, uniforms)), commit: CommitCounter::from(self.frame),
        };
        self.screen_shot = Some(shot);
        elem.into()
    }

    /// The picture as it is, stretched to `at`.
    pub fn plain(&self, shot: &Shot, at: Px, alpha: f32, clip: Option<Clip>) -> Elem {
        let round = clip.filter(|c| c.radius > 0.0);
        self.element(shot, at, alpha, round, self.clip.as_ref().filter(|_| round.is_some()).map(|p| (p.clone(), Vec::new())))
    }

    /// A small picture drawn big, without its pixels.
    pub fn soft(&self, shot: &mut Shot, at: Px) -> Elem {
        // the same texture with something new on it
        shot.id = Id::new();
        let program = self.soft.as_ref().map(|p| (p.clone(), vec![Uniform::new("full", pair(shot.size.w, shot.size.h))]));
        self.element(shot, at, 1.0, None, program)
    }

    /// Only a part of it.
    pub fn part(&self, shot: &Shot, part: Px, at: Px, alpha: f32) -> Elem {
        let src = Rectangle::new((part.loc.x as f64, part.loc.y as f64).into(), (part.size.w as f64, part.size.h as f64).into());
        Shown { id: Id::new(), shot: shot.clone(), src, at: at.to_physical(1), alpha, clip: None, program: None, commit: CommitCounter::from(self.frame) }.into()
    }

    fn element(&self, shot: &Shot, at: Px, alpha: f32, clip: Option<Clip>, program: Option<(GlesTexProgram, Vec<Uniform<'static>>)>) -> Elem {
        let src = Rectangle::from_size((shot.size.w as f64, shot.size.h as f64).into());
        Shown {
            id: shot.id.clone(), shot: shot.clone(), src, at: at.to_physical(1), alpha: alpha.clamp(0.0, 1.0), clip, program, commit: CommitCounter::from(self.frame),
        }.into()
    }
}

/// A [`Shot`] on its way to the screen.
pub struct Shown {
    id: Id,
    shot: Shot,
    src: Rectangle<f64, Buffer>,
    at: Rectangle<i32, Physical>,
    alpha: f32,
    clip: Option<Clip>,
    program: Option<(GlesTexProgram, Vec<Uniform<'static>>)>,
    commit: CommitCounter,
}

impl Element for Shown {
    fn id(&self) -> &Id {
        &self.id
    }
    fn current_commit(&self) -> CommitCounter {
        self.commit
    }
    fn src(&self) -> Rectangle<f64, Buffer> {
        self.src
    }
    fn geometry(&self, _: Scale<f64>) -> Rectangle<i32, Physical> {
        self.at
    }
    fn alpha(&self) -> f32 {
        self.alpha
    }
    fn kind(&self) -> Kind {
        Kind::Unspecified
    }
}

impl RenderElement<GlesRenderer> for Shown {
    fn draw(
        &self, frame: &mut GlesFrame<'_, '_>, src: Rectangle<f64, Buffer>, dst: Rectangle<i32, Physical>,
        damage: &[Rectangle<i32, Physical>], opaque: &[Rectangle<i32, Physical>],
    ) -> Result<(), GlesError> {
        let (program, uniforms) = match &self.program {
            Some((program, uniforms)) => (Some(program), [uniforms.clone(), shapes::clip_uniforms(frame, self.clip, self.at, dst)?].concat()),
            None => (None, Vec::new()),
        };
        frame.render_texture_from_to(&self.shot.texture, src, dst, damage, opaque, Transform::Normal, self.alpha, program, &uniforms)
    }
    fn underlying_storage(&self, _: &mut GlesRenderer) -> Option<UnderlyingStorage<'_>> {
        None
    }
}

/// Where a thing is drawn and how solid it is while it comes (`t` from 0 to 1) or goes (from 1 to 0).
pub fn pose(effect: Effect, course: Course, area: Px, t: f32, look: &Look) -> (Px, f32) {
    match effect {
        Effect::Pop => {
            let from = look.pop_size as f32 / 100.0;
            let size = (from + (1.0 - from) * t).max(0.0);
            let (w, h) = (area.size.w as f32 * size, area.size.h as f32 * size);
            let hold = course.holds((area.size.w, area.size.h));
            let at = area.loc + Point::from((((area.size.w as f32 - w) * hold.0) as i32, ((area.size.h as f32 - h) * hold.1) as i32));
            (Rectangle::new(at, ((w as i32).max(1), (h as i32).max(1)).into()), t)
        }
        Effect::Slide => {
            let ((x, y), by) = (course.slides(), look.slide_by as f32 * (1.0 - t));
            (Rectangle::new(area.loc + Point::from(((x * by) as i32, (y * by) as i32)), area.size), t)
        }
        Effect::Fade => (area, t),
        Effect::Runes | Effect::Unroll | Effect::Glitch | Effect::Own | Effect::Off => (area, 1.0),
    }
}

/// A window that is gone and still leaving.
pub struct Ghost {
    pub ws: usize,
    pub area: Px,
    pub content: Px,
    pub shot: Shot,
    /// its frame, piece by piece, and where each one was in the area
    pub frame: Vec<(MemoryRenderBuffer, Px)>,
    /// how solid it was
    pub alpha: f32,
    pub focused: bool,
    pub floats: bool,
    pub look: Option<Rc<Look>>,
    pub trim: Trim,
    pub run: Run,
    /// flies into this place, instead of leaving as windows do
    pub into: Option<Px>,
    /// all of it in one picture, frame included
    pub whole: Option<Shot>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_run_ends_on_time() {
        let mut look = Look::default();
        let ms = Duration::from_millis;
        let run = Run::new(ms(1000), 200, &look);
        assert_eq!((run.at(ms(500)), run.at(ms(1100)), run.at(ms(1200)), run.at(ms(9000))), (0.0, 0.5, 1.0, 1.0));
        look.speed = 2.0;
        assert!(Run::new(ms(0), 200, &look).over(ms(100)));
        // half way in and back out again: it goes on from there
        let back = Run::new(ms(5000), 200, &look).after(0.25);
        assert!((1.0 - back.at(ms(5000)) - 0.25).abs() < 0.01 && back.over(ms(5026)));
        look.animations = false;
        assert!(Run::new(ms(0), 200, &look).over(ms(0)));
        assert!(Run::new(ms(0), 200, &look).after(0.3).over(ms(0)));
        assert_eq!((ease(0.0), ease(1.0), ease(7.0)), (0.0, 1.0, 1.0));
    }

    #[test]
    fn curves() {
        let soft = Curve::parse("soft").unwrap();
        assert_eq!((soft, soft.at(0.3)), (Curve::default(), ease(0.3)));
        let line = Curve::parse("0, 0, 1, 1").unwrap();
        assert!((line.at(0.4) - 0.4).abs() < 0.001 && line.at(0.0) == 0.0 && line.at(1.0) == 1.0);
        assert!(Curve::parse("0.34 1.56 0.64 1").unwrap().at(0.6) > 1.0, "it swings");
        assert_eq!(Curve::parse("0.34 1.56 0.64 1").unwrap().text(), "0.34 1.56 0.64 1");
        for bad in ["", "1 2 3", "2 0 1 1", "0 0 1 1 1", "a b c d", "0 9 1 1", "NaN 0 0 0"] {
            assert_eq!(Curve::parse(bad), None, "{bad}");
        }
    }

    #[test]
    fn gliding() {
        let (look, ms) = (Look::default(), Duration::from_millis);
        let px = crate::canvas::px;
        let (a, b, c) = (px(0, 0, 100, 100), px(200, 0, 100, 100), px(200, 0, 50, 100));
        let mut m = Moves::default();
        assert!(!m.go(a, ms(0), 100, &look), "the first place is just where it is");
        assert_eq!((m.shown(ms(0)), m.moving(ms(0))), (a, false));
        assert!(!m.go(b, ms(0), 100, &look));
        assert_eq!((m.shown(ms(0)), m.shown(ms(100)), m.moving(ms(99))), (a, b, true));
        // going there again doesn't start over; a turn on the way goes on from where it is
        m.go(b, ms(50), 100, &look);
        assert!(!m.moving(ms(100)));
        let on_the_way = m.shown(ms(20));
        assert!(m.go(c, ms(20), 100, &look));
        assert_eq!(m.shown(ms(20)), on_the_way);
        // carried: it is where the mouse has it, until it is let go
        m.jump(a);
        m.carry((33, 44).into());
        m.go(px(30, 40, 100, 100), ms(500), 100, &look);
        assert_eq!(m.shown(ms(500)), px(33, 44, 100, 100));
        m.drop(ms(500), &look);
        assert_eq!((m.shown(ms(500)), m.shown(ms(900))), (px(33, 44, 100, 100), px(30, 40, 100, 100)));
    }

    #[test]
    fn every_effect_ends_where_the_window_is() {
        let area = crate::canvas::px(10, 20, 300, 200);
        let look = Look::default();
        for effect in [Effect::Runes, Effect::Unroll, Effect::Glitch, Effect::Pop, Effect::Slide, Effect::Fade, Effect::Off] {
            for course in [Course::Edges, Course::Round((3.0, 9.0)), Course::Line((-1.0, 0.0)), Course::Line((0.5, 0.5))] {
                assert_eq!(pose(effect, course, area, 1.0, &look), (area, 1.0), "{effect:?}");
            }
        }
        // from a bar at the top it grows downwards, and slides down
        let top = Course::Line((0.0, 1.0));
        assert_eq!(pose(Effect::Pop, top, area, 0.0, &look).0, crate::canvas::px(31, 20, 258, 172));
        assert_eq!(pose(Effect::Slide, top, area, 0.0, &look).0, crate::canvas::px(10, -70, 300, 200));
    }
}
