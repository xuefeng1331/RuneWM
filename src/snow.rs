//! Snow falling in front of the wallpaper.

use std::time::Duration;

use smithay::{backend::renderer::element::memory::MemoryRenderBuffer, utils::{Logical, Point}};

use crate::{
    art::noise,
    canvas::{Canvas, Picture},
    config::Look,
    text::{CH, CW, Fonts, text_cols},
    theme::mix,
};

#[derive(Default)]
pub struct Snow {
    kinds: Vec<Picture>,
    /// seconds of falling so far; it stands still while nobody can see it
    clock: f64,
    last: Option<Duration>,
}

impl Snow {
    /// Lets time pass, or not.
    pub fn go(&mut self, now: Duration, falling: bool, speed: f32) {
        if let Some(last) = self.last.filter(|_| falling) {
            // after a pause it goes on where it was
            self.clock += now.saturating_sub(last).as_secs_f64().min(0.1) * speed as f64;
        }
        self.last = falling.then_some(now);
    }

    /// Time for the raining wallpaper, twelve steps a second.
    pub fn ticks(&self) -> u64 {
        (self.clock * 12.0) as u64
    }

    /// Every flake: its picture, and where it is.
    pub fn flakes(&mut self, look: &Look, (w, h): (i32, i32), fonts: &mut Fonts) -> Vec<(MemoryRenderBuffer, Point<i32, Logical>)> {
        let t = &look.theme;
        let letters: Vec<&str> = look.snow_letters.split_whitespace().collect();
        self.kinds.resize_with(letters.len(), Picture::default);
        // from the small ones far away to the big ones up close
        let near = |kind: usize| if letters.len() < 2 { 1.0 } else { kind as f64 / (letters.len() - 1) as f64 };
        for (i, (kind, text)) in self.kinds.iter_mut().zip(&letters).enumerate() {
            kind.show((look.stamp, i), || {
                let mut c = Canvas::new(text_cols(text).max(1) * CW, CH);
                c.text(fonts, 0, 0, text, mix(t.background, t.text, 0.5 + 0.5 * near(i) as f32), false);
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
            let tall = (h + CH) as f64;
            let y = (roll(1) * tall + speed * self.clock).rem_euclid(tall) - CH as f64;
            let x = roll(2) * w as f64 + (self.clock * (0.4 + 0.5 * roll(4)) + roll(5) * 6.3).sin() * sway;
            (self.kinds[kind].buffer.clone(), (x as i32, y as i32).into())
        }).collect()
    }
}
