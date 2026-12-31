//! runewm-login: the service behind the login screen. It is started by systemd instead of a text console.
//!
//! The login screen itself (`runewm --login`) runs as an account that may do nothing. It only asks, and this decides.
//! What it says, one line each, N counts the tries:
//!   login N NAME     somebody wants to come in          answer N TEXT    to what PAM asked last
//!   start N DESKTOP  get their session ready            go N             the screen is ready to be handed over
//! What it hears: `N ask ...`, `N tell ...`, `N warn ...`, `N ok`, `N no ...` and, if the desktop didn't start, `N back ...`

#[path = "../../pam.rs"]
#[allow(dead_code)]
mod pam;
#[path = "../../people.rs"]
mod people;
mod seat;
mod session;

use std::{
    fs,
    io::{Read, Write},
    os::{
        fd::{AsRawFd, IntoRawFd, OwnedFd},
        unix::{fs::{PermissionsExt, chown}, net::UnixStream, process::CommandExt},
    },
    path::Path,
    process::{Child, Command, ExitCode, Stdio},
    sync::atomic::{AtomicI32, Ordering::Relaxed},
    time::{Duration, Instant},
};

use crate::seat::{Cards, Front, Shown};

/// What is remembered between two starts.
const STATE: &str = "/var/lib/runewm-login";
const CONFIG: &str = "/etc/runewm/login.conf";
/// Nobody has this much to say in one line.
const LONGEST: usize = 8192;
/// How long a desktop may take to draw something. The login screen stays on the monitor that long.
const PATIENCE: Duration = Duration::from_secs(15);

/// A program we started, and the socket to it.
struct Line {
    child: Child,
    socket: UnixStream,
    heard: Vec<u8>,
}

impl Line {
    fn start(args: &[&str]) -> std::io::Result<Self> {
        let (ours, theirs) = UnixStream::pair()?;
        ours.set_nonblocking(true)?;
        let mut command = Command::new("/proc/self/exe");
        command.args(args).stdin(Stdio::from(OwnedFd::from(theirs)));
        // SAFETY: allowed between fork and exec: the handlers aren't theirs
        unsafe { command.pre_exec(|| { libc::signal(libc::SIGTERM, libc::SIG_DFL); libc::signal(libc::SIGCHLD, libc::SIG_DFL); Ok(()) }) };
        Ok(Self { child: command.spawn()?, socket: ours, heard: Vec::with_capacity(LONGEST * 2) })
    }

    fn say(&mut self, line: &str) {
        // a program that doesn't read is broken, and nobody waits for it
        let _ = self.socket.write_all(line.as_bytes()).and_then(|()| self.socket.write_all(b"\n"));
    }

    /// All lines that have come. Nothing if the other end is gone, or talks nonsense.
    fn hear(&mut self) -> Option<Vec<String>> {
        let mut piece = [0; 4096];
        let open = loop {
            match self.socket.read(&mut piece) {
                Ok(0) => break false,
                Ok(n) => {
                    if self.heard.len() + n > LONGEST {
                        break false;
                    }
                    self.heard.extend(&piece[..n]);
                }
                Err(err) if err.kind() == std::io::ErrorKind::WouldBlock => break true,
                Err(err) if err.kind() == std::io::ErrorKind::Interrupted => {}
                Err(_) => break false,
            }
        };
        pam::wipe(&mut piece);
        let whole = self.heard.iter().rposition(|b| *b == b'\n').map_or(0, |at| at + 1);
        let lines: Vec<String> = self.heard[..whole].split(|b| *b == b'\n').filter(|l| !l.is_empty()).map(|l| String::from_utf8_lossy(l).into_owned()).collect();
        let left = self.heard.len() - whole;
        self.heard.copy_within(whole.., 0);
        pam::wipe(&mut self.heard[left..]);
        self.heard.truncate(left);
        (open || !lines.is_empty()).then_some(lines)
    }

    fn stop(&mut self, signal: i32) {
        if let Ok(None) = self.child.try_wait() {
            // SAFETY: our own child, which nobody has waited for yet
            unsafe { libc::kill(self.child.id() as i32, signal) };
        }
    }
}

