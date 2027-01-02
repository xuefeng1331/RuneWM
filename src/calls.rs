//! Windows that need the user: some ask for them, and some have stopped answering.

use std::time::Duration;

use smithay::{
    desktop::{Window, WindowSurface},
    reexports::calloop::timer::{TimeoutAction, Timer},
    utils::SERIAL_COUNTER,
    wayland::shell::PingError,
};
use tracing::info;

use crate::{
    drops::Act,
    input::Action,
    menu::{Choice, Form, Item, Kind},
    state::Rune,
    text::fit,
};

/// While a window is used, its app gets asked this often whether it is still there.
const EVERY: Duration = Duration::from_secs(2);

#[derive(Default)]
pub struct Calls {
    /// windows whose app was asked whether it is still there, when that was, and whether the user wants to close it
    asked: Vec<(u64, Duration, bool)>,
    last: Option<(u64, Duration)>,
    /// the user wants to close this one, and it doesn't answer
    stuck: Option<u64>,
}

impl Rune {
    /// The user does something with this window, or wants to close it. Is its app still there?
    pub fn knock(&mut self, id: u64, closing: bool) {
        let (now, wait) = (self.time(), self.config.hang_after);
        let Some(win) = self.wm.get(id).filter(|_| wait > 0) else { return };
        if win.hangs {
            if closing {
                self.calls.stuck = Some(id);
            }
            return;
        }
        if let Some(asked) = self.calls.asked.iter_mut().find(|(of, ..)| *of == id) {
            asked.2 |= closing;
            return;
        }
        if !closing && self.calls.last.is_some_and(|(of, at)| of == id && now < at + EVERY) {
            return;
        }
        let sent = match win.window.underlying_surface() {
            // asked already, for another window of the same app: that answer is good for both
            WindowSurface::Wayland(t) => !matches!(t.client().send_ping(SERIAL_COUNTER.next_serial()), Err(PingError::DeadSurface)),
            WindowSurface::X11(x) => x.ping(now.as_millis() as u32).unwrap_or(false),
        };
        if sent {
            self.calls.asked.push((id, now, closing));
            self.calls.last = Some((id, now));
            let _ = self.handle.insert_source(Timer::from_duration(Duration::from_secs(wait as u64)), move |_, _, state| {
                state.no_answer(id, now);
                TimeoutAction::Drop
            });
        }
    }

    fn no_answer(&mut self, id: u64, at: Duration) {
        let Some(i) = self.calls.asked.iter().position(|(of, when, _)| (*of, *when) == (id, at)) else { return };
        let (.., closing) = self.calls.asked.remove(i);
        if let Some(win) = self.wm.get_mut(id) {
            win.hangs = true;
            info!("window {id} doesn't answer");
            self.calls.stuck = self.calls.stuck.or(closing.then_some(id));
            self.queue_redraw();
        }
    }

    /// The app of these windows is there.
    pub fn answered(&mut self, these: impl Fn(&Window) -> bool) {
        for win in self.wm.wins.iter_mut().filter(|w| these(&w.window)) {
            self.calls.asked.retain(|(id, ..)| *id != win.id);
            win.hangs = false;
        }
        self.queue_redraw();
    }

    /// Asks what to do with a window that should go and doesn't answer. Runs every loop.
    pub fn ask_stuck(&mut self) {
        let hangs = |id: u64| self.wm.get(id).is_some_and(|w| w.hangs);
        if let Some(Kind::Hangs(id)) = self.ui.menu.as_ref().map(|m| m.kind) && !hangs(id) {
            // it is there again, or gone
            return self.close_menu();
        }
        if let Some(id) = self.calls.stuck.filter(|_| !self.ui.busy() && !self.lock.on) {
            self.calls.stuck = None;
            if hangs(id) {
                self.open_menu(Kind::Hangs(id));
            }
        }
    }

    /// Waiting comes first: that is what Enter means for somebody who was just typing.
    pub fn stuck_items(&self, id: u64) -> (String, Vec<Item>) {
        let name = self.wm.get(id).map(|w| w.name(&self.config.look)).unwrap_or_default();
        let end = Item::act(Form::Line, ' ', "Force it to quit", "", Act::Win(id, Action::Kill));
        (format!("{} doesn't answer", fit(&name, 36)), vec![Item::new("Wait", "", Choice::Share(None)), end])
    }

    /// An app wants the user to look at this window, or doesn't any more. It can't come to the front by itself.
    pub fn call(&mut self, id: u64, wants: bool) {
        let id = self.wm.holder(id);
        let calls = (wants && self.config.urgent && self.wm.front() != Some(id)).then(|| self.time());
        if let Some(win) = self.wm.get_mut(id).filter(|w| w.calls.is_some() != calls.is_some()) {
            win.calls = calls;
            self.queue_redraw();
        }
    }

    /// To the window that called last.
    pub fn answer_call(&mut self) {
        if let Some(id) = self.wm.wins.iter().filter(|w| w.calls.is_some()).max_by_key(|w| w.calls).map(|w| w.id) {
            self.show(id);
        }
    }
}
