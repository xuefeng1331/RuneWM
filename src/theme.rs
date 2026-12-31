//! Colours. Everything the WM draws takes its colours from one theme.

use std::path::PathBuf;

use crate::{config::Config, text::Rgb};

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Theme {
    /// behind everything, and what an app leaves empty
    pub background: Rgb,
    /// the bar, menus and cards
    pub surface: Rgb,
    /// something marked or under the mouse
    pub raised: Rgb,
    /// frames without the keyboard, and separators
    pub line: Rgb,
    pub text: Rgb,
    pub dim: Rgb,
    /// the current thing; frames run from the first to the second
    pub accent: Rgb,
    pub accent2: Rgb,
    pub alert: Rgb,
}

const fn theme(c: [Rgb; 9]) -> Theme {
    let [background, surface, raised, line, text, dim, accent, accent2, alert] = c;
    Theme { background, surface, raised, line, text, dim, accent, accent2, alert }
}

pub const THEMES: &[(&str, Theme)] = &[
    ("yuki", theme([0x0b0e14, 0x131a27, 0x22304a, 0x34435e, 0xd6e0ee, 0x75849f, 0x9fd8ff, 0x5f9bff, 0xff9a76])),
    ("mocha", theme([0x181825, 0x1e1e2e, 0x35374c, 0x45475a, 0xcdd6f4, 0x83889f, 0x89dceb, 0xcba6f7, 0xf38ba8])),
    ("nord", theme([0x272c36, 0x2e3440, 0x434c5e, 0x4c566a, 0xeceff4, 0x939eb2, 0x88c0d0, 0x5e81ac, 0xd57780])),
    ("tokyo", theme([0x16161e, 0x1a1b26, 0x2c324a, 0x3b4261, 0xc0caf5, 0x7a83aa, 0x7aa2f7, 0x7dcfff, 0xf7768e])),
    ("gruvbox", theme([0x1d2021, 0x282828, 0x453f3b, 0x504945, 0xebdbb2, 0x9d8e7f, 0xfabd2f, 0xfe8019, 0xfb4934])),
    ("rose", theme([0x191724, 0x1f1d2e, 0x332f4b, 0x403d52, 0xe0def4, 0x8984a3, 0xebbcba, 0xc4a7e7, 0xeb6f92])),
    ("sakura", theme([0x1a1016, 0x24161f, 0x422636, 0x5a3a4c, 0xffe3ee, 0xa98596, 0xff9ec4, 0xffc7a8, 0xff6b6b])),
    ("phosphor", theme([0x040a06, 0x08140c, 0x12301d, 0x1d4a2c, 0xc8f7d0, 0x55946a, 0x35ff7a, 0x0fb84f, 0xff6a5e])),
    ("amber", theme([0x0d0905, 0x171008, 0x35240f, 0x5a3f1c, 0xffd9a0, 0xa07a48, 0xffb000, 0xff7a18, 0xff5436])),
    ("paper", theme([0xf4efe6, 0xebe4d7, 0xd8cdb9, 0xc3b69e, 0x2f2a24, 0x6d6456, 0xb5482f, 0xd98a3d, 0xb3261e])),
];

pub fn named(name: &str) -> Option<Theme> {
    // what it was called before 1.3
    let name = if name == "matrix" { "phosphor" } else { name };
    THEMES.iter().find(|(n, _)| *n == name).map(|(_, t)| *t)
}

/// How the user turns the colours of any theme.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Tuning {
    /// degrees on the colour wheel
    pub hue: i32,
    /// percent
    pub strength: i32,
    /// percent more or less than there is between the background and the text
    pub contrast: i32,
}

