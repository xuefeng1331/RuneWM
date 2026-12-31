//! The folder behind the desktop. A thread of its own looks at it and does the work, so a slow disk never holds up a frame.

use std::{
    collections::HashMap,
    fs,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{Arc, mpsc},
    time::{Duration, SystemTime},
};

use smithay::{
    reexports::{
        calloop::channel,
        wayland_server::{Resource, protocol::wl_data_source::{self, WlDataSource}},
    },
    utils::{Logical, Point},
};

use crate::{apps, art, clips, config::Look, state::Rune, text::Grid, tray};

/// In the order they are sorted by kind.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum Kind { Home, Trash, Folder, App, Document, Text, Code, Picture, Music, Video, Archive, Other }

impl Kind {
    fn of(name: &str) -> Self {
        let (_, end) = name.rsplit_once('.').unwrap_or_default();
        match end.to_lowercase().as_str() {
            "pdf" | "doc" | "docx" | "odt" | "ods" | "odp" | "xls" | "xlsx" | "ppt" | "pptx" | "epub" | "rtf" | "csv" => Self::Document,
            "txt" | "md" | "log" | "org" | "tex" => Self::Text,
            "rs" | "py" | "c" | "h" | "cpp" | "js" | "ts" | "html" | "css" | "json" | "toml" | "yaml" | "yml" | "sh" | "fish" | "lua" | "java" | "go" | "qml" | "xml" | "conf" => Self::Code,
            end if art::PICTURES.contains(&end) => Self::Picture,
            "mp3" | "flac" | "ogg" | "opus" | "wav" | "m4a" | "aac" => Self::Music,
            "mp4" | "mkv" | "webm" | "mov" | "avi" => Self::Video,
            "zip" | "tar" | "gz" | "xz" | "zst" | "7z" | "rar" | "bz2" | "iso" | "deb" | "rpm" => Self::Archive,
            _ => Self::Other,
        }
    }

    /// What icon themes call it.
    fn icon(self) -> &'static str {
        match self {
            Self::Home => "user-home",
            Self::Trash => "user-trash",
            Self::Folder => "folder",
            Self::App => "application-x-executable",
            Self::Document => "x-office-document",
            Self::Text | Self::Other => "text-x-generic",
            Self::Code => "text-x-script",
            Self::Picture => "image-x-generic",
            Self::Music => "audio-x-generic",
            Self::Video => "video-x-generic",
            Self::Archive => "package-x-generic",
        }
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct File {
    pub path: PathBuf,
    /// as it is shown
    pub name: String,
    pub kind: Kind,
    pub size: u64,
    pub changed: Option<SystemTime>,
    /// how an app is started
    pub command: Option<String>,
    /// an app that came from somewhere else, and nobody has said yet that it may start
    pub strange: bool,
    /// there is something in the trash
    pub full: bool,
    /// as many pixels as asked for
    pub picture: Option<Arc<Vec<u8>>>,
}

impl File {
    /// What its place is remembered by.
    pub fn key(&self) -> String {
        match self.kind {
            Kind::Home => "/home".into(),
            Kind::Trash => "/trash".into(),
            _ => self.path.file_name().unwrap_or_default().to_string_lossy().into(),
        }
    }

