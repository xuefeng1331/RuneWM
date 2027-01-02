//! `runewm msg`: ask the running WM something, or drive it from a test.

use std::{
    error::Error,
    fmt::Write as _,
    io::{BufRead, BufReader, ErrorKind, Read, Write},
    os::unix::net::{UnixListener, UnixStream},
    path::PathBuf,
    time::Duration,
};

use smithay::{
    backend::input::{Axis, AxisSource, ButtonState, KeyState},
    desktop::{PopupKind, PopupManager, utils::bbox_from_surface_tree},
    input::pointer::AxisFrame,
    reexports::calloop::{Interest, LoopHandle, Mode, PostAction, generic::Generic},
    wayland::seat::WaylandFocus,
};
use tracing::warn;

use crate::{backend::Backend, input::Action, state::Rune};

fn path(display: &str) -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("XDG_RUNTIME_DIR")?).join(format!("runewm-{display}.sock")))
}

/// Takes the socket away again when the WM ends.
pub struct Socket(PathBuf);

impl Drop for Socket {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

pub fn listen(handle: &LoopHandle<'static, Rune>, display: &str) -> Result<Socket, Box<dyn Error>> {
    let path = path(display).ok_or("XDG_RUNTIME_DIR is not set")?;
    // the Wayland socket's name is ours alone, so anything here is left over from a crash
    let _ = std::fs::remove_file(&path);
    let listener = UnixListener::bind(&path)?;
    listener.set_nonblocking(true)?;
    handle.insert_source(Generic::new(listener, Interest::READ, Mode::Level), |_, listener, state| {
        while let Ok((stream, _)) = listener.accept() {
            if let Err(err) = serve(&state.handle, stream) {
                warn!("control socket: {err}");
            }
        }
        Ok(PostAction::Continue)
    }).map_err(|err| err.error)?;
    Ok(Socket(path))
}

/// Reads one line, answers it and hangs up.
fn serve(handle: &LoopHandle<'static, Rune>, stream: UnixStream) -> Result<(), Box<dyn Error>> {
    stream.set_nonblocking(true)?;
    let mut line = Vec::new();
    handle.insert_source(Generic::new(stream, Interest::READ, Mode::Level), move |_, stream, state| {
        // SAFETY: the stream is not dropped here
        let stream = unsafe { stream.get_mut() };
        let mut buffer = [0; 4096];
        match stream.read(&mut buffer) {
            Ok(n) => {
                line.extend_from_slice(&buffer[..n]);
                if n > 0 && !line.contains(&b'\n') && line.len() < 65536 {
                    return Ok(PostAction::Continue);
                }
            }
            Err(err) if matches!(err.kind(), ErrorKind::WouldBlock | ErrorKind::Interrupted) => {
                return Ok(PostAction::Continue);
            }
            Err(_) => return Ok(PostAction::Remove),
        }
        if line.trim_ascii() == b"events" {
            let told = stream.try_clone().map_err(|err| err.to_string()).and_then(|copy| state.add_reader(copy));
            if let Err(why) = told {
                let _ = stream.write_all(format!("error: {why}\n").as_bytes());
            }
            return Ok(PostAction::Remove);
        }
        let answer = match state.answer(String::from_utf8_lossy(&line).trim()) {
            Ok(text) => text,
            Err(text) => format!("error: {text}\n"),
        };
        // a client that doesn't read can't hold us up for long
        let _ = stream.set_nonblocking(false);
        let _ = stream.set_write_timeout(Some(Duration::from_millis(100)));
        let _ = stream.write_all(answer.as_bytes());
        Ok(PostAction::Remove)
    }).map_err(|err| err.error)?;
    Ok(())
}

/// The client side. Fails when the WM says so.
pub fn send(words: &[String]) -> Result<(), Box<dyn Error>> {
    let display = std::env::var("WAYLAND_DISPLAY").map_err(|_| "WAYLAND_DISPLAY is not set")?;
    let path = path(&display).ok_or("XDG_RUNTIME_DIR is not set")?;
    let mut stream = UnixStream::connect(path).map_err(|_| format!("RuneWM is not running on {display}"))?;
    writeln!(stream, "{}", words.join(" "))?;
    if words == ["events"] {
        let mut lines = BufReader::new(stream).lines();
        while let Some(line) = lines.next().transpose()? {
            match line.strip_prefix("error: ") {
                Some(err) => return Err(err.into()),
                // nobody reads it any more
                None => if writeln!(std::io::stdout(), "{line}").is_err() { return Ok(()) },
            }
        }
        return Ok(());
    }
    let mut answer = String::new();
    stream.read_to_string(&mut answer)?;
    match answer.strip_prefix("error: ") {
        Some(err) => Err(err.trim().into()),
        None => {
            print!("{answer}");
            Ok(())
        }
    }
}

impl Rune {
    fn answer(&mut self, line: &str) -> Result<String, String> {
        let (command, rest) = line.split_once(' ').unwrap_or((line, ""));
        let rest = rest.trim();
        let number = |i: usize| -> Result<f64, String> {
            let word = rest.split_whitespace().nth(i).ok_or("a number is missing")?;
            word.parse::<f64>().ok().filter(|n| n.is_finite()).ok_or(format!("{word:?} is not a number"))
        };
        let time = self.time().as_millis() as u32;
        if ["key", "motion", "move", "button", "axis", "swipe"].contains(&command) && !matches!(self.backend, Backend::Headless(_)) {
            return Err(format!("{command} is for tests, and this is a real session"));
        }
        match command {
            "state" => return Ok(self.describe()),
            "json" => return Ok(self.json()),
            "get" => {
                let setting = crate::settings::find(rest).ok_or(format!("unknown key {rest:?}"))?;
                let all = if setting.what == crate::settings::What::Lines { self.config.values(rest) } else { vec![self.config.value(rest)] };
                return Ok(all.iter().map(|v| format!("{v}\n")).collect());
            }
            "exec" => self.spawn(rest),
            "quit" => self.running = false,
            "do" => match crate::keys::action(rest)? {
                Action::Show(id) if self.wm.get(id).is_none() => return Err(format!("there is no window {id}")),
                Action::Mode(mode) if !mode.is_empty() && !self.config.binds.has_mode(&mode) => return Err(format!("there is no mode called {mode:?}")),
                action => self.run(action),
            },
            "screenshot" | "shown" => {
                let (size, pixels) = match (&mut self.backend, command) {
                    (Backend::Headless(nowhere), "shown") => (self.output.as_ref().and_then(|o| o.current_mode()).ok_or("no screen")?.size, nowhere.shown().map_err(|err| err.to_string())?),
                    _ => self.screenshot(true)?,
                };
                let mut out = format!("P6 {} {} 255\n", size.w, size.h).into_bytes();
                out.extend(pixels.as_chunks::<4>().0.iter().flat_map(|p| [p[2], p[1], p[0]]));
                std::fs::write(rest, out).map_err(|err| format!("{rest}: {err}"))?;
            }
            // test input: evdev codes, and 1 for down, 0 for up
            "key" => {
                let state = if number(1)? != 0.0 { KeyState::Pressed } else { KeyState::Released };
                self.on_key((number(0)? as u32 + 8).into(), state, time);
            }
            "motion" => {
                self.moved();
                self.on_motion_to((number(0)?, number(1)?).into(), time)
            }
            "move" => {
                let delta = (number(0)?, number(1)?).into();
                self.on_motion(delta, delta, self.time().as_micros() as u64);
            }
            "button" => {
                let state = if number(1)? != 0.0 { ButtonState::Pressed } else { ButtonState::Released };
                self.on_button(number(0)? as u32, state, time);
            }
            "axis" => {
                let notches = number(0)?;
                let frame = AxisFrame::new(time)
                    .source(AxisSource::Wheel)
                    .value(Axis::Vertical, notches * 15.0)
                    .v120(Axis::Vertical, (notches * 120.0) as i32);
                self.on_axis(frame, notches);
            }
            // fingers down, moved by, and up again
            "swipe" => match rest.split_whitespace().next() {
                Some("begin") => { self.swipe_begins(number(1)? as u32); }
                Some("by") => { self.swipe_goes((number(1)?, number(2)?)); }
                Some(end) => { self.swipe_ends(end == "cancel"); }
                None => return Err("swipe begin, by or end".into()),
            },
            _ => return Err(format!("unknown command {command:?}")),
        }
        Ok(String::new())
    }

