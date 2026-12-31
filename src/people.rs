//! Who can log in here, and what they can log in to. The login screen and the service behind it both use this,
//! and the service never believes what the screen tells it: it looks for itself.

use std::path::{Path, PathBuf};

/// Somebody with an account, as /etc/passwd knows them.
#[derive(Clone, Debug, PartialEq)]
pub struct Account {
    pub name: String,
    pub uid: u32,
    pub gid: u32,
    /// what they like to be called
    pub says: String,
    pub home: PathBuf,
    pub shell: String,
}

/// One line of /etc/passwd.
fn account(line: &str) -> Option<Account> {
    let mut part = line.split(':');
    let mut next = || part.next();
    let (name, _, uid, gid, about, home, shell) = (next()?, next()?, next()?.parse().ok()?, next()?.parse().ok()?, next()?, next()?, next()?);
    let says = about.split(',').next().unwrap_or("").trim();
    Some(Account { name: name.into(), uid, gid, says: if says.is_empty() { name } else { says }.into(), home: home.into(), shell: shell.trim().into() })
}

/// The ones who are people, not services: by their number, and by having a shell.
fn people(passwd: &str, defs: &str) -> Vec<Account> {
    let limit = |key: &str, usual: u32| {
        defs.lines().filter_map(|l| l.trim().strip_prefix(key)?.trim().parse().ok()).next_back().unwrap_or(usual)
    };
    let (first, last) = (limit("UID_MIN ", 1000), limit("UID_MAX ", 60000));
    let mut all: Vec<Account> = passwd.lines().filter_map(account)
        .filter(|a| (first..=last).contains(&a.uid) && !a.shell.ends_with("/nologin") && !a.shell.ends_with("/false")).collect();
    all.sort_by_key(|a| a.uid);
    all
}

/// `root` is `/`, except in the tests.
pub fn everybody(root: &Path) -> Vec<Account> {
    let read = |path: &str| std::fs::read_to_string(root.join(path)).unwrap_or_default();
    people(&read("etc/passwd"), &read("etc/login.defs").replace('\t', " "))
}

/// Something to log in to.
#[derive(Clone, Debug, PartialEq)]
pub struct Desktop {
    /// the name of its file
    pub id: String,
    pub name: String,
    pub exec: String,
    /// for XDG_CURRENT_DESKTOP
    pub names: String,
    pub x11: bool,
}

/// What a .desktop file says, if it is meant to be seen.
fn desktop(id: &str, text: &str, x11: bool, there: impl Fn(&str) -> bool) -> Option<Desktop> {
    let mut lines = text.lines().map(str::trim).skip_while(|l| *l != "[Desktop Entry]").skip(1).take_while(|l| !l.starts_with('['));
    let all: Vec<(&str, &str)> = lines.by_ref().filter_map(|l| l.split_once('=')).map(|(k, v)| (k.trim(), v.trim())).collect();
    let get = |key: &str| all.iter().find(|(k, _)| *k == key).map(|(_, v)| *v).filter(|v| !v.is_empty());
    if ["Hidden", "NoDisplay"].iter().any(|key| get(key) == Some("true")) || get("TryExec").is_some_and(|program| !there(program)) {
        return None;
    }
    // %U and the like are for files, and there are none
    let mut exec = String::new();
    let mut letters = get("Exec")?.chars();
    while let Some(c) = letters.next() {
        match c {
            '%' => if letters.next() == Some('%') { exec.push('%') },
            c => exec.push(c),
        }
    }
    let names = get("DesktopNames").unwrap_or(id).trim_end_matches(';').replace(';', ":");
    Some(Desktop { id: id.into(), name: get("Name").unwrap_or(id).into(), exec: exec.trim().into(), names, x11 })
}

/// Whether this program is installed.
pub fn there(program: &str) -> bool {
    if program.starts_with('/') { Path::new(program).exists() } else { ["/usr/local/bin", "/usr/bin", "/bin"].iter().any(|dir| Path::new(dir).join(program).exists()) }
}

pub fn desktops(root: &Path) -> Vec<Desktop> {
    let mut all: Vec<Desktop> = Vec::new();
    for (dir, x11) in [("wayland-sessions", false), ("xsessions", true)] {
        // shortcut: old desktops need startx to bring them an X server
        if x11 && !there("startx") {
            continue;
        }
        for place in ["usr/local/share", "usr/share"] {
            for file in std::fs::read_dir(root.join(place).join(dir)).into_iter().flatten().flatten().map(|f| f.path()) {
                let (Some(id), Ok(text)) = (file.file_name().and_then(|n| n.to_str()?.strip_suffix(".desktop")), std::fs::read_to_string(&file)) else { continue };
                let id = if x11 { format!("{id}-x11") } else { id.to_string() };
                if !all.iter().any(|d| d.id == id) {
                    all.extend(desktop(&id, &text, x11, there));
                }
            }
        }
    }
    all.sort_by_key(|d| d.name.to_lowercase());
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn who_is_a_person() {
        let passwd = "root:x:0:0::/root:/usr/bin/bash\ntess:x:1001:1001:Tess Ter,Room 4,,:/home/tess:/usr/bin/fish\nhttp:x:33:33::/srv:/usr/bin/nologin\n\
            nobody:x:65534:65534:Kernel Overflow User:/:/usr/bin/nologin\nbroken line\nann:x:1000:1000::/home/ann:/bin/bash\nghost:x:1002:1002::/:/usr/sbin/nologin\n";
        let all = people(passwd, "# UID_MIN 5\nUID_MIN 1000\nUID_MAX 60000\n");
        assert_eq!(all.iter().map(|a| (a.name.as_str(), a.says.as_str())).collect::<Vec<_>>(), [("ann", "ann"), ("tess", "Tess Ter")]);
        assert_eq!((all[1].uid, all[1].shell.as_str()), (1001, "/usr/bin/fish"));
        assert_eq!(people(passwd, "UID_MIN    1001\n").len(), 1);
    }

    #[test]
    fn what_to_log_in_to() {
        let read = |text: &str| desktop("one", text, false, |p| p == "there");
        let one = read("[Desktop Entry]\nName=One\nName[de]=Eins\nExec=one --flag %U 100%%\nDesktopNames=One;wlroots;\n[Desktop Action x]\nExec=evil\n").unwrap();
        assert_eq!((one.name.as_str(), one.exec.as_str(), one.names.as_str()), ("One", "one --flag  100%", "One:wlroots"));
        assert_eq!(read("[Desktop Entry]\nExec=x\n").unwrap().names, "one");
        for bad in ["[Desktop Entry]\nName=no exec\n", "[Desktop Entry]\nExec=x\nHidden=true\n", "[Desktop Entry]\nExec=x\nTryExec=missing\n", "Exec=x\n", ""] {
            assert_eq!(read(bad), None, "{bad:?}");
        }
        assert!(read("[Desktop Entry]\nExec=x\nTryExec=there\n").is_some());
    }
}