    /// Whether it is one of the files in the folder, and not something of ours.
    pub fn real(&self) -> bool {
        !matches!(self.kind, Kind::Home | Kind::Trash)
    }
}

/// What the desktop needs to know.
/// Nobody writes more than this on a widget.
pub const LINES: usize = 200;

#[derive(Clone, PartialEq)]
pub struct Wanted {
    /// nothing if there are no icons
    pub folder: Option<PathBuf>,
    pub hidden: bool,
    pub home: bool,
    pub trash: bool,
    /// how big pictures of them have to be, in real pixels
    pub pictures: Option<i32>,
    pub terminal: String,
    pub notes: Option<PathBuf>,
    /// the list of what is to do
    pub tasks: Option<PathBuf>,
    /// a picture to make of letters, and how many of them
    pub art: Option<(Box<Look>, i32, i32)>,
}

#[derive(Clone, PartialEq, Default)]
pub struct Found {
    pub files: Vec<File>,
    pub notes: Vec<String>,
    pub tasks: Vec<String>,
    pub art: Option<Grid>,
}

pub enum Job {
    Trash(Vec<PathBuf>),
    /// moves them into a folder
    Into(Vec<PathBuf>, PathBuf),
    Rename(PathBuf, String),
    NewFolder,
    NewText,
    EmptyTrash,
    /// a strange app may start from now on
    Allow(PathBuf),
    /// a copy of this file
    Add(PathBuf),
    /// what a program says is on the clipboard
    Paste(Command),
    /// what an app says was dropped, into this folder or else onto this point of the desktop
    Take { list: fs::File, source: WlDataSource, to: Option<PathBuf>, at: Point<i32, Logical> },
}

pub enum Ask {
    Want(Box<Wanted>),
    Do(Job),
}

pub enum News {
    Found(Found),
    /// this is new, and waits for a name
    Made(PathBuf),
    /// files with these names are about to be found, and belong around this point
    Landed(Vec<String>, Point<i32, Logical>),
    Trouble(String),
}

pub fn start(state: &Rune) -> mpsc::Sender<Ask> {
    let (ask, asks) = mpsc::channel();
    let (out, news) = channel::channel();
    let added = state.handle.insert_source(news, |event, _, state| {
        if let channel::Event::Msg(news) = event {
            state.desk_news(news);
        }
    });
    if let Err(err) = added {
        tracing::warn!("no desktop: {err}");
    }
    std::thread::spawn(move || work(&asks, |news| out.send(news).is_ok()));
    ask
}

fn work(asks: &mpsc::Receiver<Ask>, say: impl Fn(News) -> bool) {
    let mut wanted: Option<Box<Wanted>> = None;
    let (mut shown, mut stamps, mut store, mut ticks) = (None, Vec::new(), Store::default(), 0u32);
    loop {
        let (mut look, mut made) = (false, None);
        match asks.recv_timeout(Duration::from_secs(if wanted.is_some() { 1 } else { 3600 })) {
            Ok(Ask::Want(new)) => (look, wanted) = (true, Some(new)),
            Ok(Ask::Do(job)) => {
                look = true;
                match job.run(wanted.as_ref().and_then(|w| w.folder.as_deref()), &say) {
                    Ok(new) => made = new,
                    Err(why) => if !say(News::Trouble(why)) { return },
                }
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => return,
        }
        let Some(wanted) = &wanted else { continue };
        let now = wanted.stamps();
        ticks += 1;
        // a file that grows doesn't change its folder, so now and then everything is looked at
        if look || now != stamps || ticks.is_multiple_of(20) {
            stamps = now;
            let found = wanted.look(&mut store);
            if shown.as_ref() != Some(&found) {
                shown = Some(found.clone());
                if !say(News::Found(found)) {
                    return;
                }
            }
        }
        if let Some(news) = made && !say(news) {
            return;
        }
    }
}

/// Pictures that were made before.
#[derive(Default)]
struct Store {
    /// by the file, when it changed, and the size
    #[allow(clippy::type_complexity)]
    icons: HashMap<(PathBuf, Option<SystemTime>, i32), Option<Arc<Vec<u8>>>>,
    art: Option<(art::Source, Option<Grid>)>,
}

fn changed(path: &Path) -> Option<SystemTime> {
    fs::metadata(path).and_then(|m| m.modified()).ok()
}

pub fn home() -> PathBuf {
    std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default()
}

/// Where the trash of the user's own disk is.
fn trash() -> PathBuf {
    std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).unwrap_or_else(|| home().join(".local/share")).join("Trash/files")
}

/// The folder the user has for the desktop, whatever it is called in their language.
pub fn usual_folder() -> PathBuf {
    home_folder("XDG_DESKTOP_DIR", "Desktop")
}

/// A folder of the user, which has another name in every language, or this one if nobody says.
pub fn home_folder(which: &str, usual: &str) -> PathBuf {
    let dirs = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).unwrap_or_else(|| home().join(".config")).join("user-dirs.dirs");
    let text = fs::read_to_string(dirs).unwrap_or_default();
    named_folder(&text, which, &home()).unwrap_or_else(|| home().join(usual))
}