/// Somebody who is coming in, or is in already.
struct Visit {
    line: Line,
    number: u32,
    name: String,
    desktop: String,
    vt: i32,
    /// what logind calls it
    session: String,
    step: Step,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Step {
    /// PAM asks
    Asking,
    /// it was the right password
    Welcome,
    /// the session is being opened
    Opening,
    Ready,
    /// the desktop runs
    In,
}

/// The monitor goes from the login screen to a desktop.
struct Handing {
    cards: Cards,
    before: Vec<Shown>,
    since: Instant,
}

struct Service {
    vt: i32,
    /// open as long as we are here
    _console: fs::File,
    front: Front,
    greeter: Option<Line>,
    /// the login screen was asked to go
    leaving: bool,
    /// when it ended without being asked
    falls: Vec<Instant>,
    /// it may start again from then on
    again: Option<Instant>,
    coming: Option<Visit>,
    /// the login screen has said that it's ready
    go: bool,
    inside: Vec<Visit>,
    handing: Option<Handing>,
    /// The card behind the monitor, and which part of it. It stays open: when the last program lets go of a card,
    /// the kernel brings its text console back, and that is a black moment between two desktops.
    monitor: Option<(Cards, u32)>,
    /// when to look how the monitor is used
    learn: Option<Instant>,
}

fn note(text: impl std::fmt::Display) {
    eprintln!("runewm-login: {text}");
}

/// A name that can't be anything else, neither a path nor a flag.
fn sane(name: &str) -> bool {
    name.len() <= 64 && !name.starts_with('-') && !name.contains(['/', ':', '\0', '\n']) && !name.contains(char::is_control)
}

/// What `/var/lib/runewm-login/last` knows: who came last, and what everybody logged in to.
fn remember(name: &str, desktop: &str) {
    let path = Path::new(STATE).join("last");
    let old = fs::read_to_string(&path).unwrap_or_default();
    let mut all: Vec<String> = old.lines().filter(|l| l.starts_with("desktop ") && !l.starts_with(&format!("desktop {name} "))).map(String::from).collect();
    all.insert(0, format!("user {name}"));
    all.push(format!("desktop {name} {desktop}"));
    if let Err(err) = write_whole(&path, &(all.join("\n") + "\n")) {
        note(format!("can't remember {name}: {err}"));
    }
}

fn last_desktop(name: &str) -> Option<String> {
    let old = fs::read_to_string(Path::new(STATE).join("last")).ok()?;
    old.lines().find_map(|l| l.strip_prefix("desktop ")?.strip_prefix(name)?.strip_prefix(' ').map(String::from))
}

/// Either the old file or the new one, never half of it.
fn write_whole(path: &Path, text: impl AsRef<[u8]>) -> std::io::Result<()> {
    let new = path.with_extension("new");
    fs::write(&new, text)?;
    fs::set_permissions(&new, fs::Permissions::from_mode(0o644))?;
    fs::rename(new, path)
}

/// One of our own settings in the file of the login screen.
fn setting(text: &str, key: &str) -> Option<String> {
    text.lines().filter_map(|l| l.split_once('=')).filter(|(k, _)| k.trim() == key).map(|(_, v)| v.trim().to_string()).next_back().filter(|v| !v.is_empty() && v != "off")
}

static WAKE: AtomicI32 = AtomicI32::new(-1);
static STOP: AtomicI32 = AtomicI32::new(0);

extern "C" fn wake(signal: libc::c_int) {
    if signal != libc::SIGCHLD {
        STOP.store(signal, Relaxed);
    }
    // SAFETY: write is allowed in a signal handler, and the socket stays open for good
    unsafe { libc::write(WAKE.load(Relaxed), b"!".as_ptr().cast(), 1) };
}

/// What logind says about something, line by line.
fn logind(args: &[&str]) -> Vec<(String, String)> {
    let Ok(said) = Command::new("loginctl").args(args).stdin(Stdio::null()).stderr(Stdio::null()).output() else { return Vec::new() };
    String::from_utf8_lossy(&said.stdout).lines().filter_map(|l| l.split_once('=')).map(|(k, v)| (k.into(), v.into())).collect()
}

/// The console of a desktop that somebody has open on this computer's own monitor.
fn desktop_of(session: &str) -> Option<i32> {
    let all = logind(&["show-session", session, "-p", "Class", "-p", "Type", "-p", "Seat", "-p", "State", "-p", "VTNr"]);
    let is = |key: &str| all.iter().find(|(k, _)| k == key).map_or("", |(_, v)| v.as_str());
    let open = is("Class") == "user" && matches!(is("Type"), "wayland" | "x11") && is("Seat") == "seat0" && is("State") != "closing";
    is("VTNr").parse().ok().filter(|vt| open && *vt > 0)
}

impl Service {
    /// Where somebody has left a desktop open: its console, and what logind calls it. Not all of them have started here.
    fn where_is(&self, name: &str) -> Option<(i32, String)> {
        if let Some(there) = self.inside.iter().find(|v| v.name == name) {
            return Some((there.vt, there.session.clone()));
        }
        let all = logind(&["show-user", name, "-p", "Sessions"]);
        all.first()?.1.split(' ').find_map(|id| Some((desktop_of(id)?, id.to_string())))
    }

    fn start_greeter(&mut self) {
        self.again = None;
        self.leaving = false;
        self.hush();
        let vt = self.vt.to_string();
        let mut args = vec!["--greeter", vt.as_str()];
        // the third time in a row it may be the settings
        if self.falls.len() >= 2 {
            args.push("plain");
        }
        if self.monitor.is_some() {
            args.push("again");
        }
        match Line::start(&args) {
            Ok(line) => self.greeter = Some(line),
            Err(err) => {
                note(format!("the login screen doesn't start: {err}"));
                self.falls.push(Instant::now());
                self.again = Some(Instant::now() + Duration::from_secs(1));
            }
        }
    }