impl Theme {
    /// Warnings stay red whatever the hue is. `towards` is a hue the accent is to have first.
    pub fn tuned(self, how: Tuning, towards: Option<f32>) -> Self {
        if how == (Tuning { hue: 0, strength: 100, contrast: 0 }) && towards.is_none() {
            return self;
        }
        let turn = how.hue as f32 + towards.map_or(0.0, |to| to - to_oklch(self.accent).2);
        let middle = (to_oklch(self.background).0 + to_oklch(self.text).0) / 2.0;
        let one = |c: Rgb, turn: f32| {
            let (light, strength, hue) = to_oklch(c);
            let light = middle + (light - middle) * (1.0 + how.contrast as f32 / 100.0);
            from_oklch(light.clamp(0.0, 1.0), strength * how.strength as f32 / 100.0, hue + turn)
        };
        let of = |c| one(c, turn);
        Self {
            background: of(self.background), surface: of(self.surface), raised: of(self.raised), line: of(self.line), text: of(self.text),
            dim: of(self.dim), accent: of(self.accent), accent2: of(self.accent2), alert: one(self.alert, 0.0),
        }
    }

    /// Goes from one theme to another, but for the colours the user has chosen instead.
    pub fn follow(&mut self, old: &Self, new: &Self) {
        for (own, old, new) in [
            (&mut self.background, old.background, new.background), (&mut self.surface, old.surface, new.surface), (&mut self.raised, old.raised, new.raised),
            (&mut self.line, old.line, new.line), (&mut self.text, old.text, new.text), (&mut self.dim, old.dim, new.dim),
            (&mut self.accent, old.accent, new.accent), (&mut self.accent2, old.accent2, new.accent2), (&mut self.alert, old.alert, new.alert),
        ] {
            if *own == old {
                *own = new;
            }
        }
    }
}

/// Where the user's own ones are, a file for each.
pub fn folder() -> PathBuf {
    Config::dir().join("themes")
}

/// The names of all there are, ours first.
pub fn all() -> Vec<String> {
    let mut own: Vec<String> = std::fs::read_dir(folder()).into_iter().flatten().flatten()
        .filter(|e| e.path().is_file()).filter_map(|e| e.file_name().into_string().ok())
        .filter(|n| !n.starts_with('.') && !n.ends_with('~') && named(n).is_none()).collect();
    own.sort();
    THEMES.iter().map(|(n, _)| n.to_string()).chain(own).collect()
}

/// One of ours, or from a file. Colours a file doesn't have are those of the first theme.
pub fn load(name: &str) -> Result<Theme, String> {
    if let Some(theme) = named(name) {
        return Ok(theme);
    }
    let unknown = || format!("there is no theme {name:?}, only {}", all().join(", "));
    if name.is_empty() || name.contains('/') || name.starts_with('.') {
        return Err(unknown());
    }
    read(&crate::source::load(&folder().join(name)).map_err(|_| unknown())?).map_err(|why| format!("theme {name}: {why}"))
}

fn read(text: &str) -> Result<Theme, String> {
    let mut t = THEMES[0].1;
    for line in text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')) {
        let (key, value) = line.split_once('=').map(|(k, v)| (k.trim(), v.trim())).ok_or(format!("no '=' in {line:?}"))?;
        *match key {
            "background" => &mut t.background,
            "surface" => &mut t.surface,
            "raised" => &mut t.raised,
            "line" => &mut t.line,
            "text" => &mut t.text,
            "dim" => &mut t.dim,
            "accent" => &mut t.accent,
            "accent2" => &mut t.accent2,
            "alert" => &mut t.alert,
            _ => return Err(format!("there is no color called {key:?}")),
        } = parse(value).ok_or(format!("{key} needs a color such as #9fd8ff, got {value:?}"))?;
    }
    Ok(t)
}

/// Hue 0 to 360, saturation and lightness 0 to 100.
pub fn from_hsl((h, s, l): (f32, f32, f32)) -> Rgb {
    let (s, l) = (s.clamp(0.0, 100.0) / 100.0, l.clamp(0.0, 100.0) / 100.0);
    let part = |n: f32| {
        let k = (n + h.rem_euclid(360.0) / 30.0) % 12.0;
        ((l - s * l.min(1.0 - l) * (k - 3.0).min(9.0 - k).clamp(-1.0, 1.0)) * 255.0).round() as u32
    };
    part(0.0) << 16 | part(8.0) << 8 | part(4.0)
}

