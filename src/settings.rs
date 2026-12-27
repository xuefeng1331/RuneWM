//! Every setting there is, in one table: the file, the settings window and `runewm msg do set` all work from it.

use crate::{
    config::{Bar, BarStyle, Behind, Buttons, Corner, Effect, Frame, NewWindows, Side, Switch, Title},
};

/// What a setting can be.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum What {
    Switch,
    Names(&'static [&'static str]),
    /// from, to, one step, and what is counted
    Number(f32, f32, f32, &'static str),
    /// anything
    Text,
    /// anything, but these are worth a try
    Ideas(&'static [&'static str]),
    Colour,
    /// one of the themes, own ones included
    Theme,
    /// what the monitor can do
    Resolution,
    Refresh,
    /// it can be there many times
    Lines,
}

#[derive(Debug, PartialEq)]
pub struct Setting {
    pub key: &'static str,
    pub name: &'static str,
    pub what: What,
    /// for the file
    pub note: &'static str,
}

pub struct Page {
    pub name: &'static str,
    pub icon: char,
    pub all: &'static [Setting],
}

const fn s(key: &'static str, name: &'static str, what: What, note: &'static str) -> Setting {
    Setting { key, name, what, note }
}

const fn n(from: f32, to: f32, step: f32, unit: &'static str) -> What {
    What::Number(from, to, step, unit)
}

use What::{Colour, Ideas, Lines, Names, Refresh, Resolution, Text, Theme};
const ON: What = What::Switch;
const ZONES: What = Ideas(&["0 0 50 100", "50 0 50 100", "0 0 50 50", "25 10 50 80", "maximize", "off"]);
const OWN_CURVES: What = Ideas(&["", "soft", "0 0 1 1", "0.3 0 0.2 1", "0.34 1.56 0.64 1", "0.68 -0.4 0.3 1.4"]);
const CURVES: What = Ideas(&["soft", "0 0 1 1", "0.3 0 0.2 1", "0.34 1.56 0.64 1", "0.68 -0.4 0.3 1.4"]);