    fn tell(&mut self, number: u32, what: &str) {
        if let Some(greeter) = &mut self.greeter {
            greeter.say(&format!("{number} {what}"));
        }
    }

    /// Whoever isn't in yet has to start again.
    fn send_away(&mut self) {
        self.go = false;
        if let Some(mut visit) = self.coming.take() {
            visit.line.stop(libc::SIGTERM);
            // it has nothing to clean up that takes long
            let _ = visit.line.child.wait();
        }
    }

    fn begin(&mut self, number: u32, name: &str, auto: bool) {
        self.send_away();
        let vt = self.vt.to_string();
        match Line::start(&[if auto { "--session-auto" } else { "--session" }, vt.as_str(), name]) {
            Ok(line) => self.coming = Some(Visit { line, number, name: name.into(), desktop: String::new(), vt: 0, session: String::new(), step: Step::Asking }),
            Err(err) => {
                note(err);
                self.tell(number, "no The password can't be checked right now");
            }
        }
    }

    /// The login screen wants something. It may be broken or worse, so nothing is taken for granted.
    fn greeter_says(&mut self, line: &str) {
        let mut parts = line.splitn(3, ' ');
        let (word, number, rest) = (parts.next().unwrap_or(""), parts.next().and_then(|n| n.parse::<u32>().ok()), parts.next().unwrap_or(""));
        let Some(number) = number else { return };
        if word == "login" {
            if sane(rest) && self.handing.is_none() {
                self.begin(number, rest, false);
            }
            return;
        }
        let Some(visit) = self.coming.as_mut().filter(|v| v.number == number) else { return };
        match (word, visit.step) {
            ("answer", Step::Asking) => visit.line.say(rest),
            ("start", Step::Welcome) => self.open(rest),
            ("go", _) => {
                self.go = true;
                self.hand_over();
            }
            _ => {}
        }
    }

    /// They may come in, and have chosen where to.
    fn open(&mut self, desktop: &str) {
        // back to what they left open?
        let there = self.coming.as_ref().is_some_and(|v| self.where_is(&v.name).is_some());
        let Some(visit) = &mut self.coming else { return };
        let number = visit.number;
        if there {
            visit.step = Step::Ready;
            return;
        }
        if !people::desktops("/".as_ref()).iter().any(|d| d.id == desktop) {
            return self.tell(number, "back This desktop isn't installed anymore");
        }
        match seat::free_vt() {
            Ok(vt) => {
                (visit.vt, visit.step, visit.desktop) = (vt, Step::Opening, desktop.into());
                visit.line.say(&format!("start {vt} {desktop}"));
            }
            Err(err) => {
                note(&err);
                self.tell(number, "back There is no free console for a desktop");
            }
        }
    }

    fn visit_says(&mut self, line: &str) {
        let Some(visit) = &mut self.coming else { return };
        let number = visit.number;
        let (word, rest) = line.split_once(' ').unwrap_or((line, ""));
        match word {
            "ok" => {
                visit.step = Step::Welcome;
                visit.name = rest.into();
                self.tell(number, "ok");
            }
            "ready" => {
                visit.step = Step::Ready;
                visit.session = rest.into();
                self.hand_over();
            }
            "failed" => {
                note(format!("the session didn't start: {rest}"));
                self.tell(number, &format!("back {rest}"));
            }
            "up" => {}
            _ => self.tell(number, line),
        }
    }

    /// If both sides are ready, the monitor goes to the desktop.
    fn hand_over(&mut self) {
        if !self.go || self.coming.as_ref().is_none_or(|v| v.step != Step::Ready) {
            return;
        }
        self.go = false;
        let Some(mut visit) = self.coming.take() else { return };
        // the login screen has the cards, so looking at them is safe
        let cards = Cards::look();
        // no console of its own: there was one already
        if visit.vt == 0 {
            visit.line.stop(libc::SIGTERM);
            let _ = visit.line.child.wait();
            let Some((vt, session)) = self.where_is(&visit.name) else {
                return self.tell(visit.number, "back Something went wrong. Try again");
            };
            note(format!("{} is back", visit.name));
            // the password was right, so their lock screen doesn't have to ask again
            if !session.is_empty() {
                let _ = Command::new("loginctl").args(["unlock-session", &session]).stdin(Stdio::null()).status();
            }
            self.bring_up(vt, cards);
            return;
        }
        note(format!("{} comes in: {} on console {}", visit.name, visit.desktop, visit.vt));
        remember(&visit.name, &visit.desktop);
        if let Err(err) = seat::no_text(visit.vt) {
            note(format!("console {}: {err}", visit.vt));
        }
        self.bring_up(visit.vt, cards);
        visit.line.say("go");
        visit.step = Step::In;
        self.inside.push(visit);
    }

    fn bring_up(&mut self, vt: i32, cards: Cards) {
        if let Err(err) = seat::switch_to(vt) {
            note(format!("can't go to console {vt}: {err}"));
        }
        if !self.front.wait_for(vt, Duration::from_secs(3)) {
            note(format!("console {vt} doesn't come to the front"));
        }
        self.handing = Some(Handing { before: cards.shown(), cards, since: Instant::now() });
    }

