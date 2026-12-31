//! The login screen, `runewm --login`: the gate, before anybody is in. The service behind it is runewm-login, which starts this as an
//! account that may do nothing, and says over a socket what PAM wants to know.

use std::{
    collections::HashMap,
    fs::File,
    io::Write,
    os::fd::AsFd,
    path::PathBuf,
    time::Duration,
};

use smithay::reexports::calloop::{channel, timer::{TimeoutAction, Timer}};
use tracing::{info, warn};

use crate::{
    art,
    config::{Config, Look},
    gate::{Choice, Gate, Person, Why, Word, listen},
    motion::Run,
    people,
    state::Rune,
};

/// The number of a message that isn't about any try: the service is gone.
const OVER: u32 = u32::MAX;

pub struct Login {
    to: File,
    /// what everybody logged in to last time
    usual: HashMap<String, String>,
}

/// The tests have a small computer of their own in a folder.
pub fn root() -> PathBuf {
    std::env::var_os("RUNEWM_LOGIN_ROOT").map_or("/".into(), PathBuf::from)
}

/// What the service remembers.
fn known(file: &str) -> String {
    std::fs::read_to_string(root().join("var/lib/runewm-login").join(file)).unwrap_or_default()
}

/// The keyboard this computer was set up with, as our settings write it. A password typed on another one is a wrong password.
pub fn keyboard() -> String {
    let read = |path: &str| std::fs::read_to_string(root().join(path)).unwrap_or_default();
    layout(&(read("etc/default/keyboard") + "\n" + &read("etc/vconsole.conf")), &read("etc/X11/xorg.conf.d/00-keyboard.conf"))
}

/// `KEY=value` as consoles have it, or `Option "XkbLayout" "de"` as X has it.
fn layout(console: &str, x11: &str) -> String {
    let find = |key: &str| {
        let old = format!("\"Xkb{}\"", key[3..].to_lowercase());
        let console = console.lines().filter_map(|l| l.trim().strip_prefix(key)?.strip_prefix('=')).map(|v| v.trim_matches(['"', '\'', ' ']));
        let x11 = x11.lines().filter(|l| !l.trim_start().starts_with('#')).filter_map(|l| {
            let at = l.to_lowercase().find(&old.to_lowercase())?;
            l.get(at + old.len()..)?.split('"').nth(1)
        });
        x11.chain(console).rfind(|v| !v.is_empty()).unwrap_or("").to_string()
    };
    let (mut layouts, variants, options) = (find("XKBLAYOUT"), find("XKBVARIANT"), find("XKBOPTIONS"));
    if layouts.is_empty() {
        // only the name of a console's keymap, such as de-latin1; these begin with the country as well
        let country = find("KEYMAP").split(['-', '.', '_']).next().unwrap_or("").to_string();
        layouts = match country.as_str() { "uk" => "gb".into(), c if c.len() == 2 => c.into(), _ => return String::new() };
    }
    let mut variants = variants.split(',');
    let all: Vec<String> = layouts.split(',').map(|l| match variants.next() { Some(v) if !v.is_empty() => format!("{l}({v})"), _ => l.into() }).collect();
    let mut out = format!("keyboard = {}\n", all.join(","));
    if !options.is_empty() {
        out += &format!("keyboard_options = {options}\n");
    }
    out
}

/// The settings of the login screen: the keyboard, how the monitor was used last, then what the owner of this computer wants.
fn settings(keyboard: &str, screen: &str, own: &str) -> String {
    // the service reads these itself
    let own = own.lines().filter(|l| l.split('=').next().map(str::trim) != Some("auto_login"));
    let mut all = String::from("screen_off = 10\nstart =\n");
    keyboard.lines().chain(screen.lines()).chain(own).for_each(|l| { all += l; all.push('\n'); });
    all
}

