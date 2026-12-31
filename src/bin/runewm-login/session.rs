//! One program for each session. It asks PAM, opens the session, starts what belongs in it, and stays until that has ended.
//! It talks with the service through its standard input, which is a socket.

use std::{
    fs::File,
    io::{BufRead, BufReader},
    os::{fd::AsFd, unix::process::CommandExt},
    process::{Command, ExitStatus, Stdio},
    sync::atomic::{AtomicI32, Ordering::Relaxed},
};

use crate::{
    pam::{Pam, Talk},
    people::{self, Account, Desktop},
};

/// The account the login screen itself runs as, which can do nothing but show it.
pub const GREETER: &str = "runewm-login";

/// The program that ends when we are asked to.
static CHILD: AtomicI32 = AtomicI32::new(0);

extern "C" fn pass_on(signal: libc::c_int) {
    let child = CHILD.load(Relaxed);
    if child > 0 {
        // SAFETY: allowed in a signal handler
        unsafe { libc::kill(child, signal) };
    } else {
        unsafe { libc::_exit(1) };
    }
}

fn listen_to_signals() {
    // SAFETY: the handler only calls kill and _exit
    unsafe { libc::signal(libc::SIGTERM, pass_on as *const () as libc::sighandler_t) };
}

/// Both ends of our socket.
fn socket() -> std::io::Result<(BufReader<File>, File)> {
    let ours = File::from(std::io::stdin().as_fd().try_clone_to_owned()?);
    Ok((BufReader::new(ours.try_clone()?), ours))
}

fn account(name: &str) -> Option<Account> {
    people::everybody("/".as_ref()).into_iter().find(|a| a.name == name).or_else(|| {
        // root and people from elsewhere aren't in the list, but PAM has let them in
        let name = std::ffi::CString::new(name).ok()?;
        // SAFETY: the entry is only read before anybody asks for another one
        unsafe {
            let entry = libc::getpwnam(name.as_ptr()).as_ref()?;
            let text = |t: *const libc::c_char| std::ffi::CStr::from_ptr(t).to_string_lossy().into_owned();
            Some(Account { name: text(entry.pw_name), says: String::new(), uid: entry.pw_uid, gid: entry.pw_gid, home: text(entry.pw_dir).into(), shell: text(entry.pw_shell) })
        }
    })
}

/// The groups somebody is in. PAM may add more to them, so this comes before the session, and what is started inherits all.
fn groups(who: &Account) -> std::io::Result<()> {
    let name = std::ffi::CString::new(who.name.as_str())?;
    // SAFETY: a string that ends
    if unsafe { libc::initgroups(name.as_ptr(), who.gid) } < 0 { Err(std::io::Error::last_os_error()) } else { Ok(()) }
}

/// Starts a program as somebody else, on a console of its own. They have their `groups` already.
fn start(command: &mut Command, who: &Account, vt: i32) -> std::io::Result<std::process::Child> {
    let (uid, gid) = (who.uid, who.gid);
    let tty = std::ffi::CString::new(format!("/dev/tty{vt}"))?;
    // SAFETY: this program has only one thread, so everything may be called between fork and exec
    unsafe {
        command.pre_exec(move || {
            let check = |status: i32| if status < 0 { Err(std::io::Error::last_os_error()) } else { Ok(()) };
            libc::signal(libc::SIGTERM, libc::SIG_DFL);
            libc::signal(libc::SIGPIPE, libc::SIG_DFL);
            check(libc::setsid())?;
            // so that programs which ask for their console find it
            let tty = libc::open(tty.as_ptr(), libc::O_RDWR | libc::O_CLOEXEC);
            check(tty)?;
            libc::ioctl(tty, libc::TIOCSCTTY as _, 1);
            check(libc::setgid(gid))?;
            check(libc::setuid(uid))?;
            // no way back
            if uid != 0 && libc::setuid(0) == 0 {
                return Err(std::io::Error::other("still root"));
            }
            Ok(())
        });
    }
    command.current_dir(if who.home.is_dir() { who.home.as_path() } else { std::path::Path::new("/") });
    let child = command.spawn()?;
    CHILD.store(child.id() as i32, Relaxed);
    Ok(child)
}