    /// Once the desktop shows something, nobody needs the login screen anymore. Until then it is what the monitor shows.
    fn watch_monitor(&mut self) {
        let Some(handing) = &self.handing else { return };
        let now = handing.cards.shown();
        let new = now.iter().find(|n| !handing.before.contains(n)).copied();
        if new.is_none() && handing.since.elapsed() < PATIENCE {
            return;
        }
        let Some(handing) = self.handing.take() else { return };
        if new.is_none() {
            note("the desktop shows nothing yet, but the login screen goes now");
        }
        if let Some((card, part, _)) = new.or(handing.before.first().copied()) {
            self.monitor = Some((handing.cards.only(card), part));
            self.learn = Some(Instant::now() + Duration::from_secs(5));
        }
        self.leaving = true;
        if let Some(greeter) = &mut self.greeter {
            greeter.stop(libc::SIGTERM);
        }
    }

    /// Writes down how the monitor is used, so the next login screen uses it the same way and nothing has to change in between.
    fn learn_mode(&mut self) {
        if self.learn.is_none_or(|when| Instant::now() < when) {
            return;
        }
        self.learn = Some(Instant::now() + Duration::from_secs(300));
        let front = self.front.vt();
        if front != self.vt {
            self.hush();
        }
        // only what a desktop shows counts, not a text console
        if !self.inside.iter().any(|v| v.vt == front) {
            return;
        }
        let Some(lines) = self.monitor.as_ref().and_then(|(cards, part)| Some(seat::lines(&cards.mode(*part)?))) else { return };
        let path = Path::new(STATE).join("screen");
        if fs::read_to_string(&path).ok().as_deref() != Some(&lines)
            && let Err(err) = write_whole(&path, &lines)
        {
            note(format!("can't remember the screen: {err}"));
        }
    }

    /// Looks who has ended.
    fn count_heads(&mut self) {
        if let Some(visit) = &mut self.coming
            && let Ok(Some(status)) = visit.line.child.try_wait()
        {
            // the last words may still be on their way
            let words = visit.line.hear().unwrap_or_default();
            words.iter().for_each(|line| self.visit_says(line));
            if let Some(visit) = self.coming.take() {
                self.go = false;
                if matches!(visit.step, Step::Opening | Step::Ready) || !status.success() && status.code().is_none() {
                    self.tell(visit.number, "back Something went wrong. Try again");
                }
            }
        }
        let mut gone = Vec::new();
        self.inside.retain_mut(|visit| match visit.line.child.try_wait() {
            Ok(Some(_)) | Err(_) => {
                gone.push((visit.vt, visit.number, visit.name.clone()));
                false
            }
            Ok(None) => true,
        });
        for (vt, number, name) in gone {
            note(format!("{name} is gone"));
            // it ended before it showed anything
            if self.handing.take().is_some() {
                self.tell(number, "back The desktop closed right away. Try again, or choose another one");
            }
            if self.front.vt() == vt
                && let Err(err) = seat::switch_to(self.vt)
            {
                note(format!("can't go back to console {}: {err}", self.vt));
            }
        }
        if let Some(greeter) = &mut self.greeter
            && let Ok(Some(status)) = greeter.child.try_wait()
        {
            self.greeter = None;
            self.send_away();
            if !self.leaving {
                note(format!("the login screen ended by itself: {status}"));
                self.falls.retain(|t| t.elapsed() < Duration::from_secs(60));
                self.falls.push(Instant::now());
                self.again = Some(Instant::now() + Duration::from_millis(300));
            }
            self.leaving = false;
            // logind brings the text back when it goes
            self.hush();
        }
    }

    /// No text on our console, so nothing flashes when somebody logs out and the monitor comes back here.
    fn hush(&self) {
        if let Err(err) = seat::no_text(self.vt) {
            note(format!("console {}: {err}", self.vt));
        }
    }

    /// The login screen has to be there whenever its console is in front.
    fn keep_greeter(&mut self) -> Result<(), String> {
        if self.greeter.is_some() || self.again.is_some_and(|t| Instant::now() < t) || self.handing.is_some() || self.coming.is_some() || self.front.vt() != self.vt {
            return Ok(());
        }
        if self.falls.len() >= 5 {
            return Err("the login screen ends again and again".into());
        }
        self.start_greeter();
        Ok(())
    }

    /// How long nothing has to be looked at.
    fn pause(&self) -> i32 {
        if self.handing.is_some() {
            return 40;
        }
        let next = [self.again, self.learn].into_iter().flatten().min();
        next.map_or(-1, |t| t.saturating_duration_since(Instant::now()).as_millis() as i32 + 1)
    }