/// Everything the login screen can show of a desktop. Nothing here is a file or a program: it can read nobody's folders.
const SEEN: &[&str] = &[
    "background", "surface", "raised", "line", "text", "dim", "accent", "accent2", "alert", "font", "signs", "letters", "scale", "rotate",
    "wallpaper_as", "wallpaper_letters", "wallpaper_colors", "wallpaper_dim", "wallpaper_moves", "wallpaper_speed", "signature", "signature_place", "signature_size", "signature_colors",
    "snow", "snow_letters", "snow_amount", "snow_speed", "snow_size", "snow_wind", "snow_way", "snow_colors", "snow_depth",
    "lock_dim", "lock_place", "lock_face", "lock_text", "lock_title", "lock_power", "lock_mask", "lock_clock_place", "lock_clock", "lock_clock_size", "lock_clock_text",
    "lock_clock_date", "lock_open", "lock_close", "lock_from", "lock_time", "open", "close", "animations", "calm", "speed", "curve", "runes_pattern", "runes_colors", "runes_size",
    "runes_trail", "runes_ragged", "runes_shuffle", "cursor", "cursor_size",
];

/// The look of this desktop, for the login screen: what is different from the usual one.
pub fn look_of(config: &Config) -> String {
    let usual = Config::default();
    let paper = wallpaper(&config.look);
    let mut all = match picture_name(&paper) {
        Some(name) => format!("wallpaper = {name}\n"),
        None if art::ours(&paper.wallpaper) && paper.wallpaper != usual.look.wallpaper => format!("wallpaper = {}\n", paper.wallpaper),
        // shortcut: a drawing in a text file stays with its owner, send its text along if somebody misses it
        None => String::new(),
    };
    for key in SEEN {
        let value = config.value(key);
        if value != usual.value(key) && !value.contains(['/', '\n']) {
            all += &format!("{key} = {value}\n");
        }
    }
    all
}

/// What would be behind the lock screen, which the login screen has as well.
pub fn wallpaper(look: &Look) -> Look {
    Look { wallpaper: if look.gate.wallpaper == "same" { look.wallpaper.clone() } else { look.gate.wallpaper.clone() }, ..look.clone() }
}

/// A picture gets a copy at a place the login screen may read. Its name says which picture it was and how it was cut, so a new one is noticed.
pub fn picture_name(look: &Look) -> Option<String> {
    if art::ours(&look.wallpaper) || look.wallpaper.to_lowercase().ends_with(".txt") {
        return None;
    }
    let file = art::file_of(look);
    let saved = std::fs::metadata(&file).and_then(|m| m.modified()).ok()?;
    let all = format!("{file} {saved:?} {:?} {:?}", look.wallpaper_fit, look.wallpaper_keep);
    // FNV, because the one of the standard library may be another one after an update
    let hash = all.bytes().fold(0xcbf2_9ce4_8422_2325u64, |n, b| (n ^ b as u64).wrapping_mul(0x100_0000_01b3));
    Some(format!("/etc/runewm/login-{hash:016x}.png"))
}

/// Writes them where settings are always looked for.
pub fn prepare() {
    // it didn't start with them, so this time without
    let plain = std::env::var_os("RUNEWM_PLAIN").is_some();
    let own = if plain { String::new() } else { std::fs::read_to_string(root().join("etc/runewm/login.conf")).unwrap_or_default() };
    let path = Config::path();
    let done = std::fs::create_dir_all(Config::dir()).and_then(|()| std::fs::write(&path, settings(&keyboard(), &known("screen"), &own)));
    if let Err(err) = done {
        warn!("{}: {err}", path.display());
    }
}

/// Where the login screen is, if ours is what started this desktop.
pub fn console() -> Option<i32> {
    std::env::var("RUNEWM_LOGIN").ok()?.parse().ok().filter(|vt| (1..=63).contains(vt))
}

/// Whether the monitor shows something of ours already.
pub fn handed_over() -> bool {
    console().is_some() || std::env::var_os("RUNEWM_AGAIN").is_some()
}

