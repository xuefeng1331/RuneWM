//! Whole looks: everything about how the desktop is dressed, in one file. They can be put on, taken off again, saved and given to friends.

use std::path::PathBuf;

use crate::{
    art,
    bar::{bar_strip, dress, free_of_bar, on_side},
    canvas::{Canvas, px},
    config::{BarStyle, Buttons, Config, Look, template, with, with_all, without},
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

/// Which groups of the settings a look is made of, and the switch that keeps it away from them.
/// Nothing in them starts a program, so the look of somebody else is safe to put on.
const GROUPS: &[(&str, &[&str], &str)] = &[
    ("Theme", &["Theme", "All colors at once", "Colors"], "look_colors"),
    ("Wallpaper", &["Wallpaper", "Taking turns", "When it changes"], "look_wallpaper"),
    ("Wallpaper", &["Sigil"], "look_sigil"),
    ("Wallpaper", &["Snow"], "look_snow"),
    ("Desktop", &["Icons", "Look of the widgets"], "look_desktop"),
    ("Windows", &["Frame", "Space", "Title and buttons", "Shadow", "See-through windows"], "look_windows"),
    ("Animations", &["Windows", "Menus and notifications", "Workspaces", "Runecast", "Timing", "Pop and slide"], "look_animations"),
    ("Bar", &["Bar", "Look of the bar", "What the parts show", "Workspaces and clock"], "look_bar"),
    ("Menus", &["All menus", "App menu", "Power menu", "Icons of the power menu", "List of windows"], "look_menus"),
];

/// What is in those groups, but a habit or a matter of the eyes, not of the look.
const KEPT: &[&str] = &[
    "font", "icons", "icons_open", "icons_drawings", "icons_arrive", "widget_fixed", "buttons_side", "bar_hide", "bar_wheel", "bar_tips", "bar_shows", "bar_width",
    "clock", "clock_side", "sunday", "tray_theme", "tray_size", "title_length", "cpu_shows", "ram_shows", "title_shows", "apps_icon",
    "apps_columns", "apps_rows", "apps_width", "apps_notes", "apps_order", "apps_first", "apps_hidden", "apps_more", "power_items", "power_names", "power_ask", "power_labels", "power_title",
    "windows_size", "windows_width", "windows_of",
];

/// How big things are is for the user's eyes. Looks from before may say something about it, but nobody listens.
const SIZES: &[&str] = &["icons_size", "widget_size", "menu_row", "apps_icon_size", "power_size", "bar_icon_size", "workspace_size"];

/// All settings that belong to a look, each with the switch for it.
fn all_parts() -> impl Iterator<Item = (&'static Setting, &'static str)> {
    GROUPS.iter().filter_map(|(name, groups, switch)| Some((PAGES.iter().find(|p| p.name == *name)?, groups, *switch)))
        .flat_map(|(page, groups, switch)| page.groups.iter().filter(|g| groups.contains(&g.name)).flat_map(|g| g.all).map(move |s| (s, switch)))
        .filter(|(s, _)| s.what != What::Lines && !KEPT.contains(&s.key))
}

pub fn parts() -> impl Iterator<Item = &'static Setting> {
    all_parts().map(|(s, _)| s)
}

/// Whether a look may change this one.
fn may(config: &Config, key: &str) -> bool {
    !SIZES.contains(&key) && all_parts().any(|(s, switch)| s.key == key && config.value(switch) == "on")
}

pub fn folder() -> PathBuf {
    Config::dir().join("looks")
}

/// A look that was put on: its name, what it set, and what the user had there; nothing is what is there at first.
#[derive(Clone, Debug, Default, PartialEq)]
struct Worn {
    name: String,
    lines: Vec<(String, String, Option<String>)>,
}

/// The one that is on, and the one before it.
const NOW: &str = "look-on";
const BEFORE: &str = "look-before";

