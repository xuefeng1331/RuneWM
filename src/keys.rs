//! Which keys do what.

use smithay::input::keyboard::{Keysym, ModifiersState, keysyms, xkb};

use crate::{
    input::{Action, Area},
    config::Field,
    layout::{Dir, Tiling},
    lens::Zoom,
    shell::WORKSPACES,
    snap::EDGES,
};

/// In the words of the config file.
pub const DEFAULT_BINDS: &str = "\
super+enter = terminal
super+e = files
super+w = browser
super+space = apps
super+a = control
alt+tab = windows
super+comma = settings
ctrl+alt+delete = power
super+l = lock
super+q = close
super+shift+q = kill
super+alt+escape = kill
super+f = fullscreen
super+shift+f = maximize
super+alt+space = float
super+j = flip
super+g = tiling next
super+shift+g = tiling previous
super+shift+enter = promote
super+t = top
super+grave = pocket terminal
super+c = center
super+ctrl+alt+left = snap left
super+ctrl+alt+right = snap right
super+ctrl+alt+up = snap top
super+ctrl+alt+down = snap bottom
super+m = minimize
super+shift+m = restore
super+d = desktop
super+o = overview
super+b = bar
super+equal = zoom in
super+minus = zoom out
super+backspace = zoom off
super+shift+c = pick color
super+v = clipboard
super+left = focus left
super+right = focus right
super+up = focus up
super+down = focus down
super+h = focus left
super+k = focus up
super+n = focus down
super+shift+left = push left
super+shift+right = push right
super+shift+up = push up
super+shift+down = push down
super+1 = workspace 1
super+2 = workspace 2
super+3 = workspace 3
super+4 = workspace 4
super+5 = workspace 5
super+6 = workspace 6
super+7 = workspace 7
super+8 = workspace 8
super+9 = workspace 9
super+0 = workspace 10
super+tab = workspace back
super+u = workspace urgent
super+ctrl+1 = dock 1
super+ctrl+2 = dock 2
super+ctrl+3 = dock 3
super+ctrl+4 = dock 4
super+ctrl+5 = dock 5
super+ctrl+6 = dock 6
super+ctrl+7 = dock 7
super+ctrl+8 = dock 8
super+ctrl+9 = dock 9
super+shift+1 = take 1
super+shift+2 = take 2
super+shift+3 = take 3
super+shift+4 = take 4
super+shift+5 = take 5
super+shift+6 = take 6
super+shift+7 = take 7
super+shift+8 = take 8
super+shift+9 = take 9
super+shift+0 = take 10
super+shift+pageup = take previous
super+shift+pagedown = take next
super+alt+1 = send 1
super+alt+2 = send 2
super+alt+3 = send 3
super+alt+4 = send 4
super+alt+5 = send 5
super+alt+6 = send 6
super+alt+7 = send 7
super+alt+8 = send 8
super+alt+9 = send 9
super+alt+0 = send 10
print = screenshot
shift+print = screenshot screen
ctrl+print = screenshot window
super+shift+s = screenshot
volumeup = volume +5
volumedown = volume -5
brightnessup = set brightness +5
brightnessdown = set brightness -5
mute = mute
micmute = mic
play = player play-pause
pause = player play-pause
next = player next
previous = player previous
stop = player stop
super+ctrl+shift+b = graphics
ctrl+alt+backspace = quit
super+click = drag
super+rightclick = stretch
super+scrollup = workspace previous
super+scrolldown = workspace next
super+ctrl+scrollup = zoom in
super+ctrl+scrolldown = zoom out";

