//! The quick display: how loud or bright it is, for a moment, after a key that changes it.

use std::time::Duration;

use smithay::reexports::calloop::timer::{TimeoutAction, Timer};

use crate::{
    bar::{BarPart, beside_bar},
    canvas::{Picture, Px, px},
    config::{Config, Quick, QuickAt, QuickShow, QuickStyle},
    frame,
    motion::{Run, lerp},
    state::Rune,
    text::{CH, CW, Fonts, char_cols, fit, text_cols},
    theme::mix,
    ui::Ui,
};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Level {
    Volume,
    Mic,
    Brightness,
    Language,
    Caps,
    Workspace,
}

impl Level {
    const ALL: [(Self, &str); 6] = [
        (Self::Volume, "volume"), (Self::Mic, "mic"), (Self::Brightness, "brightness"), (Self::Language, "language"), (Self::Caps, "caps"), (Self::Workspace, "workspace"),
    ];

    pub fn named(name: &str) -> Option<Self> {
        Self::ALL.iter().find(|(_, n)| *n == name).map(|(level, _)| *level)
    }

    fn name(self) -> &'static str {
        Self::ALL.iter().find(|(level, _)| *level == self).map_or("", |(_, name)| name)
    }
}

/// What there is to show right now: a sign, how much of all, and words.
#[derive(Clone, PartialEq, Debug)]
struct Says {
    icon: char,
    /// how much, and the most there can be
    level: Option<(i32, i32)>,
    words: String,
    /// it is switched off
    off: bool,
}

pub struct Gauge {
    what: Level,
    until: Duration,
    pub came: Run,
    pub going: Option<Run>,
    /// the level moves from here to where it is now
    from: f32,
    to: f32,
    slide: Option<Run>,
    pub picture: Picture,
    pub rect: Px,
    pub words: String,
}

impl Ui {
    fn says(&self, what: Level, config: &Config, ws: usize) -> Says {
        let s = &self.stats;
        let plain = |icon, words: String| Says { icon, level: None, words, off: false };
        match what {
            Level::Volume => match s.volume() {
                Some((now, muted)) => {
                    let icon = match now { _ if muted => '\u{f075f}', 0..34 => '\u{f057f}', 34..67 => '\u{f0580}', _ => '\u{f057e}' };
                    Says { icon, level: Some((now as i32, config.volume_most)), words: if muted { "muted".into() } else { format!("{now}%") }, off: muted }
                }
                None => plain('\u{f0581}', "no speakers".into()),
            },
            Level::Mic => match s.mic() {
                Some((now, muted)) => {
                    Says { icon: if muted { '\u{f036d}' } else { '\u{f036c}' }, level: Some((now as i32, 100)), words: if muted { "muted".into() } else { format!("{now}%") }, off: muted }
                }
                None => plain('\u{f036d}', "no microphone".into()),
            },
            Level::Brightness => {
                let now = s.light.unwrap_or(config.screen.brightness);
                Says { icon: '\u{f00df}', level: Some((now, 100)), words: format!("{now}%"), off: false }
            }
            Level::Language => plain('\u{f030c}', self.language.clone()),
            Level::Caps => plain('\u{f0632}', format!("Caps Lock {}", if self.caps { "on" } else { "off" })),
            Level::Workspace => plain('\u{f1294}', format!("Workspace {}", config.look.workspace_name(ws))),
        }
    }

    /// Whether the bar shows it already, and can be seen.
    fn in_the_bar(&self, what: Level) -> bool {
        let there = |part| self.place_of(part, (0, 0)).is_some();
        match what {
            Level::Volume => there(BarPart::Volume),
            Level::Mic => there(BarPart::Mic),
            Level::Brightness => there(BarPart::Brightness),
            Level::Language => there(BarPart::Language),
            Level::Workspace => there(BarPart::Workspace(0)),
            Level::Caps => false,
        }
    }

