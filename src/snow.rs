//! Snow falling in front of the wallpaper.

use std::time::Duration;

use smithay::{backend::renderer::element::memory::MemoryRenderBuffer, utils::{Logical, Point}};

use crate::{
    art::noise,
    canvas::{Canvas, Picture},
    config::Look,
    text::{CH, CW, Fonts},
    theme::mix,
};

const FLAKES: i32 = 80;

#[derive(Default)]
pub struct Snow {
    kinds: [Picture; 3],
    /// seconds of falling so far; it stands still while nobody can see it
    clock: f64,
    last: Option<Duration>,
}

impl Snow {
    /// Lets time pass, or not.
    pub fn go(&mut self, now: Duration, falling: bool) {
        if let Some(last) = self.last.filter(|_| falling) {
            // after a pause it goes on where it was
            self.clock += now.saturating_sub(last).as_secs_f64().min(0.1);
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
        for (kind, (ch, strength)) in self.kinds.iter_mut().zip([('·', 0.55), ('+', 0.6), ('*', 1.0)]) {
            kind.show((look.stamp, ch), || {
                let mut c = Canvas::new(CW, CH);
                c.text(fonts, 0, 0, &ch.to_string(), mix(t.background, t.text, strength), false);
                c
            });
        }
        (0..FLAKES).map(|i| {
            let kind = (i % 3) as usize;
            let roll = |seed| noise(i, 7, seed) as f64;
            let (speed, sway) = ([15.0, 26.0, 42.0][kind] * (0.8 + 0.4 * roll(3)), [4.0, 9.0, 16.0][kind]);
            let tall = (h + CH) as f64;
            let y = (roll(1) * tall + speed * self.clock).rem_euclid(tall) - CH as f64;
            let x = roll(2) * w as f64 + (self.clock * (0.4 + 0.5 * roll(4)) + roll(5) * 6.3).sin() * sway;
            (self.kinds[kind].buffer.clone(), (x as i32, y as i32).into())
        }).collect()
    }
}
