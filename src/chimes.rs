//! Small sounds for things that happen. Which ones is up to the user, and none of them plays unless it was picked.

use std::{path::{Path, PathBuf}, time::Duration};

use crate::{apps::in_path, state::Rune};

#[derive(Clone, Debug, PartialEq)]
pub struct Chimes {
    pub note: String,
    pub warning: String,
    pub shot: String,
    pub volume: String,
    pub welcome: String,
    /// percent
    pub loud: i32,
}

impl Default for Chimes {
    fn default() -> Self {
        let off = || OFF.to_string();
        Self { note: off(), warning: off(), shot: off(), volume: off(), welcome: off(), loud: 60 }
    }
}

pub const OFF: &str = "off";
const ENDINGS: [&str; 6] = ["oga", "ogg", "wav", "flac", "mp3", "opus"];
/// Many at once are one sound.
const PAUSE: Duration = Duration::from_millis(120);

/// The user's own come first.
fn folders() -> [PathBuf; 2] {
    let data = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).unwrap_or_else(|| crate::files::home().join(".local/share"));
    [data.join("sounds"), "/usr/share/sounds/freedesktop/stereo".into()]
}

fn is_sound(path: &Path) -> bool {
    path.extension().and_then(|e| e.to_str()).is_some_and(|e| ENDINGS.contains(&e.to_lowercase().as_str()))
}

/// The names of all sounds that are there.
pub fn all() -> Vec<String> {
    let mut all: Vec<String> = Vec::new();
    for folder in folders() {
        let mut here: Vec<String> = std::fs::read_dir(folder).into_iter().flatten().flatten().map(|e| e.path())
            .filter(|p| is_sound(p) && p.is_file())
            .filter_map(|p| Some(p.file_stem()?.to_str()?.to_string()))
            // left, right and the like are for testing speakers
            .filter(|n| !n.starts_with("audio-channel") && n != "audio-test-signal" && !all.contains(n)).collect();
        here.sort();
        all.append(&mut here);
    }
    all
}

/// The file a name from the settings stands for.
fn file(name: &str) -> Option<PathBuf> {
    if name.is_empty() || name == OFF {
        return None;
    }
    if name.contains('/') {
        let path = name.strip_prefix("~/").map_or(PathBuf::from(name), |rest| crate::files::home().join(rest));
        return Some(path).filter(|p| p.is_file());
    }
    folders().iter().flat_map(|f| ENDINGS.map(|e| f.join(format!("{name}.{e}")))).find(|p| p.is_file())
}

/// Whether there is such a sound, for the settings.
pub fn is_there(name: &str) -> bool {
    name.is_empty() || name == OFF || file(name).is_some()
}

impl Chimes {
    /// What a shell has to do to play it; nothing if it is off or gone.
    pub fn command(&self, name: &str) -> Option<String> {
        let file = file(name)?;
        let file = crate::input::quoted(&file.to_string_lossy());
        let loud = self.loud as f32 / 100.0;
        if in_path("pw-play") {
            return Some(format!("pw-play --volume={loud:.2} {file}"));
        }
        in_path("paplay").then(|| format!("paplay --volume={} {file}", (loud * 65536.0) as i32))
    }

    fn each(&self) -> [&String; 5] {
        [&self.note, &self.warning, &self.shot, &self.volume, &self.welcome]
    }
}

impl Rune {
    pub fn chime(&mut self, which: impl Fn(&Chimes) -> &String) {
        let now = self.time();
        if let Some(command) = self.config.chimes.command(which(&self.config.chimes)).filter(|_| self.chimed.is_none_or(|last| now.saturating_sub(last) >= PAUSE)) {
            self.chimed = Some(now);
            self.spawn(&format!("exec {command}"));
        }
    }

    /// Lets the user hear what was just picked.
    pub fn try_chimes(&mut self, old: &Chimes) {
        let new = self.config.chimes.clone();
        // louder or quieter: any of them will do
        let louder = new.loud != old.loud;
        let picked = new.each().into_iter().zip(old.each()).filter(|(new, old)| new != old || louder).find_map(|(name, _)| new.command(name));
        if let Some(command) = picked {
            self.spawn(&format!("exec {command}"));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_and_files() {
        assert!(is_there("off") && is_there("") && !is_there("no such sound") && !is_there("/no/such/file.wav"));
        assert!(is_sound(Path::new("a/b.OGA")) && !is_sound(Path::new("index.theme")) && !is_sound(Path::new("oga")));
        let none = Chimes::default();
        assert!(none.each().iter().all(|n| none.command(n).is_none()), "nothing makes a noise by itself");
    }
}