    /// Paints it, if there is one. Returns whether something still moves.
    pub fn draw_quick(&mut self, config: &Config, screen: (i32, i32), ws: usize, fonts: &mut Fonts, now: Duration) -> bool {
        let Some(mut gauge) = self.gauge.take() else { return false };
        let look = &config.look;
        if now >= gauge.until && gauge.going.is_none() {
            gauge.going = Some(Run::new(now, look.menu_time as u32 * 2 / 3, look));
        }
        if gauge.going.is_some_and(|run| run.over(now)) {
            return false;
        }
        let (says, set) = (self.says(gauge.what, config, ws), &config.quick);
        let share = says.level.map_or(0.0, |(n, most)| (n as f32 / most.max(1) as f32).clamp(0.0, 1.0));
        if (share - gauge.to).abs() > 0.001 {
            gauge.from = gauge.slide.map_or(gauge.to, |run| lerp(gauge.from as f64, gauge.to as f64, run.at(now)) as f32);
            (gauge.to, gauge.slide) = (share, Some(Run::new(now, 140, look)));
        }
        let shown = match gauge.slide {
            Some(run) if !run.over(now) => lerp(gauge.from as f64, gauge.to as f64, run.at(now)) as f32,
            _ => gauge.to,
        };
        let moving = gauge.slide.is_some_and(|run| !run.over(now)) || gauge.going.is_some() || !gauge.came.over(now);
        let upright = matches!(set.at, QuickAt::Left | QuickAt::Right) && says.level.is_some() && set.style != QuickStyle::Number;
        let inside = size(set, &says, upright);
        let rim = frame::rim(look);
        let whole = (inside.0 + 2 * rim.0, inside.1 + 2 * rim.1);
        gauge.rect = place(set.at, whole, crate::dock::beside(config, beside_bar(look, screen), false));
        gauge.words.clone_from(&says.words);
        // so many steps are more than anybody can see
        let step = (shown * 240.0).round() as i32;
        gauge.picture.show((look.stamp, step, whole, set.style as u8, &set.letters, says.icon, &says.words, says.off), || {
            let t = &look.theme;
            let mut c = frame::sheet(look, inside.0, inside.1);
            let (ink, sign) = if says.off { (t.dim, t.dim) } else { (t.text, t.accent) };
            let hue = |along: f32| if says.off { t.dim } else if set.colors.is_empty() { mix(t.accent, t.accent2, along) } else { set.colors.at(along) };
            let empty = mix(t.surface, t.line, 0.8);
            let shown = step as f32 / 240.0;
            let middle = (inside.0 / 2, inside.1 / 2);
            // the letters of the level, one after the other from its beginning
            let letters: Vec<char> = match set.style {
                QuickStyle::Runes => look.magic().into_iter().filter(|c| char_cols(*c) == 1).collect(),
                _ => Vec::new(),
            };
            let pair: Vec<char> = set.letters.chars().collect();
            let lit = (shown * set.length as f32).round() as i32;
            let letter = |i: i32| match set.style {
                QuickStyle::Runes if !letters.is_empty() => letters[i as usize * 7 % letters.len()],
                _ => pair[usize::from(i >= lit).min(pair.len() - 1)],
            };
            if upright {
                c.icon(fonts, says.icon, (middle.0, PAD + 10), 24, sign);
                let (top, tall) = (PAD + 28, set.length * CH / 2);
                if set.style == QuickStyle::Line {
                    let full = (tall as f32 * shown).round() as i32;
                    c.round(px(middle.0 - 4, top, 8, tall), 4, empty);
                    c.round_of(px(middle.0 - 4, top + tall - full, 8, full), 4, |_, y| hue(1.0 - (y - top) as f32 / tall as f32));
                } else {
                    // half as many, because letters are twice as high as wide
                    let many = set.length / 2;
                    let lit = (shown * many as f32).round() as i32;
                    for i in 0..many {
                        let ch = if i < lit { letter(0.max(i.min(lit - 1))) } else { letter(set.length - 1) };
                        let text = ch.to_string().repeat(2);
                        c.text(fonts, middle.0 - CW, top + tall - (i + 1) * CH, &text, if i < lit { hue(i as f32 / many as f32) } else { empty }, i < lit);
                    }
                }
                if set.words {
                    c.text(fonts, middle.0 - text_cols(&says.words) * CW / 2, inside.1 - PAD - CH + 4, &says.words, ink, true);
                }
            } else if says.level.is_none() || set.style == QuickStyle::Number {
                let big = if says.level.is_some() { (2 * CW, 2 * CH) } else { (CW, CH) };
                let wide = text_cols(&says.words) * big.0;
                let left = (inside.0 - wide - 2 * big.0 - CW) / 2;
                c.icon(fonts, says.icon, (left + big.0, middle.1), big.1 * 6 / 5, sign);
                c.letters(fonts, (left + 2 * big.0 + CW, middle.1 - big.1 / 2), &says.words, ink, true, big);
            } else {
                c.icon(fonts, says.icon, (PAD + 12, middle.1), 24, sign);
                let (left, wide) = (PAD + 36, set.length * CW);
                if set.style == QuickStyle::Line {
                    let full = (wide as f32 * shown).round() as i32;
                    c.round(px(left, middle.1 - 4, wide, 8), 4, empty);
                    c.round_of(px(left, middle.1 - 4, full, 8), 4, |x, _| hue((x - left) as f32 / wide as f32));
                } else {
                    for i in 0..set.length {
                        c.text(fonts, left + i * CW, middle.1 - CH / 2, &letter(i).to_string(), if i < lit { hue(i as f32 / set.length as f32) } else { empty }, i < lit);
                    }
                }
                if set.words {
                    c.text(fonts, inside.0 - PAD - text_cols(&says.words) * CW, middle.1 - CH / 2, &says.words, ink, true);
                }
            }
            frame::framed(c, "", None, look, fonts)
        });
        self.gauge = Some(gauge);
        moving
    }
}