    fn run(&mut self, signals: &mut UnixStream) -> Result<(), String> {
        loop {
            self.keep_greeter()?;
            let look = |fd: i32, events: i16| libc::pollfd { fd, events, revents: 0 };
            // a file in /sys says that it has changed with an error
            let mut all = vec![look(signals.as_raw_fd(), libc::POLLIN), look(self.front.as_raw_fd(), libc::POLLPRI | libc::POLLERR)];
            all.extend(self.greeter.iter().map(|g| look(g.socket.as_raw_fd(), libc::POLLIN)));
            all.extend(self.coming.iter().map(|v| look(v.line.socket.as_raw_fd(), libc::POLLIN)));
            // SAFETY: as many as there are
            unsafe { libc::poll(all.as_mut_ptr(), all.len() as _, self.pause()) };
            let _ = signals.read(&mut [0; 64]);
            if STOP.load(Relaxed) != 0 {
                return Ok(());
            }
            // reading it is what makes it quiet again
            self.front.vt();
            if let Some(greeter) = &mut self.greeter {
                match greeter.hear() {
                    Some(lines) => for mut line in lines {
                        self.greeter_says(&line);
                        // SAFETY: zeros are valid text
                        pam::wipe(unsafe { line.as_mut_vec() });
                    },
                    // it is gone, or as good as
                    None => greeter.stop(libc::SIGKILL),
                }
            }
            if let Some(visit) = &mut self.coming {
                match visit.line.hear() {
                    Some(lines) => lines.iter().for_each(|line| self.visit_says(line)),
                    None => visit.line.stop(libc::SIGKILL),
                }
            }
            self.count_heads();
            self.watch_monitor();
            self.learn_mode();
        }
    }

    fn stop(&mut self) {
        self.send_away();
        let mut all: Vec<Line> = self.greeter.take().into_iter().chain(self.inside.drain(..).map(|v| v.line)).collect();
        all.iter_mut().for_each(|line| line.stop(libc::SIGTERM));
        let end = Instant::now() + Duration::from_secs(5);
        while Instant::now() < end && all.iter_mut().any(|line| matches!(line.child.try_wait(), Ok(None))) {
            std::thread::sleep(Duration::from_millis(20));
        }
        all.iter_mut().for_each(|line| line.stop(libc::SIGKILL));
    }
}

/// The folder where the login screen keeps its own things, such as the driver's cache.
fn make_home() -> std::io::Result<()> {
    let name = std::ffi::CString::new(session::GREETER)?;
    // SAFETY: the entry is only read before anybody asks for another one
    let ids = unsafe { libc::getpwnam(name.as_ptr()).as_ref().map(|e| (e.pw_uid, e.pw_gid, std::ffi::CStr::from_ptr(e.pw_dir).to_string_lossy().into_owned())) };
    let Some((uid, gid, home)) = ids else { return Err(std::io::Error::other(format!("there is no account {}", session::GREETER))) };
    fs::create_dir_all(&home)?;
    chown(&home, Some(uid), Some(gid))?;
    fs::set_permissions(&home, fs::Permissions::from_mode(0o700))
}

fn serve(vt: i32) -> Result<(), String> {
    fs::create_dir_all(STATE).map_err(|err| format!("{STATE}: {err}"))?;
    make_home().map_err(|err| err.to_string())?;
    let (mut ours, theirs) = UnixStream::pair().map_err(|err| err.to_string())?;
    let _ = (ours.set_nonblocking(true), theirs.set_nonblocking(true));
    WAKE.store(theirs.into_raw_fd(), Relaxed);
    for signal in [libc::SIGCHLD, libc::SIGTERM, libc::SIGINT, libc::SIGHUP] {
        // SAFETY: the handler only writes to a socket
        unsafe { libc::signal(signal, wake as *const () as libc::sighandler_t) };
    }
    // SAFETY: see there
    unsafe { libc::signal(libc::SIGUSR1, seat::may_leave as *const () as libc::sighandler_t) };
    seat::wait_for_card(Duration::from_secs(10));
    let front = Front::new().map_err(|err| format!("no consoles: {err}"))?;
    let mut service = Service {
        vt, _console: seat::tty(vt).map_err(|err| format!("console {vt}: {err}"))?, front, greeter: None, leaving: false, falls: Vec::new(), again: None, coming: None, go: false, inside: Vec::new(), handing: None, monitor: None, learn: None,
    };
    // before the picture of the start-up goes, so there is no text in between
    seat::no_text(vt).map_err(|err| format!("console {vt}: {err}"))?;
    if people::there("plymouth") {
        let _ = Command::new("plymouth").args(["quit", "--retain-splash"]).stdin(Stdio::null()).status();
    }
    // after a crash of ours somebody may be working there, and doesn't have to notice
    let front = service.front.vt();
    if front != vt && logind(&["show-seat", "seat0", "-p", "ActiveSession"]).first().and_then(|(_, id)| desktop_of(id)) == Some(front) {
        note(format!("somebody is on console {front} already"));
        return service.until_the_end(&mut ours);
    }
    seat::switch_to(vt).map_err(|err| format!("console {vt}: {err}"))?;
    service.front.wait_for(vt, Duration::from_secs(3));
    if let Some(name) = setting(&fs::read_to_string(CONFIG).unwrap_or_default(), "auto_login").filter(|n| sane(n)) {
        service.come_right_in(&name, &mut ours);
    }
    service.until_the_end(&mut ours)
}

impl Service {
    fn until_the_end(mut self, signals: &mut UnixStream) -> Result<(), String> {
        let end = self.run(signals);
        self.stop();
        if end.is_err() {
            seat::text(self.vt);
        }
        end
    }