fn named_folder(text: &str, which: &str, home: &Path) -> Option<PathBuf> {
    let line = text.lines().rev().find_map(|l| l.trim().strip_prefix(which)?.strip_prefix('='))?.trim_matches('"');
    let path = line.strip_prefix("$HOME").map_or(PathBuf::from(line), |rest| home.join(rest.trim_start_matches('/')));
    // the home folder itself stands for none at all
    (path.is_absolute() && path.components().ne(home.components())).then_some(path)
}

impl Wanted {
    fn stamps(&self) -> Vec<Option<SystemTime>> {
        let art = self.art.as_ref().map(|(look, ..)| art::file_of(look).into());
        [self.folder.clone(), self.trash.then(trash), self.notes.clone(), self.tasks.clone(), art].into_iter().flatten().map(|p| changed(&p)).collect()
    }

    fn look(&self, store: &mut Store) -> Found {
        let mut files = Vec::new();
        if let Some(folder) = &self.folder {
            let own = |path: PathBuf, name: &str, kind, full| File { path, name: name.into(), kind, size: 0, changed: None, command: None, strange: false, full, picture: None };
            if self.home {
                files.push(own(home(), "Home", Kind::Home, false));
            }
            if self.trash {
                files.push(own(trash(), "Trash", Kind::Trash, fs::read_dir(trash()).is_ok_and(|mut d| d.next().is_some())));
            }
            let mut real: Vec<File> = fs::read_dir(folder).into_iter().flatten().flatten().filter_map(|e| self.file(e.path())).take(1000).collect();
            real.sort_by_cached_key(|f| f.name.to_lowercase());
            files.extend(real);
        }
        if let Some(size) = self.pictures {
            let before = std::mem::take(&mut store.icons);
            for file in &mut files {
                let source = file.icon();
                let key = (source.clone().unwrap_or_default(), source.as_deref().and_then(changed), size);
                let made = store.icons.get(&key).or_else(|| before.get(&key)).cloned()
                    .unwrap_or_else(|| source.and_then(|s| tray::load(&s, size)).map(Arc::new));
                store.icons.insert(key, made.clone());
                file.picture = made;
            }
        }
        let lines = |path: &Option<PathBuf>| {
            let text = path.as_ref().and_then(|p| crate::source::load(p).ok()).unwrap_or_default();
            text.lines().take(LINES).map(String::from).collect()
        };
        let art = self.art.as_ref().and_then(|(look, cols, rows)| {
            let source = art::source(look, (*cols, *rows));
            if store.art.as_ref().is_none_or(|(old, _)| *old != source) {
                let made = art::picture(look, *cols, *rows).ok().and_then(|made| if let art::Made::Letters(g) = made { Some(g) } else { None });
                store.art = Some((source, made));
            }
            store.art.as_ref().and_then(|(_, made)| made.clone())
        });
        Found { files, notes: lines(&self.notes), tasks: lines(&self.tasks), art }
    }