const PAD: i32 = 14;

/// Without the frame; whole letters, as some frames are made of them.
fn size(set: &Quick, says: &Says, upright: bool) -> (i32, i32) {
    let whole = |n: i32, one: i32| (n + one - 1) / one * one;
    if upright {
        // room for `muted`, whatever it says now, so nothing jumps
        (whole(5 * CW + 2 * PAD, CW), whole(2 * PAD + 28 + set.length * CH / 2 + if set.words { CH + 4 } else { 0 }, CH))
    } else if says.level.is_none() {
        (whole((text_cols(&fit(&says.words, 40)) + 3) * CW + 2 * PAD, CW), 2 * CH)
    } else if set.style == QuickStyle::Number {
        ((5 * 2 + 6) * CW + 2 * CW, 3 * CH)
    } else {
        (whole(PAD + 36 + (set.length + if set.words { 6 } else { 0 }) * CW + PAD, CW), 2 * CH)
    }
}

/// Where it is: in the middle of its side, some way off the edge.
fn place(at: QuickAt, (w, h): (i32, i32), room: Px) -> Px {
    let far = (room.size.h / 14).clamp(8, 80);
    let (x, y) = (room.loc.x + (room.size.w - w) / 2, room.loc.y + (room.size.h - h) / 2);
    let (x, y) = match at {
        QuickAt::Middle => (x, y),
        QuickAt::Top => (x, room.loc.y + far),
        QuickAt::Bottom => (x, room.loc.y + room.size.h - h - far),
        QuickAt::Left => (room.loc.x + far, y),
        QuickAt::Right => (room.loc.x + room.size.w - w - far, y),
    };
    px(x, y, w, h)
}

/// The side it comes from.
pub fn edge(at: QuickAt, screen: (i32, i32)) -> Px {
    match at {
        QuickAt::Top => px(0, -2, screen.0, 1),
        QuickAt::Left => px(-2, 0, 1, screen.1),
        QuickAt::Right => px(screen.0 + 1, 0, 1, screen.1),
        _ => px(0, screen.1 + 1, screen.0, 1),
    }
}

impl Rune {
    /// Something was changed with a key: shows how it is now.
    pub fn quick(&mut self, what: Level) {
        let set = &self.config.quick;
        if set.show == QuickShow::Off || self.lock.on || !set.of.split_whitespace().any(|w| w == what.name()) {
            return;
        }
        let covered = self.wm.has_fullscreen() || !self.bar_there();
        if set.show == QuickShow::Auto && !covered && self.ui.in_the_bar(what) {
            return;
        }
        let (now, look) = (self.time(), &self.config.look);
        let time = Duration::from_secs_f32(set.time);
        match &mut self.ui.gauge {
            Some(gauge) if gauge.going.is_none() => {
                if gauge.what != what {
                    (gauge.what, gauge.slide, gauge.from) = (what, None, 0.0);
                    // another thing starts where it is, not where the last one was
                    gauge.to = -1.0;
                }
                gauge.until = now + time;
            }
            other => *other = Some(Gauge {
                what, until: now + time, came: Run::new(now, look.menu_time as u32, look), going: None, from: 0.0, to: 0.0, slide: None,
                picture: Picture::default(), rect: px(0, 0, 0, 0), words: String::new(),
            }),
        }
        let _ = self.handle.insert_source(Timer::from_duration(time), |_, _, state| {
            state.queue_redraw();
            TimeoutAction::Drop
        });
        self.queue_redraw();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_always_fits() {
        let says = Says { icon: 'x', level: Some((50, 100)), words: "50%".into(), off: false };
        let mut set = Quick::default();
        for length in [6, 20, 60] {
            set.length = length;
            for upright in [false, true] {
                let (w, h) = size(&set, &says, upright);
                assert_eq!((w % CW, h % CH), (0, 0));
                if !upright {
                    assert!(w >= PAD + 36 + length * CW + 5 * CW + PAD);
                }
            }
        }
        let room = px(0, 30, 1920, 1050);
        assert_eq!(place(QuickAt::Top, (200, 40), room), px(860, 105, 200, 40));
        assert_eq!(place(QuickAt::Right, (200, 40), room), px(1645, 535, 200, 40));
        assert!(Level::ALL.iter().all(|(level, name)| Level::named(name) == Some(*level) && level.name() == *name));
    }
}
