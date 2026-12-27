mod apps;
mod art;
mod backend;
mod canvas;
mod config;
mod cursor;
mod frame;
mod handlers;
mod input;
mod ipc;
mod keys;
mod layout;
mod lock;
mod menu;
mod motion;
mod notes;
mod render;
mod screencopy;
mod shell;
mod snow;
mod state;
mod stats;
mod text;
mod theme;
mod ui;
mod xwayland;

use std::{
    error::Error,
    fs::File,
    os::{fd::IntoRawFd, unix::net::UnixStream},
    path::PathBuf,
    process::{Command, ExitCode, Stdio},
    sync::{Mutex, atomic::{AtomicI32, Ordering}},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use smithay::reexports::{
    calloop::{
        EventLoop, Interest, LoopHandle, Mode, PostAction,
        generic::Generic,
        timer::{TimeoutAction, Timer},
    },
    wayland_server::Display,
};
use tracing_subscriber::EnvFilter;

use crate::{
    backend::{Backend, drm::Drm, headless::Headless, winit::Winit},
    state::Rune,
};

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["msg", _, ..] => ipc::send(&args[1..]),
        [] if set("WAYLAND_DISPLAY") || set("DISPLAY") => run(Place::Window),
        [] => run(Place::Screen),
        ["--headless"] => run(Place::Nowhere),
        _ => Err("usage: runewm [--headless | msg <command>]".into()),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("runewm: {err}");
            ExitCode::FAILURE
        }
    }
}

fn set(var: &str) -> bool {
    std::env::var_os(var).is_some_and(|v| !v.is_empty())
}

#[derive(PartialEq)]
enum Place {
    Screen,
    Window,
    Nowhere,
}

/// On the real screen nobody can read what is printed, so it goes to a file. The one before is kept.
fn log_file() -> Result<File, Box<dyn Error>> {
    let dir = std::env::var_os("XDG_STATE_HOME").map(PathBuf::from).unwrap_or_else(|| {
        PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".local/state")
    }).join("runewm");
    let log = dir.join("log");
    std::fs::create_dir_all(&dir)?;
    let _ = std::fs::rename(&log, dir.join("log.old"));
    eprintln!("runewm: writing to {}", log.display());
    Ok(File::create(log)?)
}

/// Lets programs that systemd or D-Bus start find this desktop.
fn announce(state: &Rune, on: bool) {
    let vars = "WAYLAND_DISPLAY DISPLAY XDG_CURRENT_DESKTOP XDG_SESSION_TYPE";
    if !on {
        return state.spawn(&format!("systemctl --user unset-environment {vars}"));
    }
    state.spawn(&format!("dbus-update-activation-environment --systemd {vars}"));
}

/// Whether another desktop of this user is already running, whose programs must keep finding it.
fn other_desktop() -> bool {
    let Ok(out) = Command::new("systemctl").args(["--user", "show-environment"]).stdin(Stdio::null()).output() else {
        return false;
    };
    let text = String::from_utf8_lossy(&out.stdout);
    let runtime = PathBuf::from(std::env::var_os("XDG_RUNTIME_DIR").unwrap_or_default());
    text.lines()
        .find_map(|line| line.strip_prefix("WAYLAND_DISPLAY="))
        .is_some_and(|name| UnixStream::connect(runtime.join(name)).is_ok())
}

static STOP: AtomicI32 = AtomicI32::new(-1);

extern "C" fn stop(_: libc::c_int) {
    // SAFETY: write is allowed in a signal handler, and the socket stays open for good
    unsafe { libc::write(STOP.load(Ordering::Relaxed), b"!".as_ptr().cast(), 1) };
}

/// Leaves properly when asked to stop. A handler, because blocked signals would be passed on to every app.
fn stop_on_signals(handle: &LoopHandle<'static, Rune>) -> Result<(), Box<dyn Error>> {
    let (ours, theirs) = UnixStream::pair()?;
    theirs.set_nonblocking(true)?;
    STOP.store(theirs.into_raw_fd(), Ordering::Relaxed);
    handle.insert_source(Generic::new(ours, Interest::READ, Mode::Level), |_, _, state| {
        state.running = false;
        Ok(PostAction::Remove)
    })?;
    for signal in [libc::SIGTERM, libc::SIGINT, libc::SIGHUP] {
        // SAFETY: the handler only writes to a socket
        unsafe { libc::signal(signal, stop as *const () as libc::sighandler_t) };
    }
    Ok(())
}

fn run(place: Place) -> Result<(), Box<dyn Error>> {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("warn,runewm=info"));
    let log = tracing_subscriber::fmt().with_env_filter(filter);
    if place == Place::Screen {
        log.with_ansi(false).with_writer(Mutex::new(log_file()?)).init();
    } else {
        log.with_writer(std::io::stderr).init();
    }

    state::raise_file_limit();
    // asked before our own socket exists: it may get the name the last desktop left behind
    let announced = place == Place::Screen && !other_desktop();
    let mut events: EventLoop<'static, Rune> = EventLoop::try_new()?;
    let handle = events.handle();
    let (backend, screen) = match place {
        Place::Screen => (Backend::Drm(Box::new(Drm::new(&handle)?)), None),
        Place::Window => {
            let (window, size) = Winit::new(&handle)?;
            (Backend::Winit(Box::new(window)), Some(("window", size, 60_000)))
        }
        Place::Nowhere => {
            let size = (1920, 1080).into();
            (Backend::Headless(Box::new(Headless::new(size)?)), Some(("headless", size, 100_000)))
        }
    };
    let mut state = Rune::new(handle.clone(), Display::new()?, backend)?;
    match screen {
        Some((name, size, refresh)) => state.set_screen(name, size, refresh, (0, 0)),
        None => state.find_monitor(),
    }
    state.offer_formats();
    state.poke_stats = Some(stats::start(&handle));
    state.start_xwayland();
    state.load_paper();
    state.show_wrong();
    if let Err(err) = config::Config::watch(&handle) {
        tracing::warn!("changes to the settings need a restart: {err}");
    }
    if announced {
        announce(&state, true);
    }
    // in a window, the desktop around it already does these
    if !state.backend.is_window() {
        notes::start(&handle);
        for command in state.config.start.clone() {
            state.spawn(&command);
        }
    }
    // the clock turns over on the minute
    let to_next = || Duration::from_secs(60 - SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() % 60));
    handle.insert_source(Timer::from_duration(to_next()), move |_, _, state| {
        state.queue_redraw();
        TimeoutAction::ToDuration(to_next())
    }).map_err(|err| err.error)?;
    stop_on_signals(&handle)?;
    let _socket = ipc::listen(&handle, &state.socket)?;

    while state.running {
        state.tidy();
        state.redraw_if_needed();
        state.dh.flush_clients()?;
        events.dispatch(None, &mut state)?;
    }
    if announced {
        announce(&state, false);
    }
    Ok(())
}
