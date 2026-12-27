//! Whole looks: everything about how the desktop is dressed, in one file. They can be put on, taken off again, saved and given to friends.

use std::path::PathBuf;

use crate::{
    art,
    bar::{bar_strip, dress, free_of_bar, on_side},
    canvas::{Canvas, px},
    config::{BarStyle, Buttons, Config, Look, template, with, with_all},
    frame,
    settings::{PAGES, Setting, What},
    source,
    text::Fonts,
    theme::{self, ink, mix},
};

macro_rules! ours {
    ($($name:literal),*) => { &[$(($name, include_str!(concat!("../data/looks/", $name)))),*] };
}

pub const OURS: &[(&str, &str)] = ours!("yuki", "winter", "sakura", "futhark", "northern lights", "deep sea", "neon rain", "phosphor", "amber", "paper", "control room", "nothing");

/// The word for the look before this one.
pub const BACK: &str = "back";

/// Which groups of the settings a look is made of; all of a page where none is named.
/// Nothing in them starts a program, so the look of somebody else is safe to put on.
const GROUPS: &[(&str, &[&str])] = &[
    ("Theme", &["Theme", "Colors"]),
    ("Wallpaper", &["Wallpaper", "Taking turns", "When it changes", "Sigil", "Snow"]),
    ("Desktop", &["Icons", "Look of the widgets"]),
    ("Windows", &["Frame", "Space", "Title and buttons", "Shadow", "See-through windows"]),
    ("Animations", &["Windows", "Menus and notifications", "Workspaces", "Runecast", "Timing", "Pop and slide"]),
    ("Bar", &["Bar", "Look of the bar", "What the parts show", "Workspaces and clock"]),
    ("Menus", &["All menus", "App menu", "Power menu", "List of windows"]),
];

/// What is in those groups, but a habit or a matter of the eyes, not of the look.
const KEPT: &[&str] = &[
    "font", "icons", "icons_open", "icons_drawings", "icons_arrive", "widget_fixed", "buttons_side", "bar_hide", "bar_wheel", "bar_tips", "bar_shows", "bar_width",
    "clock", "clock_side", "sunday", "tray_theme", "tray_size", "title_length", "cpu_shows", "ram_shows", "title_shows", "apps_icon",
    "apps_columns", "apps_rows", "apps_width", "apps_notes", "apps_order", "apps_first", "apps_hidden", "apps_more", "power_items", "power_names", "power_ask",
    "windows_size", "windows_width", "windows_of",
];

/// All settings that belong to a look.
pub fn parts() -> impl Iterator<Item = &'static Setting> {
    PAGES.iter().filter_map(|page| Some((page, GROUPS.iter().find(|(name, _)| *name == page.name)?.1)))
        .flat_map(|(page, groups)| page.groups.iter().filter(|g| groups.contains(&g.name)).flat_map(|g| g.all))
        .filter(|s| s.what != What::Lines && !KEPT.contains(&s.key))
}

pub fn folder() -> PathBuf {
    Config::dir().join("looks")
}

fn before() -> PathBuf {
    crate::log_path().with_file_name("look-before")
}

/// The user's own.
pub fn own() -> Vec<String> {
    let mut own: Vec<String> = std::fs::read_dir(folder()).into_iter().flatten().flatten()
        .filter(|e| e.path().is_file()).filter_map(|e| e.file_name().into_string().ok())
        .filter(|n| !n.starts_with('.') && !n.ends_with('~') && !OURS.iter().any(|(o, _)| o == n) && n != BACK).collect();
    own.sort();
    own
}

pub fn text(name: &str) -> Result<String, String> {
    if let Some((_, text)) = OURS.iter().find(|(n, _)| *n == name) {
        return Ok(text.to_string());
    }
    if name == BACK {
        return std::fs::read_to_string(before()).map_err(|_| "there is no look from before".into());
    }
    if name.is_empty() || name.contains('/') || name.starts_with('.') {
        return Err(format!("a look can't be called {name:?}"));
    }
    std::fs::read_to_string(folder().join(name)).map_err(|_| {
        let all: Vec<String> = OURS.iter().map(|(n, _)| n.to_string()).chain(own()).collect();
        format!("there is no look {name:?}, only {}", all.join(", "))
    })
}

