//! Which keys do what.

use smithay::input::keyboard::{Keysym, ModifiersState, keysyms, xkb};

use crate::{
    input::{Action, Area},
    layout::Dir,
    shell::WORKSPACES,
    snap::EDGES,
};

/// In the words of the config file.
pub const DEFAULT_BINDS: &str = "\
super+enter = terminal
super+e = files
super+w = browser
super+space = apps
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
super+t = top
super+c = center
super+ctrl+alt+left = snap left
super+ctrl+alt+right = snap right
super+ctrl+alt+up = snap top
super+ctrl+alt+down = snap bottom
super+m = minimize
super+shift+m = restore
super+d = desktop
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
ctrl+alt+backspace = quit";

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
struct Mods {
    logo: bool,
    shift: bool,
    ctrl: bool,
    alt: bool,
}

#[derive(Clone, Debug, PartialEq)]
struct Bind {
    on: (Mods, Keysym),
    action: Action,
    /// in the words it was written with
    what: String,
}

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

impl Binds {
    /// `super+shift+t = run something`; nothing after the `=` takes the shortcut away.
    pub fn add(&mut self, line: &str) -> Result<(), String> {
        let (keys, what) = line.split_once('=').ok_or(format!("bind needs keys = something to do, got {line:?}"))?;
        let (on, what) = (combo(keys)?, what.trim());
        let at = self.0.iter().position(|b| b.on == on);
        if what.is_empty() {
            at.map(|i| self.0.remove(i));
            return Ok(());
        }
        let new = Bind { on, action: action(what)?, what: what.into() };
        match at {
            Some(i) => self.0[i] = new,
            None => self.0.push(new),
        }
        Ok(())
    }

    /// All of them: the keys, and what they do.
    pub fn list(&self) -> impl Iterator<Item = (String, &str)> {
        self.0.iter().map(|b| (keys_of(b.on), b.what.as_str()))
    }

    /// What some keys do now.
    pub fn what(&self, keys: &str) -> Option<&str> {
        let on = combo(keys).ok()?;
        self.0.iter().find(|b| b.on == on).map(|b| b.what.as_str())
    }

    pub fn find(&self, mods: ModifiersState, sym: Keysym) -> Option<Action> {
        let mods = Mods { logo: mods.logo, shift: mods.shift, ctrl: mods.ctrl, alt: mods.alt };
        let on = |mods| self.0.iter().find(|b| b.on == (mods, sym)).map(|b| b.action.clone());
        // the volume keys and their like work whatever else is held down
        on(mods).or_else(|| (sym.raw() >= 0x1008_0000).then(|| on(Mods::default()))?)
    }
}

/// The `bind` lines of the file with one shortcut changed: `old` are the keys that lose what they do, `new` the keys and
/// what they do from now on.
pub fn edited(lines: Vec<String>, old: Option<&str>, new: Option<(&str, &str)>) -> Vec<String> {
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
    let on = (Mods { logo: mods.logo, shift: mods.shift, ctrl: mods.ctrl, alt: mods.alt }, sym);
    // it has to mean the same when it is read again
    if sym.is_modifier_key() || sym.raw() == keysyms::KEY_NoSymbol {
        return None;
    }
    let text = keys_of(on);
    (combo(&text) == Ok(on)).then_some(text)
}

fn keys_of((mods, sym): (Mods, Keysym)) -> String {
    let name = xkb::keysym_get_name(sym);
    let known = NAMES.iter().find(|(_, real)| *real == name).map_or(name.to_lowercase(), |(ours, _)| ours.to_string());
    let mods = [(mods.logo, "super+"), (mods.ctrl, "ctrl+"), (mods.alt, "alt+"), (mods.shift, "shift+")];
    mods.into_iter().filter(|(on, _)| *on).map(|(_, name)| name).chain([known.as_str()]).collect()
}

fn combo(text: &str) -> Result<(Mods, Keysym), String> {
    let mut mods = Mods::default();
    let mut key = None;
    for word in text.split('+').map(|w| w.trim().to_lowercase()) {
        match word.as_str() {
            "super" | "win" | "logo" => mods.logo = true,
            "shift" => mods.shift = true,
            "ctrl" | "control" => mods.ctrl = true,
            "alt" => mods.alt = true,
            _ if key.is_some() => return Err(format!("one key at a time, got {:?}", text.trim())),
            name => key = Some(sym(name).ok_or(format!("there is no key called {name:?}"))?),
        }
    }
    key.map(|key| (mods, key)).ok_or(format!("a key is missing in {:?}", text.trim()))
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
    let (word, rest) = text.split_once(' ').unwrap_or((text, ""));
    let rest = rest.trim();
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
        "set" => return rest.split_once(' ').map(|(key, value)| A::Set(key.into(), value.trim().into()))
            .ok_or(format!("set needs a setting and a value, got {rest:?}")),
        "run" if !rest.is_empty() => return Ok(A::Run(rest.into())),
        "focus" => return dir().map(A::Focus),
        "push" => return dir().map(A::Push),
        "snap" => return EDGES.iter().position(|e| *e == rest).map(A::Snap)
            .ok_or(format!("snap needs one of {}, got {rest:?}", EDGES.join(", "))),
        "workspace" if rest == "back" => return Ok(A::Back),
        "workspace" => return ws().map(A::Go),
        "take" if rest == "next" => return Ok(A::Step(1)),
        "take" if rest == "previous" => return Ok(A::Step(-1)),
        "take" => return ws().map(|ws| A::Send { ws, follow: true }),
        "send" => return ws().map(|ws| A::Send { ws, follow: false }),
        "volume" => return rest.parse().ok().filter(|n| (-100..=100).contains(n)).map(A::Volume)
            .ok_or(format!("volume needs a number such as +5, got {rest:?}")),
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
        "center" => A::Centre,
        "minimize" => A::Minimize,
        "restore" => A::RestoreAll,
        "desktop" => A::Desktop,
        "top" => A::Top,
        "quiet" => A::Set("quiet".into(), "toggle".into()),
        "apps" => A::Apps,
        "windows" => A::Windows,
        "power" => A::Power,
        "settings" => A::Settings,
        "lock" => A::Lock,
        "mute" => A::Mute,
        "mic" => A::MuteMic,
        "quit" => A::Quit,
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
        let find = |mods, sym| binds.find(mods, sym);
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
        assert_eq!(edited(vec!["Super + G = run steam".into()], Some("super+g"), None), Vec::<String>::new());
        assert_eq!(edited(vec![], Some("super+q"), None), ["super+q ="]);
        // the same keys, something else to do
        assert_eq!(edited(vec![], Some("super+q"), Some(("super+q", "kill"))), ["super+q = kill"]);
    }

    #[test]
    fn your_own() {
        let mut binds = Binds::default();
        let logo = ModifiersState { logo: true, ..Default::default() };
        binds.add("Super + G = run steam -silent x=1").unwrap();
        assert_eq!(binds.find(logo, Keysym::g), Some(Action::Run("steam -silent x=1".into())));
        binds.add("super+q =").unwrap();
        assert_eq!(binds.find(logo, Keysym::q), None);
        binds.add("super+f5 = workspace 3").unwrap();
        assert_eq!(binds.find(logo, Keysym::F5), Some(Action::Go(2)));
        for bad in ["super+q", "super = close", "super+a+b = close", "super+zzz = close", "super+a = dance", "super+a = workspace 11", "super+a = run", "super+a = close now", "super+a = set gaps", "= close"] {
            assert!(binds.add(bad).is_err(), "{bad}");
        }
    }
}
