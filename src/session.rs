//! How other programs find this desktop: the message bus, and what systemd and D-Bus tell the programs they start.

use std::{
    error::Error,
    io::{BufRead, BufReader},
    os::unix::{net::UnixStream, process::CommandExt},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
};

use tracing::{info, warn};

use crate::{apps::in_path, state::Rune};

const VARS: &str = "WAYLAND_DISPLAY DISPLAY XDG_CURRENT_DESKTOP XDG_SESSION_TYPE XDG_DESKTOP_PORTAL_DIR";
/// These keep what they were told when they started, so they have to start again for another desktop.
const PORTALS: &str = "xdg-desktop-portal.service xdg-desktop-portal-gtk.service";

/// Which programs this desktop is for.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Session {
    /// Runs in a window; the desktop around it does the rest.
    Guest,
    /// The only one, so everything of this user belongs to it.
    Alone,
    /// Another desktop is running, and its programs must keep finding it.
    Beside,
    /// The tests make their own surroundings.
    Test,
    /// Nobody is logged in yet, so there are no programs.
    Login,
}

/// What systemd tells the programs it starts, `NAME=value` in each line.
fn told() -> String {
    let out = Command::new("systemctl").args(["--user", "show-environment"]).stdin(Stdio::null()).output();
    out.map(|out| String::from_utf8_lossy(&out.stdout).into_owned()).unwrap_or_default()
}

/// Whether another desktop of this user is already running.
pub fn other_desktop() -> bool {
    told().lines()
        .find_map(|line| line.strip_prefix("WAYLAND_DISPLAY="))
        .is_some_and(|name| UnixStream::connect(runtime().join(name)).is_ok())
}

fn runtime() -> PathBuf {
    std::env::var_os("XDG_RUNTIME_DIR").unwrap_or_default().into()
}

/// Gets everything ready for programs to be started. The child is our bus, if we need one.
pub fn begin(state: &mut Rune, session: Session) -> Option<Child> {
    if session == Session::Guest {
        return None;
    }
    state.session = session;
    if session == Session::Login {
        return None;
    }
    // installed properly, the usual places say it all, and no other desktop hears of it
    if session != Session::Alone || !Path::new("/usr/share/xdg-desktop-portal/portals/runewm.portal").exists() {
        match crate::share::describe(runtime().join(format!("runewm-{}.portals", state.socket))) {
            Ok(dir) => state.portals = Some(dir),
            Err(err) => warn!("no screen sharing: {err}"),
        }
    }
    if session != Session::Beside {
        return None;
    }
    match own_bus(state) {
        Ok(child) => Some(child),
        Err(err) => {
            warn!("screen sharing and notifications stay with the other desktop: {err}");
            None
        }
    }
}

/// Services on the usual bus belong to the desktop that was there first: OBS would be shown the wrong screen.
fn own_bus(state: &mut Rune) -> Result<Child, Box<dyn Error>> {
    let path = runtime().join(format!("runewm-{}.bus", state.socket));
    let _ = std::fs::remove_file(&path);
    let mut command = state.command("dbus-daemon");
    command.args(["--session", "--nofork", "--nopidfile", "--print-address=1"]).arg(format!("--address=unix:path={}", path.display()));
    // SAFETY: prctl may be called between fork and exec
    unsafe { command.pre_exec(|| { libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM); Ok(()) }) };
    let mut child = command.stdout(Stdio::piped()).spawn()?;
    let mut address = String::new();
    BufReader::new(child.stdout.take().ok_or("no output")?).read_line(&mut address)?;
    if address.trim().is_empty() {
        let _ = child.kill();
        return Err("dbus-daemon did not start".into());
    }
    info!("another desktop is running, so programs get a message bus of their own");
    if let Err(err) = crate::bridge::start(address.trim()) {
        // better no bus of their own than another password store: that would cost the user every login
        let _ = child.kill();
        return Err(err.into());
    }
    state.bus_address = Some(address.trim().into());
    Ok(child)
}

impl Rune {
    /// Our services can be found now, or never will be: time for everybody else to come.
    pub fn session_ready(&mut self) {
        if self.session == Session::Alone {
            self.spawn(&format!("dbus-update-activation-environment --systemd {VARS}; systemctl --user try-restart {PORTALS}"));
        }
        self.start_asking();
        let own = self.config.look.ask.by == crate::asks::Asker::Own;
        for command in self.config.start.clone() {
            // only one can do it, and that is us
            if own && crate::config::AGENTS.iter().any(|a| command.contains(a)) {
                tracing::info!("RuneWM asks for passwords itself, so this doesn't start: {}", crate::state::program(&command));
                continue;
            }
            self.spawn(&command);
        }
        // beside or inside another desktop they are running already
        if self.config.start_apps && matches!(self.session, Session::Alone | Session::Test) {
            for command in crate::apps::asked_to_start(&crate::config::Config::dir().with_file_name("autostart"), &self.config.terminal, &self.config.start, in_path) {
                self.spawn(&command);
            }
        }
        self.chime(|c| &c.welcome);
    }

    /// Leaves everything the way the next desktop needs it.
    pub fn end_session(&mut self, bus: Option<Child>) {
        self.handle.remove(self.door);
        let all: Vec<u64> = self.wm.wins.iter().map(|w| w.id).collect();
        all.into_iter().for_each(|id| self.note_place(id));
        if self.session == Session::Alone {
            let told = told();
            let ours = |name: &str, value: &str| told.lines().any(|line| line.strip_prefix(name).and_then(|l| l.strip_prefix('=')) == Some(value));
            let portals = self.portals.as_ref().is_some_and(|dir| ours("XDG_DESKTOP_PORTAL_DIR", &dir.to_string_lossy()));
            if ours("WAYLAND_DISPLAY", &self.socket) {
                self.spawn(&format!("systemctl --user unset-environment {VARS}; systemctl --user stop {PORTALS}"));
            } else if portals {
                // another desktop took over since, only this one is unknown to it
                self.spawn(&format!("systemctl --user unset-environment XDG_DESKTOP_PORTAL_DIR; systemctl --user try-restart {PORTALS}"));
            }
        }
        if let Some(mut bus) = bus {
            let _ = bus.kill();
            let _ = bus.wait();
        }
        if let Some(dir) = &self.portals {
            let _ = std::fs::remove_dir_all(dir);
        }
        if let Some(path) = self.bus_address.as_ref().and_then(|a| a.strip_prefix("unix:path=")) {
            let _ = std::fs::remove_file(path.split(',').next().unwrap_or(path));
        }
    }
}