/// The variables every program expects.
fn basics(command: &mut Command, pam: &mut Pam, who: &Account) {
    command.env_clear().env("PATH", "/usr/local/sbin:/usr/local/bin:/usr/bin").envs(pam.environment())
        .env("HOME", &who.home).env("USER", &who.name).env("LOGNAME", &who.name).env("SHELL", if who.shell.is_empty() { "/bin/sh" } else { &who.shell });
}

fn quoted(text: &str) -> String {
    format!("'{}'", text.replace('\'', "'\\''"))
}

/// What a shell should do to start a desktop. The two files are what every console login reads, so the same variables are there.
fn script(desktop: &Desktop, vt: i32) -> String {
    let start = if desktop.x11 { format!("startx /bin/sh -c {} -- vt{vt} -keeptty", quoted(&format!("exec {}", desktop.exec))) } else { desktop.exec.clone() };
    format!("[ -f /etc/profile ] && . /etc/profile; [ -f \"$HOME/.profile\" ] && . \"$HOME/.profile\"; exec {start}")
}

fn wait(mut child: std::process::Child) -> i32 {
    let status: Option<ExitStatus> = child.wait().ok();
    CHILD.store(0, Relaxed);
    status.map_or(1, |s| s.code().unwrap_or(1))
}

/// `--session NAME VT`: somebody wants to come in. `--session-auto` believes that they may.
pub fn session(name: &str, greeter_vt: i32, auto: bool) -> i32 {
    listen_to_signals();
    let Ok((mut from, mut to)) = socket() else { return 1 };
    let say = |to: &mut File, line: &str| { use std::io::Write; writeln!(to, "{line}").is_ok() };
    let service = if auto { "runewm-login-auto" } else { "runewm-login" };
    let service = if std::path::Path::new("/etc/pam.d").join(service).exists() || std::path::Path::new("/usr/lib/pam.d").join(service).exists() { service } else if auto { "su-l" } else { "login" };
    let (Ok(hears), Ok(says)) = (to.try_clone(), to.try_clone()) else { return 1 };
    // letter by letter: this program lives as long as the session, and a bigger buffer would keep the password that long
    let talk = Talk { hears: Box::new(BufReader::with_capacity(1, hears)), says: Box::new(says) };
    let mut pam = match Pam::new(service, name, talk) {
        Ok(pam) => pam,
        Err(err) => {
            say(&mut to, &format!("no {err}"));
            return 1;
        }
    };
    pam.tty(&format!("tty{greeter_vt}"));
    let allowed = if auto { pam.may_enter() } else { pam.authenticate().and_then(|()| pam.may_enter()) };
    if let Err(err) = allowed {
        say(&mut to, &format!("no {err}"));
        return 1;
    }
    let Some(who) = pam.user().and_then(|name| account(&name)) else {
        say(&mut to, "no There is no such account");
        return 1;
    };
    say(&mut to, &format!("ok {}", who.name));

    let mut line = String::new();
    // anything else is an answer that came too late
    let mut hear = |word: &str| loop {
        line.clear();
        if from.read_line(&mut line).unwrap_or(0) == 0 {
            return None;
        }
        if let Some(rest) = line.trim().strip_prefix(word) {
            return Some(rest.trim().to_string());
        }
    };
    // `start VT ID`
    let Some((vt, id)) = hear("start ").and_then(|l| { let (vt, id) = l.split_once(' ')?; Some((vt.parse::<i32>().ok()?, id.to_string())) }) else { return 0 };
    let Some(desktop) = people::desktops("/".as_ref()).into_iter().find(|d| d.id == id) else {
        say(&mut to, "failed This desktop isn't installed anymore");
        return 1;
    };
    pam.tty(&format!("tty{vt}"));
    // theirs until they leave: X can't start without it
    let console = match crate::seat::fresh(vt) {
        Ok(console) => console,
        Err(err) => {
            say(&mut to, &format!("failed {err}"));
            return 1;
        }
    };
    let _ = std::os::unix::fs::fchown(&console, Some(who.uid), None);
    for (name, value) in [
        ("XDG_SEAT", "seat0"), ("XDG_VTNR", &vt.to_string()), ("XDG_SESSION_CLASS", "user"), ("XDG_SESSION_TYPE", if desktop.x11 { "x11" } else { "wayland" }),
        ("XDG_SESSION_DESKTOP", &desktop.id), ("DESKTOP_SESSION", &desktop.id), ("XDG_CURRENT_DESKTOP", &desktop.names),
    ] {
        pam.set(name, value);
    }
    if let Err(err) = groups(&who).map_err(|err| err.to_string()).and_then(|()| pam.open()) {
        say(&mut to, &format!("failed {err}"));
        return 1;
    }
    let number = pam.environment().into_iter().find(|(name, _)| name == "XDG_SESSION_ID").map(|(_, id)| id).unwrap_or_default();
    say(&mut to, &format!("ready {number}"));
    let mut code = 0;
    if hear("go").is_some() {
        let mut command = Command::new("/bin/sh");
        basics(&mut command, &mut pam, &who);
        // where the way back to the login screen is
        command.arg("-c").arg(script(&desktop, vt)).env("RUNEWM_LOGIN", greeter_vt.to_string()).stdin(Stdio::null());
        match start(&mut command, &who, vt) {
            Ok(child) => {
                say(&mut to, "up");
                code = wait(child);
            }
            Err(err) => {
                say(&mut to, &format!("failed {err}"));
                code = 1;
            }
        }
    }
    let _ = std::os::unix::fs::fchown(&console, Some(0), None);
    pam.close();
    // the service has crashed meanwhile, so nobody else shows the way back
    if !say(&mut to, "gone") && crate::seat::Front::new().is_ok_and(|mut front| front.vt() == vt) {
        let _ = crate::seat::switch_to(greeter_vt);
    }
    code
}