impl Rune {
    /// Shows the gate and asks who it is. The service is at the other end of our standard input.
    pub fn begin_login(&mut self) -> std::io::Result<()> {
        let to = File::from(std::io::stdin().as_fd().try_clone_to_owned()?);
        let from = to.try_clone()?;
        let (hear, heard) = channel::channel();
        self.handle.insert_source(heard, |event, _, state| match event {
            channel::Event::Msg((OVER, _)) => {
                info!("the service is gone, and so are we");
                state.running = false;
            }
            channel::Event::Msg((number, word)) => state.gate_hears(number, word),
            channel::Event::Closed => {}
        }).map_err(|err| std::io::Error::other(err.to_string()))?;
        let tell = hear.clone();
        listen(from, move |line| {
            let Some(line) = line else {
                let _ = tell.send((OVER, Word::Gone));
                return false;
            };
            let word = line.split_once(' ').and_then(|(number, rest)| Some((number.parse().ok()?, Word::read(rest)?)));
            word.is_none_or(|word| tell.send(word).is_ok())
        });
        let last = known("last");
        // their own folders can't be read from here
        let faces = root().join("var/lib/AccountsService/icons");
        let look = &self.config.look;
        let mut gate = Gate::new(Why::Login, hear, Run::new(self.time(), look.gate.time as u32, look));
        gate.people = people::everybody(&root()).into_iter().map(|a| Person { picture: Some(faces.join(&a.name)).filter(|p| p.is_file()), name: a.name, says: a.says }).collect();
        if gate.people.is_empty() {
            // people from elsewhere, whom PAM asks for their name
            gate.people = vec![Person { says: "Who is there?".into(), ..Default::default() }];
        }
        let before = last.lines().find_map(|l| l.strip_prefix("user "));
        gate.who = gate.people.iter().position(|p| Some(p.name.as_str()) == before).unwrap_or(0);
        gate.desktops = Choice { all: people::desktops(&root()).into_iter().map(|d| (d.id, d.name)).collect(), at: 0 };
        self.login = Some(Login { to, usual: last.lines().filter_map(|l| l.strip_prefix("desktop ")?.rsplit_once(' ')).map(|(n, d)| (n.into(), d.into())).collect() });
        self.lock.on = true;
        self.cursor_away = true;
        self.lock.gate = Some(gate);
        self.usual_desktop();
        self.ask_guard(crate::gate::Door::Lock);
        self.fetch_faces();
        self.lines.profiles = Some(crate::profiles::start(self));
        self.queue_redraw();
        Ok(())
    }

    /// The one this person used last, or RuneWM.
    pub fn usual_desktop(&mut self) {
        let (Some(login), Some(gate)) = (&self.login, &mut self.lock.gate) else { return };
        let find = |id: &str| gate.desktops.all.iter().position(|(d, _)| d == id);
        let usual = gate.person().and_then(|p| find(login.usual.get(&p.name)?));
        gate.desktops.at = usual.or_else(|| find("runewm")).unwrap_or(0);
    }

    pub fn ask_service(&self, line: &str) -> std::io::Result<File> {
        let mut to = self.login.as_ref().ok_or(std::io::ErrorKind::NotConnected)?.to.try_clone()?;
        writeln!(to, "{line}")?;
        Ok(to)
    }

    /// The right password. The session gets ready while everything but the wallpaper goes away, and then the monitor is theirs.
    pub fn come_in(&mut self) {
        let (now, look) = (self.time(), self.config.look.clone());
        let Some(gate) = &mut self.lock.gate else { return };
        let number = gate.number();
        if gate.desktops.all.is_empty() {
            return self.gate_hears(number, Word::Back("There is no desktop on this computer".into()));
        }
        let start = format!("start {number} {}", gate.desktops.id());
        gate.open_up(Run::new(now, look.gate.time as u32, &look));
        let _ = self.ask_service(&start);
        let wait = if look.animations { Duration::from_millis((look.gate.time as f32 / look.speed) as u64) } else { Duration::ZERO };
        // and a moment for the last picture to arrive
        let _ = self.handle.insert_source(Timer::from_duration(wait + Duration::from_millis(50)), move |_, _, state| {
            if state.lock.gate.as_ref().is_some_and(|g| g.is_open() && g.number() == number) {
                let _ = state.ask_service(&format!("go {number}"));
            }
            TimeoutAction::Drop
        });
        self.queue_redraw();
    }

