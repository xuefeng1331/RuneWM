//! Looks through the folders for a picture, one folder at a time and only where somebody goes.

use std::{path::{Path, PathBuf}, sync::mpsc, time::{Duration, SystemTime}};

use crate::{art, canvas::Px, files::{home, home_folder}, lists::tidy, menu::{Kind, Menu}, panel::Panel, settings, state::Rune};

/// More than anybody looks through, and a folder can have a million files.
const MOST: usize = 3000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Want {
    Picture,
    Pictures,
    Folder,
}

pub struct Browse {
    /// the setting that gets what is chosen
    pub key: &'static str,
    pub want: Want,
    pub dir: PathBuf,
    pub places: Vec<(char, String, PathBuf)>,
    /// the folders in here, and the pictures
    pub inside: (Vec<PathBuf>, Vec<PathBuf>),
    /// the disk or the network gave no answer
    pub silent: bool,
    /// those that were clicked
    pub taken: Vec<String>,
}

impl Browse {
    pub fn new(key: &'static str, dir: Option<PathBuf>) -> Self {
        let want = match key { "picture" => Want::Pictures, "picture_folder" | "wallpaper_folder" => Want::Folder, _ => Want::Picture };
        let places = places();
        let usual = places.iter().find(|p| p.1 == "Pictures").map_or_else(home, |p| p.2.clone());
        let mut new = Self { key, want, dir: PathBuf::new(), places, inside: Default::default(), silent: false, taken: Vec::new() };
        new.go(dir.filter(|d| d.is_dir()).unwrap_or(usual));
        new
    }

    pub fn title(key: &str) -> &'static str {
        match key {
            "picture" => "Add pictures",
            "picture_folder" => "Add a folder",
            "wallpaper_folder" => "Choose a folder",
            _ => "Choose a picture",
        }
    }

    pub fn go(&mut self, dir: PathBuf) {
        let found = look(&dir);
        (self.dir, self.silent, self.inside) = (dir, found.is_none(), found.unwrap_or_default());
    }

    /// What the button says, and whether there is something to take.
    pub fn button(&self) -> Option<(String, bool)> {
        match (self.want, self.taken.len()) {
            (Want::Picture, _) => None,
            (Want::Pictures, 0) => Some(("+ Add".into(), false)),
            (Want::Pictures, n) => Some((format!("+ Add {n}"), true)),
            (Want::Folder, _) => Some((if self.key == "picture_folder" { "+ Add this folder" } else { "✓ Use this folder" }.into(), !self.silent)),
        }
    }

    pub fn turn(&mut self, file: &str) {
        match self.taken.iter().position(|t| t == file) {
            Some(i) => { self.taken.remove(i); }
            None => self.taken.push(file.into()),
        }
    }

    /// The way somebody would write it.
    pub fn here(&self) -> String {
        tidy(&self.dir, &home())
    }
}

fn places() -> Vec<(char, String, PathBuf)> {
    let own = [('\u{f072c}', "Desktop", "XDG_DESKTOP_DIR"), ('\u{f0219}', "Documents", "XDG_DOCUMENTS_DIR"), ('\u{f01da}', "Downloads", "XDG_DOWNLOAD_DIR"), ('\u{f02e9}', "Pictures", "XDG_PICTURES_DIR")];
    let mut all = vec![('\u{f02dc}', "Home".to_string(), home())];
    all.extend(own.into_iter().map(|(icon, name, which)| (icon, name.to_string(), home_folder(which, name))).filter(|(.., dir)| dir.is_dir()));
    // sticks and other disks
    let media = PathBuf::from("/run/media").join(std::env::var_os("USER").unwrap_or_default());
    let disks = std::fs::read_dir(media).into_iter().flatten().flatten().take(6).map(|d| ('\u{f02ca}', d.file_name().to_string_lossy().into_owned(), d.path()));
    all.extend(disks);
    all.push(('\u{f0379}', "Computer".into(), "/".into()));
    all
}

/// The folders and the pictures in a folder, if it answers in time.
fn look(dir: &Path) -> Option<(Vec<PathBuf>, Vec<PathBuf>)> {
    let (out, found) = mpsc::channel();
    let dir = dir.to_path_buf();
    std::thread::spawn(move || {
        let Ok(all) = std::fs::read_dir(&dir) else { return };
        let (mut folders, mut pictures): (Vec<PathBuf>, Vec<(SystemTime, PathBuf)>) = Default::default();
        for entry in all.flatten().filter(|e| !e.file_name().as_encoded_bytes().starts_with(b".")).take(4 * MOST) {
            let path = entry.path();
            // in the settings it has to be text
            if path.to_str().is_none() {
                continue;
            }
            if path.is_dir() {
                folders.push(path);
            } else if art::fits(&path) && path.extension().is_none_or(|e| e != "txt") {
                pictures.push((entry.metadata().and_then(|m| m.modified()).unwrap_or(SystemTime::UNIX_EPOCH), path));
            }
        }
        folders.sort_by_key(|f| f.to_string_lossy().to_lowercase());
        // the newest is most likely the one
        pictures.sort_by(|a, b| b.cmp(a));
        pictures.truncate(MOST);
        let _ = out.send((folders, pictures.into_iter().map(|(_, p)| p).collect()));
    });
    found.recv_timeout(Duration::from_millis(700)).ok()
}

impl Rune {
    /// Opens the window that looks for a picture, in front of the settings.
    pub fn browse(&mut self, key: &'static str) {
        // where the one it is now comes from; the picture of the account is a copy that lies somewhere else
        let now = settings::find(key).map(|s| self.config.value(s.key)).filter(|v| v.contains('/')).map(|v| crate::source::path(&v, &crate::config::Config::dir()));
        let dir = self.ui.browsed.clone().or_else(|| now.and_then(|p| Some(p.parent()?.to_path_buf())));
        self.ui.browses = Some(Browse::new(key, dir));
        if self.ui.menu.as_ref().is_some_and(|m| m.kind == Kind::Choose) {
            self.close_menu();
        }
        self.open_menu(Kind::Choose);
    }

    pub fn browser(&mut self, screen: Px, open: crate::motion::Run) -> Option<Menu> {
        let browse = self.ui.browses.take()?;
        let (look, title) = (&self.config.look, Browse::title(browse.key));
        let panel = Panel::browsing(&self.config, browse, Menu::less(screen, crate::frame::rim(look)));
        Some(Menu::choose(title, panel, look, screen, open))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_folder_at_a_time() {
        let dir = std::env::temp_dir().join(format!("runewm-browse-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("Inside/Deeper")).unwrap();
        for name in ["a.png", "b.txt", "c.mp4", ".hidden.png", "Inside/d.jpg"] {
            std::fs::write(dir.join(name), "x").unwrap();
        }
        let mut b = Browse::new("picture", Some(dir.clone()));
        assert_eq!(b.inside, (vec![dir.join("Inside")], vec![dir.join("a.png")]), "nothing from further down, and no other files");
        assert_eq!(b.button(), Some(("+ Add".into(), false)));
        ["x.png", "y.png", "x.png"].iter().for_each(|f| b.turn(f));
        assert_eq!((b.taken.len(), b.button()), (1, Some(("+ Add 1".into(), true))));
        b.go(dir.join("not there"));
        assert!(b.silent && b.inside.1.is_empty());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
