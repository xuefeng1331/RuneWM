//! Every setting there is, in one table: the file, the settings window, the wiki and `runewm msg do set` all work from it.

use crate::{
    config::{FirstPage, ImeShows, PocketAt, Align, Degrees, Bar, BarStyle, BarWheel, Countdown, CpuShows, Empty, NotePicture, NoteStyle, GraphStyle, Marker, RamShows, Shows, TitleShows, Behind, Buttons, ButtonsWhen, NoteClick, TitleBold, ShadowOf, PanelFrame, Clicks, ClockStyle, Corner, IconLook, IconOrder, WidgetFrame, Effect, Frame, NewTiles, PLACES, WindowMode, Paper, Side, Switch, Title, Fit, Keep, Inks, Change, PaperOrder, Fall, SavePower, NameAt, Plate, Mark, Arrive, GraphOf, Alone, Beyond, AppIcons, AppOrder, AppsView, HoldScroll, LinesGo, MenuAt, MenuMark, OverviewShows, PowerLook, PowerView, WindowsOf, WindowsView, Pad, PadClick, PadScroll, QuickAt, QuickShow, QuickStyle, FloatPlace, TitleDoes, TitleWheel, ColorAs, TrailWay},
    layout::{MainSide, NewPlace, Tiling},
    control::TileStyle,
    dock::{DockAgain, DockAt, DockHide, DockIcons, DockLook, DockMarks, DockOpen, DockStart},
    signs::Signs,
    gate::Face,
    ways::{Pattern, Travel, Way},
};

/// What a setting can be.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum What {
    Switch,
    Names(&'static [&'static str]),
    /// from, to, one step, and what is counted; after a `|` stands a word for zero
    Number(f32, f32, f32, &'static str),
    /// anything
    Text,
    /// anything, but these are worth a try
    Ideas(&'static [&'static str]),
    /// anything, but most likely something that is on this computer
    Pick(List),
    Colour,
    /// one of the themes, own ones included
    Theme,
    /// what the monitor can do
    Resolution,
    Refresh,
    /// it can be there many times
    Lines,
}

impl What {
    /// Whether anything goes. Everything else is only picked from its list.
    pub fn can_be_written(self) -> bool {
        use List::*;
        !matches!(self, Self::Switch | Self::Names(_) | Self::Theme | Self::Resolution | Self::Refresh | Self::Pick(Fonts | Themes | Cursors | Speakers | Microphones | Photo))
    }
}

/// What there is to pick from, found on the computer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum List {
    Fonts,
    Themes,
    Cursors,
    Sounds,
    Layouts,
    KeyOptions,
    Pictures,
    /// a picture, but none of our drawings; it is chosen in a window of its own
    Photo,
    /// the same for the lock screen
    Locked,
    /// folders with pictures in them
    Folders,
    Terminals,
    Files,
    Browsers,
    Locks,
    Shaders,
    Speakers,
    Microphones,
}

#[derive(Debug, PartialEq)]
pub struct Setting {
    pub key: &'static str,
    pub name: &'static str,
    pub what: What,
    /// one short line for everybody
    pub about: &'static str,
    /// how to write it, for the file and the wiki
    pub note: &'static str,
    /// only shown to runesmiths
    pub expert: bool,
    /// only shown when another setting has one of these values: `key=a|b`, or `key!=a|b`
    pub when: &'static str,
    /// what it means when nothing is set
    pub empty: &'static str,
    /// it isn't in the file, it is how things are right now
    pub live: bool,
}

impl Setting {
    const fn note(self, note: &'static str) -> Self {
        Self { note, ..self }
    }

    const fn expert(self) -> Self {
        Self { expert: true, ..self }
    }

    const fn when(self, when: &'static str) -> Self {
        Self { when, ..self }
    }

    const fn live(self) -> Self {
        Self { live: true, ..self }
    }

    const fn empty(self, empty: &'static str) -> Self {
        Self { empty, ..self }
    }

    /// Whether it has anything to say right now. `value` tells what other settings are.
    pub fn matters(&self, value: impl Fn(&str) -> String) -> bool {
        self.when.split("||").any(|some| some.split('&').all(|when| {
            let (key, all, yes) = match (when.split_once("!="), when.split_once('=')) {
                (Some((key, all)), _) => (key, all, false),
                (_, Some((key, all))) => (key, all, true),
                _ => return true,
            };
            let now = value(key);
            all.split('|').any(|v| v == now) == yes
        }))
    }
}

pub struct Group {
    pub name: &'static str,
    pub all: &'static [Setting],
}

pub struct Page {
    pub name: &'static str,
    pub icon: char,
    pub groups: &'static [Group],
}

impl Page {
    /// Everything on it that is in the file.
    pub fn all(&self) -> impl Iterator<Item = &'static Setting> {
        self.groups.iter().flat_map(|g| g.all).filter(|s| !s.live)
    }
}

const fn s(key: &'static str, name: &'static str, what: What, about: &'static str) -> Setting {
    Setting { key, name, what, about, note: "", expert: false, when: "", empty: "none", live: false }
}

/// Where a part of the bar is.
const fn part(key: &'static str, name: &'static str, about: &'static str) -> Setting {
    s(key, name, Names(PLACES), about).when("bar!=off")
}

/// Whether the control center has a tile.
const fn tile(key: &'static str, name: &'static str, about: &'static str) -> Setting {
    s(key, name, ON, about)
}

const fn widget(key: &'static str, name: &'static str, about: &'static str) -> Setting {
    s(key, name, Ideas(&["off", "topleft", "top", "topright", "left", "middle", "right", "bottomleft", "bottom", "bottomright"]), about)
        .note("off, a corner or a side, or percent from the left and the top such as 20,75. You can also drag it")
}

const fn zoom(key: &'static str, name: &'static str, when: &'static str) -> Setting {
    s(key, name, n(0.5, 4.0, 0.25, "x"), "On top of the size of all widgets").when(when)
}

/// What pushing the pointer into a corner does.
const fn corner(key: &'static str, name: &'static str) -> Setting {
    deed(key, name, "What happens when you push the mouse into this corner")
}

const fn deed(key: &'static str, name: &'static str, help: &'static str) -> Setting {
    s(key, name, Ideas(&["", "overview", "desktop", "windows", "apps", "settings", "lock", "power", "workspace next", "workspace previous", "screenshot"]),
        help).note("anything a shortcut can do, such as desktop, apps or run firefox").empty("nothing")
}

const fn g(name: &'static str, all: &'static [Setting]) -> Group {
    Group { name, all }
}

const fn n(from: f32, to: f32, step: f32, unit: &'static str) -> What {
    What::Number(from, to, step, unit)
}

use What::{Colour, Ideas, Lines, Names, Pick, Refresh, Resolution, Text, Theme};
const ON: What = What::Switch;
const ZONES: What = Ideas(&["0 0 50 100", "50 0 50 100", "0 0 100 50", "0 50 100 50", "0 0 50 50", "50 0 50 50", "0 50 50 50", "50 50 50 50", "0 0 33 100", "25 10 50 80", "maximize", "off"]);
/// the lock screen is RuneWM's own
const OWN_LOCK: &str = "lock=own";
const OWN_ASK: &str = "ask=own";
const SPOTS: &[&str] = &["off", "topleft", "top", "topright", "left", "middle", "right", "bottomleft", "bottom", "bottomright"];
const WHERE: &str = "a corner or a side, or percent from the left and the top such as 50,62";
const MOVES: &str = "animations=on&calm=off";
const OWN_CURVES: What = Ideas(&["", "soft", "0 0 1 1", "0.3 0 0.2 1", "0.34 1.56 0.64 1", "0.68 -0.4 0.3 1.4"]);
const CURVES: What = Ideas(&["soft", "0 0 1 1", "0.3 0 0.2 1", "0.34 1.56 0.64 1", "0.68 -0.4 0.3 1.4"]);
/// a picture of the user's, not a drawing of ours
const OF_PICTURES: &str = "wallpaper!=mountains|aurora|ocean|yggdrasil|stars|runes|plain";
const OF_LETTERS: &str = "wallpaper=mountains|aurora|ocean|yggdrasil|stars|runes|plain||wallpaper_as=letters";
const OF_LETTERSCAPES: &str = "wallpaper!=mountains|aurora|ocean|yggdrasil|stars|runes|plain&wallpaper_as=letters";