    /// What can be chosen, and what is on now.
    pub fn gate_modes(&mut self) {
        let Some(gate) = self.lock.gate.as_mut().filter(|g| g.why == Why::Login) else { return };
        let found = &self.profiles;
        gate.modes = Choice { all: found.all.iter().map(|p| (p.clone(), crate::profiles::says(p))).collect(), at: found.all.iter().position(|p| *p == found.now).unwrap_or(0) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whose_settings() {
        let all = settings("keyboard = de\n", "resolution = 1920x1080\nrefresh = 99.93\n", "theme = nord\nauto_login = ann\n auto_login=x\nrefresh = 60");
        let (config, wrong) = Config::parse(&all);
        assert!(wrong.is_empty(), "{wrong:?}");
        assert_eq!((config.screen.resolution, config.screen.refresh, config.screen.screen_off), (Some((1920, 1080)), Some(60.0), 10.0));
        assert!(config.start.is_empty() && config.keyboard == "de");
    }

    #[test]
    fn whose_picture() {
        let folder = std::env::temp_dir().join(format!("runewm-picture-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        // the smallest there is: one pixel
        std::fs::write(folder.join("a.ppm"), "P3 1 1 255 200 30 30\n").unwrap();
        let with = |more: &str| look_of(&Config::parse(&format!("wallpaper = {}\n{more}", folder.join("a.ppm").display())).0);
        let look = with("");
        assert!(look.starts_with("wallpaper = /etc/runewm/login-") && look.ends_with(".png\n") && look.lines().count() == 1, "{look}");
        assert_eq!(look, with(""), "the same picture has the same name");
        assert!(look != with("wallpaper_fit = tile") && with("wallpaper_as = picture").contains("wallpaper_as = picture"));
        // a lock screen with one of its own is what people see before they are in
        assert!(with("lock_wallpaper = aurora").contains("wallpaper = aurora\n") && !with("lock_wallpaper = aurora").contains("/etc"));
        assert_eq!(look_of(&Config::parse("wallpaper = /no/such.png").0), "");
        let copied = art::copy(&Config::parse(&format!("wallpaper = {}", folder.join("a.ppm").display())).0.look, (40, 30));
        std::fs::remove_dir_all(&folder).unwrap();
        // only where ImageMagick is installed
        if let Ok(png) = copied {
            assert_eq!((&png[..4], &png[16..24]), (b"\x89PNG".as_slice(), [0, 0, 0, 40, 0, 0, 0, 30].as_slice()));
        }
    }

    #[test]
    fn whose_keyboard() {
        assert_eq!(layout("KEYMAP=us\nXKBLAYOUT=us\nXKBMODEL=pc105\n", ""), "keyboard = us\n");
        assert_eq!(layout("XKBLAYOUT=\"de,us\"\nXKBVARIANT='nodeadkeys,'\nXKBOPTIONS=grp:alt_shift_toggle", ""), "keyboard = de(nodeadkeys),us\nkeyboard_options = grp:alt_shift_toggle\n");
        assert_eq!(layout("KEYMAP=de-latin1-nodeadkeys", ""), "keyboard = de\n");
        assert_eq!((layout("KEYMAP=uk", ""), layout("KEYMAP=dvorak", ""), layout("", "")), ("keyboard = gb\n".into(), String::new(), String::new()));
        let x11 = "Section \"InputClass\"\n  # Option \"XkbLayout\" \"no\"\n        Option \"XkbLayout\" \"fr\"\n  Option \"XkbVariant\" \"bepo\"\nEndSection\n";
        assert_eq!(layout("", x11), "keyboard = fr(bepo)\n");
    }
}
