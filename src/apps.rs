//! The installed apps, from their .desktop files.

use std::{
    collections::HashSet,
    env,
    path::{Path, PathBuf},
};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct App {
    /// com.example.App, the name of its entry
    pub id: String,
    pub name: String,
    pub file: PathBuf,
    /// ready for `sh -c`
    pub command: String,
    /// other words it can be found by, lower case
    pub(crate) words: String,
    /// what it is, in a few words
    pub note: String,
    pub icon: String,
    pub categories: String,
    /// what its windows call themselves, if that is something else
    pub class: String,
    /// what else it can do: a name and a command
    pub more: Vec<(String, String)>,
}

/// Every app that wants to be in a menu, by name.
pub fn installed(terminal: &str) -> Vec<App> {
    let home = env::var_os("HOME").map(PathBuf::from).unwrap_or_default();
    let mine = env::var_os("XDG_DATA_HOME").map(PathBuf::from).unwrap_or_else(|| home.join(".local/share"));
    let shared = env::var("XDG_DATA_DIRS").ok().filter(|s| !s.is_empty()).unwrap_or("/usr/local/share:/usr/share".into());
    let mut seen = HashSet::new();
    let mut apps = Vec::new();
    for dir in std::iter::once(mine).chain(env::split_paths(&shared)) {
        let root = dir.join("applications");
        let mut todo = vec![root.clone()];
        while let Some(dir) = todo.pop() {
            for path in std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()) {
                if path.is_dir() {
                    todo.push(path);
                } else if path.extension().is_some_and(|e| e == "desktop")
                    // the user's own copy of an entry hides the system's
                    && seen.insert(path.strip_prefix(&root).unwrap_or(&path).to_string_lossy().replace('/', "-"))
                    && let Ok(text) = crate::source::load(&path)
                    && let Some(mut app) = parse(&text, terminal, in_path)
                {
                    app.id = path.file_stem().unwrap_or_default().to_string_lossy().into();
                    app.file = path;
                    apps.push(app);
                }
            }
        }
    }
    apps.sort_by_cached_key(|a| a.name.to_lowercase());
    apps
}

/// The programs a command only goes through.
const HELPERS: [&str; 9] = ["sh", "bash", "env", "systemctl", "flatpak", "gtk-launch", "dex", "python3", "exec"];

/// What the entries in this folder start at login, but for what the user starts already.
pub fn asked_to_start(folder: &Path, terminal: &str, already: &[String], exists: impl Fn(&str) -> bool) -> Vec<String> {
    let bare = |command: &str| command.replace(['"', '\''], "");
    let program = |command: &str| bare(command).split_whitespace().next().map(|p| p.rsplit('/').next().unwrap_or(p).to_string()).unwrap_or_default();
    let mut files: Vec<PathBuf> = std::fs::read_dir(folder).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "desktop")).collect();
    files.sort();
    files.iter().filter_map(|path| {
        let text = crate::source::load(path).ok()?;
        // these entries are not for menus, and some say so
        let text: String = text.lines().filter(|l| !l.trim_start().starts_with("NoDisplay")).flat_map(|l| [l, "\n"]).collect();
        let off = text.lines().any(|l| l.replace(' ', "").eq_ignore_ascii_case("X-GNOME-Autostart-enabled=false"));
        let command = parse(&text, terminal, &exists).filter(|_| !off)?.command;
        let same = |other: &String| bare(other) == bare(&command) || program(other) == program(&command) && !HELPERS.contains(&program(&command).as_str());
        (!already.iter().any(same)).then_some(command)
    }).collect()
}

pub fn in_path(program: &str) -> bool {
    let found = |p: &Path| p.is_file();
    if program.contains('/') {
        return found(Path::new(program));
    }
    env::var_os("PATH").is_some_and(|path| env::split_paths(&path).any(|dir| found(&dir.join(program))))
}

pub fn parse(text: &str, terminal: &str, exists: impl Fn(&str) -> bool) -> Option<App> {
    let entry = text.lines().map(str::trim).skip_while(|l| *l != "[Desktop Entry]").skip(1).take_while(|l| !l.starts_with('['));
    let fields: Vec<(&str, &str)> = entry.filter_map(|l| l.split_once('=')).map(|(k, v)| (k.trim(), v.trim())).collect();
    let get = |key: &str| fields.iter().find(|(k, _)| *k == key).map(|(_, v)| *v);
    let on = |key| get(key) == Some("true");
    let listed = |key| get(key).map(|v| v.split(';').any(|d| d == "RuneWM"));
    if get("Type") != Some("Application") || on("NoDisplay") || on("Hidden")
        || listed("OnlyShowIn") == Some(false) || listed("NotShowIn") == Some(true)
        || get("TryExec").is_some_and(|p| !exists(p))
    {
        return None;
    }
    let name = unescape(get("Name")?);
    let ready = |exec: &str| {
        let mut command = without_codes(&unescape(exec));
        if on("Terminal") {
            command = format!("{terminal} -e {command}");
        }
        if let Some(dir) = get("Path").filter(|d| !d.is_empty()) {
            command = format!("cd '{}' && {command}", unescape(dir).replace('\'', r"'\''"));
        }
        command
    };
    let command = ready(get("Exec")?);
    let more = get("Actions").unwrap_or_default().split(';').filter(|a| !a.is_empty()).filter_map(|action| {
        let title = format!("[Desktop Action {action}]");
        let lines = || text.lines().map(str::trim).skip_while(|l| *l != title).skip(1).take_while(|l| !l.starts_with('['));
        let get = |key: &str| lines().filter_map(|l| l.split_once('=')).find(|(k, _)| k.trim() == key).map(|(_, v)| v.trim());
        Some((unescape(get("Name")?), ready(get("Exec")?)))
    }).collect();
    let words = ["GenericName", "Keywords", "Exec"].iter().filter_map(|k| get(k)).collect::<Vec<_>>().join(" ").to_lowercase();
    let note = unescape(get("GenericName").filter(|n| !n.is_empty()).or(get("Comment")).unwrap_or_default());
    (!name.trim().is_empty() && !command.trim().is_empty()).then(|| App {
        name, command, words, note, more, icon: unescape(get("Icon").unwrap_or_default()), categories: get("Categories").unwrap_or_default().into(), class: get("StartupWMClass").unwrap_or_default().into(), ..App::default()
    })
}

