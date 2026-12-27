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
    ("yuki", theme([0x0b0e14, 0x131a27, 0x22304a, 0x34435e, 0xd6e0ee, 0x6f7f9b, 0x9fd8ff, 0x5f9bff, 0xff9a76])),
    ("mocha", theme([0x181825, 0x1e1e2e, 0x35374c, 0x45475a, 0xcdd6f4, 0x7f849c, 0x89dceb, 0xcba6f7, 0xf38ba8])),
    ("nord", theme([0x272c36, 0x2e3440, 0x434c5e, 0x4c566a, 0xeceff4, 0x8a96ab, 0x88c0d0, 0x5e81ac, 0xd57780])),
    ("tokyo", theme([0x16161e, 0x1a1b26, 0x2c324a, 0x3b4261, 0xc0caf5, 0x6b75a0, 0x7aa2f7, 0x7dcfff, 0xf7768e])),
    ("gruvbox", theme([0x1d2021, 0x282828, 0x453f3b, 0x504945, 0xebdbb2, 0x9a8b7b, 0xfabd2f, 0xfe8019, 0xfb4934])),
    ("rose", theme([0x191724, 0x1f1d2e, 0x332f4b, 0x403d52, 0xe0def4, 0x7d789a, 0xebbcba, 0xc4a7e7, 0xeb6f92])),
    ("sakura", theme([0x1a1016, 0x24161f, 0x422636, 0x5a3a4c, 0xffe3ee, 0xa98596, 0xff9ec4, 0xffc7a8, 0xff6b6b])),
    ("matrix", theme([0x040a06, 0x08140c, 0x12301d, 0x1d4a2c, 0xc8f7d0, 0x55946a, 0x35ff7a, 0x0fb84f, 0xff6a5e])),
    ("amber", theme([0x0d0905, 0x171008, 0x35240f, 0x5a3f1c, 0xffd9a0, 0xa07a48, 0xffb000, 0xff7a18, 0xff5436])),
    ("paper", theme([0xf4efe6, 0xebe4d7, 0xd8cdb9, 0xc3b69e, 0x2f2a24, 0x857a69, 0xb5482f, 0xd98a3d, 0xb3261e])),
];

pub fn named(name: &str) -> Option<Theme> {
    THEMES.iter().find(|(n, _)| *n == name).map(|(_, t)| *t)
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
    read(&std::fs::read_to_string(folder().join(name)).map_err(|_| unknown())?).map_err(|why| format!("theme {name}: {why}"))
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
            _ => return Err(format!("there is no colour called {key:?}")),
        } = parse(value).ok_or(format!("{key} needs a colour such as #9fd8ff, got {value:?}"))?;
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
