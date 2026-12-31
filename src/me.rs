//! The account of whoever is here, and the login screen of this computer. The settings show both, but neither is in our file:
//! AccountsService keeps the name and the picture, and runewm-login does what needs an administrator, after pkexec has asked.

use std::{
    io::Write,
    path::PathBuf,
    process::{Command, Stdio},
};

use tracing::info;
use zbus::Connection;

use crate::{
    art, bus::{Line, Place, call, get, listen, props},
    config::{Config, Look},
    input::Action,
    login, people,
    state::Rune,
};

const ACCOUNTS: &str = "org.freedesktop.Accounts";
const USER: &str = "org.freedesktop.Accounts.User";
/// Bigger ones are refused, and nobody sees them bigger than this.
const PICTURE: &str = "384x384";

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Me {
    /// AccountsService is there
    known: bool,
    name: String,
    picture: String,
    /// our login screen is installed, and this computer starts with it
    login: Option<bool>,
    auto: bool,
    /// what the login screen has of somebody's look
    look: String,
}

/// A setting and its new value. The look of the login screen comes with its lines, and maybe with a picture to cut for this size.
pub type Wish = (&'static str, String, Option<Dress>);
type Dress = (String, Option<(Box<Look>, (i32, i32))>);

impl Me {
    pub fn knows(key: &str) -> bool {
        matches!(key, "account_name" | "account_picture" | "auto_login" | "login_screen" | "login_look")
    }

    /// Whether there is anything to change on this computer.
    pub fn can(&self, key: &str) -> bool {
        match key {
            "account_name" => self.known,
            "login_screen" => self.login.is_some(),
            "auto_login" | "login_look" => self.login == Some(true),
            _ => true,
        }
    }

    pub fn value(&self, key: &str, config: &Config) -> String {
        let on = |is: bool| if is { "on" } else { "off" }.to_string();
        match key {
            "account_name" => self.name.clone(),
            "account_picture" => self.picture.clone(),
            "auto_login" => on(self.auto),
            "login_screen" => on(self.login == Some(true)),
            _ if self.look.is_empty() => "usual".into(),
            _ => if self.look == login::look_of(config) { "mine" } else { "older" }.into(),
        }
    }
}

/// The program that stands beside this one.
fn helper() -> Option<PathBuf> {
    std::env::current_exe().ok().map(|me| me.with_file_name("runewm-login")).filter(|p| p.is_file())
}

/// What the file of the login screen says about somebody's look, and who comes in without a password.
fn split(text: &str) -> (String, Option<String>) {
    let (mut look, mut auto) = (String::new(), None);
    for line in text.lines().filter(|l| !l.trim().is_empty() && !l.starts_with('#')) {
        match line.split_once('=') {
            Some((key, name)) if key.trim() == "auto_login" => auto = Some(name.trim().to_string()).filter(|n| !n.is_empty() && n != "off"),
            _ => { look += line; look.push('\n') }
        }
    }
    (look, auto)
}

async fn find(bus: &Connection) -> Option<String> {
    // SAFETY: only a number
    let uid = unsafe { libc::getuid() };
    let path: zbus::OwnedObjectPath = call(bus, ACCOUNTS, "/org/freedesktop/Accounts", ACCOUNTS, "FindUserById", &(uid as i64,)).await.ok()?;
    Some(path.to_string())
}

async fn look(bus: &Connection) -> Me {
    let name = crate::pam::me().unwrap_or_default();
    let mut me = Me { name: crate::gate::real_name(&name), picture: crate::gate::picture_of(&name).map(|p| p.display().to_string()).unwrap_or_default(), ..Default::default() };
    if let Some(path) = find(bus).await {
        let all = props(bus, ACCOUNTS, &path, USER).await;
        me.known = true;
        me.name = get(&all, "RealName").filter(|n: &String| !n.is_empty()).unwrap_or(me.name);
    }
    let root = crate::login::root();
    if helper().is_some() && ["etc", "usr/lib", "usr/local/lib"].iter().any(|dir| root.join(dir).join("systemd/system/runewm-login.service").exists()) {
        let used = std::fs::read_link(root.join("etc/systemd/system/display-manager.service")).is_ok_and(|l| l.ends_with("runewm-login.service"));
        me.login = Some(used);
    }
    let (look, auto) = split(&std::fs::read_to_string(root.join("etc/runewm/login.conf")).unwrap_or_default());
    (me.look, me.auto) = (look, auto.is_some_and(|a| a == name));
    me
}

fn failed(why: impl ToString) -> zbus::Error {
    zbus::Error::Failure(why.to_string())
}

/// Asks for the password of an administrator, and does it.
fn as_root(args: &[&str], text: &[u8]) -> zbus::Result<()> {
    let helper = helper().ok_or_else(|| failed("runewm-login isn't installed"))?;
    let mut run = Command::new("pkexec").arg(helper).args(args).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::piped()).spawn().map_err(failed)?;
    // if it doesn't want to read, it says why
    let _ = run.stdin.take().map(|mut to| to.write_all(text));
    let done = run.wait_with_output().map_err(failed)?;
    match done.status.code() {
        // whoever closes the question knows that nothing has happened
        Some(0 | 126) => Ok(()),
        Some(127) => Err(failed("It needs the password of an administrator")),
        _ => Err(failed(String::from_utf8_lossy(&done.stderr).trim())),
    }
}

