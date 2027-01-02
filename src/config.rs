//! `~/.config/runewm/config`: `key = value` lines, `#` starts a comment. Anything missing keeps its default.
//! The file is read again whenever it changes.

use std::{
    hash::{DefaultHasher, Hash, Hasher},
    io::Read,
    os::fd::{AsRawFd, FromRawFd, OwnedFd},
    path::PathBuf,
    rc::Rc,
    time::Duration,
};

use smithay::input::keyboard::XkbConfig;
use smithay::reexports::calloop::{
    Interest, LoopHandle, Mode, PostAction,
    generic::Generic,
    timer::{TimeoutAction, Timer},
};

use crate::{
    display::{Night, Screen},
    chimes::Chimes,
    control::{Control, TILES},
    keys::{Binds, DEFAULT_BINDS},
    layout::{NewPlace, Plan, Tiling},
    motion::Curve,
    news::EVENTS,
    rules::Rule,
    settings::{self, What},
    shapes::Blend,
    signs::Signs,
    snap::{Snap, Zone},
    source,
    state::Rune,
    text::{Rgb, char_cols, text_cols},
    theme::{self, Theme},
    ways::{Pattern, Travel, Way},
};

/// What moves for ever stands still now, to save power.
pub static RESTING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Choices that have a name in the config file.
macro_rules! named {
    ($(#[$doc:meta])* $name:ident { $($(#[$note:meta])* $var:ident = $text:literal),* $(,)? }) => {
        $(#[$doc])*
        #[derive(Clone, Copy, PartialEq, Eq, Debug)]
        pub enum $name { $($(#[$note])* $var),* }
        impl $name {
            pub const NAMES: &[&str] = &[$($text),*];
            #[allow(dead_code)]
            pub const fn name(self) -> &'static str {
                match self { $(Self::$var => $text),* }
            }
        }
        impl $crate::config::Field for $name {
            fn read(text: &str) -> Option<Self> {
                match text { $($text => Some(Self::$var),)* _ => None }
            }
            fn text(&self) -> String {
                match self { $(Self::$var => $text),* }.into()
            }
        }
    };
}
pub(crate) use named;

named!(/// The lines around windows. Retro is brackets and double lines, own is whatever is in `frame_text`.
    Frame { Round = "round", Square = "square", Double = "double", Retro = "retro", Own = "own" });
named!(Title { Left = "left", Center = "center", Off = "off" });
named!(/// When the buttons of a window can be seen. They work at any time.
    ButtonsWhen { Always = "always", Active = "active", Pointer = "pointer" });
named!(TitleBold { Active = "active", Always = "always", Never = "never" });
named!(ShadowOf { All = "all", Active = "active", Floating = "floating" });
named!(/// The frame of menus, notifications and widgets.
    PanelFrame { Same = "same", Round = "round", Square = "square", Double = "double", Retro = "retro", Own = "own" });
named!(/// How a line leaves a list: its letters turn into runes first, or go from the last to the first, or all of it moves aside.
    LinesGo { Crumble = "crumble", Wipe = "wipe", Slide = "slide", Off = "off" });
named!(Degrees { Celsius = "celsius", Fahrenheit = "fahrenheit" });
named!(NoteClick { Open = "open", Close = "close" });
named!(Buttons { Icons = "icons", Dots = "dots", Text = "text", Off = "off" });
named!(Side { Right = "right", Left = "left" });
named!(Bar { Top = "top", Bottom = "bottom", Left = "left", Right = "right", Off = "off" });
named!(/// Pills is one for each part, island is one for all of them, boxes are [ brackets ].
    BarStyle { Pills = "pills", Island = "island", Boxes = "boxes", Solid = "solid", Slim = "slim" });
named!(/// Where a bar goes that is shorter than the screen.
    Align { Start = "start", Middle = "middle", End = "end" });
named!(Shows { Both = "both", Icons = "icons", Text = "text" });
named!(GraphStyle { Bars = "bars", Blocks = "blocks", Dots = "dots", Line = "line", Letters = "letters" });
named!(CpuShows { Both = "both", Graph = "graph", Number = "number" });
named!(RamShows { Used = "used", Total = "total", Percent = "percent", Free = "free" });
named!(TitleShows { Title = "title", App = "app", Both = "both" });
named!(/// What marks the current workspace.
    Marker { Block = "block", Line = "line", Frame = "frame", Letter = "letter", Dots = "dots" });
named!(/// What a workspace without windows shows.
    Empty { Dot = "dot", Letter = "letter", Hidden = "hidden" });
named!(BarWheel { Workspaces = "workspaces", Windows = "windows", Volume = "volume", Off = "off" });
named!(/// How windows come and go.
    Effect { Runes = "runes", Unroll = "unroll", Glitch = "glitch", Pop = "pop", Slide = "slide", Fade = "fade", Own = "own", Off = "off" });
named!(/// What shows where a window can be seen through.
    Behind { Clear = "clear", Colour = "color" });
named!(/// How workspaces change.
    Switch { Slide = "slide", Runes = "runes", Unroll = "unroll", Glitch = "glitch", Fade = "fade", Off = "off" });
named!(/// What becomes of a window that has no wish of its own.
    WindowMode { Tiles = "tiles", Free = "free" });
named!(/// Which side of a tile the next one takes.
    NewTiles { Auto = "auto", Right = "right", Below = "below" });
named!(/// What a window looks like that has the whole screen to itself.
    Alone { Same = "same", Close = "close", Bare = "bare" });
named!(/// When a touchpad does something.
    Pad { On = "on", Off = "off", Alone = "alone" });
named!(/// What makes a press on a touchpad a right click.
    PadClick { Usual = "usual", Areas = "areas", Fingers = "fingers" });
named!(PadScroll { Fingers = "fingers", Edge = "edge" });
named!(HoldScroll { Off = "off", Middle = "middle", Back = "back", Forward = "forward" });
named!(/// What shows which line of a menu is meant.
    MenuMark { Panel = "panel", Line = "line", Letter = "letter", Invert = "invert" });
named!(/// Where a menu opens. Button is at what opened it in the bar.
    MenuAt { Middle = "middle", Top = "top", Bottom = "bottom", Left = "left", Right = "right", Button = "button" });
named!(AppsView { List = "list", Grid = "grid" });
named!(AppIcons { Off = "off", Runes = "runes", Signs = "signs", Pictures = "pictures" });
named!(AppOrder { Name = "name", Often = "often", Last = "last" });
named!(PowerView { Row = "row", List = "list" });
named!(PowerLook { Ascii = "ascii", Lines = "lines", Runes = "runes", Symbols = "symbols", Own = "own" });

/// What the user wants to see for each entry of the power menu; nothing is the usual.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PowerSigns(pub String, pub String, pub String, pub String, pub String, pub String, pub String, pub String, pub String);

impl PowerSigns {
    pub fn all(&self) -> [&str; 9] {
        [&self.0, &self.1, &self.2, &self.3, &self.4, &self.5, &self.6, &self.7, &self.8]
    }
}
named!(WindowsView { List = "list", Pictures = "pictures" });
named!(WindowsOf { All = "all", Workspace = "workspace" });
named!(OverviewShows { Windows = "windows", Names = "names" });
named!(/// What is behind the last window when a key goes on.
    Beyond { Stop = "stop", Around = "around", Workspace = "workspace" });
named!(/// What becomes of a picture on the wallpaper.
    Paper { Letters = "letters", Picture = "picture" });
named!(/// How a picture gets as big as the screen.
    Fit { Fill = "fill", Whole = "fit", Stretch = "stretch", Center = "center", Tile = "tile" });
named!(/// What stays of a picture that is too big.
    Keep { Center = "center", Top = "top", Bottom = "bottom", Left = "left", Right = "right" });
named!(/// The colours of a picture.
    Inks { Own = "own", Theme = "theme", Gray = "gray" });
named!(/// How the next wallpaper comes.
    Change { Runes = "runes", Unroll = "unroll", Glitch = "glitch", Slide = "slide", Fade = "fade", Off = "off" });
named!(/// Which picture of the folder is next.
    PaperOrder { Name = "name", Random = "random" });
named!(/// When things that would move for ever stand still.
    SavePower { Never = "never", Battery = "battery", Always = "always" });
named!(Fall { Down = "down", Up = "up" });
named!(/// What an icon on the desktop looks like: drawn with letters, a symbol, or the picture other desktops have.
    IconLook { Letters = "letters", Symbols = "symbols", Pictures = "pictures" });
named!(/// Own is wherever the user put them.
    IconOrder { Own = "own", Name = "name", Kind = "kind", Date = "date", Size = "size" });
named!(/// Where the name of an icon is.
    NameAt { Below = "below", Beside = "beside" });
named!(/// What is behind an icon.
    Plate { None = "none", Panel = "panel", Frame = "frame" });
named!(/// How an icon looks that is picked, or under the pointer.
    Mark { Panel = "panel", Frame = "frame", Corners = "corners", Invert = "invert" });
named!(/// How the icons come when the desktop can be seen again.
    Arrive { Fade = "fade", Wave = "wave", Drop = "drop", Off = "off" });
named!(Clicks { Double = "double", Single = "single" });
named!(WidgetFrame { Frame = "frame", Panel = "panel", None = "none" });
named!(/// What the big numbers of the clock are made of.
    ClockStyle { Blocks = "blocks", Runes = "runes", Digits = "digits", Lines = "lines", Hands = "hands", Binary = "binary", Plain = "plain" });
named!(/// What the graph on the desktop is about.
    GraphOf { Cpu = "cpu", Memory = "memory", Download = "download", Upload = "upload" });
named!(/// Where notifications show up.
    Corner { TopRight = "topright", Top = "top", TopLeft = "topleft", BottomRight = "bottomright", Bottom = "bottom", BottomLeft = "bottomleft" });
named!(NoteStyle { Card = "card", Small = "small", Line = "line" });
named!(NotePicture { Off = "off", Picture = "picture", Letters = "letters" });
named!(/// The way letters behind the pointer go.
    TrailWay { Fall = "fall", Rise = "rise", Burst = "burst", Stay = "stay" });
named!(/// How a picked color is written.
    ColorAs { Hex = "hex", Plain = "plain", Rgb = "rgb", Hsl = "hsl" });

/// What the pointer does by itself.
#[derive(Clone, Debug, PartialEq)]
pub struct Pointing {
    /// how many times as big it gets when the mouse is shaken; 0 is off
    pub shake: f32,
    /// letters that stay behind it
    pub trail: String,
    /// in milliseconds
    pub trail_time: i32,
    pub trail_colors: Blend,
    pub trail_size: f32,
    pub trail_way: TrailWay,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Zooming {
    /// percent
    pub step: i32,
    pub most: f32,
    pub sharp: bool,
}

named!(/// Where a window comes out of its pocket.
    PocketAt { Middle = "middle", Top = "top", Bottom = "bottom", Left = "left", Right = "right" });

/// How windows come out of their pockets.
#[derive(Clone, Debug, PartialEq)]
pub struct Pockets {
    pub at: PocketAt,
    /// percent of the room
    pub wide: i32,
    pub high: i32,
    /// a click beside it puts it back
    pub away: bool,
}

named!(/// What the button for the input method says.
    ImeShows { Letters = "letters", Name = "name", Icon = "icon" });
named!(/// The page the settings open with.
    FirstPage { First = "first", Last = "last" });

named!(/// Where a new floating window opens.
    FloatPlace { Middle = "middle", Mouse = "mouse", Room = "room" });
named!(/// What a press on a title does.
    TitleDoes { Nothing = "nothing", Maximize = "maximize", Fullscreen = "fullscreen", Minimize = "minimize", Float = "float", Top = "top", Close = "close", Menu = "menu" });
named!(TitleWheel { Nothing = "nothing", Opacity = "opacity", Workspace = "workspace" });
named!(/// When the quick display comes after a key.
    QuickShow { Auto = "auto", On = "on", Off = "off" });
named!(QuickStyle { Blocks = "blocks", Line = "line", Runes = "runes", Number = "number" });
named!(QuickAt { Bottom = "bottom", Top = "top", Middle = "middle", Left = "left", Right = "right" });
named!(Countdown { Off = "off", Line = "line", Letters = "letters" });

impl Frame {
    /// Whether it is written in letters, on the grid.
    pub fn written(self) -> bool {
        matches!(self, Self::Retro | Self::Own)
    }
}

impl Effect {
    /// Whether a shader does it, with a picture of the window.
    pub fn magic(self) -> bool {
        matches!(self, Self::Runes | Self::Unroll | Self::Glitch | Self::Own)
    }

    /// The choices of things that may do as windows do.
    pub const OR_SAME: &[&str] = &["same", "runes", "unroll", "glitch", "pop", "slide", "fade", "own", "off"];
}

/// More about notifications.
#[derive(Clone, Debug, PartialEq)]
pub struct Cards {
    pub style: NoteStyle,
    pub width: i32,
    /// of the text
    pub lines: i32,
    /// this many at once
    pub most: i32,
    pub picture: NotePicture,
    pub countdown: Countdown,
    /// as long as the pointer is on one
    pub wait: bool,
    /// programs may say how long theirs stay
    pub own_time: bool,
    /// seconds for warnings; 0 is until they are clicked
    pub warn_time: i32,
    /// one for each program
    pub group: bool,
    /// 0 is as between windows, for both
    pub gap: i32,
    pub margin: i32,
    pub quiet_full: bool,
    pub quiet_hours: Night,
    /// parts of the names of programs, with commas between them
    pub quiet_apps: String,
    /// of the name of the program: usually, and in a warning. The frame of a warning has it, too
    pub colors: Blend,
    /// the newest one is where the first one would be
    pub newest_first: bool,
    /// a click only takes it away
    pub click: NoteClick,
}

impl Default for Cards {
    fn default() -> Self {
        Self {
            style: NoteStyle::Card, width: 400, lines: 5, most: 20, picture: NotePicture::Off, countdown: Countdown::Off, wait: true, own_time: true, warn_time: 0,
            group: false, gap: 0, margin: 0, quiet_full: false, quiet_hours: Night::Off, quiet_apps: String::new(),
            colors: Blend::default(), newest_first: false, click: NoteClick::Open,
        }
    }
}

/// The display that comes for a moment after a key for the volume or the light.
#[derive(Clone, Debug, PartialEq)]
pub struct Quick {
    pub show: QuickShow,
    /// for which things, by their names
    pub of: String,
    pub style: QuickStyle,
    /// a full one and an empty one
    pub letters: String,
    pub at: QuickAt,
    /// letters
    pub length: i32,
    /// seconds
    pub time: f32,
    /// from its beginning to its end; none is the accents
    pub colors: Blend,
    /// the number beside the level
    pub words: bool,
}

impl Default for Quick {
    fn default() -> Self {
        Self { show: QuickShow::Auto, of: "volume mic brightness language".into(), style: QuickStyle::Blocks, letters: "█░".into(), at: QuickAt::Bottom, length: 20, time: 1.5, colors: Blend::default(), words: true }
    }
}

/// Pictures of the screen.
#[derive(Clone, Debug, PartialEq)]
pub struct Shots {
    /// empty is Screenshots in the folder for pictures
    pub folder: String,
    /// as for `date`
    pub name: String,
    pub save: bool,
    pub copy: bool,
    pub pointer: bool,
    /// seconds
    pub delay: i32,
    pub note: bool,
    /// a program that gets the file
    pub then: String,
}

impl Default for Shots {
    fn default() -> Self {
        Self { folder: String::new(), name: "%Y-%m-%d_%H-%M-%S".into(), save: true, copy: true, pointer: false, delay: 0, note: true, then: String::new() }
    }
}

/// More about the bar.
#[derive(Clone, Debug, PartialEq)]
pub struct BarLook {
    /// percent of the screen
    pub length: i32,
    pub align: Align,
    pub gap: i32,
    pub radius: i32,
    pub border: i32,
    /// nothing is the frame's
    pub border_colors: Blend,
    /// nothing is the theme's, for these three
    pub colors: Blend,
    pub text: Blend,
    pub icons: Blend,
    pub shows: Shows,
    pub bold: bool,
    pub separator: String,
    pub icon: i32,
    pub tray: i32,
    pub tips: bool,
    /// on what has no use of its own for it
    pub wheel: BarWheel,
    /// small parts side by side are in one box
    pub join: bool,
    /// free on both sides of what is in the middle, in percent of the bar
    pub air: i32,
    pub apps_icon: String,
    pub graph: GraphStyle,
    pub graph_length: i32,
    pub cpu: CpuShows,
    pub ram: RamShows,
    pub title: TitleShows,
    pub title_length: i32,
    pub marker: Marker,
    pub empty: Empty,
    /// how wide a workspace is
    pub slot: i32,
    /// of the current one, those with windows, and those without
    pub workspace_colors: Blend,
    /// before and after what is in a part; 0 is as the style has it
    pub pad: i32,
    /// milliseconds until a tip comes, and until a bar that hides goes
    pub tips_after: i32,
    pub hide_after: i32,
    pub parts: Vec<PartLook>,
}

impl Default for BarLook {
    fn default() -> Self {
        Self {
            length: 100, align: Align::Middle, gap: 6, radius: 8, border: 0, border_colors: Blend::default(), colors: Blend::default(), text: Blend::default(), icons: Blend::default(),
            shows: Shows::Both, bold: false, separator: String::new(), icon: 18, tray: 18, tips: true, wheel: BarWheel::Off, join: true, air: 6, apps_icon: "❄".into(),
            graph: GraphStyle::Bars, graph_length: 10, cpu: CpuShows::Both, ram: RamShows::Used, title: TitleShows::Title, title_length: 60,
            marker: Marker::Block, empty: Empty::Dot, slot: 26, workspace_colors: Blend::default(), pad: 0, tips_after: 500, hide_after: 0, parts: Vec::new(),
        }
    }
}

/// What the user wants to be different about one part of the bar.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PartLook {
    pub name: String,
    /// its icon, its text, what is behind it
    pub colours: Vec<Rgb>,
    /// empty for none at all
    pub icon: Option<String>,
    /// what it says, with {} where it would say something by itself
    pub text: Option<String>,
    /// a button of the mouse, and what a key could do
    pub clicks: Vec<(&'static str, String)>,
}

pub const PART_BUTTONS: [&str; 5] = ["left", "middle", "right", "up", "down"];

impl Look {
    /// The colours of a theme as the user wants them all to be turned.
    pub fn base(&self, name: &str) -> Result<Theme, String> {
        let how = theme::Tuning { hue: self.theme_hue, strength: self.theme_strength, contrast: self.theme_contrast };
        let towards = if self.theme_match { crate::art::hue(self).0 } else { None };
        theme::load(name).map(|theme| theme.tuned(how, towards))
    }

    /// After something changed that `base` looks at. `old` is what it was before.
    fn retune(&mut self, old: Result<Theme, String>) {
        if let (Ok(old), Ok(new)) = (old, self.base(&self.theme_name)) {
            self.theme.follow(&old, &new);
        }
    }

    pub fn part_name(&self, module: Module) -> &str {
        match module {
            Module::Own(i) => self.own.get(i).map_or("", |o| o.name.as_str()),
            m => MODULES.iter().find(|(_, o)| *o == m).map_or("", |(n, _)| n),
        }
    }

    /// What a workspace is called: a letter each, or words with spaces between.
    pub fn workspace_name(&self, ws: usize) -> String {
        let all = &self.workspace_letters;
        let own = if all.contains(char::is_whitespace) { all.split_whitespace().nth(ws).map(String::from) } else { all.chars().nth(ws).map(String::from) };
        own.unwrap_or_else(|| (ws + 1).to_string())
    }

    /// What is different about a part, if anything is.
    pub fn part_look(&self, module: Module) -> Option<&PartLook> {
        let name = self.part_name(module);
        self.bars.parts.iter().find(|p| p.name == name)
    }
}

/// The parts the bar can show.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Module {
    Apps, Workspaces, Title, Clock, Cpu, Ram, Volume, Settings, Power,
    /// the open windows, to click on
    Windows,
    /// what programs put there
    Tray,
    Notifications,
    /// tiles or free windows
    WindowMode,
    /// how tiles share the screen
    Tiling,
    /// opens all workspaces at once
    Overview,
    /// free room on the disk
    Disk,
    /// what goes through the network
    Traffic,
    /// only a line between two others
    Line,
    /// these are only there if there is something to show
    Ime, Mic, Network, Bluetooth, Media, Temp, Brightness,
    /// tiles, sliders and more in one menu
    Control,
    /// only there on a computer that has one
    Battery,
    /// only there with more than one keyboard layout
    Language,
    /// only there while something is shared
    Sharing,
    /// the name of the key mode that is on
    Mode,
    /// one of the user's, by its place in `own`
    Own(usize),
}

pub const MODULES: [(&str, Module); 30] = [
    ("apps", Module::Apps), ("workspaces", Module::Workspaces), ("title", Module::Title), ("clock", Module::Clock), ("cpu", Module::Cpu),
    ("ram", Module::Ram), ("volume", Module::Volume), ("settings", Module::Settings), ("power", Module::Power), ("sharing", Module::Sharing), ("mode", Module::Mode),
    ("battery", Module::Battery), ("language", Module::Language), ("windows", Module::Windows), ("tray", Module::Tray), ("ime", Module::Ime),
    ("mic", Module::Mic), ("network", Module::Network), ("bluetooth", Module::Bluetooth), ("notifications", Module::Notifications), ("media", Module::Media),
    ("temp", Module::Temp), ("disk", Module::Disk), ("traffic", Module::Traffic), ("brightness", Module::Brightness), ("window_mode", Module::WindowMode),
    ("line", Module::Line), ("tiling", Module::Tiling), ("overview", Module::Overview), ("control", Module::Control),
];

/// Where a part of the bar can be, in the order of `SIDES`; and nowhere.
pub const PLACES: &[&str] = &["left", "middle", "right", "off"];

/// A part of the bar that shows what a command prints.
#[derive(Clone, Debug, PartialEq)]
pub struct OwnPart {
    pub name: String,
    /// seconds from one end of the command to its next start
    pub every: u32,
    pub command: String,
    pub click: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Look {
    /// another number each time something here changes, so pictures know they are old
    pub stamp: u64,
    pub theme_name: String,
    pub theme: Theme,
    pub theme_hue: i32,
    pub theme_strength: i32,
    pub theme_contrast: i32,
    /// the accent gets the main hue of the wallpaper, and the others turn with it
    pub theme_match: bool,
    pub font: String,
    /// what is behind a title and its letters, with the focus and without; none is the theme's
    pub title_colors: Blend,
    pub title_colors_inactive: Blend,
    pub title_bold: TitleBold,
    /// letters; 0 is as long as it needs
    pub title_most: i32,
    pub title_short: bool,
    /// some of `minimize maximize close`, from left to right; empty is all of them in the usual order
    pub buttons_shown: String,
    pub buttons_when: ButtonsWhen,
    pub buttons_width: i32,
    /// minimize, maximize and close
    pub buttons_colors: Blend,
    /// where a shadow falls, in percent of its size: to the right, and down
    pub shadow_right: i32,
    pub shadow_down: i32,
    pub shadow_of: ShadowOf,
    pub panel_frame: PanelFrame,
    pub panel_border: i32,
    pub panel_radius: i32,
    pub panel_colors: Blend,
    /// what things are made of on their way; empty is runes
    pub letters: String,
    pub signs: Signs,
    /// a symbol, and the user's own letters for it
    pub own_signs: Vec<(char, String)>,
    pub frame: Frame,
    /// from the top left corner around, for a frame of the user's own
    pub frame_text: String,
    /// pixels
    pub gaps: i32,
    /// to the edge of the screen, on top of that
    pub gaps_out: i32,
    /// letters; 0 is as wide as there is room
    pub tab_width: i32,
    pub border: i32,
    pub radius: i32,
    /// nothing is the theme's
    pub frame_colors: Blend,
    pub frame_colors_inactive: Blend,
    /// seconds for one turn of the colours; 0 is still
    pub frame_spin: f32,
    pub shadow: i32,
    /// percent
    pub shadow_strength: i32,
    pub shadow_color: Rgb,
    pub behind: Behind,
    /// what lies behind a see-through notice of a game is out of focus
    pub popup_blur: bool,
    /// windows are free, and not tiles
    pub free: bool,
    pub title: Title,
    pub title_text: String,
    pub buttons: Buttons,
    pub button_text: String,
    pub buttons_side: Side,
    /// percent
    pub opacity: i32,
    pub opacity_inactive: i32,
    pub dim: i32,
    pub bar: Bar,
    pub bar_style: BarStyle,
    /// only there while the pointer is at its edge
    pub bar_hide: bool,
    /// icons of programs in the colour of the text
    pub tray_theme: bool,
    pub ime_shows: ImeShows,
    /// the letters or the name of a method, and what the bar says instead
    pub ime_names: String,
    pub bar_height: i32,
    /// how wide it is on a side of the screen
    pub bar_width: i32,
    pub bar_margin: i32,
    /// percent
    pub bar_opacity: i32,
    pub bar_workspaces: i32,
    pub bars: BarLook,
    /// a letter for each of the ten
    pub workspace_letters: String,
    pub lists: Lists,
    /// left, centre, right
    pub modules: [Vec<Module>; 3],
    pub own: Vec<OwnPart>,
    pub clock: String,
    /// the same for a bar on a side, where each word is a line
    pub clock_side: String,
    /// a name, a picture, or art in a text file
    pub wallpaper: String,
    pub wallpaper_as: Paper,
    pub wallpaper_letters: String,
    /// how big a letter of the wallpaper is
    pub wallpaper_size: f32,
    pub wallpaper_fit: Fit,
    pub wallpaper_keep: Keep,
    pub wallpaper_colors: Inks,
    /// percent
    pub wallpaper_dim: i32,
    pub wallpaper_moves: bool,
    pub wallpaper_speed: f32,
    pub wallpaper_change: Change,
    pub wallpaper_from: Way,
    pub wallpaper_time: i32,
    pub signature: String,
    pub signature_place: Place,
    pub signature_size: f32,
    pub signature_colors: Blend,
    pub snow: bool,
    pub snow_letters: String,
    pub snow_amount: i32,
    pub snow_speed: f32,
    pub snow_size: f32,
    /// pixels a second, to the right
    pub snow_wind: i32,
    pub snow_way: Fall,
    pub snow_colors: Blend,
    /// how deep it gets on top of windows, in letters
    pub snow_depth: f32,
    /// over the windows as well
    pub snow_over: bool,
    pub animations: bool,
    /// nothing moves, it only fades
    pub calm: bool,
    pub speed: f32,
    pub open: Effect,
    pub close: Effect,
    pub switch: Switch,
    pub open_from: Way,
    pub close_to: Way,
    /// for menus and for notifications; nothing is the same as windows
    pub menu_open: Option<Effect>,
    pub menu_close: Option<Effect>,
    pub menu_from: Way,
    pub menu_time: i32,
    /// how the desktop comes after the start, and goes when it ends
    pub welcome: Option<Effect>,
    pub farewell: Option<Effect>,
    pub welcome_from: Way,
    pub welcome_time: i32,
    pub notes_open: Option<Effect>,
    pub notes_close: Option<Effect>,
    pub notes_from: Way,
    pub switch_way: Travel,
    /// percent of the size something pops up from, and pixels it slides
    pub pop_size: i32,
    pub slide_by: i32,
    pub runes_pattern: Pattern,
    /// percent
    pub runes_ragged: i32,
    pub runes_trail: i32,
    pub runes_size: f32,
    /// times a second
    pub runes_shuffle: i32,
    pub runes_colors: Blend,
    /// milliseconds
    pub open_time: i32,
    pub close_time: i32,
    pub move_time: i32,
    pub switch_time: i32,
    pub curve: Curve,
    pub open_curve: Option<Curve>,
    pub close_curve: Option<Curve>,
    pub move_curve: Option<Curve>,
    pub switch_curve: Option<Curve>,
    /// files with shaders of the user's, and what is in them
    pub effect_shader: String,
    pub screen_shader: String,
    pub effect_code: String,
    pub screen_code: String,
    /// the lock screen
    pub gate: crate::gate::GateLook,
    pub ask: crate::asks::AskLook,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mouse {
    pub speed: f32,
    pub accel: bool,
    pub natural: bool,
    pub scroll: f32,
    pub left_handed: bool,
    /// a touchpad
    pub tap: bool,
    pub pad_natural: bool,
    pub rests: bool,
    pub pad: Pad,
    pub pad_speed: f32,
    pub pad_scroll: f32,
    pub pad_click: PadClick,
    pub pad_edge: PadScroll,
    pub pad_drag: bool,
    pub pad_lock: bool,
    /// left and right together are the middle button
    pub both: bool,
    /// moving the mouse scrolls while this one is held
    pub hold: HoldScroll,
    /// how far a swipe goes until it counts
    pub swipe: i32,
}

/// The files on the desktop.
#[derive(Clone, Debug, PartialEq)]
pub struct Icons {
    pub on: bool,
    /// nothing is the one the system has for it
    pub folder: String,
    pub look: IconLook,
    /// pixels
    pub size: i32,
    pub side: Side,
    pub order: IconOrder,
    pub open: Clicks,
    pub names: bool,
    pub name_at: NameAt,
    /// letters in a line of the name, and lines
    pub name_size: (i32, i32),
    /// behind the name, so it can be read on any wallpaper
    pub name_shade: bool,
    pub name_color: Blend,
    /// whether names end with .png and the like
    pub endings: bool,
    /// pixels between them, and to the edge of the screen
    pub gap: i32,
    pub margin: i32,
    /// they fill rows, not columns
    pub rows: bool,
    /// they start at the bottom
    pub bottom: bool,
    pub folders_first: bool,
    pub reverse: bool,
    pub plate: Plate,
    pub mark: Mark,
    pub arrive: Arrive,
    pub colors: Blend,
    /// a file with drawings of the user's own
    pub drawings: String,
    pub home: bool,
    pub trash: bool,
    pub hidden: bool,
}

/// Where a widget is: percent of the free room to its left, and above it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Place { Off, At(f32, f32) }

const CORNERS: [(&str, f32, f32); 9] = [
    ("topleft", 0.0, 0.0), ("top", 50.0, 0.0), ("topright", 100.0, 0.0), ("left", 0.0, 50.0), ("middle", 50.0, 50.0), ("right", 100.0, 50.0),
    ("bottomleft", 0.0, 100.0), ("bottom", 50.0, 100.0), ("bottomright", 100.0, 100.0),
];

impl Place {
    /// Whether it is a corner, a side or the middle.
    pub fn named(self) -> bool {
        CORNERS.iter().any(|(_, x, y)| self == Self::At(*x, *y))
    }
}

impl Field for Place {
    fn read(text: &str) -> Option<Self> {
        if text == "off" {
            return Some(Self::Off);
        }
        if let Some((_, x, y)) = CORNERS.iter().find(|(name, ..)| *name == text) {
            return Some(Self::At(*x, *y));
        }
        let part = |n: &str| n.trim().parse::<f32>().ok().filter(|n| (0.0..=100.0).contains(n));
        let (x, y) = text.split_once(',')?;
        Some(Self::At(part(x)?, part(y)?))
    }
    fn text(&self) -> String {
        let Self::At(x, y) = self else { return "off".into() };
        CORNERS.iter().find(|(_, cx, cy)| (cx, cy) == (x, y)).map_or(format!("{x},{y}"), |(name, ..)| name.to_string())
    }
}

/// A widget that shows what a command prints.
#[derive(Clone, Debug, PartialEq)]
pub struct OwnWidget {
    pub name: String,
    pub place: Place,
    /// seconds
    pub every: u32,
    pub command: String,
    pub click: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Widgets {
    /// in the order of `widgets::WIDGETS`
    pub places: [Place; 14],
    /// how big each of them is, on top of `size`
    pub zooms: [f32; 14],
    pub size: f32,
    pub titles: bool,
    /// instead of the accents of the theme
    pub colors: Blend,
    /// pixels between them, and to the edge of the screen
    pub gap: i32,
    pub margin: i32,
    pub frame: WidgetFrame,
    /// percent
    pub opacity: i32,
    /// they can't be dragged
    pub fixed: bool,
    pub clock_style: ClockStyle,
    pub clock_size: i32,
    pub clock_text: String,
    pub clock_date: String,
    /// what blocks are made of
    pub clock_letter: String,
    pub notes_file: String,
    pub picture_file: String,
    /// lines
    pub picture_size: i32,
    /// which one, or empty for another one every day
    pub rune_letter: String,
    pub rune_size: i32,
    pub pc_logo: bool,
    pub graph_of: GraphOf,
    /// columns and lines
    pub graph_size: (i32, i32),
    pub countdown_to: String,
    pub countdown_text: String,
    pub todo_file: String,
    pub todo_lines: i32,
    /// what is done stays on it
    pub todo_done: bool,
    /// minutes
    pub timer_minutes: i32,
    pub timer_break: i32,
    pub weather_place: String,
    pub weather_units: Degrees,
    pub weather_days: i32,
    /// what the shortcuts on it do, with commas
    pub keys_show: String,
    pub own: Vec<OwnWidget>,
    /// by the name of a widget: its accent, its text, and what is behind
    pub dress: Vec<(String, Vec<Rgb>)>,
}

impl Default for Icons {
    fn default() -> Self {
        Self {
            on: true, folder: String::new(), look: IconLook::Letters, size: 64, side: Side::Left, order: IconOrder::Own, open: Clicks::Double,
            names: true, name_at: NameAt::Below, name_size: (12, 2), name_shade: true, name_color: Blend::default(), endings: true,
            gap: 0, margin: 10, rows: false, bottom: false, folders_first: true, reverse: false,
            plate: Plate::None, mark: Mark::Panel, arrive: Arrive::Fade, colors: Blend::default(), drawings: String::new(),
            home: true, trash: true, hidden: false,
        }
    }
}

impl Default for Widgets {
    fn default() -> Self {
        Self {
            places: [Place::Off; 14], zooms: [1.0; 14], size: 1.0, titles: true, colors: Blend::default(), gap: 20, margin: 24, frame: WidgetFrame::Frame, opacity: 100, fixed: false,
            clock_style: ClockStyle::Blocks, clock_size: 1, clock_text: "%H:%M".into(), clock_date: "%A, %d %B".into(), clock_letter: "█".into(),
            notes_file: "notes.txt".into(), picture_file: String::new(), picture_size: 12,
            rune_letter: String::new(), rune_size: 10, pc_logo: true, graph_of: GraphOf::Cpu, graph_size: (40, 6),
            countdown_to: "01-01".into(), countdown_text: "the new year".into(),
            todo_file: "todo.txt".into(), todo_lines: 12, todo_done: true, timer_minutes: 25, timer_break: 5,
            weather_place: String::new(), weather_units: Degrees::Celsius, weather_days: 3,
            keys_show: "apps, terminal, browser, files, windows, close, float, maximize, overview, control, screenshot, settings, lock, power".into(), own: Vec::new(), dress: Vec::new(),
        }
    }
}

/// The app menu, the power menu and the list of windows.
#[derive(Clone, Debug, PartialEq)]
pub struct Lists {
    /// how high a line is
    pub row: i32,
    pub mark: MenuMark,
    /// how lines leave a list, and come to it
    pub lines_go: LinesGo,
    pub letter: String,
    /// how dark the screen gets behind a menu, percent
    pub dim: i32,
    pub apps_view: AppsView,
    pub apps_rows: i32,
    pub apps_columns: i32,
    pub apps_width: i32,
    pub apps_at: MenuAt,
    pub apps_icons: AppIcons,
    pub apps_icon_size: i32,
    pub apps_notes: bool,
    pub apps_order: AppOrder,
    pub apps_first: String,
    pub apps_hidden: String,
    /// what else an app can do, such as a new private window
    pub apps_more: bool,
    pub apps_sums: bool,
    pub apps_commands: bool,
    /// nothing, or the address of a search
    pub apps_web: String,
    /// in the empty field
    pub apps_prompt: String,
    pub power_items: String,
    pub power_view: PowerView,
    pub power_look: PowerLook,
    pub power_signs: PowerSigns,
    /// names for what is in it, in the same order, with commas between
    pub power_labels: String,
    pub power_title: String,
    pub power_colors: Blend,
    /// so many beside each other; 0 is all of them
    pub power_columns: i32,
    pub power_names: bool,
    pub power_ask: bool,
    pub power_size: i32,
    pub power_at: MenuAt,
    pub windows_view: WindowsView,
    pub windows_of: WindowsOf,
    pub windows_width: i32,
    pub windows_size: i32,
    pub windows_at: MenuAt,
    /// how many copied texts are remembered
    pub clips: i32,
    pub clips_rows: i32,
    pub clips_width: i32,
    pub clips_at: MenuAt,
    pub control: Control,
}

impl Default for Lists {
    fn default() -> Self {
        Self {
            row: 34, mark: MenuMark::Panel, lines_go: LinesGo::Crumble, letter: "›".into(), dim: 45,
            apps_view: AppsView::List, apps_rows: 12, apps_columns: 5, apps_width: 600, apps_at: MenuAt::Middle, apps_icons: AppIcons::Off,
            apps_icon_size: 48, apps_notes: false, apps_order: AppOrder::Name, apps_first: String::new(), apps_hidden: String::new(),
            apps_more: false, apps_sums: true, apps_commands: true, apps_web: String::new(), apps_prompt: String::new(),
            power_items: "lock user suspend logout restart shutdown".into(), power_view: PowerView::Row, power_names: true, power_ask: false,
            power_look: PowerLook::Ascii, power_signs: PowerSigns::default(), power_labels: String::new(), power_title: String::new(), power_colors: Blend::default(), power_columns: 0,
            power_size: 80, power_at: MenuAt::Middle,
            windows_view: WindowsView::List, windows_of: WindowsOf::All, windows_width: 760, windows_size: 300, windows_at: MenuAt::Middle,
            clips: 0, clips_rows: 10, clips_width: 640, clips_at: MenuAt::Middle,
            control: Control::default(),
        }
    }
}

/// Which parts of the desktop a look may change.
#[derive(Clone, Debug, PartialEq)]
pub struct Dresses {
    pub colors: bool,
    pub wallpaper: bool,
    pub snow: bool,
    pub sigil: bool,
    pub desktop: bool,
    pub windows: bool,
    pub animations: bool,
    pub bar: bool,
    pub menus: bool,
}

/// All workspaces at once.
#[derive(Clone, Debug, PartialEq)]
pub struct Overview {
    pub shows: OverviewShows,
    /// workspaces without windows are there, too
    pub empty: bool,
    pub paper: bool,
    pub gap: i32,
    /// 0 is what fits best
    pub columns: i32,
    pub dim: i32,
    pub time: i32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Config {
    pub terminal: String,
    pub files: String,
    pub browser: String,
    /// with commas between them
    pub trusted_apps: String,
    pub lock: String,
    pub keyboard: String,
    pub keyboard_options: String,
    pub numlock: bool,
    /// milliseconds, and how many a second after that
    pub repeat_delay: i32,
    pub repeat_rate: i32,
    pub mouse: Mouse,
    pub cursor: String,
    pub cursor_size: i32,
    /// seconds without moving until it is gone; 0 is never
    pub cursor_hide: f32,
    pub window_mode: WindowMode,
    pub new_tiles: NewTiles,
    /// whether windows that want the user get a mark
    pub urgent: bool,
    /// seconds until an app counts as stuck, 0 for never
    pub hang_after: i32,
    pub new_place: NewPlace,
    pub plan: Plan,
    /// workspaces that have another one, and which
    pub plans: Vec<(usize, Tiling)>,
    pub alone: Alone,
    pub overview: Overview,
    pub edge: Beyond,
    /// the pointer goes along when a key picks a window
    pub mouse_along: bool,
    pub new_focus: bool,
    pub follow_mouse: bool,
    pub rules: Vec<Rule>,
    pub notes: Corner,
    /// seconds
    pub notes_time: i32,
    pub cards: Cards,
    pub dock: crate::dock::Set,
    pub quiet: bool,
    /// weeks begin with it
    pub sunday: bool,
    /// set for every program that is started
    pub env: Vec<(String, String)>,
    /// commands run once at login
    pub start: Vec<String>,
    /// events and commands
    pub on: Vec<(String, String)>,
    pub binds: Binds,
    pub screen: Screen,
    pub snap: Snap,
    pub icons: Icons,
    pub widgets: Widgets,
    /// what happens when the pointer is pushed into one, from the top left one around
    pub deeds: [String; 12],
    /// pictures that take turns on the wallpaper, and minutes
    pub paper_folder: String,
    /// where else pictures are
    pub picture_folders: Vec<String>,
    /// single ones that were added to the gallery
    pub pictures: Vec<String>,
    pub paper_every: i32,
    pub paper_order: PaperOrder,
    pub look: Look,
    /// what a whole look may change
    pub dresses: Dresses,
    /// what the settings window shows of itself
    pub descriptions: bool,
    /// other colours and another wallpaper after sunset
    pub night_theme: String,
    pub night_wallpaper: String,
    pub night_hours: Night,
    pub pointer: Pointing,
    pub zoom: Zooming,
    pub pick_as: ColorAs,
    pub float_place: FloatPlace,
    pub float_remember: bool,
    pub pockets: Pockets,
    pub chimes: Chimes,
    /// programs that asked to start at login do
    pub start_apps: bool,
    pub settings_page: FirstPage,
    /// percent of the screen; 0 is as big as the app wants
    pub float_size: i32,
    /// percent, of a window that is carried
    pub drag_opacity: i32,
    /// how big the settings are
    pub panel_width: i32,
    pub panel_height: i32,
    /// two quick presses, the middle button and the right one
    pub title_double: TitleDoes,
    pub title_middle: TitleDoes,
    pub title_right: TitleDoes,
    pub title_wheel: TitleWheel,
    pub quick: Quick,
    pub shots: Shots,
    /// percent the speakers may reach
    pub volume_most: i32,
    /// the theme and the wallpaper of the day, while the others are on
    day: Option<(theme::Theme, String)>,
    pub runesmith: bool,
    /// what RuneWM calls whoever is here
    pub nickname: String,
    /// what the file says about settings that can be there many times, word for word; and whether an included file says it
    lines: Vec<(&'static str, String, bool)>,
    /// `$word`s and what they stand for
    words: Vec<(String, String)>,
    /// files that belong to it
    pub included: Vec<PathBuf>,
}

impl Look {
    /// What is left of an effect for people who don't want things to move.
    pub fn calmed(&self, effect: Effect) -> Effect {
        match effect {
            _ if !self.animations => Effect::Off,
            Effect::Off => Effect::Off,
            _ if self.calm => Effect::Fade,
            effect => effect,
        }
    }

    pub fn opens(&self) -> Effect {
        self.calmed(self.open)
    }

    pub fn closes(&self) -> Effect {
        self.calmed(self.close)
    }

    /// How the whole desktop comes, and how it goes.
    pub fn curtain(&self) -> (Effect, Effect) {
        (self.calmed(self.welcome.unwrap_or(self.open)), self.calmed(self.farewell.unwrap_or(self.close)))
    }

    /// How menus come, and how they go.
    pub fn menus(&self) -> (Effect, Effect) {
        (self.calmed(self.menu_open.unwrap_or(self.open)), self.calmed(self.menu_close.unwrap_or(self.close)))
    }

    /// The same for notifications.
    pub fn cards(&self) -> (Effect, Effect) {
        (self.calmed(self.notes_open.unwrap_or(self.open)), self.calmed(self.notes_close.unwrap_or(self.close)))
    }

    /// How the next wallpaper comes.
    pub fn changes(&self) -> Effect {
        self.calmed(match self.wallpaper_change {
            Change::Runes => Effect::Runes,
            Change::Unroll => Effect::Unroll,
            Change::Glitch => Effect::Glitch,
            Change::Slide => Effect::Slide,
            Change::Fade => Effect::Fade,
            Change::Off => Effect::Off,
        })
    }

    /// How workspaces change.
    pub fn switches(&self) -> Switch {
        match self.switch {
            _ if !self.animations => Switch::Off,
            Switch::Off => Switch::Off,
            _ if self.calm => Switch::Fade,
            switch => switch,
        }
    }

    /// Whether workspaces lie below each other, and not side by side.
    pub fn downwards(&self) -> bool {
        match self.switch_way {
            Travel::Auto => matches!(self.bar, Bar::Left | Bar::Right),
            way => way == Travel::Down,
        }
    }

    /// The letters of the animations and the rain.
    pub fn magic(&self) -> Vec<char> {
        // they have to fit in one picture beside each other
        let own: Vec<char> = self.letters.chars().filter(|c| char_cols(*c) > 0 && !c.is_whitespace()).take(64).collect();
        if own.is_empty() { crate::text::runes().collect() } else { own }
    }

    /// Whether things may move all the time, such as snow.
    pub fn endless(&self) -> bool {
        self.animations && !RESTING.load(std::sync::atomic::Ordering::Relaxed)
    }

    /// How far in the background a window without the keyboard is: its own part, and how dark it is.
    pub fn seen(&self, focus: f32, own: Option<i32>) -> (f32, f32) {
        let own = own.map(|o| o as f32);
        let (front, back) = (own.unwrap_or(self.opacity as f32), own.unwrap_or(self.opacity_inactive as f32));
        ((back + (front - back) * focus) / 100.0, self.dim as f32 / 100.0 * (1.0 - focus))
    }

    /// The buttons a title has. Tiles fill the screen by themselves and go with the keys, so only free windows have some.
    pub fn buttons(&self) -> Buttons {
        if self.free { self.buttons } else { Buttons::Off }
    }
}

impl Default for Look {
    fn default() -> Self {
        use Module as M;
        Self {
            stamp: 0,
            theme_name: "yuki".into(), theme_hue: 0, theme_strength: 100, theme_contrast: 0, theme_match: false,
            theme: theme::THEMES[0].1,
            font: String::new(),
            title_colors: Blend::default(), title_colors_inactive: Blend::default(), title_bold: TitleBold::Active, title_most: 0, title_short: true,
            buttons_shown: String::new(), buttons_when: ButtonsWhen::Always, buttons_width: 26, buttons_colors: Blend::default(),
            shadow_right: 0, shadow_down: 20, shadow_of: ShadowOf::All,
            panel_frame: PanelFrame::Same, panel_border: 2, panel_radius: 10, panel_colors: Blend::default(),
            letters: String::new(), signs: Signs::Symbols, own_signs: Vec::new(),
            frame: Frame::Round,
            frame_text: "╔═╗║╝═╚║".into(),
            gaps: 8,
            gaps_out: 0,
            tab_width: 26,
            border: 2,
            radius: 10,
            frame_colors: Blend::default(),
            frame_colors_inactive: Blend::default(),
            frame_spin: 0.0,
            shadow: 20,
            shadow_strength: 35,
            shadow_color: 0,
            behind: Behind::Clear,
            popup_blur: true,
            free: false,
            title: Title::Left,
            title_text: "{title}".into(),
            buttons: Buttons::Icons,
            button_text: "_ + x".into(),
            buttons_side: Side::Right,
            opacity: 100,
            opacity_inactive: 100,
            dim: 0,
            bar: Bar::Top,
            bar_style: BarStyle::Pills,
            bar_hide: false,
            tray_theme: false,
            ime_shows: ImeShows::Letters,
            ime_names: String::new(),
            bar_height: 40,
            bar_width: 64,
            bar_margin: 0,
            bar_opacity: 100,
            bar_workspaces: 5,
            bars: BarLook::default(),
            workspace_letters: "1234567890".into(),
            lists: Lists::default(),
            modules: [vec![M::Apps, M::Workspaces, M::Title], vec![M::Clock], vec![
                M::Media, M::Cpu, M::Ram, M::Tray, M::Ime, M::Language, M::Volume, M::Mic, M::Network, M::Bluetooth, M::Brightness, M::Battery, M::Notifications,
                M::Control, M::Settings, M::Power,
            ]],
            own: Vec::new(),
            clock: "%a %d %b  %H:%M".into(),
            clock_side: "%H:%M %a %d".into(),
            wallpaper: "mountains".into(),
            wallpaper_as: Paper::Letters,
            wallpaper_letters: " .:-=+*#%@".into(),
            wallpaper_size: 1.0,
            wallpaper_fit: Fit::Fill,
            wallpaper_keep: Keep::Center,
            wallpaper_colors: Inks::Own,
            wallpaper_dim: 0,
            wallpaper_moves: true,
            wallpaper_speed: 1.0,
            wallpaper_change: Change::Runes,
            wallpaper_from: Way::Auto,
            wallpaper_time: 1200,
            signature: "雪風".into(),
            signature_place: Place::At(100.0, 100.0),
            signature_size: 1.0,
            signature_colors: Blend::default(),
            snow: true,
            snow_letters: "· + *".into(),
            snow_amount: 80,
            snow_speed: 1.0,
            snow_size: 1.0,
            snow_wind: 0,
            snow_way: Fall::Down,
            snow_colors: Blend::default(),
            snow_depth: 0.0,
            snow_over: false,
            animations: true,
            speed: 1.0,
            open: Effect::Runes,
            close: Effect::Runes,
            switch: Switch::Slide,
            calm: false,
            open_from: Way::Auto,
            close_to: Way::Auto,
            menu_open: None,
            menu_close: None,
            menu_from: Way::Auto,
            menu_time: 260,
            welcome: None,
            farewell: None,
            welcome_from: Way::Auto,
            welcome_time: 700,
            notes_open: None,
            notes_close: None,
            notes_from: Way::Auto,
            switch_way: Travel::Auto,
            pop_size: 86,
            slide_by: 90,
            runes_pattern: Pattern::Wave,
            runes_ragged: 16,
            runes_trail: 34,
            runes_size: 1.0,
            runes_shuffle: 22,
            runes_colors: Blend::default(),
            open_time: 420,
            close_time: 420,
            move_time: 260,
            switch_time: 420,
            curve: Curve::default(),
            open_curve: None,
            close_curve: None,
            move_curve: None,
            switch_curve: None,
            effect_shader: String::new(),
            screen_shader: String::new(),
            effect_code: String::new(),
            screen_code: String::new(),
            gate: Default::default(),
            ask: Default::default(),
        }
    }
}

/// Other programs that ask for the password when one needs to be root, in the places where systems have them.
pub const AGENTS: &[&str] = &[
    "/usr/lib/polkit-kde-authentication-agent-1", "/usr/libexec/kf6/polkit-kde-authentication-agent-1",
    "/usr/lib/x86_64-linux-gnu/libexec/polkit-kde-authentication-agent-1", "/usr/lib/hyprpolkitagent/hyprpolkitagent",
    "/usr/libexec/hyprpolkitagent", "/usr/lib/polkit-gnome/polkit-gnome-authentication-agent-1",
    "/usr/libexec/polkit-gnome-authentication-agent-1", "/usr/lib/policykit-1-gnome/polkit-gnome-authentication-agent-1",
    "/usr/lib/mate-polkit/polkit-mate-authentication-agent-1", "/usr/libexec/polkit-mate-authentication-agent-1",
];

pub const TERMINALS: &[&str] = &["kitty", "foot", "alacritty", "ghostty", "wezterm", "konsole", "gnome-terminal", "xterm"];
pub const FILES: &[&str] = &["dolphin", "nautilus", "thunar", "nemo", "pcmanfm-qt", "pcmanfm"];
pub const BROWSERS: &[&str] = &["chromium", "firefox", "brave", "google-chrome-stable", "zen-browser", "librewolf", "vivaldi"];
pub const LOCKS: &[&str] = &["own", "hyprlock", "swaylock", "gtklock", "waylock"];

/// Whether there is such a program. Each is only looked for once.
pub fn installed(program: &str) -> bool {
    static KNOWN: std::sync::Mutex<Vec<(String, bool)>> = std::sync::Mutex::new(Vec::new());
    let mut known = KNOWN.lock().unwrap_or_else(|err| err.into_inner());
    if let Some((_, there)) = known.iter().find(|(name, _)| name == program) {
        return *there;
    }
    // join leaves a whole path as it is
    let there = std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()).any(|dir| dir.join(program).is_file());
    known.push((program.into(), there));
    there
}

/// The first of these that is there, or simply the first.
fn usual(programs: &[&str]) -> String {
    programs.iter().find(|p| installed(p)).unwrap_or(&programs[0]).to_string()
}

impl Default for Config {
    fn default() -> Self {
        Self {
            terminal: usual(TERMINALS),
            files: usual(FILES),
            browser: usual(BROWSERS),
            trusted_apps: "org.fcitx.Fcitx5".into(),
            lock: LOCKS[0].into(),
            keyboard: "us".into(),
            keyboard_options: String::new(),
            numlock: false,
            repeat_delay: 250,
            repeat_rate: 40,
            mouse: Mouse { speed: 0.0, accel: true, natural: false, scroll: 1.0, left_handed: false, tap: true, pad_natural: true, rests: true, pad: Pad::On, pad_speed: 0.0, pad_scroll: 1.0, pad_click: PadClick::Usual, pad_edge: PadScroll::Fingers,
                pad_drag: true, pad_lock: false, both: false, hold: HoldScroll::Off, swipe: 100 },
            cursor: std::env::var("XCURSOR_THEME").ok().filter(|c| !c.is_empty()).unwrap_or("default".into()),
            cursor_size: std::env::var("XCURSOR_SIZE").ok().and_then(|n| n.parse().ok()).filter(|n| (8..=256).contains(n)).unwrap_or(24),
            cursor_hide: 0.0,
            window_mode: WindowMode::Tiles,
            new_tiles: NewTiles::Auto,
            urgent: true,
            hang_after: 10,
            new_place: NewPlace::After,
            plan: Plan::default(),
            plans: Vec::new(),
            alone: Alone::Same,
            overview: Overview { shows: OverviewShows::Windows, empty: true, paper: true, gap: 24, columns: 0, dim: 60, time: 320 },
            edge: Beyond::Stop,
            mouse_along: false,
            new_focus: true,
            follow_mouse: true,
            rules: Vec::new(),
            notes: Corner::TopRight,
            notes_time: 6,
            cards: Cards::default(),
            dock: Default::default(),
            quiet: false,
            sunday: false,
            // what an input method needs for apps that don't speak Wayland's own protocol for it
            env: [("fcitx5", "XMODIFIERS", "@im=fcitx"), ("fcitx5", "QT_IM_MODULE", "fcitx"), ("fcitx5", "SDL_IM_MODULE", "fcitx"),
                ("fcitx5", "GLFW_IM_MODULE", "ibus"), ("qt6ct", "QT_QPA_PLATFORMTHEME", "qt6ct")]
                .into_iter().filter(|(program, ..)| installed(program)).map(|(_, k, v)| (k.into(), v.into())).collect(),
            start: installed("fcitx5").then(|| "fcitx5 -d".into()).into_iter().collect(),
            on: Vec::new(),
            binds: Binds::default(),
            screen: Screen::default(),
            snap: Snap::default(),
            icons: Icons::default(),
            widgets: Widgets::default(),
            deeds: USUAL_DEEDS.map(String::from),
            paper_folder: String::new(),
            picture_folders: Vec::new(),
            pictures: Vec::new(),
            paper_every: 0,
            paper_order: PaperOrder::Name,
            look: Look::default(),
            dresses: Dresses { colors: true, wallpaper: true, snow: true, sigil: false, desktop: true, windows: true, animations: true, bar: true, menus: true },
            night_theme: String::new(), night_wallpaper: String::new(), night_hours: Night::Between(19 * 60, 7 * 60), day: None, pointer: Pointing { shake: 0.0, trail: String::new(), trail_time: 700, trail_way: TrailWay::Fall, trail_colors: Blend::default(), trail_size: 1.0 }, zoom: Zooming { step: 25, most: 10.0, sharp: true }, pick_as: ColorAs::Hex, float_place: FloatPlace::Middle, float_remember: false, pockets: Pockets { at: PocketAt::Middle, wide: 70, high: 70, away: false }, chimes: Chimes::default(), start_apps: true, settings_page: FirstPage::First, float_size: 0, drag_opacity: 100, panel_width: 1040, panel_height: 760, title_double: TitleDoes::Maximize, title_middle: TitleDoes::Close, title_right: TitleDoes::Menu, title_wheel: TitleWheel::Nothing, quick: Quick::default(), shots: Shots::default(), volume_most: 100, descriptions: true,
            runesmith: false,
            nickname: String::new(),
            lines: Vec::new(),
            words: Vec::new(),
            included: Vec::new(),
        }
    }
}

/// Something that can stand behind the `=`.
pub trait Field {
    fn read(text: &str) -> Option<Self> where Self: Sized;
    fn text(&self) -> String;
}

/// A [`Field`] whose kind doesn't matter any more.
trait AnyField {
    fn put(&mut self, text: &str) -> bool;
    fn get(&self) -> String;
}

impl<T: Field> AnyField for T {
    fn put(&mut self, text: &str) -> bool {
        T::read(text).map(|new| *self = new).is_some()
    }
    fn get(&self) -> String {
        self.text()
    }
}

impl Field for String {
    fn read(text: &str) -> Option<Self> { Some(text.into()) }
    fn text(&self) -> String { self.clone() }
}

impl Field for bool {
    fn read(text: &str) -> Option<Self> {
        match text { "on" | "true" | "yes" => Some(true), "off" | "false" | "no" => Some(false), _ => None }
    }
    fn text(&self) -> String { if *self { "on" } else { "off" }.into() }
}

impl Field for i32 {
    fn read(text: &str) -> Option<Self> { text.parse::<f32>().ok().map(|n| n.round() as i32) }
    fn text(&self) -> String { self.to_string() }
}

impl Field for f32 {
    fn read(text: &str) -> Option<Self> { text.parse().ok() }
    fn text(&self) -> String { self.to_string() }
}

impl Field for Rgb {
    fn read(text: &str) -> Option<Self> { theme::parse(text) }
    fn text(&self) -> String { format!("#{self:06x}") }
}

impl Field for Night {
    fn read(text: &str) -> Option<Self> { Self::parse(text) }
    fn text(&self) -> String { Self::text(*self) }
}

impl Field for Zone {
    fn read(text: &str) -> Option<Self> { Self::parse(text) }
    fn text(&self) -> String { Self::text(*self) }
}

impl Field for Curve {
    fn read(text: &str) -> Option<Self> { Self::parse(text) }
    fn text(&self) -> String { self.text() }
}

/// one that has a word of its own to say, or nothing
impl Field for Option<Curve> {
    fn read(text: &str) -> Option<Self> { if text.is_empty() { Some(None) } else { Curve::parse(text).map(Some) } }
    fn text(&self) -> String { self.map_or(String::new(), |c| c.text()) }
}

/// one of its own, or the one windows have
impl Field for Option<Effect> {
    fn read(text: &str) -> Option<Self> { if text == "same" { Some(None) } else { Effect::read(text).map(Some) } }
    fn text(&self) -> String { self.map_or("same".into(), |e| e.text()) }
}

impl Field for Blend {
    fn read(text: &str) -> Option<Self> { Self::parse(text) }
    fn text(&self) -> String { self.text().into() }
}

/// a resolution; nothing is the best one
impl Field for Option<(i32, i32)> {
    fn read(text: &str) -> Option<Self> {
        let side = |n: &str| n.parse().ok().filter(|n| (1..=20_000).contains(n));
        if text == "best" { Some(None) } else { text.split_once('x').and_then(|(w, h)| Some(Some((side(w)?, side(h)?)))) }
    }
    fn text(&self) -> String { self.map_or("best".into(), |(w, h)| format!("{w}x{h}")) }
}

/// a refresh rate; nothing is the best one
impl Field for Option<f32> {
    fn read(text: &str) -> Option<Self> {
        if text == "best" { Some(None) } else { text.parse().ok().filter(|n| (1.0..=1000.0).contains(n)).map(Some) }
    }
    fn text(&self) -> String { self.map_or("best".into(), |hz| hz.to_string()) }
}

/// Which setting is kept where.
macro_rules! fields {
    ($($key:literal => $($place:tt).+),* $(,)?) => {
        impl Config {
            fn field(&self, key: &str) -> Option<&dyn AnyField> {
                Some(match key { $($key => &self.$($place).+,)* _ => return None })
            }
            fn field_mut(&mut self, key: &str) -> Option<&mut dyn AnyField> {
                Some(match key { $($key => &mut self.$($place).+,)* _ => return None })
            }
        }
    };
}

fields! {
    "background" => look.theme.background, "surface" => look.theme.surface, "raised" => look.theme.raised, "line" => look.theme.line,
    "text" => look.theme.text, "dim" => look.theme.dim, "accent" => look.theme.accent, "accent2" => look.theme.accent2, "alert" => look.theme.alert,
    "font" => look.font, "signs" => look.signs, "letters" => look.letters,
    "wallpaper" => look.wallpaper, "wallpaper_as" => look.wallpaper_as, "wallpaper_letters" => look.wallpaper_letters, "signature" => look.signature,
    "snow" => look.snow, "snow_letters" => look.snow_letters, "snow_amount" => look.snow_amount, "snow_speed" => look.snow_speed,
    "frame" => look.frame, "frame_text" => look.frame_text, "border" => look.border, "gaps" => look.gaps, "gaps_out" => look.gaps_out, "tab_width" => look.tab_width, "radius" => look.radius,
    "frame_colors" => look.frame_colors, "frame_colors_inactive" => look.frame_colors_inactive, "frame_spin" => look.frame_spin,
    "shadow" => look.shadow, "shadow_strength" => look.shadow_strength, "shadow_color" => look.shadow_color,
    "theme_hue" => look.theme_hue, "theme_strength" => look.theme_strength, "theme_contrast" => look.theme_contrast, "theme_match" => look.theme_match,
    "shadow_right" => look.shadow_right, "shadow_down" => look.shadow_down, "shadow_of" => look.shadow_of,
    "title_colors" => look.title_colors, "title_colors_inactive" => look.title_colors_inactive, "title_bold" => look.title_bold, "title_most" => look.title_most, "title_short" => look.title_short,
    "buttons_shown" => look.buttons_shown, "buttons_when" => look.buttons_when, "buttons_width" => look.buttons_width, "buttons_colors" => look.buttons_colors,
    "menu_frame" => look.panel_frame, "menu_border" => look.panel_border, "menu_radius" => look.panel_radius, "menu_frame_colors" => look.panel_colors,
    "behind" => look.behind, "popup_blur" => look.popup_blur,
    "title" => look.title, "title_text" => look.title_text,
    "buttons" => look.buttons, "button_text" => look.button_text, "buttons_side" => look.buttons_side,
    "opacity" => look.opacity, "opacity_inactive" => look.opacity_inactive, "darken" => look.dim,
    "window_mode" => window_mode, "urgent" => urgent, "hang_after" => hang_after, "new_tiles" => new_tiles, "tiling" => plan.kind, "main_side" => plan.side, "main_size" => plan.main, "main_count" => plan.count,
    "new_place" => new_place, "alone" => alone, "overview_shows" => overview.shows, "overview_empty" => overview.empty, "overview_paper" => overview.paper, "overview_gap" => overview.gap,
    "overview_columns" => overview.columns, "overview_dim" => overview.dim, "overview_time" => overview.time, "focus_edge" => edge, "mouse_along" => mouse_along, "new_focus" => new_focus, "follow_mouse" => follow_mouse,
    "snap" => snap.on, "snap_distance" => snap.reach,
    "animations" => look.animations, "speed" => look.speed, "open" => look.open, "close" => look.close, "switch" => look.switch,
    "open_time" => look.open_time, "close_time" => look.close_time, "move_time" => look.move_time, "switch_time" => look.switch_time,
    "curve" => look.curve, "open_curve" => look.open_curve, "close_curve" => look.close_curve, "move_curve" => look.move_curve, "switch_curve" => look.switch_curve,
    "calm" => look.calm, "open_from" => look.open_from, "close_to" => look.close_to, "switch_way" => look.switch_way,
    "menu_open" => look.menu_open, "menu_close" => look.menu_close, "menu_from" => look.menu_from, "menu_time" => look.menu_time,
    "welcome" => look.welcome, "farewell" => look.farewell, "welcome_from" => look.welcome_from, "welcome_time" => look.welcome_time,
    "notes_open" => look.notes_open, "notes_close" => look.notes_close, "notes_from" => look.notes_from,
    "pop_size" => look.pop_size, "slide_by" => look.slide_by,
    "runes_pattern" => look.runes_pattern, "runes_ragged" => look.runes_ragged, "runes_trail" => look.runes_trail, "runes_size" => look.runes_size,
    "runes_shuffle" => look.runes_shuffle, "runes_colors" => look.runes_colors,
    "effect_shader" => look.effect_shader, "screen_shader" => look.screen_shader,
    "ime_shows" => look.ime_shows, "ime_names" => look.ime_names,
    "bar" => look.bar, "bar_style" => look.bar_style, "bar_height" => look.bar_height, "bar_width" => look.bar_width, "bar_hide" => look.bar_hide, "tray_theme" => look.tray_theme, "sunday" => sunday, "clock_side" => look.clock_side, "bar_margin" => look.bar_margin, "bar_opacity" => look.bar_opacity, "bar_workspaces" => look.bar_workspaces,
    "bar_length" => look.bars.length, "bar_align" => look.bars.align, "bar_gap" => look.bars.gap, "bar_join" => look.bars.join, "bar_air" => look.bars.air, "bar_radius" => look.bars.radius,
    "bar_border" => look.bars.border, "bar_border_colors" => look.bars.border_colors, "bar_colors" => look.bars.colors, "bar_text_colors" => look.bars.text, "bar_icon_colors" => look.bars.icons,
    "bar_shows" => look.bars.shows, "bar_bold" => look.bars.bold, "bar_separator" => look.bars.separator, "bar_icon_size" => look.bars.icon, "tray_size" => look.bars.tray,
    "bar_tips" => look.bars.tips, "bar_wheel" => look.bars.wheel, "apps_icon" => look.bars.apps_icon,
    "graph_style" => look.bars.graph, "graph_length" => look.bars.graph_length, "cpu_shows" => look.bars.cpu, "ram_shows" => look.bars.ram,
    "title_shows" => look.bars.title, "title_length" => look.bars.title_length,
    "workspace_marker" => look.bars.marker, "workspace_empty" => look.bars.empty, "workspace_size" => look.bars.slot,
    "workspace_colors" => look.bars.workspace_colors, "bar_pad" => look.bars.pad, "bar_tips_after" => look.bars.tips_after, "bar_hide_after" => look.bars.hide_after,
    "workspace_letters" => look.workspace_letters,
    "menu_row" => look.lists.row, "menu_mark" => look.lists.mark, "menu_lines" => look.lists.lines_go, "menu_letter" => look.lists.letter, "menu_dim" => look.lists.dim,
    "apps_view" => look.lists.apps_view, "apps_rows" => look.lists.apps_rows, "apps_columns" => look.lists.apps_columns, "apps_width" => look.lists.apps_width,
    "apps_at" => look.lists.apps_at, "apps_icons" => look.lists.apps_icons, "apps_icon_size" => look.lists.apps_icon_size, "apps_notes" => look.lists.apps_notes,
    "apps_order" => look.lists.apps_order, "apps_first" => look.lists.apps_first, "apps_hidden" => look.lists.apps_hidden, "apps_more" => look.lists.apps_more,
    "apps_sums" => look.lists.apps_sums, "apps_commands" => look.lists.apps_commands, "apps_web" => look.lists.apps_web, "apps_prompt" => look.lists.apps_prompt,
    "power_items" => look.lists.power_items, "power_view" => look.lists.power_view, "power_names" => look.lists.power_names, "power_ask" => look.lists.power_ask,
    "power_look" => look.lists.power_look, "power_labels" => look.lists.power_labels, "power_title" => look.lists.power_title, "power_colors" => look.lists.power_colors, "power_columns" => look.lists.power_columns,
    "power_lock" => look.lists.power_signs.0, "power_screen" => look.lists.power_signs.1, "power_suspend" => look.lists.power_signs.2, "power_hibernate" => look.lists.power_signs.3,
    "power_logout" => look.lists.power_signs.4, "power_restart" => look.lists.power_signs.5, "power_firmware" => look.lists.power_signs.6, "power_shutdown" => look.lists.power_signs.7, "power_user" => look.lists.power_signs.8,
    "power_size" => look.lists.power_size, "power_at" => look.lists.power_at,
    "windows_view" => look.lists.windows_view, "windows_of" => look.lists.windows_of, "windows_width" => look.lists.windows_width,
    "windows_size" => look.lists.windows_size, "windows_at" => look.lists.windows_at,
    "clips" => look.lists.clips, "clips_rows" => look.lists.clips_rows, "clips_width" => look.lists.clips_width, "clips_at" => look.lists.clips_at,
    "control_shows" => look.lists.control.parts, "control_tiles" => look.lists.control.tiles, "control_sliders" => look.lists.control.sliders,
    "control_buttons" => look.lists.control.buttons, "control_style" => look.lists.control.style, "control_columns" => look.lists.control.columns,
    "control_width" => look.lists.control.width, "control_notes" => look.lists.control.notes, "control_title" => look.lists.control.title, "control_at" => look.lists.control.at,
    "clock" => look.clock,
    "dock" => dock.on, "dock_items" => dock.items, "dock_at" => dock.at, "dock_align" => dock.align, "dock_hide" => dock.hide, "dock_open" => dock.comes, "dock_close" => dock.goes, "dock_hide_after" => dock.hide_after,
    "dock_windows" => dock.open, "dock_icons" => dock.icons, "dock_size" => dock.size, "dock_grow" => dock.grow, "dock_space" => dock.space, "dock_gap" => dock.gap,
    "dock_look" => dock.look, "dock_marks" => dock.marks, "dock_names" => dock.names, "dock_start" => dock.start, "dock_again" => dock.again, "dock_counts" => dock.counts,
    "resolution" => screen.resolution, "refresh" => screen.refresh, "scale" => screen.scale, "rotate" => screen.rotate,
    "brightness" => screen.brightness, "night" => screen.night, "warmth" => screen.warmth,
    "screen_off" => screen.screen_off, "lock_after" => screen.lock_after, "suspend_after" => screen.suspend_after, "save_power" => screen.save_power,
    "notes" => notes, "notes_time" => notes_time,
    "notes_colors" => cards.colors, "notes_newest_first" => cards.newest_first, "notes_click" => cards.click, "notes_style" => cards.style, "notes_width" => cards.width, "notes_lines" => cards.lines, "notes_most" => cards.most, "notes_picture" => cards.picture,
    "notes_countdown" => cards.countdown, "notes_wait" => cards.wait, "notes_own_time" => cards.own_time, "notes_warn_time" => cards.warn_time, "notes_group" => cards.group,
    "notes_gap" => cards.gap, "notes_margin" => cards.margin, "quiet_fullscreen" => cards.quiet_full, "quiet_hours" => cards.quiet_hours, "quiet_apps" => cards.quiet_apps,
    "quiet" => quiet,
    "mouse_speed" => mouse.speed, "mouse_accel" => mouse.accel, "natural_scroll" => mouse.natural, "scroll_speed" => mouse.scroll,
    "touchpad_tap" => mouse.tap, "touchpad_natural" => mouse.pad_natural, "touchpad_typing" => mouse.rests,
    "touchpad" => mouse.pad, "touchpad_speed" => mouse.pad_speed, "touchpad_scroll" => mouse.pad_scroll, "touchpad_click" => mouse.pad_click,
    "touchpad_scroll_with" => mouse.pad_edge, "touchpad_drag" => mouse.pad_drag, "touchpad_drag_lock" => mouse.pad_lock,
    "middle_click" => mouse.both, "scroll_button" => mouse.hold, "swipe_length" => mouse.swipe,
    "left_handed" => mouse.left_handed, "cursor" => cursor, "cursor_size" => cursor_size, "cursor_hide" => cursor_hide,
    "keyboard" => keyboard, "keyboard_options" => keyboard_options, "numlock" => numlock, "repeat_delay" => repeat_delay, "repeat_rate" => repeat_rate,
    "terminal" => terminal, "files" => files, "browser" => browser, "lock" => lock, "trusted_apps" => trusted_apps,
    "icons" => icons.on, "icons_folder" => icons.folder, "icons_look" => icons.look, "icons_size" => icons.size, "icons_side" => icons.side,
    "icons_order" => icons.order, "icons_open" => icons.open, "icons_names" => icons.names, "icons_home" => icons.home, "icons_trash" => icons.trash, "icons_hidden" => icons.hidden,
    "icons_name_at" => icons.name_at, "icons_name_width" => icons.name_size.0, "icons_name_lines" => icons.name_size.1, "icons_name_shade" => icons.name_shade,
    "icons_name_color" => icons.name_color, "icons_endings" => icons.endings, "icons_gap" => icons.gap, "icons_margin" => icons.margin,
    "icons_rows" => icons.rows, "icons_bottom" => icons.bottom, "icons_folders_first" => icons.folders_first, "icons_reverse" => icons.reverse,
    "icons_plate" => icons.plate, "icons_mark" => icons.mark, "icons_arrive" => icons.arrive, "icons_colors" => icons.colors, "icons_drawings" => icons.drawings,
    "widget_frame" => widgets.frame, "widget_opacity" => widgets.opacity, "widget_fixed" => widgets.fixed,
    "widget_clock_style" => widgets.clock_style, "widget_clock_size" => widgets.clock_size, "widget_clock_text" => widgets.clock_text,
    "widget_clock_date" => widgets.clock_date, "widget_clock_letter" => widgets.clock_letter,
    "widget_notes_file" => widgets.notes_file, "widget_picture_file" => widgets.picture_file, "widget_picture_size" => widgets.picture_size,
    "widget_size" => widgets.size, "widget_titles" => widgets.titles, "widget_colors" => widgets.colors, "widget_gap" => widgets.gap, "widget_margin" => widgets.margin,
    "widget_rune_letter" => widgets.rune_letter, "widget_rune_size" => widgets.rune_size, "widget_pc_logo" => widgets.pc_logo,
    "widget_graph_of" => widgets.graph_of, "widget_graph_width" => widgets.graph_size.0, "widget_graph_height" => widgets.graph_size.1,
    "widget_countdown_to" => widgets.countdown_to, "widget_countdown_text" => widgets.countdown_text,
    "widget_todo_file" => widgets.todo_file, "widget_todo_lines" => widgets.todo_lines, "widget_todo_done" => widgets.todo_done,
    "widget_timer_minutes" => widgets.timer_minutes, "widget_timer_break" => widgets.timer_break, "widget_weather_place" => widgets.weather_place,
    "widget_weather_units" => widgets.weather_units, "widget_weather_days" => widgets.weather_days, "widget_keys_show" => widgets.keys_show,
    "wallpaper_folder" => paper_folder, "wallpaper_every" => paper_every, "wallpaper_order" => paper_order,
    "wallpaper_size" => look.wallpaper_size, "wallpaper_fit" => look.wallpaper_fit, "wallpaper_keep" => look.wallpaper_keep,
    "wallpaper_colors" => look.wallpaper_colors, "wallpaper_dim" => look.wallpaper_dim, "wallpaper_moves" => look.wallpaper_moves,
    "wallpaper_speed" => look.wallpaper_speed, "wallpaper_change" => look.wallpaper_change, "wallpaper_from" => look.wallpaper_from,
    "wallpaper_time" => look.wallpaper_time,
    "lock_open" => look.gate.open, "lock_close" => look.gate.close, "lock_from" => look.gate.from, "lock_time" => look.gate.time,
    "lock_wallpaper" => look.gate.wallpaper, "lock_dim" => look.gate.dim, "lock_place" => look.gate.place, "lock_clock_place" => look.gate.clock_place,
    "lock_clock" => look.gate.clock, "lock_clock_size" => look.gate.clock_size, "lock_clock_text" => look.gate.clock_text, "lock_clock_date" => look.gate.clock_date,
    "lock_mask" => look.gate.mask, "lock_face" => look.gate.face, "lock_text" => look.gate.text, "lock_title" => look.gate.title,
    "ask" => look.ask.by, "ask_place" => look.ask.place, "ask_dim" => look.ask.dim, "ask_sign" => look.ask.sign, "ask_title" => look.ask.title,
    "ask_open" => look.ask.open, "ask_close" => look.ask.close,
    "lock_power" => look.gate.power, "lock_grace" => look.gate.grace, "lock_sleep" => look.gate.sleep, "lock_off" => look.gate.off,
    "signature_place" => look.signature_place, "signature_size" => look.signature_size, "signature_colors" => look.signature_colors,
    "snow_size" => look.snow_size, "snow_wind" => look.snow_wind, "snow_way" => look.snow_way, "snow_colors" => look.snow_colors, "snow_over" => look.snow_over, "snow_depth" => look.snow_depth,
    "cursor_shake" => pointer.shake, "cursor_trail" => pointer.trail, "cursor_trail_time" => pointer.trail_time, "cursor_trail_colors" => pointer.trail_colors, "cursor_trail_size" => pointer.trail_size, "cursor_trail_way" => pointer.trail_way,
    "zoom_step" => zoom.step, "zoom_most" => zoom.most, "zoom_sharp" => zoom.sharp, "pick_as" => pick_as,
    "float_place" => float_place, "float_remember" => float_remember, "pocket_at" => pockets.at, "pocket_wide" => pockets.wide, "pocket_high" => pockets.high, "pocket_away" => pockets.away,
    "sound_note" => chimes.note, "sound_warning" => chimes.warning, "sound_shot" => chimes.shot, "sound_volume" => chimes.volume, "sound_welcome" => chimes.welcome, "sounds_loud" => chimes.loud,
    "start_apps" => start_apps, "settings_page" => settings_page, "float_size" => float_size, "drag_opacity" => drag_opacity, "settings_width" => panel_width, "settings_height" => panel_height, "title_double" => title_double, "title_middle" => title_middle, "title_right" => title_right, "title_wheel" => title_wheel,
    "quick" => quick.show, "quick_for" => quick.of, "quick_style" => quick.style, "quick_letters" => quick.letters, "quick_at" => quick.at,
    "quick_length" => quick.length, "quick_time" => quick.time, "quick_colors" => quick.colors, "quick_words" => quick.words, "volume_most" => volume_most,
    "shots_folder" => shots.folder, "shots_name" => shots.name, "shots_save" => shots.save, "shots_copy" => shots.copy, "shots_pointer" => shots.pointer,
    "shots_delay" => shots.delay, "shots_note" => shots.note, "shots_then" => shots.then,
    "night_theme" => night_theme, "night_wallpaper" => night_wallpaper, "night_hours" => night_hours,
    "look_colors" => dresses.colors, "look_wallpaper" => dresses.wallpaper, "look_snow" => dresses.snow, "look_sigil" => dresses.sigil, "look_desktop" => dresses.desktop,
    "look_windows" => dresses.windows, "look_animations" => dresses.animations, "look_bar" => dresses.bar, "look_menus" => dresses.menus,
    "descriptions" => descriptions, "runesmith" => runesmith, "nickname" => nickname,
}

/// What a rule can change for some windows only.
pub const FOR_WINDOWS: &[&str] = &[
    "theme", "background", "surface", "raised", "line", "text", "dim", "accent", "accent2", "alert",
    "frame", "frame_text", "border", "radius", "gaps", "title", "title_text", "buttons", "button_text", "buttons_side", "darken",
    "frame_colors", "frame_colors_inactive", "frame_spin", "shadow", "shadow_strength", "shadow_color", "behind",
    "open", "close", "open_time", "close_time", "open_curve", "close_curve", "open_from", "close_to", "pop_size", "slide_by",
    "runes_pattern", "runes_ragged", "runes_trail", "runes_size", "runes_shuffle", "runes_colors",
];

const COLOURS: [&str; 9] = ["background", "surface", "raised", "line", "text", "dim", "accent", "accent2", "alert"];
const SIDES: [&str; 3] = ["bar_left", "bar_center", "bar_right"];

/// The tile of the control center a setting such as `tile_night` is about.
fn tile_of(key: &str) -> Option<&'static str> {
    let name = key.strip_prefix("tile_")?;
    TILES.into_iter().find(|t| *t == name)
}

/// The part of the bar a setting such as `part_volume` is about.
fn part_of(key: &str) -> Option<Module> {
    let name = key.strip_prefix("part_")?;
    MODULES.iter().find(|(n, _)| *n == name).map(|(_, m)| *m)
}

const DEEDS: [&str; 12] = [
    "corner_topleft", "corner_topright", "corner_bottomright", "corner_bottomleft",
    "swipe3_left", "swipe3_right", "swipe3_up", "swipe3_down", "swipe4_left", "swipe4_right", "swipe4_up", "swipe4_down",
];
const USUAL_DEEDS: [&str; 12] = ["", "", "", "", "workspace next", "workspace previous", "overview", "desktop", "", "", "", ""];

/// What the pointer does in a corner, and fingers on a touchpad.
fn deed_of(key: &str) -> Option<usize> {
    DEEDS.iter().position(|d| *d == key)
}

/// `widget_clock` and its like
/// How big one of the widgets is.
fn zoom_of(key: &str) -> Option<usize> {
    widget_of(key.strip_suffix("_zoom")?)
}

fn widget_of(key: &str) -> Option<usize> {
    crate::widgets::WIDGETS.iter().position(|(k, ..)| *k == key)
}

/// `snap_left` and its like
fn zone_of(key: &str) -> Option<usize> {
    let edge = key.strip_prefix("snap_")?;
    crate::snap::EDGES.iter().position(|e| *e == edge)
}

/// What is wrong with letters the user typed, if something is.
fn misfit(key: &str, value: &str) -> Option<&'static str> {
    let narrow = value.chars().all(|c| char_cols(c) == 1);
    let words: Vec<&str> = value.split_whitespace().collect();
    match key {
        "menu_letter" if value.chars().count() != 1 || text_cols(value) > 2 => Some("needs one letter"),
        "apps_web" if !value.is_empty() && !["https://", "http://"].iter().any(|s| value.starts_with(s)) => Some("needs an address that ends where the words go, such as https://duckduckgo.com/?q="),
        "power_items" if value.split_whitespace().next().is_none() || value.split_whitespace().any(|w| crate::menu::Power::named(w).is_none()) =>
            Some("needs some of the words lock, screen, suspend, hibernate, logout, restart, firmware and shutdown"),
        "control_shows" if words.is_empty() || words.iter().enumerate().any(|(i, w)| !crate::control::PARTS.contains(w) || words[..i].contains(w)) =>
            Some("needs some of the words tiles, sliders, music, notifications and buttons, each once"),
        "control_sliders" if words.iter().any(|w| !crate::control::SLIDERS.contains(w)) => Some("needs some of the words volume, mic and brightness"),
        "quick_for" if words.iter().any(|w| crate::quick::Level::named(w).is_none()) => Some("needs some of the words volume, mic, brightness, language, caps and workspace"),
        "quick_letters" if !narrow || value.chars().count() != 2 => Some("needs two narrow letters: a full one and an empty one"),
        "shots_name" if value.is_empty() || value.contains('/') => Some("needs a name without a /, such as %Y-%m-%d_%H-%M-%S"),
        "frame_text" if !narrow || value.chars().count() != 8 => Some("needs eight narrow letters, from the top left corner around"),
        "button_text" if words.len() != 3 || words.iter().any(|w| !(1..=5).contains(&text_cols(w))) => {
            Some("needs three short words: minimize, maximize and close")
        }
        "buttons_shown" if words.iter().enumerate().any(|(i, w)| !["minimize", "maximize", "close"].contains(w) || words[..i].contains(w)) => Some("needs some of the words minimize, maximize and close, each once"),
        "wallpaper_letters" if !narrow || value.is_empty() => Some("needs narrow letters, from dark to light"),
        "workspace_letters" if words.len() > 1 => {
            (words.len() > 10 || words.iter().any(|w| text_cols(w) > 12)).then_some("needs up to ten names, none longer than twelve letters")
        }
        "workspace_letters" if value.chars().count() != 10 || value.chars().any(|c| !(1..=2).contains(&char_cols(c))) => {
            Some("needs ten letters, one for each workspace, or names with spaces between")
        }
        "apps_icon" if !(1..=12).contains(&text_cols(value)) => Some("needs one to twelve letters"),
        "bar_separator" if text_cols(value) > 8 => Some("has room for eight letters"),
        "snow_letters" if words.is_empty() => Some("needs a letter or more"),
        "widget_countdown_to" if crate::stats::until(value).is_none() => Some("is a day such as 2027-01-01 or 12-24, and a time such as 18:00 if you want"),
        "widget_clock_letter" if !narrow || value.chars().count() != 1 => Some("needs one narrow letter"),
        _ => None,
    }
}

impl Config {
    pub fn dir() -> PathBuf {
        let dir = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).unwrap_or_else(|| {
            PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".config")
        });
        dir.join("runewm")
    }

    pub fn path() -> PathBuf {
        Self::dir().join("config")
    }

    /// The settings at the start, and what is wrong with them. Without a file, it makes one with everything in it.
    pub fn first() -> (Self, Vec<String>) {
        let path = Self::path();
        if let Err(err) = std::fs::create_dir_all(theme::folder()) {
            tracing::warn!("{}: {err}", theme::folder().display());
        }
        if let Some(config) = Self::again() {
            return config;
        }
        // everything as usual, only the keyboard is the one this computer was set up with
        let keyboard = Some(crate::login::keyboard()).filter(|k| k != "keyboard = us\n").unwrap_or_default();
        if let Err(err) = std::fs::write(&path, template() + &keyboard) {
            tracing::warn!("{}: {err}", path.display());
        }
        Self::parse(&keyboard)
    }

    /// The settings as they are now. Nothing if there is no file: some editors take it away for a moment.
    pub fn again() -> Option<(Self, Vec<String>)> {
        let path = Self::path();
        match source::load(&path) {
            Ok(text) => Some(Self::parse(&text)),
            Err(_) if !path.exists() => None,
            Err(why) => Some((Self::default(), vec![format!("{}: {why}", path.display())])),
        }
    }

    /// Reads the file again a moment after anyone has written it.
    pub fn watch(&self, handle: &LoopHandle<'static, Rune>) -> std::io::Result<std::fs::File> {
        // SAFETY: plain calls; the descriptor is ours alone from here on
        let watch = unsafe {
            let fd = libc::inotify_init1(libc::IN_NONBLOCK | libc::IN_CLOEXEC);
            if fd < 0 {
                return Err(std::io::Error::last_os_error());
            }
            std::fs::File::from(OwnedFd::from_raw_fd(fd))
        };
        let ours = watch.try_clone()?;
        self.watch_files(&ours)?;
        let _ = handle.insert_source(Generic::new(watch, Interest::READ, Mode::Level), move |_, watch, state| {
            let mut buffer = [0; 4096];
            while (&**watch).read(&mut buffer).is_ok_and(|n| n > 0) {}
            // some editors write twice
            let later = Timer::from_duration(Duration::from_millis(60));
            if !std::mem::replace(&mut state.reload_soon, true) {
                let _ = state.handle.insert_source(later, |_, _, state| {
                    state.reload_soon = false;
                    state.reload();
                    TimeoutAction::Drop
                });
            }
            Ok(PostAction::Continue)
        });
        Ok(ours)
    }

    /// Looks after every file that has a say. Ones that are watched already don't mind.
    pub fn watch_files(&self, watch: &std::fs::File) -> std::io::Result<()> {
        let path = Self::path();
        // the folders, because many editors put a new file in place of the old; and the real one behind a link
        let files = [std::fs::canonicalize(&path).unwrap_or_else(|_| path.clone()), path, theme::folder().join("any")];
        for dir in files.iter().chain(&self.included).filter_map(|f| f.parent()).filter(|d| d.is_dir()) {
            let Ok(dir) = std::ffi::CString::new(dir.as_os_str().as_encoded_bytes()) else { continue };
            // SAFETY: the string outlives the call
            if unsafe { libc::inotify_add_watch(watch.as_raw_fd(), dir.as_ptr(), libc::IN_CLOSE_WRITE | libc::IN_MOVED_TO) } < 0 {
                return Err(std::io::Error::last_os_error());
            }
        }
        Ok(())
    }

    pub fn parse(text: &str) -> (Self, Vec<String>) {
        let source::Source { mut lines, words, files, mut wrong, .. } = source::read(text, &Self::dir());
        let mut config = Self { words, included: files, ..Self::default() };
        // the first `start` takes the place of the usual ones
        if lines.iter().any(|l| l.key == "start") {
            config.start.clear();
        }
        // others build on these, wherever they stand in the file
        lines.sort_by_key(|l| !["theme", "module", "widget", "tile"].contains(&l.key.as_str()));
        for line in lines {
            if let Err(why) = config.set(&line.key, &line.value, line.own) {
                wrong.push((line.n, format!("{}: {why}", line.at)));
            }
        }
        config.nightfall();
        config.look.free = config.window_mode == WindowMode::Free;
        wrong.sort_by_key(|(n, _)| *n);
        (config, wrong.into_iter().map(|(_, why)| why).collect())
    }

    /// Does what one line of the file says, or of an included one.
    fn set(&mut self, key: &str, value: &str, own: bool) -> Result<(), String> {
        // the theme goes along with these, but colours the user has chosen don't
        if !["theme_hue", "theme_strength", "theme_contrast", "theme_match", "wallpaper"].contains(&key) {
            return self.take(key, value, own);
        }
        let old = self.look.base(&self.look.theme_name);
        let done = self.take(key, value, own);
        self.look.retune(old);
        done
    }

    fn take(&mut self, key: &str, value: &str, own: bool) -> Result<(), String> {
        let setting = settings::find(key).ok_or(format!("unknown key {key:?}"))?;
        if setting.what == What::Lines {
            return self.add_line(setting.key, value, own);
        }
        let value = source::expand(value, &self.words);
        let value = value.trim();
        let one_of = |names: &[&str]| Err(format!("{key} is one of {}, not {value:?}", names.join(", ")));
        match setting.what {
            What::Theme => {
                (self.look.theme, self.look.theme_name) = (self.look.base(value)?, value.into());
                return Ok(());
            }
            // back to what the theme says
            What::Colour if value.is_empty() => {
                let mut plain = Self::default();
                plain.look.theme = self.look.base(&self.look.theme_name)?;
                if let Some(field) = self.field_mut(key) {
                    field.put(&plain.value(key));
                }
                return Ok(());
            }
            What::Pick(settings::List::Sounds) if !crate::chimes::is_there(value) => return Err(format!("there is no sound {value:?} in ~/.local/share/sounds or /usr/share/sounds/freedesktop")),
            What::Pick(settings::List::Themes) if !value.is_empty() => { theme::load(value)?; }
            What::Names(names) if !names.contains(&value) => return one_of(names),
            What::Number(from, to, ..) if !value.parse::<f32>().is_ok_and(|n| (from..=to).contains(&n)) => {
                return Err(format!("{key} must be {from} to {to}, got {value:?}"));
            }
            _ => {}
        }
        if let Some(side) = SIDES.iter().position(|s| *s == key) {
            let own = &self.look.own;
            // the user's own come first, as a new version may bring a part with the same name
            let named = |word: &str| own.iter().position(|o| o.name == word).map(Module::Own)
                .or_else(|| MODULES.iter().find(|(n, _)| *n == word).map(|(_, m)| *m));
            let found: Result<Vec<_>, String> = value.split_whitespace().map(|word| named(word).ok_or_else(|| {
                let all: Vec<&str> = MODULES.iter().map(|m| m.0).chain(own.iter().map(|o| o.name.as_str())).collect();
                format!("the bar can show {}, not {word:?}", all.join(", "))
            })).collect();
            self.look.modules[side] = found?;
            return Ok(());
        }
        if let Some(part) = part_of(key) {
            let place = PLACES.iter().position(|p| *p == value);
            // where on that side is what `bar_left` and the others say
            let stays = place.filter(|side| self.look.modules.get(*side).is_some_and(|side| side.contains(&part)));
            self.look.modules.iter_mut().enumerate().filter(|(side, _)| Some(*side) != stays).for_each(|(_, side)| side.retain(|m| *m != part));
            match place.filter(|_| stays.is_none()) {
                // there it stands with the others of its kind, before the settings and the power button
                Some(2) => self.look.modules[2].insert(0, part),
                Some(side @ 0..2) => self.look.modules[side].push(part),
                _ => {}
            }
            return Ok(());
        }
        if let Some(name) = tile_of(key) {
            let tiles = &mut self.look.lists.control.tiles;
            let mut words: Vec<&str> = tiles.split_whitespace().filter(|w| *w != name).collect();
            if value == "on" {
                words.push(name);
            } else if value != "off" {
                return Err(format!("{key} is on or off, not {value:?}"));
            }
            *tiles = words.join(" ");
            return Ok(());
        }
        if let "control_tiles" | "control_buttons" = key {
            let own = &self.look.lists.control.own;
            if let Some(word) = value.split_whitespace().find(|w| !TILES.contains(w) && !own.iter().any(|o| o.name == *w)) {
                let all: Vec<&str> = TILES.into_iter().chain(own.iter().map(|o| o.name.as_str())).collect();
                return Err(format!("the control center has {}, not {word:?}", all.join(", ")));
            }
        }
        // spaces at the ends count between quotes
        let inner = value.strip_prefix('"').and_then(|v| v.strip_suffix('"')).filter(|inner| match setting.what {
            What::Ideas(_) | What::Pick(_) => true,
            // in a text of the user's they can be meant to be seen, unless there are spaces to hold
            What::Text => inner.trim() != *inner,
            _ => false,
        }).unwrap_or(value);
        if let Some(why) = misfit(key, inner) {
            return Err(format!("{key} {why}, got {inner:?}"));
        }
        if deed_of(key).is_some() && !inner.is_empty() {
            crate::keys::action(inner)?;
        }
        let field: &mut dyn AnyField = if let Some(i) = zone_of(key) { &mut self.snap.zones[i] }
            else if let Some(i) = deed_of(key) { &mut self.deeds[i] }
            else if let Some(i) = widget_of(key) { &mut self.widgets.places[i] }
            else if let Some(i) = zoom_of(key) { &mut self.widgets.zooms[i] }
            else { self.field_mut(key).ok_or(format!("unknown key {key:?}"))? };
        if field.put(inner) {
            if let "effect_shader" | "screen_shader" = key {
                let path = (!inner.is_empty()).then(|| source::path(inner, &Self::dir()));
                // it is watched even if it isn't there yet
                self.included.extend(path.clone());
                let code = path.map_or(Ok(String::new()), |p| source::load(&p).map_err(|err| format!("{}: {err}", p.display())));
                let place = if key == "effect_shader" { &mut self.look.effect_code } else { &mut self.look.screen_code };
                *place = code?;
            }
            return Ok(());
        }
        Err(match setting.what {
            What::Switch => format!("{key} is on or off, not {value:?}"),
            What::Colour => format!("{key} needs a color such as #9fd8ff, got {value:?}"),
            _ if widget_of(key).is_some() => format!("{key} is off, {}, or percent from the left and the top such as 20,75, not {value:?}", CORNERS.map(|c| c.0).join(", ")),
            _ if zone_of(key).is_some() => format!("{key} is maximize, off, or left, top, width and height in percent such as 0 0 50 100, not {value:?}"),
            _ => format!("{key} is {}, not {value:?}", setting.note),
        })
    }

    /// One more of something there can be many of.
    fn add_line(&mut self, key: &'static str, line: &str, own: bool) -> Result<(), String> {
        let value = source::expand(line, &self.words);
        let value = value.trim();
        match key {
            "bind" => self.binds.add(value)?,
            "rule" => {
                let rule = Rule::parse(value)?;
                self.look_with(&rule.look)?;
                self.rules.push(rule);
            }
            // an empty `start =` means nothing starts
            "start" => if !value.is_empty() { self.start.push(value.into()) },
            "picture_folder" => if !value.is_empty() { self.picture_folders.push(value.into()) },
            "picture" => if !value.is_empty() { self.pictures.push(value.into()) },
            "on" => {
                let (event, command) = value.split_once(char::is_whitespace).map(|(e, c)| (e.to_lowercase(), c.trim())).unwrap_or_default();
                if !EVENTS.contains(&event.as_str()) || command.is_empty() {
                    return Err(format!("on needs one of {} and a command, got {value:?}", EVENTS.join(", ")));
                }
                self.on.push((event, command.into()));
            }
            // on top of the usual ones
            "env" => {
                let (name, to) = value.split_once('=').map(|(n, v)| (n.trim(), v.trim())).filter(|(n, _)| !n.is_empty())
                    .ok_or(format!("env needs NAME=value, got {value:?}"))?;
                match self.env.iter_mut().find(|(k, _)| k == name) {
                    Some(old) => old.1 = to.into(),
                    None => self.env.push((name.into(), to.into())),
                }
            }
            "tile" => {
                let new = crate::control::own_tile(value)?;
                let all = &mut self.look.lists.control.own;
                all.retain(|o| o.name != new.name);
                all.push(new);
            }
            "module" => {
                let mut words = value.splitn(3, char::is_whitespace);
                let (name, every, command) = (words.next().unwrap_or(""), words.next().unwrap_or(""), words.next().unwrap_or("").trim());
                let every = every.parse().ok().filter(|n| (1..=86_400).contains(n));
                let (Some(every), false) = (every, command.is_empty()) else {
                    return Err(format!("module needs a name, seconds and a command, such as disk 60 df -h /; got {value:?}"));
                };
                let part = OwnPart { name: name.into(), every, command: command.into(), click: String::new() };
                match self.look.own.iter_mut().find(|o| o.name == name) {
                    Some(old) => *old = part,
                    None => self.look.own.push(part),
                }
            }
            "widget" => {
                let mut words = value.splitn(4, char::is_whitespace);
                let mut word = || words.next().unwrap_or("").trim();
                let (name, place, every, command) = (word(), Place::read(word()), word().parse().ok().filter(|n| (1..=86_400).contains(n)), word());
                let (Some(place), Some(every), false) = (place, every, command.is_empty()) else {
                    return Err(format!("widget needs a name, a place, seconds and a command, such as system right 60 fastfetch; got {value:?}"));
                };
                let widget = OwnWidget { name: name.into(), place, every, command: command.into(), click: String::new() };
                match self.widgets.own.iter_mut().find(|o| o.name == name) {
                    Some(old) => *old = widget,
                    None => self.widgets.own.push(widget),
                }
            }
            "widget_click" => {
                let (name, command) = value.split_once(char::is_whitespace).unwrap_or((value, ""));
                let own = self.widgets.own.iter_mut().find(|o| o.name == name)
                    .ok_or(format!("widget_click needs the name of a widget of yours and a command, got {value:?}"))?;
                own.click = command.trim().into();
            }
            "part_color" | "widget_color" => {
                let (name, rest) = value.split_once(char::is_whitespace).unwrap_or((value, ""));
                let (thing, first) = if key == "part_color" { ("part", "icon") } else { ("widget", "accent") };
                let colours: Option<Vec<Rgb>> = rest.split_whitespace().map(theme::parse).collect();
                let colours = colours.filter(|c| (1..=3).contains(&c.len()))
                    .ok_or(format!("{key} needs the name of a {thing} and one to three colors: its {first}, its text, and what is behind it; got {value:?}"))?;
                if key == "part_color" {
                    self.part_look(name)?.colours = colours;
                } else {
                    if !crate::widgets::named(name) && !self.widgets.own.iter().any(|o| o.name == name) {
                        return Err(format!("there is no widget called {name:?}"));
                    }
                    self.widgets.dress.retain(|(n, _)| n != name);
                    self.widgets.dress.push((name.into(), colours));
                }
            }
            "workspace_tiling" => {
                let (number, kind) = value.split_once(char::is_whitespace).unwrap_or((value, ""));
                let ws = number.parse().ok().filter(|n| (1..=crate::shell::WORKSPACES).contains(n));
                let (ws, kind) = ws.zip(Tiling::read(kind.trim()))
                    .ok_or(format!("workspace_tiling needs the number of a workspace and one of {}; got {value:?}", Tiling::NAMES.join(", ")))?;
                self.plans.push((ws - 1, kind));
            }
            "part_icon" => {
                let (name, icon) = value.split_once(char::is_whitespace).map(|(n, i)| (n, i.trim())).filter(|(_, i)| (1..=12).contains(&text_cols(i)))
                    .ok_or(format!("part_icon needs the name of a part and one to twelve letters, or none; got {value:?}"))?;
                self.part_look(name)?.icon = Some(if icon == "none" { String::new() } else { icon.into() });
            }
            "part_text" => {
                let (name, text) = value.split_once(char::is_whitespace).map(|(n, t)| (n, t.trim())).filter(|(_, t)| (1..=40).contains(&text_cols(t)))
                    .ok_or(format!("part_text needs the name of a part and up to 40 letters, with {{}} for what it says by itself; got {value:?}"))?;
                self.part_look(name)?.text = Some(text.into());
            }
            "dock_icon" => {
                let new = crate::dock::own_icon(value)?;
                let all = &mut self.dock.own;
                all.retain(|(name, ..)| *name != new.0);
                all.push(new);
            }
            "sign" => {
                let (symbol, letters) = value.split_once(char::is_whitespace).and_then(|(name, l)| Some((crate::signs::named_so(name)?, l.trim()))).filter(|(_, l)| (1..=2).contains(&text_cols(l)))
                    .ok_or(format!("sign needs the name of a symbol and one or two letters, such as bell ♪; the names are {}; got {value:?}", crate::signs::names().collect::<Vec<_>>().join(", ")))?;
                self.look.own_signs.push((symbol, letters.into()));
            }
            "part_click" => {
                let mut words = value.splitn(3, char::is_whitespace);
                let (name, button, what) = (words.next().unwrap_or(""), words.next().unwrap_or(""), words.next().unwrap_or("").trim());
                let button = PART_BUTTONS.iter().find(|b| **b == button).filter(|_| !what.is_empty())
                    .ok_or(format!("part_click needs the name of a part, one of {}, and what a key can do; got {value:?}", PART_BUTTONS.join(", ")))?;
                crate::keys::action(what)?;
                self.part_look(name)?.clicks.push((button, what.into()));
            }
            _ => {
                let (name, command) = value.split_once(char::is_whitespace).unwrap_or((value, ""));
                let own = self.look.own.iter_mut().find(|o| o.name == name)
                    .ok_or(format!("module_click needs the name of a module and a command, got {value:?}"))?;
                own.click = command.trim().into();
            }
        }
        self.lines.push((key, line.into(), own));
        Ok(())
    }

    /// What is different about one part of the bar.
    fn part_look(&mut self, name: &str) -> Result<&mut PartLook, String> {
        let bars = &mut self.look.bars;
        if !MODULES.iter().any(|(n, _)| *n == name) && !self.look.own.iter().any(|o| o.name == name) {
            return Err(format!("the bar has no part called {name:?}"));
        }
        let at = bars.parts.iter().position(|p| p.name == name).unwrap_or_else(|| {
            bars.parts.push(PartLook { name: name.into(), ..Default::default() });
            bars.parts.len() - 1
        });
        Ok(&mut bars.parts[at])
    }

    /// The look with a few things changed, for the windows of a rule.
    pub fn look_with(&self, changes: &[(String, String)]) -> Result<Look, String> {
        let mut then = Self { look: self.look.clone(), ..Self::default() };
        for (key, value) in changes {
            if !FOR_WINDOWS.contains(&key.as_str()) {
                return Err(format!("a rule can't change {key:?}, only {}", FOR_WINDOWS.join(", ")));
            }
            then.set(key, value, true)?;
        }
        let mut hasher = DefaultHasher::new();
        (self.look.stamp, changes).hash(&mut hasher);
        // it is counted with, so not too big
        then.look.stamp = hasher.finish() >> 24;
        Ok(then.look)
    }

    /// The same, or nothing if nothing is different.
    /// What a window looks like whose rule has something to say about that, or that has the screen to itself.
    pub fn window_look(&self, changes: &[(String, String)], alone: Alone) -> Option<Rc<Look>> {
        // the settings have been through this already, so it works
        let own = (!changes.is_empty()).then(|| self.look_with(changes).ok()).flatten();
        if alone == Alone::Same {
            return own.map(Rc::new);
        }
        let mut look = own.unwrap_or_else(|| self.look.clone());
        (look.gaps, look.radius, look.shadow) = (0, 0, 0);
        if alone == Alone::Bare {
            (look.frame, look.border, look.title, look.buttons) = (Frame::Square, 0, Title::Off, Buttons::Off);
        }
        // another picture than the usual one
        look.stamp = look.stamp.wrapping_mul(4) ^ (1 << 40) ^ alone as u64;
        Some(Rc::new(look))
    }

    pub fn xkb(&self) -> XkbConfig<'_> {
        let options = Some(self.keyboard_options.clone()).filter(|o| !o.is_empty());
        XkbConfig { layout: &self.keyboard, options, ..Default::default() }
    }

    /// How big the cursor is on the monitor.
    pub fn cursor_pixels(&self) -> u32 {
        (self.cursor_size as f32 * self.screen.scale).round() as u32
    }

    /// A setting as it would stand in the file.
    pub fn value(&self, key: &str) -> String {
        if key == "theme" {
            return self.look.theme_name.clone();
        }
        if self.day.is_some() && (key == "wallpaper" || self.is_colour(key)) {
            return self.daylight().value(key);
        }
        if let Some(side) = SIDES.iter().position(|s| *s == key) {
            return self.look.modules[side].iter().map(|m| self.look.part_name(*m)).collect::<Vec<_>>().join(" ");
        }
        if let Some(name) = tile_of(key) {
            return if self.look.lists.control.tiles.split_whitespace().any(|w| w == name) { "on" } else { "off" }.into();
        }
        if let Some(part) = part_of(key) {
            return PLACES[self.look.modules.iter().position(|side| side.contains(&part)).unwrap_or(3)].into();
        }
        let text = if let Some(i) = zone_of(key) { self.snap.zones[i].text() }
            else if let Some(i) = deed_of(key) { self.deeds[i].clone() }
            else if let Some(i) = widget_of(key) { Field::text(&self.widgets.places[i]) }
            else if let Some(i) = zoom_of(key) { Field::text(&self.widgets.zooms[i]) }
            else { self.field(key).map(AnyField::get).unwrap_or_default() };
        if text.trim() == text { text } else { format!("\"{text}\"") }
    }

    /// All of a setting that can be there many times, as in the file.
    pub fn values(&self, key: &str) -> Vec<String> {
        if key == "start" && !self.lines.iter().any(|(k, ..)| *k == key) {
            return self.start.clone();
        }
        // an empty `start =` is there to say that there is none
        self.lines.iter().filter(|(k, v, _)| *k == key && !v.is_empty()).map(|(_, v, _)| v.clone()).collect()
    }

    /// What a setting would become with `+2`, `-2`, `toggle` or a new value, if it can be that.
    pub fn changed(&self, key: &str, value: &str) -> Result<String, String> {
        let setting = settings::find(key).ok_or(format!("unknown key {key:?}"))?;
        if setting.what == What::Lines {
            return Err(format!("{key} can be there many times, so it is changed in the file"));
        }
        let old = self.value(key);
        let new = match (value, setting.what) {
            ("toggle", What::Switch) => if old == "on" { "off" } else { "on" }.into(),
            (_, What::Number(from, to, ..)) if value.starts_with(['+', '-']) && let (Ok(old), Ok(by)) = (old.parse::<f32>(), value.parse::<f32>())
                // a negative number of its own, not a step
                && !(from < 0.0 && value.starts_with('-')) =>
            {
                (((old + by) * 1000.0).round() / 1000.0).clamp(from, to).to_string()
            }
            _ => value.into(),
        };
        self.checked(key, &new)
    }

    pub fn is_colour(&self, key: &str) -> bool {
        key == "theme" || COLOURS.contains(&key)
    }

    /// As it says in the file, whatever the time is.
    fn daylight(&self) -> Self {
        let mut then = self.clone();
        if let Some((theme, wallpaper)) = then.day.take() {
            (then.look.theme, then.look.wallpaper) = (theme, wallpaper);
        }
        then
    }

    /// Whether the other theme should be on now.
    pub fn is_night(&self) -> bool {
        !(self.night_theme.is_empty() && self.night_wallpaper.is_empty()) && self.night_hours.now(crate::stats::minute_of_day())
    }

    /// Whether what is on is for another time of the day.
    pub fn is_late(&self) -> bool {
        self.is_night() != self.day.is_some()
    }

    /// When the night ends, while it is one.
    pub fn dawn(&self) -> Option<String> {
        self.day.as_ref()?;
        Some(self.night_hours.text().split_once('-').map_or("morning".into(), |(_, end)| end.to_string()))
    }

    fn nightfall(&mut self) {
        if !self.is_night() {
            return;
        }
        self.day = Some((self.look.theme, self.look.wallpaper.clone()));
        let old = self.look.base(&self.look.theme_name);
        if !self.night_wallpaper.is_empty() {
            self.look.wallpaper.clone_from(&self.night_wallpaper);
        }
        match Some(&self.night_theme).filter(|t| !t.is_empty()).and_then(|name| self.look.base(name).ok()) {
            Some(theme) => self.look.theme = theme,
            None => self.look.retune(old),
        }
    }

    /// The same settings, but for one.
    pub fn with(&self, key: &str, value: &str) -> Result<Self, String> {
        let mut then = self.daylight();
        then.set(key, value, true).map(|()| then)
    }

    /// A value as it would stand in the file, if the setting can have it.
    pub fn checked(&self, key: &str, value: &str) -> Result<String, String> {
        let value = value.replace(['\n', '\r'], " ").trim().to_string();
        let mut then = self.daylight();
        then.set(key, &value, true)?;
        // a colour goes back to the theme's with nothing
        Ok(if value.is_empty() { value } else { then.value(key) })
    }

    /// What would be wrong with these lines in place of the ones there are.
    pub fn check_lines(&self, key: &'static str, lines: &[String]) -> Result<(), String> {
        let mut then = self.clone();
        match key {
            "bind" => then.binds = Binds::default(),
            "rule" => then.rules.clear(),
            "start" => then.start.clear(),
            "picture_folder" => {
                then.picture_folders.clear();
                // only here: a disk that isn't plugged in now is no mistake in the file
                if let Some(gone) = lines.iter().find(|l| !self.picture_folders.contains(l) && !source::path(l, &Self::dir()).is_dir()) {
                    return Err(format!("there is no folder {gone}"));
                }
            }
            "picture" => then.pictures.clear(),
            "on" => then.on.clear(),
            "module" => then.look.own.clear(),
            "tile" => then.look.lists.control.own.clear(),
            "widget" => then.widgets.own.clear(),
            "widget_color" => then.widgets.dress.clear(),
            "part_color" => then.look.bars.parts.iter_mut().for_each(|p| p.colours.clear()),
            "sign" => then.look.own_signs.clear(),
            "dock_icon" => then.dock.own.clear(),
            "part_text" => then.look.bars.parts.iter_mut().for_each(|p| p.text = None),
            "part_icon" => then.look.bars.parts.iter_mut().for_each(|p| p.icon = None),
            "part_click" => then.look.bars.parts.iter_mut().for_each(|p| p.clicks.clear()),
            "workspace_tiling" => then.plans.clear(),
            _ => {}
        }
        lines.iter().try_for_each(|line| then.add_line(key, line, true))
    }

    /// Changes one setting in the file and leaves everything else in it alone.
    pub fn save(key: &str, value: &str) -> std::io::Result<()> {
        Self::rewrite(|text| Self::put(text, key, value))
    }

    fn put(text: &str, key: &str, value: &str) -> String {
        let new = with(text, key, value);
        let counts = |k: &str| k == key || SIDES.contains(&key) && part_of(k).is_some();
        // an included file that comes later has the last word, so it has to come after that
        let theirs = source::read(&new, &Self::dir()).lines.iter().rfind(|l| counts(&l.key)).is_some_and(|l| !l.own);
        if theirs { with(&(with_all(text, key, &[]) + &format!("{key} =\n")), key, value) } else { new }
    }

    /// Saves a value that was checked. The places in the bar are written down only once, as its three sides:
    /// with a `part_power = left` further down the button would go back to its old place again and again.
    pub fn store(&self, key: &str, value: &str) -> std::io::Result<()> {
        if !SIDES.contains(&key) && part_of(key).is_none() {
            return Self::save(key, value);
        }
        let mut then = self.clone();
        then.set(key, value, true).map_err(std::io::Error::other)?;
        // what is typed into one side moves there, it isn't shown twice
        if let Some(at) = SIDES.iter().position(|s| *s == key) {
            let here = then.look.modules[at].clone();
            then.look.modules.iter_mut().enumerate().filter(|(side, _)| *side != at).for_each(|(_, side)| side.retain(|m| *m == Module::Line || !here.contains(m)));
        }
        Self::rewrite(|text| {
            let text = MODULES.iter().fold(text.to_string(), |text, (name, _)| with_all(&text, &format!("part_{name}"), &[]));
            SIDES.iter().fold(text, |text, side| {
                let new = then.value(side);
                if Self::parse(&text).0.value(side) == new { text } else { Self::put(&text, side, &new) }
            })
        })
    }

    /// The same for all lines of a setting that can be there many times. A new part goes into the bar, one that is gone out of it.
    pub fn save_lines(&self, key: &str, lines: &[String]) -> std::io::Result<()> {
        let name = |line: &String| line.split_whitespace().next().unwrap_or("").to_string();
        let names: Vec<String> = lines.iter().map(name).collect();
        // what other files say stays there
        let mut lines = lines.to_vec();
        for (_, theirs, _) in self.lines.iter().filter(|(k, _, own)| *k == key && !own) {
            let at = lines.iter().position(|l| l == theirs)
                .ok_or_else(|| std::io::Error::other(format!("{theirs:?} is in a file that is included, please change it there")))?;
            lines.remove(at);
        }
        let lines = lines.as_slice();
        Self::rewrite(|text| {
            let mut text = with_all(text, key, lines);
            // what is said about one that is gone would only be a mistake from now on
            let about: &[&str] = match key {
                "tile" => &[],
                "widget" => &["widget_click", "widget_color"],
                "module" => &["module_click", "part_color", "part_icon", "part_text", "part_click"],
                _ => return text,
            };
            for about in about {
                let ours = |n: &str| match key { "widget" => crate::widgets::named(n), _ => MODULES.iter().any(|(m, _)| *m == n) };
                let all: Vec<String> = self.lines.iter().filter(|(k, v, own)| k == about && *own && !v.is_empty()).map(|(_, v, _)| v.clone()).collect();
                let left: Vec<String> = all.iter().filter(|line| names.contains(&name(line)) || ours(&name(line))).cloned().collect();
                if left.len() < all.len() {
                    text = with_all(&text, about, &left);
                }
            }
            if key == "widget" {
                return text;
            }
            if key == "tile" {
                let own = &self.look.lists.control.own;
                for (setting, old) in [("control_tiles", &self.look.lists.control.tiles), ("control_buttons", &self.look.lists.control.buttons)] {
                    let there = |w: &str| TILES.contains(&w) || names.iter().any(|n| n == w);
                    let new = names.iter().map(String::as_str).filter(|n| setting == "control_tiles" && !own.iter().any(|o| o.name == *n));
                    let words: Vec<&str> = old.split_whitespace().filter(|w| there(w)).chain(new).collect();
                    if words.join(" ") != *old {
                        text = with(&text, setting, &words.join(" "));
                    }
                }
                return text;
            }
            let mut new: Vec<&str> = names.iter().map(String::as_str).filter(|n| !self.look.own.iter().any(|o| o.name == *n)).collect();
            for side in SIDES {
                let old = self.value(side);
                let mut words: Vec<&str> = old.split_whitespace().filter(|w| MODULES.iter().any(|(m, _)| m == w) || names.iter().any(|n| n == w)).collect();
                if side == "bar_right" {
                    words.splice(0..0, new.drain(..));
                }
                if words.join(" ") != old {
                    text = with(&text, side, &words.join(" "));
                }
            }
            text
        })
    }

    /// Makes a theme of the colours there are now, and uses it.
    pub fn save_theme(&self, name: &str) -> Result<(), String> {
        let name = name.trim();
        if name.is_empty() || name.starts_with(['.', '#', '"']) || name.contains(['/', '\n', '\r']) {
            return Err(format!("a theme can't be called {name:?}"));
        }
        if theme::named(name).is_some() {
            return Err(format!("{name} is one of RuneWM's own, please take another name"));
        }
        let path = theme::folder().join(name);
        let text: String = COLOURS.iter().map(|key| format!("{key} = {}\n", self.value(key))).collect();
        let saved = std::fs::create_dir_all(theme::folder()).and_then(|()| std::fs::write(&path, text)).and_then(|()| {
            Self::rewrite(|text| {
                // they are in the theme now
                let text = COLOURS.iter().chain(&["theme_hue", "theme_strength", "theme_contrast", "theme_match"]).fold(text.to_string(), |text, key| with_all(&text, key, &[]));
                with(&text, "theme", name)
            })
        });
        saved.map_err(|err| format!("{}: {err}", path.display()))
    }

    pub fn rewrite(change: impl FnOnce(&str) -> String) -> std::io::Result<()> {
        let path = Self::path();
        let old = match std::fs::read_to_string(&path) {
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => template(),
            other => other?,
        };
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        source::save(&path, &change(&old))
    }
}

/// Whether a line sets `key`.
pub fn sets(line: &str, key: &str) -> bool {
    line.split_once('=').is_some_and(|(k, _)| k.trim() == key)
}

/// Whether a line would set `key` without the `#`.
fn mentions(line: &str, key: &str) -> bool {
    line.strip_prefix('#').is_some_and(|l| sets(l, key))
}

/// `text` with one setting changed: where it is set, else where it is mentioned in a comment, else at the end.
pub fn with(text: &str, key: &str, value: &str) -> String {
    let mut lines: Vec<&str> = text.lines().collect();
    let line = format!("{key} = {value}");
    let line = line.trim_end();
    // the last one counts
    let at = lines.iter().rposition(|l| sets(l, key)).or_else(|| lines.iter().position(|l| mentions(l, key)));
    match at {
        Some(i) => lines[i] = line,
        None => lines.push(line),
    }
    lines.join("\n") + "\n"
}

/// `text` as if `key` had never been changed: the line of the first file that says how it is at first comes back.
pub fn without(text: &str, key: &str, template: &str) -> String {
    let usual = template.lines().find(|l| mentions(l, key));
    let mut usual = usual.filter(|usual| !text.lines().any(|l| l == *usual));
    let mut new = text.lines().filter_map(|l| if sets(l, key) { usual.take() } else { Some(l) }).collect::<Vec<_>>().join("\n");
    new.push('\n');
    new
}

/// `text` with these lines for `key` and no others: where the first one was, else below where it is mentioned, else at the end.
pub fn with_all(text: &str, key: &str, values: &[String]) -> String {
    let mut lines: Vec<String> = text.lines().map(String::from).collect();
    let at = lines.iter().position(|l| sets(l, key)).or_else(|| lines.iter().rposition(|l| mentions(l, key)).map(|i| i + 1)).unwrap_or(lines.len());
    lines.retain(|l| !sets(l, key));
    let mut new: Vec<String> = values.iter().map(|v| format!("{key} = {v}")).collect();
    // none at all is something else than the usual ones
    if key == "start" && new.is_empty() {
        new.push("start =".into());
    }
    lines.splice(at..at, new);
    lines.join("\n") + "\n"
}

/// Every setting with its default, commented out.
pub fn template() -> String {
    let usual = Config::default();
    settings::template(|key| match key {
        "bind" => DEFAULT_BINDS.lines().map(String::from).collect(),
        "env" => usual.env.iter().map(|(k, v)| format!("{k}={v}")).collect(),
        "start" => usual.start.clone(),
        "picture" | "picture_folder" | "workspace_tiling" | "rule" | "tile" | "module" | "module_click" | "part_color" | "part_icon" | "part_text" | "part_click" | "sign" | "dock_icon" | "widget" | "widget_click" | "widget_color" | "on" => Vec::new(),
        _ => vec![usual.value(key)],
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(text: &str) -> Config {
        Config::parse(text).0
    }

    #[test]
    fn parses_and_survives_nonsense() {
        assert_eq!(Config::parse(""), (Config::default(), vec![]));
        let (c, wrong) = Config::parse("# hi\nterminal = foot -e x=1\nstart = a\nstart = b --c\ncursor_size = 9000\nwhat\nnope = 1\ngaps = -3\ntheme = blue\naccent = red\nbind = super+nokey = close\nbar_left = apps clok\n");
        assert_eq!(c.terminal, "foot -e x=1");
        assert_eq!(c.start, ["a", "b --c"]);
        assert_eq!((c.cursor_size, &c.look), (Config::default().cursor_size, &Look::default()));
        assert_eq!(c.values("start"), ["a", "b --c"]);
        assert_eq!(wrong.len(), 8, "{wrong:?}");
        assert!(wrong[0].starts_with("line 5: "), "{wrong:?}");
        assert!(read("start =").start.is_empty());
        let env = read("env = QT_IM_MODULE = x=y\nenv = A=\nenv = =").env;
        assert!(env.contains(&("QT_IM_MODULE".into(), "x=y".into())) && env.contains(&("A".into(), "".into())));
        // the usual ones depend on what is installed
        assert_eq!(env.len(), Config::default().env.iter().filter(|(k, _)| k != "QT_IM_MODULE").count() + 2);
    }

    #[test]
    fn colours_count_on_top_of_the_theme() {
        let t = read("accent = #010203\ntheme = nord").look.theme;
        assert_eq!((t.accent, t.text), (0x010203, theme::named("nord").unwrap().text));
    }

    /// The night changes what is seen, not what is in the file.
    #[test]
    fn nights() {
        let hour = |from: i32| { let m = (crate::stats::minute_of_day() + from * 60).rem_euclid(1440); format!("{:02}:{:02}", m / 60, m % 60) };
        let night = read(&format!("theme = paper\naccent = #010203\nwallpaper = ocean\nnight_theme = nord\nnight_wallpaper = stars\nnight_hours = {}-{}\n", hour(-1), hour(1)));
        assert_eq!((night.look.theme, night.look.wallpaper.as_str()), (theme::named("nord").unwrap(), "stars"));
        assert_eq!(["theme", "accent", "wallpaper", "text"].map(|k| night.value(k)), ["paper", "#010203", "ocean", "#2f2a24"].map(String::from));
        assert_eq!((night.checked("accent", "#040506").unwrap(), night.changed("theme", "rose").unwrap()), ("#040506".into(), "rose".into()));
        assert!(!night.is_late() && night.dawn() == Some(hour(1)));
        let day = read(&format!("theme = paper\nnight_theme = nord\nnight_hours = {}-{}\n", hour(1), hour(2)));
        assert!(day.look.theme == theme::named("paper").unwrap() && !day.is_late() && day.dawn().is_none());
        assert_eq!(Config::parse("night_theme = blue").1.len(), 1);
    }

    /// Without the # signs the file must mean exactly what the defaults are.
    #[test]
    fn the_first_file_is_the_defaults() {
        assert_eq!(Config::parse(&template()), (Config::default(), vec![]));
        let on: String = template().lines().map(|l| match l.strip_prefix('#') {
            Some(rest) if !rest.starts_with(' ') => format!("{rest}\n"),
            _ => format!("{l}\n"),
        }).collect();
        let (mut config, wrong) = Config::parse(&on);
        assert!(config.lines.len() > 80);
        config.lines.clear();
        assert_eq!((config, wrong), (Config::default(), vec![]));
    }

    /// Everything the settings window can turn a value to has to work, and come back as it was written.
    #[test]
    fn every_setting_works() {
        for s in settings::all() {
            let quote = |v: &str| if v.trim() == v { v.to_string() } else { format!("\"{v}\"") };
            let values: Vec<String> = match s.what {
                What::Switch => vec!["on".into(), "off".into()],
                What::Names(names) => names.iter().map(|n| n.to_string()).collect(),
                What::Ideas(ideas) => ideas.iter().map(|i| quote(i)).collect(),
                What::Number(from, to, step, _) => vec![from.to_string(), to.to_string(), (from + step).to_string()],
                What::Colour => vec!["#123456".into()],
                What::Theme => theme::THEMES.iter().map(|t| t.0.to_string()).collect(),
                What::Resolution => vec!["best".into(), "1280x720".into()],
                What::Refresh => vec!["best".into(), "60".into(), "59.94".into()],
                What::Text | What::Pick(_) => vec![Config::default().value(s.key)],
                What::Lines => continue,
            };
            for value in values {
                let (c, wrong) = Config::parse(&format!("{} = {value}", s.key));
                assert!(wrong.is_empty() && c.value(s.key) == value, "{} = {value}: {wrong:?} {:?}", s.key, c.value(s.key));
            }
            for bad in ["", "dance", "-900000"] {
                let free = matches!(s.what, What::Text | What::Ideas(_) | What::Pick(_) | What::Colour) && Config::default().checked(s.key, bad).is_ok();
                assert!(free || Config::default().checked(s.key, bad).is_err(), "{} = {bad:?}", s.key);
            }
        }
    }

    #[test]
    fn steps_and_letters() {
        let c = read("gaps = 38\nmouse_speed = 0.5");
        assert_eq!(c.changed("gaps", "+8").as_deref(), Ok("40"));
        assert_eq!(c.changed("gaps", "-90").as_deref(), Ok("0"));
        assert_eq!(c.changed("mouse_speed", "-0.25").as_deref(), Ok("-0.25"));
        assert_eq!(c.changed("snow", "toggle").as_deref(), Ok("off"));
        assert!(c.changed("gaps", "toggle").is_err() && c.changed("bind", "super+x = close").is_err() && c.changed("nope", "1").is_err());
        assert_eq!(c.checked("signature", "a\nstart = evil").as_deref(), Ok("a start = evil"));
        for (key, bad) in [("frame_text", "╔═╗"), ("frame_text", "雪═╗║╝═╚║"), ("button_text", "a b"), ("button_text", "a b much_too_long"), ("wallpaper_letters", "雪風"), ("snow_letters", "")] {
            assert!(c.checked(key, bad).is_err(), "{key} = {bad}");
        }
        // the darkest letter is a space
        assert_eq!(read("wallpaper_letters = \" .#\"").look.wallpaper_letters, " .#");
        assert_eq!(read("letters = 雪 風").look.magic(), ['雪', '風']);
        assert!(read("").look.magic().len() > 10);
    }

    #[test]
    fn a_part_has_one_place() {
        let places = |text: &str| Config::parse(text).0.look.modules.map(|side| side.iter().filter(|m| **m == Module::Power).count());
        assert_eq!(places("bar_left = power apps"), [1, 0, 1], "the file shows what it says");
        assert_eq!(places("bar_left = power apps\npart_power = left"), [1, 0, 0]);
        assert_eq!(places("bar_left = power apps\npart_power = middle"), [0, 1, 0]);
        assert_eq!(places("bar_left = power apps\npart_power = off"), [0, 0, 0]);
    }

    #[test]
    fn parts_of_your_own() {
        let (c, wrong) = Config::parse("bar_right = disk clock\nmodule_click = disk dolphin /\nmodule = disk 60 df -h / | tail -1");
        assert!(wrong.is_empty(), "{wrong:?}");
        assert_eq!(c.look.own, [OwnPart { name: "disk".into(), every: 60, command: "df -h / | tail -1".into(), click: "dolphin /".into() }]);
        assert_eq!((c.look.modules[2].as_slice(), c.value("bar_right")), (&[Module::Own(0), Module::Clock][..], "disk clock".into()));
        assert_eq!(c.values("module"), ["disk 60 df -h / | tail -1"]);
        for bad in ["module = disk", "module = disk 0 ls", "module = x five ls", "module_click = disk ls", "bar_left = nope", "rule = app:x", "env = x"] {
            assert_eq!(Config::parse(bad).1.len(), 1, "{bad}");
        }
        assert!(c.check_lines("module", &["a 1 ls".into(), "b x ls".into()]).is_err() && c.check_lines("rule", &["app:x float".into()]).is_ok());
    }

    #[test]
    fn words_that_stand_for_others() {
        let (c, wrong) = Config::parse("accent = $pink\n$pink = #$raw\n$raw = ff9ec4\n$mod = super\nbind = $mod+g = run echo $HOME $raw\nstart = $mod $1\ngaps = $none");
        assert_eq!((c.look.theme.accent, c.start.as_slice()), (0xff9ec4, &["super $1".to_string()][..]));
        assert_eq!((c.values("bind"), wrong.len()), (vec!["$mod+g = run echo $HOME $raw".to_string()], 1), "{wrong:?}");
        assert_eq!(read("accent = #010203\naccent =").look.theme.accent, theme::THEMES[0].1.accent);
        assert_eq!((c.values("start"), read("").values("start")), (vec!["$mod $1".to_string()], Config::default().start));
    }

    #[test]
    fn saving_changes_one_line() {
        assert_eq!(with("a = 1\n# note\ngaps = 3 \nb = 2\n", "gaps", "9"), "a = 1\n# note\ngaps = 9\nb = 2\n");
        assert_eq!(with("# gaps are nice\n#gaps = 8\n", "gaps", "9"), "# gaps are nice\ngaps = 9\n");
        assert_eq!(with("gaps = 1\ngaps = 2", "gaps", "9"), "gaps = 1\ngaps = 9\n");
        assert_eq!(with("", "gaps", "9"), "gaps = 9\n");
        assert_eq!(read(&with(&template(), "theme", "rose")).look.theme_name, "rose");
        let all = |values: &[&str]| values.iter().map(|v| v.to_string()).collect::<Vec<_>>();
        assert_eq!(with_all("x = 1\nrule = a\n# note\nrule = b\n", "rule", &all(&["c", "d"])), "x = 1\nrule = c\nrule = d\n# note\n");
        assert_eq!(with_all("#bind = a\n#bind = b\ny = 1\n", "bind", &all(&["c"])), "#bind = a\n#bind = b\nbind = c\ny = 1\n");
        assert_eq!(with_all("start = a\n", "start", &[]), "start =\n");
        assert!(read(&with_all(&template(), "start", &[])).start.is_empty());
        assert_eq!(read(&with_all(&template(), "rule", &all(&["app:x float", "app:y tile"]))).rules.len(), 2);
    }
}
