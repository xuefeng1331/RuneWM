//! Symbols come from an icon font. For a desktop that is nothing but text, each of them has a sign in letters too.

use crate::config::named;

named!(Signs { Symbols = "symbols", Letters = "letters" });

/// The symbol, its name in the settings, and one or two letters for it.
const ALL: &[(char, &str, &str)] = &[
    ('\u{efc5}', "memory", "≣"), ('\u{f0004}', "account", "☺"), ('\u{f0019}', "switch-user", "⇄"), ('\u{f003b}', "apps", "▦"), ('\u{f0045}', "down", "↓"), ('\u{f005d}', "up", "↑"), ('\u{f0068}', "looks", "ᛟ"),
    ('\u{f0079}', "battery", "▮▮"), ('\u{f007c}', "battery-low", "▮▯"), ('\u{f007f}', "battery-half", "▮▪"), ('\u{f0083}', "battery-empty", "▯!"),
    ('\u{f0084}', "battery-charging", "▮+"), ('\u{f009a}', "bell", "!"), ('\u{f009b}', "bell-off", "!×"), ('\u{f009e}', "bell-ring", "!!"),
    ('\u{f00af}', "bluetooth", "ᛒ"), ('\u{f00b1}', "bluetooth-on", "ᛒ+"), ('\u{f00b2}', "bluetooth-off", "ᛒ×"), ('\u{f00df}', "brightness", "☼"),
    ('\u{f00ec}', "calculator", "+="), ('\u{f00ed}', "calendar", "▤"), ('\u{f0118}', "share", "◉"), ('\u{f011c}', "phone", "▯"),
    ('\u{f0128}', "chart", "▄█"), ('\u{f012a}', "graph", "╱╲"), ('\u{f012c}', "check", "✓"), ('\u{f0141}', "previous-page", "‹"),
    ('\u{f0142}', "next-page", "›"), ('\u{f014c}', "clipboard", "▤"), ('\u{f0156}', "close", "×"), ('\u{f0169}', "code", "{}"),
    ('\u{f018d}', "terminal", ">_"), ('\u{f018f}', "copy", "::"), ('\u{f0192}', "paste", ":="), ('\u{f01ee}', "mail", "@"),
    ('\u{f0200}', "cable", "<>"), ('\u{f0214}', "file", "▯"), ('\u{f0219}', "document", "≡"), ('\u{f021f}', "file-picture", "▲•"),
    ('\u{f0223}', "file-music", "♪"), ('\u{f022b}', "file-video", "►"), ('\u{f022e}', "file-code", "{}"), ('\u{f024b}', "folder", "▰"),
    ('\u{f0256}', "folder-open", "▱"), ('\u{f0257}', "folder-new", "▱+"), ('\u{f0279}', "list", "≡"), ('\u{f0284}', "text", "Aa"),
    ('\u{f0293}', "fullscreen", "[]"), ('\u{f0297}', "gamepad", "+:"), ('\u{f02ca}', "disk", "◎"), ('\u{f02cb}', "headphones", "()"),
    ('\u{f02dc}', "home", "⌂"), ('\u{f02e9}', "picture", "▲•"), ('\u{f02fd}', "info", "i"), ('\u{f030c}', "keyboard", "kb"),
    ('\u{f0322}', "laptop", "▭"), ('\u{f0337}', "link", "&"), ('\u{f033e}', "lock", "#"), ('\u{f0343}', "log-out", "→"), ('\u{f0349}', "search", "/"),
    ('\u{f0361}', "message", ".."), ('\u{f036c}', "microphone", "♀"), ('\u{f036d}', "microphone-off", "♀×"), ('\u{f0379}', "monitor", "▭"),
    ('\u{f037d}', "mouse", "◖"), ('\u{f0381}', "film", "►"), ('\u{f039a}', "note", "≡"), ('\u{f03cc}', "open", "↗"), ('\u{f03d3}', "package", "▣"),
    ('\u{f03d8}', "colors", "◐"), ('\u{f03e4}', "pause", "||"), ('\u{f03eb}', "pencil", "a_"), ('\u{f0403}', "pin", "▴"), ('\u{f040a}', "play", "►"),
    ('\u{f0425}', "power", "Φ"), ('\u{f042a}', "printer", "▤"), ('\u{f0474}', "school", "∑"), ('\u{f0493}', "settings", "*"),
    ('\u{f0498}', "shield", "▽"), ('\u{f04ad}', "next", "»"), ('\u{f04ae}', "back", "«"), ('\u{f04ba}', "sort", "↕"), ('\u{f04c3}', "speaker", "♪"),
    ('\u{f04c5}', "speed", "◔"), ('\u{f04db}', "stop", "■"), ('\u{f04e2}', "traffic", "↕"), ('\u{f050f}', "temperature", "°"),
    ('\u{f051f}', "timer", "⁞"), ('\u{f0565}', "shield-on", "▼"), ('\u{f056f}', "snapping", "▤"), ('\u{f0570}', "overview", "▦"),
    ('\u{f0574}', "tiles", "▚"), ('\u{f057e}', "volume", "♫"), ('\u{f057f}', "volume-low", "♪."), ('\u{f0580}', "volume-half", "♪"),
    ('\u{f0581}', "volume-none", "·"), ('\u{f0582}', "vpn", "◊"), ('\u{f059f}', "web", "@"), ('\u{f05af}', "maximize", "□"),
    ('\u{f05b0}', "minimize", "_"), ('\u{f05b2}', "windows", "▣"), ('\u{f0735}', "workspace", "→"), ('\u{f05c4}', "archive", "▒"),
    ('\u{f05ca}', "language", "あ"), ('\u{f05cc}', "see-through", "░"), ('\u{f061a}', "chip", "##"), ('\u{f0632}', "caps-lock", "A^"),
    ('\u{f062e}', "control-center", "⌸"), ('\u{f0634}', "shortcuts", "^"), ('\u{f068c}', "force", "†"), ('\u{f06f3}', "network", "┴"), ('\u{f0709}', "restart", "↺"),
    ('\u{f070e}', "animations", "~"), ('\u{f0717}', "snowflake", "*"), ('\u{f072c}', "desktop", "▞"), ('\u{f075a}', "music", "♫"),
    ('\u{f075f}', "mute", "♪×"), ('\u{f08c6}', "app", "▭"), ('\u{f0904}', "sleep", "zz"), ('\u{f091f}', "wifi-weak", "▂"),
    ('\u{f0922}', "wifi-fair", "▂▄"), ('\u{f0925}', "wifi-good", "▄▆"), ('\u{f0928}', "wifi", "▄█"), ('\u{f092d}', "wifi-off", "▂×"),
    ('\u{f092f}', "wifi-none", "··"), ('\u{f0954}', "clock", "◷"), ('\u{f01c8}', "rune", "ᚱ"), ('\u{f0976}', "drawing", "▲•"),
    ('\u{f05b7}', "system", "*"), ('\u{f09a8}', "lines", "≡"), ('\u{f09ed}', "writing", "≡"), ('\u{f09ee}', "file-text", "≡"),
    ('\u{f056e}', "widgets", "▞"), ('\u{f0a79}', "trash-full", "▓"), ('\u{f0a7a}', "trash", "▒"), ('\u{f0bab}', "menus", "≣"),
    ('\u{f0cf8}', "paste-here", ":="), ('\u{f0d90}', "screen-off", "▬"), ('\u{f0e09}', "wallpaper", "▲•"), ('\u{f0e4c}', "not-on-top", "▿"),
    ('\u{f0ee0}', "cpu", "▦"), ('\u{f1294}', "tray", "▿"), ('\u{f1513}', "bar", "▔"), ('\u{f10a9}', "dock", "▂▂"),
    ('\u{f0590}', "weather", "☼"), ('\u{f13ab}', "stopwatch", "◶"), ('\u{f01da}', "downloads", "↓_"),
];