pub const PAGES: &[Page] = &[
    // above these is a gallery of whole desktops, see `looks`
    Page { name: "Looks", icon: '\u{f0068}', groups: &[
        g("Putting on a look", &[
            s("look_colors", "Change colors", ON, "The theme, and the letters things are made of as they appear"),
            s("look_wallpaper", "Change wallpaper", ON, "Off keeps your picture, whatever you put on"),
            s("look_snow", "Change snow", ON, "If it snows, and what falls"),
            s("look_sigil", "Change sigil", ON, "Off keeps your name or your sign on the wallpaper"),
            s("look_desktop", "Change icons and widgets", ON, "How they look; their size is always yours"),
            s("look_windows", "Change windows", ON, "Frames, titles, buttons, shadows and gaps"),
            s("look_animations", "Change animations", ON, "How things come, go and move"),
            s("look_bar", "Change bar", ON, "Its style and place, not the parts that are in it"),
            s("look_menus", "Change menus", ON, "The app menu, the power menu and the list of windows"),
        ]),
    ] },
    Page { name: "Theme", icon: '\u{f03d8}', groups: &[
        g("Theme", &[
            s("theme", "Theme", Theme, "All colors of the desktop at once")
                .note("a theme of yours is a file in the folder themes beside this one, with colors like the ones below"),
            s("font", "Font", Pick(List::Fonts), "For everything that RuneWM writes itself").empty("JetBrains Mono")
                .note("a font where all letters are equally wide"),
            s("signs", "Small icons", Names(Signs::NAMES), "In the bar, the menus, the settings and everywhere else"),
            s("sign", "Own small icons", Lines, "The name of one, and one or two letters for it").expert().note("sign = bell ♪"),
            s("letters", "Runeset", Ideas(&["", "01", "雪風月花", "▖▗▘▝▚▞", "+-*/=<>", "·•●○◦", "♠♥♦♣", "░▒▓█"]),
                "The letters that windows and menus are made of as they appear").empty("ᚱᚢᚾᛖᛋ"),
        ]),
        g("Day and night", &[
            s("night_theme", "Night theme", Pick(List::Themes), "Takes turns with the theme of the day, by the clock").empty("as by day"),
            s("night_wallpaper", "Night wallpaper", Pick(List::Pictures), "Takes turns with the wallpaper of the day").empty("as by day"),
            s("night_hours", "Night hours", Ideas(&["19:00-07:00", "18:00-06:00", "22:00-08:00"]), "When the night begins and ends").when("night_theme!=||night_wallpaper!="),
        ]),
        g("All colors at once", &[
            s("theme_match", "Match the wallpaper", ON, "The accent becomes the main color of your picture").when(OF_PICTURES),
            s("theme_hue", "Color shift", n(-180.0, 180.0, 5.0, "°|normal"), "Around the color wheel; warnings stay red"),
            s("theme_strength", "Color strength", n(0.0, 200.0, 5.0, "%"), "0% is grey, 100% is as the theme has them"),
            s("theme_contrast", "Contrast", n(-50.0, 50.0, 5.0, "%|normal"), "More makes text stand out from what is behind it"),
        ]),
        g("Colors", &[
            s("accent", "Accent", Colour, "The active window, buttons and everything that is marked").note("your own colors, on top of the theme"),
            s("accent2", "Second accent", Colour, "The other end of color blends"),
            s("background", "Background", Colour, "The wallpaper behind the letters"),
            s("surface", "Panels", Colour, "The bar, menus and notifications"),
            s("raised", "Buttons", Colour, "Whatever lies on top of a panel").expert(),
            s("line", "Lines", Colour, "Frames of windows that are not active").expert(),
            s("text", "Text", Colour, "Everything there is to read"),
            s("dim", "Quiet text", Colour, "What is less important").expert(),
            s("alert", "Alert", Colour, "Warnings, and the button that closes a window").expert(),
        ]),
    ]},
    Page { name: "Wallpaper", icon: '\u{f0e09}', groups: &[
        g("Wallpaper", &[
            s("wallpaper", "Wallpaper", Pick(List::Pictures), "A drawing made of letters, or a picture of yours")
                .note("mountains, aurora, ocean, yggdrasil, stars, runes, plain, a picture file (needs ImageMagick), or your own art in a .txt file"),
            s("wallpaper_as", "Show pictures as", Names(Paper::NAMES), "Colored letters (ASCII art), or the picture as it is"),
            s("wallpaper_letters", "Picture letters", Ideas(&[" .:-=+*#%@", " ░▒▓█", " .oO0@", " 01", " ᛁᛚᚱᚺᛟ"]), "From the darkest place to the brightest")
                .when(OF_LETTERSCAPES),
            s("wallpaper_size", "Letter size", n(0.5, 8.0, 0.5, "x"), "Small letters show more of a picture, big ones look bolder").when(OF_LETTERS),
            s("wallpaper_fit", "Fit", Names(Fit::NAMES), "Fill leaves no gap, fit shows all of it, center keeps its size").when(OF_PICTURES),
            s("wallpaper_keep", "Keep in view", Names(Keep::NAMES), "The part of a picture that is never cut off").when(OF_PICTURES),
            s("wallpaper_colors", "Picture colors", Names(Inks::NAMES), "Theme paints it in the colors of your theme").when(OF_PICTURES),
            s("wallpaper_dim", "Darken", n(0.0, 100.0, 5.0, "%"), "Makes everything in front of it easier to read"),
            s("wallpaper_moves", "Movement", ON, "Waves roll, the aurora waves and runes rain").when("wallpaper=runes|ocean|aurora&animations=on&calm=off"),
            s("wallpaper_speed", "Movement speed", n(0.1, 10.0, 0.1, "x"), "2 is twice as fast").when("wallpaper=runes|ocean|aurora&animations=on&calm=off&wallpaper_moves=on"),
        ]),
        g("Your pictures", &[
            s("picture", "Your pictures", Lines, "Each of them is one click away from being your wallpaper").note("a path such as ~/Pictures/cat.png, once for each picture"),
            s("picture_folder", "Your folders", Lines, "All kinds of pictures in here can be your wallpaper").note("a path such as ~/Wallpapers, once for each folder"),
        ]),
        g("Taking turns", &[
            s("wallpaper_folder", "Folder", Pick(List::Folders), "The wallpaper goes through the pictures in here").note("a path such as ~/Pictures/Wallpapers"),
            s("wallpaper_every", "Change after", n(0.0, 1440.0, 5.0, "min|never"), "How long each picture of the folder stays").when("wallpaper_folder!="),
            s("wallpaper_order", "Order", Names(PaperOrder::NAMES), "Which picture of the folder is next").when("wallpaper_folder!="),
        ]),
        g("When it changes", &[
            s("wallpaper_change", "Change with", Names(Change::NAMES), "ᚱᚢᚾᛖᛋ writes the new one over the old one").when(MOVES),
            s("wallpaper_from", "Change from", Names(Way::NAMES), "Auto is the middle of the screen").when("animations=on&calm=off&wallpaper_change!=fade|off"),
            s("wallpaper_time", "Time", n(0.0, 10000.0, 100.0, "ms"), "1000 ms are one second").when(MOVES).expert(),
        ]),
        g("Sigil", &[
            s("signature", "Sigil", Ideas(&["", "{user}", "{user}@{host}", "%H:%M", "%A", "ᛉ {user} ᛉ"]), "Your name, your sign, or a clock, on the wallpaper")
                .note("knows {user}, {host}, {up} and the codes of a clock"),
            s("signature_place", "Place", Ideas(&["topleft", "top", "topright", "left", "middle", "right", "bottomleft", "bottom", "bottomright"]), "Where on the wallpaper it is").when("signature!=")
                .note("a corner or a side, or percent from the left and the top such as 20,75"),
            s("signature_size", "Size", n(1.0, 12.0, 0.5, "x"), "1 is as big as normal text").when("signature!="),
            s("signature_colors", "Colors", Text, "One or more, from its first letter to its last").empty("from the theme").when("signature!="),
        ]),
        g("Snow", &[
            s("snow", "Snow", ON, "It snows letters on the wallpaper"),
            s("snow_letters", "Snowflakes", Ideas(&["· + *", "❄ * ·", "✿ ❀ ·", "0 1", "ᚠ ᚱ ᛟ", "♥ ♡ ·"]), "What falls, with a space after each").when("snow=on"),
            s("snow_amount", "Amount", n(0.0, 400.0, 10.0, ""), "On the screen at the same time").when("snow=on"),
            s("snow_speed", "Speed", n(0.1, 10.0, 0.1, "x"), "2 falls twice as fast").when("snow=on"),
            s("snow_size", "Size", n(0.5, 6.0, 0.5, "x"), "1 is as big as normal text").when("snow=on"),
            s("snow_wind", "Wind", n(-400.0, 400.0, 20.0, "px/s|none"), "Below 0 it blows to the left").when("snow=on"),
            s("snow_way", "Direction", Names(Fall::NAMES), "Up looks like sparks or bubbles").when("snow=on"),
            s("snow_colors", "Colors", Text, "One or more, each flake takes one").empty("from the theme").when("snow=on"),
            s("snow_depth", "Depth on windows", n(0.0, 3.0, 0.5, "|none"), "How deep, in letters; it falls off when the window moves").when("snow=on"),
            s("snow_over", "In front of windows", ON, "It also snows there; this keeps the screen busy").when("snow=on"),
        ]),
    ]},
    Page { name: "Desktop", icon: '\u{f072c}', groups: &[
        g("Icons", &[
            s("icons", "Icons", What::Switch, "Your files, folders and apps on the wallpaper"),
            s("icons_look", "Look", Names(IconLook::NAMES), "Drawn with letters, simple symbols, or the usual pictures").when("icons=on")
                .note("pictures need ImageMagick and an icon theme"),
            s("icons_size", "Size", n(24.0, 256.0, 8.0, "px"), "How big each icon is").when("icons=on"),
            s("icons_colors", "Colors", Text, "One or more, from the top of an icon to its bottom").empty("from the theme").when("icons=on&icons_look!=pictures"),
            s("icons_plate", "Background", Names(Plate::NAMES), "A panel or a frame of its own for every icon").when("icons=on"),
            s("icons_mark", "Mark", Names(Mark::NAMES), "For picked icons, and quieter for the one under the mouse").when("icons=on"),
            s("icons_arrive", "Appear with", Names(Arrive::NAMES), "When the last window in front of them is gone").when("icons=on&animations=on"),
            s("icons_open", "Click to open", Names(Clicks::NAMES), "How many clicks it takes to open something").when("icons=on")
                .note("double or single"),
            s("icons_drawings", "Own drawings", Text, "A text file with your own icons made of letters").empty("RuneWM's").when("icons=on&icons_look=letters")
                .note("a path; the wiki shows how such a file looks").expert(),
        ]),
        g("Icon order", &[
            s("icons_order", "Sort by", Names(IconOrder::NAMES), "Own order keeps them where you drag them").when("icons=on"),
            s("icons_folders_first", "Folders first", ON, "Folders stand before everything else").when("icons=on&icons_order!=kind"),
            s("icons_reverse", "Reverse order", ON, "Z before A, old before new, small before big").when("icons=on&icons_order!=own"),
            s("icons_side", "Side", Names(Side::NAMES), "The side of the screen where the icons start").when("icons=on"),
            s("icons_bottom", "From the bottom up", ON, "They begin in the lower corner").when("icons=on"),
            s("icons_rows", "Fill rows first", ON, "Side by side first, and only then below each other").when("icons=on").expert(),
            s("icons_gap", "Gap between icons", n(0.0, 120.0, 4.0, "px"), "0 is as close as their names allow").when("icons=on"),
            s("icons_margin", "Gap to the edge", n(0.0, 400.0, 10.0, "px"), "How far they stay away from the edge of the screen").when("icons=on").expert(),
        ]),
        g("Icon names", &[
            s("icons_names", "Names", ON, "Write the name of each icon").when("icons=on"),
            s("icons_name_at", "Place", Names(NameAt::NAMES), "Beside looks like a list").when("icons=on&icons_names=on"),
            s("icons_name_width", "Line length", n(4.0, 40.0, 1.0, ""), "In letters; longer names go on in the next line").when("icons=on&icons_names=on").expert(),
            s("icons_name_lines", "Lines", n(1.0, 5.0, 1.0, ""), "What doesn't fit ends with three dots").when("icons=on&icons_names=on").expert(),
            s("icons_name_shade", "Shade", ON, "Keeps them readable on any wallpaper").when("icons=on&icons_names=on").expert(),
            s("icons_name_color", "Colors", Text, "One or more, from the first letter to the last").empty("from the theme").when("icons=on&icons_names=on"),
            s("icons_endings", "File endings", ON, "Show the .png in picture.png").when("icons=on&icons_names=on"),
        ]),
        g("On the desktop", &[
            s("icons_home", "Home folder", What::Switch, "Show an icon for your home folder").when("icons=on"),
            s("icons_trash", "Trash", What::Switch, "Drop files on it to throw them away").when("icons=on"),
            s("icons_hidden", "Hidden files", What::Switch, "Show files whose names begin with a dot, too").when("icons=on"),
            s("icons_folder", "Folder", Text, "The folder that is shown on the desktop").empty("Desktop").when("icons=on")
                .note("nothing for the Desktop folder of your system, or a path such as ~/Things"),
        ]),
        g("Widgets", &[
            widget("widget_clock", "Clock", "The time in big letters"),
            widget("widget_calendar", "Calendar", "This month, with today marked"),
            widget("widget_system", "System", "Processor, memory, disk, temperature and network"),
            widget("widget_music", "Music", "What is playing, with buttons"),
            widget("widget_notes", "Notes", "A text of yours, click it to write"),
            widget("widget_picture", "Letterscape", "A small picture made of letters"),
            widget("widget_rune", "Rune of the day", "An old letter, its name and what it stands for"),
            widget("widget_pc", "This PC", "The logo, and what is in your computer"),
            widget("widget_graph", "Graph", "Processor, memory or network over the last minutes"),
            widget("widget_countdown", "Countdown", "The days until something you are waiting for"),
            widget("widget_todo", "To do", "A list to tick off"),
            widget("widget_timer", "Timer", "Some time to work, then a break"),
            widget("widget_weather", "Weather", "Now and the next days, from open-meteo.com"),
            widget("widget_keys", "Shortcuts", "The ones you want to learn"),
        ]),
        g("Widget look", &[
            s("widget_frame", "Frame", Names(WidgetFrame::NAMES), "The same frame as windows, a plain panel, or only the text"),
            s("widget_opacity", "Opacity", n(20.0, 100.0, 5.0, "%"), "Lower lets the wallpaper shine through"),
            s("widget_size", "Size", n(0.5, 4.0, 0.25, "x"), "1 is as big as normal text"),
            s("widget_colors", "Colors", Text, "Two or more, instead of the accents of your theme").empty("from the theme"),
            s("widget_color", "Colors by widget", Lines, "Its name, then its accent, its text, and what is behind").expert()
                .note("widget_color = clock #ff9ec4 #ffffff #201018"),
            s("widget_titles", "Titles", ON, "The name of a widget in its frame").when("widget_frame=frame"),
            s("widget_gap", "Gap between widgets", n(0.0, 200.0, 4.0, "px"), "For those that share a corner").expert(),
            s("widget_margin", "Gap to the edge", n(0.0, 400.0, 4.0, "px"), "How far they stay away from the edge of the screen").expert(),
            s("widget_fixed", "Lock places", What::Switch, "Widgets can't be dragged by accident"),
        ]),
        g("Widget sizes", &[
            zoom("widget_clock_zoom", "Clock", "widget_clock!=off"), zoom("widget_calendar_zoom", "Calendar", "widget_calendar!=off"),
            zoom("widget_system_zoom", "System", "widget_system!=off"), zoom("widget_music_zoom", "Music", "widget_music!=off"),
            zoom("widget_notes_zoom", "Notes", "widget_notes!=off"), zoom("widget_picture_zoom", "Letterscape", "widget_picture!=off"),
            zoom("widget_rune_zoom", "Rune of the day", "widget_rune!=off"), zoom("widget_pc_zoom", "This PC", "widget_pc!=off"),
            zoom("widget_graph_zoom", "Graph", "widget_graph!=off"), zoom("widget_countdown_zoom", "Countdown", "widget_countdown!=off"),
            zoom("widget_todo_zoom", "To do", "widget_todo!=off"), zoom("widget_timer_zoom", "Timer", "widget_timer!=off"),
            zoom("widget_weather_zoom", "Weather", "widget_weather!=off"), zoom("widget_keys_zoom", "Shortcuts", "widget_keys!=off"),
        ]),
        g("Rune, PC, graph and countdown", &[
            s("widget_rune_letter", "Rune", Ideas(&["", "ᚠ", "ᚢ", "ᚦ", "ᚨ", "ᚱ", "ᚲ", "ᚷ", "ᚹ", "ᚺ", "ᚾ", "ᛁ", "ᛃ", "ᛇ", "ᛈ", "ᛉ", "ᛊ", "ᛏ", "ᛒ", "ᛖ", "ᛗ", "ᛚ", "ᛜ", "ᛞ", "ᛟ"]),
                "Always this one").empty("new every day").when("widget_rune!=off"),
            s("widget_rune_size", "Rune height", n(5.0, 40.0, 1.0, "lines"), "How many lines of letters it is made of").when("widget_rune!=off").expert(),
            s("widget_pc_logo", "Logo", ON, "The rune stone beside what is in your computer").when("widget_pc!=off"),
            s("widget_graph_of", "Graph of", Names(GraphOf::NAMES), "What it shows").when("widget_graph!=off"),
            s("widget_graph_width", "Graph width", n(10.0, 120.0, 5.0, ""), "In letters; each is two seconds").when("widget_graph!=off").expert(),
            s("widget_graph_height", "Graph height", n(1.0, 30.0, 1.0, "lines"), "More lines show smaller changes").when("widget_graph!=off").expert(),
            s("widget_countdown_to", "Count down to", Ideas(&["01-01", "12-24", "2027-01-01 00:00"]), "Month and day, or year, month and day").when("widget_countdown!=off")
                .note("a day such as 2027-01-01, or 12-24 for every year; with a time such as 18:00 after it if you want"),
            s("widget_countdown_text", "Countdown text", Text, "Shown below the number of days").when("widget_countdown!=off"),
        ]),
        g("Clock widget", &[
            s("widget_clock_style", "Digits", Names(ClockStyle::NAMES), "What the big digits are made of").when("widget_clock!=off"),
            s("widget_clock_size", "Size", n(1.0, 4.0, 1.0, "x"), "How big the digits are").when("widget_clock!=off&widget_clock_style!=plain|lines|binary"),
            s("widget_clock_letter", "Letter", Ideas(&["█", "▓", "▒", "#", "@", "0", "*", "ᚱ"]), "Blocks are drawn with this letter").when("widget_clock!=off&widget_clock_style=blocks").expert(),
            s("widget_clock_text", "Time", Ideas(&["%H:%M", "%I:%M %p", "%H:%M:%S", "%H.%M"]), "How the time is written").when("widget_clock!=off")
                .note("the codes of strftime, as in clock").expert(),
            s("widget_clock_date", "Date", Ideas(&["%A, %d %B", "%a %d %b", "%d/%m/%Y", "%Y-%m-%d", ""]), "The line below the time").when("widget_clock!=off"),
        ]),
        g("Notes and letterscape", &[
            s("widget_notes_file", "Notes file", Text, "The text file that the notes show").when("widget_notes!=off")
                .note("a path; one without a / at the start is beside the config file").expert(),
            s("widget_picture_file", "Picture", Pick(List::Photo), "The picture that is turned into letters").when("widget_picture!=off")
                .note("a picture file (needs ImageMagick), or your own art in a .txt file"),
            s("widget_picture_size", "Picture height", n(4.0, 50.0, 2.0, "lines"), "How many lines of letters it has").when("widget_picture!=off"),
        ]),
        g("To do, timer, weather, shortcuts", &[
            s("widget_todo_lines", "Longest list", n(3.0, 40.0, 1.0, "lines"), "The rest is counted below").when("widget_todo!=off"),
            s("widget_todo_done", "Done tasks", ON, "They stay until you press [clear done]").when("widget_todo!=off"),
            s("widget_todo_file", "List file", Text, "A text file, or Markdown with - [ ] in front").when("widget_todo!=off")
                .note("a path; one without a / at the start is beside the config file").expert(),
            s("widget_timer_minutes", "Work time", n(1.0, 180.0, 1.0, "min"), "A shortcut can start it, too").when("widget_timer!=off"),
            s("widget_timer_break", "Break time", n(0.0, 60.0, 1.0, "min|none"), "Begins by itself when the time is up").when("widget_timer!=off"),
            s("widget_weather_place", "Place", Text, "A city. Only this name is sent to open-meteo.com").when("widget_weather!=off")
                .note("a city, or two numbers such as 21.03,105.85"),
            s("widget_weather_units", "Degrees", Names(Degrees::NAMES), "Fahrenheit comes with miles").when("widget_weather!=off"),
            s("widget_weather_days", "Days", n(0.0, 6.0, 1.0, "|none"), "A line for each of them").when("widget_weather!=off"),
            s("widget_keys_show", "Shown shortcuts", Text, "What they do, with commas").when("widget_keys!=off").expert()
                .note("the same words as in bind, such as apps, close, workspace 1"),
        ]),
        g("Own widgets", &[
            s("widget", "Own widgets", Lines, "A name, a place, seconds, and a command to show").expert()
                .note("name place seconds command. The place is a corner such as topright, or percent such as 20,75. Colors of the command are shown. A program that never ends can start a new page with a form feed"),
            s("widget_click", "Own clicks", Lines, "The name of a widget, and what a click on it runs").expert(),
        ]),
        g("Screen corners", &[
            corner("corner_topleft", "Top left"), corner("corner_topright", "Top right"),
            corner("corner_bottomleft", "Bottom left"), corner("corner_bottomright", "Bottom right"),
        ]),
    ] },
    Page { name: "Windows", icon: '\u{f05b2}', groups: &[
        g("Windows", &[
            s("window_mode", "Window mode", Names(WindowMode::NAMES), "Tiles share the screen as in Hyprland, free ones as in Windows"),
            s("urgent", "Mark windows that want you", ON, "In their title, in the bar and in the dock"),
            s("hang_after", "Doesn't answer after", n(0.0, 60.0, 1.0, "s|never"), "Then closing a window asks whether to force it").expert(),
        ]),
        g("Tiles", &[
            s("tiling", "Layout", Names(Tiling::NAMES), "How windows share the screen").when("window_mode=tiles"),
            s("main_side", "Main window", Names(MainSide::NAMES), "The others share the rest of the screen").when("window_mode=tiles&tiling=main"),
            s("main_size", "Main window size", n(10.0, 90.0, 5.0, "%"), "Dragging its edge changes it, too").when("window_mode=tiles&tiling=main"),
            s("main_count", "Main windows", n(1.0, 5.0, 1.0, ""), "They share the big part of the screen").when("window_mode=tiles&tiling=main").expert(),
            s("new_tiles", "New windows open", Names(NewTiles::NAMES), "Auto is where there is more room").when("window_mode=tiles&tiling=halves"),
            s("new_place", "New windows go", Names(NewPlace::NAMES), "Their place in the row of windows").when("window_mode=tiles&tiling!=halves"),
            s("tab_width", "Tab width", n(0.0, 80.0, 2.0, "|widest"), "In letters; tabs get narrower when there are many").when("window_mode=tiles&tiling=tabs").expert(),
            s("alone", "Single window", Names(Alone::NAMES), "Only one tile, or a maximized window"),
            s("workspace_tiling", "Layout by workspace", Lines, "The number of a workspace and a layout").expert()
                .note("workspace_tiling = 3 columns"),
        ]),
        g("Frame", &[
            s("frame", "Frame style", Names(Frame::NAMES), "ᚱᚢᚾᛖᛋ uses the letters below").note("own is drawn with the letters in frame_text"),
            s("frame_text", "Runeframe", Ideas(&["╔═╗║╝═╚║", "╭─╮│╯─╰│", "┏━┓┃┛━┗┃", "+-+|+-+|", "/~\\|/~\\|", "████████", "*·*·*·*·", "ᚠ᛫ᚱ᛬ᛟ᛫ᛏ᛬"]),
                "Eight letters, clockwise from the top left corner").when("frame=own|retro"),
            s("border", "Frame width", n(1.0, 4.0, 1.0, "px"), "How thick the line is").when("frame!=own|retro"),
            s("radius", "Round corners", n(0.0, 60.0, 1.0, "px|square"), "How round the corners of windows are").when("frame=round"),
            s("frame_colors", "Frame colors", Ideas(&["", "#ff9ec4 #9fd8ff 45deg", "#f5c2e7 #cba6f7 #89b4fa 90deg", "#ffd166 #ef476f 0deg"]),
                "One to four colors and an angle, for the active window").empty("from the theme")
                .note("such as #ff9ec4 #9fd8ff 45deg"),
            s("frame_colors_inactive", "Frame colors, inactive", Ideas(&["", "#444444", "#44444480"]),
                "The same for windows that are not active").empty("from the theme").expert()
                .note("two more letters make a color see-through, such as #44444480"),
            s("frame_spin", "Runelight", n(0.0, 120.0, 1.0, "s|off"), "Seconds the frame colors take to travel once around"),
        ]),
        g("Gaps", &[
            s("gaps", "Gap between windows", n(0.0, 40.0, 2.0, "px"), "0 puts them side by side"),
            s("gaps_out", "Gap to the edge", n(0.0, 200.0, 2.0, "px"), "On top of the gap between windows"),
        ]),
        g("Title and buttons", &[
            s("title", "Title", Names(Title::NAMES), "Where the name of the window stands"),
            s("title_short", "Short titles", ON, "The page, its site and the browser, without the rest"),
            s("title_text", "Title text", Ideas(&["{title}", "{app}", "« {title} »", "{app} ᛫ {title}", "{ws}:{title}"]),
                "{title}, {app} and {ws} (its workspace) are filled in").when("title!=off").expert(),
            s("title_most", "Longest title", n(0.0, 200.0, 5.0, "|no limit"), "In letters, the rest is cut off").when("title!=off").expert(),
            s("title_bold", "Bold title", Names(TitleBold::NAMES), "Whose name is in thick letters").when("title!=off").expert(),
            s("title_colors", "Title colors", Text, "What is behind the name, and then the name itself").when("title!=off").empty("from the theme").note("#ff9ec4 #1b1016"),
            s("title_colors_inactive", "Title colors, inactive", Text, "The same for all other windows").when("title!=off").empty("from the theme").expert(),
            s("buttons", "Buttons", Names(Buttons::NAMES), "For minimize, maximize and close").when("window_mode=free").note("text shows what is in button_text"),
            s("button_text", "Button letters", Ideas(&["_ + x", "− □ ×", "ᛚ ᛟ ᚷ", "▁ ▢ ✕", "[_] [+] [x]"]),
                "Minimize, maximize and close, with spaces between").when("window_mode=free&buttons=text"),
            s("buttons_side", "Button side", Names(Side::NAMES), "Left is where Macs have them, right is where Windows has them").when("window_mode=free&buttons!=off"),
            s("buttons_shown", "Button order", Ideas(&["", "close", "maximize close", "minimize close", "minimize maximize close", "close minimize maximize"]),
                "From left to right. All three work with the keyboard too").when("window_mode=free&buttons!=off").empty("all"),
            s("buttons_when", "Show buttons on", Names(ButtonsWhen::NAMES), "They stay where they are and can always be clicked").when("window_mode=free&buttons!=off"),
            s("buttons_width", "Button width", n(16.0, 80.0, 2.0, "px"), "A wide one is easier to hit").when("window_mode=free&buttons!=off").expert(),
            s("buttons_colors", "Button colors", Text, "For minimize, maximize and close").when("window_mode=free&buttons!=off").empty("usual").note("#febc2e #28c840 #ff5f57").expert(),
        ]),
        g("Clicks on the title", &[
            s("title_double", "Double click", Names(TitleDoes::NAMES), "The first of them already takes hold of the window").when("title!=off"),
            s("title_middle", "Middle click", Names(TitleDoes::NAMES), "The wheel is also a button").when("title!=off"),
            s("title_right", "Right click", Names(TitleDoes::NAMES), "The menu has everything that can be done with a window").when("title!=off"),
            s("title_wheel", "Wheel", Names(TitleWheel::NAMES), "Turned while the mouse is on a title").when("title!=off"),
        ]),
        g("Floating windows", &[
            s("float_place", "Place", Names(FloatPlace::NAMES), "Dialogs always open over their window"),
            s("float_size", "New window size", n(0.0, 100.0, 5.0, "%|usual"), "Of the screen; the usual is what the app wants"),
            s("drag_opacity", "Opacity while moving", n(20.0, 100.0, 5.0, "%"), "Less than 100% shows what is behind it").expert(),
            s("float_remember", "Remember places", ON, "An app opens where and as big as you closed it"),
        ]),
        g("Pockets", &[
            s("pocket_at", "Place", Names(PocketAt::NAMES), "A pocket hides a window until you press its shortcut"),
            s("pocket_wide", "Width", n(20.0, 100.0, 5.0, "%"), "Of the screen"),
            s("pocket_high", "Height", n(20.0, 100.0, 5.0, "%"), "Of the screen without the bar"),
            s("pocket_away", "Click outside closes it", ON, "The shortcut always does that"),
        ]),
        g("Overview", &[
            s("overview_shows", "Shown as", Names(OverviewShows::NAMES), "Super+O shows all workspaces at once"),
            s("overview_empty", "Empty workspaces", ON, "To put a window there, or to go there"),
            s("overview_paper", "Wallpaper", ON, "In every small workspace and behind them"),
            s("overview_dim", "Darken the wallpaper", n(0.0, 100.0, 5.0, "%"), "So that the small workspaces stand out").when("overview_paper=on").expert(),
            s("overview_gap", "Gap between workspaces", n(0.0, 120.0, 4.0, "px"), "Less space makes them bigger").expert(),
            s("overview_columns", "Columns", n(0.0, 10.0, 1.0, " |auto"), "How many workspaces are in a row").expert(),
            s("overview_time", "Time", n(0.0, 3000.0, 20.0, "ms"), "The way from one workspace to all of them").when("animations=on").expert(),
        ]),
        g("Shadow", &[
            s("shadow", "Shadow size", n(0.0, 100.0, 2.0, "px|none"), "How far the shadow under a window reaches"),
            s("shadow_strength", "Shadow strength", n(0.0, 100.0, 5.0, "%"), "100% is as dark as it gets").when("shadow!=0"),
            s("shadow_of", "Shadow on", Names(ShadowOf::NAMES), "Which windows have one").when("shadow!=0").expert(),
            s("shadow_down", "Shadow down", n(-100.0, 100.0, 5.0, "%|none"), "In parts of its size; less than 0 is up").when("shadow!=0").expert(),
            s("shadow_right", "Shadow right", n(-100.0, 100.0, 5.0, "%|none"), "In parts of its size; less than 0 is to the left").when("shadow!=0").expert(),
            s("shadow_color", "Shadow color", Colour, "Something bright makes windows glow").when("shadow!=0"),
        ]),
        g("See-through windows", &[
            s("opacity", "Opacity", n(20.0, 100.0, 5.0, "%"), "Less than 100% lets the wallpaper shine through"),
            s("opacity_inactive", "Opacity, inactive", n(20.0, 100.0, 5.0, "%"), "The same for windows that are not active"),
            s("darken", "Darken, inactive", n(0.0, 80.0, 5.0, "%|none"), "Makes it easier to see which window is active"),
            s("behind", "Behind windows", Names(Behind::NAMES), "Clear shows what is there, color only the background color").expert(),
            s("popup_blur", "Blur behind game pop-ups", ON, "What lies behind a see-through one is out of focus"),
        ]),
        g("Behavior", &[
            s("follow_mouse", "Mouse picks the window", ON, "The window under the mouse is active, without a click"),
            s("mouse_along", "Mouse follows the window", ON, "It jumps to the window you pick with the keyboard"),
            s("new_focus", "New windows are active", ON, "Off lets you go on typing where you are"),
            s("focus_edge", "After the last window", Names(Beyond::NAMES), "Where the keys for the next window go from there").expert(),
        ]),
    ]},
    Page { name: "Snapping", icon: '\u{f056f}', groups: &[
        g("Snapping", &[
            s("snap", "Snap windows", ON, "Windows take part of the screen when dragged to its edge"),
            s("snap_distance", "Snap distance", n(0.0, 200.0, 2.0, "px|none"), "From how far away a dragged window sticks to an edge").when("snap=on"),
        ]),
        g("Where a window lands", &[
            s("snap_left", "Left edge", ZONES, "When you drag a window there and let go").when("snap=on").note("left, top, width and height in percent; or maximize, or off").expert(),
            s("snap_right", "Right edge", ZONES, "The numbers are left, top, width and height in percent").when("snap=on").expert(),
            s("snap_top", "Top edge", ZONES, "The whole screen, or only a half").when("snap=on").expert(),
            s("snap_bottom", "Bottom edge", ZONES, "Off is safest if your windows often touch it").when("snap=on").expert(),
            s("snap_topleft", "Top left corner", ZONES, "Corners win over edges").when("snap=on").expert(),
            s("snap_topright", "Top right corner", ZONES, "Such as a quarter of the screen").when("snap=on").expert(),
            s("snap_bottomleft", "Bottom left corner", ZONES, "Such as a quarter of the screen").when("snap=on").expert(),
            s("snap_bottomright", "Bottom right corner", ZONES, "Such as a quarter of the screen").when("snap=on").expert(),
        ]),
    ]},
    Page { name: "Animations", icon: '\u{f070e}', groups: &[
        g("Animations", &[
            s("animations", "Animations", ON, "Turn this off and everything happens at once"),
            s("calm", "Calm", ON, "Nothing moves, things only fade in and out").when("animations=on"),
            s("speed", "Speed", n(0.1, 10.0, 0.1, "x"), "2 is twice as fast, 0.5 takes twice as long").when("animations=on"),
        ]),
        g("Windows", &[
            s("open", "Open with", Names(Effect::NAMES), "ᚱᚢᚾᛖᛋ writes the window, letter by letter").when(MOVES),
            s("open_from", "Open from", Names(Way::NAMES), "Auto is the side of the screen where the window is").when(MOVES),
            s("close", "Close with", Names(Effect::NAMES), "ᚱᚢᚾᛖᛋ lets it crumble into letters").when(MOVES),
            s("close_to", "Close to", Names(Way::NAMES), "The last bit of a window is seen there").when(MOVES),
        ]),
        g("Menus and notifications", &[
            s("menu_open", "Menus open with", Names(Effect::OR_SAME), "Also this window, the app list and the power menu").when(MOVES),
            s("menu_close", "Menus close with", Names(Effect::OR_SAME), "How a menu goes away").when(MOVES),
            s("menu_from", "Menus open from", Names(Way::NAMES), "Auto is the side where the button is that opens it").when(MOVES),
            s("menu_lines", "Lines clear with", Names(LinesGo::NAMES), "Such as notifications that you clear").when(MOVES),
            s("notes_open", "Notifications open with", Names(Effect::OR_SAME), "How a new notification comes in").when(MOVES),
            s("notes_close", "Notifications close with", Names(Effect::OR_SAME), "How it goes away").when(MOVES),
            s("notes_from", "Notifications open from", Names(Way::NAMES), "Auto is the side of the screen they are at").when(MOVES),
        ]),
        g("Desktop", &[
            s("welcome", "Log in with", Names(Effect::OR_SAME), "How the desktop opens").when(MOVES),
            s("farewell", "Log out with", Names(Effect::OR_SAME), "How the desktop closes").when(MOVES),
            s("welcome_from", "Begin from", Names(Way::NAMES), "Which part of the screen is first").when(MOVES),
            s("welcome_time", "Time", n(0.0, 3000.0, 20.0, "ms"), "1000 ms are one second").when("animations=on").expert(),
        ]),
        g("Workspaces", &[
            s("switch", "Change with", Names(Switch::NAMES), "How you get from one workspace to the next").when(MOVES),
            s("switch_way", "Direction", Names(Travel::NAMES), "Auto goes the same way as the bar").when("animations=on&calm=off&switch!=fade|off"),
        ]),
        g("ᚱᚢᚾᛖᛋ", &[
            s("runes_pattern", "Pattern", Names(Pattern::NAMES), "How the letters spread over the window").when(MOVES),
            s("runes_colors", "Colors", What::Text, "One or two colors for the letters at the front").empty("from the theme").when(MOVES)
                .note("such as `#ff5f9e #ffd75f`"),
            s("runes_size", "Letter size", n(0.5, 6.0, 0.5, "x"), "1 is as big as the text of RuneWM").when(MOVES),
            s("runes_trail", "Letter time", n(5.0, 90.0, 5.0, "%"), "How long letters stay until the window itself is there").when(MOVES).expert(),
            s("runes_ragged", "Torn edge", n(0.0, 90.0, 2.0, "%"), "0% is a clean edge, a lot looks like dust").when(MOVES).expert(),
            s("runes_shuffle", "Letter changes", n(0.0, 60.0, 2.0, "x|never"), "How often in a second each one turns into another").when(MOVES).expert(),
        ]),
        g("Timing", &[
            s("curve", "Curve", CURVES, "How movements start and stop").when("animations=on")
                .note("soft, or the four numbers of a cubic-bezier; below 0 and above 1 it swings"),
            s("open_time", "Open time", n(0.0, 3000.0, 20.0, "ms"), "1000 ms are one second").when("animations=on").expert(),
            s("close_time", "Close time", n(0.0, 3000.0, 20.0, "ms"), "0 lets windows vanish at once").when("animations=on").expert(),
            s("move_time", "Move time", n(0.0, 3000.0, 20.0, "ms"), "When windows change their place or size").when("animations=on").expert(),
            s("menu_time", "Menu time", n(0.0, 3000.0, 20.0, "ms"), "Menus and notifications; they go a bit faster than they come").when("animations=on").expert(),
            s("switch_time", "Workspace time", n(0.0, 3000.0, 20.0, "ms"), "How long the way to another workspace takes").when("animations=on").expert(),
            s("open_curve", "Open curve", OWN_CURVES, "Only for windows that open").empty("as Curve").when("animations=on").expert(),
            s("close_curve", "Close curve", OWN_CURVES, "Only for windows that close").empty("as Curve").when("animations=on").expert(),
            s("move_curve", "Move curve", OWN_CURVES, "Only for windows that change their place or size").empty("as Curve").when("animations=on").expert(),
            s("switch_curve", "Workspace curve", OWN_CURVES, "Only for the way to another workspace").empty("as Curve").when("animations=on").expert(),
        ]),
        g("Pop and slide", &[
            s("pop_size", "Pop from", n(0.0, 200.0, 2.0, "%"), "Of its size; above 100% it comes down from above").when(MOVES).expert(),
            s("slide_by", "Slide by", n(0.0, 2000.0, 10.0, "px"), "How far away it starts").when(MOVES).expert(),
        ]),
        g("Shaders", &[
            s("effect_shader", "Effect shader", Pick(List::Shaders), "A file, for windows that open or close with shader").expert()
                .note("a file with a shader, for open = own and close = own"),
            s("screen_shader", "Screen shader", Pick(List::Shaders), "A file that the whole screen goes through").expert(),
        ]),
    ]},
    Page { name: "Bar", icon: '\u{f1513}', groups: &[
        g("Bar", &[
            s("bar", "Place", Names(Bar::NAMES), "Where the bar is on the screen"),
            s("bar_style", "Style", Names(BarStyle::NAMES), "Pills float, an island is one pill for everything").when("bar!=off"),
            s("bar_align", "Alignment", Names(Align::NAMES), "Start is the left, or the top on a side").when("bar!=off&bar_length!=100||bar!=off&bar_style=island"),
            s("bar_length", "Length", n(20.0, 100.0, 5.0, "%"), "Of the side of the screen it is on").when("bar!=off"),
            s("bar_height", "Height", n(24.0, 80.0, 2.0, "px"), "At the top or the bottom").when("bar=top|bottom").note("not for the slim one"),
            s("bar_width", "Width", n(44.0, 160.0, 2.0, "px"), "On the left or the right side").when("bar=left|right"),
            s("bar_margin", "Gap to the edge", n(0.0, 100.0, 2.0, "px"), "Lifts the bar off the edges of the screen").when("bar!=off"),
            s("bar_opacity", "Opacity", n(0.0, 100.0, 5.0, "%"), "0% leaves only the text").when("bar!=off"),
            s("bar_hide", "Hide", ON, "It comes when the mouse is at that edge of the screen").when("bar!=off"),
            s("bar_hide_after", "Hide after", n(0.0, 5000.0, 100.0, "ms|at once"), "Once the mouse has left it").when("bar!=off&bar_hide=on").expert(),
        ]),
        g("Look", &[
            s("bar_shows", "Shown as", Names(Shows::NAMES), "Only icons take less room, the rest is in their tips").when("bar!=off"),
            s("bar_tips", "Tips", ON, "Says what a part is when the mouse rests on it").when("bar!=off"),
            s("bar_tips_after", "Tips after", n(0.0, 3000.0, 100.0, "ms|at once"), "How long the mouse has to rest first").when("bar!=off&bar_tips=on").expert(),
            s("bar_icon_size", "Icon size", n(10.0, 40.0, 1.0, "px"), "18 fits the usual bar").when("bar!=off"),
            s("bar_gap", "Gap between parts", n(0.0, 40.0, 1.0, "px"), "0 puts them side by side").when("bar!=off&bar_style=pills|boxes|solid"),
            s("bar_join", "Join small parts", ON, "Those that are only an icon or two letters, side by side").when("bar!=off&bar_style=pills|boxes"),
            s("bar_air", "Gap beside the middle", n(0.0, 20.0, 1.0, "%|none"), "Long names end before they come that close to the clock").when("bar=top|bottom&bar_style!=island").expert(),
            s("bar_pad", "Gap inside parts", n(0.0, 40.0, 1.0, "px|usual"), "Before and after its text; the usual depends on the style").when("bar!=off").expert(),
            s("bar_radius", "Round corners", n(0.0, 40.0, 1.0, "px|square"), "Of the pills, and of what the mouse is on").when("bar!=off&bar_style=pills|solid|island"),
            s("bar_border", "Frame width", n(0.0, 6.0, 1.0, "px|none"), "A line around the pills or the whole bar").when("bar!=off&bar_style=pills|island|solid"),
            s("bar_border_colors", "Frame colors", Text, "Two or more run from one end of the bar to the other").empty("from the theme").when("bar!=off&bar_border!=0").expert(),
            s("bar_colors", "Colors", Text, "Two or more run from one end of the bar to the other").empty("from the theme").when("bar!=off"),
            s("bar_text_colors", "Text colors", Text, "Pick one that can be read on the bar").empty("from the theme").when("bar!=off").expert(),
            s("bar_icon_colors", "Icon colors", Text, "Two or more run from one end of the bar to the other").empty("from the theme").when("bar!=off").expert(),
            s("bar_bold", "Bold text", ON, "Easier to read from far away").when("bar!=off"),
            s("bar_separator", "Between parts", Ideas(&["", "|", "·", "᛫", "/", "»", "::", "✦"]), "A letter or a few").when("bar!=off"),
            s("bar_wheel", "Wheel", Names(BarWheel::NAMES), "On the rest of the bar; workspaces, sound and light have theirs").when("bar!=off"),
        ]),
        g("Inside the parts", &[
            s("apps_icon", "App menu icon", Ideas(&["❄", "ᛟ", "ᚱ", "ᛉ", "λ", "◆", "≡", "MENU", "RUNEWM"]), "One letter, or a word").when("bar!=off&part_apps!=off"),
            s("cpu_shows", "Processor", Names(CpuShows::NAMES), "The graph, the number, or both").when("bar!=off&part_cpu!=off"),
            s("graph_style", "Graph style", Names(GraphStyle::NAMES), "Letters get thicker when there is more to do").when("bar!=off&part_cpu!=off&cpu_shows!=number"),
            s("graph_length", "Graph length", n(5.0, 60.0, 5.0, ""), "Each step is two seconds").when("bar=top|bottom&part_cpu!=off&cpu_shows!=number").expert(),
            s("ram_shows", "Memory", Names(RamShows::NAMES), "In use, in use of all, in percent, or what is left").when("bar!=off&part_ram!=off"),
            s("title_shows", "Title", Names(TitleShows::NAMES), "The title of the window, the name of the app, or both").when("bar=top|bottom&part_title!=off"),
            s("title_length", "Longest title", n(10.0, 200.0, 5.0, ""), "In letters; a longer one is cut").when("bar=top|bottom&part_title!=off").expert(),
        ]),
        g("Workspaces and clock", &[
            s("bar_workspaces", "Workspaces shown", n(1.0, 10.0, 1.0, ""), "The others join when a window is on them").when("bar!=off&workspace_empty!=hidden"),
            s("workspace_marker", "Mark", Names(Marker::NAMES), "For the current workspace; it slides over to the next one").when("bar!=off"),
            s("workspace_colors", "Workspace colors", Text, "The current one, in use, empty, and those that want you").empty("from the theme").when("bar!=off").note("#ff9ec4 #ffffff #5a3a4c").expert(),
            s("workspace_empty", "Empty workspaces", Names(Empty::NAMES), "A dot, their letter, or not there; whole words always show").when("bar!=off&workspace_marker!=dots||bar!=off&workspace_empty=hidden"),
            s("workspace_size", "Workspace width", n(16.0, 80.0, 2.0, "px"), "More is easier to click on").when("bar!=off").expert(),
            s("workspace_letters", "Workspace names", Ideas(&["1234567890", "ᚠᚢᚦᚨᚱᚲᚷᚹᚺᚾ", "一二三四五六七八九十", "ABCDEFGHIJ", "●●●●●●●●●●", "web chat code music"]), "Ten letters, or names with spaces between").when("bar!=off"),
            s("clock", "Clock", Ideas(&["%a %d %b  %H:%M", "%H:%M", "%H:%M:%S", "%I:%M %p", "%A, %d %B  %H:%M", "%d/%m/%Y  %H:%M", "%Y-%m-%d  %H:%M", "ᛏ %H:%M"]),
                "How the bar shows the date and the time").when("bar=top|bottom").note("the same letters as `date` uses"),
            s("clock_side", "Clock on a side", Ideas(&["%H:%M %a %d", "%H %M", "%H:%M", "%I:%M %p", "%H %M %d.%m"]), "Each word is a line of its own").when("bar=left|right"),
            s("sunday", "Weeks begin on Sunday", ON, "In the calendar of the clock"),
            s("ime_shows", "Input method", Names(ImeShows::NAMES), "The button that says how you type now").when("bar!=off&part_ime!=off"),
            s("ime_names", "Own input method names", Text, "What the bar says instead of these letters").note("such as en EN, vi Tiếng Việt").when("bar!=off&part_ime!=off&ime_shows!=icon"),
            s("tray_theme", "Tray icons in one color", ON, "They get the color of the text").when("bar!=off"),
            s("tray_size", "Tray icon size", n(10.0, 40.0, 1.0, "px"), "The icons of the apps in the background").when("bar!=off&part_tray!=off").expert(),
        ]),
        g("Parts", &[
            part("part_apps", "App menu", "Opens the list of all apps"),
            part("part_workspaces", "Workspaces", "Click to go there, or drop a window on one"),
            part("part_title", "Title", "The name of the active window"),
            part("part_windows", "Open windows", "One button for each, as in a taskbar"),
            part("part_clock", "Clock", "Opens a calendar"),
            part("part_media", "Music", "What is playing, with buttons to skip and pause"),
            part("part_cpu", "Processor", "How busy it has been, and how busy it is"),
            part("part_ram", "Memory", "How much of it is in use"),
            part("part_temp", "Temperature", "How warm the processor is"),
            part("part_disk", "Disk", "How much of it is in use"),
            part("part_traffic", "Traffic", "What comes and goes through the network"),
            part("part_tray", "Tray icons", "Of the apps that run in the background"),
            part("part_ime", "Input method", "The language you type in, with Fcitx"),
            part("part_language", "Keyboard layout", "Only shown if you have more than one"),
            part("part_volume", "Sound", "Volume, speakers, and how loud each app is"),
            part("part_mic", "Microphone", "Opens the sound menu, a right click mutes it"),
            part("part_network", "Network", "Wi-Fi, cable and VPN"),
            part("part_bluetooth", "Bluetooth", "Only shown if your computer has it"),
            part("part_brightness", "Brightness", "Of a laptop's screen, change it with the wheel"),
            part("part_battery", "Battery", "Only shown if there is one"),
            part("part_overview", "Overview", "Shows all workspaces at once"),
            part("part_tiling", "Layout", "How the tiles of this workspace share the screen"),
            part("part_notifications", "Notifications", "Everything you may have missed"),
            part("part_window_mode", "Window mode", "Switches between tiles and free windows"),
            part("part_control", "Control center", "Tiles, sliders, music and more in one menu"),
            part("part_settings", "Settings", "Opens this window"),
            part("part_power", "Power", "Lock, log out, restart and shut down"),
        ]),
        g("Order of the parts", &[
            s("bar_left", "Left side", Text, "The parts, one after the other")
                .note("apps, workspaces, title, windows, clock, media, cpu, ram, temp, disk, traffic, tray, ime, language, volume, mic, network,\n\
                # bluetooth, brightness, battery, notifications, window_mode, control, settings, power, sharing, mode, line, and your own from below"),
            s("bar_center", "Middle", Text, "These stay in the middle of the screen"),
            s("bar_right", "Right side", Text, "These end at the right edge"),
        ]),
        g("Single parts", &[
            s("part_icon", "Own icons", Lines, "The name of a part, and one or more letters").expert().note("part_icon = volume ᛒ, or none to have no icon"),
            s("part_text", "Own texts", Lines, "The name of a part, and what it says, with {} for the usual").expert().note("part_text = cpu CPU {}"),
            s("part_color", "Own colors", Lines, "The name of a part, then its icon, its text, what is behind").expert().note("part_color = cpu #ff8899 #ffffff #402030"),
            s("part_click", "Own clicks", Lines, "A part, left, middle, right, up or down, and what a key can do").expert()
                .note("up and down are the wheel. part_click = clock right run kitty -e calcurse"),
        ]),
        g("Own parts", &[
            s("module", "Own parts", Lines, "A name, a number of seconds, and a command whose output is shown").expert()
                .note("a command that keeps running can print a new line whenever it likes. The name goes into bar_left and so on.\n\
                # module = disk 60 df -h --output=avail / | tail -1"),
            s("module_click", "Own part clicks", Lines, "The name of a part, and a command").expert().note("module_click = disk dolphin /"),
        ]),
    ]},
    Page { name: "Dock", icon: '\u{f10a9}', groups: &[
        g("Dock", &[
            s("dock", "Dock", ON, "The apps you need, along one side of the screen"),
            s("dock_items", "Items", Text, "Names with commas. You can also drag things in and out")
                .note("with commas: names of apps, menu, terminal, files, browser, desktop, trash, | for a line, every tile of the control center,\n\
                # and open for the apps that are only there while they are open"),
            s("dock_windows", "Open apps", Names(DockOpen::NAMES), "Those that aren't always in the dock"),
            s("dock_at", "Place", Names(DockAt::NAMES), "The bar can be on the same side"),
            s("dock_align", "Alignment", Names(Align::NAMES), "At one of its ends, or in the middle"),
            s("dock_hide", "Hide", Names(DockHide::NAMES), "It comes back when the mouse touches that side"),
            s("dock_hide_after", "Hide after", n(0.0, 3000.0, 100.0, "ms|at once"), "How long the mouse may be away").when("dock_hide!=never").expert(),
            s("dock_open", "Open with", Names(Effect::OR_SAME), "When you turn it on, and when it comes back").when(MOVES),
            s("dock_close", "Close with", Names(Effect::OR_SAME), "Slide takes it behind the edge of the screen").when(MOVES),
        ]),
        g("Look", &[
            s("dock_icons", "Icons", Names(DockIcons::NAMES), "Typed in colored letters, or as the apps drew them"),
            s("dock_size", "Icon size", n(24.0, 128.0, 4.0, "px"), "Smaller by themselves if there are too many"),
            s("dock_grow", "Grow under the mouse", n(100.0, 250.0, 10.0, "%"), "100% doesn't move at all"),
            s("dock_look", "Background", Names(DockLook::NAMES), "The frame is the one your menus have"),
            s("dock_marks", "Mark", Names(DockMarks::NAMES), "For open apps; the one you are using gets the brighter one"),
            s("dock_names", "Names", ON, "Shown for what is under the mouse"),
            s("dock_counts", "Unread notifications", ON, "How many you missed, in the corner of the icon"),
            s("dock_space", "Gap between icons", n(0.0, 40.0, 2.0, "px"), "From one to the next").expert(),
            s("dock_gap", "Gap to the edge", n(0.0, 80.0, 2.0, "px"), "Between the dock and the side of the screen").expert(),
            s("dock_icon", "Own icons", Lines, "The name of an app, letters, and colors if you like").expert().note("dock_icon = Firefox ᚠ #ff8800"),
        ]),
        g("Clicks", &[
            s("dock_start", "While an app starts", Names(DockStart::NAMES), "Until its window is there"),
            s("dock_again", "Click again", Names(DockAgain::NAMES), "On the app in front; the first click brings it there"),
        ]),
    ]},
    Page { name: "Menus", icon: '\u{f0bab}', groups: &[
        g("All menus", &[
            s("menu_row", "Line height", n(22.0, 80.0, 2.0, "px"), "More room makes lines easier to hit").expert(),
            s("menu_mark", "Mark", Names(MenuMark::NAMES), "What shows the line that Enter would take"),
            s("menu_letter", "Mark letter", Ideas(&["›", "»", ">", "▶", "ᛏ", "ᚱ", "❄", "→", "•"]), "One letter in front of the marked line").when("menu_mark=letter"),
            s("menu_frame", "Frame style", Names(PanelFrame::NAMES), "For menus, notifications and widgets with a frame"),
            s("menu_border", "Frame width", n(1.0, 8.0, 1.0, "px"), "How thick the line is").when("menu_frame=round||menu_frame=square").expert(),
            s("menu_radius", "Round corners", n(0.0, 40.0, 2.0, "px|square"), "How round they are").when("menu_frame=round"),
            s("menu_frame_colors", "Frame colors", Text, "One or more, and the way they go").empty("as windows").note("#ff9ec4 #8be9fd 45deg").expert(),
            s("menu_dim", "Darken the desktop", n(0.0, 95.0, 5.0, "%|none"), "So that the menu stands out"),
        ]),
        g("App menu", &[
            s("apps_view", "Shown as", Names(AppsView::NAMES), "Super+Space, or the first button of the bar"),
            s("apps_icons", "Icons", Names(AppIcons::NAMES), "ᚱᚢᚾᛖᛋ has the first letter of the app as a rune"),
            s("apps_icon_size", "Icon size", n(24.0, 160.0, 4.0, "px"), "In a list they are as big as the line").when("apps_view=grid"),
            s("apps_columns", "Columns", n(2.0, 12.0, 1.0, ""), "How many apps are in a row").when("apps_view=grid").expert(),
            s("apps_rows", "Height", n(3.0, 40.0, 1.0, "lines"), "As long as it fits on the screen").expert(),
            s("apps_width", "Width", n(300.0, 3000.0, 20.0, "px"), "More room for long names, or for bigger icons").expert(),
            s("apps_at", "Place", Names(MenuAt::NAMES), "Where on the screen it opens"),
            s("apps_notes", "App descriptions", ON, "A few words next to the name").when("apps_view=list"),
            s("apps_order", "Sort by", Names(AppOrder::NAMES), "By name, or the ones you need the most first"),
            s("apps_first", "First apps", Text, "They are always at the top; names with commas"),
            s("apps_hidden", "Hidden apps", Text, "They are never shown; names with commas"),
            s("apps_more", "App actions", ON, "Lines of their own, such as a new private window"),
        ]),
        g("Typing in the app menu", &[
            s("apps_sums", "Sums", ON, "Type 12*7 and press Enter to copy the result"),
            s("apps_commands", "Commands", ON, "Begin with > to run anything, such as >htop"),
            s("apps_prompt", "Hint", Ideas(&["", "Type to search", "What now, {user}?", "ᚱᚢᚾ", "%H:%M"]), "Words in the empty field, they go away as you type"),
            s("apps_web", "Web search", Ideas(&["", "https://duckduckgo.com/?q=", "https://www.google.com/search?q=", "https://www.startpage.com/do/search?q=", "https://en.wikipedia.org/w/index.php?search=", "https://wiki.archlinux.org/index.php?search=", "https://www.youtube.com/results?search_query="]),
                "When no app has that name, or after a ?").note("the address of a search, up to where the words go"),
        ]),
        g("Power menu", &[
            s("power_items", "Items", Ideas(&["lock suspend logout restart shutdown", "restart shutdown", "lock user screen suspend hibernate logout restart shutdown", "lock logout restart firmware shutdown"]),
                "In this order").note("some of lock, screen, suspend, hibernate, logout, restart, firmware and shutdown"),
            s("power_view", "Shown as", Names(PowerView::NAMES), "How the choices are shown"),
            s("power_look", "Icons", Names(PowerLook::NAMES), "ᚱᚢᚾᛖᛋ has one big rune for each"),
            s("power_size", "Icon size", n(16.0, 200.0, 2.0, "px"), "Of the big ones, side by side").when("power_view=row"),
            s("power_colors", "Icon colors", Text, "One, or more of them that go from the first to the last").empty("from the theme").note("#ff9ec4 #8be9fd").expert(),
            s("power_columns", "Columns", n(0.0, 8.0, 1.0, "|all"), "The others go to the next line").when("power_view=row").expert(),
            s("power_at", "Place", Names(MenuAt::NAMES), "Where on the screen it opens"),
            s("power_names", "Names", ON, "Below the icons").when("power_view=row"),
            s("power_labels", "Own names", Text, "In the order of the items, with commas between them").note("Lock, Nap, Bye, Again, Off").expert(),
            s("power_title", "Title", Ideas(&["", "See you, {user}", "Good bye", "%H:%M", "On for {up}"]), "Knows {user}, {host}, {up} and the codes of a clock"),
            s("power_ask", "Ask twice", ON, "Log out, restart and shut down need a second press"),
        ]),
        g("Power menu icons", &[
            s("power_lock", "Lock", Text, "Any letters, and \\n where a new line begins").empty("usual").when("power_look=own"),
            s("power_screen", "Screen off", Text, "Shown as big as the others, however many letters it has").empty("usual").when("power_look=own"),
            s("power_suspend", "Suspend", Text, "The computer sleeps, and wakes up fast").empty("usual").when("power_look=own"),
            s("power_hibernate", "Hibernate", Text, "The computer is off, and comes back with everything open").empty("usual").when("power_look=own"),
            s("power_logout", "Log out", Text, "Ends RuneWM").empty("usual").when("power_look=own"),
            s("power_user", "Switch user", Text, "Only there with RuneWM's login screen and two accounts").empty("usual").when("power_look=own"),
            s("power_restart", "Restart", Text, "The computer starts again").empty("usual").when("power_look=own"),
            s("power_firmware", "Firmware", Text, "The settings of the mainboard").empty("usual").when("power_look=own"),
            s("power_shutdown", "Shut down", Text, "The computer is off").empty("usual").when("power_look=own"),
        ]),
        g("Window list", &[
            s("windows_view", "Shown as", Names(WindowsView::NAMES), "Alt+Tab goes through them"),
            s("windows_size", "Picture width", n(120.0, 800.0, 20.0, "px"), "Each one is a small live window").when("windows_view=pictures"),
            s("windows_width", "List width", n(300.0, 3000.0, 20.0, "px"), "More room for long titles").when("windows_view=list").expert(),
            s("windows_of", "Windows shown", Names(WindowsOf::NAMES), "All there are, or those you see"),
            s("windows_at", "Place", Names(&["middle", "top", "bottom", "left", "right"]), "Where on the screen it opens"),
        ]),
        g("Clipboard", &[
            s("clips", "Texts to remember", n(0.0, 200.0, 10.0, "|none"), "For Super+V, until you log out; never what is marked secret"),
            s("clips_rows", "Height", n(3.0, 40.0, 1.0, "lines"), "Delete takes the marked text out of it").when("clips!=0").expert(),
            s("clips_width", "Width", n(300.0, 3000.0, 20.0, "px"), "More room shows more of each text").when("clips!=0").expert(),
            s("clips_at", "Place", Names(&["middle", "top", "bottom", "left", "right"]), "Where on the screen it opens").when("clips!=0"),
        ]),
    ]},
    Page { name: "Control center", icon: '\u{f062e}', groups: &[
        g("Control center", &[
            s("control_shows", "Items", Ideas(&["tiles sliders music notifications buttons", "sliders tiles buttons", "tiles buttons", "music sliders tiles notifications buttons", "buttons tiles sliders music notifications"]),
                "From the top to the bottom, Super+A opens it").note("some of tiles, sliders, music, notifications and buttons"),
            s("control_style", "Tile style", Names(TileStyle::NAMES), "Boxes of letters, filled with color, or only the words"),
            s("control_columns", "Columns", n(1.0, 6.0, 1.0, ""), "More of them make the menu less high"),
            s("control_width", "Width", n(300.0, 1200.0, 20.0, "px"), "More room for long names").expert(),
            s("control_at", "Place", Names(MenuAt::NAMES), "Below its button, or anywhere else"),
            s("control_notes", "Notifications", n(0.0, 10.0, 1.0, "|none"), "The newest ones; fewer if there is no room"),
            s("control_title", "Title", Ideas(&["Control center", "", "Hello, {user}", "%H:%M", "%A, %d %B", "On for {up}"]), "Knows {user}, {host}, {up} and the codes of a clock"),
        ]),
        g("Tiles", &[
            tile("tile_network", "Network", "On and off; its end shows all networks"),
            tile("tile_bluetooth", "Bluetooth", "Only shown if your computer has it"),
            tile("tile_quiet", "Do not disturb", "Notifications wait in the list"),
            tile("tile_night", "Night light", "Warmer colors, now or at your hours"),
            tile("tile_awake", "Stay awake", "No lock and no dark screen while it is on"),
            tile("tile_mode", "Power mode", "Save power, balanced or full speed"),
            tile("tile_saver", "Save power", "Snow and moving wallpapers stand still"),
            tile("tile_snow", "Snow", "Let it snow"),
            tile("tile_animations", "Animations", "Everything moves, or nothing does"),
            tile("tile_windows", "Window mode", "How windows share the screen"),
            tile("tile_sound", "Sound", "Mutes the speakers; its end shows every app"),
            tile("tile_mic", "Microphone", "Mutes the microphone"),
            tile("tile_language", "Keyboard layout", "Only shown if you have more than one layout"),
            tile("tile_ime", "Input method", "The language you type in, with Fcitx"),
            tile("tile_look", "Next look", "Puts on the next whole look"),
            tile("tile_wallpaper", "Next wallpaper", "Only shown if a folder of wallpapers takes turns"),
            tile("tile_screenshot", "Screenshot", "Of a part of the screen"),
            tile("tile_color", "Color picker", "Copies a color from the screen"),
            tile("tile_overview", "Overview", "Shows all workspaces at once"),
            tile("tile_clipboard", "Clipboard", "Only shown if copied texts are remembered"),
            tile("tile_screen", "Screen off", "Until you touch the mouse or a key"),
        ]),
        g("Order, sliders and buttons", &[
            s("control_tiles", "Tile order", Text, "From left to right, then the next line").expert()
                .note("some of network, bluetooth, quiet, night, awake, mode, snow, windows, sound, mic, saver, animations, language, ime,\n\
                # look, wallpaper, screenshot, color, overview, clipboard, screen, settings, lock, power, and your own from below"),
            s("control_sliders", "Sliders", Ideas(&["volume mic brightness", "volume", "volume brightness", "brightness volume mic", "volume mic"]), "Only those your computer has are shown").note("some of volume, mic and brightness"),
            s("control_buttons", "Buttons", Ideas(&["settings lock power", "lock power", "settings screenshot lock power", "color screenshot clipboard overview", "settings lock screen power"]), "The last row; everything that can be a tile").note("the same words as in control_tiles"),
        ]),
        g("Own tiles", &[
            s("tile", "Own tiles", Lines, "A name, one letter, and what a key can do").expert()
                .note("tile = Steam ᛋ run steam. A _ in the name is a space. With set and toggle it shows what is on"),
        ]),
    ]},
    Page { name: "Account", icon: '\u{f0004}', groups: &[
        g("You", &[
            s("account_name", "Name", Text, "Other programs and the login screen use it, too").live(),
            s("nickname", "Nickname", Text, "What RuneWM calls you, such as on the lock screen").empty("your name"),
            s("account_picture", "Picture", Pick(List::Photo), "Stands for you when you log in or unlock").empty("your rune").live(),
        ]),
        g("Logging in", &[
            s("login_screen", "Login screen", ON, "RuneWM's own, from the next start on. Off brings back the other").live(),
            s("login_look", "Look", Names(&["usual", "mine"]), "Yours is what your desktop looks like now").live(),
            s("auto_login", "Log in without a password", ON, "Whoever turns the computer on is in, so better only at home").live(),
        ]),
    ]},
    Page { name: "Lock screen", icon: '\u{f033e}', groups: &[
        g("Lock screen", &[
            s("lock", "Lock screen", Pick(List::Locks), "Super+L starts it. RuneWM has one of its own"),
            s("lock_after", "Lock after", n(0.0, 1440.0, 1.0, "min|never"), "Minutes without a key or the mouse. Films don't count"),
            s("lock_grace", "No password for", n(0.0, 120.0, 5.0, "s|none"), "When it locked by itself and you come right back").when("lock=own&lock_after!=0"),
            s("lock_off", "Screen off after", n(0.0, 60.0, 1.0, "min|usual"), "While it is locked; nobody is there anyway"),
            s("lock_sleep", "Lock before sleep", ON, "So it is locked when you open the lid again"),
        ]),
        g("Look", &[
            s("lock_wallpaper", "Wallpaper", Pick(List::Locked), "The one of the desktop, or another one just for this").when(OWN_LOCK),
            s("lock_dim", "Darken", n(0.0, 100.0, 5.0, "%"), "So the letters in front stand out").when(OWN_LOCK),
            s("lock_place", "Place", Ideas(SPOTS.split_at(1).1), "Where on the screen the password is").when(OWN_LOCK).note(WHERE),
            s("lock_face", "Picture", Names(Face::NAMES), "Your picture from the accounts, or the rune of your name").when(OWN_LOCK),
            s("lock_text", "Text", Ideas(&["", "Welcome back", "On for {up}", "{host}", "ᚹᛖᛚᚲᛟᛗᛖ"]), "Knows {user}, {host}, {up} and the codes of a clock").when(OWN_LOCK),
            s("lock_title", "Title", Ideas(&["", "{host}", "ᚱᚢᚾᛖ", "Speak, friend, and enter"]), "On the frame, like the title of a window").when(OWN_LOCK).expert(),
            s("lock_power", "Power buttons", ON, "Sleep, restart and shut down, below the password").when(OWN_LOCK),
        ]),
        g("Password", &[
            s("lock_mask", "Password letters", Ideas(&["runes", "•", "*", "█", "ᚠᚢᚦᚨᚱᚲ", "nothing"]), "Random runes, or your own letters. None hides its length, too").when(OWN_LOCK),
        ]),
        g("Clock", &[
            s("lock_clock_place", "Place", Ideas(SPOTS), "Where it stands, or off").when(OWN_LOCK).note(WHERE),
            s("lock_clock", "Digits", Names(ClockStyle::NAMES), "What the time is made of").when("lock=own&lock_clock_place!=off"),
            s("lock_clock_size", "Size", n(1.0, 4.0, 1.0, "x"), "It gets smaller by itself where there is no room").when("lock=own&lock_clock_place!=off&lock_clock=blocks|digits|runes"),
            s("lock_clock_text", "Time", Ideas(&["%H:%M", "%H:%M:%S", "%I:%M"]), "The codes of a clock").when("lock=own&lock_clock_place!=off").expert(),
            s("lock_clock_date", "Date", Ideas(&["", "%A, %d %B", "%A", "%d.%m.%Y", "Week %V"]), "Stands below the time").when("lock=own&lock_clock_place!=off"),
        ]),
        g("Password prompt", &[
            s("ask", "Asked by", Names(crate::asks::Asker::NAMES), "RuneWM itself, or another program such as KDE's"),
            s("ask_place", "Place", Ideas(SPOTS.split_at(1).1), "Where on the screen the window is").when(OWN_ASK).note(WHERE),
            s("ask_dim", "Darken the desktop", n(0.0, 100.0, 5.0, "%"), "So nothing takes your eyes off the question").when(OWN_ASK),
            s("ask_sign", "Sign", Ideas(&["ᛉ", "ᚦ", "ᚱ", "\u{f033e}", ""]), "A rune, a symbol or a word. The usual one stands for protection").when(OWN_ASK),
            s("ask_title", "Title", Ideas(&["", "Who goes there?", "ᛉ", "{host}"]), "On the frame, like the title of a window").when(OWN_ASK).expert(),
            s("ask_open", "Open with", Names(Effect::OR_SAME), "How the window opens").when("ask=own&animations=on&calm=off").expert(),
            s("ask_close", "Close with", Names(Effect::OR_SAME), "How the window closes").when("ask=own&animations=on&calm=off").expert(),
        ]),
        g("Animation", &[
            s("lock_open", "Lock with", Names(Effect::OR_SAME), "How it covers the desktop").when("lock=own&animations=on&calm=off"),
            s("lock_close", "Unlock with", Names(Effect::OR_SAME), "What the right password does").when("lock=own&animations=on&calm=off"),
            s("lock_from", "Begin from", Names(Way::NAMES), "Which part of the screen is first").when("lock=own&animations=on&calm=off"),
            s("lock_time", "Time", n(0.0, 3000.0, 20.0, "ms"), "1000 ms are one second").when("lock=own&animations=on&calm=off").expert(),
        ]),
    ]},
    Page { name: "Screen", icon: '\u{f0379}', groups: &[
        g("Screen", &[
            s("resolution", "Resolution", Resolution, "How many pixels the screen shows").note("best, or a size such as 1920x1080"),
            s("refresh", "Refresh rate", Refresh, "New pictures per second; more looks smoother").note("best, or a number of hertz"),
            s("scale", "Size of everything", n(0.5, 4.0, 0.05, "x"), "2 makes text and windows twice as big"),
            s("rotate", "Rotation", Names(&["0", "90", "180", "270"]), "For a screen that stands on its side"),
        ]),
        g("Light", &[
            s("brightness", "Brightness", n(10.0, 100.0, 5.0, "%"), "Lower is easier on the eyes at night"),
            s("night", "Night light", Ideas(&["off", "on", "20:00-07:00", "22:00-06:00"]), "Less blue light in the evening, easier on the eyes")
                .note("on, off, or a time such as 20:00-07:00"),
            s("warmth", "Warmth", n(1000.0, 6500.0, 100.0, "K"), "Lower is warmer; a light bulb has about 2700 K").when("night!=off"),
        ]),
        g("Power", &[
            s("screen_off", "Screen off after", n(0.0, 1440.0, 1.0, "min|never"), "Films and games keep it on"),
            s("suspend_after", "Sleep after", n(0.0, 1440.0, 5.0, "min|never"), "The computer sleeps until you wake it"),
            s("save_power", "Save power", Names(SavePower::NAMES), "Snow, moving wallpapers and the light on frames stand still"),
        ]),
        g("Magnifier", &[
            s("zoom_step", "Zoom step", n(5.0, 200.0, 5.0, "%"), "Hold Super and Ctrl and turn the wheel, or press Super and =").expert(),
            s("zoom_most", "Largest zoom", n(2.0, 30.0, 1.0, "x"), "It doesn't get closer than this").expert(),
            s("zoom_sharp", "Sharp pixels", ON, "Off makes them soft, which is nicer for pictures").expert(),
        ]),
        g("Color picker", &[
            s("pick_as", "Copy colors as", Names(ColorAs::NAMES), "Press Super+Shift+C and click on any color on the screen"),
        ]),
        g("Screenshots", &[
            s("shots_save", "Save", ON, "As a file, in the folder below"),
            s("shots_folder", "Folder", Text, "It is made if it isn't there yet").note("a path such as ~/Pictures/Shots").empty("Pictures/Screenshots").when("shots_save=on"),
            s("shots_name", "File name", Ideas(&["%Y-%m-%d_%H-%M-%S", "Screenshot %d-%m-%Y %H.%M.%S", "shot-%s"]), "Letters after a % stand for the date and the time").when("shots_save=on")
                .note("as for the program date").expert(),
            s("shots_copy", "Copy", ON, "So you can paste them right away"),
            s("shots_pointer", "Pointer", ON, "The arrow of the mouse is in the picture, too"),
            s("shots_delay", "Wait before", n(0.0, 30.0, 1.0, "s|none"), "Time to open a menu that should be in the picture"),
            s("shots_note", "Notification", ON, "With the name of the file, when it is done"),
            s("shots_then", "Open with", Ideas(&["", "satty -f", "swappy -f", "gimp"]), "A program to draw on it, right after it was taken").expert(),
        ]),
    ]},
    Page { name: "Sound", icon: '\u{f057e}', groups: &[
        g("Speakers", &[
            s("speakers", "Speakers", Pick(List::Speakers), "Where the sound comes out").live(),
            s("speakers_volume", "Volume", n(0.0, 100.0, 5.0, "%|silent"), "The volume keys change it too").live(),
            s("volume_most", "Highest volume", n(20.0, 150.0, 5.0, "%"), "The keys and the wheel stop here; over 100 can sound bad"),
        ]),
        g("Microphone", &[
            s("microphone", "Microphone", Pick(List::Microphones), "What programs listen to").live(),
            s("microphone_volume", "Microphone volume", n(0.0, 100.0, 5.0, "%|silent"), "How loud others hear you").live(),
        ]),
        g("Desktop sounds", &[
            s("sound_note", "Notification", Pick(List::Sounds), "Not while you don't want to be disturbed").note("the name of a sound in ~/.local/share/sounds, or a path"),
            s("sound_warning", "Warning", Pick(List::Sounds), "Such as an empty battery").note("a name or a path"),
            s("sound_shot", "Screenshot", Pick(List::Sounds), "Like the click of a camera").note("a name or a path"),
            s("sound_volume", "Volume change", Pick(List::Sounds), "So you hear how loud it is now").note("a name or a path"),
            s("sound_welcome", "Login", Pick(List::Sounds), "When the desktop is ready").note("a name or a path"),
            s("sounds_loud", "Volume", n(5.0, 100.0, 5.0, "%"), "Compared to everything else"),
        ]),
    ] },
    Page { name: "Notifications", icon: '\u{f009a}', groups: &[
        g("Notifications", &[
            s("notes", "Place", Names(Corner::NAMES), "Where notifications show up"),
            s("notes_style", "Style", Names(NoteStyle::NAMES), "A line has everything side by side, and cuts what is too long"),
            s("notes_width", "Width", n(240.0, 1000.0, 20.0, "px"), "More fits on a wide one"),
            s("notes_lines", "Lines", n(1.0, 20.0, 1.0, ""), "Longer messages are cut").when("notes_style!=line"),
            s("notes_picture", "Picture", Names(NotePicture::NAMES), "The icon or the photo that comes with a message"),
            s("notes_newest_first", "Newest first", ON, "Or a new one comes after those that are there"),
            s("notes_click", "Click", Names(NoteClick::NAMES), "Opens what it is about, or only takes it away"),
            s("notes_colors", "Colors", Text, "Of the name of the app, and of a warning").empty("from the theme").note("#ff9ec4 #ff6b6b").expert(),
            s("notes_most", "Most at once", n(1.0, 20.0, 1.0, ""), "The oldest one makes room for a new one").expert(),
            s("notes_group", "One for each app", ON, "A new message takes the place of the last one of that app"),
            s("notes_gap", "Gap between notifications", n(0.0, 60.0, 2.0, "px|as windows"), "From one notification to the next").expert(),
            s("notes_margin", "Gap to the edge", n(0.0, 200.0, 4.0, "px|as windows"), "From the side of the screen, and from the bar").expert(),
        ]),
        g("Time", &[
            s("notes_time", "Time", n(1.0, 120.0, 1.0, "s"), "How long one stays, unless the program wants something else"),
            s("notes_own_time", "Programs choose the time", ON, "Off treats all of them the same").expert(),
            s("notes_warn_time", "Warning time", n(0.0, 600.0, 10.0, "s|always"), "Things that can't wait, such as an empty battery"),
            s("notes_wait", "Wait while you read", ON, "They stay as long as the mouse is on one"),
            s("notes_countdown", "Countdown", Names(Countdown::NAMES), "A line that gets shorter, or letters that run out"),
        ]),
        g("Quick display", &[
            s("quick", "Quick display", Names(QuickShow::NAMES), "After a key for the volume or the light, for a moment"),
            s("quick_for", "Shown for", Text, "Volume, mic, brightness, language, caps and workspace").when("quick!=off")
                .note("some of the words volume, mic, brightness, language, caps and workspace").expert(),
            s("quick_at", "Place", Names(QuickAt::NAMES), "It stands upright at the left and at the right").when("quick!=off"),
            s("quick_style", "Style", Names(QuickStyle::NAMES), "Runes light up one after the other").when("quick!=off"),
            s("quick_letters", "Letters", Ideas(&["█░", "▮▯", "●○", "■□", "◆◇", "=-", "#."]), "A full one, and an empty one").when("quick!=off&quick_style=blocks"),
            s("quick_length", "Length", n(6.0, 60.0, 2.0, ""), "In letters").when("quick!=off&quick_style!=number").expert(),
            s("quick_words", "Number", ON, "Such as 45%").when("quick!=off&quick_style!=number"),
            s("quick_colors", "Colors", Text, "From its beginning to its end").empty("from the theme").when("quick!=off&quick_style!=number").expert(),
            s("quick_time", "Time", n(0.5, 10.0, 0.5, "s"), "How long it stays; every key starts it again").when("quick!=off"),
        ]),
        g("Do not disturb", &[
            s("quiet", "Do not disturb", ON, "Only warnings come through"),
            s("quiet_hours", "Hours", Ideas(&["off", "22:00-07:00", "23:00-08:00", "08:00-17:00"]), "Quiet between these times")
                .note("off, on, or a time such as 22:00-07:00"),
            s("quiet_fullscreen", "In fullscreen", ON, "Nothing pops up over a game or a film"),
            s("quiet_apps", "Silent apps", Text, "Their names, with commas; you still find them in the bar"),
        ]),
    ]},
    Page { name: "Mouse", icon: '\u{f037d}', groups: &[
        g("Mouse", &[
            s("mouse_speed", "Pointer speed", n(-1.0, 1.0, 0.05, "|normal"), "From -1, very slow, to 1, very fast"),
            s("mouse_accel", "Acceleration", ON, "Quick moves go further; many players turn it off"),
            s("left_handed", "Left-handed", ON, "Swaps the left and the right button"),
            s("scroll_speed", "Scroll speed", n(0.1, 10.0, 0.1, "x"), "2 scrolls twice as far"),
            s("natural_scroll", "Natural scrolling", ON, "The page follows your finger, as on a phone"),
            s("middle_click", "Middle click with both buttons", ON, "For a mouse without a wheel to press"),
            s("scroll_button", "Scroll with a button", Names(HoldScroll::NAMES), "Move the mouse to scroll while you hold it"),
        ]),
        g("Touchpad", &[
            s("touchpad", "Touchpad", Names(Pad::NAMES), "It can rest while a mouse is plugged in"),
            s("touchpad_speed", "Pointer speed", n(-1.0, 1.0, 0.05, "|normal"), "From -1, very slow, to 1, very fast"),
            s("touchpad_scroll", "Scroll speed", n(0.1, 10.0, 0.1, "x"), "2 scrolls twice as far"),
            s("touchpad_scroll_with", "Scroll with", Names(PadScroll::NAMES), "Two fingers anywhere, or one along the right edge"),
            s("touchpad_tap", "Tap to click", ON, "A tap is a click, a tap with two fingers a right click"),
            s("touchpad_natural", "Natural scrolling", ON, "The page follows your fingers, as on a phone"),
            s("touchpad_typing", "Rest while typing", ON, "So the hand on it does nothing by accident"),
            s("touchpad_click", "Right click with", Names(PadClick::NAMES), "For touchpads that can be pressed down"),
            s("touchpad_drag", "Tap and drag", ON, "Tap twice, stay on it the second time, and move").when("touchpad_tap=on"),
            s("touchpad_drag_lock", "Keep dragging", ON, "Lift the finger for a moment without dropping it").when("touchpad_tap=on&touchpad_drag=on"),
        ]),
        g("Swipes with three fingers", &[
            deed("swipe3_left", "Left", "Three fingers on the touchpad, moved to the left"),
            deed("swipe3_right", "Right", "Three fingers on the touchpad, moved to the right"),
            deed("swipe3_up", "Up", "Three fingers on the touchpad, moved up"),
            deed("swipe3_down", "Down", "Three fingers on the touchpad, moved down"),
        ]),
        g("Swipes with four fingers", &[
            deed("swipe4_left", "Left", "Four fingers on the touchpad, moved to the left"),
            deed("swipe4_right", "Right", "Four fingers on the touchpad, moved to the right"),
            deed("swipe4_up", "Up", "Four fingers on the touchpad, moved up"),
            deed("swipe4_down", "Down", "Four fingers on the touchpad, moved down"),
            s("swipe_length", "Swipe length", n(20.0, 600.0, 10.0, "px"), "How far your fingers go until it counts").expert(),
        ]),
        g("Pointer", &[
            s("cursor", "Theme", Pick(List::Cursors), "What the mouse pointer looks like"),
            s("cursor_size", "Size", n(8.0, 256.0, 4.0, "px"), "Bigger is easier to find"),
            s("cursor_hide", "Hide after", n(0.0, 600.0, 1.0, "s|never"), "Until the mouse moves again"),
            s("cursor_shake", "Shake to find it", n(0.0, 10.0, 1.0, "x|off"), "Shake the mouse and the pointer is this much bigger").when("animations=on||cursor_shake!=0"),
        ]),
        g("Rune trail", &[
            s("cursor_trail", "Letters", Ideas(&["", "ᚠᚢᚦᚨᚱᚲ", "❄ * ·", "✦ ✧ ·", "♥ ♡", "01"]), "They fade away, and games and films don't get them"),
            s("cursor_trail_way", "Movement", Names(TrailWay::NAMES), "What each letter does after the pointer has left it").when("cursor_trail!="),
            s("cursor_trail_size", "Letter size", n(0.5, 4.0, 0.5, "x"), "1 is as big as normal text").when("cursor_trail!=").expert(),
            s("cursor_trail_colors", "Colors", Text, "One or more, each letter takes one").empty("from the theme").when("cursor_trail!=").expert(),
            s("cursor_trail_time", "Time", n(100.0, 5000.0, 100.0, "ms"), "Until a letter is gone").when("cursor_trail!=").expert(),
        ]),
    ]},
    Page { name: "Keyboard", icon: '\u{f030c}', groups: &[
        g("Keyboard", &[
            s("keyboard", "Layout", Pick(List::Layouts), "Type two with a comma to have both, such as us,vn").note("one or more, such as us,vn"),
            s("keyboard_options", "Special keys", Pick(List::KeyOptions), "What Caps Lock does, or which keys change the layout")
                .note("options of XKB, such as caps:escape,grp:alt_shift_toggle"),
            s("numlock", "Num Lock", ON, "The number block types numbers right away"),
            s("repeat_delay", "Repeat after", n(100.0, 2000.0, 25.0, "ms"), "How long a key is held down before it repeats"),
            s("repeat_rate", "Repeat speed", n(1.0, 200.0, 5.0, "/s"), "Letters per second while a key is held down"),
        ]),
    ]},
    Page { name: "Shortcuts", icon: '\u{f0634}', groups: &[
        g("Shortcuts", &[
            s("bind", "Shortcuts", Lines, "Click the keys to change them")
                .note("bind = keys = what to do. `run` starts any command, `set` changes a setting, nothing after the = takes a shortcut away.\n\
                # bind = super+g = run steam\n# bind = super+f7 = set gaps +4\n# bind = super+f8 = set snow toggle"),
        ]),
    ]},
    Page { name: "Programs", icon: '\u{f08c6}', groups: &[
        g("Your programs", &[
            s("terminal", "Terminal", Pick(List::Terminals), "Super+Enter opens it"),
            s("browser", "Browser", Pick(List::Browsers), "Super+W opens it"),
            s("files", "File manager", Pick(List::Files), "Super+E opens it"),
        ]),
        g("Start with the desktop", &[
            s("start", "Own programs", Lines, "They start together with RuneWM").note("as many as you like"),
            s("start_apps", "Apps that ask for it", ON, "Such as a chat with \"start at login\" turned on"),
        ]),
        g("Sandbox", &[
            s("trusted_apps", "Trusted Flatpaks", Text, "They may take pictures of the screen and type; names with commas").expert(),
        ]),
        g("Variables", &[
            s("env", "Variables", Lines, "NAME=value, for everything that is started from here").expert().note("such as EDITOR=nano"),
        ]),
        g("Events", &[
            s("on", "Events", Lines, "An event and a command").expert()
                .note("the events are open, close, focus, title, state, move, workspace, mode, lock, unlock, screen, settings, share and quit.\n\
                # The command knows more from RUNEWM_WINDOW, RUNEWM_APP, RUNEWM_TITLE, RUNEWM_WORKSPACE and RUNEWM_MODE.\n\
                # on = open notify-send \"$RUNEWM_APP\" \"$RUNEWM_TITLE\""),
        ]),
    ]},
    Page { name: "Rules", icon: '\u{f0279}', groups: &[
        g("Rules for windows", &[
            s("rule", "Rules", Lines, "What happens to the windows of a program as they open")
                .note("first whose they are, then what happens. app: and title: look for a part of the name.\n\
                # float, tile, top (over everything), maximize, fullscreen, workspace 3, stay (don't go there with it),\n\
                # size 800 600 or size 50% 50%, at 100 100 or at 10% 10%, opacity 90, and settings such as frame=double\n\
                # rule = app:mpv title:\"my film\" float top size 40% 40% at 58% 56%").expert(),
        ]),
    ]},
    Page { name: "System", icon: '\u{f02fd}', groups: &[
        g("This window", &[
            s("settings_width", "Width", n(800.0, 3000.0, 20.0, "px"), "As far as the screen has room").expert(),
            s("settings_height", "Height", n(480.0, 2000.0, 20.0, "px"), "A higher one shows more lines at once").expert(),
            s("settings_page", "Open on", Names(FirstPage::NAMES), "The first page, or the one you were on"),
            s("descriptions", "Descriptions", ON, "These lines under the settings"),
            s("runesmith", "Runesmith", ON, "Shows the settings for people who forge their own desktop"),
        ]),
    ]},
];