/// What a shortcut can do, and how people say that.
const WORDS: &[(&str, &str)] = &[
    ("terminal", "Open the terminal"),
    ("files", "Open the file manager"),
    ("browser", "Open the browser"),
    ("apps", "Show all apps"),
    ("windows", "Switch between windows"),
    ("clipboard", "What you copied before"),
    ("settings", "Open the settings"),
    ("settings wallpaper", "Choose a wallpaper"),
    ("settings looks", "Choose a look"),
    ("control", "Open the control center"),
    ("awake", "Stay awake: no lock and no dark screen, on or off"),
    ("dock", "Show the dock if it hides, or hide it again"),
    ("timer", "Start the timer, or stop it"),
    ("timer reset", "Wind the timer up again"),
    ("bar", "Walk along the bar with the arrow keys"),
    ("power", "Lock, sleep or shut down"),
    ("lock", "Lock the screen"),
    ("close", "Close the window"),
    ("kill", "Force the window to quit"),
    ("fullscreen", "Fullscreen"),
    ("maximize", "Make the window as big as possible"),
    ("minimize", "Hide the window"),
    ("restore", "Bring hidden windows back"),
    ("desktop", "Show the desktop"),
    ("overview", "Show all workspaces at once"),
    ("zoom in", "Magnify the screen"),
    ("zoom out", "Magnify it less"),
    ("zoom off", "Stop magnifying"),
    ("pick color", "Copy a color from the screen"),
    ("screen off", "Turn the screen off until you come back"),
    ("float", "Float the window, or tile it again"),
    ("flip", "Tiles beside or below each other"),
    ("tiling next", "Next layout for the tiles"),
    ("tiling previous", "The layout before this one"),
    ("promote", "Make this the first tile"),
    ("focus next", "Go to the next window"),
    ("focus previous", "Go to the window before"),
    ("top", "Keep the window on top"),
    ("center", "Put the window in the middle"),
    ("drag", "Move the window under the mouse"),
    ("stretch", "Resize the window under the mouse"),
    ("wider", "Make the window wider"),
    ("narrower", "Make the window narrower"),
    ("taller", "Make the window taller"),
    ("shorter", "Make the window shorter"),
    ("workspace back", "Go to the workspace before this one"),
    ("workspace urgent", "Go to the window that wants you"),
    ("workspace next", "Next workspace"),
    ("workspace previous", "Previous workspace"),
    ("take next", "Take the window to the next workspace"),
    ("take previous", "Take the window to the previous workspace"),
    ("screenshot", "Picture of a part of the screen"),
    ("screenshot screen", "Picture of the whole screen"),
    ("screenshot window", "Picture of the window"),
    ("mute", "Sound on or off"),
    ("mic", "Microphone on or off"),
    ("player play-pause", "Play or pause the music"),
    ("player next", "Next song"),
    ("player previous", "Previous song"),
    ("player stop", "Stop the music"),
    ("language next", "Next keyboard layout"),
    ("language previous", "Previous keyboard layout"),
    ("mode off", "Back to the usual shortcuts"),
    ("look next", "The next whole look"),
    ("look back", "The look before this one"),
    ("wallpaper", "Next wallpaper of the folder"),
    ("wallpaper previous", "The wallpaper before this one"),
    ("wallpaper random", "Any other wallpaper of the folder"),
    ("notes dismiss", "Close the newest notification"),
    ("notes clear", "Close all notifications"),
    ("notes click", "Do what the newest notification is about"),
    ("notes list", "Show the notifications you missed"),
    ("quiet", "Do not disturb, on or off"),
    ("graphics", "Start the graphics again"),
    ("quit", "Quit RuneWM"),
    ("user", "Let somebody else log in"),
];

/// A shortcut's work in words; what has none stays as it is.
pub fn words(action: &str) -> String {
    if let Some((_, words)) = WORDS.iter().find(|(a, _)| *a == action) {
        return words.to_string();
    }
    if action.contains(" then ") {
        return action.split(" then ").map(|a| words(a.trim())).collect::<Vec<_>>().join(", then: ");
    }
    let (first, rest) = action.split_once(' ').unwrap_or((action, ""));
    match first {
        "run" => format!("Start {rest}"),
        "settings" if !rest.is_empty() => format!("Open the settings: {rest}"),
        "tiling" => format!("Tiles: {}", crate::settings::word("tiling", rest).unwrap_or(rest)),
        "focus" => format!("Go to the window {}", side(rest)),
        "push" => format!("Move the window {}", side(rest)),
        "snap" => format!("Snap the window to the {}", rest.replace("top", "top ").replace("bottom", "bottom ").trim()),
        "dock" => format!("Click on number {rest} in the dock"),
        "workspace" => format!("Go to workspace {rest}"),
        "take" => format!("Take the window to workspace {rest}"),
        "send" => format!("Send the window to workspace {rest}"),
        "volume" if rest.starts_with('-') => format!("Volume down by {}%", &rest[1..]),
        "volume" => format!("Volume up by {}%", rest.trim_start_matches('+')),
        "zoom" => format!("Magnify the screen {rest} times, or not"),
        "pocket" => format!("Take out the pocket {}", rest.split(' ').next().unwrap_or("")),
        "mode" => format!("Shortcuts of the mode {rest}"),
        "set" => match rest.split_once(' ').or(Some((rest, ""))).and_then(|(key, value)| Some((crate::settings::find(key)?, value.trim()))) {
            Some((s, "")) => format!("{}: as usual", crate::settings::full_name(s)),
            Some((s, "toggle")) => format!("{}: on or off", crate::settings::full_name(s)),
            Some((s, value)) => format!("{}: {value}", crate::settings::full_name(s)),
            None => action.into(),
        },
        _ => action.into(),
    }
}

