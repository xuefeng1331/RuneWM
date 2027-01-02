//! Pictures of letters and simple shapes, placed to the pixel. The bar, frames, menus and cards are made of these.

use std::{cell::Cell, hash::{DefaultHasher, Hash, Hasher}};

use smithay::{
    backend::{allocator::Fourcc, renderer::element::memory::MemoryRenderBuffer},
    utils::{Logical, Rectangle, Size, Transform},
};

use crate::text::{CH, CW, Fonts, Mask, Rgb, char_cols, text_cols};

/// Pixels on screen, or inside a picture.
pub type Px = Rectangle<i32, Logical>;

pub fn px(x: i32, y: i32, w: i32, h: i32) -> Px {
    Rectangle::new((x, y).into(), (w.max(0), h.max(0)).into())
}

thread_local! {
    /// Pixels on the monitor for each of ours, so letters stay sharp when everything is made bigger.
    static ZOOM: Cell<f32> = const { Cell::new(1.0) };
}

pub fn zoom() -> f32 {
    ZOOM.get()
}

pub fn set_zoom(zoom: f32) {
    ZOOM.set(zoom);
}

/// The size of something that was painted this big in our own pixels, and the part of the painting that this is.
pub fn unzoomed(wide: i32, high: i32) -> (Size<i32, Logical>, Size<f64, Logical>) {
    let zoom = ZOOM.get();
    let own = |n: i32| (n as f32 / zoom).floor() as i32;
    let (w, h) = (own(wide), own(high));
    ((w, h).into(), ((w as f32 * zoom) as f64, (h as f32 * zoom) as f64).into())
}

/// Everything is given in our own pixels; how many real ones that is, is its own business.
pub struct Canvas {
    pub w: i32,
    pub h: i32,
    pub zoom: f32,
    /// how much of what is painted now covers what is there
    pub strength: f32,
    /// real pixels
    wide: i32,
    high: i32,
    /// blue, green, red, alpha, the colours already multiplied by the alpha
    data: Vec<u8>,
}

/// How much of the pixel at (x, y) lies inside a rectangle with round corners.
fn cover(r: Px, radius: f32, x: i32, y: i32) -> f32 {
    let half = (r.size.w as f32 / 2.0, r.size.h as f32 / 2.0);
    let radius = radius.min(half.0).min(half.1);
    let qx = (x as f32 + 0.5 - r.loc.x as f32 - half.0).abs() - half.0 + radius;
    let qy = (y as f32 + 0.5 - r.loc.y as f32 - half.1).abs() - half.1 + radius;
    let far = qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - radius;
    (0.5 - far).clamp(0.0, 1.0)
}

impl Canvas {
    pub fn new(w: i32, h: i32) -> Self {
        Self::zoomed(w, h, ZOOM.get())
    }

    pub fn zoomed(w: i32, h: i32, zoom: f32) -> Self {
        let (w, h) = (w.max(1), h.max(1));
        let (wide, high) = ((w as f32 * zoom).ceil() as i32, (h as f32 * zoom).ceil() as i32);
        Self { w, h, zoom, strength: 1.0, wide, high, data: vec![0; (wide * high * 4) as usize] }
    }

    /// Something to paint on that isn't empty: blue, green, red and alpha of `w` times `h` pixels.
    pub fn over(data: Vec<u8>, w: i32, h: i32) -> Self {
        assert_eq!(data.len(), (w * h * 4) as usize);
        Self { w, h, zoom: 1.0, strength: 1.0, wide: w, high: h, data }
    }

    /// Puts another canvas with the same zoom on this one, over what is there.
    pub fn paste(&mut self, other: &Canvas, x: i32, y: i32) {
        let (x, y) = (self.real(x), self.real(y));
        let (left, right) = ((-x).max(0), other.wide.min(self.wide - x));
        if left >= right {
            return;
        }
        for row in (-y).max(0)..other.high.min(self.high - y) {
            let (from, to) = ((row * other.wide * 4) as usize, (((y + row) * self.wide + x + left) * 4) as usize);
            let from = &other.data[from + left as usize * 4..from + right as usize * 4];
            let (from, to) = (from.as_chunks::<4>().0, self.data[to..to + from.len()].as_chunks_mut::<4>().0);
            for (from, to) in from.iter().zip(to) {
                match from[3] {
                    255 => *to = *from,
                    solid => for i in 0..4 {
                        to[i] = (from[i] as u32 + (to[i] as u32 * (255 - solid as u32) + 127) / 255) as u8;
                    },
                }
            }
        }
    }