impl Worn {
    fn text(&self) -> String {
        let mut text = format!("# {}\n", self.name);
        for (key, value, was) in &self.lines {
            text += &format!("{key} = {value}\n");
            text.extend(was.iter().map(|was| format!("was {key} = {was}\n")));
        }
        text
    }

    fn read(text: &str) -> Self {
        let mut worn = Self::default();
        for line in text.lines() {
            if let Some(name) = line.strip_prefix("# ") {
                worn.name = name.into();
            } else if let Some((key, value)) = line.split_once('=').map(|(k, v)| (k.trim(), v.trim())) {
                match (key.strip_prefix("was "), worn.lines.last_mut()) {
                    (Some(key), Some(last)) if last.0 == key => last.2 = Some(value.into()),
                    (Some(_), _) => {}
                    _ => worn.lines.push((key.into(), value.into(), None)),
                }
            }
        }
        worn
    }

    fn file(name: &str) -> PathBuf {
        crate::log_path().with_file_name(name)
    }

    fn load(name: &str) -> Option<Self> {
        // the tests of the parts know nothing about the desktop they run on
        if cfg!(test) { None } else { std::fs::read_to_string(Self::file(name)).ok().map(|text| Self::read(&text)) }
    }

    fn save(&self, name: &str) -> Result<(), String> {
        let file = Self::file(name);
        std::fs::create_dir_all(file.parent().unwrap()).and_then(|()| std::fs::write(&file, self.text())).map_err(|err| format!("{}: {err}", file.display()))
    }

    /// The look that is on. Without a note about it, the one that explains the most of how things are.
    fn now(config: &Config) -> Option<Self> {
        Self::load(NOW).filter(|worn| worn.holds(config)).or_else(|| Self::guess(config))
    }

    /// Whether its colours are still there. Whatever else was changed since then belongs to the user.
    fn holds(&self, config: &Config) -> bool {
        self.lines.iter().find(|(key, ..)| key == "theme").is_some_and(|(key, value, _)| has(config, key, value))
    }

    fn guess(config: &Config) -> Option<Self> {
        let names = OURS.iter().map(|(n, _)| n.to_string()).chain(own());
        names.filter_map(|name| {
            let mut lines: Vec<_> = read(&text(&name).ok()?).ok()?.into_iter().map(|(key, value)| (key.to_string(), value, None)).collect();
            let all = lines.len();
            lines.retain(|(key, value, _)| has(config, key, value));
            let worn = Self { name, lines };
            (worn.holds(config) && worn.lines.len() * 3 >= all * 2).then_some(worn)
        }).reduce(|best, next| if next.lines.len() > best.lines.len() { next } else { best })
    }
}