/// What a look says, line by line. One wrong line and none of it counts.
pub fn read(text: &str) -> Result<Vec<(&'static str, String)>, String> {
    let mut then = Config::default();
    let mut all = Vec::new();
    for (n, line) in text.lines().enumerate().map(|(n, l)| (n + 1, l.trim())).filter(|(_, l)| !l.is_empty() && !l.starts_with('#')) {
        let (key, value) = line.split_once('=').map(|(k, v)| (k.trim(), v.trim())).ok_or(format!("line {n}: {line:?} has no ="))?;
        let part = parts().find(|s| s.key == key).ok_or(format!("line {n}: {key} isn't part of a look"))?;
        then = then.with(key, value).map_err(|why| format!("line {n}: {why}"))?;
        all.push((part.key, value.to_string()));
    }
    // colors count on top of the theme
    all.sort_by_key(|(key, _)| *key != "theme");
    Ok(all)
}

/// How everything looks now, as the file of a look. For others it has to have its own colours, not the name of a theme they lack.
pub fn written(config: &Config, for_others: bool) -> String {
    let own_theme = for_others && theme::named(&config.look.theme_name).is_none();
    let mut usual = Config::default();
    if let Ok(theme) = theme::load(&config.look.theme_name) && !own_theme {
        usual.look.theme = theme;
    }
    parts().filter(|s| !(own_theme && s.key == "theme")).filter_map(|s| {
        let value = config.value(s.key);
        (value != usual.value(s.key)).then(|| format!("{} = {value}\n", s.key))
    }).collect()
}

/// Whether the desktop looks like this already.
pub fn on(config: &Config, name: &str) -> bool {
    let sorted = |text: &str| {
        let mut lines: Vec<String> = text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')).map(String::from).collect();
        lines.sort();
        lines
    };
    let as_config = |text: &str| read(text).ok().and_then(|lines| dressed(&lines).ok());
    text(name).ok().and_then(|text| as_config(&text)).is_some_and(|look| sorted(&written(&look, false)) == sorted(&written(config, false)))
}