    /// All of its real pixels at once.
    pub fn fill(&mut self, data: Vec<u8>) {
        assert_eq!(data.len(), self.data.len());
        self.data = data;
    }

    pub fn data(&self) -> &[u8] {
        &self.data
    }

    fn real(&self, n: i32) -> i32 {
        (n as f32 * self.zoom).round() as i32
    }

    fn real_rect(&self, r: Px) -> Px {
        let (x, y) = (self.real(r.loc.x), self.real(r.loc.y));
        px(x, y, self.real(r.loc.x + r.size.w) - x, self.real(r.loc.y + r.size.h) - y)
    }

    fn dot(&mut self, x: i32, y: i32, c: Rgb, a: f32) {
        if a <= 0.0 || x < 0 || y < 0 || x >= self.wide || y >= self.high {
            return;
        }
        let a = (a.min(1.0) * self.strength * 255.0 + 0.5) as u32;
        let at = ((y * self.wide + x) * 4) as usize;
        for (i, part) in [c & 255, (c >> 8) & 255, (c >> 16) & 255, 255].into_iter().enumerate() {
            let old = self.data[at + i] as u32;
            self.data[at + i] = ((part * a + old * (255 - a) + 127) / 255) as u8;
        }
    }

    fn block(&mut self, r: Px, c: Rgb) {
        let (left, right) = (r.loc.x.max(0), (r.loc.x + r.size.w).min(self.wide));
        for y in r.loc.y.max(0)..(r.loc.y + r.size.h).min(self.high) {
            if self.strength >= 1.0 && left < right {
                // most of what we paint is this, so it doesn't mix what it covers anyway
                let at = |x: i32| ((y * self.wide + x) * 4) as usize;
                let (pixels, _) = self.data[at(left)..at(right)].as_chunks_mut::<4>();
                pixels.fill([c as u8, (c >> 8) as u8, (c >> 16) as u8, 255]);
                continue;
            }
            for x in left..right {
                self.dot(x, y, c, 1.0);
            }
        }
    }

    pub fn rect(&mut self, r: Px, c: Rgb) {
        self.block(self.real_rect(r), c);
    }

    /// A filled rectangle with round corners.
    pub fn round(&mut self, r: Px, radius: i32, c: Rgb) {
        let (r, radius) = (self.real_rect(r), self.real(radius));
        // only the corners are round
        let (flat, middle) = (r.loc.y + radius..r.loc.y + r.size.h - radius, r.loc.x + radius..r.loc.x + r.size.w - radius);
        self.block(px(r.loc.x, flat.start, r.size.w, r.size.h - 2 * radius), c);
        for y in (r.loc.y.max(0)..(r.loc.y + r.size.h).min(self.high)).filter(|y| !flat.contains(y)) {
            // where the corners touch each other, no pixel is for sure
            let plain = if flat.is_empty() { 0..0 } else { middle.clone() };
            self.block(px(plain.start, y, plain.len() as i32, 1), c);
            for x in (r.loc.x.max(0)..(r.loc.x + r.size.w).min(self.wide)).filter(|x| !plain.contains(x)) {
                self.dot(x, y, c, cover(r, radius as f32, x, y));
            }
        }
    }

    /// The same with a colour for each place.
    pub fn round_of(&mut self, r: Px, radius: i32, colour: impl Fn(i32, i32) -> Rgb) {
        let zoom = self.zoom;
        let (r, radius) = (self.real_rect(r), self.real(radius));
        for y in r.loc.y.max(0)..(r.loc.y + r.size.h).min(self.high) {
            for x in r.loc.x.max(0)..(r.loc.x + r.size.w).min(self.wide) {
                self.dot(x, y, colour((x as f32 / zoom) as i32, (y as f32 / zoom) as i32), cover(r, radius as f32, x, y));
            }
        }
    }

