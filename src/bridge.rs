//! One password store for every desktop of a user. Next to another desktop, programs here get a message bus of their own, but
//! what is stored for the user has to be the same everywhere: a browser that finds another store can't read its own logins.
//! So the services in `SHARED` are on our bus too, and whatever they are asked goes to the real ones on the usual bus.

use std::{collections::HashMap, future::poll_fn, num::NonZeroU32, os::fd::AsFd, path::PathBuf, pin::Pin, task::Poll};

use tracing::{info, warn};
use zbus::{
    Connection, MessageStream,
    connection,
    export::futures_core::Stream,
    message::{Builder, Message, Type},
};

const DOCUMENTS: &str = "org.freedesktop.portal.Documents";
const SHARED: [&str; 8] = [
    "org.freedesktop.secrets", "org.gnome.keyring", "org.kde.kwalletd5", "org.kde.kwalletd6",
    "org.freedesktop.impl.portal.Secret", "org.freedesktop.impl.portal.desktop.kwallet", "org.freedesktop.impl.portal.PermissionStore",
    // the files that programs in a box (Flatpak) may open; there can be only one of these per user
    DOCUMENTS,
];
const BUS: &str = "org.freedesktop.DBus";

/// One service. Each has connections of its own, because many programs write to the number of a service instead of its name.
struct Bridge {
    name: &'static str,
    ours: Connection,
    real: Connection,
    calls: Option<MessageStream>,
    answers: Option<MessageStream>,
    /// who waits for the answer to what we sent under this number
    waiting: HashMap<NonZeroU32, Message>,
}

/// The same letter in another envelope.
fn wrap(envelope: Builder<'_>, letter: &Message) -> zbus::Result<Message> {
    let body = letter.body();
    let files = letter.data().fds().iter().map(|fd| fd.as_fd().try_clone_to_owned().map(Into::into)).collect::<std::io::Result<Vec<_>>>()?;
    // SAFETY: the body of a valid message, with its own signature and byte order
    unsafe { envelope.endian(letter.primary_header().endian_sig().into()).build_raw_body(body.data().bytes(), body.signature().clone(), files) }
}

impl Bridge {
    async fn new(name: &'static str, address: &str) -> zbus::Result<Self> {
        let real = Connection::session().await?;
        let ours = connection::Builder::address(address).build().await?;
        // both before the name is ours, so nothing is missed
        let (calls, answers) = (Some(MessageStream::from(&ours)), Some(MessageStream::from(&real)));
        real.call_method(Some(BUS), "/org/freedesktop/DBus", Some(BUS), "AddMatch", &format!("type='signal',sender='{name}'")).await?;
        // 4: don't wait in line for it; 1: it's ours now
        let got = ours.call_method(Some(BUS), "/org/freedesktop/DBus", Some(BUS), "RequestName", &(name, 4u32)).await?;
        if got.body().deserialize::<u32>()? != 1 {
            return Err(zbus::Error::NameTaken);
        }
        Ok(Self { name, ours, real, calls, answers, waiting: HashMap::new() })
    }

    /// From a program here to the service.
    async fn ask(&mut self, call: Message) -> zbus::Result<()> {
        let header = call.header();
        if self.name == DOCUMENTS && self.boxed(&call).await {
            return Err(zbus::Error::Unsupported);
        }
        let (Some(path), Some(member)) = (header.path(), header.member()) else { return Ok(()) };
        let mut envelope = Message::method_call(path, member).destination(self.name).with_flags(header.primary().flags());
        if let Some(interface) = header.interface() {
            envelope = envelope.interface(interface);
        }
        let letter = wrap(envelope, &call)?;
        if !header.primary().flags().contains(zbus::message::Flags::NO_REPLY_EXPECTED) {
            self.waiting.insert(letter.primary_header().serial_num(), call.clone());
        }
        self.real.send(&letter).await
    }

    /// The service would take us for the one who asks, and we may see every file. So nobody in a box gets to ask it through us.
    async fn boxed(&self, call: &Message) -> bool {
        let header = call.header();
        let Some(sender) = header.sender() else { return true };
        let pid = self.ours.call_method(Some(BUS), "/org/freedesktop/DBus", Some(BUS), "GetConnectionUnixProcessID", &sender.as_str()).await;
        let Some(pid) = pid.ok().and_then(|answer| answer.body().deserialize::<u32>().ok()) else { return true };
        // not being allowed to look counts as a box
        !matches!(PathBuf::from(format!("/proc/{pid}/root/.flatpak-info")).try_exists(), Ok(false))
    }

    /// From the service to whoever asked, or to everybody.
    async fn tell(&mut self, news: Message) -> zbus::Result<()> {
        let header = news.header();
        let envelope = match news.message_type() {
            Type::Signal if header.interface().is_some_and(|i| i.as_str() != BUS) => {
                let (Some(path), Some(interface), Some(member)) = (header.path(), header.interface(), header.member()) else { return Ok(()) };
                return self.ours.send(&wrap(Message::signal(path, interface, member), &news)?).await;
            }
            Type::MethodReturn | Type::Error => {
                let Some(call) = header.reply_serial().and_then(|serial| self.waiting.remove(&serial)) else { return Ok(()) };
                match header.error_name() {
                    Some(name) => wrap(Message::error(&call.header(), name), &news)?,
                    None => wrap(Message::method_return(&call.header()), &news)?,
                }
            }
            _ => return Ok(()),
        };
        self.ours.send(&envelope).await
    }
}

/// Opens the bridges. Every program has to come after this, or it might start a store of its own.
pub fn start(address: &str) -> zbus::Result<()> {
    let mut bridges = zbus::block_on(async {
        let bus = Connection::session().await?;
        let mut there: Vec<String> = Vec::new();
        for list in ["ListNames", "ListActivatableNames"] {
            there.extend(bus.call_method(Some(BUS), "/org/freedesktop/DBus", Some(BUS), list, &()).await?.body().deserialize::<Vec<String>>()?);
        }
        let mut bridges = Vec::new();
        for name in SHARED.into_iter().filter(|name| there.iter().any(|t| t == name)) {
            bridges.push(Bridge::new(name, address).await?);
        }
        zbus::Result::Ok(bridges)
    })?;
    info!("shared with the other desktop: {:?}", bridges.iter().map(|b| b.name).collect::<Vec<_>>());
    std::thread::spawn(move || zbus::block_on(async {
        while bridges.iter().any(|b| b.calls.is_some()) {
            let (which, from_here, letter) = poll_fn(|cx| {
                for (i, bridge) in bridges.iter_mut().enumerate() {
                    for (from_here, stream) in [(true, &mut bridge.calls), (false, &mut bridge.answers)] {
                        if let Some(open) = stream
                            && let Poll::Ready(letter) = Pin::new(open).poll_next(cx)
                        {
                            if letter.is_none() {
                                *stream = None;
                            }
                            return Poll::Ready((i, from_here, letter));
                        }
                    }
                }
                Poll::Pending
            }).await;
            let (Some(Ok(letter)), bridge) = (letter, &mut bridges[which]) else { continue };
            if !from_here {
                if let Err(err) = bridge.tell(letter).await {
                    warn!("an answer of {} got lost: {err}", bridge.name);
                }
            } else if letter.message_type() == Type::MethodCall && let Err(err) = bridge.ask(letter.clone()).await {
                let _ = bridge.ours.reply_error(&letter.header(), "org.freedesktop.DBus.Error.Failed", &err.to_string()).await;
            }
        }
    }));
    Ok(())
}