/// A desktop with nothing but this look.
fn dressed(lines: &[(&'static str, String)]) -> Result<Config, String> {
    lines.iter().try_fold(Config::default(), |config, (key, value)| config.with(key, value))
}

/// The text of the settings with this look in place of the one before; everything else in it stays.
fn put_on(text: &str, lines: &[(&'static str, String)], template: &str) -> String {
    let theirs: Vec<String> = source::read(text, &Config::dir()).lines.into_iter().filter(|l| !l.own).map(|l| l.key).collect();
    let mut text = text.to_string();
    for part in parts() {
        let key = part.key;
        let new = lines.iter().rfind(|(k, _)| *k == key).map(|(_, v)| v.as_str());
        // the line that says how it is at first, which was there before anything was changed
        let usual = template.lines().find(|l| l.strip_prefix('#').is_some_and(|l| l.split_once('=').is_some_and(|(k, _)| k.trim() == key)));
        let there = text.lines().any(|l| l.split_once('=').is_some_and(|(k, _)| k.trim() == key));
        if theirs.iter().any(|k| k == key) {
            // an included file says something else, so ours has to come after it
            let value = new.or(usual.and_then(|l| l.split_once('=')).map(|(_, v)| v.trim())).unwrap_or("");
            text = with_all(&text, key, &[]) + &format!("{key} = {value}\n");
        } else if let Some(value) = new {
            text = with(&text, key, value);
        } else if there {
            let sets = |l: &str| l.split_once('=').is_some_and(|(k, _)| k.trim() == key);
            let mut usual = usual.filter(|usual| !text.lines().any(|l| l == *usual));
            text = text.lines().filter_map(|l| if sets(l) { usual.take() } else { Some(l) }).collect::<Vec<_>>().join("\n") + "\n";
        }
    }
    text
}

/// Puts a look on. The one before is kept, so `back` goes back, and back again.
pub fn wear(config: &Config, name: &str) -> Result<(), String> {
    let lines = read(&text(name)?).map_err(|why| format!("look {name}: {why}"))?;
    let (now, file) = (written(config, false), before());
    std::fs::create_dir_all(file.parent().unwrap()).and_then(|()| std::fs::write(&file, now)).map_err(|err| format!("{}: {err}", file.display()))?;
    Config::rewrite(|text| put_on(text, &lines, &template())).map_err(|err| format!("{}: {err}", Config::path().display()))
}

/// Keeps how everything looks now under a name.
pub fn save(config: &Config, name: &str) -> Result<(), String> {
    let name = name.trim();
    if name.is_empty() || name.starts_with(['.', '#']) || name.ends_with('~') || name.contains(['/', '\n', '\r']) || name == BACK || name == "next" || name.starts_with("save") {
        return Err(format!("a look can't be called {name:?}"));
    }
    if OURS.iter().any(|(n, _)| *n == name) {
        return Err(format!("{name} is one of RuneWM's own, please take another name"));
    }
    let path = folder().join(name);
    let saved = std::fs::create_dir_all(folder()).and_then(|()| {
        // the one with this name before stays beside it
        if path.exists() { std::fs::rename(&path, folder().join(format!("{name}~")))? }
        std::fs::write(&path, format!("# a look for RuneWM, put it into {}\n{}", "~/.config/runewm/looks", written(config, true)))
    });
    saved.map_err(|err| format!("{}: {err}", path.display()))
}

/// The one after the one that is on.
pub fn next(config: &Config) -> String {
    let all: Vec<String> = OURS.iter().map(|(n, _)| n.to_string()).chain(own()).collect();
    let now = all.iter().position(|n| on(config, n));
    all[now.map_or(0, |at| (at + 1) % all.len())].clone()
}

/// A small picture of the desktop in this look, or nothing if it can't be read.
pub fn picture(name: &str, (w, h): (i32, i32), fonts: &mut Fonts) -> Option<Canvas> {
    let config = dressed(&read(&text(name).ok()?).ok()?).ok()?;
    Some(small(&config.look, (w, h), fonts))
}

/// Only the wallpaper, small. Of a picture file there is nothing but the background.
pub fn paper(look: &Look, (w, h): (i32, i32), fonts: &mut Fonts) -> Canvas {
    let mut c = Canvas::new(w, h);
    c.rect(px(0, 0, w, h), look.theme.background);
    let cell = (5, 10);
    let (cols, rows) = (w / cell.0 + 1, h / cell.1 + 1);
    let grid = if art::ours(&look.wallpaper) {
        art::paper(look, cols, rows, 40)
    } else if look.wallpaper.ends_with(".txt") && let Ok(art::Made::Letters(grid)) = art::picture(look, cols, rows) {
        grid
    } else {
        return c;
    };
    for y in 0..grid.h {
        for x in 0..grid.w {
            let Some(one) = grid.get(x, y).filter(|c| c.ch != '\0') else { continue };
            if one.bg != look.theme.background {
                c.rect(px(x * cell.0, y * cell.1, cell.0, cell.1), one.bg);
            }
            if one.ch != ' ' {
                c.letters(fonts, (x * cell.0, y * cell.1), one.ch.encode_utf8(&mut [0; 4]), one.fg, one.bold, cell);
            }
        }
    }
    c
}

fn small(look: &Look, (w, h): (i32, i32), fonts: &mut Fonts) -> Canvas {
    const SCREEN: (i32, i32) = (1920, 1080);
    // a corner of the desktop, so there is something to see
    let part = |n: i32| (n as f32 * 0.42) as i32;
    let k = w as f32 / part(SCREEN.0) as f32;
    let s = |n: i32| (n as f32 * k).round() as i32;
    let t = &look.theme;
    let mut c = paper(look, (w, h), fonts);
    let cell = (5, 10);
    let screen = (part(SCREEN.0), part(SCREEN.1));
    // the bar
    let (strip, dress) = (bar_strip(look, screen), dress(look, 0.0));
    let room = free_of_bar(look, screen);
    let bar = px(s(strip.loc.x), s(strip.loc.y), s(strip.size.w), s(strip.size.h).max(5));
    if strip.size.h > 0 {
        let long = |at: i32, len: i32| if on_side(look) { px(bar.loc.x, bar.loc.y + at, bar.size.w, len) } else { px(bar.loc.x + at, bar.loc.y, len, bar.size.h) };
        let all = if on_side(look) { bar.size.h } else { bar.size.w };
        let round = if look.bar_style == BarStyle::Boxes { 1 } else { bar.size.h / 2 };
        let back = mix(t.background, dress.surface, look.bar_opacity as f32 / 100.0);
        let pieces: &[(i32, i32)] = &[(3, all / 4), (all / 2 - all / 10, all / 5), (all - all / 5 - 3, all / 5)];
        match look.bar_style {
            BarStyle::Pills | BarStyle::Boxes => pieces.iter().for_each(|(at, len)| c.round(long(*at, *len), round, back)),
            BarStyle::Island => c.round(bar, round, back),
            _ => c.rect(bar, back),
        }
        let dot = (bar.size.h.min(bar.size.w) / 3).max(2);
        let mut spot = |at: i32, len: i32, colour| {
            let r = long(at, len);
            c.round(if on_side(look) { px(r.loc.x + (r.size.w - dot) / 2, r.loc.y, dot, len) } else { px(r.loc.x, r.loc.y + (r.size.h - dot) / 2, len, dot) }, dot / 2, colour);
        };
        spot(8, dot * 2, dress.accent);
        (1..4).for_each(|n| spot(8 + dot + n * (dot + 3), dot, dress.dim));
        spot(all / 2 - all / 16, all / 8, dress.text);
        (0..3).for_each(|n| spot(all - 10 - n * (dot * 2 + 3) - dot, dot + 1, dress.accent2));
    }
    // a window, a smaller one, and enough of the wallpaper
    let (x, y, wide, tall) = (s(room.loc.x), s(room.loc.y), s(room.size.w), s(room.size.h));
    let two = [(true, px(x + wide * 7 / 100, y + tall / 10, wide * 52 / 100, tall * 74 / 100)), (false, px(x + wide * 65 / 100, y + tall * 45 / 100, wide * 28 / 100, tall * 44 / 100))];
    for (focused, r) in two {
        let radius = s(frame::radius(look));
        let blends = frame::blends(look);
        let blend = &blends[usize::from(!focused)];
        let hue = |px: i32, py: i32| {
            let (sin, cos) = blend.angle.to_radians().sin_cos();
            let (w, h) = (r.size.w as f32, r.size.h as f32);
            blend.at((((px - r.loc.x) as f32 - w / 2.0) * cos + ((py - r.loc.y) as f32 - h / 2.0) * sin) / (w * cos.abs() + h * sin.abs()).max(1.0) + 0.5)
        };
        let inside = if focused { mix(t.background, t.surface, 0.6) } else { mix(t.background, t.surface, 0.3) };
        c.round(r, radius, inside);
        if look.frame.written() {
            // its real letters, in small
            let letters: Vec<String> = look.frame_text.chars().map(String::from).collect();
            let letter = |i: usize| letters.get(i).map_or("─", String::as_str);
            let (cols, rows) = ((r.size.w / cell.0).max(2), (r.size.h / cell.1).max(2));
            for row in 0..rows {
                for col in 0..cols {
                    let i = match (col, row) {
                        (0, 0) => 0,
                        (n, 0) if n == cols - 1 => 2,
                        (n, m) if n == cols - 1 && m == rows - 1 => 4,
                        (0, m) if m == rows - 1 => 6,
                        (_, 0) => 1,
                        (n, _) if n == cols - 1 => 3,
                        (_, m) if m == rows - 1 => 5,
                        (0, _) => 7,
                        _ => continue,
                    };
                    let at = (r.loc.x + col * cell.0, r.loc.y + row * cell.1);
                    c.letters(fonts, at, letter(i), if focused { hue(at.0, at.1) } else { t.dim }, false, cell);
                }
            }
        } else if frame::width(look) > 0 {
            c.ring(r, radius, s(frame::width(look)).max(1), hue);
        }
        let line = px(r.loc.x + 9, r.loc.y + 14, 0, 0);
        for (n, len) in [6, 9, 4, 7].into_iter().enumerate() {
            let len = (r.size.w - 18) * len / 12;
            let at = px(line.loc.x, line.loc.y + n as i32 * 8, len, 2);
            if at.loc.y + 8 < r.loc.y + r.size.h {
                c.rect(at, mix(inside, if n == 0 { t.accent } else { t.text }, if focused { 0.75 } else { 0.35 }));
            }
        }
        if look.buttons != Buttons::Off {
            for (n, colour) in [t.alert, t.accent2, t.accent].into_iter().enumerate() {
                let colour = if look.buttons == Buttons::Dots { colour } else { ink(inside) };
                c.round(px(r.loc.x + r.size.w - 9 - n as i32 * 5, r.loc.y + 5, 3, 3), 1, mix(inside, colour, if focused { 0.8 } else { 0.3 }));
            }
        }
    }
    c
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ours_can_all_be_worn() {
        for (name, text) in OURS {
            let lines = read(text).unwrap_or_else(|why| panic!("{name}: {why}"));
            lines.iter().enumerate().for_each(|(i, (key, _))| assert!(lines[..i].iter().all(|(k, _)| k != key), "{name}: {key} is there twice"));
            assert!(on(&dressed(&lines).unwrap(), name), "{name}");
        }
        assert!(on(&Config::default(), "yuki") && !on(&Config::default(), "winter"));
    }

    #[test]
    fn groups_and_exceptions_exist() {
        for (page, groups) in GROUPS {
            let page = PAGES.iter().find(|p| p.name == *page).unwrap_or_else(|| panic!("{page}"));
            groups.iter().for_each(|g| assert!(page.groups.iter().any(|o| o.name == *g), "{g}"));
        }
        KEPT.iter().for_each(|key| assert!(crate::settings::find(key).is_some(), "{key}"));
    }

    #[test]
    fn only_looks_get_in() {
        for bad in ["start = rm -rf x", "bind = super+q = quit", "module = a 5 ls", "gaps", "gaps = many", "effect_shader = x", "lock = true", "terminal = x"] {
            assert!(read(bad).is_err(), "{bad}");
        }
        assert_eq!(read("# hi\n gaps = 4 \n").unwrap(), [("gaps", "4".to_string())]);
    }

    #[test]
    fn the_rest_of_the_file_stays() {
        let template = template();
        let mine = "# mine\nterminal = foot\ngaps = 3\nstart = a\n#radius = 12\naccent = #ff0000\nbind = super+x = close\n";
        let new = put_on(mine, &[("radius", "4".into()), ("frame", "double".into())], &template);
        assert_eq!(Config::parse(&new).1, Vec::<String>::new());
        for line in ["# mine", "terminal = foot", "start = a", "bind = super+x = close", "radius = 4", "frame = double"] {
            assert!(new.lines().any(|l| l == line), "{line} in {new}");
        }
        assert!(!new.lines().any(|l| l.starts_with("gaps") || l.starts_with("accent")), "{new}");
        // the whole first file, there and back
        let there = put_on(&template, &read(OURS[2].1).unwrap(), &template);
        assert!(on(&Config::parse(&there).0, OURS[2].0));
        assert_eq!(put_on(&there, &[], &template), template);
    }
}
