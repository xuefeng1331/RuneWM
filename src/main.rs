mod apps;
mod art;
mod asks;
mod backend;
mod bar;
mod blue;
mod bridge;
mod bus;
mod calls;
mod browse;
mod canvas;
mod cast;
mod chimes;
mod clips;
mod config;
mod control;
mod cursor;
mod desk;
mod dock;
mod display;
mod drops;
mod files;
mod frame;
mod gate;
mod handy;
mod handlers;
mod ime;
mod input;
mod ipc;
mod keys;
mod launch;
mod lens;
mod layout;
mod lists;
mod looks;
mod lock;
mod login;
mod me;
mod logind;
mod menu;
mod modules;
mod motion;
mod net;
mod news;
mod notes;
mod overview;
// the service behind the login screen uses the rest of these two
#[allow(dead_code)]
mod pam;
#[allow(dead_code)]
mod people;
mod own;
mod panel;
mod players;
mod places;
mod quick;
mod profiles;
mod render;
mod resets;
mod rules;
mod screencopy;
mod scribe;
mod session;
mod settings;
mod shapes;
mod share;
mod shell;
mod signs;
mod snap;
mod snow;
mod sound;
mod source;
mod state;
mod stats;
mod swipe;
mod text;
mod theme;
mod tips;
mod tray;
mod typing;
mod ui;
mod ways;
mod walk;
mod weather;
mod widgets;
mod xwayland;

use std::{
    error::Error,
    fs::File,
    os::{fd::IntoRawFd, unix::{fs::PermissionsExt, net::UnixStream}},
    path::PathBuf,
    process::ExitCode,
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
    session::Session,
    state::Rune,
};

fn main() -> ExitCode {
    // without it the settings would go into the folder this was started from
    if !set("HOME") {
        // SAFETY: there is only this thread yet
        unsafe { std::env::remove_var("HOME") };
        if let Some(home) = std::env::home_dir() {
            unsafe { std::env::set_var("HOME", home) };
        }
    }
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["msg", _, ..] => ipc::send(&args[1..]),
        ["--version" | "-V"] => {
            println!("RuneWM {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        [] if set("WAYLAND_DISPLAY") || set("DISPLAY") => run(Place::Window, Session::Guest),
        [] => run(Place::Screen, Session::Alone),
        // the lock screen asks this one about the password
        ["--ask-pam"] => std::process::exit(pam::helper()),
        // looks after the console while the screen is locked
        ["--sentry", shell] => std::process::exit(lock::sentry(shell.parse().unwrap_or(0))),
        ["--weather", place, units] => std::process::exit(weather::helper(place, units)),
        // started by runewm-login
        ["--login"] => {
            login::prepare();
            run(Place::Screen, Session::Login)
        }
        ["--headless", "--login"] => {
            login::prepare();
            run(Place::Nowhere, Session::Login)
        }
        ["--headless"] => run(Place::Nowhere, Session::Test),
        // the tests, as if another desktop was running
        ["--headless", "--beside"] => run(Place::Nowhere, Session::Beside),
        _ => Err("usage: runewm [--version | --headless | msg <command>]".into()),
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

pub fn log_path() -> PathBuf {
    std::env::var_os("XDG_STATE_HOME").map(PathBuf::from).unwrap_or_else(|| {
        PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".local/state")
    }).join("runewm/log")
}

/// On the real screen nobody can read what is printed, so it goes to a file. The one before is kept.
fn log_file() -> Result<File, Box<dyn Error>> {
    let log = log_path();
    let folder = log.parent().unwrap();
    std::fs::create_dir_all(folder)?;
    // it knows the names of windows and programs, and that is nobody else's business
    if let Err(err) = std::fs::set_permissions(folder, std::fs::Permissions::from_mode(0o700)) {
        eprintln!("runewm: others may look into {}: {err}", folder.display());
    }
    let _ = std::fs::rename(&log, log.with_extension("old"));
    eprintln!("runewm: writing to {}", log.display());
    Ok(File::create(log)?)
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

fn run(place: Place, session: Session) -> Result<(), Box<dyn Error>> {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("warn,runewm=info"));
    let log = tracing_subscriber::fmt().with_env_filter(filter);
    let login = session == Session::Login;
    // what the login screen says goes to the journal
    if place == Place::Screen && !login {
        log.with_ansi(false).with_writer(Mutex::new(log_file()?)).init();
        // the reason of a crash belongs there as well, or nobody ever reads it
        let usual = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |why| {
            tracing::error!("{why}");
            usual(why);
        }));
    } else {
        log.with_writer(std::io::stderr).init();
    }

    state::raise_file_limit();
    // pictures are big blocks, and those go straight back to the system once they are free
    #[cfg(target_env = "gnu")]
    // SAFETY: only a number for the allocator
    unsafe { libc::mallopt(libc::M_MMAP_THRESHOLD, 256 << 10) };
    // asked before our own socket exists: it may get the name the last desktop left behind
    let session = if session == Session::Alone && session::other_desktop() { Session::Beside } else { session };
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
        // the settings may want another size
        Some((name, size, refresh)) => { state.set_screen(name, size, refresh, (0, 0)); state.apply_screen() }
        None => state.find_monitor(),
    }
    state.offer_formats();
    if !login {
        state.poke_stats = Some(stats::start(&handle));
        state.start_xwayland();
    }
    state.load_paper();
    if state.config.numlock {
        state.lock_numbers(true);
    }
    state.show_language();
    state.show_wrong();
    match state.config.watch(&handle) {
        Ok(watch) => state.watch = Some(watch),
        Err(err) => tracing::warn!("changes to the settings need a restart: {err}"),
    }
    let bus = session::begin(&mut state, session);
    if login {
        state.begin_login()?;
    } else {
        state.start_modules();
        state.start_widgets();
        state.start_weather();
        state.start_desk();
        state.start_lines();
        state.start_logind();
        state.fetch_faces();
    }
    // in a window, the desktop around it already does these
    if session != Session::Guest && !login {
        state.size_notes();
        notes::start(&handle, state.bus_address.clone());
        share::start(&handle, &mut state);
    }
    // once a second, on the second: looking costs nothing, and only what is new gets drawn
    let since = || SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
    let to_next = move || Duration::from_secs(1) - Duration::from_nanos(since().subsec_nanos() as u64);
    let mut shown = (0, String::new());
    handle.insert_source(Timer::from_duration(to_next()), move |_, _, state| {
        // the minute is for the night light, which changes slowly
        let format = std::ffi::CString::new(state.config.look.clock.as_str()).unwrap_or_default();
        let mut now = (since().as_secs() / 60, stats::clock(&format));
        if state.lock.gate.is_some() {
            now.1 += &stats::filled(&state.config.look.gate.clock_text);
        }
        if now != shown {
            shown = now;
            if state.config.is_late() {
                state.reload();
            }
            state.queue_redraw();
        }
        TimeoutAction::ToDuration(to_next())
    }).map_err(|err| err.error)?;
    state.watch_idle();
    stop_on_signals(&handle)?;
    let _socket = ipc::listen(&handle, &state.socket)?;

    while state.running {
        state.tidy();
        state.save_clip();
        state.tell_news();
        state.redraw_if_needed();
        state.dh.flush_clients()?;
        events.dispatch(None, &mut state)?;
    }
    state.announce("quit", None);
    state.end_session(bus);
    // back to the login screen, without a black moment in between
    if let Some(vt) = login::console().filter(|_| place == Place::Screen)
        && let Backend::Drm(drm) = &mut state.backend
    {
        drm.leave_picture(vt);
    }
    Ok(())
}
