//! What there is on this computer to pick from in the settings: a value, and what to call it.

use std::{collections::HashSet, path::{Path, PathBuf}, time::Duration};

use crate::{
    config::{BROWSERS, Config, FILES, LOCKS, TERMINALS, installed},
    settings::List,
};

pub type Choices = Vec<(String, String)>;

const OPTIONS: &[(&str, &str)] = &[
    ("", "none"),
    ("caps:escape", "Caps Lock is another Esc"),
    ("ctrl:nocaps", "Caps Lock is another Ctrl"),
    ("caps:swapescape", "Caps Lock and Esc change places"),
    ("caps:none", "Caps Lock does nothing"),
    ("compose:ralt", "Right Alt writes special letters (Compose)"),
    ("grp:alt_shift_toggle", "Alt+Shift changes the layout"),
    ("grp:ctrl_shift_toggle", "Ctrl+Shift changes the layout"),
    ("grp:caps_toggle", "Caps Lock changes the layout"),
    ("grp:ralt_toggle", "Right Alt changes the layout"),
];

/// The same, but a disk that has gone to sleep or a network that is gone doesn't stop the desktop. `own` is what `picture_folder` says.
pub fn find(list: List, own: &[String]) -> Option<Choices> {
    if !matches!(list, List::Pictures | List::Locked | List::Folders) {
        return Some(look(list, &[]));
    }
    let own: Vec<PathBuf> = own.iter().map(|f| crate::source::path(f, &Config::dir())).collect();
    let (out, found) = std::sync::mpsc::channel();
    std::thread::spawn(move || out.send(look(list, &own)));
    found.recv_timeout(Duration::from_millis(700)).ok()
}

/// Everything of a kind. Fonts and sound devices come from elsewhere.
fn look(list: List, own: &[PathBuf]) -> Choices {
    let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
    let programs = |all: &[&str]| all.iter().filter(|p| installed(p)).map(|p| (p.to_string(), p.to_string())).collect();
    match list {
        List::Terminals => programs(TERMINALS),
        List::Files => programs(FILES),
        List::Browsers => programs(BROWSERS),
        List::Locks => std::iter::once(("own".into(), "RuneWM's own".into())).chain(programs(&LOCKS[1..])).collect(),
        List::KeyOptions => OPTIONS.iter().map(|(v, l)| (v.to_string(), l.to_string())).collect(),
        List::Layouts => layouts(&std::fs::read_to_string("/usr/share/X11/xkb/rules/evdev.lst").unwrap_or_default()),
        List::Cursors => {
            let own = std::env::var("XCURSOR_PATH").unwrap_or_default();
            let mut dirs: Vec<PathBuf> = std::env::split_paths(&own).filter(|p| p.is_absolute()).collect();
            if dirs.is_empty() {
                dirs = vec![home.join(".local/share/icons"), home.join(".icons"), "/usr/share/icons".into()];
            }
            let mut all: Vec<String> = dirs.iter().flat_map(|d| entries(d)).filter(|p| p.join("cursors").is_dir()).filter_map(|p| name(&p)).collect();
            all.sort_by_key(|n| n.to_lowercase());
            all.dedup();
            all.into_iter().map(|n| (n.clone(), n)).collect()
        }
        List::Pictures => {
            let drawn = crate::art::OWN.map(|n| (n.to_string(), n.to_string()));
            // those of the user first, and the folders they named themselves before all others
            let mut found = files(own, crate::art::fits, 4);
            found.extend(files(&[pictures(), Config::dir()], crate::art::fits, 3));
            found.extend(files(&["/usr/share/backgrounds".into(), "/usr/share/wallpapers".into()], crate::art::fits, 3));
            let found = once(found);
            drawn.into_iter().chain(found.into_iter().map(|p| (tidy(&p, &home), name(&p).unwrap_or_default()))).collect()
        }
        List::Folders => {
            let mut found = files(own, crate::art::fits, 4);
            found.extend(files(&[pictures(), home.join("Wallpapers"), home.join("Downloads"), Config::dir(), "/usr/share/backgrounds".into(), "/usr/share/wallpapers".into()], crate::art::fits, 3));
            let mut count: Vec<(PathBuf, usize)> = Vec::new();
            let found = once(found);
            for folder in found.iter().filter_map(|p| p.parent()) {
                match count.iter_mut().find(|(f, _)| f == folder) {
                    Some((_, n)) => *n += 1,
                    None => count.push((folder.into(), 1)),
                }
            }
            count.into_iter().map(|(f, n)| { let path = tidy(&f, &home); (path.clone(), format!("{path}  ({n} {})", if n == 1 { "picture" } else { "pictures" })) }).collect()
        }
        List::Locked => std::iter::once(("same".to_string(), "the one you have".to_string())).chain(look(List::Pictures, own)).collect(),
        List::Shaders => {
            let found = files(&[Config::dir()], |p| p.extension().is_some_and(|e| e == "frag" || e == "glsl"), 3);
            std::iter::once((String::new(), "none".into())).chain(found.into_iter().map(|p| (tidy(&p, &home), name(&p).unwrap_or_default()))).collect()
        }
        List::Sounds => std::iter::once("off".into()).chain(crate::chimes::all()).map(|n: String| (n.clone(), n.replace(['-', '_'], " "))).collect(),
        List::Fonts | List::Themes | List::Speakers | List::Microphones => Vec::new(),
    }
}