pub fn all() -> impl Iterator<Item = &'static Setting> {
    PAGES.iter().flat_map(|p| p.all())
}

pub fn find(key: &str) -> Option<&'static Setting> {
    all().find(|s| s.key == key)
}

/// RuneWM's own way of doing something, wherever it can be chosen.
pub const RUNES: &str = "ᚱᚢᚾᛖᛋ";

/// A word for a value that doesn't say enough by itself. The same thing has the same word everywhere.
pub fn word(key: &str, value: &str) -> Option<&'static str> {
    Some(match (key, value) {
        ("rotate", "0") => "normal",
        ("rotate", "90") => "right",
        ("rotate", "180") => "upside down",
        ("rotate", "270") => "left",
        ("ask", "own") => "RuneWM",
        ("frame" | "menu_frame", "own") => RUNES,
        ("open" | "close" | "menu_open" | "menu_close" | "notes_open" | "notes_close" | "lock_open" | "lock_close" | "ask_open" | "ask_close" | "dock_open" | "dock_close" | "welcome" | "farewell", "own") => "shader",
        ("menu_lines", "crumble") => RUNES,
        ("ask_open" | "ask_close" | "dock_open" | "dock_close", "same") => "as menus",
        ("alone", "same") => "as others",
        ("login_look", "mine") => "yours",
        ("login_look", "older") => "yours, older",
        ("pick_as", "hex") => "#ff9ec4",
        ("pick_as", "plain") => "ff9ec4",
        ("pick_as", "rgb") => "rgb(255, 158, 196)",
        ("pick_as", "hsl") => "hsl(336, 100%, 81%)",
        ("float_place", "room") => "free room",
        ("settings_page", "first") => "first page",
        ("settings_page", "last") => "last page",
        ("title_double" | "title_middle" | "title_right", "top") => "keep on top",
        ("icons_order", "own") => "own order",
        ("icons_open", "double") => "double click",
        ("icons_open", "single") => "one click",
        ("dock_windows", "here") | ("windows_of", "workspace") => "this workspace",
        ("title_bold" | "buttons_when", "always") => "all",
        ("title_bold", "never") | ("dock_windows" | "dock_marks" | "dock_start" | "apps_icons" | "notes_picture" | "notes_countdown" | "lock_face" | "scroll_button", "off") => "none",
        ("buttons_when", "pointer") => "under the mouse",
        ("shadow_of", "floating") => "free",
        ("dock_hide", "windows") => "if in the way",
        ("dock_icons" | "apps_icons", "signs") => "symbols",
        ("dock_look", "plain") => "panel",
        ("dock_again", "next") => "next window",
        ("wallpaper_as", "picture") => "pictures",
        ("wallpaper_colors", "own") => "original",
        ("wallpaper_fit", "center") => "center",
        ("save_power", "battery") => "on battery",
        ("new_place", "after") => "after the active",
        ("apps_at" | "power_at" | "control_at", "button") => "its button",
        ("apps_order", "often") => "most used",
        ("apps_order", "last") => "last used",
        ("touchpad", "alone") => "without a mouse",
        ("touchpad_click", "areas") => "corner",
        ("touchpad_click" | "touchpad_scroll_with", "fingers") => "two fingers",
        ("alone", "close") => "no gaps",
        ("alone", "bare") => "no gaps, no frame",
        ("power_look", "ascii") => "letters",
        ("focus_edge", "around") => "first window",
        ("focus_edge", "workspace") => "next workspace",
        ("curve" | "open_curve" | "close_curve" | "move_curve" | "switch_curve", curve) => match curve {
            "0 0 1 1" => "steady",
            "0.3 0 0.2 1" => "smooth",
            "0.34 1.56 0.64 1" => "bounce",
            "0.68 -0.4 0.3 1.4" => "swing",
            _ => return None,
        },
        (key, zone) if key.starts_with("snap_") => match zone {
            "0 0 50 100" => "left half",
            "50 0 50 100" => "right half",
            "0 0 100 50" => "top half",
            "0 50 100 50" => "bottom half",
            "0 0 50 50" => "top left quarter",
            "50 0 50 50" => "top right quarter",
            "0 50 50 50" => "bottom left quarter",
            "50 50 50 50" => "bottom right quarter",
            "0 0 33 100" => "left third",
            "25 10 50 80" => "middle",
            "maximize" => "whole screen",
            _ => return None,
        },
        // what is left is the same wherever it is a choice, but never what somebody wrote into a field
        _ if !matches!(find(key)?.what, Names(all) | Ideas(all) if all.contains(&value)) => return None,
        (_, "runes") => RUNES,
        (_, "same") => "as windows",
        (_, "nothing") => "none",
        (_, "center") => "middle",
        (_, "pointer") => "mouse",
        (_, "invert") => "inverted",
        (_, "topleft") => "top left",
        (_, "topright") => "top right",
        (_, "bottomleft") => "bottom left",
        (_, "bottomright") => "bottom right",
        _ => return None,
    })
}