    fn file(&self, path: PathBuf) -> Option<File> {
        let name = path.file_name()?.to_string_lossy().into_owned();
        if !self.hidden && (name.starts_with('.') || name.ends_with('~')) {
            return None;
        }
        // a link to nothing is still there
        let about = fs::metadata(&path).or_else(|_| fs::symlink_metadata(&path)).ok()?;
        let mut file = File {
            name: name.clone(), kind: if about.is_dir() { Kind::Folder } else { Kind::of(&name) }, size: about.len(), changed: about.modified().ok(),
            command: None, strange: false, full: false, picture: None, path,
        };
        if about.is_file() && let Some(plain) = name.strip_suffix(".desktop") {
            let app = crate::source::load(&file.path).ok().and_then(|text| apps::parse(&text, &self.terminal, apps::in_path));
            file.kind = Kind::App;
            file.name = app.as_ref().map_or(plain.into(), |a| a.name.clone());
            // one that is a link to an installed app is that app
            let installed = fs::canonicalize(&file.path).is_ok_and(|real| real.starts_with("/usr") || real.starts_with("/var/lib/flatpak"));
            file.strange = !installed && about.permissions().mode() & 0o111 == 0;
            file.command = app.map(|a| a.command);
        }
        Some(file)
    }
}

impl File {
    /// The picture that stands for it.
    fn icon(&self) -> Option<PathBuf> {
        let named = match self.kind {
            Kind::Picture => return Some(self.path.clone()),
            Kind::Trash if self.full => Some("user-trash-full".into()),
            Kind::App => crate::source::load(&self.path).ok().and_then(|t| Some(t.lines().find_map(|l| l.strip_prefix("Icon="))?.trim().to_string())),
            _ => None,
        };
        named.and_then(|n| tray::find(&n, None)).or_else(|| tray::find(self.kind.icon(), None))
    }
}

/// A name nothing in the folder has yet: `name.txt`, `name 2.txt`, and so on.
fn free(folder: &Path, name: &str) -> PathBuf {
    let (stem, end) = match name.rfind('.') {
        Some(dot) if dot > 0 => name.split_at(dot),
        _ => (name, ""),
    };
    let taken = |p: &PathBuf| fs::symlink_metadata(p).is_ok();
    std::iter::once(folder.join(name)).chain((2..).map(|n| folder.join(format!("{stem} {n}{end}")))).find(|p| !taken(p)).unwrap()
}

/// Copies files into a folder, next to what is there, and notes the names they have now. One that can't be copied doesn't stop the others.
fn copy(paths: Vec<PathBuf>, folder: &Path, names: &mut Vec<String>) -> Result<(), String> {
    let tell = |err: std::io::Error| err.to_string();
    fs::create_dir_all(folder).map_err(tell)?;
    let (real, mut done) = (fs::canonicalize(folder).map_err(tell)?, Ok(()));
    for path in paths {
        // or it would never end, with the whole disk if that is what it is
        let around = !path.is_symlink() && fs::canonicalize(&path).is_ok_and(|p| real.starts_with(p));
        let why = match path.file_name() {
            Some(name) if !around => {
                let to = free(folder, &name.to_string_lossy());
                let why = run("cp", &["-aT"], &[path, to.clone()]);
                // a folder may be there with all but one of its files
                if fs::symlink_metadata(&to).is_ok() {
                    names.push(to.file_name().unwrap_or_default().to_string_lossy().into_owned());
                }
                why
            }
            _ => Err(format!("{} can't go into itself", path.display())),
        };
        done = done.and(why);
    }
    done
}

/// Paths the way an app asked for them.
pub fn as_text(paths: &[PathBuf], kind: &str) -> String {
    if kind == URIS {
        return paths.iter().map(|p| uri(p) + "\r\n").collect();
    }
    paths.iter().map(|p| p.to_string_lossy()).collect::<Vec<_>>().join("\n")
}

/// Runs a program to its end, with what it has to say if it didn't work.
fn run(program: &str, args: &[&str], paths: &[PathBuf]) -> Result<(), String> {
    let done = Command::new(program).args(args).arg("--").args(paths).stdin(Stdio::null()).stdout(Stdio::null()).output().map_err(|err| format!("{program}: {err}"))?;
    let why = String::from_utf8_lossy(&done.stderr);
    if done.status.success() { Ok(()) } else { Err(why.lines().next().unwrap_or("it didn't work").into()) }
}

