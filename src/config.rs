//! `~/.config/runewm/config`: `key = value` lines, `#` starts a comment. Anything missing keeps its default.
//! The file is read again whenever it changes.

use std::{
    io::Read,
    os::fd::{AsRawFd, FromRawFd, OwnedFd},
    path::PathBuf,
    time::Duration,
};

use smithay::reexports::calloop::{
    Interest, LoopHandle, Mode, PostAction,
    generic::Generic,
    timer::{TimeoutAction, Timer},
};

use crate::{
    display::{Night, Screen},
    snap::{EDGES, Snap, Zone},
    keys::{Binds, DEFAULT_BINDS},
    state::Rune,
    theme::{self, Theme},
};

/// Choices that have a name in the config file.
macro_rules! named {
    ($(#[$doc:meta])* $name:ident { $($(#[$note:meta])* $var:ident = $text:literal),* $(,)? }) => {
        $(#[$doc])*
        #[derive(Clone, Copy, PartialEq, Eq, Debug)]
        pub enum $name { $($(#[$note])* $var),* }
        impl $name {
            pub const NAMES: &[&str] = &[$($text),*];
            fn named(text: &str) -> Option<Self> {
                match text { $($text => Some(Self::$var),)* _ => None }
            }
            fn name(self) -> &'static str {
                match self { $(Self::$var => $text),* }
            }
        }
    };
}

named!(/// The lines around windows. Retro is brackets and double lines.
    Frame { Round = "round", Square = "square", Double = "double", Retro = "retro" });
named!(Title { Left = "left", Center = "center", Off = "off" });
named!(Buttons { Icons = "icons", Dots = "dots", Off = "off" });
named!(Side { Right = "right", Left = "left" });
named!(Bar { Top = "top", Bottom = "bottom", Off = "off" });
named!(BarStyle { Pills = "pills", Solid = "solid", Slim = "slim" });
named!(/// How windows come and go.
    Effect { Runes = "runes", Pop = "pop", Slide = "slide", Fade = "fade", Off = "off" });
named!(/// How workspaces change.
    Switch { Slide = "slide", Runes = "runes", Fade = "fade", Off = "off" });
named!(/// The parts the bar can show.
    Module {
        Apps = "apps", Workspaces = "workspaces", Title = "title", Clock = "clock", Cpu = "cpu", Ram = "ram",
        Volume = "volume", Settings = "settings", Power = "power",
        /// only there while something is shared
        Sharing = "sharing",
    });

#[derive(Clone, Debug, PartialEq)]
pub struct Look {
    /// another number each time something here changes, so pictures know they are old
    pub stamp: u64,
    pub theme_name: String,
    pub theme: Theme,
    pub font: String,
    pub frame: Frame,
    /// pixels
    pub gaps: i32,
    pub border: i32,
    pub title: Title,
    pub buttons: Buttons,
    pub buttons_side: Side,
    pub bar: Bar,
    pub bar_style: BarStyle,
    /// left, centre, right
    pub modules: [Vec<Module>; 3],
    pub clock: String,
    /// a name, or a picture file
    pub wallpaper: String,
    pub signature: String,
    pub snow: bool,
    pub animations: bool,
    pub speed: f32,
    pub open: Effect,
    pub close: Effect,
    pub switch: Switch,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Config {
    pub terminal: String,
    pub files: String,
    pub browser: String,
    pub lock: String,
    pub keyboard: String,
    pub cursor: String,
    pub cursor_size: u32,
    /// set for every program that is started
    pub env: Vec<(String, String)>,
    /// commands run once at login
    pub start: Vec<String>,
    pub binds: Binds,
    pub screen: Screen,
    pub snap: Snap,
    pub look: Look,
}

impl Look {
    /// Whether things that go do so step by step.
    pub fn leaves(&self) -> bool {
        self.animations && self.close != Effect::Off
    }
}

impl Default for Look {
    fn default() -> Self {
        use Module as M;
        Self {
            stamp: 0,
            theme_name: "yuki".into(),
            theme: theme::THEMES[0].1,
            font: String::new(),
            frame: Frame::Round,
            gaps: 8,
            border: 2,
            title: Title::Left,
            buttons: Buttons::Icons,
            buttons_side: Side::Right,
            bar: Bar::Top,
            bar_style: BarStyle::Pills,
            modules: [vec![M::Apps, M::Workspaces, M::Title], vec![M::Clock], vec![M::Cpu, M::Ram, M::Volume, M::Settings, M::Power]],
            clock: "%a %d %b  %H:%M".into(),
            wallpaper: "mountains".into(),
            signature: "雪風".into(),
            snow: true,
            animations: true,
            speed: 1.0,
            open: Effect::Runes,
            close: Effect::Runes,
            switch: Switch::Slide,
        }
    }
}

impl Default for Config {
    fn default() -> Self {
        Self {
            terminal: "kitty".into(),
            files: "dolphin".into(),
            browser: "chromium".into(),
            lock: "hyprlock".into(),
            keyboard: "us".into(),
            cursor: "Chibi-Chisa-BLZ-x-VSThemesORG".into(),
            cursor_size: 48,
            // what fcitx needs for apps that don't speak Wayland's own input method protocol
            env: [("XMODIFIERS", "@im=fcitx"), ("QT_IM_MODULE", "fcitx"), ("SDL_IM_MODULE", "fcitx"), ("GLFW_IM_MODULE", "ibus"), ("QT_QPA_PLATFORMTHEME", "qt6ct")]
                .map(|(k, v)| (k.into(), v.into())).into(),
            // the second one asks for the password when a program needs to be root
            start: vec!["fcitx5 -d".into(), "/usr/lib/polkit-kde-authentication-agent-1".into()],
            binds: Binds::default(),
            screen: Screen::default(),
            snap: Snap::default(),
            look: Look::default(),
        }
    }
}

/// What the settings menu offers: the key, what it is called there, and the values to go through.
pub const SETTINGS: &[(&str, &str, &[&str])] = &[
    ("theme", "Theme", &["yuki", "mocha", "nord", "tokyo", "gruvbox", "rose", "sakura", "matrix", "amber", "paper"]),
    ("wallpaper", "Wallpaper", &["mountains", "stars", "runes", "plain"]),
    ("snow", "Falling snow", ON),
    ("frame", "Window frame", Frame::NAMES),
    ("border", "Frame width", &["1", "2", "3", "4"]),
    ("gaps", "Gaps", &["0", "4", "8", "12", "16", "24", "32"]),
    ("title", "Window title", Title::NAMES),
    ("buttons", "Window buttons", Buttons::NAMES),
    ("buttons_side", "Buttons side", Side::NAMES),
    ("bar", "Bar", Bar::NAMES),
    ("bar_style", "Bar style", BarStyle::NAMES),
    ("animations", "Animations", ON),
    ("speed", "Animation speed", &["0.5", "0.75", "1", "1.5", "2"]),
    ("open", "Windows open", Effect::NAMES),
    ("close", "Windows close", Effect::NAMES),
    ("switch", "Workspaces change", Switch::NAMES),
];
const ON: &[&str] = &["on", "off"];

fn on(value: &str) -> Option<bool> {
    match value { "on" | "true" | "yes" => Some(true), "off" | "false" | "no" => Some(false), _ => None }
}

/// `snap_left` and its like
fn zone_of(key: &str) -> Option<usize> {
    let edge = key.strip_prefix("snap_")?;
    EDGES.iter().position(|e| *e == edge)
}

fn number(value: &str, from: i32, to: i32) -> Option<i32> {
    value.parse().ok().filter(|n| (from..=to).contains(n))
}

impl Config {
    pub fn path() -> PathBuf {
        let dir = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).unwrap_or_else(|| {
            PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".config")
        });
        dir.join("runewm/config")
    }

    /// The settings at the start, and what is wrong with them. Without a file, it makes one with everything in it.
    pub fn first() -> (Self, Vec<String>) {
        let path = Self::path();
        if let Some(config) = Self::again() {
            return config;
        }
        let made = path.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|_| std::fs::write(&path, template()));
        if let Err(err) = made {
            tracing::warn!("{}: {err}", path.display());
        }
        Self::parse("")
    }

    /// The settings as they are now. Nothing if there is no file: some editors take it away for a moment.
    pub fn again() -> Option<(Self, Vec<String>)> {
        match std::fs::read(Self::path()) {
            Ok(text) => Some(Self::parse(&String::from_utf8_lossy(&text))),
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => None,
            Err(err) => Some((Self::default(), vec![format!("{}: {err}", Self::path().display())])),
        }
    }

    /// Reads the file again a moment after anyone has written it.
    pub fn watch(handle: &LoopHandle<'static, Rune>) -> std::io::Result<()> {
        // SAFETY: plain calls; the descriptor is ours alone from here on
        let watch = unsafe {
            let fd = libc::inotify_init1(libc::IN_NONBLOCK | libc::IN_CLOEXEC);
            if fd < 0 {
                return Err(std::io::Error::last_os_error());
            }
            std::fs::File::from(OwnedFd::from_raw_fd(fd))
        };
        // the folders, because many editors put a new file in place of the old; and the real one behind a link
        let path = Self::path();
        let real = std::fs::canonicalize(&path).unwrap_or_else(|_| path.clone());
        for dir in [path.parent(), real.parent()].into_iter().flatten() {
            let Ok(dir) = std::ffi::CString::new(dir.as_os_str().as_encoded_bytes()) else { continue };
            // SAFETY: the string outlives the call
            if unsafe { libc::inotify_add_watch(watch.as_raw_fd(), dir.as_ptr(), libc::IN_CLOSE_WRITE | libc::IN_MOVED_TO) } < 0 {
                return Err(std::io::Error::last_os_error());
            }
        }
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
        Ok(())
    }

    fn parse(text: &str) -> (Self, Vec<String>) {
        let mut config = Self::default();
        let mut wrong = Vec::new();
        let mut start = Vec::new();
        let mut has_start = false;
        // colours count on top of the theme, wherever they stand in the file
        let mut colours = Vec::new();
        for (i, line) in text.lines().map(str::trim).enumerate().filter(|(_, l)| !l.is_empty() && !l.starts_with('#')) {
            let mut bad = |why: String| wrong.push(format!("line {}: {why}", i + 1));
            let Some((key, value)) = line.split_once('=').map(|(k, v)| (k.trim(), v.trim())) else {
                bad(format!("no '=' in {line:?}"));
                continue;
            };
            match key {
                // `env = NAME=value`, on top of the usual ones
                "env" => match value.split_once('=') {
                    Some((name, value)) if !name.trim().is_empty() => {
                        config.env.retain(|(k, _)| k != name.trim());
                        config.env.push((name.trim().into(), value.trim().into()));
                    }
                    _ => bad(format!("env needs NAME=value, got {value:?}")),
                },
                // an empty `start =` means nothing starts
                "start" => {
                    has_start = true;
                    if !value.is_empty() {
                        start.push(value.into());
                    }
                }
                "bind" => if let Err(why) = config.binds.add(value) { bad(why) },
                "background" | "surface" | "raised" | "line" | "text" | "dim" | "accent" | "accent2" | "alert" => {
                    match theme::parse(value) {
                        Some(c) => colours.push((key.to_string(), c)),
                        None => bad(format!("{key} needs a colour such as #9fd8ff, got {value:?}")),
                    }
                }
                _ => if let Err(why) = config.set(key, value) { bad(why) },
            }
        }
        if has_start {
            config.start = start;
        }
        let t = &mut config.look.theme;
        for (key, c) in colours {
            *match key.as_str() {
                "background" => &mut t.background,
                "surface" => &mut t.surface,
                "raised" => &mut t.raised,
                "line" => &mut t.line,
                "text" => &mut t.text,
                "dim" => &mut t.dim,
                "accent" => &mut t.accent,
                "accent2" => &mut t.accent2,
                _ => &mut t.alert,
            } = c;
        }
        (config, wrong)
    }

    fn set(&mut self, key: &str, value: &str) -> Result<(), String> {
        let look = &mut self.look;
        let one_of = |names: &[&str]| format!("{key} is one of {}, not {value:?}", names.join(", "));
        macro_rules! pick {
            ($to:expr, $kind:ident) => { $to = $kind::named(value).ok_or_else(|| one_of($kind::NAMES))? };
        }
        let modules = || value.split_whitespace().map(|m| Module::named(m).ok_or_else(|| {
            format!("the bar can show {}, not {m:?}", Module::NAMES.join(", "))
        })).collect::<Result<Vec<_>, _>>();
        let numbers = |from: i32, to: i32| number(value, from, to).ok_or(format!("{key} must be {from} to {to}, got {value:?}"));
        let real = |from: f32, to: f32| value.parse::<f32>().ok().filter(|n| (from..=to).contains(n))
            .ok_or(format!("{key} must be {from} to {to}, got {value:?}"));
        match key {
            "terminal" => self.terminal = value.into(),
            "files" => self.files = value.into(),
            "browser" => self.browser = value.into(),
            "lock" => self.lock = value.into(),
            "keyboard" => self.keyboard = value.into(),
            "cursor" => self.cursor = value.into(),
            "cursor_size" => self.cursor_size = numbers(8, 256)? as u32,
            "theme" => {
                look.theme = theme::named(value).ok_or_else(|| one_of(&theme::THEMES.iter().map(|t| t.0).collect::<Vec<_>>()))?;
                look.theme_name = value.into();
            }
            "font" => look.font = value.into(),
            "frame" => pick!(look.frame, Frame),
            "gaps" => look.gaps = numbers(0, 40)?,
            "border" => look.border = numbers(1, 4)?,
            "title" => pick!(look.title, Title),
            "buttons" => pick!(look.buttons, Buttons),
            "buttons_side" => pick!(look.buttons_side, Side),
            "bar" => pick!(look.bar, Bar),
            "bar_style" => pick!(look.bar_style, BarStyle),
            "bar_left" => look.modules[0] = modules()?,
            "bar_center" => look.modules[1] = modules()?,
            "bar_right" => look.modules[2] = modules()?,
            "clock" => look.clock = value.into(),
            "wallpaper" => look.wallpaper = value.into(),
            "signature" => look.signature = value.into(),
            "snow" => look.snow = on(value).ok_or_else(|| one_of(ON))?,
            "animations" => look.animations = on(value).ok_or_else(|| one_of(ON))?,
            "speed" => look.speed = real(0.1, 10.0)?,
            "open" => pick!(look.open, Effect),
            "close" => pick!(look.close, Effect),
            "switch" => pick!(look.switch, Switch),
            "resolution" => self.screen.resolution = match value {
                "best" => None,
                _ => Some(value.split_once('x').and_then(|(w, h)| Some((number(w, 1, 20_000)?, number(h, 1, 20_000)?)))
                    .ok_or(format!("resolution is best, or a size such as 1920x1080, not {value:?}"))?),
            },
            "refresh" => self.screen.refresh = if value == "best" { None } else { Some(real(1.0, 1000.0)?) },
            "scale" => self.screen.scale = real(0.5, 4.0)?,
            "rotate" => self.screen.rotate = number(value, 0, 270).filter(|n| n % 90 == 0).ok_or("rotate is 0, 90, 180 or 270")?,
            "brightness" => self.screen.brightness = numbers(10, 100)?,
            "night" => self.screen.night = Night::parse(value).ok_or(format!("night is on, off, or a time such as 20:00-07:00, not {value:?}"))?,
            "warmth" => self.screen.warmth = numbers(1000, 6500)?,
            "screen_off" => self.screen.screen_off = real(0.0, 1440.0)?,
            "lock_after" => self.screen.lock_after = real(0.0, 1440.0)?,
            "snap" => self.snap.on = on(value).ok_or_else(|| one_of(ON))?,
            "snap_distance" => self.snap.reach = numbers(0, 200)?,
            _ if let Some(i) = zone_of(key) => self.snap.zones[i] = Zone::parse(value).ok_or(format!(
                "{key} is maximize, off, or left, top, width and height in percent such as 0 0 50 100, not {value:?}"
            ))?,
            _ => return Err(format!("unknown key {key:?}")),
        }
        Ok(())
    }

    /// How big the cursor is on the monitor.
    pub fn cursor_pixels(&self) -> u32 {
        (self.cursor_size as f32 * self.screen.scale).round() as u32
    }

    /// A setting as it would stand in the file.
    pub fn value(&self, key: &str) -> String {
        let look = &self.look;
        let yes = |on: bool| if on { "on" } else { "off" }.to_string();
        let modules = |i: usize| look.modules[i].iter().map(|m| m.name()).collect::<Vec<_>>().join(" ");
        match key {
            "terminal" => self.terminal.clone(),
            "files" => self.files.clone(),
            "browser" => self.browser.clone(),
            "lock" => self.lock.clone(),
            "keyboard" => self.keyboard.clone(),
            "cursor" => self.cursor.clone(),
            "cursor_size" => self.cursor_size.to_string(),
            "theme" => look.theme_name.clone(),
            "font" => look.font.clone(),
            "frame" => look.frame.name().into(),
            "gaps" => look.gaps.to_string(),
            "border" => look.border.to_string(),
            "title" => look.title.name().into(),
            "buttons" => look.buttons.name().into(),
            "buttons_side" => look.buttons_side.name().into(),
            "bar" => look.bar.name().into(),
            "bar_style" => look.bar_style.name().into(),
            "bar_left" => modules(0),
            "bar_center" => modules(1),
            "bar_right" => modules(2),
            "clock" => look.clock.clone(),
            "wallpaper" => look.wallpaper.clone(),
            "signature" => look.signature.clone(),
            "snow" => yes(look.snow),
            "animations" => yes(look.animations),
            "speed" => look.speed.to_string(),
            "open" => look.open.name().into(),
            "close" => look.close.name().into(),
            "switch" => look.switch.name().into(),
            "resolution" => self.screen.resolution.map_or("best".into(), |(w, h)| format!("{w}x{h}")),
            "refresh" => self.screen.refresh.map_or("best".into(), |hz| hz.to_string()),
            "scale" => self.screen.scale.to_string(),
            "rotate" => self.screen.rotate.to_string(),
            "brightness" => self.screen.brightness.to_string(),
            "night" => self.screen.night.text(),
            "warmth" => self.screen.warmth.to_string(),
            "screen_off" => self.screen.screen_off.to_string(),
            "lock_after" => self.screen.lock_after.to_string(),
            "snap" => yes(self.snap.on),
            "snap_distance" => self.snap.reach.to_string(),
            _ if let Some(i) = zone_of(key) => self.snap.zones[i].text(),
            _ => String::new(),
        }
    }

    /// What a setting would become with `+2`, `-2`, `toggle` or a new value, if it can be that.
    pub fn changed(&self, key: &str, value: &str) -> Result<String, String> {
        if ["bind", "env", "start"].contains(&key) {
            return Err(format!("{key} can be there many times, so it is changed in the file"));
        }
        let old = self.value(key);
        let new = match (value, on(&old)) {
            ("toggle", Some(was)) => if was { "off" } else { "on" }.into(),
            _ if value.starts_with(['+', '-']) && let (Ok(old), Ok(by)) = (old.parse::<f32>(), value.parse::<f32>()) => {
                (((old + by) * 1000.0).round() / 1000.0).to_string()
            }
            _ => value.to_string(),
        };
        // read it as if it stood in the file
        match Self::parse(&format!("{key} = {new}")).1.pop() {
            Some(why) => Err(why.trim_start_matches("line 1: ").into()),
            None => Ok(new),
        }
    }

    /// Changes one setting in the file and leaves everything else in it alone.
    pub fn save(key: &str, value: &str) -> std::io::Result<()> {
        // through a link, for people who keep their settings somewhere else
        let path = Self::path();
        let path = std::fs::canonicalize(&path).unwrap_or(path);
        let old = match std::fs::read_to_string(&path) {
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => template(),
            other => other?,
        };
        // never half a file, whatever happens meanwhile
        let new = path.with_extension("new");
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::write(&new, with(&old, key, value))?;
        std::fs::rename(new, path)
    }
}

/// `text` with one setting changed: where it is set, else where it is mentioned in a comment, else at the end.
fn with(text: &str, key: &str, value: &str) -> String {
    let set = |line: &str| line.split_once('=').is_some_and(|(k, _)| k.trim() == key);
    let mut lines: Vec<&str> = text.lines().collect();
    let line = format!("{key} = {value}");
    // the last one counts
    let at = lines.iter().rposition(|l| set(l)).or_else(|| lines.iter().position(|l| l.strip_prefix('#').is_some_and(set)));
    match at {
        Some(i) => lines[i] = &line,
        None => lines.push(&line),
    }
    lines.join("\n") + "\n"
}

/// Every setting with its default, commented out.
fn template() -> String {
    let c = Config::default();
    let mut out = String::from("# RuneWM. Take the # away in front of a line to change it. Saving is enough, it shows right away.\n");
    let mut part = |title: &str, lines: &[(&str, &str)]| {
        out += &format!("\n# ---- {title}\n");
        for (key, note) in lines {
            if !note.is_empty() {
                out += &format!("# {note}\n");
            }
            out += &format!("#{key} = {}\n", c.value(key));
        }
    };
    let names = |names: &[&str]| names.join(", ");
    let themes = names(&theme::THEMES.iter().map(|t| t.0).collect::<Vec<_>>());
    part("Programs", &[("terminal", ""), ("files", ""), ("browser", ""), ("lock", "")]);
    part("Look", &[
        ("theme", &themes),
        ("font", "a monospace font; empty is JetBrains Mono"),
        ("wallpaper", "mountains, stars, runes, plain, or a picture file: it is turned into letters (needs ImageMagick)"),
        ("signature", "the name in the corner of the wallpaper"),
        ("snow", ""),
        ("frame", &names(Frame::NAMES)),
        ("border", "1 to 4"),
        ("gaps", "0 to 40"),
        ("title", &names(Title::NAMES)),
        ("buttons", &names(Buttons::NAMES)),
        ("buttons_side", &names(Side::NAMES)),
        ("cursor", ""),
        ("cursor_size", ""),
    ]);
    out += "# your own colours, on top of the theme\n";
    let t = c.look.theme;
    for (key, colour) in [("background", t.background), ("surface", t.surface), ("raised", t.raised), ("line", t.line), ("text", t.text), ("dim", t.dim), ("accent", t.accent), ("accent2", t.accent2), ("alert", t.alert)] {
        out += &format!("#{key} = #{colour:06x}\n");
    }
    let mut part = |title: &str, lines: &[(&str, &str)]| {
        out += &format!("\n# ---- {title}\n");
        for (key, note) in lines {
            if !note.is_empty() {
                out += &format!("# {note}\n");
            }
            out += &format!("#{key} = {}\n", c.value(key));
        }
    };
    part("Bar", &[
        ("bar", &names(Bar::NAMES)),
        ("bar_style", &names(BarStyle::NAMES)),
        ("bar_left", &names(Module::NAMES)),
        ("bar_center", ""),
        ("bar_right", ""),
        ("clock", "the same letters as `date` uses"),
    ]);
    part("Motion", &[
        ("animations", ""),
        ("speed", "2 is twice as fast"),
        ("open", &names(Effect::NAMES)),
        ("close", &names(Effect::NAMES)),
        ("switch", &names(Switch::NAMES)),
    ]);
    part("Screen", &[
        ("resolution", "best, or a size such as 1920x1080"),
        ("refresh", "best, or a number of hertz"),
        ("scale", "2 makes everything twice as big"),
        ("rotate", "0, 90, 180, 270"),
        ("brightness", "10 to 100"),
        ("night", "warm light: on, off, or a time such as 20:00-07:00"),
        ("warmth", "1000 to 6500, less is warmer"),
        ("screen_off", "minutes without a key or the mouse until the screen goes off; 0 is never"),
        ("lock_after", "the same for the lock"),
    ]);
    part("Dragging windows", &[
        ("snap", "windows stick to edges, and take a part of the screen when they are thrown at one"),
        ("snap_distance", "from how many pixels; 0 is not at all"),
        ("snap_left", "left, top, width and height in percent; or maximize, or off"),
        ("snap_right", ""), ("snap_top", ""), ("snap_bottom", ""),
        ("snap_topleft", ""), ("snap_topright", ""), ("snap_bottomleft", ""), ("snap_bottomright", ""),
    ]);
    part("Keyboard", &[("keyboard", "")]);
    out += "# bind = keys = what to do. `run` starts any command, nothing after the = takes a shortcut away.\n# bind = super+g = run steam\n";
    for line in DEFAULT_BINDS.lines() {
        out += &format!("#bind = {line}\n");
    }
    out += "\n# ---- When it starts\n# as many as you like\n#start = fcitx5 -d\n#start = /usr/lib/polkit-kde-authentication-agent-1\n#env = NAME=value\n";
    out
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
        assert_eq!((c.cursor_size, &c.look), (48, &Look::default()));
        assert_eq!(wrong.len(), 8, "{wrong:?}");
        assert!(wrong[0].starts_with("line 5: "), "{wrong:?}");
        assert!(read("start =").start.is_empty());
        let env = read("env = QT_IM_MODULE = x=y\nenv = A=\nenv = =").env;
        assert!(env.contains(&("QT_IM_MODULE".into(), "x=y".into())) && env.contains(&("A".into(), "".into())));
        assert_eq!(env.len(), Config::default().env.len() + 1);
    }

    #[test]
    fn colours_count_on_top_of_the_theme() {
        let t = read("accent = #010203\ntheme = nord").look.theme;
        assert_eq!((t.accent, t.text), (0x010203, theme::named("nord").unwrap().text));
    }

    /// Without the # signs the file must mean exactly what the defaults are.
    #[test]
    fn the_first_file_is_the_defaults() {
        assert_eq!(Config::parse(&template()), (Config::default(), vec![]));
        let on: String = template().lines().map(|l| match l.strip_prefix('#') {
            Some(rest) if !rest.starts_with(' ') && !rest.starts_with("env") => format!("{rest}\n"),
            _ => format!("{l}\n"),
        }).collect();
        assert_eq!(Config::parse(&on), (Config::default(), vec![]));
    }

    #[test]
    fn the_menu_offers_only_what_works() {
        for (key, _, values) in SETTINGS {
            for value in *values {
                let (c, wrong) = Config::parse(&format!("{key} = {value}"));
                assert!(wrong.is_empty() && c.value(key) == *value, "{key} = {value}: {wrong:?}");
            }
            assert!(values.contains(&Config::default().value(key).as_str()), "{key}: the default isn't on offer");
        }
    }

    #[test]
    fn saving_changes_one_line() {
        assert_eq!(with("a = 1\n# note\ngaps = 3 \nb = 2\n", "gaps", "9"), "a = 1\n# note\ngaps = 9\nb = 2\n");
        assert_eq!(with("# gaps are nice\n#gaps = 8\n", "gaps", "9"), "# gaps are nice\ngaps = 9\n");
        assert_eq!(with("gaps = 1\ngaps = 2", "gaps", "9"), "gaps = 1\ngaps = 9\n");
        assert_eq!(with("", "gaps", "9"), "gaps = 9\n");
        assert_eq!(read(&with(&template(), "theme", "rose")).look.theme_name, "rose");
    }
}