    /// Nobody is asked, but only once: after logging out the login screen is there.
    fn come_right_in(&mut self, name: &str, signals: &mut UnixStream) {
        let all = people::desktops("/".as_ref());
        let wish = last_desktop(name).filter(|id| all.iter().any(|d| d.id == *id));
        let Some(desktop) = wish.or(all.iter().find(|d| d.id == "runewm").or(all.first()).map(|d| d.id.clone())) else { return };
        self.begin(0, name, true);
        let end = Instant::now() + Duration::from_secs(20);
        while Instant::now() < end && self.coming.is_some() {
            let _ = signals.read(&mut [0; 64]);
            if let Some(lines) = self.coming.as_mut().and_then(|v| v.line.hear()) {
                lines.iter().for_each(|line| self.visit_says(line));
            }
            if self.coming.as_ref().is_some_and(|v| v.step == Step::Welcome) {
                self.open(&desktop);
                self.go = true;
            }
            self.count_heads();
            std::thread::sleep(Duration::from_millis(10));
        }
        if self.coming.is_some() {
            note(format!("{name} can't come in by themselves"));
            self.send_away();
        }
    }
}

/// `use` and `leave`: which login screen the computer starts with.
fn systemctl(args: &[&str]) -> Result<(), String> {
    match Command::new("systemctl").args(args).stdin(Stdio::null()).status() {
        Ok(status) if status.success() => Ok(()),
        Ok(status) => Err(format!("systemctl {} didn't work: {status}", args.join(" "))),
        Err(err) => Err(format!("systemctl: {err}")),
    }
}

/// The login screen that is set up now.
fn current() -> Option<String> {
    let link = fs::read_link("/etc/systemd/system/display-manager.service").ok()?;
    Some(link.file_name()?.to_string_lossy().into_owned())
}

/// How far this computer starts by itself. Without `graphical.target` there is no login screen.
fn target() -> Option<String> {
    let said = Command::new("systemctl").arg("get-default").output().ok()?;
    Some(String::from_utf8_lossy(&said.stdout).trim().to_string()).filter(|t| !t.is_empty())
}

fn take_over() -> Result<(), String> {
    let now = current();
    if now.as_deref() == Some("runewm-login.service") {
        println!("RuneWM's login screen is set up already.");
        return Ok(());
    }
    let (before, target) = (now, target().unwrap_or_default());
    fs::create_dir_all(STATE).map_err(|err| err.to_string())?;
    make_home().map_err(|err| err.to_string())?;
    // for the way back
    write_whole(&Path::new(STATE).join("before"), format!("{}\n{target}\n", before.as_deref().unwrap_or("-"))).map_err(|err| err.to_string())?;
    if let Some(before) = &before {
        systemctl(&["disable", before])?;
    }
    if let Err(err) = systemctl(&["enable", "runewm-login.service"]) {
        // never leave a computer without any
        if let Some(before) = &before {
            let _ = systemctl(&["enable", before]);
        }
        return Err(err);
    }
    if target != "graphical.target" {
        systemctl(&["set-default", "graphical.target"])?;
    }
    println!("From the next start on, RuneWM's login screen is there.{}", before.map(|b| format!(" `runewm-login leave` brings {} back.", b.trim_end_matches(".service"))).unwrap_or_default());
    Ok(())
}

fn go_back() -> Result<(), String> {
    let path = Path::new(STATE).join("before");
    let old = fs::read_to_string(&path).unwrap_or_default();
    let mut old = old.lines();
    let (before, target) = (old.next().filter(|b| b.ends_with(".service")), old.next().filter(|t| t.ends_with(".target")));
    systemctl(&["disable", "runewm-login.service"])?;
    if let Some(target) = target.filter(|t| *t != "graphical.target") {
        systemctl(&["set-default", target])?;
    }
    match before {
        Some(before) => {
            systemctl(&["enable", before])?;
            println!("From the next start on, {} is there again.", before.trim_end_matches(".service"));
        }
        None => println!("From the next start on, you log in on the text console again."),
    }
    let _ = fs::remove_file(path);
    Ok(())
}

/// Changes our lines in the settings of the login screen, and keeps the others.
fn rewrite(change: impl FnOnce(Vec<String>) -> Vec<String>) -> Result<(), String> {
    let old = fs::read_to_string(CONFIG).unwrap_or_default();
    let path = Path::new(CONFIG);
    let new = change(old.lines().map(String::from).collect());
    fs::create_dir_all(path.parent().unwrap_or(path)).and_then(|()| write_whole(path, &(new.join("\n") + "\n"))).map_err(|err| format!("{CONFIG}: {err}"))
}

fn is_auto(line: &str) -> bool {
    line.split('=').next().is_some_and(|key| key.trim() == "auto_login")
}

/// The lines of a look, or why they aren't one. Somebody typed the password of an administrator for this, but that doesn't make it a program.
fn look_lines(text: &str) -> Result<Vec<String>, String> {
    let mut all = Vec::new();
    for line in text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')) {
        let (key, value) = line.split_once('=').map(|(k, v)| (k.trim(), v.trim())).ok_or_else(|| format!("{line:?} isn't a setting"))?;
        let plain = !key.is_empty() && key.len() <= 40 && key.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_') && !value.contains(char::is_control);
        if !plain || value.len() > 1000 || all.len() >= 300 || matches!(key, "auto_login" | "start" | "bind" | "on" | "env" | "module" | "widget" | "include" | "source") {
            return Err(format!("{key:?} isn't for the login screen"));
        }
        all.push(format!("{key} = {value}"));
    }
    Ok(all)
}

