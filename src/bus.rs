//! Listens to services on the message bus, each on threads of its own, so a slow one never holds up a frame.

use std::{collections::HashMap, future::poll_fn, pin::Pin, sync::mpsc, time::Duration};

use smithay::reexports::calloop::{LoopHandle, channel};
use tracing::info;
use zbus::{Connection, DynamicType, MessageStream, OwnedVariant, connection::Builder, export::futures_core::Stream, message::Type};

use crate::{
    blue, config::Module, ime, net, players,
    state::Rune,
    tray,
};

pub type Props = HashMap<String, OwnedVariant>;

/// Which bus a service is on.
pub enum Place {
    /// the user's, at this address if it isn't the usual one
    User(Option<String>),
    System,
}

/// Takes wishes to the thread of a service. An empty one means to look again.
pub struct Line<W>(mpsc::Sender<Option<W>>);

impl<W> Line<W> {
    pub fn ask(&self, wish: W) {
        let _ = self.0.send(Some(wish));
    }

    pub fn look(&self) {
        let _ = self.0.send(None);
    }
}

pub async fn call<B, R>(bus: &Connection, to: &str, path: &str, interface: &str, method: &str, body: &B) -> zbus::Result<R>
where
    B: serde::Serialize + DynamicType,
    R: for<'d> zbus::wire::DynamicDeserialize<'d>,
{
    bus.call_method(Some(to), path, Some(interface), method, body).await?.body().deserialize()
}

/// Everything there is to know about one side of a thing.
pub async fn props(bus: &Connection, to: &str, path: &str, interface: &str) -> Props {
    call(bus, to, path, "org.freedesktop.DBus.Properties", "GetAll", &(interface,)).await.unwrap_or_default()
}

pub fn get<T: TryFrom<OwnedVariant>>(props: &Props, key: &str) -> Option<T> {
    T::try_from(props.get(key)?.try_clone().ok()?).ok()
}

/// Nobody is started by this, other than by a call.
pub async fn is_there(bus: &Connection, name: &str) -> bool {
    call(bus, "org.freedesktop.DBus", "/org/freedesktop/DBus", "org.freedesktop.DBus", "NameHasOwner", &(name,)).await.unwrap_or(false)
}

async fn next(letters: &mut MessageStream) -> Option<zbus::Result<zbus::Message>> {
    poll_fn(|cx| Pin::new(&mut *letters).poll_next(cx)).await
}

#[allow(clippy::too_many_arguments)]
/// Looks at a service now, after each signal that fits one of `rules`, and after each wish. `hear` gets what was seen,
/// and `trouble` is what to say when a wish can't be granted.
pub fn listen<W, N, L, A>(
    handle: &LoopHandle<'static, Rune>, place: Place, trouble: &'static str, rules: &'static [&'static str], patience: u64, look: L, act: A, hear: fn(&mut Rune, N),
) -> Line<W>
where
    W: Send + 'static,
    N: Send + 'static,
    L: AsyncFn(&Connection) -> N + Send + 'static,
    A: AsyncFn(&Connection, W) -> zbus::Result<()> + Copy + Send + 'static,
{
    let (line, words) = mpsc::channel::<Option<W>>();
    let (out, news) = channel::channel::<Result<N, String>>();
    let added = handle.insert_source(news, move |event, _, state| match event {
        channel::Event::Msg(Ok(news)) => hear(state, news),
        channel::Event::Msg(Err(err)) => state.say(trouble, &err),
        channel::Event::Closed => {}
    });
    let again = line.clone();
    if added.is_ok() {
        std::thread::spawn(move || {
            let builder = match &place {
                Place::User(Some(address)) => Builder::address(address.as_str()),
                Place::User(None) => Builder::session(),
                Place::System => Builder::system(),
            };
            let bus = zbus::block_on(async {
                let bus = builder.method_timeout(Duration::from_secs(patience)).build().await?;
                for rule in rules {
                    call::<_, ()>(&bus, "org.freedesktop.DBus", "/org/freedesktop/DBus", "org.freedesktop.DBus", "AddMatch", rule).await?;
                }
                zbus::Result::Ok(bus)
            });
            let bus = match bus {
                Ok(bus) => bus,
                Err(err) => return info!("{trouble}: {err}"),
            };
            let (signals, listener) = (again.clone(), MessageStream::from(&bus));
            std::thread::spawn(move || zbus::block_on(async {
                let mut letters = listener;
                while let Some(Ok(letter)) = next(&mut letters).await {
                    if letter.message_type() == Type::Signal && signals.send(None).is_err() {
                        return;
                    }
                }
            }));
            loop {
                if out.send(Ok(zbus::block_on(look(&bus)))).is_err() {
                    return;
                }
                let mut word = words.recv();
                loop {
                    match word {
                        // some take long, such as finding a headset, and others shouldn't wait for them
                        Ok(Some(wish)) => {
                            let (bus, out, again) = (bus.clone(), out.clone(), again.clone());
                            std::thread::spawn(move || {
                                if let Err(err) = zbus::block_on(act(&bus, wish)) {
                                    let _ = out.send(Err(plain(&err)));
                                }
                                let _ = again.send(None);
                            });
                        }
                        Ok(None) => break,
                        Err(_) => return,
                    }
                    word = words.recv();
                }
                // signals come in crowds
                std::thread::sleep(Duration::from_millis(60));
                let mut wishes = Vec::new();
                while let Ok(word) = words.try_recv() {
                    wishes.extend(word);
                }
                wishes.into_iter().for_each(|w| { let _ = again.send(Some(w)); });
            }
        });
    }
    Line(line)
}