/// Everything with its default, commented out. `value` tells the defaults, one or many.
pub fn template(value: impl Fn(&str) -> Vec<String>) -> String {
    let mut out = String::from("# RuneWM. Take the # away in front of a line to change it. Saving is enough, it shows right away.\n");
    for page in PAGES.iter().filter(|p| p.all().next().is_some()) {
        out += &format!("\n# ---- {}\n", page.name);
        // the ones everybody needs come first
        let (deep, simple): (Vec<_>, Vec<_>) = page.all().partition(|s| s.expert);
        for (i, s) in simple.iter().chain(&deep).enumerate() {
            if i == simple.len() {
                out += &format!("\n# -- {}, for runesmiths\n", page.name);
            }
            let how = match s.what {
                Names(names) => names.join(", "),
                What::Number(from, to, ..) => format!("{from} to {to}"),
                What::Switch => "on or off".into(),
                _ => String::new(),
            };
            let about = if s.about.is_empty() { s.name } else { s.about };
            out += &format!("\n# {}\n", [about, &how, s.note].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(": "));
            for value in value(s.key) {
                out += &format!("#{} = {value}\n", s.key);
            }
        }
    }
    out
}

/// What is between a number and its unit: 40 px and 6 s, but 50%, 2x, 45° and 25/s.
pub fn space(unit: &str) -> &'static str {
    if unit.starts_with(|c: char| c.is_alphabetic()) && unit != "x" { " " } else { "" }
}