fn entries(dir: &Path) -> Vec<PathBuf> {
    std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).collect()
}

fn name(path: &Path) -> Option<String> {
    Some(path.file_name()?.to_str()?.to_string())
}

/// The way somebody would write it.
fn tidy(path: &Path, home: &Path) -> String {
    path.strip_prefix(home).map_or(path.display().to_string(), |rest| format!("~/{}", rest.display()))
}

/// Folders can lie in each other, and nothing has to be there twice.
fn once(mut all: Vec<PathBuf>) -> Vec<PathBuf> {
    let mut seen = HashSet::new();
    all.retain(|p| seen.insert(p.clone()));
    all
}

/// Where this system keeps pictures, which has another name in every language.
fn pictures() -> PathBuf {
    crate::files::home_folder("XDG_PICTURES_DIR", "Pictures")
}

/// Files that fit, a few folders deep.
fn files(dirs: &[PathBuf], fits: impl Fn(&Path) -> bool, deep: usize) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut todo: Vec<(PathBuf, usize)> = dirs.iter().map(|d| (d.clone(), deep)).collect();
    // shortcut: at most 12000 places and 1000 files, a list for more needs its own window
    let mut looks = 12000;
    while let Some((dir, deep)) = todo.pop() {
        for path in entries(&dir) {
            looks -= 1;
            if looks == 0 || found.len() >= 1000 {
                break;
            }
            // folders behind a link can go in circles
            if path.is_dir() {
                if deep > 1 && !path.is_symlink() {
                    todo.push((path, deep - 1));
                }
            } else if fits(&path) && path.to_str().is_some() {
                found.push(path);
            }
        }
        if looks <= 0 {
            break;
        }
    }
    found.sort_by_key(|p| name(p).unwrap_or_default().to_lowercase());
    found
}

/// The keyboard layouts out of XKB's own list.
fn layouts(text: &str) -> Choices {
    let mut all: Choices = text.lines().skip_while(|l| !l.starts_with("! layout")).skip(1).take_while(|l| !l.starts_with('!'))
        .filter_map(|l| l.trim().split_once(char::is_whitespace)).filter(|(code, _)| *code != "custom")
        .map(|(code, name)| (code.to_string(), format!("{}  ({code})", name.trim()))).collect();
    all.sort_by(|a, b| a.1.cmp(&b.1));
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_things() {
        assert_eq!(layouts("! model\n  pc86  Generic\n! layout\n  vn              Vietnamese\n  us              English (US)\n  custom  Own\n\n! variant\n  chr us: Cherokee\n"),
            [("us".to_string(), "English (US)  (us)".to_string()), ("vn".into(), "Vietnamese  (vn)".into())]);
        let dir = std::env::temp_dir().join(format!("runewm-lists-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("a/b/c")).unwrap();
        for f in ["Two.PNG", "a/one.jpg", "a/b/c/too deep.png", "no.pdf"] {
            std::fs::write(dir.join(f), "").unwrap();
        }
        // a circle ends somewhere
        std::os::unix::fs::symlink(&dir, dir.join("a/again")).unwrap();
        assert_eq!(files(&[dir.clone(), "/nowhere".into()], crate::art::fits, 3), [dir.join("a/one.jpg"), dir.join("Two.PNG")]);
        assert_eq!(tidy(&dir.join("x.png"), &dir), "~/x.png");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