/// What a service said, without the name of the error in front.
fn plain(err: &zbus::Error) -> String {
    match err {
        zbus::Error::MethodError(name, text, _) => text.clone().unwrap_or_else(|| name.to_string()),
        err => err.to_string(),
    }
}

/// One for each service, if the bar shows it.
#[derive(Default)]
pub struct Lines {
    pub tray: Option<Line<tray::Wish>>,
    pub net: Option<Line<net::Wish>>,
    pub blue: Option<Line<blue::Wish>>,
    pub media: Option<Line<players::Wish>>,
    pub ime: Option<Line<ime::Wish>>,
    /// the power modes
    pub profiles: Option<Line<String>>,
    /// the account
    pub me: Option<Line<crate::me::Wish>>,
}

impl Rune {
    /// Asks the services behind the parts that are in the bar now. Once asked, they are listened to until the end.
    pub fn start_lines(&mut self) {
        let control = &self.config.look.lists.control;
        // what is in the control center counts from the first time it is opened
        let there = |name| self.control_used && [&control.tiles, &control.buttons, &control.parts].iter().any(|all| all.split_whitespace().any(|w| w == name));
        let shown = |module| self.config.look.modules.iter().flatten().any(|m| *m == module) || there(match module {
            Module::Network => "network",
            Module::Bluetooth => "bluetooth",
            Module::Media => "music",
            Module::Ime => "ime",
            _ => return false,
        });
        let new = Lines {
            tray: (self.lines.tray.is_none() && shown(Module::Tray)).then(|| tray::start(self)),
            net: (self.lines.net.is_none() && shown(Module::Network)).then(|| net::start(self)),
            blue: (self.lines.blue.is_none() && shown(Module::Bluetooth)).then(|| blue::start(self)),
            media: (self.lines.media.is_none() && shown(Module::Media)).then(|| players::start(self)),
            ime: (self.lines.ime.is_none() && shown(Module::Ime)).then(|| ime::start(self)),
            profiles: (self.lines.profiles.is_none() && there("mode")).then(|| crate::profiles::start(self)),
            ..Default::default()
        };
        let lines = &mut self.lines;
        lines.tray = lines.tray.take().or(new.tray);
        lines.net = lines.net.take().or(new.net);
        lines.blue = lines.blue.take().or(new.blue);
        lines.media = lines.media.take().or(new.media);
        lines.ime = lines.ime.take().or(new.ime);
        lines.profiles = lines.profiles.take().or(new.profiles);
    }
}