/// Lightness and strength from 0 to 1, hue 0 to 360. Colours that are as light here look as light, whatever their hue.
pub fn from_oklch(light: f32, strength: f32, hue: f32) -> Rgb {
    let (a, b) = (strength * hue.to_radians().cos(), strength * hue.to_radians().sin());
    let [l, m, s] = [(0.396_337_78, 0.215_803_76), (-0.105_561_346, -0.063_854_17), (-0.089_484_18, -1.291_485_5)].map(|(x, y)| (light + x * a + y * b).powi(3));
    let part = |x: f32, y: f32, z: f32| {
        let c = (x * l + y * m + z * s).clamp(0.0, 1.0);
        ((if c <= 0.003_130_8 { 12.92 * c } else { 1.055 * c.powf(1.0 / 2.4) - 0.055 }) * 255.0).round() as u32
    };
    part(4.076_741_7, -3.307_711_6, 0.230_969_94) << 16 | part(-1.268_438, 2.609_757_4, -0.341_319_4) << 8 | part(-0.004_196_086_3, -0.703_418_6, 1.707_614_7)
}

/// The other way round.
pub fn to_oklch(c: Rgb) -> (f32, f32, f32) {
    let [r, g, b] = [16, 8, 0].map(|shift| {
        let c = ((c >> shift) & 255) as f32 / 255.0;
        if c <= 0.040_45 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
    });
    let l = (0.412_221_46 * r + 0.536_332_55 * g + 0.051_445_995 * b).cbrt();
    let m = (0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b).cbrt();
    let s = (0.088_302_46 * r + 0.281_718_85 * g + 0.629_978_7 * b).cbrt();
    let light = 0.210_454_26 * l + 0.793_617_8 * m - 0.004_072_047 * s;
    let (a, b) = (1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s, 0.025_904_037 * l + 0.782_771_77 * m - 0.808_675_77 * s);
    (light, a.hypot(b), b.atan2(a).to_degrees().rem_euclid(360.0))
}

pub fn to_hsl(c: Rgb) -> (f32, f32, f32) {
    let [r, g, b] = [16, 8, 0].map(|shift| ((c >> shift) & 255) as f32 / 255.0);
    let (most, least) = (r.max(g).max(b), r.min(g).min(b));
    let (far, l) = (most - least, (most + least) / 2.0);
    if far == 0.0 {
        return (0.0, 0.0, l * 100.0);
    }
    let h = if most == r { (g - b) / far } else if most == g { 2.0 + (b - r) / far } else { 4.0 + (r - g) / far };
    ((h * 60.0).rem_euclid(360.0), far / (1.0 - (2.0 * l - 1.0).abs()) * 100.0, l * 100.0)
}

pub fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    let part = |shift: u32| {
        let (a, b) = (((a >> shift) & 255) as f32, ((b >> shift) & 255) as f32);
        ((a + (b - a) * t.clamp(0.0, 1.0)).round() as u32) << shift
    };
    part(16) | part(8) | part(0)
}

/// How bright a colour looks, 0 to 1.
pub fn light(c: Rgb) -> f32 {
    (0.3 * ((c >> 16) & 255) as f32 + 0.59 * ((c >> 8) & 255) as f32 + 0.11 * (c & 255) as f32) / 255.0
}

/// Text that can be read on `back`.
pub fn ink(back: Rgb) -> Rgb {
    if light(back) > 0.5 { mix(back, 0x000000, 0.86) } else { 0xffffff }
}

