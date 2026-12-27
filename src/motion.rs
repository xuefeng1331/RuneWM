//! Movement: how things come, go and change places.

use std::time::Duration;

use smithay::{
    backend::{
        allocator::Fourcc,
        renderer::{
            Bind, Color32F, Offscreen,
            damage::OutputDamageTracker,
            element::{Element, Id, Kind, RenderElement, UnderlyingStorage, memory::MemoryRenderBuffer, solid::SolidColorRenderElement},
            gles::{
                GlesError, GlesFrame, GlesRenderer, GlesTexProgram, GlesTexture, Uniform, UniformName, UniformType,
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
    text::{CH, CW, Fonts, char_cols},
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
        (self.from, self.run) = (shown, Some(Run::new(now, millis, look)));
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

const SHADES: &str = " .:-=+*#%@";

/// What the shader needs besides the picture.
pub struct Fx {
    program: Option<GlesTexProgram>,
    /// all the letters it uses, in one row
    letters: Picture,
    /// how many come after the shades
    magic: usize,
    frame: usize,
}

impl Fx {
    pub fn new(renderer: &mut GlesRenderer, look: &Look, fonts: &mut Fonts) -> Self {
        let uniforms = ["full", "size", "origin"].map(|name| UniformName::new(name, UniformType::_2f)).into_iter()
            .chain(["amount", "time", "runes"].map(|name| UniformName::new(name, UniformType::_1f)))
            .chain([UniformName::new("ink", UniformType::_3f)]);
        let program = renderer.compile_custom_texture_shader(include_str!("runes.frag"), &uniforms.collect::<Vec<_>>())
            .inspect_err(|err| warn!("windows will fade instead: {err}")).ok();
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
        Self { program, letters, magic: magic.len(), frame: 0 }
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
        let full = Size::<i32, Buffer>::from((size.w.max(letters_wide), size.h + CH));
        let mut shot = match into.filter(|s| s.size == size) {
            Some(shot) => shot,
            None => {
                let texture = renderer.create_buffer(Fourcc::Abgr8888, full).inspect_err(|err| warn!("no picture: {err}")).ok()?;
                Shot { id: Id::new(), texture, size }
            }
        };
        let mut all = Vec::new();
        crate::render::picture(renderer, &self.letters.buffer, (0, size.h).into(), None, 1.0, &mut all);
        all.extend(elements);
        if let Some(back) = back {
            let whole = Rectangle::from_size((size.w, size.h).into());
            all.push(SolidColorRenderElement::new(Id::new(), whole, CommitCounter::default(), back, Kind::Unspecified).into());
        }
        let area: Size<i32, Physical> = (full.w, full.h).into();
        let drawn = renderer.bind(&mut shot.texture).map_err(|err| err.to_string()).and_then(|mut target| {
            OutputDamageTracker::new(area, 1.0, Transform::Normal)
                .render_output(renderer, &mut target, 0, &all, Color32F::TRANSPARENT)
                .map(|_| ()).map_err(|err| err.to_string())
        });
        if let Err(err) = drawn {
            warn!("no picture: {err}");
            return None;
        }
        Some(shot)
    }

    /// The picture in letters: `amount` 0 is nothing, 1 is the picture itself.
    pub fn letters(&self, shot: &Shot, at: Px, amount: f32, alpha: f32, look: &Look, time: Duration) -> Elem {
        let Some(program) = &self.program else { return self.plain(shot, at, amount * alpha) };
        let pair = |w: i32, h: i32| UniformValue::_2f(w as f32, h as f32);
        let full = smithay::backend::renderer::Texture::size(&shot.texture);
        let ink = look.theme.accent;
        let part = |shift: u32| ((ink >> shift) & 255) as f32 / 255.0;
        let uniforms = vec![
            Uniform::new("full", pair(full.w, full.h)),
            Uniform::new("size", pair(shot.size.w, shot.size.h)),
            Uniform::new("origin", pair(shot.size.w / 2, shot.size.h / 2)),
            Uniform::new("amount", UniformValue::_1f(amount)),
            // small numbers, or the shader runs out of digits
            Uniform::new("time", UniformValue::_1f((time.as_millis() % 60_000) as f32 / 1000.0 * look.speed)),
            Uniform::new("runes", UniformValue::_1f(self.magic as f32)),
            Uniform::new("ink", UniformValue::_3f(part(16), part(8), part(0))),
        ];
        self.element(shot, at, alpha, Some((program.clone(), uniforms)))
    }

    /// The picture as it is, stretched to `at`.
    pub fn plain(&self, shot: &Shot, at: Px, alpha: f32) -> Elem {
        self.element(shot, at, alpha, None)
    }

    fn element(&self, shot: &Shot, at: Px, alpha: f32, program: Option<(GlesTexProgram, Vec<Uniform<'static>>)>) -> Elem {
        Glass { shot: shot.clone(), at: at.to_physical(1), alpha: alpha.clamp(0.0, 1.0), program, commit: CommitCounter::from(self.frame) }.into()
    }
}

/// A [`Shot`] on its way to the screen.
pub struct Glass {
    shot: Shot,
    at: Rectangle<i32, Physical>,
    alpha: f32,
    program: Option<(GlesTexProgram, Vec<Uniform<'static>>)>,
    commit: CommitCounter,
}

impl Element for Glass {
    fn id(&self) -> &Id {
        &self.shot.id
    }
    fn current_commit(&self) -> CommitCounter {
        self.commit
    }
    fn src(&self) -> Rectangle<f64, Buffer> {
        Rectangle::from_size((self.shot.size.w as f64, self.shot.size.h as f64).into())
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

impl RenderElement<GlesRenderer> for Glass {
    fn draw(
        &self, frame: &mut GlesFrame<'_, '_>, src: Rectangle<f64, Buffer>, dst: Rectangle<i32, Physical>,
        damage: &[Rectangle<i32, Physical>], opaque: &[Rectangle<i32, Physical>],
    ) -> Result<(), GlesError> {
        let (program, uniforms) = match &self.program {
            Some((program, uniforms)) => (Some(program), uniforms.as_slice()),
            None => (None, &[][..]),
        };
        frame.render_texture_from_to(&self.shot.texture, src, dst, damage, opaque, Transform::Normal, self.alpha, program, uniforms)
    }
    fn underlying_storage(&self, _: &mut GlesRenderer) -> Option<UnderlyingStorage<'_>> {
        None
    }
}

/// Where a thing is drawn and how solid it is while it comes (`t` from 0 to 1) or goes (from 1 to 0).
pub fn pose(effect: Effect, area: Px, t: f32) -> (Px, f32) {
    match effect {
        Effect::Pop => {
            let size = 0.86 + 0.14 * t;
            let (w, h) = (area.size.w as f32 * size, area.size.h as f32 * size);
            let at = area.loc + Point::from((((area.size.w as f32 - w) / 2.0) as i32, ((area.size.h as f32 - h) / 2.0) as i32));
            (Rectangle::new(at, (w as i32, h as i32).into()), t)
        }
        Effect::Slide => (Rectangle::new(area.loc + Point::from((0, (90.0 * (1.0 - t)) as i32)), area.size), t),
        Effect::Fade => (area, t),
        Effect::Runes | Effect::Off => (area, 1.0),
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
    pub run: Run,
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
        look.animations = false;
        assert!(Run::new(ms(0), 200, &look).over(ms(0)));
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
        for effect in [Effect::Runes, Effect::Pop, Effect::Slide, Effect::Fade, Effect::Off] {
            assert_eq!(pose(effect, area, 1.0), (area, 1.0), "{effect:?}");
        }
    }
}
