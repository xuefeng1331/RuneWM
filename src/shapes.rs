//! What the graphics card draws by itself: lines around windows, their shadows, and round corners.

use std::hash::{DefaultHasher, Hash, Hasher};

use smithay::{
    backend::renderer::{
        element::{Element, Id, Kind, RenderElement, UnderlyingStorage, surface::WaylandSurfaceRenderElement, utils::CropRenderElement},
        gles::{GlesError, GlesFrame, GlesPixelProgram, GlesRenderer, GlesTexProgram, Uniform, UniformName, UniformType, UniformValue, ffi},
        utils::{CommitCounter, DamageSet, OpaqueRegions},
    },
    utils::{Buffer, Physical, Rectangle, Scale, Transform},
};

use crate::{
    canvas::{Px, px},
    text::Rgb,
    theme,
};

/// One to four colours and the way they go, or the theme's own.
#[derive(Clone, Debug, PartialEq)]
pub struct Blend {
    /// red, green, blue, alpha
    pub colours: Vec<[f32; 4]>,
    /// degrees, 0 is to the right and 90 is down
    pub angle: f32,
    text: String,
}

impl Default for Blend {
    fn default() -> Self {
        Self { colours: Vec::new(), angle: 45.0, text: String::new() }
    }
}

pub fn parts(c: Rgb) -> [f32; 4] {
    let part = |shift: u32| ((c >> shift) & 255) as f32 / 255.0;
    [part(16), part(8), part(0), 1.0]
}

impl Blend {
    pub fn of(colours: &[Rgb], angle: f32) -> Self {
        Self { colours: colours.iter().map(|c| parts(*c)).collect(), angle, text: String::new() }
    }

    /// `#ff9ec4 #8be9fd80 45deg`; nothing at all is the theme's
    pub fn parse(text: &str) -> Option<Self> {
        let mut out = Self { text: text.split_whitespace().collect::<Vec<_>>().join(" "), ..Self::default() };
        for word in text.split_whitespace() {
            if let Some(angle) = word.strip_suffix("deg") {
                out.angle = angle.parse().ok().filter(|a: &f32| a.is_finite() && a.abs() <= 3600.0)?;
                continue;
            }
            let hex = word.trim_start_matches('#');
            let (colour, clear) = match hex.len() {
                8 if hex.is_ascii() => (theme::parse(&hex[..6])?, u8::from_str_radix(&hex[6..], 16).ok()?),
                _ => (theme::parse(hex)?, 255),
            };
            let mut parts = parts(colour);
            parts[3] = clear as f32 / 255.0;
            out.colours.push(parts);
        }
        (out.colours.len() <= 4 && (out.text.is_empty() || !out.colours.is_empty())).then_some(out)
    }

