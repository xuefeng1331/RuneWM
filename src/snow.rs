//! Snow falling in front of the wallpaper.

use std::time::Duration;

use smithay::utils::{Logical, Point};
use smithay::backend::renderer::element::memory::MemoryRenderBuffer;

use crate::{
    art::{noise, ridge},
    canvas::{Canvas, Picture, Px},
    config::{Fall, Look},
    motion::Run,
    text::{CH, CW, Fonts, text_cols},
    theme::mix,
};

/// Snow that lies on a window.
#[derive(Default)]
pub struct Drift {
    picture: Picture,
    /// the line it lies on, and since when
    on: Option<(Px, Duration)>,
    /// how high it is, in eighths of a letter
    high: i32,
    /// where it fell off, and when
    off: Option<(Point<i32, Logical>, Run)>,
}

impl Drift {
    /// What lies on this line now, or is falling from it: a picture, where, and how much of it can still be seen.
    pub fn lie(&mut self, line: Px, look: &Look, fonts: &mut Fonts, now: Duration, seed: u32) -> Option<(MemoryRenderBuffer, Point<i32, Logical>, f32)> {
        let (old, since) = *self.on.get_or_insert((line, now));
        if (old.loc, old.size.w) != (line.loc, line.size.w) {
            if self.high > 0 && self.off.is_none() {
                self.off = Some((old.loc, Run::new(now, 700, look)));
            }
            (self.on, self.high) = (Some((line, now)), 0);
        }
        let rows = look.snow_depth.ceil() as i32;
        let up = |at: Point<i32, Logical>| Point::from((at.x, at.y - rows * CH));
        if let Some((at, run)) = self.off {
            let t = run.at(now);
            if t < 1.0 {
                return Some((self.picture.buffer.clone(), up(at) + Point::from((0, (t * t * 180.0) as i32)), 1.0 - t));
            }
            self.off = None;
        }
        // a few minutes until all of it is there; most of it comes early
        let part = (now.saturating_sub(self.on?.1).as_secs_f32() * look.snow_speed / 240.0).min(1.0).sqrt();
        self.high = (look.snow_depth * 8.0 * part) as i32;
        let cols = line.size.w / CW;
        if self.high == 0 || cols < 1 || since > now {
            return None;
        }
        let high = self.high;
        self.picture.show((look.stamp, high, cols, seed), || {
            let mut c = Canvas::new(cols * CW, rows * CH);
            for x in 0..cols {
                // round at the ends, and never flat
                let end = ((x.min(cols - 1 - x) + 1) as f32 / 4.0).min(1.0);
                let tall = (high as f32 * end * (0.3 + ridge(x, seed, &[(13.0, 0.5), (4.0, 0.25)]))).round() as i32;
                let ink = if look.snow_colors.is_empty() { look.theme.text } else { look.snow_colors.at(x as f32 / cols as f32) };
                for row in 0..rows {
                    let grain = noise(x, row, seed ^ 5);
                    // light on top, packed further down
                    let ch = match tall - row * 8 { ..=0 => break, 1 => '.', 2 => ',', 3 => ':', 4 => ';', 5 => '+', 6 => '*', 7 => '%', _ => ['#', '%', '&', '@'][(grain * 4.0) as usize % 4] };
                    c.text(fonts, x * CW, (rows - 1 - row) * CH, &ch.to_string(), mix(look.theme.background, ink, 0.55 + 0.45 * grain), false);
                }
            }
            c
        });
        Some((self.picture.buffer.clone(), up(line.loc), 1.0))
    }

    pub fn falls(&self) -> bool {
        self.off.is_some()
    }
}

#[derive(Default)]
pub struct Snow {
    kinds: Vec<Picture>,
    /// seconds of falling so far, and of the wallpaper's own movement; they stand still while nobody can see it
    clock: f64,
    paper: f64,
    last: Option<Duration>,
}

impl Snow {
    /// Lets time pass, or not.
    pub fn go(&mut self, now: Duration, falling: bool, look: &Look) {
        if let Some(last) = self.last.filter(|_| falling) {
            // after a pause it goes on where it was
            let gone = now.saturating_sub(last).as_secs_f64().min(0.1);
            self.clock += gone * look.snow_speed as f64;
            self.paper += gone * look.wallpaper_speed as f64;
        }
        self.last = falling.then_some(now);
    }

    /// Time for a wallpaper that moves, twelve steps a second.
    pub fn ticks(&self) -> u64 {
        (self.paper * 12.0) as u64
    }

    /// Every flake: its picture, and where it is.
    pub fn flakes(&mut self, look: &Look, (w, h): (i32, i32), fonts: &mut Fonts) -> Vec<(MemoryRenderBuffer, Point<i32, Logical>)> {
        let t = &look.theme;
        let letters: Vec<&str> = look.snow_letters.split_whitespace().collect();
        // from the small ones far away to the big ones up close
        let near = |kind: usize| if letters.len() < 2 { 1.0 } else { kind as f64 / (letters.len() - 1) as f64 };
        // one picture for each letter in each colour
        let colours = look.snow_colors.colours.len().max(1);
        self.kinds.resize_with(letters.len() * colours, Picture::default);
        let size = look.snow_size;
        for (i, kind) in self.kinds.iter_mut().enumerate() {
            let (text, at) = (letters[i % letters.len()], i / letters.len());
            kind.show((look.stamp, i), || {
                let own = if look.snow_colors.is_empty() { t.text } else { look.snow_colors.at(at as f32 / (colours - 1).max(1) as f32) };
                let mut c = Canvas::zoomed(text_cols(text).max(1) * CW, CH, crate::canvas::zoom() * size);
                c.text(fonts, 0, 0, text, mix(t.background, own, 0.5 + 0.5 * near(i % letters.len()) as f32), false);
                c
            });
        }
        if letters.is_empty() {
            return Vec::new();
        }
        (0..look.snow_amount).map(|i| {
            let kind = i as usize % letters.len();
            let roll = |seed| noise(i, 7, seed) as f64;
            let (speed, sway) = ((15.0 + 27.0 * near(kind)) * (0.8 + 0.4 * roll(3)), 4.0 + 12.0 * near(kind));
            // they come in from outside of the screen, and leave all of it
            let (own_w, own_h) = (text_cols(letters[kind]).max(1) as f64 * CW as f64 * size as f64, CH as f64 * size as f64);
            let (wide, tall) = (w as f64 + own_w, h as f64 + own_h);
            let way = if look.snow_way == Fall::Up { -1.0 } else { 1.0 };
            let y = (roll(1) * tall + way * speed * self.clock).rem_euclid(tall) - own_h;
            // the wind takes the small ones further away less far
            let blown = look.snow_wind as f64 * (0.5 + 0.5 * near(kind)) * self.clock;
            let x = (roll(2) * wide + blown).rem_euclid(wide) - own_w + (self.clock * (0.4 + 0.5 * roll(4)) + roll(5) * 6.3).sin() * sway;
            (self.kinds[kind + letters.len() * (roll(6) * colours as f64) as usize].buffer.clone(), (x as i32, y as i32).into())
        }).collect()
    }
}
