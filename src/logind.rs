//! What systemd's logind has to say to a desktop: lock, unlock, and that the computer is about to sleep.

use std::{future::poll_fn, pin::Pin, time::Duration};

use smithay::reexports::calloop::{channel::{self, Sender}, timer::{TimeoutAction, Timer}};
use tracing::{info, warn};
use zbus::{Connection, MessageStream, OwnedFd, OwnedObjectPath, connection::Builder, export::futures_core::Stream, message::Type};

use crate::{bus::call, input::Hit, session::Session, state::Rune};

const NAME: &str = "org.freedesktop.login1";
const MANAGER: (&str, &str) = ("/org/freedesktop/login1", "org.freedesktop.login1.Manager");
const SESSION: &str = "org.freedesktop.login1.Session";

enum News {
    /// it listens now
    Ready,
    Lock,
    Unlock,
    /// true before, false afterwards
    Sleep(bool),
    /// as long as we have this, the computer waits a moment before it sleeps
    Hold(OwnedFd),
}

pub struct Logind {
    hear: Sender<News>,
    hold: Option<OwnedFd>,
}

async fn connect() -> zbus::Result<(Connection, OwnedObjectPath)> {
    let bus = Builder::system().method_timeout(Duration::from_secs(5)).build().await?;
    // 0 is whoever asks
    let path = call(&bus, NAME, MANAGER.0, MANAGER.1, "GetSessionByPID", &(0u32,)).await?;
    Ok((bus, path))
}

async fn listen(hear: Sender<News>) -> zbus::Result<()> {
    let (bus, path) = connect().await?;
    for rule in [
        format!("type='signal',sender='{NAME}',interface='{SESSION}',path='{}'", path.as_str()),
        format!("type='signal',sender='{NAME}',interface='{}',member='PrepareForSleep'", MANAGER.1),
    ] {
        call::<_, ()>(&bus, "org.freedesktop.DBus", "/org/freedesktop/DBus", "org.freedesktop.DBus", "AddMatch", &(rule,)).await?;
    }
    let mut letters = MessageStream::from(&bus);
    let _ = hear.send(News::Ready);
    while let Some(Ok(letter)) = poll_fn(|cx| Pin::new(&mut letters).poll_next(cx)).await {
        let head = letter.header();
        if letter.message_type() != Type::Signal {
            continue;
        }
        let news = match head.member().map(|m| m.as_str()) {
            Some("Lock") => News::Lock,
            Some("Unlock") => News::Unlock,
            Some("PrepareForSleep") => News::Sleep(letter.body().deserialize::<bool>()?),
            _ => continue,
        };
        if hear.send(news).is_err() {
            break;
        }
    }
    Ok(())
}

impl Rune {
    /// Listens to logind from now on. In a window the desktop around us does that.
    pub fn start_logind(&mut self) {
        if self.session == Session::Guest {
            return;
        }
        let (hear, news) = channel::channel();
        let added = self.handle.insert_source(news, |event, _, state| {
            if let channel::Event::Msg(news) = event {
                state.logind_says(news);
            }
        });
        if added.is_err() {
            return;
        }
        self.logind = Some(Logind { hear: hear.clone(), hold: None });
        std::thread::spawn(move || if let Err(err) = zbus::block_on(listen(hear)) {
            info!("logind says no: {err}");
        });
    }

    /// Makes sleep wait for the lock, if the user wants that; or not anymore.
    pub fn hold_sleep(&mut self) {
        let Some(logind) = &mut self.logind else { return };
        if !self.config.look.gate.sleep {
            logind.hold = None;
            return;
        }
        if logind.hold.is_some() {
            return;
        }
        let hear = logind.hear.clone();
        std::thread::spawn(move || {
            let hold: zbus::Result<OwnedFd> = zbus::block_on(async {
                let (bus, _) = connect().await?;
                call(&bus, NAME, MANAGER.0, MANAGER.1, "Inhibit", &("sleep", "RuneWM", "The screen gets locked first", "delay")).await
            });
            match hold {
                Ok(hold) => { let _ = hear.send(News::Hold(hold)); }
                Err(err) => warn!("the computer won't wait for the lock before it sleeps: {err}"),
            }
        });
    }

    /// Others can see that it is locked, too.
    pub fn tell_locked(&self, locked: bool) {
        if self.logind.is_none() {
            return;
        }
        std::thread::spawn(move || {
            let done: zbus::Result<()> = zbus::block_on(async {
                let (bus, path) = connect().await?;
                call(&bus, NAME, path.as_str(), SESSION, "SetLockedHint", &(locked,)).await
            });
            if let Err(err) = done {
                info!("logind doesn't know that it is locked: {err}");
            }
        });
    }

    fn logind_says(&mut self, news: News) {
        match news {
            News::Ready => self.hold_sleep(),
            News::Lock => self.lock_now(),
            News::Unlock => self.unlock_own(),
            News::Hold(hold) => if let Some(logind) = self.logind.as_mut().filter(|_| self.config.look.gate.sleep) { logind.hold = Some(hold) },
            News::Sleep(false) => {
                self.back_on_screen();
                self.hold_sleep();
                // it may be another day
                self.start_weather();
            }
            News::Sleep(true) => if self.config.look.gate.sleep {
                self.lock_now();
                let mut tries = 0;
                // once a locked picture is out, or it takes too long
                let _ = self.handle.insert_source(Timer::from_duration(Duration::from_millis(50)), move |_, _, state| {
                    tries += 1;
                    let done = state.lock.on && state.redraw == crate::render::Redraw::Idle;
                    if !done && tries < 50 {
                        return TimeoutAction::ToDuration(Duration::from_millis(50));
                    }
                    if let Some(logind) = &mut state.logind {
                        logind.hold = None;
                    }
                    TimeoutAction::Drop
                });
            },
        }
    }

    /// Without any animation: it may be the last picture for a while.
    fn lock_now(&mut self) {
        if self.lock.on {
            return;
        }
        self.run(crate::input::Action::Lock);
        if let Some(gate) = &mut self.lock.gate {
            gate.came = crate::motion::Run::new(Duration::ZERO, 0, &self.config.look);
        }
        self.hover = Hit::Nothing;
        self.queue_redraw();
    }
}