/// Whether a setting is this now, however it is written.
fn has(config: &Config, key: &str, value: &str) -> bool {
    config.with(key, value).is_ok_and(|then| then.value(key) == config.value(key))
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
    if name.is_empty() || name.contains('/') || name.starts_with('.') {
        return Err(format!("a look can't be called {name:?}"));
    }
    crate::source::load(&folder().join(name)).map_err(|_| {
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
    if let Ok(theme) = config.look.base(&config.look.theme_name) && !own_theme {
        usual.look.theme = theme;
    }
    parts().filter(|s| !(own_theme && s.key.starts_with("theme"))).filter_map(|s| {
        let value = config.value(s.key);
        (value != usual.value(s.key)).then(|| format!("{} = {value}\n", s.key))
    }).collect()
}

/// The name of the look that is on.
pub fn on(config: &Config) -> Option<String> {
    Worn::now(config).map(|worn| worn.name)
}

/// Whether there is a look to go back to.
pub fn has_before() -> bool {
    Worn::load(BEFORE).is_some()
}

/// A desktop with nothing but this look.
fn dressed(lines: &[(&'static str, String)]) -> Result<Config, String> {
    lines.iter().try_fold(Config::default(), |config, (key, value)| config.with(key, value))
}

/// What the user's own file says about a setting, word for word.
fn said(text: &str, key: &str) -> Option<String> {
    source::read(text, &Config::dir()).lines.into_iter().rfind(|l| l.own && l.key == key).map(|l| l.value)
}

/// The text of the settings without what this look has set in them. What was changed since then stays.
fn take_off(mut text: String, config: &Config, worn: &Worn, template: &str) -> String {
    for (key, value, was) in worn.lines.iter().filter(|(key, value, _)| may(config, key) && has(config, key, value)) {
        text = match was {
            Some(was) => with(&text, key, was),
            None => without(&text, key, template),
        };
        debug_assert!(said(&text, key) == *was, "{key} = {value}");
    }
    text
}

/// The text of the settings with this look in it, and a note about what it changed.
fn put_on(mut text: String, config: &Config, name: &str, lines: &[(String, String)]) -> (String, Worn) {
    let theirs: Vec<String> = source::read(&text, &Config::dir()).lines.into_iter().filter(|l| !l.own).map(|l| l.key).collect();
    let mut worn = Worn { name: name.into(), lines: Vec::new() };
    for (key, value) in lines.iter().filter(|(key, _)| may(config, key)) {
        worn.lines.push((key.clone(), value.clone(), said(&text, key)));
        text = if theirs.contains(key) {
            // an included file says something else, so ours has to come after it
            with_all(&text, key, &[]) + &format!("{key} = {value}\n")
        } else {
            with(&text, key, value)
        };
    }
    (text, worn)
}

/// Puts a look on in place of the one before, which is kept, so `back` goes back, and back again.
/// What the user has set on their own stays, unless the look says something else about it.
pub fn wear(config: &Config, name: &str) -> Result<(), String> {
    let now = Worn::now(config).unwrap_or_default();
    let (name, lines) = if name == BACK {
        let before = Worn::load(BEFORE).ok_or("there is no look from before")?;
        (before.name, before.lines.into_iter().map(|(key, value, _)| (key, value)).collect())
    } else {
        let lines = read(&text(name)?).map_err(|why| format!("look {name}: {why}"))?;
        (name.to_string(), lines.into_iter().map(|(key, value)| (key.to_string(), value)).collect::<Vec<_>>())
    };
    let mut worn = Worn::default();
    Config::rewrite(|text| {
        let (text, new) = put_on(take_off(text.into(), config, &now, &template()), config, &name, &lines);
        worn = new;
        text
    }).map_err(|err| format!("{}: {err}", Config::path().display()))?;
    // the same one again is no way back
    if now.name != worn.name {
        now.save(BEFORE)?;
    }
    worn.save(NOW)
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
    let now = on(config).and_then(|on| all.iter().position(|n| *n == on));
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

    /// What the file says after a look, and the note about it.
    fn change(text: &str, before: &Worn, name: &str) -> (String, Worn) {
        let (config, wrong) = Config::parse(text);
        assert_eq!(wrong, Vec::<String>::new());
        let lines: Vec<(String, String)> = read(&super::text(name).unwrap()).unwrap().into_iter().map(|(k, v)| (k.to_string(), v)).collect();
        put_on(take_off(text.into(), &config, before, &template()), &config, name, &lines)
    }

    #[test]
    fn ours_can_all_be_worn() {
        for (name, text) in OURS {
            let lines = read(text).unwrap_or_else(|why| panic!("{name}: {why}"));
            lines.iter().enumerate().for_each(|(i, (key, _))| assert!(lines[..i].iter().all(|(k, _)| k != key), "{name}: {key} is there twice"));
            // the user's own shows wherever a look is silent, so it has to speak up about what makes it what it is
            for key in ["theme", "wallpaper", "snow", "frame", "title", "buttons", "bar_style"] {
                assert!(lines.iter().any(|(k, _)| *k == key), "{name} doesn't say what {key} is");
            }
            assert!(lines.iter().all(|(k, _)| !SIZES.contains(k)), "{name}");
            assert_eq!(on(&dressed(&lines).unwrap()).as_deref(), Some(*name));
        }
        assert_eq!(on(&Config::default()).as_deref(), Some("yuki"));
        assert_eq!(on(&Config::parse("theme = nord\n").0), None);
    }

    #[test]
    fn groups_and_exceptions_exist() {
        for (page, groups, switch) in GROUPS {
            let page = PAGES.iter().find(|p| p.name == *page).unwrap_or_else(|| panic!("{page}"));
            groups.iter().for_each(|g| assert!(page.groups.iter().any(|o| o.name == *g), "{g}"));
            assert!(crate::settings::find(switch).is_some(), "{switch}");
        }
        KEPT.iter().chain(SIZES).for_each(|key| assert!(crate::settings::find(key).is_some(), "{key}"));
        SIZES.iter().for_each(|key| assert!(!KEPT.contains(key), "{key}"));
    }

    #[test]
    fn only_looks_get_in() {
        for bad in ["start = rm -rf x", "bind = super+q = quit", "module = a 5 ls", "gaps", "gaps = many", "effect_shader = x", "lock = true", "terminal = x"] {
            assert!(read(bad).is_err(), "{bad}");
        }
        assert_eq!(read("# hi\n gaps = 4 \n").unwrap(), [("gaps", "4".to_string())]);
        // one from before that has a size in it is still fine
        assert!(read("icons_size = 96\n").is_ok());
    }

    #[test]
    fn what_is_the_users_stays() {
        let mine = "# mine\nterminal = foot\ngaps = 3\nstart = a\nicons_size = 96\nsignature = me\nopacity = 90\nbind = super+x = close\n";
        let (one, worn) = change(mine, &Worn::guess(&Config::parse(mine).0).unwrap(), "sakura");
        for line in ["# mine", "terminal = foot", "start = a", "icons_size = 96", "signature = me", "opacity = 90", "bind = super+x = close", "theme = sakura", "gaps = 12"] {
            assert!(one.lines().any(|l| l == line), "{line} in {one}");
        }
        // the note can be read again
        assert_eq!(Worn::read(&worn.text()), worn);
        // what only the look wanted goes with it, and what the user had is there again
        let (two, worn) = change(&one, &worn, "yuki");
        let now = Config::parse(&two).0;
        assert_eq!([now.value("gaps"), now.value("radius"), now.value("signature"), now.value("shadow_color")], ["3", "10", "me", "#000000"], "{two}");
        // a change by hand is the user's own from then on
        let two = with(&with(&two, "shadow", "44"), "theme", "nord");
        let (three, worn) = change(&two, &worn, "amber");
        let (four, _) = change(&three, &worn, "winter");
        assert_eq!([Config::parse(&three).0.value("shadow"), Config::parse(&four).0.value("theme")], ["0", "yuki"], "{three}");
        let (five, _) = change(&two, &Worn::default(), "yuki");
        assert_eq!(Config::parse(&five).0.value("shadow"), "44");
    }

    #[test]
    fn the_switches_count() {
        let mine = "look_bar = off\nlook_colors = off\ntheme = nord\nbar_margin = 3\nlook_sigil = on\n";
        let (one, _) = change(mine, &Worn::default(), "sakura");
        let now = Config::parse(&one).0;
        assert_eq!([now.value("theme"), now.value("bar_margin"), now.value("signature"), now.value("snow_amount")], ["nord", "3", "花見", "90"], "{one}");
    }

    #[test]
    fn there_and_back() {
        let template = template();
        for (name, _) in OURS.iter().skip(1) {
            let (there, worn) = change(&template, &Worn::guess(&Config::default()).unwrap(), name);
            assert_eq!(on(&Config::parse(&there).0).as_deref(), Some(*name));
            assert_eq!(take_off(there.clone(), &Config::parse(&there).0, &worn, &template), template, "{name}");
        }
    }
}