/// `wear`: the look that comes in is the one of the login screen from now on. Nothing is the usual one.
fn wear() -> Result<(), String> {
    let mut all = Vec::new();
    std::io::stdin().take(LARGEST + 1).read_to_end(&mut all).map_err(|err| err.to_string())?;
    let (text, picture) = apart(&all)?;
    let look = look_lines(text)?;
    let folder = Path::new(CONFIG).parent().unwrap_or("/".as_ref());
    // a picture comes with its bytes, so nobody makes us open a file of theirs, and it only gets a name of this kind
    let name = look.iter().find_map(|l| l.strip_prefix("wallpaper = ")).and_then(|p| Path::new(p).strip_prefix(folder).ok()?.to_str()).filter(|n| is_ours(n));
    match (name, picture) {
        (Some(name), Some(picture)) => fs::create_dir_all(folder).and_then(|()| write_whole(&folder.join(name), picture)).map_err(|err| format!("{name}: {err}"))?,
        (None, None) => {}
        _ => return Err("the picture and its name don't belong together".into()),
    }
    let name = name.map(String::from);
    rewrite(|old| old.into_iter().filter(|l| is_auto(l)).chain(look).collect())?;
    // the ones before
    for old in fs::read_dir(folder).into_iter().flatten().flatten() {
        let old_name = old.file_name().to_string_lossy().into_owned();
        if is_ours(&old_name) && Some(&old_name) != name.as_ref() {
            let _ = fs::remove_file(old.path());
        }
    }
    Ok(())
}

/// Bigger than any picture that fits a monitor.
const LARGEST: u64 = 64 << 20;

/// Whether a file is a picture we have put there: `login-`, sixteen digits, `.png`.
fn is_ours(name: &str) -> bool {
    name.strip_prefix("login-").and_then(|n| n.strip_suffix(".png")).is_some_and(|n| n.len() == 16 && n.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)))
}

/// The lines of a look, and the picture that may follow after a line that says so.
fn apart(all: &[u8]) -> Result<(&str, Option<&[u8]>), String> {
    const MARK: &[u8] = b"\npicture\n";
    let at = all.windows(MARK.len()).take(100_000).position(|w| w == MARK);
    let (text, picture) = at.map_or((all, None), |at| (&all[..at], Some(&all[at + MARK.len()..])));
    if text.len() > 100_000 || all.len() as u64 > LARGEST {
        return Err("that is too much for a look".into());
    }
    if picture.is_some_and(|p| !p.starts_with(b"\x89PNG\r\n\x1a\n")) {
        return Err("the picture isn't a PNG".into());
    }
    Ok((std::str::from_utf8(text).map_err(|err| err.to_string())?, picture))
}