/// `--greeter VT`: the login screen, in a session of its own, so that it may use the screen and the keyboard. `how` says more:
/// `plain` is without the settings, `again` means that somebody was logged in before.
pub fn greeter(vt: i32, how: &[&str]) -> i32 {
    listen_to_signals();
    // SAFETY: only a number; without the service there is nobody to log in with
    unsafe { libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM) };
    let Some(who) = account(GREETER) else {
        eprintln!("there is no account {GREETER}: systemd-sysusers makes it");
        return 1;
    };
    let nobody = Talk { hears: Box::new(std::io::empty()), says: Box::new(std::io::stderr()) };
    let mut pam = match Pam::new("runewm-login-greeter", GREETER, nobody) {
        Ok(pam) => pam,
        Err(err) => { eprintln!("{err}"); return 1 }
    };
    pam.tty(&format!("tty{vt}"));
    for (name, value) in [("XDG_SEAT", "seat0"), ("XDG_VTNR", &vt.to_string()), ("XDG_SESSION_CLASS", "greeter"), ("XDG_SESSION_TYPE", "wayland"), ("XDG_CURRENT_DESKTOP", "RuneWM")] {
        pam.set(name, value);
    }
    if let Err(err) = groups(&who).map_err(|err| err.to_string()).and_then(|()| pam.open()) {
        eprintln!("no session for the login screen: {err}");
        return 1;
    }
    let program = std::env::current_exe().map(|me| me.with_file_name("runewm")).unwrap_or_else(|_| "/usr/bin/runewm".into());
    let mut command = Command::new(program);
    basics(&mut command, &mut pam, &who);
    command.arg("--login").stdin(Stdio::inherit());
    // for the date; a desktop reads this from /etc/profile
    command.envs(std::env::vars().filter(|(name, _)| name == "LANG" || name.starts_with("LC_")));
    for (word, name) in [("plain", "RUNEWM_PLAIN"), ("again", "RUNEWM_AGAIN")] {
        if how.contains(&word) {
            command.env(name, "1");
        }
    }
    let code = match start(&mut command, &who, vt) {
        Ok(child) => {
            // the service notices when the login screen is gone, and only it may hold the other end
            // SAFETY: nobody uses it after this
            unsafe { libc::close(0) };
            wait(child)
        }
        Err(err) => { eprintln!("the login screen doesn't start: {err}"); 1 }
    };
    pam.close();
    code
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn how_a_desktop_starts() {
        let mut one = Desktop { id: "one".into(), name: "One".into(), exec: "one --name 'a b'".into(), names: "One".into(), x11: false };
        assert!(script(&one, 3).ends_with("; exec one --name 'a b'"));
        one.x11 = true;
        assert!(script(&one, 3).ends_with(r"; exec startx /bin/sh -c 'exec one --name '\''a b'\''' -- vt3 -keeptty"));
    }
}