/// Deletes what is in the trash for good. Only in this one, which is what its icon shows; other drives have their own.
fn empty(files: &Path) -> std::io::Result<()> {
    for folder in [files.to_path_buf(), files.with_file_name("info")] {
        for entry in fs::read_dir(&folder).into_iter().flatten().flatten() {
            // a link goes, but never what it leads to
            if entry.file_type()?.is_dir() { fs::remove_dir_all(entry.path())? } else { fs::remove_file(entry.path())? }
        }
    }
    Ok(())
}

/// What a list of files is called.
pub const URIS: &str = "text/uri-list";

/// The files in a list like `file:///home/me/a%20picture.png`.
pub fn listed(text: &str) -> Vec<PathBuf> {
    let plain = |uri: &str| {
        let (mut out, bytes) = (Vec::new(), uri.as_bytes());
        let mut i = 0;
        while i < bytes.len() {
            let hex = (bytes[i] == b'%').then(|| u8::from_str_radix(uri.get(i + 1..i + 3)?, 16).ok()).flatten();
            out.push(hex.unwrap_or(bytes[i]));
            i += if hex.is_some() { 3 } else { 1 };
        }
        PathBuf::from(<std::ffi::OsString as std::os::unix::ffi::OsStringExt>::from_vec(out))
    };
    text.lines().filter_map(|l| l.trim().strip_prefix("file://")).map(|l| plain(&l[l.find('/').unwrap_or(0)..])).filter(|p| p.is_absolute()).collect()
}

/// The other way around.
pub fn uri(path: &Path) -> String {
    let safe = |b: &u8| b.is_ascii_alphanumeric() || b"/-_.~".contains(b);
    path.as_os_str().as_encoded_bytes().iter().fold(String::from("file://"), |s, b| if safe(b) { s + &(*b as char).to_string() } else { s + &format!("%{b:02X}") })
}