    /// Just the edge of one, `width` pixels thick. It may be bigger than the picture, which then shows a part of it.
    pub fn ring(&mut self, r: Px, radius: i32, width: i32, colour: impl Fn(i32, i32) -> Rgb) {
        let zoom = self.zoom;
        let (r, radius, width) = (self.real_rect(r), self.real(radius), self.real(width).max(1));
        let inner = px(r.loc.x + width, r.loc.y + width, r.size.w - 2 * width, r.size.h - 2 * width);
        let (hole, corner) = ((radius - width).max(0), radius.max(width));
        let (left, right) = (r.loc.x + corner, r.loc.x + r.size.w - corner);
        let (top, bottom) = (r.loc.y + corner, r.loc.y + r.size.h - corner);
        for y in r.loc.y.max(0)..(r.loc.y + r.size.h).min(self.high) {
            let mut x = r.loc.x.max(0);
            while x < (r.loc.x + r.size.w).min(self.wide) {
                // nothing to see in the middle
                let (level, upright) = ((left..right).contains(&x), (top..bottom).contains(&y));
                if level && upright {
                    x = right;
                    continue;
                }
                let a = if (level || upright) && left < right && top < bottom {
                    // a straight side has whole pixels only
                    let on_it = if level { y < inner.loc.y || y >= inner.loc.y + inner.size.h } else { x < inner.loc.x || x >= inner.loc.x + inner.size.w };
                    on_it as u8 as f32
                } else {
                    cover(r, radius as f32, x, y) - if inner.size.w > 0 && inner.size.h > 0 { cover(inner, hole as f32, x, y) } else { 0.0 }
                };
                if a > 0.0 {
                    self.dot(x, y, colour((x as f32 / zoom) as i32, (y as f32 / zoom) as i32), a);
                }
                x += 1;
            }
        }
    }

    /// A straight line with round ends.
    pub fn stroke(&mut self, a: (f32, f32), b: (f32, f32), width: f32, c: Rgb) {
        let z = self.zoom;
        let (a, b, width) = ((a.0 * z, a.1 * z), (b.0 * z, b.1 * z), width * z);
        let (from_x, to_x) = (a.0.min(b.0) - width, a.0.max(b.0) + width);
        let (from_y, to_y) = (a.1.min(b.1) - width, a.1.max(b.1) + width);
        for y in from_y as i32..=to_y as i32 {
            for x in from_x as i32..=to_x as i32 {
                self.dot(x, y, c, near(a, b, width, x, y));
            }
        }
    }

    /// Writes one line of text into a row `CH` pixels high and returns where it ends.
    pub fn text(&mut self, fonts: &mut Fonts, mut x: i32, y: i32, s: &str, c: Rgb, bold: bool) -> i32 {
        // rounded up: neighbours may share a pixel, but there is never a hole in a line
        let cell = ((CW as f32 * self.zoom).ceil() as i32, (CH as f32 * self.zoom).ceil() as i32);
        for ch in s.chars() {
            let cols = char_cols(ch);
            if cols > 0 {
                let mask = fonts.sized(ch, bold, cell.0, cell.1);
                self.stamp(&mask, self.real(x), self.real(y), c);
            }
            x += cols * CW;
        }
        x
    }

    /// The same in letters of any size: how wide and high one is.
    pub fn letters(&mut self, fonts: &mut Fonts, (mut x, y): (i32, i32), s: &str, c: Rgb, bold: bool, cell: (i32, i32)) {
        let real = ((cell.0 as f32 * self.zoom).ceil() as i32, (cell.1 as f32 * self.zoom).ceil() as i32);
        for ch in s.chars() {
            let cols = char_cols(ch);
            if cols > 0 {
                let mask = fonts.sized(ch, bold, real.0, real.1);
                self.stamp(&mask, self.real(x), self.real(y), c);
            }
            x += cols * cell.0;
        }
    }

    /// A single character as big as you like, its middle at (x, y).
    pub fn icon(&mut self, fonts: &mut Fonts, ch: char, (x, y): (i32, i32), size: i32, c: Rgb) {
        let size = self.real(size).max(2);
        let mask = fonts.icon(ch, size);
        self.stamp(&mask, self.real(x) - size / 2, self.real(y) - size / 2, c);
    }