pub const PAGES: &[Page] = &[
    Page { name: "Look", icon: '\u{f03d8}', all: &[
        s("theme", "Theme", Theme, "a theme of yours is a file in the folder themes beside this one, with colors like the ones below"),
        s("background", "Background", Colour, "your own colors, on top of the theme"),
        s("surface", "Panels", Colour, ""),
        s("raised", "Raised", Colour, ""),
        s("line", "Lines", Colour, ""),
        s("text", "Text", Colour, ""),
        s("dim", "Quiet text", Colour, ""),
        s("accent", "Accent", Colour, ""),
        s("accent2", "Second accent", Colour, ""),
        s("alert", "Alert", Colour, ""),
        s("font", "Font", Text, "a monospace font; empty is JetBrains Mono"),
        s("letters", "Magic letters", Ideas(&["", "01", "雪風月花", "▖▗▘▝▚▞", "+-*/=<>", "·•●○◦"]), "what windows, menus and the rain are made of on their way; empty is runes"),
    ]},
    Page { name: "Wallpaper", icon: '\u{f0e09}', all: &[
        s("wallpaper", "Wallpaper", Ideas(&["mountains", "stars", "runes", "plain"]),
            "mountains, stars, runes, plain, a picture file that is turned into letters (needs ImageMagick), or your own art in a .txt file"),
        s("wallpaper_letters", "Picture letters", Ideas(&[" .:-=+*#%@", " ░▒▓█", " .oO0@", " 01", " ᛁᛚᚱᚺᛟ"]), "the letters of a picture, from dark to light"),
        s("signature", "Signature", Text, "the name in the corner"),
        s("snow", "Falling snow", ON, ""),
        s("snow_letters", "Flakes", Ideas(&["· + *", "❄ * ·", "✿ ❀ ·", "0 1", "ᚠ ᚱ ᛟ", "♥ ♡ ·"]), "what falls, with spaces in between"),
        s("snow_amount", "How many", n(0.0, 400.0, 10.0, ""), ""),
        s("snow_speed", "How fast", n(0.1, 10.0, 0.1, "x"), ""),
    ]},
    Page { name: "Windows", icon: '\u{f05b2}', all: &[
        s("frame", "Frame", Names(Frame::NAMES), "own is drawn with the letters in frame_text"),
        s("frame_text", "Own frame", Ideas(&["╔═╗║╝═╚║", "╭─╮│╯─╰│", "┏━┓┃┛━┗┃", "+-+|+-+|", "/~\\|/~\\|", "████████", "*·*·*·*·"]),
            "eight letters: top left, top, top right, right, bottom right, bottom, bottom left, left"),
        s("border", "Frame width", n(1.0, 4.0, 1.0, "px"), ""),
        s("radius", "Round corners", n(0.0, 60.0, 1.0, "px"), "for the round frame"),
        s("gaps", "Gaps", n(0.0, 40.0, 2.0, "px"), "between windows"),
        s("gaps_out", "Gap to the edge", n(0.0, 200.0, 2.0, "px"), "between windows and the edge of the screen, on top of the other one"),
        s("shadow", "Shadow", n(0.0, 100.0, 2.0, "px"), "how far it reaches; 0 is none"),
        s("shadow_strength", "How dark it is", n(0.0, 100.0, 5.0, "%"), ""),
        s("shadow_color", "Shadow color", Colour, ""),
        s("frame_colors", "Frame colors", Ideas(&["", "#ff9ec4 #9fd8ff 45deg", "#f5c2e7 #cba6f7 #89b4fa 90deg", "#ffd166 #ef476f 0deg"]),
            "one to four colors and an angle, such as #ff9ec4 #9fd8ff 45deg; empty is the theme's"),
        s("frame_colors_inactive", "Of the others", Ideas(&["", "#444444", "#44444480"]), "one to four colors and an angle; two more letters make a color see-through"),
        s("frame_spin", "The colors turn", n(0.0, 120.0, 1.0, "s"), "seconds once around; 0 is still"),
        s("behind", "Behind see-through windows", Names(Behind::NAMES), "glass is the wallpaper, blurred; clear is whatever is there"),
        s("glass_blur", "Glass blur", n(0.0, 100.0, 4.0, "px"), ""),
        s("glass_tint", "Glass tint", n(0.0, 100.0, 5.0, "%"), "how much of the background color is in it"),
        s("title", "Title", Names(Title::NAMES), ""),
        s("title_text", "Title text", Ideas(&["{title}", "{app}", "« {title} »", "{app} ᛫ {title}", "{ws}:{title}"]), "{title}, {app} and {ws} are filled in"),
        s("buttons", "Buttons", Names(Buttons::NAMES), "text shows what is in button_text"),
        s("button_text", "Button text", Ideas(&["_ + x", "− □ ×", "ᛚ ᛟ ᚷ", "▁ ▢ ✕", "[_] [+] [x]"]), "minimize, maximize and close, with spaces in between"),
        s("buttons_side", "Buttons side", Names(Side::NAMES), ""),
        s("opacity", "Opacity", n(20.0, 100.0, 5.0, "%"), "of the window with the keyboard"),
        s("opacity_inactive", "Opacity of the others", n(20.0, 100.0, 5.0, "%"), ""),
        s("darken", "Darken the others", n(0.0, 80.0, 5.0, "%"), ""),
        s("new_windows", "New windows", Names(NewWindows::NAMES), ""),
        s("follow_mouse", "Mouse picks the window", ON, "without it, a click does"),
    ]},
    Page { name: "Rules", icon: '\u{f0279}', all: &[
        s("rule", "Rules", Lines, "for windows as they open: whose they are, then what happens to them. app: and title: look for a part of the name.\n\
            # float, tile, top (over everything), maximize, fullscreen, workspace 3, stay (don't go there with it),\n\
            # size 800 600 or size 50% 50%, at 100 100 or at 10% 10%, opacity 90\n\
            # rule = app:mpv title:\"my film\" float top size 40% 40% at 58% 56%"),
    ]},
    Page { name: "Snapping", icon: '\u{f056f}', all: &[
        s("snap", "Snapping", ON, "windows stick to edges, and take a part of the screen when they are thrown at one"),
        s("snap_distance", "Pull", n(0.0, 200.0, 2.0, "px"), "from how far away edges pull; 0 is not at all"),
        s("snap_left", "Left edge", ZONES, "left, top, width and height in percent; or maximize, or off"),
        s("snap_right", "Right edge", ZONES, ""),
        s("snap_top", "Top edge", ZONES, ""),
        s("snap_bottom", "Bottom edge", ZONES, ""),
        s("snap_topleft", "Top left corner", ZONES, ""),
        s("snap_topright", "Top right corner", ZONES, ""),
        s("snap_bottomleft", "Bottom left corner", ZONES, ""),
        s("snap_bottomright", "Bottom right corner", ZONES, ""),
    ]},
    Page { name: "Motion", icon: '\u{f070e}', all: &[
        s("animations", "Animations", ON, ""),
        s("speed", "Speed", n(0.1, 10.0, 0.1, "x"), "2 is twice as fast"),
        s("open", "Windows open", Names(Effect::NAMES), ""),
        s("open_time", "Opening takes", n(0.0, 3000.0, 20.0, "ms"), ""),
        s("close", "Windows close", Names(Effect::NAMES), ""),
        s("close_time", "Closing takes", n(0.0, 3000.0, 20.0, "ms"), ""),
        s("move_time", "Moving takes", n(0.0, 3000.0, 20.0, "ms"), ""),
        s("switch", "Workspaces change", Names(Switch::NAMES), ""),
        s("switch_time", "Changing takes", n(0.0, 3000.0, 20.0, "ms"), ""),
        s("curve", "Curve", CURVES, "soft, or the four numbers of a cubic-bezier; below 0 and above 1 it swings"),
        s("open_curve", "Curve of opening", OWN_CURVES, "one of its own; empty is the one above"),
        s("close_curve", "Curve of closing", OWN_CURVES, ""),
        s("move_curve", "Curve of moving", OWN_CURVES, ""),
        s("switch_curve", "Curve of changing", OWN_CURVES, ""),
        s("effect_shader", "Own effect", Text, "a file with a shader, for open = own and close = own"),
        s("screen_shader", "Shader over the screen", Text, "a file with a shader that everything goes through"),
    ]},
    Page { name: "Bar", icon: '\u{f035c}', all: &[
        s("bar", "Bar", Names(Bar::NAMES), ""),
        s("bar_style", "Style", Names(BarStyle::NAMES), ""),
        s("bar_height", "Height", n(24.0, 80.0, 2.0, "px"), "not for the slim one"),
        s("bar_margin", "Away from the edge", n(0.0, 100.0, 2.0, "px"), ""),
        s("bar_opacity", "Opacity", n(0.0, 100.0, 5.0, "%"), "of what is behind the parts"),
        s("bar_left", "Left", Text, "apps, workspaces, title, clock, cpu, ram, volume, settings, power, sharing, and your own from below"),
        s("bar_center", "Middle", Text, ""),
        s("bar_right", "Right", Text, ""),
        s("bar_workspaces", "Workspaces shown", n(1.0, 10.0, 1.0, ""), "always; the ones after that show up when they are used"),
        s("clock", "Clock", Ideas(&["%a %d %b  %H:%M", "%H:%M", "%I:%M %p", "%d/%m/%Y %H:%M", "ᛏ %H:%M"]), "the same letters as `date` uses"),
        s("module", "Your own parts", Lines, "a name, how many seconds between two looks, and a command; what it prints is shown.\n\
            # A command that keeps running can print a new line whenever it likes. The name goes into bar_left and so on.\n\
            # module = disk 60 df -h --output=avail / | tail -1"),
        s("module_click", "What a click on them does", Lines, "module_click = disk dolphin /"),
    ]},
    Page { name: "Screen", icon: '\u{f0379}', all: &[
        s("resolution", "Resolution", Resolution, "best, or a size such as 1920x1080"),
        s("refresh", "Refresh rate", Refresh, "best, or a number of hertz"),
        s("scale", "Scale", n(0.5, 4.0, 0.05, "x"), "2 makes everything twice as big"),
        s("rotate", "Rotation", Names(&["0", "90", "180", "270"]), ""),
        s("brightness", "Brightness", n(10.0, 100.0, 5.0, "%"), ""),
        s("night", "Warm light", Ideas(&["off", "on", "20:00-07:00", "22:00-06:00"]), "on, off, or a time such as 20:00-07:00"),
        s("warmth", "Warmth", n(1000.0, 6500.0, 100.0, "K"), "less is warmer"),
        s("screen_off", "Screen off after", n(0.0, 1440.0, 1.0, "min"), "minutes without a key or the mouse; 0 is never"),
        s("lock_after", "Lock after", n(0.0, 1440.0, 1.0, "min"), "the same for the lock"),
    ]},
    Page { name: "Messages", icon: '\u{f009a}', all: &[
        s("notes", "Corner", Names(Corner::NAMES), "where notifications show up"),
        s("notes_time", "They stay for", n(1.0, 120.0, 1.0, "s"), "when the app doesn't say"),
        s("quiet", "Do not disturb", ON, "only warnings come through"),
    ]},
    Page { name: "Mouse", icon: '\u{f037d}', all: &[
        s("mouse_speed", "Speed", n(-1.0, 1.0, 0.05, ""), "-1 to 1"),
        s("mouse_accel", "Acceleration", ON, "off: the same way on the table is always the same way on screen"),
        s("natural_scroll", "Natural scrolling", ON, "the page follows the finger"),
        s("scroll_speed", "Scroll speed", n(0.1, 10.0, 0.1, "x"), ""),
        s("left_handed", "Left-handed", ON, ""),
        s("cursor", "Cursor", Text, "the name of a cursor theme"),
        s("cursor_size", "Cursor size", n(8.0, 256.0, 4.0, "px"), ""),
        s("cursor_hide", "Hide it after", n(0.0, 600.0, 1.0, "s"), "seconds without moving; 0 is never"),
    ]},
    Page { name: "Keyboard", icon: '\u{f030c}', all: &[
        s("keyboard", "Layout", Ideas(&["us", "us,vn", "de", "fr", "gb"]), "one or more, such as us,vn"),
        s("keyboard_options", "Options", Ideas(&["", "caps:escape", "ctrl:nocaps", "grp:alt_shift_toggle", "compose:ralt"]), "options of XKB, such as caps:escape,grp:alt_shift_toggle"),
        s("repeat_delay", "Repeat starts after", n(100.0, 2000.0, 25.0, "ms"), ""),
        s("repeat_rate", "Repeats", n(1.0, 200.0, 5.0, "/s"), ""),
    ]},
    Page { name: "Shortcuts", icon: '\u{f0634}', all: &[
        s("bind", "Shortcuts", Lines, "bind = keys = what to do. `run` starts any command, `set` changes a setting, nothing after the = takes a shortcut away.\n\
            # bind = super+g = run steam\n# bind = super+f7 = set gaps +4\n# bind = super+f8 = set snow toggle"),
    ]},
    Page { name: "Programs", icon: '\u{f08c6}', all: &[
        s("terminal", "Terminal", Text, ""),
        s("files", "Files", Text, ""),
        s("browser", "Browser", Text, ""),
        s("lock", "Lock screen", Text, ""),
        s("start", "Started with the desktop", Lines, "as many as you like"),
        s("env", "Variables for programs", Lines, "NAME=value"),
        s("on", "When something happens", Lines, "an event and a command: open, close, focus, title, state, move, workspace, mode, lock, unlock, screen, settings, share, quit.\n\
            # The command knows more from RUNEWM_WINDOW, RUNEWM_APP, RUNEWM_TITLE, RUNEWM_WORKSPACE and RUNEWM_MODE.\n\
            # on = open notify-send \"$RUNEWM_APP\" \"$RUNEWM_TITLE\""),
    ]},
];