/// The letters for a symbol.
pub fn letters(symbol: char) -> Option<&'static str> {
    ALL.iter().find(|(c, ..)| *c == symbol).map(|(_, _, letters)| *letters)
}

pub fn all() -> impl Iterator<Item = (char, &'static str)> {
    ALL.iter().map(|(c, _, letters)| (*c, *letters))
}

pub fn named_so(name: &str) -> Option<char> {
    ALL.iter().find(|(_, n, _)| *n == name).map(|(c, ..)| *c)
}

pub fn names() -> impl Iterator<Item = &'static str> {
    ALL.iter().map(|(_, name, _)| *name)
}

/// The nine drawings of the power menu, in the order of `menu::Power`: typed with nothing but a keyboard.
pub const TYPED: [&str; 9] = [
    "  .--.  \n  |  |  \n.-'--'-.\n|  ()  |\n'------'",
    ".------.\n|  \\/  |\n|  /\\  |\n'------'\n  _||_  ",
    "  _.._ zZ\n.' .-'z  \n|  |     \n|  '.__. \n '-.__.' ",
    "   |   \n \\ | / \n-- * --\n / | \\ \n   |   ",
    ".-----.  \n|     |  \n|   --+->\n|     |  \n'-----'  ",
    "  .---.  \n /     \\|\n|     --'\n \\     / \n  '---'  ",
    "  ||||  \n.------.\n= BIOS =\n'------'\n  ||||  ",
    "    |    \n .' | '. \n|   |   |\n|       |\n '.___.' ",
    "  .-.    \n (   )-->\n  '-'    \n.'   '<--\n|_____|  ",
];