    pub fn is_empty(&self) -> bool {
        self.colours.is_empty()
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    /// On its way to another one.
    pub fn towards(&self, to: &Self, t: f32) -> Self {
        let n = self.colours.len().max(to.colours.len());
        let part = |i: usize| i as f32 / (n - 1).max(1) as f32;
        let clear = |b: &Self| b.colours.iter().map(|c| c[3]).sum::<f32>() / b.colours.len().max(1) as f32;
        let alpha = clear(self) + (clear(to) - clear(self)) * t;
        let colours = (0..n).map(|i| {
            let [r, g, b, _] = parts(theme::mix(self.at(part(i)), to.at(part(i)), t));
            [r, g, b, alpha]
        }).collect();
        Self { colours, angle: self.angle, text: String::new() }
    }

    /// The colour at a part of the way, 0 to 1, for what isn't drawn by the graphics card.
    /// One of them; the last one stands for all that aren't there.
    pub fn nth(&self, n: usize) -> Rgb {
        self.colours.get(n).or(self.colours.last()).map_or(0, |c| c[..3].iter().fold(0, |all, p| all << 8 | (p * 255.0).round() as u32))
    }

    pub fn at(&self, along: f32) -> Rgb {
        let last = self.colours.len().saturating_sub(1);
        let step = along.clamp(0.0, 1.0) * last as f32;
        theme::mix(self.nth(step as usize), self.nth(step as usize + 1), step.fract())
    }
}

/// How a shape is painted. Places are on screen, in our own pixels.
#[derive(Clone, Debug, Default)]
pub struct Paint {
    pub area: Px,
    pub radius: f32,
    /// of the line; 0 fills it
    pub width: f32,
    /// two thin lines instead of one
    pub split: bool,
    /// how far a shadow reaches; 0 is no shadow
    pub soft: f32,
    /// the window a shadow belongs to
    pub hole: Px,
    pub blend: Blend,
    /// how far the light has run around since the focus came, and the colour before it
    pub lit: Option<(f32, Rgb, f32)>,
}

/// A part of the screen with a part of a shape in it.
pub struct Shape {
    id: Id,
    at: Px,
    alpha: f32,
    program: GlesPixelProgram,
    commit: CommitCounter,
    uniforms: Vec<(&'static str, UniformValue)>,
}

const NAMES: [(&str, UniformType); 16] = [
    ("zoom", UniformType::_1f), ("box", UniformType::_4f), ("radius", UniformType::_1f), ("width", UniformType::_1f),
    ("split", UniformType::_1f), ("soft", UniformType::_1f), ("hole", UniformType::_4f), ("c0", UniformType::_4f), ("c1", UniformType::_4f),
    ("c2", UniformType::_4f), ("c3", UniformType::_4f), ("count", UniformType::_1f), ("turn", UniformType::_2f), ("lit", UniformType::_1f),
    ("rest", UniformType::_4f), ("start", UniformType::_1f),
];

pub fn compile(renderer: &mut GlesRenderer) -> Result<GlesPixelProgram, GlesError> {
    let names: Vec<_> = NAMES.iter().map(|(name, kind)| UniformName::new(*name, *kind)).collect();
    renderer.compile_custom_pixel_shader(include_str!("shape.frag"), &names)
}

impl Shape {
    pub fn new(program: &GlesPixelProgram, id: &Id, at: Px, paint: &Paint, alpha: f32) -> Self {
        let rect = |r: Px| [(r.loc.x - at.loc.x) as f32, (r.loc.y - at.loc.y) as f32, r.size.w as f32, r.size.h as f32];
        let own = |i: usize| paint.blend.colours.get(i).or(paint.blend.colours.last()).copied().unwrap_or([0.0, 0.0, 0.0, 1.0]);
        let (sin, cos) = paint.blend.angle.to_radians().sin_cos();
        let (lit, rest, start) = paint.lit.unwrap_or((1.0, 0, 0.0));
        let mut hasher = DefaultHasher::new();
        alpha.to_bits().hash(&mut hasher);
        let mut uniforms = Vec::with_capacity(NAMES.len());
        let mut add = |name, numbers: &[f32]| {
            numbers.iter().for_each(|n| n.to_bits().hash(&mut hasher));
            uniforms.push((name, match *numbers {
                [a] => UniformValue::_1f(a),
                [a, b] => UniformValue::_2f(a, b),
                [a, b, c, d] => UniformValue::_4f(a, b, c, d),
                _ => unreachable!("no other sizes"),
            }));
        };
        add("box", &rect(paint.area));
        add("radius", &[paint.radius]);
        add("width", &[paint.width]);
        add("split", &[paint.split as u8 as f32]);
        add("soft", &[paint.soft]);
        add("hole", &rect(paint.hole));
        for (i, name) in ["c0", "c1", "c2", "c3"].into_iter().enumerate() {
            add(name, &own(i));
        }
        add("count", &[paint.blend.colours.len().max(1) as f32]);
        add("turn", &[cos, sin]);
        add("lit", &[lit]);
        add("rest", &parts(rest));
        add("start", &[start]);
        Self { id: id.clone(), at, alpha, program: program.clone(), commit: CommitCounter::from(hasher.finish() as usize), uniforms }
    }
}

impl Element for Shape {
    fn id(&self) -> &Id {
        &self.id
    }
    fn current_commit(&self) -> CommitCounter {
        self.commit
    }
    fn src(&self) -> Rectangle<f64, Buffer> {
        Rectangle::from_size((self.at.size.w as f64, self.at.size.h as f64).into())
    }
    fn geometry(&self, _: Scale<f64>) -> Rectangle<i32, Physical> {
        self.at.to_physical(1)
    }
    fn alpha(&self) -> f32 {
        self.alpha
    }
    fn kind(&self) -> Kind {
        Kind::Unspecified
    }
}

impl RenderElement<GlesRenderer> for Shape {
    fn draw(
        &self, frame: &mut GlesFrame<'_, '_>, src: Rectangle<f64, Buffer>, dst: Rectangle<i32, Physical>,
        damage: &[Rectangle<i32, Physical>], _: &[Rectangle<i32, Physical>],
    ) -> Result<(), GlesError> {
        let zoom = UniformValue::_1f(dst.size.w as f32 / self.at.size.w.max(1) as f32);
        let uniforms: Vec<_> = self.uniforms.iter().map(|(name, value)| Uniform::new(*name, value.clone())).chain([Uniform::new("zoom", zoom)]).collect();
        frame.render_pixel_shader_to(&self.program, src, dst, self.at.size.to_buffer(1, Transform::Normal), Some(damage), self.alpha, &uniforms)
    }
    fn underlying_storage(&self, _: &mut GlesRenderer) -> Option<UnderlyingStorage<'_>> {
        None
    }
}

/// What lies between two boxes, in four parts. The middle, where there is nothing to see, is left out.
pub fn around(outer: Px, inner: Px) -> [Px; 4] {
    let inner = inner.intersection(outer).unwrap_or_else(|| px(outer.loc.x, outer.loc.y, 0, 0));
    let (right, bottom) = (inner.loc.x + inner.size.w, inner.loc.y + inner.size.h);
    let (far_right, far_bottom) = (outer.loc.x + outer.size.w, outer.loc.y + outer.size.h);
    [
        px(outer.loc.x, outer.loc.y, outer.size.w, inner.loc.y - outer.loc.y),
        px(outer.loc.x, bottom, outer.size.w, far_bottom - bottom),
        px(outer.loc.x, inner.loc.y, inner.loc.x - outer.loc.x, inner.size.h),
        px(right, inner.loc.y, far_right - right, inner.size.h),
    ]
}

/// The same box with this much taken off on each side.
pub fn inset(r: Px, by: i32) -> Px {
    px(r.loc.x + by, r.loc.y + by, r.size.w - 2 * by, r.size.h - 2 * by)
}

/// Only what is inside of a box with round corners is to be seen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Clip {
    pub area: Px,
    pub radius: f32,
}