pub fn find(key: &str) -> Option<&'static Setting> {
    PAGES.iter().flat_map(|p| p.all).find(|s| s.key == key)
}

/// Everything with its default, commented out. `value` tells the defaults, one or many.
pub fn template(value: impl Fn(&str) -> Vec<String>) -> String {
    let mut out = String::from("# RuneWM. Take the # away in front of a line to change it. Saving is enough, it shows right away.\n");
    for page in PAGES {
        out += &format!("\n# ---- {}\n", page.name);
        for s in page.all {
            // the names say more than words
            let note = match s.what {
                Names(names) => [names.join(", "), s.note.into()].into_iter().filter(|n| !n.is_empty()).collect::<Vec<_>>().join("; "),
                What::Number(from, to, ..) if s.note.is_empty() => format!("{from} to {to}"),
                _ => s.note.into(),
            };
            if !note.is_empty() {
                out += &format!("# {note}\n");
            }
            for value in value(s.key) {
                out += &format!("#{} = {value}\n", s.key);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::snap::EDGES;

    #[test]
    fn every_edge_is_there() {
        assert!(EDGES.iter().all(|e| find(&format!("snap_{e}")).is_some()));
        let mut keys: Vec<_> = PAGES.iter().flat_map(|p| p.all).map(|s| s.key).collect();
        let all = keys.len();
        keys.sort();
        keys.dedup();
        assert_eq!(keys.len(), all, "one of them is there twice");
    }
}