/// The same with lines that hold together.
pub const LINES: [&str; 9] = [
    " ╭──╮ \n╭┴──┴╮\n│ ▐▌ │\n╰────╯",
    "╭──────╮\n│  ╲╱  │\n│  ╱╲  │\n╰──┴┴──╯",
    "  ╭─╯ z \n ╭╯  z  \n ╰╮   ╭ \n  ╰───╯ ",
    "╲ │ ╱\n─ ╳ ─\n╱ │ ╲",
    "╭───╴  \n│  ╶──►\n│      \n╰───╴  ",
    "╭────╮\n│    ▼\n▲    │\n╰────╯",
    " ┌┴┴┴┴┐ \n╶┤ ▒▒ ├╴\n╶┤ ▒▒ ├╴\n └┬┬┬┬┘ ",
    "   │   \n╭─ │ ─╮\n│  ╵  │\n╰─────╯",
    " ╭─╮   \n ╰─╯ ╶►\n╭───╮  \n│   │◄╴",
];

/// The same as one rune each: protection, day, rest, hail, a journey, the circle of the year, knowledge, the end, a gift.
pub const RUNES: [&str; 9] = ["ᛉ", "ᛞ", "ᛜ", "ᚺ", "ᚱ", "ᛃ", "ᚲ", "ᛇ", "ᚷ"];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_symbol_has_letters() {
        let mut names: Vec<&str> = names().collect();
        names.sort();
        assert!(names.windows(2).all(|w| w[0] != w[1]), "a name is there twice");
        assert!(ALL.iter().all(|(_, _, l)| (1..=2).contains(&crate::text::text_cols(l))));
        // whatever is drawn somewhere in RuneWM is in the table
        for file in std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/src")).unwrap().flatten().map(|f| f.path()).filter(|f| f.is_file() && !f.ends_with("text.rs")) {
            let text = std::fs::read_to_string(&file).unwrap();
            for code in text.split("\\u{").skip(1).filter_map(|t| t.split_once('}')).filter_map(|(code, _)| u32::from_str_radix(code, 16).ok()).filter(|c| *c >= 0xe000) {
                let symbol = char::from_u32(code).unwrap();
                assert!(letters(symbol).is_some(), "{}: {code:x} has no letters", file.display());
            }
        }
    }
}