    /// A drawing of letters, line by line, as big as it fits into a square with its middle at (x, y). Coloured from the top down.
    pub fn drawing(&mut self, fonts: &mut Fonts, text: &str, (x, y): (i32, i32), size: i32, c: impl Fn(f32) -> Rgb) {
        // in the settings a new line is written as \n
        let text = text.replace("\\n", "\n");
        let lines: Vec<&str> = text.lines().take(16).collect();
        let (many, cols) = (lines.len() as i32, lines.iter().map(|l| text_cols(l)).max().unwrap_or(0).max(1));
        // letters are twice as high as they are wide
        let wide = (size / many / 2).min(size / cols).max(1);
        let (left, top) = (x - cols * wide / 2, y - many * wide);
        for (n, line) in lines.iter().enumerate() {
            self.letters(fonts, (left, top + 2 * wide * n as i32), line, c(n as f32 / (many - 1).max(1) as f32), false, (wide, 2 * wide));
        }
    }

    fn stamp(&mut self, mask: &Mask, x: i32, y: i32, c: Rgb) {
        for (i, a) in mask.alpha.iter().enumerate().filter(|(_, a)| **a > 0) {
            self.dot(x + i as i32 % mask.w, y + i as i32 / mask.w, c, *a as f32 / 255.0);
        }
    }
}

/// How much of a pixel lies on the line from `a` to `b`.
pub fn near(a: (f32, f32), b: (f32, f32), width: f32, x: i32, y: i32) -> f32 {
    let (px, py) = (x as f32 + 0.5 - a.0, y as f32 + 0.5 - a.1);
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let along = ((px * dx + py * dy) / (dx * dx + dy * dy).max(0.001)).clamp(0.0, 1.0);
    (width / 2.0 + 0.5 - (px - dx * along).hypot(py - dy * along)).clamp(0.0, 1.0)
}

/// A canvas that is on screen. Painted again only when what it shows is something else.
pub struct Picture {
    key: Option<u64>,
    size: (i32, i32),
    pub buffer: MemoryRenderBuffer,
}

impl Default for Picture {
    fn default() -> Self {
        Self { key: None, size: (0, 0), buffer: MemoryRenderBuffer::new(Fourcc::Argb8888, (1, 1), 1, Transform::Normal, None) }
    }
}

impl Picture {
    pub fn size(&self) -> (i32, i32) {
        self.size
    }