/// `#rrggbb`, with or without the `#`.
pub fn parse(text: &str) -> Option<Rgb> {
    let hex = text.trim().trim_start_matches('#');
    (hex.len() == 6 && hex.bytes().all(|b| b.is_ascii_hexdigit())).then(|| u32::from_str_radix(hex, 16).ok()).flatten()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tuned_themes() {
        let near = |a: Rgb, b: Rgb| [16, 8, 0].iter().all(|s| ((a >> s) & 255).abs_diff((b >> s) & 255) <= 2);
        let how = |hue, strength, contrast| Tuning { hue, strength, contrast };
        for (name, t) in THEMES {
            assert_eq!(t.tuned(how(0, 100, 0), None), *t);
            // there and back is the same, and all the way around, too
            for c in [t.background, t.surface, t.text, t.accent, t.alert] {
                let (l, s, h) = to_oklch(c);
                assert!(near(from_oklch(l, s, h), c), "{name}: {c:06x}");
            }
            assert!(near(t.tuned(how(360, 100, 0), None).accent, t.accent), "{name}");
            let grey = t.tuned(how(0, 0, 0), None);
            assert!(near(grey.accent, (grey.accent & 255) * 0x010101), "{name}: {:06x}", grey.accent);
            assert_eq!(t.tuned(how(180, 100, 0), None).alert & 0xff0000, t.alert & 0xff0000);
            let far = |t: &Theme| (light(t.text) - light(t.background)).abs();
            assert!(far(&t.tuned(how(0, 100, -30), None)) < far(t) && far(&t.tuned(how(0, 100, 30), None)) >= far(t), "{name}");
            // the accent takes the hue it is told to
            let red = to_oklch(t.tuned(how(0, 100, 0), Some(30.0)).accent).2;
            assert!((red - 30.0).abs() < 25.0, "{name}: {red}");
        }
        let (old, new) = (THEMES[0].1, THEMES[1].1);
        let mut own = Theme { accent: 0x123456, ..old };
        own.follow(&old, &new);
        assert_eq!(own, Theme { accent: 0x123456, ..new });
    }

    #[test]
    fn colours_as_light_as_each_other() {
        assert_eq!((from_oklch(1.0, 0.0, 0.0), from_oklch(0.0, 0.0, 0.0)), (0xffffff, 0x000000));
        // the red of a screen
        let red = from_oklch(0.627_955, 0.257_683, 29.234);
        assert!([16, 8, 0].iter().all(|n| ((red >> n) & 255).abs_diff((0xff0000 >> n) & 255) < 3), "{red:06x}");
    }

    #[test]
    fn colours() {
        assert_eq!(parse("#9fd8ff"), Some(0x9fd8ff));
        assert_eq!(parse("9FD8FF"), Some(0x9fd8ff));
        for bad in ["", "#fff", "#gggggg", "#1234567", "+12345", "雪風"] {
            assert_eq!(parse(bad), None, "{bad}");
        }
        assert_eq!(mix(0x000000, 0xff8040, 0.5), 0x804020);
        assert_eq!(mix(0x102030, 0xffffff, 7.0), 0xffffff);
        for c in [0x000000, 0xffffff, 0x9fd8ff, 0xff0000, 0x00ff00, 0x0000ff, 0x808080, 0x123456] {
            assert_eq!(from_hsl(to_hsl(c)), c, "{c:06x}");
        }
    }

    #[test]
    fn from_a_file() {
        let t = read("# mine\naccent = #010203\n\ntext=ffffff\n").unwrap();
        assert_eq!((t.accent, t.text, t.alert), (0x010203, 0xffffff, THEMES[0].1.alert));
        for bad in ["accent", "accent = red", "pink = #ff00ff"] {
            assert!(read(bad).is_err(), "{bad}");
        }
        for bad in ["", "../config", ".hidden", "nobody has this one"] {
            assert!(load(bad).is_err(), "{bad}");
        }
    }

    /// Nothing may end up as text nobody can read.
    #[test]
    fn every_theme_is_readable() {
        for (name, t) in THEMES {
            for (what, front, back) in [
                ("text", t.text, t.surface), ("text on raised", t.text, t.raised), ("text on background", t.text, t.background),
                ("dim", t.dim, t.surface), ("accent", t.accent, t.surface), ("on accent", ink(t.accent), t.accent), ("on alert", ink(t.alert), t.alert),
            ] {
                let far = (light(front) - light(back)).abs();
                assert!(far > if what == "dim" { 0.22 } else { 0.33 }, "{name}: {what} is hard to read ({far:.2})");
            }
        }
    }
}