pub const CLIP: [(&str, UniformType); 4] = [
    ("clip_box", UniformType::_4f), ("clip_radius", UniformType::_1f), ("clip_turn", UniformType::_4f), ("clip_move", UniformType::_2f),
];

/// What a shader with `clip.glsl` in it needs to know, for something that lies at `own` and is drawn at `dst`.
pub fn clip_uniforms(frame: &mut GlesFrame<'_, '_>, clip: Option<Clip>, own: Rectangle<i32, Physical>, dst: Rectangle<i32, Physical>) -> Result<Vec<Uniform<'static>>, GlesError> {
    let Some(clip) = clip else { return Ok(vec![Uniform::new("clip_radius", UniformValue::_1f(0.0))]) };
    // it is as big as on the monitor, or as we count: whatever fits better
    let whole = crate::canvas::zoom() as f64;
    let off = |zoom: f64| (own.size.w as f64 * zoom - dst.size.w as f64).abs() + (own.size.h as f64 * zoom - dst.size.h as f64).abs();
    let zoom = if off(whole) < off(1.0) { whole } else { 1.0 };
    let at = |n: i32, own: i32, dst: i32| (dst as f64 + (n - own) as f64 * zoom) as f32;
    let area = UniformValue::_4f(
        at(clip.area.loc.x, own.loc.x, dst.loc.x), at(clip.area.loc.y, own.loc.y, dst.loc.y),
        (clip.area.size.w as f64 * zoom) as f32, (clip.area.size.h as f64 * zoom) as f32,
    );
    let mut view = [0i32; 4];
    // SAFETY: it writes four numbers
    frame.with_context(|gl| unsafe { gl.GetIntegerv(ffi::VIEWPORT, view.as_mut_ptr()) })?;
    // the other way around from how places become pixels of the target
    let m = *frame.projection();
    let (wide, high) = (2.0 / view[2].max(1) as f32, 2.0 / view[3].max(1) as f32);
    let (x, y) = (-(view[0] as f32) * wide - 1.0 - m[6], -(view[1] as f32) * high - 1.0 - m[7]);
    let one = 1.0 / (m[0] * m[4] - m[3] * m[1]);
    Ok(vec![
        Uniform::new("clip_box", area),
        Uniform::new("clip_radius", UniformValue::_1f(clip.radius * zoom as f32)),
        Uniform::new("clip_turn", UniformValue::_4f(m[4] * wide * one, -m[1] * wide * one, -m[3] * high * one, m[0] * high * one)),
        Uniform::new("clip_move", UniformValue::_2f((m[4] * x - m[3] * y) * one, (m[0] * y - m[1] * x) * one)),
    ])
}

type Cropped = CropRenderElement<WaylandSurfaceRenderElement<GlesRenderer>>;

/// A part of an app that reaches into a round corner.
pub struct Rounded {
    inner: Cropped,
    program: GlesTexProgram,
    clip: Clip,
}

impl Rounded {
    /// Gives the app's part back if no corner touches it.
    #[allow(clippy::result_large_err)]
    pub fn new(inner: Cropped, program: &GlesTexProgram, clip: Clip) -> Result<Self, Cropped> {
        let own = inner.geometry(1.0.into());
        if clip.radius < 1.0 || !corners(clip).iter().any(|c| c.overlaps(own)) {
            return Err(inner);
        }
        Ok(Self { inner, program: program.clone(), clip })
    }
}