    fn describe(&self) -> String {
        self.place_lists();
        let mut out = String::new();
        let (at, size) = (self.pointer.current_location(), self.output_size());
        let focus = self.wm.focused().unwrap_or(0);
        let _ = writeln!(out, "screen {} {}\nworkspace {}\nfocus {focus}", size.w, size.h, self.wm.ws + 1);
        let _ = writeln!(out, "pointer {:.1} {:.1}", at.x, at.y);
        let [r, g, b] = self.light();
        let _ = writeln!(out, "light {r:.2} {g:.2} {b:.2}\ndark {}\nscale {}\ncursor {}", self.dark, self.zoom(), !self.cursor_away);
        let rect = |r: crate::canvas::Px| format!("{} {} {} {}", r.loc.x, r.loc.y, r.size.w, r.size.h);
        if let Some(r) = self.landing_place() {
            let _ = writeln!(out, "landing {}", rect(r));
        }
        for (r, part) in &self.ui.parts {
            let name = format!("{part:?}").to_lowercase().replace(['(', ')'], "");
            let _ = writeln!(out, "bar-{name} {}", rect(*r));
        }
        for (r, module) in &self.ui.spots {
            let _ = writeln!(out, "module-{} {}", format!("{module:?}").to_lowercase().replace(['(', ')'], ""), rect(*r));
        }
        if let Some(tip) = self.ui.tip.as_ref().filter(|t| !t.says.is_empty()) {
            let _ = writeln!(out, "tip {} {}", rect(tip.rect), tip.says);
        }
        if let Some((r, _)) = self.walking() {
            let _ = writeln!(out, "walk {}", rect(r));
        }
        let l = &self.lens;
        let _ = writeln!(out, "lens {:.2} {:.2} {}", l.zoom, l.grown, if l.picking.is_some() { "picking" } else { "-" });
        if let Some(gauge) = &self.ui.gauge {
            let _ = writeln!(out, "quick {} {}", rect(gauge.rect), gauge.words);
        }
        for line in self.desk.says(&self.config, self.desk_room()) {
            let _ = writeln!(out, "{line}");
        }
        for line in self.dock.tell() {
            let _ = writeln!(out, "{line}");
        }
        if let Some(hand) = self.wm.hand {
            let _ = writeln!(out, "camera {hand:.3}");
        }
        if let Some(map) = &self.ui.map {
            out += &map.says(&self.wm, self.output_size(), &self.config.look);
        }
        if let Some(menu) = &self.ui.menu {
            let _ = writeln!(out, "menu {:?} {}", menu.kind, rect(menu.rect));
            let _ = writeln!(out, "menu-shown {}", rect(menu.shown(self.time())));
            for (i, (x, y, text)) in menu.lines().into_iter().enumerate() {
                let _ = writeln!(out, "menu-row{i} {x} {y} {text}");
            }
        }
        if let Some(menu) = &self.ui.menu {
            let _ = writeln!(out, "writes {}", menu.typed());
        }
        if let Some(words) = self.tell_words() {
            let _ = writeln!(out, "{words}");
        }
        if let Some(menu) = self.ui.window() {
            let _ = writeln!(out, "settings {} ws={} keys={}", rect(menu.rect), menu.stand.ws + 1, !menu.stand.parked);
        }
        if let Some((menu, panel)) = self.ui.menu.as_ref().and_then(|m| Some((m, m.panel.as_ref()?))) {
            for (i, (x, y, name)) in panel.buttons().into_iter().enumerate() {
                let _ = writeln!(out, "button{i} {} {} {name}", menu.inside().0 + x, menu.inside().1 + y);
            }
        }
        for window in &self.x11.loose {
            let r = window.geometry();
            let _ = writeln!(out, "popup {} {} {} {}", r.loc.x, r.loc.y, r.size.w, r.size.h);
        }
        if let Some(address) = &self.bus_address {
            let _ = writeln!(out, "bus {address}");
        }
        if let Some(display) = self.x11.wm.as_ref().and(self.x11.display) {
            let _ = writeln!(out, "x11 :{display}");
        }
        for note in &self.ui.notes {
            let buttons: Vec<_> = note.button_spots().map(|(x, y)| format!("{x},{y}")).collect();
            let _ = writeln!(out, "note{} {} {} {}", note.id(), rect(note.rect), buttons.join(";"), note.says());
        }
        // a frame still to come may be the first of an animation
        let more = matches!(self.redraw, crate::render::Redraw::Queued | crate::render::Redraw::Waiting { again: true });
        let _ = writeln!(out, "moving {}", self.moving || more);
        let _ = writeln!(out, "frames {}", self.frames);
        if !self.mode.is_empty() {
            let _ = writeln!(out, "mode {}", self.mode);
        }
        if self.lock.on {
            let _ = writeln!(out, "locked {}", self.lock.surface.is_some());
            out += &self.lock.gate.as_ref().map(|g| g.report()).unwrap_or_default();
        } else if let Some(gate) = &self.asks.gate {
            let _ = writeln!(out, "asking {}\nasking-by {}", gate.message, gate.wanted);
            out += &gate.report();
        }
        let seen: Vec<_> = self.wm.visible().iter().map(|w| w.id).collect();
        for w in &self.wm.wins {
            let base = w.content(size).loc;
            for (popup, at) in w.window.wl_surface().iter().flat_map(|s| PopupManager::popups_for_surface(s)) {
                let (at, size) = match &popup {
                    PopupKind::Xdg(_) => (base + at, popup.geometry().size),
                    PopupKind::InputMethod(list) => (base + at - popup.geometry().loc, bbox_from_surface_tree(list.wl_surface(), (0, 0)).size),
                };
                let _ = writeln!(out, "popup {} {} {} {}", at.x, at.y, size.w, size.h);
            }
            let (r, drawn) = (w.rect, w.window.geometry().size);
            let title: String = w.title().chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
            let flags: Vec<_> = [
                (w.floating, "floating"), (w.maximized, "maximized"), (w.fullscreen, "fullscreen"),
                (w.minimized, "minimized"), (w.top, "top"), (w.bare.is_some(), "bare"), (w.calls.is_some(), "urgent"), (w.hangs, "stuck"), (seen.contains(&w.id), "visible"),
            ].iter().filter(|(on, _)| *on).map(|(_, name)| *name).collect();
            let _ = writeln!(
                out, "window {} ws={} rect={},{},{},{} area={} content={} drawn={},{} flags={} title={title}",
                w.id, w.ws + 1, r.x, r.y, r.w, r.h, rect(w.area(size)).replace(' ', ","), rect(w.content(size)).replace(' ', ","),
                drawn.w, drawn.h, flags.join(","),
            );
        }
        out
    }
}
