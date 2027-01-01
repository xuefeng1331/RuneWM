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
        g("What a look may change", &[
            s("look_colors", "Looks change the colors", ON, "The theme, and the letters things are made of as they appear"),
            s("look_wallpaper", "Looks change the wallpaper", ON, "Off keeps your picture, whatever you put on"),
            s("look_snow", "Looks change the snow", ON, "If it snows, and what falls"),
            s("look_sigil", "Looks change the sigil", ON, "Off keeps your name or your sign on the wallpaper"),
            s("look_desktop", "Looks change icons and widgets", ON, "How they look; their size is always yours"),
            s("look_windows", "Looks change windows", ON, "Frames, titles, buttons, shadows and gaps"),
            s("look_animations", "Looks change animations", ON, "How things come, go and move"),
            s("look_bar", "Looks change the bar", ON, "Its style and place, not the parts that are in it"),
            s("look_menus", "Looks change menus", ON, "The app menu, the power menu and the list of windows"),
        ]),
    ] },
    Page { name: "Theme", icon: '\u{f03d8}', groups: &[
        g("Theme", &[
            s("theme", "Theme", Theme, "All colors of the desktop at once")
                .note("a theme of yours is a file in the folder themes beside this one, with colors like the ones below"),
            s("font", "Font", Pick(List::Fonts), "For everything that RuneWM writes itself").empty("JetBrains Mono")
                .note("a font where all letters are equally wide"),
            s("signs", "Small icons are", Names(Signs::NAMES), "In the bar, the menus, the settings and everywhere else"),
            s("sign", "Other small icons", Lines, "The name of one, and one or two letters for it").expert().note("sign = bell ♪"),
            s("letters", "Runeset", Ideas(&["", "01", "雪風月花", "▖▗▘▝▚▞", "+-*/=<>", "·•●○◦", "♠♥♦♣", "░▒▓█"]),
                "The letters that windows and menus are made of as they appear").empty("ᚠᚢᚦᚨᚱᚲ, the runes"),
        ]),
        g("Day and night", &[
            s("night_theme", "Theme at night", Pick(List::Themes), "Takes turns with the theme above, by the clock").empty("the same"),
            s("night_wallpaper", "Wallpaper at night", Pick(List::Pictures), "Takes turns with the wallpaper of the day").empty("the same"),
            s("night_hours", "Night is", Ideas(&["19:00-07:00", "18:00-06:00", "22:00-08:00"]), "When the night begins and ends").when("night_theme!=||night_wallpaper!="),
        ]),
        g("All colors at once", &[
            s("theme_match", "Match the wallpaper", ON, "The accent becomes the main color of your picture").when(OF_PICTURES),
            s("theme_hue", "Turn the colors", n(-180.0, 180.0, 5.0, "°|normal"), "Around the color wheel; warnings stay red"),
            s("theme_strength", "Strength of the colors", n(0.0, 200.0, 5.0, "%"), "0% is grey, 100% is as the theme has them"),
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
            s("wallpaper_as", "Show pictures as", Names(Paper::NAMES), "ASCII art made of colored letters, or the picture as it is"),
            s("wallpaper_letters", "Letters of the picture", Ideas(&[" .:-=+*#%@", " ░▒▓█", " .oO0@", " 01", " ᛁᛚᚱᚺᛟ"]), "From the darkest place to the brightest")
                .when(OF_LETTERSCAPES),
            s("wallpaper_size", "Size of its letters", n(0.5, 8.0, 0.5, "x"), "Small letters show more of a picture, big ones look bolder").when(OF_LETTERS),
            s("wallpaper_fit", "Size on the screen", Names(Fit::NAMES), "What happens if a picture isn't as big as the screen").when(OF_PICTURES),
            s("wallpaper_keep", "Keep in view", Names(Keep::NAMES), "The part of a picture that is never cut off").when(OF_PICTURES),
            s("wallpaper_colors", "Colors of the picture", Names(Inks::NAMES), "Theme paints it in the colors of your theme").when(OF_PICTURES),
            s("wallpaper_dim", "Darker", n(0.0, 100.0, 5.0, "%"), "Makes everything in front of it easier to read"),
            s("wallpaper_moves", "It moves", ON, "Waves roll, the aurora waves and runes rain").when("wallpaper=runes|ocean|aurora&animations=on&calm=off"),
            s("wallpaper_speed", "How fast it moves", n(0.1, 10.0, 0.1, "x"), "2 is twice as fast").when("wallpaper=runes|ocean|aurora&animations=on&calm=off&wallpaper_moves=on"),
        ]),
        g("Folders with pictures", &[
            s("picture", "Your pictures", Lines, "Each of them is one click away from being your wallpaper").note("a path such as ~/Pictures/cat.png, once for each picture"),
            s("picture_folder", "Another folder with pictures", Lines, "All kinds of pictures in here can be your wallpaper").note("a path such as ~/Wallpapers, once for each folder"),
        ]),
        g("Taking turns", &[
            s("wallpaper_folder", "Folder to change through", Pick(List::Folders), "The wallpaper goes through the pictures in here").note("a path such as ~/Pictures/Wallpapers").empty("none"),
            s("wallpaper_every", "Next wallpaper after", n(0.0, 1440.0, 5.0, "min|never"), "How long each picture of the folder stays").when("wallpaper_folder!="),
            s("wallpaper_order", "Order", Names(PaperOrder::NAMES), "Which picture of the folder is next").when("wallpaper_folder!="),
        ]),
        g("When it changes", &[
            s("wallpaper_change", "The new one comes with", Names(Change::NAMES), "Runecast writes it over the old one").when(MOVES),
            s("wallpaper_from", "It comes from", Names(Way::NAMES), "Auto is the middle of the screen").when("animations=on&calm=off&wallpaper_change!=fade|off"),
            s("wallpaper_time", "Time to change", n(0.0, 10000.0, 100.0, "ms"), "1000 ms are one second").when(MOVES).expert(),
        ]),
        g("Sigil", &[
            s("signature", "Sigil", Ideas(&["", "{user}", "{user}@{host}", "%H:%M", "%A", "ᛉ {user} ᛉ"]), "Your name, your sign, or a clock, on the wallpaper")
                .empty("none").note("knows {user}, {host}, {up} and the codes of a clock"),
            s("signature_place", "Place", Ideas(&["topleft", "top", "topright", "left", "middle", "right", "bottomleft", "bottom", "bottomright"]), "Where on the wallpaper it is").when("signature!=")
                .note("a corner or a side, or percent from the left and the top such as 20,75"),
            s("signature_size", "Size", n(1.0, 12.0, 0.5, "x"), "1 is as big as normal text").when("signature!="),
            s("signature_colors", "Colors", Text, "One or more, from its first letter to its last").empty("the accent color").when("signature!="),
        ]),
        g("Snow", &[
            s("snow", "Falling snow", ON, "It snows letters on the wallpaper"),
            s("snow_letters", "Snowflakes", Ideas(&["· + *", "❄ * ·", "✿ ❀ ·", "0 1", "ᚠ ᚱ ᛟ", "♥ ♡ ·"]), "What falls, with a space after each").when("snow=on"),
            s("snow_amount", "Number of snowflakes", n(0.0, 400.0, 10.0, ""), "On the screen at the same time").when("snow=on"),
            s("snow_speed", "Snow speed", n(0.1, 10.0, 0.1, "x"), "2 falls twice as fast").when("snow=on"),
            s("snow_size", "Size of the snowflakes", n(0.5, 6.0, 0.5, "x"), "1 is as big as normal text").when("snow=on"),
            s("snow_wind", "Wind", n(-400.0, 400.0, 20.0, "px/s|none"), "Below 0 it blows to the left").when("snow=on"),
            s("snow_way", "It falls", Names(Fall::NAMES), "Up looks like sparks or bubbles").when("snow=on"),
            s("snow_colors", "Colors of the snow", Text, "One or more, each flake takes one").empty("the color of the text").when("snow=on"),
            s("snow_depth", "Snow stays on windows", n(0.0, 3.0, 0.5, "|no"), "How deep, in letters; it falls off when the window moves").when("snow=on"),
            s("snow_over", "Snow over windows", ON, "It also snows in front of them; this keeps the screen busy").when("snow=on"),
        ]),
    ]},
    Page { name: "Desktop", icon: '\u{f072c}', groups: &[
        g("Icons", &[
            s("icons", "Show icons", What::Switch, "Your files, folders and apps on the wallpaper"),
            s("icons_look", "Look", Names(IconLook::NAMES), "Drawn with letters, simple symbols, or the usual pictures").when("icons=on")
                .note("pictures need ImageMagick and an icon theme"),
            s("icons_size", "Size", n(24.0, 256.0, 8.0, "px"), "How big each icon is").when("icons=on"),
            s("icons_colors", "Colors", Text, "One or more, from the top of an icon to its bottom").empty("the colors of the theme").when("icons=on&icons_look!=pictures"),
            s("icons_plate", "Behind each icon", Names(Plate::NAMES), "A panel or a frame of its own for every icon").when("icons=on"),
            s("icons_mark", "Picked icons get", Names(Mark::NAMES), "Also the one under the pointer, only quieter").when("icons=on"),
            s("icons_arrive", "Icons appear", Names(Arrive::NAMES), "When the last window in front of them is gone").when("icons=on&animations=on"),
            s("icons_open", "Open with", Names(Clicks::NAMES), "How many clicks it takes to open something").when("icons=on")
                .note("double or single"),
            s("icons_drawings", "Own drawings", Text, "A text file with your own icons made of letters").empty("the ones of RuneWM").when("icons=on&icons_look=letters")
                .note("a path; the wiki shows how such a file looks").expert(),
        ]),
        g("Places of the icons", &[
            s("icons_order", "Order", Names(IconOrder::NAMES), "Own keeps them where you drag them").when("icons=on"),
            s("icons_folders_first", "Folders first", ON, "Folders stand before everything else").when("icons=on&icons_order!=kind"),
            s("icons_reverse", "The other way round", ON, "Z before A, old before new, small before big").when("icons=on&icons_order!=own"),
            s("icons_side", "Begin at", Names(Side::NAMES), "The side of the screen where the icons start").when("icons=on"),
            s("icons_bottom", "Begin at the bottom", ON, "They grow upwards from the lower corner").when("icons=on"),
            s("icons_rows", "Fill rows first", ON, "Side by side first, and only then below each other").when("icons=on").expert(),
            s("icons_gap", "Space between them", n(0.0, 120.0, 4.0, "px"), "0 is as close as their names allow").when("icons=on"),
            s("icons_margin", "Space to the edge", n(0.0, 400.0, 10.0, "px"), "How far they stay away from the edge of the screen").when("icons=on").expert(),
        ]),
        g("Names of the icons", &[
            s("icons_names", "Names", ON, "Write the name of each icon").when("icons=on"),
            s("icons_name_at", "Where", Names(NameAt::NAMES), "Beside looks like a list").when("icons=on&icons_names=on"),
            s("icons_name_width", "Letters in a line", n(4.0, 40.0, 1.0, ""), "Longer names go on in the next line").when("icons=on&icons_names=on").expert(),
            s("icons_name_lines", "Lines", n(1.0, 5.0, 1.0, ""), "What doesn't fit ends with three dots").when("icons=on&icons_names=on").expert(),
            s("icons_name_shade", "Shade behind names", ON, "Keeps them readable on any wallpaper").when("icons=on&icons_names=on").expert(),
            s("icons_name_color", "Color of the names", Text, "One or more, from the first letter to the last").empty("the color of the text").when("icons=on&icons_names=on"),
            s("icons_endings", "Endings", ON, "Show the .png in picture.png").when("icons=on&icons_names=on"),
        ]),
        g("What is on the desktop", &[
            s("icons_home", "Home folder", What::Switch, "Show an icon for your home folder").when("icons=on"),
            s("icons_trash", "Trash", What::Switch, "Drop files on it to throw them away").when("icons=on"),
            s("icons_hidden", "Hidden files", What::Switch, "Show files whose names begin with a dot, too").when("icons=on"),
            s("icons_folder", "Folder", Text, "The folder that is shown on the desktop").empty("your Desktop folder").when("icons=on")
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
        g("Look of the widgets", &[
            s("widget_frame", "Frame", Names(WidgetFrame::NAMES), "The same frame as windows, a plain panel, or only the text"),
            s("widget_opacity", "Opacity", n(20.0, 100.0, 5.0, "%"), "Lower lets the wallpaper shine through"),
            s("widget_size", "Size of all", n(0.5, 4.0, 0.25, "x"), "1 is as big as normal text"),
            s("widget_colors", "Colors", Text, "Two or more, instead of the accents of your theme").empty("the colors of the theme"),
            s("widget_color", "Colors of a single widget", Lines, "Its name, then its accent, its text, and what is behind").expert()
                .note("widget_color = clock #ff9ec4 #ffffff #201018"),
            s("widget_titles", "Titles", ON, "The name of a widget in its frame").when("widget_frame=frame"),
            s("widget_gap", "Space between them", n(0.0, 200.0, 4.0, "px"), "For those that share a corner").expert(),
            s("widget_margin", "Space to the edge", n(0.0, 400.0, 4.0, "px"), "How far they stay away from the edge of the screen").expert(),
            s("widget_fixed", "Lock their places", What::Switch, "Widgets can't be dragged by accident"),
        ]),
        g("Size of a single widget", &[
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
                "Always this one").empty("another one every day").when("widget_rune!=off"),
            s("widget_rune_size", "Height of the rune", n(5.0, 40.0, 1.0, "lines"), "How many lines of letters it is made of").when("widget_rune!=off").expert(),
            s("widget_pc_logo", "Logo", ON, "The rune stone beside what is in your computer").when("widget_pc!=off"),
            s("widget_graph_of", "Graph of", Names(GraphOf::NAMES), "What it shows").when("widget_graph!=off"),
            s("widget_graph_width", "Width of the graph", n(10.0, 120.0, 5.0, ""), "In letters; each is two seconds").when("widget_graph!=off").expert(),
            s("widget_graph_height", "Height of the graph", n(1.0, 30.0, 1.0, "lines"), "More lines show smaller changes").when("widget_graph!=off").expert(),
            s("widget_countdown_to", "Count down to", Ideas(&["01-01", "12-24", "2027-01-01 00:00"]), "Month and day, or year, month and day").when("widget_countdown!=off")
                .note("a day such as 2027-01-01, or 12-24 for every year; with a time such as 18:00 after it if you want"),
            s("widget_countdown_text", "What happens then", Text, "Shown below the number of days").when("widget_countdown!=off"),
        ]),
        g("Clock widget", &[
            s("widget_clock_style", "Digits", Names(ClockStyle::NAMES), "What the big digits are made of").when("widget_clock!=off"),
            s("widget_clock_size", "Size", n(1.0, 4.0, 1.0, "x"), "How big the digits are").when("widget_clock!=off&widget_clock_style!=plain|lines|binary"),
            s("widget_clock_letter", "Letter", Ideas(&["█", "▓", "▒", "#", "@", "0", "*", "ᚱ"]), "Blocks are drawn with this letter").when("widget_clock!=off&widget_clock_style=blocks").expert(),
            s("widget_clock_text", "Time", Ideas(&["%H:%M", "%I:%M %p", "%H:%M:%S", "%H.%M"]), "How the time is written").when("widget_clock!=off")
                .note("the codes of strftime, as in clock").expert(),
            s("widget_clock_date", "Date", Ideas(&["%A, %d %B", "%a %d %b", "%d/%m/%Y", "%Y-%m-%d", ""]), "The line below the time").when("widget_clock!=off"),
        ]),
        g("Notes and Letterscape", &[
            s("widget_notes_file", "Notes file", Text, "The text file that the notes show").when("widget_notes!=off")
                .note("a path; one without a / at the start is beside the config file").expert(),
            s("widget_picture_file", "Picture", Pick(List::Photo), "The picture that is turned into letters").when("widget_picture!=off")
                .note("a picture file (needs ImageMagick), or your own art in a .txt file"),
            s("widget_picture_size", "Height", n(4.0, 50.0, 2.0, "lines"), "How many lines of letters it has").when("widget_picture!=off"),
        ]),
        g("To do, timer, weather, shortcuts", &[
            s("widget_todo_lines", "Longest list", n(3.0, 40.0, 1.0, "lines"), "The rest is counted below").when("widget_todo!=off"),
            s("widget_todo_done", "Show what is done", ON, "Until you press [clear done]").when("widget_todo!=off"),
            s("widget_todo_file", "File of the list", Text, "A text file, or Markdown with - [ ] in front").when("widget_todo!=off")
                .note("a path; one without a / at the start is beside the config file").expert(),
            s("widget_timer_minutes", "Time to work", n(1.0, 180.0, 1.0, "min"), "A shortcut can start it, too").when("widget_timer!=off"),
            s("widget_timer_break", "Break", n(0.0, 60.0, 1.0, "min|none"), "Begins by itself when the time is up").when("widget_timer!=off"),
            s("widget_weather_place", "Place", Text, "A city. Only this name is sent to open-meteo.com").empty("none yet").when("widget_weather!=off")
                .note("a city, or two numbers such as 21.03,105.85"),
            s("widget_weather_units", "Degrees", Names(Degrees::NAMES), "Fahrenheit comes with miles").when("widget_weather!=off"),
            s("widget_weather_days", "Days to come", n(0.0, 6.0, 1.0, "|none"), "A line for each of them").when("widget_weather!=off"),
            s("widget_keys_show", "Shortcuts on it", Text, "What they do, with commas").when("widget_keys!=off").expert()
                .note("the same words as in bind, such as apps, close, workspace 1"),
        ]),
        g("Widgets of your own", &[
            s("widget", "Widget", Lines, "A name, a place, seconds, and a command to show").expert()
                .note("name place seconds command. The place is a corner such as topright, or percent such as 20,75. Colors of the command are shown. A program that never ends can start a new page with a form feed"),
            s("widget_click", "Click on a widget", Lines, "The name of a widget, and what a click on it runs").expert(),
        ]),
        g("Screen corners", &[
            corner("corner_topleft", "Top left"), corner("corner_topright", "Top right"),
            corner("corner_bottomleft", "Bottom left"), corner("corner_bottomright", "Bottom right"),
        ]),
    ] },
    Page { name: "Windows", icon: '\u{f05b2}', groups: &[
        g("Window mode", &[
            s("window_mode", "Window mode", Names(WindowMode::NAMES), "Tiles share the screen, free windows lie on top of each other"),
        ]),
        g("Tiles", &[
            s("tiling", "Layout", Names(Tiling::NAMES), "How windows share the screen").when("window_mode=tiles"),
            s("main_side", "Big window", Names(MainSide::NAMES), "The others share the rest of the screen").when("window_mode=tiles&tiling=main"),
            s("main_size", "Size of the big window", n(10.0, 90.0, 5.0, "%"), "Dragging its edge changes it, too").when("window_mode=tiles&tiling=main"),
            s("main_count", "How many big windows", n(1.0, 5.0, 1.0, ""), "They share the big part of the screen").when("window_mode=tiles&tiling=main").expert(),
            s("new_tiles", "New tiles open", Names(NewTiles::NAMES), "Which way the room is shared with the last window").when("window_mode=tiles&tiling=halves"),
            s("new_place", "New tiles go", Names(NewPlace::NAMES), "Their place in the row of windows").when("window_mode=tiles&tiling!=halves"),
            s("tab_width", "Width of a tab", n(0.0, 80.0, 2.0, "|widest"), "In letters; tabs get narrower when there are many").when("window_mode=tiles&tiling=tabs").expert(),
            s("alone", "A window on its own", Names(Alone::NAMES), "Only one tile, or a maximized window"),
            s("workspace_tiling", "Workspaces with their own layout", Lines, "The number of a workspace and a layout").expert()
                .note("workspace_tiling = 3 columns"),
        ]),
        g("Frame", &[
            s("frame", "Frame style", Names(Frame::NAMES), "The line around every window").note("own is drawn with the letters in frame_text"),
            s("frame_text", "Runeframe", Ideas(&["╔═╗║╝═╚║", "╭─╮│╯─╰│", "┏━┓┃┛━┗┃", "+-+|+-+|", "/~\\|/~\\|", "████████", "*·*·*·*·", "ᚠ᛫ᚱ᛬ᛟ᛫ᛏ᛬"]),
                "Eight letters, clockwise from the top left corner").when("frame=own|retro"),
            s("border", "Frame width", n(1.0, 4.0, 1.0, "px"), "How thick the line is").when("frame!=own|retro"),
            s("radius", "Round corners", n(0.0, 60.0, 1.0, "px|square"), "How round the corners of windows are").when("frame=round"),
            s("frame_colors", "Frame colors", Ideas(&["", "#ff9ec4 #9fd8ff 45deg", "#f5c2e7 #cba6f7 #89b4fa 90deg", "#ffd166 #ef476f 0deg"]),
                "One to four colors and an angle, for the active window").empty("from the theme")
                .note("such as #ff9ec4 #9fd8ff 45deg"),
            s("frame_colors_inactive", "Frame colors of other windows", Ideas(&["", "#444444", "#44444480"]),
                "The same for windows that are not active").empty("from the theme").expert()
                .note("two more letters make a color see-through, such as #44444480"),
            s("frame_spin", "Runelight", n(0.0, 120.0, 1.0, "s|still"), "Seconds the frame colors take to travel once around"),
        ]),
        g("Space", &[
            s("gaps", "Gap between windows", n(0.0, 40.0, 2.0, "px"), "0 puts them side by side"),
            s("gaps_out", "Gap to the screen edge", n(0.0, 200.0, 2.0, "px"), "On top of the gap between windows"),
        ]),
        g("Title and buttons", &[
            s("title", "Title", Names(Title::NAMES), "Where the name of the window stands"),
            s("title_short", "Short titles", ON, "The page, its site and the browser, without the rest"),
            s("title_text", "Title text", Ideas(&["{title}", "{app}", "« {title} »", "{app} ᛫ {title}", "{ws}:{title}"]),
                "{title}, {app} and {ws} (its workspace) are filled in").when("title!=off").expert(),
            s("title_most", "Longest title", n(0.0, 200.0, 5.0, "|no limit"), "In letters, the rest is cut off").when("title!=off").expert(),
            s("title_bold", "Bold title", Names(TitleBold::NAMES), "Which windows have their name in thick letters").when("title!=off").expert(),
            s("title_colors", "Colors of the title", Text, "What is behind the name, and then the name itself").when("title!=off").empty("as in the theme").note("#ff9ec4 #1b1016"),
            s("title_colors_inactive", "Colors without the focus", Text, "The same for all other windows").when("title!=off").empty("as in the theme").expert(),
            s("buttons", "Buttons", Names(Buttons::NAMES), "For minimize, maximize and close").note("text shows what is in button_text"),
            s("button_text", "Letters on the buttons", Ideas(&["_ + x", "− □ ×", "ᛚ ᛟ ᚷ", "▁ ▢ ✕", "[_] [+] [x]"]),
                "Minimize, maximize and close, with spaces between").when("buttons=text"),
            s("buttons_side", "Side of the buttons", Names(Side::NAMES), "Left is where Macs have them, right is where Windows has them").when("buttons!=off"),
            s("buttons_shown", "Which buttons, from left to right", Ideas(&["", "close", "maximize close", "minimize close", "minimize maximize close", "close minimize maximize"]),
                "All three work with the keyboard too").when("buttons!=off").empty("all three"),
            s("buttons_when", "Buttons are seen", Names(ButtonsWhen::NAMES), "They stay where they are and can always be clicked").when("buttons!=off"),
            s("buttons_width", "Room for a button", n(16.0, 80.0, 2.0, "px"), "A wide one is easier to hit").when("buttons!=off").expert(),
            s("buttons_colors", "Colors of the buttons", Text, "For minimize, maximize and close").when("buttons!=off").empty("the usual ones").note("#febc2e #28c840 #ff5f57").expert(),
        ]),
        g("Clicks on the title", &[
            s("title_double", "Two quick clicks", Names(TitleDoes::NAMES), "The first of them already takes hold of the window").when("title!=off"),
            s("title_middle", "Middle button", Names(TitleDoes::NAMES), "The wheel is also a button").when("title!=off"),
            s("title_right", "Right button", Names(TitleDoes::NAMES), "The menu has everything that can be done with a window").when("title!=off"),
            s("title_wheel", "Wheel", Names(TitleWheel::NAMES), "Turned while the mouse is on a title").when("title!=off"),
        ]),
        g("Floating windows", &[
            s("float_place", "They open", Names(FloatPlace::NAMES), "Dialogs always open over their window"),
            s("float_size", "Size of a new window", n(0.0, 100.0, 5.0, "%|usual"), "Of the screen; the usual is what the app wants"),
            s("drag_opacity", "Opacity while you move it", n(20.0, 100.0, 5.0, "%"), "Less than 100% shows what is behind it").expert(),
            s("float_remember", "Remember their place", ON, "An app opens where and as big as you closed it"),
        ]),
        g("Pockets", &[
            s("pocket_at", "Place", Names(PocketAt::NAMES), "A pocket hides a window until you press its shortcut"),
            s("pocket_wide", "Width", n(20.0, 100.0, 5.0, "%"), "Of the screen"),
            s("pocket_high", "Height", n(20.0, 100.0, 5.0, "%"), "Of the screen without the bar"),
            s("pocket_away", "Put away with a click beside it", ON, "The shortcut always does that"),
        ]),
        g("Overview", &[
            s("overview_shows", "Small workspaces show", Names(OverviewShows::NAMES), "Super+O shows all workspaces at once"),
            s("overview_empty", "Empty workspaces", ON, "To put a window there, or to go there"),
            s("overview_paper", "Wallpaper", ON, "In every small workspace and behind them"),
            s("overview_dim", "Darken the wallpaper behind", n(0.0, 100.0, 5.0, "%"), "So that the small workspaces stand out").when("overview_paper=on").expert(),
            s("overview_gap", "Space between them", n(0.0, 120.0, 4.0, "px"), "Less space makes them bigger").expert(),
            s("overview_columns", "Beside each other", n(0.0, 10.0, 1.0, " |automatic"), "How many workspaces are in a row").expert(),
            s("overview_time", "Time to open", n(0.0, 3000.0, 20.0, "ms"), "The way from one workspace to all of them").when("animations=on").expert(),
        ]),
        g("Shadow", &[
            s("shadow", "Shadow size", n(0.0, 100.0, 2.0, "px|none"), "How far the shadow under a window reaches"),
            s("shadow_strength", "Shadow strength", n(0.0, 100.0, 5.0, "%"), "100% is as dark as it gets").when("shadow!=0"),
            s("shadow_of", "Shadows for", Names(ShadowOf::NAMES), "Which windows have one").when("shadow!=0").expert(),
            s("shadow_down", "Shadow falls down", n(-100.0, 100.0, 5.0, "%|not at all"), "In parts of its size; less than 0 is up").when("shadow!=0").expert(),
            s("shadow_right", "Shadow falls to the right", n(-100.0, 100.0, 5.0, "%|not at all"), "In parts of its size; less than 0 is to the left").when("shadow!=0").expert(),
            s("shadow_color", "Shadow color", Colour, "Something bright makes windows glow").when("shadow!=0"),
        ]),
        g("See-through windows", &[
            s("opacity", "Opacity of the active window", n(20.0, 100.0, 5.0, "%"), "Less than 100% lets the wallpaper shine through"),
            s("opacity_inactive", "Opacity of other windows", n(20.0, 100.0, 5.0, "%"), "The same for windows that are not active"),
            s("darken", "Darken other windows", n(0.0, 80.0, 5.0, "%|not at all"), "Makes it easier to see which window is active"),
            s("behind", "Behind see-through windows", Names(Behind::NAMES), "Clear shows what is there, color is only the background color").expert(),
        ]),
        g("Behavior", &[
            s("follow_mouse", "Mouse picks the window", ON, "The window under the mouse is active, without a click"),
            s("mouse_along", "Mouse goes along", ON, "It jumps to the window you pick with the keyboard"),
            s("new_focus", "New windows are active", ON, "Off lets you go on typing where you are"),
            s("focus_edge", "After the last window", Names(Beyond::NAMES), "Where the keys for the next window go from there").expert(),
        ]),
    ]},
    Page { name: "Snapping", icon: '\u{f056f}', groups: &[
        g("Snapping", &[
            s("snap", "Snap windows", ON, "Windows take part of the screen when dragged to its edge"),
            s("snap_distance", "Pull of edges", n(0.0, 200.0, 2.0, "px|none"), "From how far away a dragged window sticks to an edge").when("snap=on"),
        ]),
        g("Where a window lands", &[
            s("snap_left", "At the left edge", ZONES, "When you drag a window there and let go").when("snap=on").note("left, top, width and height in percent; or maximize, or off").expert(),
            s("snap_right", "At the right edge", ZONES, "The numbers are left, top, width and height in percent").when("snap=on").expert(),
            s("snap_top", "At the top edge", ZONES, "The whole screen, or only a half").when("snap=on").expert(),
            s("snap_bottom", "At the bottom edge", ZONES, "Off is safest if your windows often touch it").when("snap=on").expert(),
            s("snap_topleft", "In the top left corner", ZONES, "Corners win over edges").when("snap=on").expert(),
            s("snap_topright", "In the top right corner", ZONES, "Such as a quarter of the screen").when("snap=on").expert(),
            s("snap_bottomleft", "In the bottom left corner", ZONES, "Such as a quarter of the screen").when("snap=on").expert(),
            s("snap_bottomright", "In the bottom right corner", ZONES, "Such as a quarter of the screen").when("snap=on").expert(),
        ]),
    ]},
    Page { name: "Animations", icon: '\u{f070e}', groups: &[
        g("Animations", &[
            s("animations", "Animations", ON, "Turn this off and everything happens at once"),
            s("calm", "Calm", ON, "Nothing moves, things only fade in and out").when("animations=on"),
            s("speed", "Animation speed", n(0.1, 10.0, 0.1, "x"), "2 is twice as fast, 0.5 takes twice as long").when("animations=on"),
        ]),
        g("Windows", &[
            s("open", "Windows appear", Names(Effect::NAMES), "Runecast writes the window, letter by letter").when(MOVES),
            s("open_from", "From", Names(Way::NAMES), "Auto is the side of the screen where the window is").when(MOVES),
            s("close", "Windows disappear", Names(Effect::NAMES), "Runecast lets it crumble into letters").when(MOVES),
            s("close_to", "To", Names(Way::NAMES), "The last bit of a window is seen there").when(MOVES),
        ]),
        g("Menus and notifications", &[
            s("menu_open", "Menus appear", Names(Effect::OR_SAME), "Also this window, the app list and the power menu").when(MOVES),
            s("menu_close", "Menus disappear", Names(Effect::OR_SAME), "How a menu goes away").when(MOVES),
            s("menu_from", "Menus come from", Names(Way::NAMES), "Auto is the side where the button is that opens it").when(MOVES),
            s("menu_lines", "Lines leave a list", Names(LinesGo::NAMES), "Such as notifications that you clear").when(MOVES),
            s("notes_open", "Notifications appear", Names(Effect::OR_SAME), "How a new notification comes in").when(MOVES),
            s("notes_close", "Notifications disappear", Names(Effect::OR_SAME), "How it goes away").when(MOVES),
            s("notes_from", "Notifications come from", Names(Way::NAMES), "Auto is the side of the screen they are at").when(MOVES),
        ]),
        g("Start and end", &[
            s("welcome", "The desktop comes", Names(Effect::OR_SAME), "After you have logged in").when(MOVES),
            s("farewell", "The desktop goes", Names(Effect::OR_SAME), "When you log out").when(MOVES),
            s("welcome_from", "Where both begin", Names(Way::NAMES), "Which part of the screen is first").when(MOVES),
            s("welcome_time", "Time for each", n(0.0, 3000.0, 20.0, "ms"), "1000 ms are one second").when("animations=on").expert(),
        ]),
        g("Workspaces", &[
            s("switch", "Workspaces change", Names(Switch::NAMES), "How you get from one workspace to the next").when(MOVES),
            s("switch_way", "Workspaces lie", Names(Travel::NAMES), "Auto goes the same way as the bar").when("animations=on&calm=off&switch!=fade|off"),
        ]),
        g("Runecast", &[
            s("runes_pattern", "Pattern", Names(Pattern::NAMES), "How the letters spread over the window").when(MOVES),
            s("runes_colors", "Colors", What::Text, "One or two colors for the letters at the front").empty("the accent color").when(MOVES)
                .note("such as `#ff5f9e #ffd75f`"),
            s("runes_size", "Size of the letters", n(0.5, 6.0, 0.5, "x"), "1 is as big as the text of RuneWM").when(MOVES),
            s("runes_trail", "How long letters stay", n(5.0, 90.0, 5.0, "%"), "Until the window itself is there").when(MOVES).expert(),
            s("runes_ragged", "Torn edge", n(0.0, 90.0, 2.0, "%"), "0% is a clean edge, a lot looks like dust").when(MOVES).expert(),
            s("runes_shuffle", "Letters change", n(0.0, 60.0, 2.0, "x|never"), "How often in a second each one turns into another").when(MOVES).expert(),
        ]),
        g("Timing", &[
            s("curve", "Curve", CURVES, "How movements start and stop").when("animations=on")
                .note("soft, or the four numbers of a cubic-bezier; below 0 and above 1 it swings"),
            s("open_time", "Time to appear", n(0.0, 3000.0, 20.0, "ms"), "1000 ms are one second").when("animations=on").expert(),
            s("close_time", "Time to disappear", n(0.0, 3000.0, 20.0, "ms"), "0 lets windows vanish at once").when("animations=on").expert(),
            s("move_time", "Time to move", n(0.0, 3000.0, 20.0, "ms"), "When windows change their place or size").when("animations=on").expert(),
            s("menu_time", "Time of a menu", n(0.0, 3000.0, 20.0, "ms"), "Menus and notifications; they go a bit faster than they come").when("animations=on").expert(),
            s("switch_time", "Time to change the workspace", n(0.0, 3000.0, 20.0, "ms"), "How long the way to another workspace takes").when("animations=on").expert(),
            s("open_curve", "Curve of appearing", OWN_CURVES, "Only for windows that appear").empty("same as Curve").when("animations=on").expert(),
            s("close_curve", "Curve of disappearing", OWN_CURVES, "Only for windows that disappear").empty("same as Curve").when("animations=on").expert(),
            s("move_curve", "Curve of moving", OWN_CURVES, "Only for windows that change their place or size").empty("same as Curve").when("animations=on").expert(),
            s("switch_curve", "Curve of changing the workspace", OWN_CURVES, "Only for the way to another workspace").empty("same as Curve").when("animations=on").expert(),
        ]),
        g("Pop and slide", &[
            s("pop_size", "Pop starts at", n(0.0, 200.0, 2.0, "%"), "Of its size; above 100% it comes down from above").when(MOVES).expert(),
            s("slide_by", "Slide goes", n(0.0, 2000.0, 10.0, "px"), "How far away it starts").when(MOVES).expert(),
        ]),
        g("Shaders", &[
            s("effect_shader", "Own window effect", Pick(List::Shaders), "A shader file, for windows that appear or disappear with own").expert()
                .note("a file with a shader, for open = own and close = own"),
            s("screen_shader", "Screen shader", Pick(List::Shaders), "A shader file that the whole screen goes through").expert(),
        ]),
    ]},
    Page { name: "Bar", icon: '\u{f1513}', groups: &[
        g("Bar", &[
            s("bar", "Place", Names(Bar::NAMES), "Where the bar is on the screen"),
            s("bar_style", "Style", Names(BarStyle::NAMES), "Pills float, an island is one pill for everything").when("bar!=off"),
            s("bar_height", "Height", n(24.0, 80.0, 2.0, "px"), "At the top or the bottom").when("bar=top|bottom").note("not for the slim one"),
            s("bar_width", "Width", n(44.0, 160.0, 2.0, "px"), "On the left or the right side").when("bar=left|right"),
            s("bar_margin", "Distance from the edge", n(0.0, 100.0, 2.0, "px"), "Lifts the bar off the edges of the screen").when("bar!=off"),
            s("bar_hide", "Hide it", ON, "It comes when the pointer is at that edge of the screen").when("bar!=off"),
            s("bar_opacity", "Opacity", n(0.0, 100.0, 5.0, "%"), "0% leaves only the text").when("bar!=off"),
            s("bar_hide_after", "It goes away after", n(0.0, 5000.0, 100.0, "ms|at once"), "Once the pointer has left it").when("bar!=off&bar_hide=on").expert(),
            s("bar_length", "Length", n(20.0, 100.0, 5.0, "%"), "Of the side of the screen it is on").when("bar!=off"),
            s("bar_align", "Position", Names(Align::NAMES), "Start is the left, or the top on a side").when("bar!=off&bar_length!=100||bar!=off&bar_style=island"),
        ]),
        g("Look of the bar", &[
            s("bar_shows", "Icons or text", Names(Shows::NAMES), "Only icons take less room, the rest is in their tips").when("bar!=off"),
            s("bar_tips", "Tips", ON, "Says what a part is when the pointer rests on it").when("bar!=off"),
            s("bar_tips_after", "Tips come after", n(0.0, 3000.0, 100.0, "ms|at once"), "How long the pointer has to rest first").when("bar!=off&bar_tips=on").expert(),
            s("bar_icon_size", "Size of icons", n(10.0, 40.0, 1.0, "px"), "18 fits the usual bar").when("bar!=off"),
            s("bar_gap", "Space between parts", n(0.0, 40.0, 1.0, "px"), "0 puts them side by side").when("bar!=off&bar_style=pills|boxes|solid"),
            s("bar_join", "Small parts share a box", ON, "Those that are only an icon or two letters, side by side").when("bar!=off&bar_style=pills|boxes"),
            s("bar_air", "Free room beside the middle", n(0.0, 20.0, 1.0, "%|none"), "Long names end before they come that close to the clock").when("bar=top|bottom&bar_style!=island").expert(),
            s("bar_pad", "Space inside of parts", n(0.0, 40.0, 1.0, "px|usual"), "Before and after its text; the usual depends on the style").when("bar!=off").expert(),
            s("bar_radius", "Round corners", n(0.0, 40.0, 1.0, "px|square"), "Of the pills, and of what the pointer is on").when("bar!=off&bar_style=pills|solid|island"),
            s("bar_border", "Border", n(0.0, 6.0, 1.0, "px|none"), "A line around the pills or the whole bar").when("bar!=off&bar_style=pills|island|solid"),
            s("bar_border_colors", "Colors of the border", Text, "Two or more run from one end of the bar to the other").empty("the accent colors").when("bar!=off&bar_border!=0").expert(),
            s("bar_colors", "Color of the bar", Text, "Two or more run from one end of the bar to the other").empty("the color of the theme").when("bar!=off"),
            s("bar_text_colors", "Color of the text", Text, "Pick one that can be read on the bar").empty("the color of the theme").when("bar!=off").expert(),
            s("bar_icon_colors", "Color of the icons", Text, "Two or more run from one end of the bar to the other").empty("the accent color").when("bar!=off").expert(),
            s("bar_bold", "Bold text", ON, "Easier to read from far away").when("bar!=off"),
            s("bar_separator", "Between the parts", Ideas(&["", "|", "·", "᛫", "/", "»", "::", "✦"]), "A letter or a few").empty("nothing").when("bar!=off"),
            s("bar_wheel", "Mouse wheel", Names(BarWheel::NAMES), "On the rest of the bar; workspaces, sound and light have theirs").when("bar!=off"),
        ]),
        g("What the parts show", &[
            s("apps_icon", "Icon of the app menu", Ideas(&["❄", "ᛟ", "ᚱ", "ᛉ", "λ", "◆", "≡", "MENU", "RUNEWM"]), "One letter, or a word").when("bar!=off&part_apps!=off"),
            s("cpu_shows", "Processor", Names(CpuShows::NAMES), "The graph, the number, or both").when("bar!=off&part_cpu!=off"),
            s("graph_style", "Style of the graph", Names(GraphStyle::NAMES), "Letters get thicker when there is more to do").when("bar!=off&part_cpu!=off&cpu_shows!=number"),
            s("graph_length", "Length of the graph", n(5.0, 60.0, 5.0, ""), "Each step is two seconds").when("bar=top|bottom&part_cpu!=off&cpu_shows!=number").expert(),
            s("ram_shows", "Memory", Names(RamShows::NAMES), "In use, in use of all, in percent, or what is left").when("bar!=off&part_ram!=off"),
            s("title_shows", "Title", Names(TitleShows::NAMES), "The title of the window, the name of the app, or both").when("bar=top|bottom&part_title!=off"),
            s("title_length", "Longest title", n(10.0, 200.0, 5.0, ""), "In letters; a longer one is cut").when("bar=top|bottom&part_title!=off").expert(),
        ]),
        g("Workspaces and clock", &[
            s("bar_workspaces", "Workspaces shown", n(1.0, 10.0, 1.0, ""), "The others join when a window is on them").when("bar!=off&workspace_empty!=hidden"),
            s("workspace_marker", "Mark of the current one", Names(Marker::NAMES), "It slides over when you go to another one").when("bar!=off"),
            s("workspace_colors", "Colors of the workspaces", Text, "The current one, those in use, and the empty ones").empty("as in the theme").when("bar!=off").note("#ff9ec4 #ffffff #5a3a4c").expert(),
            s("workspace_empty", "Workspaces without windows", Names(Empty::NAMES), "A dot, their letter, or not there; whole words always show").when("bar!=off&workspace_marker!=dots||bar!=off&workspace_empty=hidden"),
            s("workspace_size", "Room for each workspace", n(16.0, 80.0, 2.0, "px"), "More is easier to click on").when("bar!=off").expert(),
            s("workspace_letters", "Names of the workspaces", Ideas(&["1234567890", "ᚠᚢᚦᚨᚱᚲᚷᚹᚺᚾ", "一二三四五六七八九十", "ABCDEFGHIJ", "●●●●●●●●●●", "web chat code music"]), "Ten letters, or names with spaces between").when("bar!=off"),
            s("clock", "Clock", Ideas(&["%a %d %b  %H:%M", "%H:%M", "%H:%M:%S", "%I:%M %p", "%A, %d %B  %H:%M", "%d/%m/%Y  %H:%M", "%Y-%m-%d  %H:%M", "ᛏ %H:%M"]),
                "How the bar shows the date and the time").when("bar=top|bottom").note("the same letters as `date` uses"),
            s("clock_side", "Clock on a side", Ideas(&["%H:%M %a %d", "%H %M", "%H:%M", "%I:%M %p", "%H %M %d.%m"]), "Each word is a line of its own").when("bar=left|right"),
            s("sunday", "Weeks begin on Sunday", ON, "In the calendar of the clock"),
            s("ime_shows", "Input method shows", Names(ImeShows::NAMES), "The button that says how you type now").when("bar!=off&part_ime!=off"),
            s("ime_names", "Your words for them", Text, "What the bar says instead of these letters").empty("as they are").note("such as en EN, vi Tiếng Việt").when("bar!=off&part_ime!=off&ime_shows!=icon"),
            s("tray_theme", "Tray icons in one color", ON, "They get the color of the text").when("bar!=off"),
            s("tray_size", "Size of tray icons", n(10.0, 40.0, 1.0, "px"), "The icons of the apps in the background").when("bar!=off&part_tray!=off").expert(),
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
            s("part_icon", "Other icons", Lines, "The name of a part, and one or more letters").expert().note("part_icon = volume ᛒ, or none to have no icon"),
            s("part_text", "Other texts", Lines, "The name of a part, and what it says, with {} for the usual").expert().note("part_text = cpu CPU {}"),
            s("part_color", "Other colors", Lines, "The name of a part, then its icon, its text, what is behind").expert().note("part_color = cpu #ff8899 #ffffff #402030"),
            s("part_click", "Other clicks", Lines, "A part, left, middle, right, up or down, and what a key can do").expert()
                .note("up and down are the wheel. part_click = clock right run kitty -e calcurse"),
        ]),
        g("Your own parts", &[
            s("module", "Your own parts", Lines, "A name, a number of seconds, and a command whose output is shown").expert()
                .note("a command that keeps running can print a new line whenever it likes. The name goes into bar_left and so on.\n\
                # module = disk 60 df -h --output=avail / | tail -1"),
            s("module_click", "A click on your own parts", Lines, "The name of a part, and a command").expert().note("module_click = disk dolphin /"),
        ]),
    ]},
    Page { name: "Dock", icon: '\u{f10a9}', groups: &[
        g("Dock", &[
            s("dock", "Dock", ON, "The apps you need, along one side of the screen"),
            s("dock_items", "What is in it", Text, "Or drag things there, and pull out what you don't want")
                .note("with commas: names of apps, menu, terminal, files, browser, desktop, trash, | for a line, every tile of the control center,\n\
                # and open for the apps that are only there while they are open"),
            s("dock_windows", "Apps that are open", Names(DockOpen::NAMES), "Those that aren't always in the dock"),
            s("dock_at", "Side of the screen", Names(DockAt::NAMES), "The bar can be on the same side"),
            s("dock_align", "Place on that side", Names(Align::NAMES), "At one of its ends, or in the middle"),
            s("dock_hide", "Hide it", Names(DockHide::NAMES), "It comes back when the mouse touches that side"),
            s("dock_open", "It appears", Names(Effect::OR_SAME), "When you turn it on, and when it comes back").when(MOVES),
            s("dock_close", "It disappears", Names(Effect::OR_SAME), "Slide takes it behind the edge of the screen").when(MOVES),
            s("dock_hide_after", "Hide it after", n(0.0, 3000.0, 100.0, "ms|at once"), "How long the mouse may be away").when("dock_hide!=never").expert(),
        ]),
        g("Look of the dock", &[
            s("dock_icons", "Icons", Names(DockIcons::NAMES), "Typed in colored letters, or as the apps drew them"),
            s("dock_size", "Size of the icons", n(24.0, 128.0, 4.0, "px"), "Smaller by themselves if there are too many"),
            s("dock_grow", "Grow under the mouse", n(100.0, 250.0, 10.0, "%"), "100% doesn't move at all"),
            s("dock_look", "Box around them", Names(DockLook::NAMES), "The frame is the one your menus have"),
            s("dock_marks", "Open apps have", Names(DockMarks::NAMES), "The app you are using gets the brighter one"),
            s("dock_names", "Names", ON, "Shown for what is under the mouse"),
            s("dock_counts", "Unread notifications", ON, "How many you missed, in the corner of the icon"),
            s("dock_space", "Room between icons", n(0.0, 40.0, 2.0, "px"), "From one to the next").expert(),
            s("dock_gap", "Room to the edge", n(0.0, 80.0, 2.0, "px"), "Between the dock and the side of the screen").expert(),
            s("dock_icon", "Your own icons", Lines, "The name of an app, letters, and colors if you like").expert().note("dock_icon = Firefox ᚠ #ff8800"),
        ]),
        g("Using it", &[
            s("dock_start", "While an app starts", Names(DockStart::NAMES), "Until its window is there"),
            s("dock_again", "Click on the app in front", Names(DockAgain::NAMES), "The first click always brings it to the front"),
        ]),
    ]},
    Page { name: "Menus", icon: '\u{f0bab}', groups: &[
        g("All menus", &[
            s("menu_row", "Height of a line", n(22.0, 80.0, 2.0, "px"), "More room makes lines easier to hit").expert(),
            s("menu_mark", "Marked line", Names(MenuMark::NAMES), "What shows the line that Enter would take"),
            s("menu_letter", "Letter in front of it", Ideas(&["›", "»", ">", "▶", "ᛏ", "ᚱ", "❄", "→", "•"]), "One letter").when("menu_mark=letter"),
            s("menu_frame", "Frame of menus", Names(PanelFrame::NAMES), "For menus, notifications and widgets with a frame"),
            s("menu_border", "Width of this frame", n(1.0, 8.0, 1.0, "px"), "How thick the line is").when("menu_frame=round||menu_frame=square").expert(),
            s("menu_radius", "Corners of this frame", n(0.0, 40.0, 2.0, "px|sharp"), "How round they are").when("menu_frame=round"),
            s("menu_frame_colors", "Colors of the frame", Text, "One or more, and the way they go").empty("as around the windows").note("#ff9ec4 #8be9fd 45deg").expert(),
            s("menu_dim", "Darken the screen behind", n(0.0, 95.0, 5.0, "%|no"), "So that the menu stands out"),
        ]),
        g("App menu", &[
            s("apps_view", "Shown as", Names(AppsView::NAMES), "Super+Space, or the first button of the bar"),
            s("apps_icons", "Icons", Names(AppIcons::NAMES), "Rune tiles have the first letter of the app as a rune"),
            s("apps_icon_size", "Size of the icons", n(24.0, 160.0, 4.0, "px"), "In a list they are as big as the line").when("apps_view=grid"),
            s("apps_columns", "Beside each other", n(2.0, 12.0, 1.0, ""), "How many apps are in a row").when("apps_view=grid").expert(),
            s("apps_rows", "Height", n(3.0, 40.0, 1.0, "lines"), "As long as it fits on the screen").expert(),
            s("apps_width", "Width", n(300.0, 3000.0, 20.0, "px"), "More room for long names, or for bigger icons").expert(),
            s("apps_at", "Place", Names(MenuAt::NAMES), "Where on the screen it opens"),
            s("apps_notes", "What an app is", ON, "A few words next to the name").when("apps_view=list"),
            s("apps_order", "Order", Names(AppOrder::NAMES), "By name, or the ones you need the most first"),
            s("apps_first", "Always at the top", Text, "Names of apps, with commas").empty("none"),
            s("apps_hidden", "Never shown", Text, "Names of apps, with commas").empty("none"),
            s("apps_more", "What apps can do", ON, "Lines of their own, such as a new private window"),
        ]),
        g("Typing in the app menu", &[
            s("apps_sums", "Sums", ON, "Type 12*7 and press Enter to copy the result"),
            s("apps_commands", "Commands", ON, "Begin with > to run anything, such as >htop"),
            s("apps_prompt", "Words in the empty field", Ideas(&["", "Type to search", "What now, {user}?", "ᚱᚢᚾ", "%H:%M"]), "They go away as you type").empty("none"),
            s("apps_web", "Search the web", Ideas(&["", "https://duckduckgo.com/?q=", "https://www.google.com/search?q=", "https://www.startpage.com/do/search?q=", "https://en.wikipedia.org/w/index.php?search=", "https://wiki.archlinux.org/index.php?search=", "https://www.youtube.com/results?search_query="]),
                "When no app has that name, or after a ?").empty("off").note("the address of a search, up to where the words go"),
        ]),
        g("Power menu", &[
            s("power_items", "What is in it", Ideas(&["lock suspend logout restart shutdown", "restart shutdown", "lock user screen suspend hibernate logout restart shutdown", "lock logout restart firmware shutdown"]),
                "In this order").note("some of lock, screen, suspend, hibernate, logout, restart, firmware and shutdown"),
            s("power_view", "Side by side or a list", Names(PowerView::NAMES), "How the choices are shown"),
            s("power_look", "Icons of the power menu", Names(PowerLook::NAMES), "Typed, drawn with lines, one big rune each, symbols, or your own"),
            s("power_size", "Size of the icons", n(16.0, 200.0, 2.0, "px"), "Of the big ones, side by side").when("power_view=row"),
            s("power_colors", "Colors of the icons", Text, "One, or more of them that go from the first to the last").empty("as in the theme").note("#ff9ec4 #8be9fd").expert(),
            s("power_columns", "Beside each other", n(0.0, 8.0, 1.0, "|all"), "The others go to the next line").when("power_view=row").expert(),
            s("power_names", "Names below the icons", ON, "Or only the icons").when("power_view=row"),
            s("power_labels", "Other names", Text, "In the order of what is in it, with commas between them").empty("the usual ones").note("Lock, Nap, Bye, Again, Off").expert(),
            s("power_title", "A word above it", Ideas(&["", "See you, {user}", "Good bye", "%H:%M", "On for {up}"]), "Knows {user}, {host}, {up} and the codes of a clock").empty("nothing"),
            s("power_ask", "Ask before it is too late", ON, "Log out, restart and shut down need a second press"),
            s("power_at", "Place of the power menu", Names(MenuAt::NAMES), "Where on the screen it opens"),
        ]),
        g("Icons of the power menu", &[
            s("power_lock", "Icon of Lock", Text, "Any letters, and \\n where a new line begins").empty("the usual one").when("power_look=own"),
            s("power_screen", "Icon of Screen off", Text, "Shown as big as the others, however many letters it has").empty("the usual one").when("power_look=own"),
            s("power_suspend", "Icon of Suspend", Text, "The computer sleeps, and wakes up fast").empty("the usual one").when("power_look=own"),
            s("power_hibernate", "Icon of Hibernate", Text, "The computer is off, and comes back with everything open").empty("the usual one").when("power_look=own"),
            s("power_logout", "Icon of Log out", Text, "Ends RuneWM").empty("the usual one").when("power_look=own"),
            s("power_user", "Icon of Switch user", Text, "Only there with RuneWM's login screen and two accounts").empty("the usual one").when("power_look=own"),
            s("power_restart", "Icon of Restart", Text, "The computer starts again").empty("the usual one").when("power_look=own"),
            s("power_firmware", "Icon of Firmware", Text, "The settings of the mainboard").empty("the usual one").when("power_look=own"),
            s("power_shutdown", "Icon of Shut down", Text, "The computer is off").empty("the usual one").when("power_look=own"),
        ]),
        g("List of windows", &[
            s("windows_view", "Windows are shown as", Names(WindowsView::NAMES), "Alt+Tab goes through them"),
            s("windows_size", "Width of a picture", n(120.0, 800.0, 20.0, "px"), "Each one is a small live window").when("windows_view=pictures"),
            s("windows_width", "Width of the list", n(300.0, 3000.0, 20.0, "px"), "More room for long titles").when("windows_view=list").expert(),
            s("windows_of", "Which windows", Names(WindowsOf::NAMES), "All there are, or those you see"),
            s("windows_at", "Place of the windows", Names(&["middle", "top", "bottom", "left", "right"]), "Where on the screen it opens"),
        ]),
        g("Clipboard", &[
            s("clips", "Copied texts to remember", n(0.0, 200.0, 10.0, "|none"), "For Super+V, until you log out; never what is marked secret"),
            s("clips_rows", "Height of the list", n(3.0, 40.0, 1.0, "lines"), "Delete takes the marked text out of it").when("clips!=0").expert(),
            s("clips_width", "Width of the texts", n(300.0, 3000.0, 20.0, "px"), "More room shows more of each text").when("clips!=0").expert(),
            s("clips_at", "Place of the list", Names(&["middle", "top", "bottom", "left", "right"]), "Where on the screen it opens").when("clips!=0"),
        ]),
    ]},
    Page { name: "Control center", icon: '\u{f062e}', groups: &[
        g("Control center", &[
            s("control_shows", "What is in it", Ideas(&["tiles sliders music notifications buttons", "sliders tiles buttons", "tiles buttons", "music sliders tiles notifications buttons", "buttons tiles sliders music notifications"]),
                "From the top to the bottom, Super+A opens it").note("some of tiles, sliders, music, notifications and buttons"),
            s("control_style", "Tiles look", Names(TileStyle::NAMES), "Boxes of letters, filled with color, or only the words"),
            s("control_columns", "Tiles beside each other", n(1.0, 6.0, 1.0, ""), "More of them make the menu less high"),
            s("control_notes", "Notifications in it", n(0.0, 10.0, 1.0, "|none"), "The newest ones; fewer if there is no room"),
            s("control_at", "Place of the control center", Names(MenuAt::NAMES), "Below its button, or anywhere else"),
            s("control_title", "Words above", Ideas(&["Control center", "", "Hello, {user}", "%H:%M", "%A, %d %B", "On for {up}"]), "Knows {user}, {host}, {up} and the codes of a clock").empty("nothing"),
            s("control_width", "Width of the menu", n(300.0, 1200.0, 20.0, "px"), "More room for long names").expert(),
        ]),
        g("Tiles", &[
            tile("tile_network", "Wi-Fi or cable", "On and off; its end shows all networks"),
            tile("tile_bluetooth", "Bluetooth tile", "Only shown if your computer has it"),
            tile("tile_quiet", "Do not disturb tile", "Notifications wait in the list"),
            tile("tile_night", "Night light tile", "Warmer colors, now or at your hours"),
            tile("tile_awake", "Stay awake", "No lock and no dark screen while it is on"),
            tile("tile_mode", "Power mode", "Save power, balanced or full speed"),
            tile("tile_saver", "Save power tile", "Snow and moving wallpapers stand still"),
            tile("tile_snow", "Snow tile", "Let it snow"),
            tile("tile_animations", "Animations tile", "Everything moves, or nothing does"),
            tile("tile_windows", "Tiles or free windows", "How windows share the screen"),
            tile("tile_sound", "Sound tile", "Mutes the speakers; its end shows every app"),
            tile("tile_mic", "Microphone tile", "Mutes the microphone"),
            tile("tile_language", "Keyboard tile", "Only shown if you have more than one layout"),
            tile("tile_ime", "Input method tile", "The language you type in, with Fcitx"),
            tile("tile_look", "Next look", "Puts on the next whole look"),
            tile("tile_wallpaper", "Next wallpaper", "Only shown if a folder of wallpapers takes turns"),
            tile("tile_screenshot", "Screenshot", "Of a part of the screen"),
            tile("tile_color", "Pick a color", "Copies a color from the screen"),
            tile("tile_overview", "Workspaces tile", "Shows all of them at once"),
            tile("tile_clipboard", "Clipboard tile", "Only shown if copied texts are remembered"),
            tile("tile_screen", "Screen off", "Until you touch the mouse or a key"),
        ]),
        g("Order, sliders and buttons", &[
            s("control_tiles", "Order of the tiles", Text, "From left to right, then the next line").expert()
                .note("some of network, bluetooth, quiet, night, awake, mode, snow, windows, sound, mic, saver, animations, language, ime,\n\
                # look, wallpaper, screenshot, color, overview, clipboard, screen, settings, lock, power, and your own from below"),
            s("control_sliders", "Sliders", Ideas(&["volume mic brightness", "volume", "volume brightness", "brightness volume mic", "volume mic"]), "Only those your computer has are shown").note("some of volume, mic and brightness"),
            s("control_buttons", "Buttons", Ideas(&["settings lock power", "lock power", "settings screenshot lock power", "color screenshot clipboard overview", "settings lock screen power"]), "The last row; everything that can be a tile").note("the same words as in control_tiles"),
        ]),
        g("Your own tiles", &[
            s("tile", "Your own tiles", Lines, "A name, one letter, and what a key can do").expert()
                .note("tile = Steam ᛋ run steam. A _ in the name is a space. With set and toggle it shows what is on"),
        ]),
    ]},
    Page { name: "Account", icon: '\u{f0004}', groups: &[
        g("You", &[
            s("account_name", "Your name", Text, "Other programs and the login screen use it, too").live(),
            s("nickname", "Nickname", Text, "What RuneWM calls you, such as on the lock screen").empty("your name"),
            s("account_picture", "Your picture", Pick(List::Photo), "Stands for you when you log in or unlock").empty("the rune of your name").live(),
        ]),
        g("Logging in", &[
            s("login_screen", "RuneWM's login screen", ON, "From the next start on. Off brings back the one before").live(),
            s("login_look", "Look of the login screen", Names(&["usual", "mine"]), "Yours is what your desktop looks like now").live(),
            s("auto_login", "Log in without a password", ON, "Whoever turns the computer on is in, so better only at home").live(),
        ]),
    ]},
    Page { name: "Lock screen", icon: '\u{f033e}', groups: &[
        g("Lock screen", &[
            s("lock", "Lock screen", Pick(List::Locks), "Super+L starts it. RuneWM has one of its own"),
            s("lock_after", "Lock after", n(0.0, 1440.0, 1.0, "min|never"), "Minutes without a key or the mouse. Films don't count"),
            s("lock_grace", "No password for the first", n(0.0, 120.0, 5.0, "s|not at all"), "When it locked by itself and you come right back").when("lock=own&lock_after!=0"),
            s("lock_off", "Screen off when locked, after", n(0.0, 60.0, 1.0, "min|as usual"), "Sooner than usual, as nobody is there anyway"),
            s("lock_sleep", "Lock before sleep", ON, "So it is locked when you open the lid again"),
        ]),
        g("How it looks", &[
            s("lock_wallpaper", "Wallpaper", Pick(List::Locked), "The one you have, or another one just for this").when(OWN_LOCK),
            s("lock_dim", "Darker by", n(0.0, 100.0, 5.0, "%"), "So the letters in front stand out").when(OWN_LOCK),
            s("lock_place", "Place of the password", Ideas(SPOTS.split_at(1).1), "Where on the screen it is").when(OWN_LOCK).note(WHERE),
            s("lock_face", "What stands for you", Names(Face::NAMES), "Your picture from the accounts, or the rune of your name").when(OWN_LOCK),
            s("lock_text", "Words below your name", Ideas(&["", "Welcome back", "On for {up}", "{host}", "ᚹᛖᛚᚲᛟᛗᛖ"]), "Knows {user}, {host}, {up} and the codes of a clock").when(OWN_LOCK).empty("nothing"),
            s("lock_title", "Words on the frame", Ideas(&["", "{host}", "ᚱᚢᚾᛖ", "Speak, friend, and enter"]), "Like the title of a window").when(OWN_LOCK).empty("nothing").expert(),
            s("lock_power", "Sleep, restart, shut down", ON, "Small buttons below the password").when(OWN_LOCK),
        ]),
        g("Password", &[
            s("lock_mask", "Each letter becomes", Ideas(&["runes", "•", "*", "█", "ᚠᚢᚦᚨᚱᚲ", "nothing"]), "Random runes, or letters you like. Nothing hides its length, too").when(OWN_LOCK),
        ]),
        g("Clock on the lock screen", &[
            s("lock_clock_place", "Place", Ideas(SPOTS), "Where it stands, or off").when(OWN_LOCK).note(WHERE),
            s("lock_clock", "Digits", Names(ClockStyle::NAMES), "What the time is made of").when("lock=own&lock_clock_place!=off"),
            s("lock_clock_size", "Size", n(1.0, 4.0, 1.0, "x"), "It gets smaller by itself where there is no room").when("lock=own&lock_clock_place!=off&lock_clock=blocks|digits|runes"),
            s("lock_clock_text", "Time", Ideas(&["%H:%M", "%H:%M:%S", "%I:%M"]), "The codes of a clock").when("lock=own&lock_clock_place!=off").expert(),
            s("lock_clock_date", "Date", Ideas(&["", "%A, %d %B", "%A", "%d.%m.%Y", "Week %V"]), "Stands below the time").when("lock=own&lock_clock_place!=off").empty("none"),
        ]),
        g("When a program needs your password", &[
            s("ask", "Who asks for it", Names(crate::asks::Asker::NAMES), "RuneWM itself, or another program such as KDE's"),
            s("ask_place", "Where it asks", Ideas(SPOTS.split_at(1).1), "Where on the screen the window is").when(OWN_ASK).note(WHERE),
            s("ask_dim", "Desktop behind it darker by", n(0.0, 100.0, 5.0, "%"), "So nothing takes your eyes off the question").when(OWN_ASK),
            s("ask_sign", "Sign above the question", Ideas(&["ᛉ", "ᚦ", "ᚱ", "\u{f033e}", ""]), "A rune, a symbol or a word. The usual one stands for protection").when(OWN_ASK).empty("none"),
            s("ask_title", "Words on its frame", Ideas(&["", "Who goes there?", "ᛉ", "{host}"]), "Like the title of a window").when(OWN_ASK).empty("nothing").expert(),
            s("ask_open", "The question comes", Names(Effect::OR_SAME), "How the window opens; same is like a menu").when("ask=own&animations=on&calm=off").expert(),
            s("ask_close", "The question goes", Names(Effect::OR_SAME), "How the window closes; same is like a menu").when("ask=own&animations=on&calm=off").expert(),
        ]),
        g("Coming and going", &[
            s("lock_open", "The lock comes", Names(Effect::OR_SAME), "How it covers the desktop").when("lock=own&animations=on&calm=off"),
            s("lock_close", "The lock goes", Names(Effect::OR_SAME), "What the right password does").when("lock=own&animations=on&calm=off"),
            s("lock_from", "Where it begins", Names(Way::NAMES), "Which part of the screen is first").when("lock=own&animations=on&calm=off"),
            s("lock_time", "Time it takes", n(0.0, 3000.0, 20.0, "ms"), "1000 ms are one second").when("lock=own&animations=on&calm=off").expert(),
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
        g("When you are away", &[
            s("screen_off", "Screen off after", n(0.0, 1440.0, 1.0, "min|never"), "Films and games keep it on"),
            s("suspend_after", "Sleep after", n(0.0, 1440.0, 5.0, "min|never"), "The computer sleeps until you wake it"),
        ]),
        g("Save power", &[
            s("save_power", "Save power", Names(SavePower::NAMES), "Snow, moving wallpapers and the light on frames stand still"),
        ]),
        g("Magnifier", &[
            s("zoom_step", "One step", n(5.0, 200.0, 5.0, "%"), "Hold Super and Ctrl and turn the wheel, or press Super and =").expert(),
            s("zoom_most", "Biggest", n(2.0, 30.0, 1.0, "x"), "It doesn't get closer than this").expert(),
            s("zoom_sharp", "Sharp pixels", ON, "Off makes them soft, which is nicer for pictures").expert(),
        ]),
        g("Color picker", &[
            s("pick_as", "Copy colors as", Names(ColorAs::NAMES), "Press Super+Shift+C and click on any color on the screen"),
        ]),
        g("Screenshots", &[
            s("shots_save", "Save them", ON, "As a file, in the folder below"),
            s("shots_folder", "Folder", Text, "It is made if it isn't there yet").note("a path such as ~/Pictures/Shots").empty("Screenshots, in your pictures").when("shots_save=on"),
            s("shots_name", "File name", Ideas(&["%Y-%m-%d_%H-%M-%S", "Screenshot %d-%m-%Y %H.%M.%S", "shot-%s"]), "Letters after a % stand for the date and the time").when("shots_save=on")
                .note("as for the program date").expert(),
            s("shots_copy", "Copy them", ON, "So you can paste them right away"),
            s("shots_pointer", "With the pointer", ON, "The arrow of the mouse is in the picture, too"),
            s("shots_delay", "Wait before", n(0.0, 30.0, 1.0, "s|no"), "Time to open a menu that should be in the picture"),
            s("shots_note", "Say when it is done", ON, "A notification with the name of the file"),
            s("shots_then", "Open with", Ideas(&["", "satty -f", "swappy -f", "gimp"]), "A program to draw on it, right after it was taken").empty("nothing").expert(),
        ]),
    ]},
    Page { name: "Sound", icon: '\u{f057e}', groups: &[
        g("Speakers", &[
            s("speakers", "Speakers", Pick(List::Speakers), "Where the sound comes out").live(),
            s("speakers_volume", "Volume", n(0.0, 100.0, 5.0, "%|silent"), "The volume keys change it too").live(),
            s("volume_most", "Loudest", n(20.0, 150.0, 5.0, "%"), "The keys and the wheel stop here; over 100 can sound bad"),
        ]),
        g("Microphone", &[
            s("microphone", "Microphone", Pick(List::Microphones), "What programs listen to").live(),
            s("microphone_volume", "Microphone volume", n(0.0, 100.0, 5.0, "%|silent"), "How loud others hear you").live(),
        ]),
        g("Sounds of the desktop", &[
            s("sound_note", "A notification comes", Pick(List::Sounds), "Not while you don't want to be disturbed").note("the name of a sound in ~/.local/share/sounds, or a path"),
            s("sound_warning", "A warning comes", Pick(List::Sounds), "Such as an empty battery").note("a name or a path"),
            s("sound_shot", "A screenshot is taken", Pick(List::Sounds), "Like the click of a camera").note("a name or a path"),
            s("sound_volume", "The volume changes", Pick(List::Sounds), "So you hear how loud it is now").note("a name or a path"),
            s("sound_welcome", "You log in", Pick(List::Sounds), "When the desktop is ready").note("a name or a path"),
            s("sounds_loud", "How loud they are", n(5.0, 100.0, 5.0, "%"), "Compared to everything else"),
        ]),
    ] },
    Page { name: "Notifications", icon: '\u{f009a}', groups: &[
        g("Notifications", &[
            s("notes", "Place", Names(Corner::NAMES), "Where notifications show up"),
            s("notes_style", "Style", Names(NoteStyle::NAMES), "A line has everything side by side, and cuts what is too long"),
            s("notes_width", "Width", n(240.0, 1000.0, 20.0, "px"), "More fits on a wide one"),
            s("notes_lines", "Lines of text", n(1.0, 20.0, 1.0, ""), "Longer messages are cut").when("notes_style!=line"),
            s("notes_picture", "Pictures", Names(NotePicture::NAMES), "The icon or the photo that comes with a message"),
            s("notes_newest_first", "Newest one first", ON, "Or a new one comes after those that are there"),
            s("notes_click", "A click on one", Names(NoteClick::NAMES), "Opens what it is about, or only takes it away"),
            s("notes_colors", "Colors", Text, "Of the name of the app, and of a warning").empty("as in the theme").note("#ff9ec4 #ff6b6b").expert(),
            s("notes_most", "At most at once", n(1.0, 20.0, 1.0, ""), "The oldest one makes room for a new one").expert(),
            s("notes_group", "One for each app", ON, "A new message takes the place of the last one of that app"),
            s("notes_gap", "Space between them", n(0.0, 60.0, 2.0, "px|as windows"), "From one notification to the next").expert(),
            s("notes_margin", "Distance from the edge", n(0.0, 200.0, 4.0, "px|as windows"), "From the side of the screen, and from the bar").expert(),
        ]),
        g("Time", &[
            s("notes_time", "Time on screen", n(1.0, 120.0, 1.0, "s"), "Unless the program wants something else"),
            s("notes_own_time", "Programs may choose the time", ON, "Off treats all of them the same").expert(),
            s("notes_warn_time", "Warnings stay for", n(0.0, 600.0, 10.0, "s|always"), "Things that can't wait, such as an empty battery"),
            s("notes_wait", "Wait while you read", ON, "They stay as long as the pointer is on one"),
            s("notes_countdown", "Time that is left", Names(Countdown::NAMES), "A line that gets shorter, or letters that run out"),
        ]),
        g("Quick display", &[
            s("quick", "Show it", Names(QuickShow::NAMES), "After a key for the volume or the light, for a moment"),
            s("quick_for", "What it shows", Text, "Volume, mic, brightness, language, caps and workspace").when("quick!=off")
                .note("some of the words volume, mic, brightness, language, caps and workspace").expert(),
            s("quick_at", "Place", Names(QuickAt::NAMES), "It stands upright at the left and at the right").when("quick!=off"),
            s("quick_style", "Style", Names(QuickStyle::NAMES), "Runes light up one after the other").when("quick!=off"),
            s("quick_letters", "Its letters", Ideas(&["█░", "▮▯", "●○", "■□", "◆◇", "=-", "#."]), "A full one, and an empty one").when("quick!=off&quick_style=blocks"),
            s("quick_length", "Length", n(6.0, 60.0, 2.0, ""), "In letters").when("quick!=off&quick_style!=number").expert(),
            s("quick_words", "Number beside it", ON, "Such as 45%").when("quick!=off&quick_style!=number"),
            s("quick_colors", "Colors of the display", Text, "From its beginning to its end").empty("the accent colors").when("quick!=off&quick_style!=number").expert(),
            s("quick_time", "Time on screen", n(0.5, 10.0, 0.5, "s"), "It starts again with every key").when("quick!=off"),
        ]),
        g("Do not disturb", &[
            s("quiet", "Do not disturb", ON, "Only warnings come through"),
            s("quiet_hours", "Every day", Ideas(&["off", "22:00-07:00", "23:00-08:00", "08:00-17:00"]), "Quiet between these times")
                .note("off, on, or a time such as 22:00-07:00"),
            s("quiet_fullscreen", "In fullscreen", ON, "Nothing pops up over a game or a film"),
            s("quiet_apps", "Apps that stay silent", Text, "Their names, with commas; you still find them in the bar").empty("none"),
        ]),
    ]},
    Page { name: "Mouse", icon: '\u{f037d}', groups: &[
        g("Mouse", &[
            s("mouse_speed", "Pointer speed", n(-1.0, 1.0, 0.05, "|normal"), "From -1, very slow, to 1, very fast"),
            s("mouse_accel", "Acceleration", ON, "Quick moves go further; many players turn it off"),
            s("left_handed", "Left-handed", ON, "Swaps the left and the right button"),
            s("scroll_speed", "Scroll speed", n(0.1, 10.0, 0.1, "x"), "2 scrolls twice as far"),
            s("natural_scroll", "Natural scrolling", ON, "The page follows your finger, as on a phone"),
            s("middle_click", "Both buttons are the middle one", ON, "For a mouse without a wheel to press"),
            s("scroll_button", "Hold a button to scroll", Names(HoldScroll::NAMES), "Move the mouse to scroll while you hold it"),
        ]),
        g("Touchpad", &[
            s("touchpad", "Touchpad", Names(Pad::NAMES), "It can rest while a mouse is plugged in"),
            s("touchpad_speed", "Pointer speed on the touchpad", n(-1.0, 1.0, 0.05, "|normal"), "From -1, very slow, to 1, very fast"),
            s("touchpad_scroll", "Scroll speed on the touchpad", n(0.1, 10.0, 0.1, "x"), "2 scrolls twice as far"),
            s("touchpad_scroll_with", "Scroll with", Names(PadScroll::NAMES), "Two fingers anywhere, or one along the right edge"),
            s("touchpad_tap", "Tap to click", ON, "A tap is a click, a tap with two fingers a right click"),
            s("touchpad_natural", "Natural scrolling on the touchpad", ON, "The page follows your fingers, as on a phone"),
            s("touchpad_typing", "Touchpad rests while you type", ON, "So the hand on it does nothing by accident"),
            s("touchpad_click", "Right click with", Names(PadClick::NAMES), "For touchpads that can be pressed down"),
            s("touchpad_drag", "Tap and hold to drag", ON, "Tap twice, stay on it the second time, and move").when("touchpad_tap=on"),
            s("touchpad_drag_lock", "Keep dragging", ON, "Lift the finger for a moment without dropping it").when("touchpad_tap=on&touchpad_drag=on"),
        ]),
        g("Swipes with three fingers", &[
            deed("swipe3_left", "To the left", "Workspaces and the overview follow your fingers"),
            deed("swipe3_right", "To the right", "Three fingers on the touchpad, moved to the right"),
            deed("swipe3_up", "Up", "Three fingers on the touchpad, moved up"),
            deed("swipe3_down", "Down", "Three fingers on the touchpad, moved down"),
        ]),
        g("Swipes with four fingers", &[
            deed("swipe4_left", "Four to the left", "Four fingers on the touchpad, moved to the left"),
            deed("swipe4_right", "Four to the right", "Four fingers on the touchpad, moved to the right"),
            deed("swipe4_up", "Four up", "Four fingers on the touchpad, moved up"),
            deed("swipe4_down", "Four down", "Four fingers on the touchpad, moved down"),
            s("swipe_length", "Length of a swipe", n(20.0, 600.0, 10.0, "px"), "How far your fingers go until it counts").expert(),
        ]),
        g("Pointer", &[
            s("cursor", "Pointer theme", Pick(List::Cursors), "What the mouse pointer looks like"),
            s("cursor_size", "Pointer size", n(8.0, 256.0, 4.0, "px"), "Bigger is easier to find"),
            s("cursor_hide", "Hide the pointer after", n(0.0, 600.0, 1.0, "s|never"), "Until the mouse moves again"),
            s("cursor_shake", "Shake to find it", n(0.0, 10.0, 1.0, "x|off"), "Shake the mouse and the pointer is this much bigger").when("animations=on||cursor_shake!=0"),
        ]),
        g("Rune trail", &[
            s("cursor_trail", "Letters behind the pointer", Ideas(&["", "ᚠᚢᚦᚨᚱᚲ", "❄ * ·", "✦ ✧ ·", "♥ ♡", "01"]), "They fade away, and games and films don't get them").empty("none"),
            s("cursor_trail_way", "They", Names(TrailWay::NAMES), "The way of each letter after the pointer has left it").when("cursor_trail!="),
            s("cursor_trail_size", "Size of the letters", n(0.5, 4.0, 0.5, "x"), "1 is as big as normal text").when("cursor_trail!=").expert(),
            s("cursor_trail_colors", "Colors of the trail", Text, "One or more, each letter takes one").empty("the accent color").when("cursor_trail!=").expert(),
            s("cursor_trail_time", "They last", n(100.0, 5000.0, 100.0, "ms"), "Until a letter is gone").when("cursor_trail!=").expert(),
        ]),
    ]},
    Page { name: "Keyboard", icon: '\u{f030c}', groups: &[
        g("Keyboard", &[
            s("keyboard", "Layout", Pick(List::Layouts), "Type two with a comma to have both, such as us,vn").note("one or more, such as us,vn"),
            s("keyboard_options", "Special keys", Pick(List::KeyOptions), "What Caps Lock does, or which keys change the layout")
                .note("options of XKB, such as caps:escape,grp:alt_shift_toggle"),
            s("numlock", "Num Lock at the start", ON, "The number block types numbers right away"),
            s("repeat_delay", "Key repeat starts after", n(100.0, 2000.0, 25.0, "ms"), "How long a key is held down before it repeats"),
            s("repeat_rate", "Key repeat speed", n(1.0, 200.0, 5.0, "/s"), "Letters per second while a key is held down"),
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
        g("Started with the desktop", &[
            s("start", "Started with the desktop", Lines, "They start together with RuneWM").note("as many as you like"),
            s("start_apps", "Apps that ask for it", ON, "Such as a chat with \"start at login\" turned on"),
        ]),
        g("Variables for programs", &[
            s("env", "Variables for programs", Lines, "NAME=value, for everything that is started from here").expert().note("such as EDITOR=nano"),
        ]),
        g("When something happens", &[
            s("on", "When something happens", Lines, "An event and a command").expert()
                .note("the events are open, close, focus, title, state, move, workspace, mode, lock, unlock, screen, settings, share and quit.\n\
                # The command knows more from RUNEWM_WINDOW, RUNEWM_APP, RUNEWM_TITLE, RUNEWM_WORKSPACE and RUNEWM_MODE.\n\
                # on = open notify-send \"$RUNEWM_APP\" \"$RUNEWM_TITLE\""),
        ]),
    ]},
    Page { name: "Rules", icon: '\u{f0279}', groups: &[
        g("Rules for windows", &[
            s("rule", "Rules for windows", Lines, "What happens to the windows of a program as they open")
                .note("first whose they are, then what happens. app: and title: look for a part of the name.\n\
                # float, tile, top (over everything), maximize, fullscreen, workspace 3, stay (don't go there with it),\n\
                # size 800 600 or size 50% 50%, at 100 100 or at 10% 10%, opacity 90, and settings such as frame=double\n\
                # rule = app:mpv title:\"my film\" float top size 40% 40% at 58% 56%").expert(),
        ]),
    ]},
    Page { name: "System", icon: '\u{f02fd}', groups: &[
        g("This window", &[
            s("settings_width", "Width of the settings", n(800.0, 3000.0, 20.0, "px"), "As far as the screen has room").expert(),
            s("settings_height", "Height of the settings", n(480.0, 2000.0, 20.0, "px"), "A higher one shows more lines at once").expert(),
            s("settings_page", "Opens with", Names(FirstPage::NAMES), "The first page, or the one you were on"),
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

/// A word for a value that doesn't say enough by itself.
pub fn word(key: &str, value: &str) -> Option<&'static str> {
    Some(match (key, value) {
        ("rotate", "0") => "as it is",
        ("rotate", "90") => "90° to the right",
        ("rotate", "180") => "upside down",
        ("rotate", "270") => "90° to the left",
        ("frame", "own") => "Runeframe",
        ("open" | "close", "runes") => "Runecast",
        ("open" | "close", "own") => "own shader",
        ("switch" | "menu_open" | "menu_close" | "dock_open" | "dock_close" | "notes_open" | "notes_close" | "lock_open" | "lock_close" | "ask_open" | "ask_close" | "welcome" | "farewell", "runes") => "Runecast",
        ("ask_open" | "ask_close" | "dock_open" | "dock_close", "same") => "same as menus",
        ("ask", "own") => "RuneWM",
        ("ask", "other") => "another program",
        ("menu_open" | "menu_close" | "notes_open" | "notes_close" | "lock_open" | "lock_close" | "welcome" | "farewell", "same") => "same as windows",
        ("menu_open" | "menu_close" | "notes_open" | "notes_close" | "lock_open" | "lock_close" | "ask_open" | "ask_close" | "dock_open" | "dock_close" | "welcome" | "farewell", "own") => "own shader",
        ("login_look", "usual") => "the usual one",
        ("login_look", "mine") => "yours",
        ("login_look", "older") => "an older one of yours",
        ("open_from", "auto") => "where the window is",
        ("close_to", "auto") => "where the window is",
        ("menu_from", "auto") => "the side of its button",
        ("notes_from", "auto") => "the side they are at",
        ("menu_from", "pointer") => "the button itself",
        ("wallpaper_from" | "lock_from" | "welcome_from", "auto") => "auto, the middle",
        ("open_from" | "close_to" | "menu_from" | "notes_from" | "wallpaper_from" | "lock_from" | "welcome_from", way) => match way {
            "center" => "the middle",
            "edges" => "all the edges",
            "left" => "the left",
            "right" => "the right",
            "top" => "the top",
            "bottom" => "the bottom",
            "topleft" => "the top left corner",
            "topright" => "the top right corner",
            "bottomleft" => "the bottom left corner",
            "bottomright" => "the bottom right corner",
            "doors" => "the middle line, like a door",
            "curtain" => "both sides, like a curtain",
            "pointer" => "the pointer",
            "random" => "somewhere else each time",
            _ => return None,
        },
        ("switch_way", "auto") => "like the bar",
        ("switch_way", "across") => "side by side",
        ("switch_way", "down") => "below each other",
        ("pick_as", "hex") => "#ff9ec4",
        ("pick_as", "plain") => "ff9ec4",
        ("pick_as", "rgb") => "rgb(255, 158, 196)",
        ("pick_as", "hsl") => "hsl(336, 100%, 81%)",
        ("cursor_trail_way", "fall") => "fall down",
        ("cursor_trail_way", "rise") => "rise up",
        ("cursor_trail_way", "burst") => "fly apart",
        ("cursor_trail_way", "stay") => "stay there",
        ("float_place" | "pocket_at", "middle") => "in the middle",
        ("pocket_at", "top") => "at the top",
        ("pocket_at", "bottom") => "at the bottom",
        ("pocket_at", "left") => "on the left",
        ("pocket_at", "right") => "on the right",
        ("ime_shows", "name") => "the whole name",
        ("ime_shows", "icon") => "only an icon",
        ("settings_page", "first") => "the first page",
        ("settings_page", "last") => "the last page you saw",
        ("float_place", "mouse") => "at the mouse",
        ("float_place", "room") => "where there is room",
        ("title_double" | "title_middle" | "title_right", what) => match what {
            "maximize" => "as big as possible",
            "minimize" => "hides it",
            "float" => "floats it, or tiles it",
            "top" => "keeps it on top",
            "close" => "closes it",
            "menu" => "opens its menu",
            _ => return None,
        },
        ("title_wheel", "opacity") => "makes it see-through",
        ("title_wheel", "workspace") => "takes it to the next workspace",
        ("icons_open", "double") => "a double click",
        ("icons_open", "single") => "one click",
        ("dock_windows", "all") => "of all workspaces",
        ("dock_windows", "here") => "of this workspace",
        ("dock_windows", "off") => "not shown",
        ("dock_hide", "windows") => "when a window needs the room",
        ("dock_icons", "letters") => "typed letters",
        ("dock_icons", "signs") => "simple signs",
        ("dock_marks", "number") => "number of windows",
        ("dock_marks", "tile") => "a tile behind them",
        ("dock_marks", "off") => "nothing",
        ("dock_start", "hop") => "it hops",
        ("dock_start", "runes") => "it rolls through runes",
        ("dock_start", "off") => "nothing happens",
        ("dock_again", "next") => "goes to its next window",
        ("dock_again", "hide") => "hides its windows",
        ("dock_again", "nothing") => "does nothing",
        ("wallpaper_as", "letters") => "letters (ASCII art)",
        ("wallpaper_as", "picture") => "normal pictures",
        ("wallpaper_change", "runes") => "Runecast",
        ("wallpaper_fit", "fill") => "scale until it fills all",
        ("wallpaper_fit", "fit") => "fit, so all of it shows",
        ("wallpaper_fit", "stretch") => "stretch",
        ("wallpaper_fit", "center") => "center, as big as it is",
        ("wallpaper_fit", "tile") => "tile, side by side",
        ("wallpaper_colors", "own") => "its own",
        ("wallpaper_colors", "theme") => "from the theme",
        ("wallpaper_order", "name") => "by name",
        ("icons_plate", "none") => "nothing",
        ("icons_mark", "invert") => "swapped colors",
        ("icons_arrive", "wave") => "one after the other",
        ("icons_arrive", "drop") => "falling into place",
        ("save_power", "battery") => "on battery",
        ("window_mode", "tiles") => "tiles, like Hyprland",
        ("tiling", "halves") => "each new one takes half",
        ("tiling", "main") => "one big, the others beside it",
        ("tiling", "tabs") => "one at a time, with tabs",
        ("main_side", "left") => "on the left",
        ("main_side", "right") => "on the right",
        ("main_side", "top") => "at the top",
        ("main_side", "bottom") => "at the bottom",
        ("main_side", "middle") => "in the middle",
        ("new_place", "after") => "after the active one",
        ("new_place", "first") => "to the front",
        ("new_place", "last") => "to the end",
        ("menu_lines", "crumble") => "turn into runes",
        ("menu_lines", "wipe") => "letter by letter",
        ("menu_lines", "slide") => "move aside",
        ("menu_lines", "off") => "at once",
        ("menu_mark", "panel") => "on a panel",
        ("menu_mark", "line") => "a line beside it",
        ("menu_mark", "letter") => "a letter in front",
        ("menu_mark", "invert") => "bright",
        ("apps_at" | "power_at", "button") => "at its button",
        ("apps_icons", "runes") => "rune tiles",
        ("apps_order", "often") => "most used first",
        ("apps_order", "last") => "last used first",
        ("power_view", "row") => "side by side",
        ("windows_view", "pictures") => "small windows",
        ("windows_of", "workspace") => "this workspace",
        ("touchpad", "alone") => "only without a mouse",
        ("touchpad_click", "usual") => "what is usual for it",
        ("touchpad_click", "areas") => "the lower right corner",
        ("touchpad_click", "fingers") => "two fingers",
        ("touchpad_scroll_with", "fingers") => "two fingers",
        ("touchpad_scroll_with", "edge") => "the right edge",
        ("scroll_button", "middle") => "the middle one",
        ("scroll_button", "back") => "the back button",
        ("scroll_button", "forward") => "the forward button",
        ("overview_shows", "names") => "names in boxes",
        ("alone", "same") => "like all others",
        ("menu_frame", "same") => "as around windows",
        ("menu_frame", "own") => "your own letters",
        ("title_bold" | "shadow_of", "active") => "the active window",
        ("title_bold", "always") => "all windows",
        ("buttons_when", "active") => "on the active window",
        ("buttons_when", "always") => "on all windows",
        ("title_bold", "never") => "no window",
        ("buttons_when", "pointer") => "with the pointer there",
        ("shadow_of", "all") => "all windows",
        ("shadow_of", "floating") => "free windows",
        ("notes_click", "open") => "opens it",
        ("notes_click", "close") => "takes it away",
        ("power_look", "ascii") => "typed",
        ("power_look", "lines") => "drawn with lines",
        ("power_look", "runes") => "runes",
        ("power_look", "own") => "your own",
        ("alone", "close") => "no gaps around it",
        ("alone", "bare") => "no gaps and no frame",
        ("focus_edge", "around") => "to the first one",
        ("focus_edge", "workspace") => "to the next workspace",
        ("window_mode", "free") => "free, like Windows",
        ("new_tiles", "auto") => "where there is more room",
        ("behind", "color") => "background color",
        ("notes", "topright") => "top right",
        ("notes", "topleft") => "top left",
        ("notes", "bottomright") => "bottom right",
        ("notes", "bottomleft") => "bottom left",
        ("notes", "top") => "top middle",
        ("notes", "bottom") => "bottom middle",
        ("notes_countdown", "off") => "not shown",
        ("curve" | "open_curve" | "close_curve" | "move_curve" | "switch_curve", curve) => match curve {
            "soft" => "soft, slows down at the end",
            "0 0 1 1" => "steady",
            "0.3 0 0.2 1" => "slow start and end",
            "0.34 1.56 0.64 1" => "bouncy",
            "0.68 -0.4 0.3 1.4" => "swinging",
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
            "25 10 50 80" => "the middle",
            "maximize" => "the whole screen",
            "off" => "nothing happens",
            _ => return None,
        },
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
        assert_eq!(["theme", "widget_clock_zoom", "nothing"].map(lives), ["Theme", "Desktop › Size of a single widget", ""]);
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
            let all = longest + if unit.len() > 1 { unit.chars().count() + !unit.starts_with('/') as usize } else { unit.chars().count() };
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