/// The escapes every value in a .desktop file may have.
fn unescape(value: &str) -> String {
    let mut out = String::new();
    let mut chars = value.chars();
    while let Some(c) = chars.next() {
        match (c, c == '\\') {
            (_, true) => match chars.next() {
                Some('s') => out.push(' '),
                Some('n' | 'r') => out.push('\n'),
                Some('t') => out.push('\t'),
                Some('\\') => out.push('\\'),
                Some(other) => out.extend(['\\', other]),
                None => out.push('\\'),
            },
            _ => out.push(c),
        }
    }
    out
}

/// Drops the places for files and icons; the quoting that is left means the same to the shell.
fn without_codes(exec: &str) -> String {
    let mut out = String::new();
    let mut chars = exec.chars();
    while let Some(c) = chars.next() {
        match c {
            '%' => out.extend(chars.next().filter(|c| *c == '%')),
            _ => out.push(c),
        }
    }
    out.trim().to_string()
}

/// How well an app fits what was typed; lower is better, none is no match.
pub fn rank(name: &str, words: &str, query: &str) -> Option<u8> {
    let (name, query) = (name.to_lowercase(), query.trim().to_lowercase());
    if name.starts_with(&query) {
        Some(0)
    } else if name.split(|c: char| !c.is_alphanumeric()).any(|w| w.starts_with(&query)) {
        Some(1)
    } else if name.contains(&query) {
        Some(2)
    } else if words.contains(&query) {
        Some(3)
    } else {
        None
    }
}

impl App {
    pub fn words(&self) -> &str {
        &self.words
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn who_asks_to_start() {
        let dir = env::temp_dir().join(format!("runewm-autostart-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for (name, more) in [
            ("a", "Exec=/usr/bin/chat --hidden %U\nNoDisplay=true"), ("b", "Exec=/usr/bin/fcitx5"), ("c", "Exec=\"/opt/g 5\" --watch"), ("d", "Exec=x\nHidden=true"),
            ("e", "Exec=x\nX-GNOME-Autostart-enabled=false"), ("f", "Exec=x\nOnlyShowIn=KDE;"), ("g", "Exec=systemctl --user start one"), ("h", "Exec=systemctl --user start two"), ("i", "Exec=x\nTryExec=missing"),
        ] {
            std::fs::write(dir.join(format!("{name}.desktop")), format!("[Desktop Entry]\nType=Application\nName={name}\n{more}\n")).unwrap();
        }
        std::fs::write(dir.join("notes.txt"), "[Desktop Entry]\nType=Application\nName=n\nExec=no\n").unwrap();
        let already = ["fcitx5 -d", "'/opt/g 5' --watch", "systemctl --user start one"].map(String::from);
        let got = asked_to_start(&dir, "foot", &already, |p| p != "missing");
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(got, ["/usr/bin/chat --hidden", "systemctl --user start two"]);
        assert!(asked_to_start(Path::new("/no/such/folder"), "foot", &[], |_| true).is_empty());
    }

    #[test]
    fn desktop_files() {
        let p = |text: &str| parse(text, "kitty", |p| p != "missing");
        let app = p("# x\n[Desktop Entry]\nType=Application\nName=Files\nName[vi]=Tệp\nExec=dolphin %U --a \"b c\" 100%%\n[Desktop Action new]\nName=No\nExec=no").unwrap();
        assert_eq!((app.name.as_str(), app.command.as_str()), ("Files", "dolphin  --a \"b c\" 100%"));
        let app = p("[Desktop Entry]\nType=Application\nName=Top\nExec=btop\nTerminal=true\nPath=/a b").unwrap();
        assert_eq!(app.command, "cd '/a b' && kitty -e btop");
        for hide in ["NoDisplay=true", "Hidden=true", "OnlyShowIn=GNOME;KDE;", "NotShowIn=RuneWM;", "TryExec=missing"] {
            assert_eq!(p(&format!("[Desktop Entry]\nType=Application\nName=A\nExec=a\n{hide}")), None, "{hide}");
        }
        assert_eq!(p("[Desktop Entry]\nType=Link\nName=A\nURL=x"), None);
        assert_eq!(p(""), None);
        assert_eq!(unescape(r"C:\\\\a\sb"), r"C:\\a b");
    }

    #[test]
    fn best_match_first() {
        assert_eq!(rank("Firefox", "web browser", "fire"), Some(0));
        assert_eq!(rank("Visual Studio Code", "", "code"), Some(1));
        assert_eq!(rank("LibreOffice", "", "office"), Some(2));
        assert_eq!(rank("Chromium", "web browser", "Browser"), Some(3));
        assert_eq!(rank("Chromium", "", "zzz"), None);
        assert_eq!(rank("Anything", "", ""), Some(0));
    }
}
