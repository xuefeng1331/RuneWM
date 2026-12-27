mod apps;
mod art;
mod backend;
mod config;
mod cursor;
mod handlers;
mod input;
mod ipc;
mod layout;
mod lock;
mod menu;
mod notes;
mod render;
mod screencopy;
mod shell;
mod state;
mod stats;
mod text;
mod ui;
mod xwayland;

use std::{
    error::Error,
    process::ExitCode,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use smithay::reexports::{
    calloop::{EventLoop, timer::{TimeoutAction, Timer}},
    wayland_server::Display,
};
use tracing_subscriber::EnvFilter;

use crate::{
    backend::{Backend, headless::Headless, winit::Winit},
    state::Glyph,
};

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["msg", _, ..] => ipc::send(&args[1..]),
        [] => run(false),
        ["--headless"] => run(true),
        _ => Err("usage: glyphwm [--headless | msg <command>]".into()),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("glyphwm: {err}");
            ExitCode::FAILURE
        }
    }
}

fn run(headless: bool) -> Result<(), Box<dyn Error>> {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("warn,glyphwm=info"));
    tracing_subscriber::fmt().with_env_filter(filter).with_writer(std::io::stderr).init();

    let mut events: EventLoop<'static, Glyph> = EventLoop::try_new()?;
    let handle = events.handle();
    let (backend, name, size, refresh) = if headless {
        let size = (1920, 1080).into();
        (Backend::Headless(Box::new(Headless::new(size)?)), "headless", size, 100_000)
    } else {
        let (window, size) = Winit::new(&handle)?;
        (Backend::Winit(Box::new(window)), "window", size, 60_000)
    };
    let mut state = Glyph::new(handle.clone(), Display::new()?, backend)?;
    state.set_screen(name, size, refresh);
    state.offer_formats();
    state.poke_stats = Some(stats::start(&handle));
    state.start_xwayland();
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
    let _socket = ipc::listen(&handle, &state.socket)?;

    while state.running {
        state.tidy();
        state.redraw_if_needed();
        state.dh.flush_clients()?;
        events.dispatch(None, &mut state)?;
    }
    Ok(())
}