fn corners(clip: Clip) -> [Rectangle<i32, Physical>; 4] {
    let (r, a) = (clip.radius.ceil() as i32, clip.area);
    let (right, bottom) = (a.loc.x + a.size.w - r, a.loc.y + a.size.h - r);
    [(a.loc.x, a.loc.y), (right, a.loc.y), (a.loc.x, bottom), (right, bottom)].map(|(x, y)| px(x, y, r, r).to_physical(1))
}

impl Element for Rounded {
    fn id(&self) -> &Id {
        self.inner.id()
    }
    fn current_commit(&self) -> CommitCounter {
        self.inner.current_commit()
    }
    fn src(&self) -> Rectangle<f64, Buffer> {
        self.inner.src()
    }
    fn geometry(&self, scale: Scale<f64>) -> Rectangle<i32, Physical> {
        self.inner.geometry(scale)
    }
    fn transform(&self) -> Transform {
        self.inner.transform()
    }
    fn damage_since(&self, scale: Scale<f64>, commit: Option<CommitCounter>) -> DamageSet<i32, Physical> {
        self.inner.damage_since(scale, commit)
    }
    fn opaque_regions(&self, scale: Scale<f64>) -> OpaqueRegions<i32, Physical> {
        let own = self.inner.geometry(scale).loc;
        let corners = corners(self.clip).map(|mut c| {
            c.loc -= own;
            c
        });
        Rectangle::subtract_rects_many(self.inner.opaque_regions(scale), corners).into_iter().collect()
    }
    fn alpha(&self) -> f32 {
        self.inner.alpha()
    }
    fn kind(&self) -> Kind {
        self.inner.kind()
    }
}

impl RenderElement<GlesRenderer> for Rounded {
    fn draw(
        &self, frame: &mut GlesFrame<'_, '_>, src: Rectangle<f64, Buffer>, dst: Rectangle<i32, Physical>,
        damage: &[Rectangle<i32, Physical>], opaque: &[Rectangle<i32, Physical>],
    ) -> Result<(), GlesError> {
        let uniforms = clip_uniforms(frame, Some(self.clip), self.inner.geometry(1.0.into()), dst)?;
        // shortcut: a surface that is one single colour is drawn without a shader and keeps its corners, until an app is seen doing that
        frame.override_default_tex_program(self.program.clone(), uniforms);
        let drawn = RenderElement::<GlesRenderer>::draw(&self.inner, frame, src, dst, damage, opaque);
        frame.clear_tex_program_override();
        drawn
    }
    fn underlying_storage(&self, _: &mut GlesRenderer) -> Option<UnderlyingStorage<'_>> {
        None
    }
}

/// Names for the pieces around a window, so only what changed is drawn again.
pub struct Trim {
    pub ring: [Id; 4],
    pub shadow: [Id; 4],
    /// behind the title, behind the app, and what makes it darker
    pub row: Id,
    pub back: Id,
    pub shade: Id,
}

impl Default for Trim {
    fn default() -> Self {
        let four = || std::array::from_fn(|_| Id::new());
        Self { ring: four(), shadow: four(), row: Id::new(), back: Id::new(), shade: Id::new() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blends() {
        let b = Blend::parse("#ff0000  0000ff80 90deg").unwrap();
        assert_eq!((b.colours.len(), b.angle, b.text(), b.colours[1][3]), (2, 90.0, "#ff0000 0000ff80 90deg", 128.0 / 255.0));
        assert_eq!((b.at(0.0), b.at(1.0), b.at(0.5)), (0xff0000, 0x0000ff, 0x800080));
        assert_eq!(Blend::parse(""), Some(Blend::default()));
        for bad in ["45deg", "red", "#ff000", "#1 #2", "#ffffff x", "#ffffff NaNdeg", "#ffffff #ffffff #ffffff #ffffff #ffffff", "ééé"] {
            assert_eq!(Blend::parse(bad), None, "{bad}");
        }
    }

    #[test]
    fn four_parts_around() {
        let (outer, inner) = (px(0, 0, 100, 80), px(10, 5, 60, 70));
        let area = |r: Px| r.size.w * r.size.h;
        let parts = around(outer, inner);
        assert_eq!(parts.iter().copied().map(area).sum::<i32>(), area(outer) - area(inner));
        assert!(parts.iter().all(|p| !p.overlaps(inner) && outer.contains_rect(*p)), "{parts:?}");
        // nothing left in the middle
        assert_eq!(around(outer, inset(outer, 60)).iter().copied().map(area).sum::<i32>(), area(outer));
    }
}