    pub fn show(&mut self, what: impl Hash, paint: impl FnOnce() -> Canvas) {
        let mut hasher = DefaultHasher::new();
        (what, ZOOM.get().to_bits()).hash(&mut hasher);
        let key = Some(hasher.finish());
        if key == self.key {
            return;
        }
        let canvas = paint();
        let size = (canvas.wide, canvas.high);
        if Size::from(size) != self.buffer.size() {
            self.buffer = MemoryRenderBuffer::from_slice(&canvas.data, Fourcc::Argb8888, size, 1, Transform::Normal, None);
        } else {
            let _ = self.buffer.render().draw(|mem| {
                mem.copy_from_slice(&canvas.data);
                Ok::<_, std::convert::Infallible>(vec![Rectangle::from_size(size.into())])
            });
        }
        (self.key, self.size) = (key, (canvas.w, canvas.h));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn alpha(c: &Canvas, x: i32, y: i32) -> u8 {
        c.data[((y * c.w + x) * 4 + 3) as usize]
    }

    /// Whole rows at once have to give the very same picture as one pixel after the other.
    #[test]
    fn fast_is_right() {
        let mut under = Canvas::new(60, 40);
        under.round_of(px(0, 0, 60, 40), 12, |x, y| (x * 4 * 65536 + y * 6 * 256 + 99) as Rgb);
        let mut over = Canvas::new(30, 20);
        over.round(px(0, 0, 30, 20), 9, 0x123456);
        over.stroke((3.0, 3.0), (25.0, 14.0), 3.0, 0xffeedd);
        for (x, y) in [(5, 5), (-7, -4), (45, 30), (-40, 0), (0, 50), (100, 3)] {
            let (mut fast, mut slow) = (Canvas::over(under.data.clone(), 60, 40), Canvas::over(under.data.clone(), 60, 40));
            fast.paste(&over, x, y);
            for (i, from) in over.data.chunks(4).enumerate() {
                let (x, y) = (x + i as i32 % 30, y + i as i32 / 30);
                if (0..60).contains(&x) && (0..40).contains(&y) {
                    let at = ((y * 60 + x) * 4) as usize;
                    for i in 0..4 {
                        slow.data[at + i] = (from[i] as u32 + (slow.data[at + i] as u32 * (255 - from[3] as u32) + 127) / 255) as u8;
                    }
                }
            }
            assert!(fast.data == slow.data, "pasted at {x}, {y}");
            let r = px(x, y, 30, 20);
            fast.rect(r, 0x8090a0);
            for y in y..y + 20 {
                (x..x + 30).for_each(|x| slow.dot(x, y, 0x8090a0, 1.0));
            }
            assert!(fast.data == slow.data, "a rectangle at {x}, {y}");
        }
        for (w, h, radius, width) in [(40, 30, 8, 2), (40, 30, 0, 3), (40, 30, 3, 5), (17, 30, 8, 1), (16, 16, 8, 2), (9, 30, 12, 2), (30, 5, 1, 4), (3, 3, 9, 1), (80, 50, 12, 2)] {
            let (r, hue) = (px(6, -3, w, h), |x: i32, y: i32| (x * 3 + y * 700) as Rgb);
            let (mut fast, mut slow) = (Canvas::over(under.data.clone(), 60, 40), Canvas::over(under.data.clone(), 60, 40));
            fast.round(r, radius, 0x8090a0);
            fast.ring(r, radius, width, hue);
            let all = || (-3..40).flat_map(|y| (6..60).map(move |x| (x, y))).filter(|(x, y)| *x < 6 + w && *y < h - 3);
            all().for_each(|(x, y)| slow.dot(x, y, 0x8090a0, cover(r, radius as f32, x, y)));
            let inner = px(6 + width, width - 3, w - 2 * width, h - 2 * width);
            for (x, y) in all() {
                let hole = if inner.size.w > 0 && inner.size.h > 0 { cover(inner, (radius - width).max(0) as f32, x, y) } else { 0.0 };
                slow.dot(x, y, hue(x, y), cover(r, radius as f32, x, y) - hole);
            }
            assert!(fast.data == slow.data, "{w}x{h}, corners of {radius}, {width} thick");
        }
    }

    #[test]
    fn shapes() {
        let mut c = Canvas::new(40, 30);
        c.round(px(0, 0, 40, 30), 8, 0xffffff);
        assert_eq!((alpha(&c, 0, 0), alpha(&c, 39, 29), alpha(&c, 20, 0), alpha(&c, 0, 15)), (0, 0, 255, 255));
        let mut c = Canvas::new(40, 30);
        c.ring(px(0, 0, 40, 30), 8, 2, |_, _| 0xffffff);
        assert_eq!((alpha(&c, 20, 1), alpha(&c, 20, 2), alpha(&c, 1, 15), alpha(&c, 2, 15), alpha(&c, 38, 15)), (255, 0, 255, 0, 255));
        // far outside, upside down and empty are all fine
        c.rect(px(-50, -50, 500, 60), 1);
        c.ring(px(5, 5, 1, 1), 9, 4, |_, _| 0);
        c.ring(px(-10, -500, 700, 505), 8, 2, |_, _| 0);
        c.round(px(5, 5, 3, 3), 9, 0);
        c.stroke((-9.0, -9.0), (99.0, 99.0), 2.0, 0);
        Canvas::new(-4, 0).rect(px(0, 0, 5, 5), 0);
    }

    /// See-through corners must not leave a dark or bright edge.
    #[test]
    fn colours_never_outshine_their_alpha() {
        let mut c = Canvas::new(30, 30);
        c.round(px(1, 1, 28, 28), 9, 0xffffff);
        c.ring(px(1, 1, 28, 28), 9, 2, |x, _| if x > 9 { 0xff8800 } else { 0x0088ff });
        assert!(c.data.as_chunks::<4>().0.iter().all(|p| p[..3].iter().all(|part| *part <= p[3])));
    }
}
