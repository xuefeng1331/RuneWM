//! What helps to see: a magnifier around the pointer, a pointer that grows when the mouse is shaken, letters that trail
//! behind it, and picking a color from the screen.

use std::{
    collections::{HashMap, VecDeque},
    time::Duration,
};

use smithay::{
    backend::renderer::gles::GlesRenderer,
    input::pointer::{CursorIcon, CursorImageStatus},
    utils::{Buffer, Logical, Physical, Point, Rectangle, Size},
};

use crate::{
    art::noise,
    canvas::{Canvas, Picture, px},
    config::{ColorAs, TrailWay},
    cursor::Cursor,
    render::{self, Elem},
    state::Rune,
    text::{CH, CW, Rgb},
    theme::mix,
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Zoom {
    /// so many steps
    By(i32),
    /// so many times as big; the same again is back to normal
    To(f32),
}

/// A letter behind the pointer.
struct Speck {
    ch: char,
    at: Point<f64, Logical>,
    born: Duration,
    /// a number of its own, for the way it goes
    seed: i32,
}

/// How long the mouse has to be shaken for.
const SHAKE: Duration = Duration::from_millis(1000);
/// A big pointer stays that long after the last shake.
const FOUND: Duration = Duration::from_millis(700);
/// Pixels between two letters.
const STRIDE: f64 = 24.0;
const MOST_SPECKS: usize = 60;

pub struct Lens {
    /// how many times as big everything is, and where that is going
    pub zoom: f64,
    to: f64,
    /// how many times as big the pointer is
    pub grown: f64,
    found_until: Duration,
    way: VecDeque<(Duration, Point<f64, Logical>)>,
    /// the pointer in the biggest size, and what it was loaded for
    big: Option<(Cursor, String, u32)>,
    stepped: Duration,
    specks: VecDeque<Speck>,
    /// since the last letter
    gone: f64,
    count: i32,
    letters: HashMap<(char, usize), Picture>,
    pub picking: Option<Pick>,
}

/// The screen as it was when picking began.
pub struct Pick {
    size: Size<i32, Physical>,
    pixels: Vec<u8>,
    taken: Duration,
    label: Picture,
}

impl Pick {
    /// The color of a pixel. The rows are packed B, G, R, x.
    fn color(&self, at: Point<f64, Physical>) -> Option<Rgb> {
        let (x, y) = (at.x as i32, at.y as i32);
        if x < 0 || y < 0 || x >= self.size.w || y >= self.size.h {
            return None;
        }
        let p = self.pixels.get((y * self.size.w + x) as usize * 4..)?;
        Some((*p.get(2)? as Rgb) << 16 | (*p.get(1)? as Rgb) << 8 | *p.first()? as Rgb)
    }
}

impl Default for Lens {
    fn default() -> Self {
        Self {
            zoom: 1.0, to: 1.0, grown: 1.0, found_until: Duration::ZERO, way: VecDeque::new(), big: None, stepped: Duration::ZERO, specks: VecDeque::new(),
            gone: 0.0, count: 0, letters: HashMap::new(), picking: None,
        }
    }
}

/// Goes most of the way to `to`, less and less the closer it is.
fn nearer(now: f64, to: f64, since: Duration, speed: f64) -> f64 {
    let next = now + (to - now) * (1.0 - (-since.as_secs_f64() * 12.0 * speed).exp());
    if (next - to).abs() < 0.004 * to { to } else { next }
}

/// Whether somebody who moves like this looks for the pointer: much of a way, and never far from where it began.
fn shaken(way: &VecDeque<(Duration, Point<f64, Logical>)>) -> bool {
    let all = || way.iter().map(|(_, at)| *at);
    let side = |of: fn(&Point<f64, Logical>) -> f64| all().map(|p| of(&p)).fold((f64::MAX, f64::MIN), |(low, high), n| (low.min(n), high.max(n)));
    let ((left, right), (top, bottom)) = (side(|p| p.x), side(|p| p.y));
    let across = (right - left).hypot(bottom - top);
    let length: f64 = all().zip(all().skip(1)).map(|(a, b)| (b.x - a.x).hypot(b.y - a.y)).sum();
    across > 80.0 && length > across * 4.0
}

/// A color in the words of programs.
pub fn written(c: Rgb, how: ColorAs) -> String {
    let [r, g, b] = [c >> 16 & 255, c >> 8 & 255, c & 255];
    match how {
        ColorAs::Hex => format!("#{c:06x}"),
        ColorAs::Plain => format!("{c:06x}"),
        ColorAs::Rgb => format!("rgb({r}, {g}, {b})"),
        ColorAs::Hsl => {
            let [r, g, b]: [f32; 3] = [r, g, b].map(|n| n as f32 / 255.0);
            let (most, least) = (r.max(g).max(b), r.min(g).min(b));
            let (light, range): (f32, f32) = ((most + least) / 2.0, most - least);
            let much = if range == 0.0 { 0.0 } else { range / (1.0 - (2.0 * light - 1.0).abs()) };
            let hue = match most {
                _ if range == 0.0 => 0.0,
                m if m == r => ((g - b) / range).rem_euclid(6.0),
                m if m == g => (b - r) / range + 2.0,
                _ => (r - g) / range + 4.0,
            };
            format!("hsl({}, {}%, {}%)", (hue * 60.0).round() as i32 % 360, (much * 100.0).round(), (light * 100.0).round())
        }
    }
}

impl Lens {
    /// The part of the picture that fills the screen now; the pointer stays where it is. Nothing without a magnifier.
    pub fn view(&self, size: Size<i32, Physical>, pointer: Point<f64, Physical>) -> Option<Rectangle<f64, Buffer>> {
        let (w, h) = (size.w as f64, size.h as f64);
        let at = |p: f64, most: f64| p.clamp(0.0, most) * (1.0 - 1.0 / self.zoom);
        (self.zoom > 1.0).then(|| Rectangle::new((at(pointer.x, w), at(pointer.y, h)).into(), (w / self.zoom, h / self.zoom).into()))
    }
}

impl Rune {
    pub fn magnify(&mut self, how: Zoom) {
        let c = &self.config.zoom;
        let (step, most) = (1.0 + c.step as f64 / 100.0, c.most as f64);
        let now = self.time();
        let lens = &mut self.lens;
        let to = match how {
            Zoom::By(n) => lens.to * step.powi(n),
            Zoom::To(to) if (lens.to - (to as f64).min(most)).abs() < 0.01 => 1.0,
            Zoom::To(to) => to as f64,
        };
        // so many steps in and out again end exactly at the start
        lens.to = if to < 1.0 + (step - 1.0) / 2.0 { 1.0 } else { to.min(most) };
        lens.stepped = now;
        if !self.config.look.animations || self.config.look.calm {
            self.lens.zoom = self.lens.to;
        }
        self.queue_redraw();
    }

    /// Everything here that moves by itself goes on. Returns whether there is more to come.
    pub fn step_lens(&mut self) -> bool {
        let now: Duration = self.time();
        let look = &self.config.look;
        let still = !look.animations || look.calm;
        let lens = &mut self.lens;
        let since = now.saturating_sub(std::mem::replace(&mut lens.stepped, now)).min(Duration::from_millis(50));
        let grown = if now < lens.found_until { self.config.pointer.shake.max(1.0) as f64 } else { 1.0 };
        for (is, to) in [(&mut lens.zoom, lens.to), (&mut lens.grown, grown)] {
            *is = if still { to } else { nearer(*is, to, since, look.speed as f64) };
        }
        let life = Duration::from_millis(self.config.pointer.trail_time as u64);
        lens.specks.retain(|s| now < s.born + life);
        // found: what was shaken before that counts no more
        if !lens.found_until.is_zero() && lens.grown == 1.0 && now >= lens.found_until {
            lens.found_until = Duration::ZERO;
            lens.big = None;
            lens.way.clear();
        }
        lens.zoom != lens.to || lens.grown != grown || !lens.specks.is_empty() || now < lens.found_until
    }

    /// The pointer went from one place to another by hand.
    pub fn follow_pointer(&mut self, from: Point<f64, Logical>, to: Point<f64, Logical>) {
        let now: Duration = self.time();
        // things may have changed since
        if self.lens.picking.as_ref().is_some_and(|p| now > p.taken + Duration::from_millis(500)) && let Ok((size, pixels)) = self.screenshot(false)
            && let Some(pick) = &mut self.lens.picking
        {
            (pick.size, pick.pixels, pick.taken) = (size, pixels, now);
        }
        let held = self.pointer.is_grabbed() || self.drag.is_some() || self.holds_desk();
        let c = &self.config.pointer;
        let lens = &mut self.lens;
        if c.shake > 1.0 && !held && !self.lock.on {
            lens.way.push_back((now, to));
            // what made it big doesn't count again once it gets smaller
            let found = lens.found_until;
            lens.way.retain(|(then, _)| *then + SHAKE > now && (found > now || *then >= found));
            if shaken(&lens.way) {
                if lens.found_until < now {
                    lens.stepped = now;
                }
                lens.found_until = now + FOUND;
            }
        } else {
            lens.way.clear();
        }
        let look = &self.config.look;
        // not over a film or a game
        if c.trail.trim().is_empty() || !look.animations || look.calm || self.lock.on || self.wm.has_fullscreen() {
            return;
        }
        let (dx, dy) = (to.x - from.x, to.y - from.y);
        let length = dx.hypot(dy);
        let letters: Vec<char> = c.trail.chars().filter(|c| !c.is_whitespace()).collect();
        let mut at = STRIDE - lens.gone;
        while at <= length {
            lens.count = lens.count.wrapping_add(1);
            let seed = lens.count;
            let ch = letters[(noise(seed, 3, 5) * letters.len() as f32) as usize % letters.len()];
            lens.specks.push_back(Speck { ch, at: (from.x + dx * at / length, from.y + dy * at / length).into(), born: now, seed });
            at += STRIDE;
        }
        lens.gone = length - (at - STRIDE);
        let many = lens.specks.len().saturating_sub(MOST_SPECKS);
        lens.specks.drain(..many);
    }

    /// The letters behind the pointer.
    pub fn trail_elements(&mut self, renderer: &mut GlesRenderer, out: &mut Vec<Elem>) {
        let now: Duration = self.time();
        let (c, look) = (&self.config.pointer, &self.config.look);
        let life = c.trail_time.max(1) as f64 / 1000.0;
        for s in self.lens.specks.iter().rev() {
            let part = (now.saturating_sub(s.born).as_secs_f64() / life).min(1.0);
            let own = |n| noise(s.seed, n, 7) as f64 - 0.5;
            let far = 90.0 * life.min(1.5);
            let (dx, dy) = match c.trail_way {
                TrailWay::Fall => (own(1) * 40.0 * part, far * part * part),
                TrailWay::Rise => (own(1) * 40.0 * part, -far * part),
                TrailWay::Burst => (own(1) * 2.0 * far * part.sqrt(), own(2) * 2.0 * far * part.sqrt()),
                TrailWay::Stay => (0.0, 0.0),
            };
            let hues = &c.trail_colors;
            let hue = s.seed.rem_euclid(hues.colours.len().max(1) as i32) as usize;
            let ink = if hues.is_empty() { look.theme.accent } else { hues.nth(hue) };
            let picture = self.lens.letters.entry((s.ch, hue)).or_default();
            let fonts = &mut self.fonts;
            picture.show((look.stamp, s.ch, ink, c.trail_size.to_bits()), || {
                let mut c = Canvas::zoomed(2 * CW, CH, crate::canvas::zoom() * c.trail_size);
                let from = (2 - crate::text::char_cols(s.ch)) * CW / 2;
                c.text(fonts, from, 0, &s.ch.to_string(), ink, true);
                c
            });
            let size = c.trail_size as f64;
            let at = (s.at.x + dx - CW as f64 * size, s.at.y + dy - CH as f64 * size / 2.0);
            render::picture(renderer, &picture.buffer, Point::<f64, Logical>::from(at).to_i32_round(), None, (1.0 - part) as f32, out);
        }
    }

    /// The pointer for somebody who looks for it: its picture, where its tip is, and how big it is drawn.
    pub fn big_cursor(&mut self, icon: CursorIcon) -> &crate::cursor::Frame {
        let most = (self.config.cursor_pixels() as f32 * self.config.pointer.shake.max(1.0)).min(512.0) as u32;
        let theme = &self.config.cursor;
        if self.lens.big.as_ref().is_none_or(|(_, was, size)| was != theme || *size != most) {
            self.lens.big = Some((Cursor::load(theme, most), theme.clone(), most));
        }
        self.lens.big.as_mut().unwrap().0.frame(icon, Duration::ZERO).0
    }

    /// The next click says which color is meant.
    pub fn pick_color(&mut self) {
        if self.lock.on || self.lens.picking.take().is_some() {
            return self.queue_redraw();
        }
        self.close_menu();
        match self.screenshot(false) {
            Ok((size, pixels)) => self.lens.picking = Some(Pick { size, pixels, taken: self.time(), label: Picture::default() }),
            Err(err) => self.say("No color can be picked", &err),
        }
        self.queue_redraw();
    }

    /// What a mouse button does while a color is picked.
    pub fn end_pick(&mut self, yes: bool) {
        self.lens.picking = None;
        // what is there now, not what was there before
        if yes && let Ok((size, pixels)) = self.screenshot(false)
            && let Some(c) = (Pick { size, pixels, taken: self.time(), label: Picture::default() }).color(self.pointer_pixel())
        {
            let text = written(c, self.config.pick_as);
            self.copy(text.as_str().into());
            self.say(&text, "Copied, you can paste it now.");
        }
        self.queue_redraw();
    }

    fn pointer_pixel(&self) -> Point<f64, Physical> {
        let (at, zoom) = (self.pointer.current_location(), self.zoom());
        (at.x * zoom, at.y * zoom).into()
    }

    pub fn lens_view(&self) -> Option<Rectangle<f64, Buffer>> {
        self.lens.view(self.pixels(), self.pointer_pixel())
    }

    /// The color under the pointer, beside it.
    pub fn pick_elements(&mut self, renderer: &mut GlesRenderer, out: &mut Vec<Elem>) {
        let (pixel, screen) = (self.pointer_pixel(), self.output_size());
        let at = self.pointer.current_location().to_i32_round::<i32>();
        let Self { lens, config, fonts, .. } = self;
        let Some(pick) = &mut lens.picking else { return };
        let (look, t) = (&config.look, config.look.theme);
        let Some(c) = pick.color(pixel) else { return };
        let says = written(c, config.pick_as);
        let (w, h) = ((says.chars().count() as i32 + 2) * CW + 26, CH + 12);
        pick.label.show((look.stamp, c, config.pick_as.name()), || {
            let mut canvas = Canvas::new(w, h);
            let radius = if look.frame.written() { 0 } else { 6 };
            canvas.round(px(0, 0, w, h), radius, t.surface);
            canvas.ring(px(0, 0, w, h), radius, 1, |_, _| t.line);
            canvas.round(px(6, 6, CH, CH), radius / 2, c);
            canvas.ring(px(6, 6, CH, CH), radius / 2, 1, |_, _| mix(c, t.text, 0.4));
            canvas.text(fonts, 26 + CW, 6, &says, t.text, false);
            canvas
        });
        // beside the pointer, on the side where there is room
        let x = if at.x + 24 + w > screen.w { at.x - 24 - w } else { at.x + 24 };
        let y = if at.y + 24 + h > screen.h { at.y - 24 - h } else { at.y + 24 };
        render::picture(renderer, &pick.label.buffer, (x, y).into(), None, 1.0, out);
    }

    /// A pointer of the app's own can't grow, and picking has one of its own.
    pub fn pointer_now(&self) -> CursorImageStatus {
        match &self.cursor_status {
            _ if self.lens.picking.is_some() => CursorImageStatus::Named(CursorIcon::Crosshair),
            CursorImageStatus::Surface(_) if self.lens.grown > 1.0 => CursorImageStatus::default_named(),
            status => status.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn way(points: &[(f64, f64)]) -> VecDeque<(Duration, Point<f64, Logical>)> {
        points.iter().map(|p| (Duration::ZERO, (*p).into())).collect()
    }

    #[test]
    fn only_shaking_is_shaking() {
        let there_and_back: Vec<(f64, f64)> = (0..10).map(|i| (if i % 2 == 0 { 100.0 } else { 400.0 }, 200.0)).collect();
        assert!(shaken(&way(&there_and_back)));
        assert!(!shaken(&way(&[])) && !shaken(&way(&[(5.0, 5.0)])));
        assert!(!shaken(&way(&[(0.0, 0.0), (900.0, 300.0), (1800.0, 900.0)])), "one long way");
        assert!(!shaken(&way(&[(0.0, 0.0), (300.0, 0.0), (0.0, 0.0), (300.0, 0.0)])), "there and back once");
        assert!(!shaken(&way(&(0..200).map(|i| (100.0 + (i % 2) as f64 * 3.0, 0.0)).collect::<Vec<_>>())), "a hand that trembles");
    }

    #[test]
    fn the_pointer_stays() {
        let size = Size::from((1920, 1080));
        for (x, y) in [(0.0, 0.0), (960.0, 540.0), (1919.0, 1079.0), (300.0, 900.0)] {
            for zoom in [1.5, 2.0, 7.3] {
                let view = Lens { zoom, ..Default::default() }.view(size, (x, y).into()).unwrap();
                assert!((view.loc.x + x / zoom - x).abs() < 1e-6 && (view.loc.y + y / zoom - y).abs() < 1e-6);
                assert!(view.loc.x >= 0.0 && view.loc.x + view.size.w <= 1920.0 + 1e-6 && view.loc.y + view.size.h <= 1080.0 + 1e-6);
            }
        }
        assert_eq!(Lens::default().view(size, (5.0, 5.0).into()), None);
    }

    #[test]
    fn it_gets_there() {
        let mut now = 1.0;
        let mut steps = 0;
        while now != 4.0 {
            now = nearer(now, 4.0, Duration::from_millis(10), 1.0);
            steps += 1;
            assert!(now <= 4.0 && steps < 200, "{now} {steps}");
        }
    }

    #[test]
    fn colors_in_words() {
        let all = |c| [ColorAs::Hex, ColorAs::Plain, ColorAs::Rgb, ColorAs::Hsl].map(|how| written(c, how));
        assert_eq!(all(0xff9ec4), ["#ff9ec4", "ff9ec4", "rgb(255, 158, 196)", "hsl(336, 100%, 81%)"]);
        assert_eq!([0, 0xffffff, 0x00ff00, 0x0000ff, 0x808080].map(|c| written(c, ColorAs::Hsl)),
            ["hsl(0, 0%, 0%)", "hsl(0, 0%, 100%)", "hsl(120, 100%, 50%)", "hsl(240, 100%, 50%)", "hsl(0, 0%, 50%)"]);
    }
}