/// `auto NAME`, or `auto off`: who comes in without a password when the computer starts.
fn auto(name: &str) -> Result<(), String> {
    if name != "off" && !people::everybody("/".as_ref()).iter().any(|a| a.name == name) {
        return Err(format!("nobody here is called {name:?}"));
    }
    rewrite(|old| (name != "off").then(|| format!("auto_login = {name}")).into_iter().chain(old.into_iter().filter(|l| !is_auto(l))).collect())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let vt = |text: &str| text.parse::<i32>().ok().filter(|n| (1..=63).contains(n));
    // SAFETY: it only tells who we are
    let root = unsafe { libc::geteuid() } == 0;
    // passwords go through here, and none of them may end up in the file of a crash; programs we start aren't affected
    // SAFETY: only a number
    unsafe { libc::prctl(libc::PR_SET_DUMPABLE, 0) };
    // the settings window asks through pkexec, and gets nothing but what it is for
    let asked = std::env::var_os("PKEXEC_UID").is_some();
    let done = match args[..] {
        _ if asked && !matches!(args[..], ["use" | "leave" | "wear"] | ["auto", _]) => Err("not this way".into()),
        ["--version" | "-V"] => { println!("runewm-login {}", env!("CARGO_PKG_VERSION")); Ok(()) }
        ["people"] => {
            people::everybody("/".as_ref()).iter().for_each(|a| println!("{} ({})", a.name, a.says));
            people::desktops("/".as_ref()).iter().for_each(|d| println!("{}: {}", d.id, d.exec));
            Ok(())
        }
        [_, ..] | [] if !root => Err("this needs root: it lets people in".into()),
        ["--session", at, name] => return ExitCode::from(session::session(name, vt(at).unwrap_or(1), false) as u8),
        ["--session-auto", at, name] => return ExitCode::from(session::session(name, vt(at).unwrap_or(1), true) as u8),
        ["--greeter", at, ref how @ ..] => return ExitCode::from(session::greeter(vt(at).unwrap_or(1), how) as u8),
        [] => serve(1),
        ["--vt", at] if vt(at).is_some() => serve(vt(at).unwrap_or(1)),
        ["use"] => take_over(),
        ["wear"] => wear(),
        ["auto", name] => auto(name),
        ["leave"] => go_back(),
        _ => Err("usage: runewm-login [use | leave | auto NAME | auto off | wear < SETTINGS | people | --vt N]".into()),
    };
    match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            note(err);
            // systemd doesn't try again after this, but starts the text console
            ExitCode::from(4)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_look_is_only_a_look() {
        assert_eq!(look_lines("accent=#ff0000\n\n# no\n lock_dim = 10 \n"), Ok(vec!["accent = #ff0000".into(), "lock_dim = 10".into()]));
        for bad in ["start = evil", "bind = super+x exec evil", "auto_login = root", "include = /etc/shadow", "nothing", "a b = 1", "= 1", "../x = 1", "snow = a\tb"] {
            assert!(look_lines(bad).is_err(), "{bad}");
        }
        assert!(look_lines(&"snow = on\n".repeat(301)).is_err());
        assert!(is_auto("auto_login=x") && is_auto(" auto_login = x") && !is_auto("auto = x"));
    }

    #[test]
    fn a_picture_comes_last() {
        let png = b"\x89PNG\r\n\x1a\n\xff\npicture\n";
        let with = |mark: &str, data: &[u8]| [b"snow = off".as_slice(), mark.as_bytes(), data].concat();
        assert_eq!(apart(b"snow = off\n"), Ok(("snow = off\n", None)));
        assert_eq!(apart(&with("\npicture\n", png)), Ok(("snow = off", Some(png.as_slice()))));
        for bad in [with("\npicture\n", b"GIF89a"), with("\npicture\n", b""), with("\n", png), vec![b'a'; 100_001]] {
            assert!(apart(&bad).is_err(), "{:?}", &bad[..bad.len().min(40)]);
        }
        assert!(is_ours("login-0123456789abcdef.png"));
        for bad in ["login.conf", "login-.png", "login-0123456789ABCDEF.png", "login-0123456789abcde/.png", "../login-0123456789abcdef.png", "login-0123456789abcdef.png.new"] {
            assert!(!is_ours(bad), "{bad}");
        }
    }

    #[test]
    fn names_that_are_names() {
        for good in ["ann", "tess.ter", "", "ünal", "a b"] {
            assert!(sane(good), "{good}");
        }
        for bad in ["-f", "../etc", "a:b", "a\nb", "a\0b", &"x".repeat(65)] {
            assert!(!sane(bad), "{bad:?}");
        }
    }

    #[test]
    fn our_own_settings() {
        let text = "theme = yuki\nauto_login = ann\n# auto_login = eve\n auto_login=tess \n";
        assert_eq!(setting(text, "auto_login").as_deref(), Some("tess"));
        assert_eq!((setting(text, "auto"), setting("auto_login = off\n", "auto_login"), setting("auto_login =\n", "auto_login")), (None, None, None));
    }

    #[test]
    fn lines_in_pieces() {
        let (ours, mut theirs) = UnixStream::pair().unwrap();
        ours.set_nonblocking(true).unwrap();
        let mut line = Line { child: Command::new("true").spawn().unwrap(), socket: ours, heard: Vec::with_capacity(LONGEST * 2) };
        theirs.write_all(b"login 1 ann\nans").unwrap();
        assert_eq!(line.hear().unwrap(), ["login 1 ann"]);
        assert!(line.hear().unwrap().is_empty());
        theirs.write_all(b"wer 1 x y\n").unwrap();
        assert_eq!(line.hear().unwrap(), ["answer 1 x y"]);
        // nothing of it is left
        assert!(line.heard.is_empty() && unsafe { std::slice::from_raw_parts(line.heard.as_ptr(), 12) }.iter().all(|b| *b == 0));
        // somebody who never ends a line is thrown out
        theirs.write_all(&vec![b'x'; LONGEST + 1]).unwrap();
        assert!(line.hear().is_none());
        let (ours, theirs) = UnixStream::pair().unwrap();
        ours.set_nonblocking(true).unwrap();
        line = Line { child: Command::new("true").spawn().unwrap(), socket: ours, heard: Vec::new() };
        drop(theirs);
        assert!(line.hear().is_none());
        let _ = line.child.wait();
    }
}
