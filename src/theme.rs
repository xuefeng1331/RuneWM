//! Colours. Everything the WM draws takes its colours from one theme.

use crate::text::Rgb;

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
