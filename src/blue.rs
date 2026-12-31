//! Bluetooth, through BlueZ.

use std::{collections::HashMap, future::poll_fn, pin::Pin, sync::{Mutex, atomic::{AtomicBool, Ordering::Relaxed}, mpsc}, time::Duration};

use smithay::reexports::calloop::channel;
use zbus::{Connection, MessageStream, ObjectPath, OwnedObjectPath, Variant, export::futures_core::Stream, message::Type};

use crate::{
    bus::{Line, Place, Props, call, get, is_there, listen},
    state::Rune,
};

const NAME: &str = "org.bluez";
const ADAPTER: &str = "org.bluez.Adapter1";
const DEVICE: &str = "org.bluez.Device1";
const AGENT: &str = "/io/github/runewm/agent";

#[derive(Clone, Debug, PartialEq)]
pub struct Thing {
    pub name: String,
    /// what kind it is, as BlueZ calls it
    kind: String,
    pub known: bool,
    pub on: bool,
    /// percent
    pub battery: Option<u8>,
    path: OwnedObjectPath,
}

impl Thing {
    pub fn icon(&self) -> char {
        match self.kind.as_str() {
            k if k.starts_with("audio-head") => '\u{f02cb}',
            k if k.starts_with("audio") => '\u{f04c3}',
            "input-keyboard" => '\u{f030c}',
            "input-mouse" => '\u{f037d}',
            "input-gaming" => '\u{f0297}',
            "phone" => '\u{f011c}',
            "computer" => '\u{f0322}',
            _ => '\u{f00af}',
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Blue {
    adapter: Option<OwnedObjectPath>,
    pub on: bool,
    pub finding: bool,
    pub things: Vec<Thing>,
}

impl Blue {
    pub fn sort(&mut self) {
        self.things.sort_by_key(|t| (!t.on, !t.known, t.name.to_lowercase(), t.path.to_string()));
    }

    /// Whether it is on, and what is connected.
    pub fn sign(&self) -> Option<(bool, String)> {
        self.adapter.as_ref()?;
        Some((self.on, self.things.iter().filter(|t| t.on).map(|t| t.name.clone()).next().unwrap_or_default()))
    }
}

pub enum Wish {
    Power(OwnedObjectPath, bool),
    Find(OwnedObjectPath, bool),
    /// or let it go
    Connect(Thing),
    Forget(OwnedObjectPath, Thing),
}

/// Something a device wants to know, or wants to be typed on it.
pub struct Question {
    pub says: String,
    /// if it needs an answer
    pub answer: Option<mpsc::Sender<bool>>,
}

/// the user didn't want the device
static NO: AtomicBool = AtomicBool::new(false);
static ASK: Mutex<Option<channel::Sender<Option<Question>>>> = Mutex::new(None);

fn say(question: Option<Question>) {
    if let Some(ask) = &*ASK.lock().unwrap() {
        let _ = ask.send(question);
    }
}

async fn look(bus: &Connection) -> Blue {
    let mut blue = Blue::default();
    if !is_there(bus, NAME).await {
        return blue;
    }
    type All = HashMap<OwnedObjectPath, HashMap<String, Props>>;
    let all: All = call(bus, NAME, "/", "org.freedesktop.DBus.ObjectManager", "GetManagedObjects", &()).await.unwrap_or_default();
    let mut adapters: Vec<_> = all.iter().filter_map(|(path, sides)| Some((path, sides.get(ADAPTER)?))).collect();
    adapters.sort_by_key(|(path, _)| path.to_string());
    let Some((path, about)) = adapters.first() else { return blue };
    blue.on = get(about, "Powered").unwrap_or(false);
    blue.finding = get(about, "Discovering").unwrap_or(false);
    blue.adapter = Some((*path).clone());
    for (path, sides) in &all {
        let Some(about) = sides.get(DEVICE) else { continue };
        let name = get::<String>(about, "Name").and(get::<String>(about, "Alias")).unwrap_or_default();
        let known = get(about, "Paired").unwrap_or(false);
        // the many things without a name are nothing anybody looks for
        if (name.is_empty() && !known) || get::<OwnedObjectPath>(about, "Adapter").as_ref() != blue.adapter.as_ref() {
            continue;
        }
        blue.things.push(Thing {
            name, known, kind: get(about, "Icon").unwrap_or_default(), on: get(about, "Connected").unwrap_or(false),
            battery: sides.get("org.bluez.Battery1").and_then(|b| get(b, "Percentage")), path: path.clone(),
        });
    }
    blue.sort();
    blue
}

async fn set(bus: &Connection, path: &OwnedObjectPath, interface: &str, key: &str, value: bool) -> zbus::Result<()> {
    call(bus, NAME, path.as_str(), "org.freedesktop.DBus.Properties", "Set", &(interface, key, Variant::from(value))).await
}

async fn act(bus: &Connection, wish: Wish) -> zbus::Result<()> {
    match wish {
        Wish::Power(adapter, on) => set(bus, &adapter, ADAPTER, "Powered", on).await,
        Wish::Find(adapter, on) => {
            // it was looking already, or has stopped by itself
            let _: zbus::Result<()> = call(bus, NAME, adapter.as_str(), ADAPTER, if on { "StartDiscovery" } else { "StopDiscovery" }, &()).await;
            Ok(())
        }
        Wish::Connect(thing) if thing.on => call(bus, NAME, thing.path.as_str(), DEVICE, "Disconnect", &()).await,
        Wish::Connect(thing) => {
            if !thing.known {
                NO.store(false, Relaxed);
                let done = pair(&thing).await;
                say(None);
                if done.is_err() && NO.load(Relaxed) {
                    // that was the user
                    return Ok(());
                }
                done?;
                set(bus, &thing.path, DEVICE, "Trusted", true).await?;
            }
            call(bus, NAME, thing.path.as_str(), DEVICE, "Connect", &()).await
        }
        Wish::Forget(adapter, thing) => call(bus, NAME, adapter.as_str(), ADAPTER, "RemoveDevice", &(&thing.path,)).await,
    }
}

/// On a connection of its own: the user is asked on it, and may take a while.
async fn pair(thing: &Thing) -> zbus::Result<()> {
    let bus = zbus::connection::Builder::system().method_timeout(Duration::from_secs(90)).build().await?;
    let (answers, mut letters) = (bus.clone(), MessageStream::from(&bus));
    let name = thing.name.clone();
    std::thread::spawn(move || zbus::block_on(async move {
        while let Some(Ok(letter)) = poll_fn(|cx| Pin::new(&mut letters).poll_next(cx)).await {
            let header = letter.header();
            if letter.message_type() != Type::MethodCall || header.path().is_none_or(|p| p.as_str() != AGENT) {
                continue;
            }
            let body = letter.body();
            let done = match header.member().map(|m| m.as_str()).unwrap_or_default() {
                "RequestConfirmation" => {
                    let code = body.deserialize::<(ObjectPath, u32)>().map_or(0, |(_, code)| code);
                    let (answer, wait) = mpsc::channel();
                    say(Some(Question { says: format!("Does {name} show {code:06}?"), answer: Some(answer) }));
                    let yes = wait.recv_timeout(Duration::from_secs(60)) == Ok(true);
                    NO.store(!yes, Relaxed);
                    if yes { answers.reply(&header, &()).await } else {
                        answers.reply_error(&header, "org.bluez.Error.Rejected", &("no",)).await
                    }
                }
                "DisplayPasskey" => {
                    if let Ok((_, code, _)) = body.deserialize::<(ObjectPath, u32, u16)>() {
                        say(Some(Question { says: format!("Type {code:06} on {name}, then Enter"), answer: None }));
                    }
                    answers.reply(&header, &()).await
                }
                "DisplayPinCode" => {
                    if let Ok((_, code)) = body.deserialize::<(ObjectPath, &str)>() {
                        say(Some(Question { says: format!("Type {code} on {name}, then Enter"), answer: None }));
                    }
                    answers.reply(&header, &()).await
                }
                // what nearly every old headset has
                "RequestPinCode" => answers.reply(&header, &("0000",)).await,
                "RequestPasskey" => answers.reply(&header, &(0u32,)).await,
                _ => answers.reply(&header, &()).await,
            };
            if done.is_err() {
                return;
            }
        }
    }));
    let manager = "org.bluez.AgentManager1";
    let _: () = call(&bus, NAME, "/org/bluez", manager, "RegisterAgent", &(ObjectPath::try_from(AGENT)?, "KeyboardDisplay")).await?;
    let done = call(&bus, NAME, thing.path.as_str(), DEVICE, "Pair", &()).await;
    let _ = bus.close().await;
    done
}

pub fn start(state: &Rune) -> Line<Wish> {
    let (ask, questions) = channel::channel();
    let _ = state.handle.insert_source(questions, |event, _, state| {
        if let channel::Event::Msg(question) = event {
            state.question = question;
            state.queue_redraw();
        }
    });
    *ASK.lock().unwrap() = Some(ask);
    listen(&state.handle, Place::System, "Bluetooth says no", &[
        "type='signal',sender='org.bluez'",
        "type='signal',sender='org.freedesktop.DBus',member='NameOwnerChanged',arg0='org.bluez'",
    ], 45, look, act, |state, mut blue: Blue| {
        if state.drops(crate::bar::BarPart::Bluetooth) {
            crate::drops::keep_order(&mut blue.things, &state.blue.things, |t| t.path.clone());
        }
        if state.blue != blue {
            state.ui.signs.blue = blue.sign();
            state.blue = blue;
            state.queue_redraw();
        }
    })
}

impl Rune {
    pub fn ask_blue(&self, wish: impl FnOnce(OwnedObjectPath) -> Wish) {
        if let (Some(adapter), Some(line)) = (self.blue.adapter.clone(), &self.lines.blue) {
            line.ask(wish(adapter));
        }
    }
}