/// `~` is home, as in a shell.
fn whole(file: &str) -> PathBuf {
    file.strip_prefix("~/").map_or_else(|| file.into(), |rest| crate::files::home().join(rest))
}

/// Makes a picture small enough for the service, and square.
fn small_picture(file: &str) -> zbus::Result<PathBuf> {
    let file = whole(file);
    if !file.is_file() {
        return Err(failed(format!("There is no file {}", file.display())));
    }
    let to = crate::log_path().with_file_name("face.png");
    let _ = to.parent().map(std::fs::create_dir_all);
    let then = ["-auto-orient", "-thumbnail", &format!("{PICTURE}^"), "-gravity", "center", "-extent", PICTURE, "-strip", &format!("png:{}", to.display())].map(String::from);
    let done = art::magick(&file, None, &["-background", "none"], &then).map_err(failed)?;
    if !done.status.success() {
        info!("{}: {}", file.display(), String::from_utf8_lossy(&done.stderr).trim());
        return Err(failed("This file isn't a picture"));
    }
    Ok(to)
}

async fn act(bus: &Connection, (key, value, dress): Wish) -> zbus::Result<()> {
    let set = async |method: &str, value: &str| {
        let path = find(bus).await.ok_or_else(|| failed("AccountsService isn't installed"))?;
        call::<_, ()>(bus, ACCOUNTS, &path, USER, method, &(value,)).await
    };
    match key {
        "account_name" => set("SetRealName", value.trim()).await,
        "account_picture" => {
            let small = if value.is_empty() { None } else { Some(small_picture(&value)?) };
            let done = set("SetIconFile", &small.as_ref().map_or(String::new(), |p| p.display().to_string())).await;
            // the old way, for programs that only look there, and for computers without the service
            let old = crate::files::home().join(".face");
            match small {
                Some(small) if done.is_err() || old.exists() => { std::fs::copy(small, old).map_err(failed)?; }
                None if old.exists() => std::fs::remove_file(old).map_err(failed)?,
                _ => return done,
            }
            Ok(())
        }
        "auto_login" => as_root(&["auto", &if value == "on" { crate::pam::me().unwrap_or_default() } else { "off".into() }], b""),
        "login_screen" => as_root(&[if value == "on" { "use" } else { "leave" }], b""),
        "login_look" => {
            let (text, picture) = dress.unwrap_or_default();
            let mut all = text.into_bytes();
            if let Some((look, size)) = picture {
                all.extend(b"picture\n");
                all.extend(art::copy(&look, size).map_err(failed)?);
            }
            as_root(&["wear"], &all)
        }
        _ => Ok(()),
    }
}

impl Rune {
    /// The settings window wants to know about the account.
    pub fn look_for_me(&mut self) {
        match &self.lines.me {
            Some(line) => line.look(),
            None => self.lines.me = Some(self.start_me()),
        }
    }

    fn start_me(&self) -> Line<Wish> {
        listen(&self.handle, Place::System, "Nothing was changed", &[], 60, look, act, |state, me: Me| {
            if let Some(panel) = state.ui.menu.as_mut().and_then(|m| m.panel.as_mut()) {
                panel.meet(me);
                state.queue_redraw();
            }
        })
    }

    pub fn change_me(&mut self, key: &'static str, value: String) {
        let dress = (key == "login_look" && value == "mine").then(|| {
            let paper = login::wallpaper(&self.config.look);
            let size = self.pixels();
            (login::look_of(&self.config), login::picture_name(&paper).map(|_| (Box::new(paper), (size.w, size.h))))
        });
        if let Some(line) = &self.lines.me {
            line.ask((key, value, dress));
        }
    }

    /// Somebody else logs in, and everything here stays open behind the lock.
    pub fn switch_user(&mut self) {
        let Some(vt) = login::console() else {
            return self.say("Nobody else can log in from here", "RuneWM's own login screen can do that");
        };
        self.run(Action::Lock);
        self.backend.change_vt(vt);
    }
}

/// The accounts that could be here instead.
pub fn others() -> bool {
    login::console().is_some() && people::everybody("/".as_ref()).len() > 1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_the_login_screen_has() {
        assert_eq!(split("# from tess\nauto_login = ann\ntheme = sakura\n\nsnow = off\n"), ("theme = sakura\nsnow = off\n".into(), Some("ann".into())));
        assert_eq!(split("auto_login = off\n"), (String::new(), None));
        let config = Config::parse("theme = sakura\nstart = evil\nwallpaper = /home/tess/a.png\nlock_dim = 10\n").0;
        let look = login::look_of(&config);
        assert!(look.contains("lock_dim = 10") && look.contains("accent = #") && !look.contains("evil") && !look.contains("/home"), "{look}");
        assert_eq!(login::look_of(&Config::default()), "", "nothing to say about the usual look");
        let me = Me { login: Some(true), look: look.clone(), ..Default::default() };
        assert_eq!((me.value("login_look", &config), me.value("login_look", &Config::default())), ("mine".into(), "older".into()));
        assert_eq!(Me::default().value("login_look", &config), "usual");
        assert!(!Me::default().can("auto_login") && !Me::default().can("account_name") && Me::default().can("account_picture"));
    }
}
