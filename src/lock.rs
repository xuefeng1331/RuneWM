//! Locking the screen: our own gate, or a program such as hyprlock. While locked, nothing but that is drawn or reached.

use std::{
    collections::HashMap,
    io::{ErrorKind, Read, Write},
    process::{ChildStdin, Command, Stdio},
    rc::Rc,
    time::Duration,
};

use smithay::{
    delegate_session_lock,
    reexports::{
        wayland_protocols::ext::session_lock::v1::server::ext_session_lock_v1::ExtSessionLockV1,
        wayland_server::{Resource, protocol::wl_output::WlOutput},
    },
    wayland::session_lock::{LockSurface, SessionLockHandler, SessionLockManagerState, SessionLocker},
};
use tracing::{info, warn};

use crate::{backend::Backend, canvas::Canvas, gate::Gate, motion::Run, state::Rune};

#[derive(Default)]
pub struct Lock {
    pub on: bool,
    pub surface: Option<LockSurface>,
    /// told once the first locked picture is out
    waiting: Option<SessionLocker>,
    owner: Option<ExtSessionLockV1>,
    /// our own
    pub gate: Option<Gate>,
    /// and on its way out
    pub gone: Option<(Gate, Run)>,
    /// pictures of people from last time, so nobody sees them arrive
    pub faces: HashMap<String, Option<Rc<Canvas>>>,
}

impl Lock {
    /// As if nothing had ever been locked, but it still knows what people look like.
    pub fn open(&mut self) {
        *self = Self { faces: std::mem::take(&mut self.faces), ..Self::default() };
    }
}

/// `--sentry PID`: a small program that outlives us. It hears `L` for locked and `U` for unlocked. If nothing more comes and it was
/// locked, we are gone, and the shell we were started from would be open to everybody: that one is logged out.
// shortcut: a shell in tmux on the console stays, look for whoever has the console if somebody does that
pub fn sentry(shell: i32) -> i32 {
    // SAFETY: only about this process, which has one thread
    unsafe {
        libc::setsid();
        for signal in [libc::SIGHUP, libc::SIGINT, libc::SIGTERM] {
            libc::signal(signal, libc::SIG_IGN);
        }
        libc::prctl(libc::PR_SET_NAME, c"lock-sentry".as_ptr());
    }
    let (mut locked, mut word) = (false, [0]);
    loop {
        match std::io::stdin().read(&mut word) {
            Ok(1) => locked = word == *b"L",
            Err(err) if err.kind() == ErrorKind::Interrupted => {}
            _ => break,
        }
    }
    // SAFETY: kill only takes numbers
    let tell = |signal| unsafe { libc::kill(shell, signal) } == 0;
    if locked && shell > 1 && tell(libc::SIGHUP) {
        // it may write its history first, but nobody has to wait for a shell that doesn't listen
        for _ in 0..30 {
            std::thread::sleep(Duration::from_millis(10));
            if !tell(0) {
                return 0;
            }
        }
        tell(libc::SIGKILL);
    }
    0
}

/// Starts it, if there is a shell below us.
fn post_sentry() -> Option<ChildStdin> {
    // SAFETY: both only look
    let (typed, shell) = unsafe { (libc::isatty(0) == 1, libc::getsid(0)) };
    if !typed || shell <= 1 || shell == std::process::id() as i32 {
        return None;
    }
    let child = Command::new("/proc/self/exe").args(["--sentry", &shell.to_string()]).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
    child.inspect_err(|err| warn!("the console isn't safe if RuneWM crashes while it is locked: {err}")).ok()?.stdin
}

impl SessionLockHandler for Rune {
    fn lock_state(&mut self) -> &mut SessionLockManagerState {
        &mut self.proto.lock
    }

    fn lock(&mut self, confirmation: SessionLocker) {
        // a second one is refused, unless the first has died and left the screen locked
        if self.lock.gate.is_some() || self.lock.on && self.lock.owner.as_ref().is_some_and(|o| o.is_alive()) {
            return;
        }
        info!("locking");
        self.shut();
        self.lock.surface = None;
        self.lock.owner = Some(confirmation.ext_session_lock().clone());
        self.lock.waiting = Some(confirmation);
        if self.output.is_none() {
            self.confirm_lock();
        }
        self.refocus();
        self.pointer_moved();
    }

    fn unlock(&mut self) {
        info!("unlocked");
        self.tell_lock(false);
        self.lock.open();
        self.refocus();
        self.pointer_moved();
    }

    fn new_surface(&mut self, surface: LockSurface, _: WlOutput) {
        let size = self.output_size();
        surface.with_pending_state(|state| state.size = Some((size.w as u32, size.h as u32).into()));
        surface.send_configure();
        self.lock.surface = Some(surface);
        self.refocus();
    }
}
delegate_session_lock!(Rune);

impl Rune {
    /// Whoever has to know hears that it is locked, or isn't any more.
    pub fn tell_lock(&mut self, locked: bool) {
        self.tell_locked(locked);
        if matches!(self.backend, Backend::Drm(_)) && self.sentry.is_none() && locked {
            self.sentry = post_sentry();
        }
        if let Some(sentry) = &mut self.sentry
            && let Err(err) = sentry.write_all(if locked { b"L" } else { b"U" })
        {
            warn!("nobody looks after the console any more: {err}");
            self.sentry = None;
        }
    }

    /// From now on nothing of the desktop can be reached.
    pub fn shut(&mut self) {
        self.lock.on = true;
        self.tell_lock(true);
        self.clear_way();
    }

    /// Puts away whatever is open or in the hand, for something that comes in front of it all.
    pub fn clear_way(&mut self) {
        self.leave_bar();
        self.put_back();
        self.desk.takes = None;
        self.lens.picking = None;
        self.park(true);
        (self.ui.menu, self.ui.menu_gone, self.ui.map) = (None, None, None);
        self.end_drag();
    }

    /// A picture without any windows has gone out, so the lock can say it is safe.
    pub fn confirm_lock(&mut self) {
        if let Some(locker) = self.lock.waiting.take() {
            locker.lock();
        }
    }

    pub fn resize_lock(&mut self) {
        let size = self.output_size();
        if let Some(surface) = self.lock.surface.as_ref().filter(|s| s.alive()) {
            surface.with_pending_state(|state| state.size = Some((size.w as u32, size.h as u32).into()));
            surface.send_configure();
        }
    }
}