fn side(way: &str) -> &str {
    match way { "left" => "on the left", "right" => "on the right", "up" => "above", "down" => "below", _ => way }
}

/// Things to do, for the list in the settings.
pub fn ideas() -> crate::lists::Choices {
    let more = ["run firefox", "workspace 1", "take 1", "send 1", "focus left", "push left", "snap left", "volume +5", "set snow toggle", "set gaps +4", "pocket notes kitty"];
    WORDS.iter().map(|(a, _)| *a).chain(more).map(|a| (a.to_string(), format!("{}  ({a})", words(a)))).collect()
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
struct Mods {
    logo: bool,
    shift: bool,
    ctrl: bool,
    alt: bool,
}

/// What has to happen.
#[derive(Clone, Debug, PartialEq)]
struct On {
    /// only while this mode is on; empty is always, except in a mode
    mode: String,
    /// when the key is let go
    release: bool,
    mods: Mods,
    sym: Keysym,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Bind {
    on: On,
    /// it works on the lock screen, too
    pub locked: bool,
    /// again and again while the key is down
    pub repeat: bool,
    pub action: Action,
    /// in the words it was written with
    what: String,
}

/// Mouse buttons are keys of their own here, above all real ones.
const MOUSE: u32 = 0x2000_0000;
const SCROLL: u32 = MOUSE + 0x1_0000;

pub fn button(code: u32) -> Keysym {
    Keysym::new(MOUSE + code)
}

pub fn scroll(down: bool) -> Keysym {
    Keysym::new(SCROLL + down as u32)
}

/// their names, and whether apps need them for themselves
const BUTTONS: [(&str, u32, bool); 10] = [
    ("click", MOUSE + 0x110, true), ("rightclick", MOUSE + 0x111, true), ("middleclick", MOUSE + 0x112, true),
    ("mouseback", MOUSE + 0x113, false), ("mouseforward", MOUSE + 0x114, false), ("mouse6", MOUSE + 0x115, false),
    ("mouse7", MOUSE + 0x116, false), ("mouse8", MOUSE + 0x117, false), ("scrollup", SCROLL, true), ("scrolldown", SCROLL + 1, true),
];

#[derive(Clone, Debug, PartialEq)]
pub struct Binds(Vec<Bind>);

impl Default for Binds {
    fn default() -> Self {
        let mut binds = Self(Vec::new());
        for line in DEFAULT_BINDS.lines() {
            if let Err(why) = binds.add(line) {
                tracing::error!("{line}: {why}");
            }
        }
        binds
    }
}

impl Bind {
    /// Whether it waits for a key like Super alone to be let go.
    pub fn on_modifier(&self) -> bool {
        self.on.sym.is_modifier_key()
    }
}

impl Binds {
    /// `super+shift+t = run something`; nothing after the `=` takes the shortcut away.
    pub fn add(&mut self, line: &str) -> Result<(), String> {
        let (keys, what) = line.split_once('=').ok_or(format!("bind needs keys = something to do, got {line:?}"))?;
        let ((on, locked, repeat), what) = (combo(keys)?, what.trim());
        let at = self.0.iter().position(|b| b.on == on);
        if what.is_empty() {
            at.map(|i| self.0.remove(i));
            return Ok(());
        }
        let new = Bind { on, locked, repeat, action: action(what)?, what: what.into() };
        match at {
            Some(i) => self.0[i] = new,
            None => self.0.push(new),
        }
        Ok(())
    }

    /// All of them: the keys, and what they do.
    pub fn list(&self) -> impl Iterator<Item = (String, &str)> {
        self.0.iter().map(|b| (keys_of(b), b.what.as_str()))
    }

    /// What some keys do now.
    pub fn what(&self, keys: &str) -> Option<&str> {
        let on = combo(keys).ok()?.0;
        self.0.iter().find(|b| b.on == on).map(|b| b.what.as_str())
    }

    pub fn find(&self, mode: &str, mods: ModifiersState, sym: Keysym, release: bool) -> Option<&Bind> {
        let mods = Mods { logo: mods.logo, shift: mods.shift, ctrl: mods.ctrl, alt: mods.alt };
        let on = |mods| self.0.iter().find(|b| (b.on.mods, b.on.sym, b.on.release) == (mods, sym, release) && b.on.mode == mode);
        // the volume keys and their like work whatever else is held down, and in every mode
        let usual = |mods| self.0.iter().find(|b| (b.on.mods, b.on.sym, b.on.release) == (mods, sym, release) && b.on.mode.is_empty());
        on(mods).or_else(|| (0x1008_0000..MOUSE).contains(&sym.raw()).then(|| usual(mods).or_else(|| usual(Mods::default())))?)
    }

    /// Whether there is a mode with this name.
    pub fn has_mode(&self, mode: &str) -> bool {
        self.0.iter().any(|b| b.on.mode == mode)
    }
}

/// The `bind` lines of the file with one shortcut changed: `old` are the keys that lose what they do, `new` the keys and
/// what they do from now on.
pub fn edited(lines: Vec<String>, old: Option<&str>, new: Option<(&str, &str)>) -> Vec<String> {
    let combo = |keys: &str| combo(keys).map(|c| c.0);
    let on = |line: &str| combo(line.split('=').next().unwrap_or("")).ok();
    let gone: Vec<_> = [old, new.map(|n| n.0)].into_iter().flatten().filter_map(|keys| combo(keys).ok()).collect();
    let mut lines: Vec<String> = lines.into_iter().filter(|l| on(l).is_none_or(|o| !gone.contains(&o))).collect();
    let usual = Binds::default();
    if let Some(old) = old.filter(|old| new.is_none_or(|n| combo(n.0) != combo(old)) && usual.what(old).is_some()) {
        lines.push(format!("{old} ="));
    }
    if let Some((keys, what)) = new.filter(|(keys, what)| usual.what(keys) != Some(what)) {
        lines.push(format!("{keys} = {what}"));
    }
    lines
}

/// Keys in the words of the file; nothing for a key that only goes with others, such as Shift.
pub fn pressed(mods: ModifiersState, sym: Keysym) -> Option<String> {
    let mods = Mods { logo: mods.logo, shift: mods.shift, ctrl: mods.ctrl, alt: mods.alt };
    // it has to mean the same when it is read again
    if sym.is_modifier_key() || sym.raw() == keysyms::KEY_NoSymbol {
        return None;
    }
    let text = names_of(mods, sym);
    combo(&text).is_ok_and(|(on, ..)| (on.mods, on.sym) == (mods, sym)).then_some(text)
}

fn keys_of(bind: &Bind) -> String {
    let on = &bind.on;
    let mut out = if on.mode.is_empty() { String::new() } else { format!("[{}] ", on.mode) };
    for (yes, word) in [(on.release, "release "), (bind.locked, "locked "), (bind.repeat, "repeat ")] {
        out += if yes { word } else { "" };
    }
    out + &names_of(on.mods, on.sym)
}

fn names_of(mods: Mods, sym: Keysym) -> String {
    if let Some((name, ..)) = BUTTONS.iter().find(|(_, raw, _)| *raw == sym.raw()) {
        return with_mods(mods, name);
    }
    let name = xkb::keysym_get_name(sym);
    let known = NAMES.iter().find(|(_, real)| *real == name).map_or(name.to_lowercase(), |(ours, _)| ours.to_string());
    with_mods(mods, &known)
}

fn with_mods(mods: Mods, name: &str) -> String {
    let mods = [(mods.logo, "super+"), (mods.ctrl, "ctrl+"), (mods.alt, "alt+"), (mods.shift, "shift+")];
    mods.into_iter().filter(|(on, _)| *on).map(|(_, name)| name).chain([name]).collect()
}

/// `[mode] release locked repeat super+x`, where all but the keys can be left out. Tells the last two extra.
fn combo(text: &str) -> Result<(On, bool, bool), String> {
    let mut text = text.trim();
    let mut mode = String::new();
    if let Some((name, rest)) = text.strip_prefix('[').and_then(|t| t.split_once(']')) {
        mode = name.trim().to_lowercase();
        if mode.is_empty() || mode == "off" || mode.contains(char::is_whitespace) {
            return Err(format!("a mode needs one word for a name, got {name:?}"));
        }
        text = rest.trim_start();
    }
    let mut extra = [false; 3];
    while let Some((i, rest)) = ["release", "locked", "repeat"].iter().enumerate().find_map(|(i, word)| {
        let (first, rest) = text.split_once(char::is_whitespace)?;
        first.eq_ignore_ascii_case(word).then_some((i, rest))
    }) {
        (extra[i], text) = (true, rest.trim_start());
    }
    let [release, locked, repeat] = extra;
    let (mods, sym) = keys(text, release)?;
    if release && sym.raw() >= MOUSE {
        return Err("release is for keys, not for the mouse".into());
    }
    Ok((On { mode, release, mods, sym }, locked, repeat))
}

fn keys(text: &str, release: bool) -> Result<(Mods, Keysym), String> {
    // one that is let go without having been held for anything else
    if release && let Some(sym) = match text.to_lowercase().as_str() {
        "super" | "win" | "logo" => Some(Keysym::Super_L),
        "alt" => Some(Keysym::Alt_L),
        "ctrl" | "control" => Some(Keysym::Control_L),
        "shift" => Some(Keysym::Shift_L),
        _ => None,
    } {
        return Ok((Mods::default(), sym));
    }
    let mut mods = Mods::default();
    let mut key = None;
    for word in text.split('+').map(|w| w.trim().to_lowercase()) {
        match word.as_str() {
            "super" | "win" | "logo" => mods.logo = true,
            "shift" => mods.shift = true,
            "ctrl" | "control" => mods.ctrl = true,
            "alt" => mods.alt = true,
            _ if key.is_some() => return Err(format!("one key at a time, got {:?}", text.trim())),
            name if let Some((_, raw, needed)) = BUTTONS.iter().find(|(n, ..)| *n == name) => key = Some((Keysym::new(*raw), *needed)),
            name => key = Some((sym(name).ok_or(format!("there is no key called {name:?}"))?, false)),
        }
    }
    if key.is_some_and(|(_, needed)| needed) && mods == Mods::default() {
        return Err(format!("{:?} needs super, ctrl, alt or shift with it, or no app could be used any more", text.trim()));
    }
    key.map(|(key, _)| (mods, key)).ok_or(format!("a key is missing in {:?}", text.trim()))
}

const NAMES: [(&str, &str); 15] = [
    ("enter", "Return"), ("esc", "Escape"), ("pageup", "Prior"), ("pagedown", "Next"),
    ("volumeup", "XF86AudioRaiseVolume"), ("volumedown", "XF86AudioLowerVolume"),
    ("brightnessup", "XF86MonBrightnessUp"), ("brightnessdown", "XF86MonBrightnessDown"),
    ("mute", "XF86AudioMute"), ("micmute", "XF86AudioMicMute"), ("play", "XF86AudioPlay"), ("pause", "XF86AudioPause"),
    ("next", "XF86AudioNext"), ("previous", "XF86AudioPrev"), ("stop", "XF86AudioStop"),
];

fn sym(name: &str) -> Option<Keysym> {
    let known = NAMES.iter().find(|(ours, _)| *ours == name).map_or(name, |(_, real)| real);
    // the exact name first: without looking at the case, `q` could be `Q`
    [xkb::KEYSYM_NO_FLAGS, xkb::KEYSYM_CASE_INSENSITIVE].into_iter()
        .map(|flags| xkb::keysym_from_name(known, flags))
        .find(|sym| sym.raw() != keysyms::KEY_NoSymbol)
}

/// What a line in the settings, or `runewm msg do`, asks for.
pub fn action(text: &str) -> Result<Action, String> {
    use Action as A;
    let text = text.trim();
    let (word, rest) = text.split_once(' ').unwrap_or((text, ""));
    // whatever is run gets all of it
    if !["run", "pocket"].contains(&word) && let Some((first, then)) = text.split_once(" then ") {
        let mut all = vec![action(first)?];
        match action(then)? {
            A::Many(more) => all.extend(more),
            one => all.push(one),
        }
        return Ok(A::Many(all));
    }
    let rest = rest.trim();
    let cells = || if rest.is_empty() { Ok(4) } else { rest.parse().ok().filter(|n| (1..=100).contains(n)).ok_or(format!("{word} takes a number of letters from 1 to 100, got {rest:?}")) };
    let dir = || match rest {
        "left" => Ok(Dir::Left),
        "right" => Ok(Dir::Right),
        "up" => Ok(Dir::Up),
        "down" => Ok(Dir::Down),
        _ => Err(format!("{word} needs left, right, up or down, got {rest:?}")),
    };
    let ws = || rest.parse().ok().filter(|n| (1..=WORKSPACES).contains(n)).map(|n| n - 1)
        .ok_or(format!("{word} needs a workspace from 1 to {WORKSPACES}, got {rest:?}"));
    let found = match word {
        // nothing after it is a value, too: the theme's own colour, or no shader
        "set" if !rest.is_empty() => return Ok(rest.split_once(' ').map_or(A::Set(rest.into(), String::new()), |(key, value)| A::Set(key.into(), value.trim().into()))),
        "run" if !rest.is_empty() => return Ok(A::Run(rest.into())),
        "focus" if rest == "next" => return Ok(A::FocusStep(1)),
        "focus" if rest == "previous" => return Ok(A::FocusStep(-1)),
        "focus" => return dir().map(A::Focus),
        "push" => return dir().map(A::Push),
        "snap" => return EDGES.iter().position(|e| *e == rest).map(A::Snap)
            .ok_or(format!("snap needs one of {}, got {rest:?}", EDGES.join(", "))),
        "screen" if rest == "off" => return Ok(A::ScreenOff),
        "workspace" if rest == "back" => return Ok(A::Back),
        "workspace" if rest == "urgent" => return Ok(A::Urgent),
        "workspace" if rest == "next" => return Ok(A::Beside(1)),
        "workspace" if rest == "previous" => return Ok(A::Beside(-1)),
        "wider" => return cells().map(|n| A::Grow(n, 0)),
        "narrower" => return cells().map(|n| A::Grow(-n, 0)),
        "taller" => return cells().map(|n| A::Grow(0, n)),
        "shorter" => return cells().map(|n| A::Grow(0, -n)),
        "mode" if !rest.contains(char::is_whitespace) => return Ok(A::Mode(if rest == "off" { String::new() } else { rest.to_lowercase() })),
        // without a command it is the terminal
        "pocket" if !rest.is_empty() => {
            let (name, command) = rest.split_once(char::is_whitespace).unwrap_or((rest, ""));
            return Ok(A::Pocket(name.into(), command.trim().into()));
        }
        "pocket" => return Err("pocket needs a name and a command, such as pocket music spotify".into()),
        "workspace" => return ws().map(A::Go),
        "take" if rest == "next" => return Ok(A::Step(1)),
        "take" if rest == "previous" => return Ok(A::Step(-1)),
        "take" => return ws().map(|ws| A::Send { ws, follow: true }),
        "send" => return ws().map(|ws| A::Send { ws, follow: false }),
        "volume" => return rest.parse().ok().filter(|n| (-100..=100).contains(n)).map(A::Volume)
            .ok_or(format!("volume needs a number such as +5, got {rest:?}")),
        "language" => return match rest {
            "next" => Ok(A::Language(1)),
            "previous" => Ok(A::Language(-1)),
            _ => Err(format!("language needs next or previous, got {rest:?}")),
        },
        "player" => return ["play-pause", "next", "previous", "stop"].into_iter().find(|w| *w == rest).map(A::Player)
            .ok_or(format!("player needs play-pause, next, previous or stop, got {rest:?}")),
        "screenshot" => return match rest {
            "" => Ok(A::Screenshot(Area::Pick)),
            "screen" => Ok(A::Screenshot(Area::Screen)),
            "window" => Ok(A::Screenshot(Area::Window)),
            _ => Err(format!("screenshot takes screen or window, got {rest:?}")),
        },
        "terminal" => A::Terminal,
        "files" => A::Files,
        "browser" => A::Browser,
        "close" => A::Close,
        "kill" => A::Kill,
        "fullscreen" => A::Fullscreen,
        "maximize" => A::Maximize,
        "float" => A::Float,
        "flip" => A::Flip,
        "promote" => A::Promote,
        "tiling" => return match rest {
            "next" => Ok(A::Tiling(Err(1))),
            "previous" => Ok(A::Tiling(Err(-1))),
            _ => <Tiling as Field>::read(rest).map(|k| A::Tiling(Ok(k))).ok_or(format!("tiling needs next, previous or one of {}, got {rest:?}", Tiling::NAMES.join(", "))),
        },
        "center" => A::Centre,
        "minimize" => A::Minimize,
        "restore" => A::RestoreAll,
        "desktop" => A::Desktop,
        "overview" => A::Overview,
        "bar" => A::WalkBar,
        "control" => A::Control,
        "timer" if rest == "reset" => return Ok(A::Timer(true)),
        "timer" => A::Timer(false),
        "dock" if !rest.is_empty() => return rest.parse().ok().filter(|n| (1..=99).contains(n)).map(A::Dock).ok_or(format!("dock needs nothing, or a number from 1, got {rest:?}")),
        "dock" => A::Dock(0),
        "awake" => A::Awake,
        "pick" if rest == "color" => return Ok(A::Pick),
        "zoom" => return match rest {
            "in" => Ok(A::Zoom(Zoom::By(1))),
            "out" => Ok(A::Zoom(Zoom::By(-1))),
            "off" => Ok(A::Zoom(Zoom::To(1.0))),
            _ => rest.trim_end_matches('x').parse().ok().filter(|n| (1.0..=30.0).contains(n)).map(|n| A::Zoom(Zoom::To(n))).ok_or(format!("zoom needs in, out, off or a number from 1 to 30, got {rest:?}")),
        },
        "show" => return rest.parse().map(A::Show).map_err(|_| format!("show needs the number of a window, as runewm msg json has it, got {rest:?}")),
        "drag" => A::Drag,
        "stretch" => A::Stretch,
        "top" => A::Top,
        "quiet" => A::Set("quiet".into(), "toggle".into()),
        "apps" => A::Apps,
        "windows" => A::Windows,
        "clipboard" => A::Clips,
        "power" => A::Power,
        "settings" if rest.is_empty() => A::Settings,
        "settings" => return crate::settings::PAGES.iter().find(|p| p.name.eq_ignore_ascii_case(rest)).map(|p| A::Page(p.name))
            .ok_or_else(|| format!("settings has the pages {}, got {rest:?}", crate::settings::PAGES.iter().map(|p| p.name.to_lowercase()).collect::<Vec<_>>().join(", "))),
        "lock" => A::Lock,
        "graphics" => A::Graphics,
        "mute" => A::Mute,
        "mic" => A::MuteMic,
        "look" if rest.is_empty() => return Err("look needs the name of one, or next, back or save and a name".into()),
        "look" => return Ok(A::Look(rest.into())),
        "wallpaper" => return ["", "next", "previous", "random"].into_iter().find(|w| *w == rest).map(A::Wallpaper)
            .ok_or(format!("wallpaper takes next, previous or random, or nothing, got {rest:?}")),
        "notes" => return ["dismiss", "clear", "click", "list"].into_iter().find(|w| *w == rest).map(A::Notes)
            .ok_or(format!("notes needs dismiss, clear, click or list, got {rest:?}")),
        "quit" => A::Quit,
        "user" => A::SwitchUser,
        _ => return Err(format!("I don't know how to {text:?}")),
    };
    if rest.is_empty() { Ok(found) } else { Err(format!("{word} stands alone, got {rest:?} after it")) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shortcuts() {
        let binds = Binds::default();
        assert_eq!(binds.0.len(), DEFAULT_BINDS.lines().count(), "one of them is wrong or there twice");
        let find = |mods, sym| binds.find("", mods, sym, false).map(|b| b.action.clone());
        let logo = ModifiersState { logo: true, ..Default::default() };
        let shift = ModifiersState { shift: true, ..logo };
        assert_eq!(find(logo, Keysym::_1), Some(Action::Go(0)));
        assert_eq!(find(logo, Keysym::_0), Some(Action::Go(9)));
        assert_eq!(find(shift, Keysym::_3), Some(Action::Send { ws: 2, follow: true }));
        assert_eq!(find(shift, Keysym::q), Some(Action::Kill));
        assert_eq!(find(logo, Keysym::Page_Up), None);
        assert_eq!(find(shift, Keysym::Page_Up), Some(Action::Step(-1)));
        assert_eq!(find(logo, Keysym::x), None);
        assert_eq!(find(ModifiersState::default(), Keysym::q), None);
        let only_shift = ModifiersState { shift: true, ..Default::default() };
        assert_eq!(find(only_shift, Keysym::Print), Some(Action::Screenshot(Area::Screen)));
        assert_eq!(find(shift, Keysym::XF86_AudioMute), Some(Action::Mute));
        // apps' own Ctrl+Super shortcuts are left alone
        assert_eq!(find(ModifiersState { ctrl: true, ..logo }, Keysym::q), None);
    }

    /// Every shortcut can be written down, read again and changed.
    #[test]
    fn listed_and_edited() {
        let usual = Binds::default();
        let mut again = Binds(Vec::new());
        for (keys, what) in usual.list() {
            again.add(&format!("{keys} = {what}")).unwrap();
        }
        assert_eq!(again, usual);
        let logo = ModifiersState { logo: true, ..Default::default() };
        assert_eq!(pressed(logo, Keysym::Return).as_deref(), Some("super+enter"));
        assert_eq!(pressed(logo, Keysym::Super_L), None);
        assert_eq!(pressed(ModifiersState { shift: true, ctrl: true, ..logo }, Keysym::F5).as_deref(), Some("super+ctrl+shift+f5"));

        let then = |lines: &[String]| {
            let mut binds = Binds::default();
            lines.iter().for_each(|l| binds.add(l).unwrap());
            binds
        };
        // other keys for something usual, and back
        let moved = edited(vec!["super+g = run steam".into()], Some("super+q"), Some(("super+x", "close")));
        assert_eq!(moved, ["super+g = run steam", "super+q =", "super+x = close"]);
        assert_eq!((then(&moved).what("super+q"), then(&moved).what("super+x")), (None, Some("close")));
        assert_eq!(edited(moved, Some("super+x"), Some(("super+q", "close"))), ["super+g = run steam"]);
        // one of your own goes without a trace, a usual one doesn't
        assert_eq!(edited(vec!["Super + Y = run steam".into()], Some("super+y"), None), Vec::<String>::new());
        assert_eq!(edited(vec![], Some("super+q"), None), ["super+q ="]);
        // the same keys, something else to do
        assert_eq!(edited(vec![], Some("super+q"), Some(("super+q", "kill"))), ["super+q = kill"]);
    }

    #[test]
    fn your_own() {
        let mut binds = Binds::default();
        let logo = ModifiersState { logo: true, ..Default::default() };
        binds.add("Super + G = run steam -silent x=1").unwrap();
        let find = |binds: &Binds, sym| binds.find("", logo, sym, false).map(|b| b.action.clone());
        assert_eq!(find(&binds, Keysym::g), Some(Action::Run("steam -silent x=1".into())));
        binds.add("super+q =").unwrap();
        assert_eq!(find(&binds, Keysym::q), None);
        binds.add("super+f5 = workspace 3").unwrap();
        assert_eq!(find(&binds, Keysym::F5), Some(Action::Go(2)));
        for bad in ["super+q", "super = close", "super+a+b = close", "super+zzz = close", "super+a = dance", "super+a = workspace 11", "super+a = run", "super+a = close now", "super+a = set", "= close",
            "click = close", "scrollup = close", "release super+click = drag", "[] a = close", "[a b] a = close", "[off] a = close", "release = close",
            "super+a = wider 0", "super+a = pocket", "super+a = close then dance"] {
            assert!(binds.add(bad).is_err(), "{bad}");
        }
    }

    /// Everything in the list works, and every usual shortcut can be said in words.
    #[test]
    fn in_words() {
        for (what, says) in ideas() {
            assert!(action(&what).is_ok(), "{what}: {:?}", action(&what));
            assert!(crate::text::text_cols(&says) < 72 && says != what, "{says}");
        }
        for (keys, what) in Binds::default().list() {
            assert!(words(what) != what, "{keys} = {what}");
        }
        assert_eq!(words("snap topleft"), "Snap the window to the top left");
        assert_eq!(words("float then run a b then set snow toggle"), "Float the window, or tile it again, then: Start a b, then: Snow: on or off");
    }

    #[test]
    fn modes_and_the_mouse() {
        let mut binds = Binds::default();
        let (none, logo) = (ModifiersState::default(), ModifiersState { logo: true, ..Default::default() });
        for line in ["super+r = mode size", "[Size] repeat h = narrower 2", "[size] esc = mode off", "locked super+p = player next",
            "release super = apps", "mouseback = workspace back", "super+x = float then center then run a then b"] {
            binds.add(line).unwrap();
        }
        let find = |mode, mods, sym, release| binds.find(mode, mods, sym, release);
        assert!(find("size", none, Keysym::h, false).is_some_and(|b| b.repeat && b.action == Action::Grow(-2, 0)));
        assert!(find("", none, Keysym::h, false).is_none() && find("size", logo, Keysym::q, false).is_none(), "a mode has its own keys only");
        assert!(find("", logo, Keysym::p, false).is_some_and(|b| b.locked) && binds.has_mode("size") && !binds.has_mode("other"));
        assert!(find("", none, Keysym::Super_L, true).is_some() && find("", none, Keysym::Super_L, false).is_none());
        assert_eq!(find("", none, button(0x113), false).map(|b| &b.action), Some(&Action::Back));
        assert_eq!(find("", logo, button(0x110), false).map(|b| &b.action), Some(&Action::Drag));
        assert_eq!(find("", logo, scroll(true), false).map(|b| &b.action), Some(&Action::Beside(1)));
        assert_eq!(find("", logo, Keysym::x, false).map(|b| b.action.clone()), Some(Action::Many(vec![Action::Float, Action::Centre, Action::Run("a then b".into())])));
        // all of it can be written down and read again
        let mut again = Binds(Vec::new());
        binds.list().for_each(|(keys, what)| again.add(&format!("{keys} = {what}")).unwrap());
        assert_eq!(again, binds);
        // the same keys in a mode are other keys
        assert_eq!(edited(vec!["[size] h = float".into()], Some("h"), None), ["[size] h = float"]);
        assert_eq!(edited(vec!["[size] h = float".into()], Some("[size] h"), None), Vec::<String>::new());
    }
}