/// Whether it is only about showing something, and the thing with the same name is somewhere else.
pub fn minor(key: &str) -> bool {
    ["look_", "part_", "tile_"].iter().any(|k| key.starts_with(k))
}

/// The name of a setting where nothing around it says what it belongs to.
pub fn full_name(s: &Setting) -> String {
    let twice = all().any(|o| o.name == s.name && o.key != s.key && minor(o.key) <= minor(s.key));
    if twice { format!("{} › {}", lives(s.key), s.name) } else { s.name.into() }
}

/// The page and the group a setting is in, as many are just called "Size" or "Place".
pub fn lives(key: &str) -> String {
    let all = PAGES.iter().flat_map(|p| p.groups.iter().map(move |g| (p, g)));
    let found = all.into_iter().find(|(_, g)| g.all.iter().any(|s| s.key == key));
    found.map_or(String::new(), |(p, g)| if p.name == g.name { p.name.into() } else { format!("{} › {}", p.name, g.name) })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{snap::EDGES, text::text_cols};

    #[test]
    fn every_setting_is_in_order() {
        assert!(EDGES.iter().all(|e| find(&format!("snap_{e}")).is_some()));
        let mut keys: Vec<_> = all().map(|s| s.key).collect();
        let many = keys.len();
        keys.sort();
        keys.dedup();
        assert_eq!(keys.len(), many, "one of them is there twice");
        for s in PAGES.iter().flat_map(|p| p.groups).flat_map(|g| g.all) {
            // a line that is longer than this is hard to read, and doesn't fit
            assert!(!s.about.is_empty(), "{} needs a description", s.key);
            assert!(text_cols(s.about) <= 65, "{}: {} letters", s.key, text_cols(s.about));
            assert!(text_cols(s.name) <= 34, "{}: the name is too long", s.key);
            assert!(!s.about.ends_with('.') && !s.about.contains("  "), "{}: {:?}", s.key, s.about);
            // one | is between values, two are between conditions
            assert!(s.when.split("||").flat_map(|some| some.split('&')).all(|when| when.matches('=').count() <= 1), "{}: {}", s.key, s.when);
            for other in s.when.split("||").flat_map(|some| some.split('&')).map(|when| when.split(['!', '=']).next().unwrap_or("")) {
                assert!(other.is_empty() || find(other).is_some(), "{} waits for {other:?}", s.key);
            }
        }
    }

    #[test]
    fn where_they_live() {
        assert_eq!(["theme", "widget_clock_zoom", "nothing"].map(lives), ["Theme", "Desktop › Widget sizes", ""]);
        assert_eq!(["snow", "bar_hide", "cursor_size"].map(|k| full_name(find(k).unwrap())), ["Snow", "Bar › Hide", "Mouse › Pointer › Size"]);
        // so two hits of a search never look the same
        let mut names: Vec<_> = all().map(|s| (s.name, lives(s.key))).collect();
        let many = names.len();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), many);
    }

    #[test]
    fn the_file_begins_with_the_simple_ones() {
        let text = template(|_| vec!["x".into()]);
        for page in PAGES {
            let (Some(start), title) = (text.find(&format!("\n# ---- {}\n", page.name)), format!("\n# -- {}, for runesmiths\n", page.name)) else { continue };
            for s in page.all() {
                let at = text[start..].find(&format!("\n#{} = x\n", s.key)).unwrap_or_else(|| panic!("{} isn't there", s.key));
                assert_eq!(text[start..].find(&title).is_some_and(|deep| at > deep), s.expert, "{}", s.key);
            }
        }
    }

    /// Beside a slider there is room for ten letters.
    #[test]
    fn numbers_fit() {
        let mut wrong = Vec::new();
        for s in all() {
            let What::Number(from, to, step, unit) = s.what else { continue };
            let (unit, zero) = unit.split_once('|').unwrap_or((unit, ""));
            let longest = [from, to, to - step].map(|n| ((n * 1000.0).round() / 1000.0).to_string().len()).into_iter().max().unwrap();
            let all = longest + space(unit).len() + unit.chars().count();
            if all > 10 || zero.chars().count() > 10 {
                wrong.push((s.key, all, zero));
            }
        }
        assert!(wrong.is_empty(), "{wrong:?}");
    }

    /// What needs a language of its own to be written is for runesmiths, and so is every finer point of something simple.
    #[test]
    fn who_sees_what() {
        for s in all().filter(|s| s.what == What::Lines && !["bind", "start", "picture", "picture_folder"].contains(&s.key)) {
            assert!(s.expert, "{} needs a syntax", s.key);
        }
        // whoever chooses something is not left without the setting that belongs to it
        for key in ["frame_text", "button_text", "power_lock", "quick_letters", "menu_letter", "night_hours"] {
            assert!(!find(key).unwrap().expert, "{key}");
        }
        let (deep, many) = (all().filter(|s| s.expert).count(), all().count());
        assert!(deep * 5 > many && deep * 2 < many, "{deep} of {many}");
    }

    #[test]
    fn only_what_matters() {
        let is = |key: &str, other: &'static str| find(key).unwrap().matters(|_| other.into());
        assert!(is("radius", "round") && !is("radius", "double") && is("snow", "whatever"));
        assert!(is("warmth", "on") && !is("warmth", "off") && is("wallpaper_fit", "/a/b.png") && !is("wallpaper_fit", "stars"));
        // one of ours or a letterscape, but not a photo
        assert!(is("wallpaper_size", "ocean") && is("wallpaper_size", "letters") && !is("wallpaper_size", "picture"));
        assert!(is("wallpaper_letters", "letters") && !is("wallpaper_letters", "picture") && !is("wallpaper_letters", "plain"));
    }
}