impl Job {
    fn run(self, folder: Option<&Path>, say: &impl Fn(News) -> bool) -> Result<Option<News>, String> {
        let tell = |err: std::io::Error| err.to_string();
        let folder = folder.ok_or("there are no icons");
        match self {
            Self::Trash(paths) => run("gio", &["trash"], &paths)?,
            Self::EmptyTrash => empty(&trash()).map_err(tell)?,
            Self::Into(paths, to) => for path in paths {
                let name = path.file_name().unwrap_or_default().to_string_lossy();
                run("mv", &["-nT"], &[path.clone(), free(&to, &name)])?;
            },
            Self::Rename(path, name) => {
                let name = name.trim();
                if name.is_empty() || name.contains('/') || [".", ".."].contains(&name) {
                    return Err(format!("{name:?} can't be a name"));
                }
                let to = path.with_file_name(name);
                if to != path && fs::symlink_metadata(&to).is_ok() {
                    return Err(format!("there is a {name:?} already"));
                }
                fs::rename(&path, to).map_err(tell)?;
            }
            Self::NewFolder => {
                let path = free(folder?, "New folder");
                fs::create_dir_all(&path).map_err(tell)?;
                return Ok(Some(News::Made(path)));
            }
            Self::NewText => {
                let path = free(folder?, "New text.txt");
                fs::File::create_new(&path).map_err(tell)?;
                return Ok(Some(News::Made(path)));
            }
            Self::Allow(path) => {
                let mode = fs::metadata(&path).map_err(tell)?.permissions().mode();
                fs::set_permissions(&path, fs::Permissions::from_mode(mode | 0o100)).map_err(tell)?;
            }
            Self::Add(path) => {
                let to = free(folder?, &path.file_name().unwrap_or_default().to_string_lossy());
                fs::create_dir_all(folder?).map_err(tell)?;
                fs::copy(&path, &to).map_err(tell)?;
                fs::set_permissions(&to, fs::Permissions::from_mode(0o755)).map_err(tell)?;
            }
            Self::Paste(mut command) => {
                let said = command.output().map_err(|err| format!("wl-paste: {err}"))?;
                let paths = listed(&String::from_utf8_lossy(&said.stdout));
                if paths.is_empty() {
                    return Err("no files were copied".into());
                }
                copy(paths, folder?, &mut Vec::new())?;
            }
            Self::Take { list, source, to, at } => {
                let said = clips::drain(list, clips::LONGEST, Duration::from_secs(5)).ok_or("the app didn't say which files".into());
                let mut names = Vec::new();
                let done = said.and_then(|said| {
                    let paths = listed(&String::from_utf8_lossy(&said));
                    if paths.is_empty() {
                        return Err("there is no file in it, only an address".into());
                    }
                    let to = to.as_deref().map_or(folder, Ok)?;
                    // whoever drops a file where it is doesn't want a second one
                    let there = |p: &PathBuf| p.parent().is_some_and(|a| fs::canonicalize(a).is_ok_and(|a| fs::canonicalize(to).is_ok_and(|b| a == b)));
                    copy(paths.into_iter().filter(|p| !there(p)).collect(), to, &mut names)
                });
                // the app may throw away what it had unpacked for this
                match &done {
                    Err(_) if names.is_empty() => source.cancelled(),
                    _ if source.version() >= wl_data_source::EVT_DND_FINISHED_SINCE => source.dnd_finished(),
                    _ => {}
                }
                // before they are found, or they would get a place like any other
                if to.is_none() {
                    say(News::Landed(names, at));
                }
                done?;
            }
        }
        Ok(None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folders_and_names() {
        let home = Path::new("/home/me");
        let named = |text| named_folder(text, "XDG_DESKTOP_DIR", home);
        assert_eq!(named("XDG_DESKTOP_DIR=\"$HOME/Schreibtisch\"\n"), Some("/home/me/Schreibtisch".into()));
        assert_eq!(named("XDG_DESKTOP_DIR=\"/data/desk\""), Some("/data/desk".into()));
        for none in ["", "XDG_DESKTOP_DIR=\"$HOME/\"", "XDG_DESKTOP_DIR=\"$HOME\"", "XDG_DESKTOP_DIR=\"desk\"", "#XDG_DESKTOP_DIR=\"/x\""] {
            assert_eq!(named(none), None, "{none}");
        }
        assert_eq!(named_folder("XDG_PICTURES_DIR=\"$HOME/Bilder\"\nXDG_DESKTOP_DIR=\"$HOME/x\"", "XDG_PICTURES_DIR", home), Some("/home/me/Bilder".into()));
        let odd = Path::new("/a b/ü%20#?.png");
        assert_eq!(uri(odd), "file:///a%20b/%C3%BC%2520%23%3F.png");
        assert_eq!(listed(&format!("copy\r\n{}\r\nfile://host/x%\nhttp://a/b\nfile://", uri(odd))), [odd, Path::new("/x%")]);
    }

    #[test]
    fn work_in_the_folder() {
        let dir = std::env::temp_dir().join(format!("runewm-files-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let go = |job: Job| job.run(Some(&dir), &|_| true).map(|news| match news {
            Some(News::Made(path)) => Some(path),
            _ => None,
        });
        // the folder itself may not be there yet
        assert_eq!(go(Job::NewFolder), Ok(Some(dir.join("New folder"))));
        assert_eq!(go(Job::NewFolder), Ok(Some(dir.join("New folder 2"))));
        assert_eq!(go(Job::NewText), Ok(Some(dir.join("New text.txt"))));
        assert_eq!(go(Job::NewText), Ok(Some(dir.join("New text 2.txt"))));
        for bad in ["", " ", "a/b", "..", "New folder"] {
            assert!(go(Job::Rename(dir.join("New text.txt"), bad.into())).is_err(), "{bad:?}");
        }
        assert_eq!(go(Job::Rename(dir.join("New text.txt"), "-n *.txt".into())), Ok(None));
        // nothing is ever written over
        fs::write(dir.join("New folder/-n *.txt"), "old").unwrap();
        assert_eq!(go(Job::Into(vec![dir.join("-n *.txt")], dir.join("New folder"))), Ok(None));
        assert_eq!(fs::read_to_string(dir.join("New folder/-n *.txt")).unwrap(), "old");
        assert!(dir.join("New folder/-n * 2.txt").exists() && !dir.join("-n *.txt").exists());
        // and files that are dropped here are copies
        let into = |paths: &[&str], to: &str| {
            let mut names = Vec::new();
            let done = copy(paths.iter().map(|p| dir.join(p)).collect(), &dir.join(to), &mut names);
            (names, done.is_ok())
        };
        // one that is missing doesn't stop the others
        assert_eq!(into(&["New folder/-n *.txt", "missing", "New text 2.txt"], ""), (vec!["-n *.txt".into(), "New text 2 2.txt".into()], false));
        // nor does a folder go into itself or into one of its own, least of all the whole disk
        for (what, to) in [("New folder", "New folder"), ("New folder", "New folder/deep"), ("/", ""), ("New folder/..", "New folder")] {
            assert_eq!(into(&[what], to), (Vec::new(), false), "{what} {to}");
        }
        assert!(!dir.join("New folder/New folder").exists());
        fs::remove_dir(dir.join("New folder/deep")).unwrap();
        // a link to the folder is only a link, and a folder that isn't there yet is made
        std::os::unix::fs::symlink(&dir, dir.join("up")).unwrap();
        assert_eq!(into(&["up"], "made/new"), (vec!["up".into()], true));
        assert!(dir.join("made/new/up").is_symlink());
        fs::remove_file(dir.join("up")).unwrap();
        fs::remove_dir_all(dir.join("made")).unwrap();
        assert_eq!(fs::read_to_string(dir.join("-n *.txt")).unwrap(), "old");
        assert!(dir.join("New folder/-n *.txt").exists());
        fs::remove_file(dir.join("-n *.txt")).unwrap();
        // a folder doesn't go into itself
        assert!(go(Job::Into(vec![dir.join("New folder")], dir.join("New folder"))).is_err());

        // the trash is emptied, and what a link in it leads to stays
        let trash = dir.join("Trash/files");
        fs::create_dir_all(trash.join("folder/deep")).unwrap();
        fs::create_dir_all(dir.join("Trash/info")).unwrap();
        fs::write(dir.join("Trash/info/folder.trashinfo"), "").unwrap();
        std::os::unix::fs::symlink(dir.join("New folder"), trash.join("link")).unwrap();
        empty(&trash).unwrap();
        assert!(fs::read_dir(&trash).unwrap().next().is_none() && fs::read_dir(dir.join("Trash/info")).unwrap().next().is_none());
        assert!(dir.join("New folder/-n *.txt").exists() && empty(Path::new("/nowhere/files")).is_ok());

        fs::write(dir.join("evil.desktop"), "[Desktop Entry]\nType=Application\nName=Nice\nExec=sh -c true\n").unwrap();
        fs::write(dir.join(".secret"), "").unwrap();
        let mut wanted = Wanted { folder: Some(dir.clone()), hidden: false, home: true, trash: false, pictures: None, terminal: "kitty".into(), notes: None, tasks: None, art: None };
        let find = |w: &Wanted, name: &str| w.look(&mut Store::default()).files.into_iter().find(|f| f.name == name);
        let nice = find(&wanted, "Nice").unwrap();
        assert!(nice.strange && nice.kind == Kind::App && nice.command.as_deref() == Some("sh -c true"), "{nice:?}");
        go(Job::Allow(nice.path)).unwrap();
        assert!(!find(&wanted, "Nice").unwrap().strange && find(&wanted, ".secret").is_none() && find(&wanted, "Home").is_some());
        wanted.hidden = true;
        assert!(find(&wanted, ".secret").is_some());
        fs::remove_dir_all(&dir).unwrap();
    }
}
