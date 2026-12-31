//! Networks, through NetworkManager.

use std::{collections::HashMap, time::Duration};

use zbus::{Connection, ObjectPath, OwnedObjectPath, Variant};

use crate::{
    bus::{Line, Place, Props, call, get, is_there, listen, props},
    state::Rune,
};

const NAME: &str = "org.freedesktop.NetworkManager";
const ROOT: &str = "/org/freedesktop/NetworkManager";
const SETTINGS: &str = "/org/freedesktop/NetworkManager/Settings";

#[derive(Clone, Debug, PartialEq)]
pub struct Spot {
    pub name: String,
    /// percent
    pub strength: u8,
    pub locked: bool,
    /// needs more than a password, such as a name; the full program has to do that
    pub hard: bool,
    pub on: bool,
    /// its access point
    path: OwnedObjectPath,
    device: OwnedObjectPath,
    /// the saved connection
    pub known: Option<OwnedObjectPath>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Saved {
    pub name: String,
    pub on: bool,
    path: OwnedObjectPath,
    /// while it is on
    active: Option<OwnedObjectPath>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Net {
    /// whether there is NetworkManager and something to connect with
    pub there: bool,
    /// none without a card for it
    pub wifi: Option<bool>,
    pub spots: Vec<Spot>,
    /// cards for a cable, and whether they are connected
    pub cables: Vec<(String, bool)>,
    pub vpns: Vec<Saved>,
    pub joining: bool,
    /// no way out to the internet
    pub stuck: bool,
}

impl Net {
    /// The one in use, those that are known, and the strong ones first.
    pub fn sort(&mut self) {
        self.spots.sort_by_key(|s| (!s.on, s.known.is_none(), std::cmp::Reverse(s.strength), s.name.clone()));
    }
}

pub enum Wish {
    Wifi(bool),
    Scan,
    Join(Spot, String),
    Leave(Spot),
    Forget(Spot),
    Vpn(Saved),
}

impl Net {
    /// An icon and a name for the bar.
    pub fn sign(&self) -> Option<(char, String)> {
        if !self.there {
            return None;
        }
        let vpn = self.vpns.iter().find(|v| v.on);
        Some(match self.spots.iter().find(|s| s.on) {
            _ if self.joining => ('\u{f092f}', "…".into()),
            _ if let Some(vpn) = vpn => ('\u{f0582}', vpn.name.clone()),
            _ if self.cables.iter().any(|c| c.1) => ('\u{f0200}', "cable".into()),
            Some(spot) => (bars(spot.strength), spot.name.clone()),
            None => (if self.wifi.is_some() { '\u{f092d}' } else { '\u{f0200}' }, String::new()),
        })
    }
}

/// The icon for how well it is heard.
pub fn bars(strength: u8) -> char {
    match strength { 0..26 => '\u{f091f}', 26..51 => '\u{f0922}', 51..76 => '\u{f0925}', _ => '\u{f0928}' }
}

async fn all(bus: &Connection, path: &str, side: &str) -> Props {
    props(bus, NAME, path, &format!("{NAME}{side}")).await
}

fn paths(props: &Props, key: &str) -> Vec<OwnedObjectPath> {
    get(props, key).unwrap_or_default()
}

async fn look(bus: &Connection) -> Net {
    let mut net = Net::default();
    if !is_there(bus, NAME).await {
        return net;
    }
    let root = all(bus, ROOT, "").await;
    // 1 none, 2 behind a page to sign in, 3 limited
    net.stuck = matches!(get::<u32>(&root, "Connectivity"), Some(1..=3));
    let mut active = Vec::new();
    for path in paths(&root, "ActiveConnections") {
        let now = all(bus, path.as_str(), ".Connection.Active").await;
        net.joining |= get::<u32>(&now, "State") == Some(1);
        active.push((path, get::<OwnedObjectPath>(&now, "Connection"), get::<OwnedObjectPath>(&now, "SpecificObject")));
    }
    // what is saved: networks that are known, and tunnels
    let mut known: HashMap<String, OwnedObjectPath> = HashMap::new();
    let saved: Vec<OwnedObjectPath> = call(bus, NAME, SETTINGS, "org.freedesktop.NetworkManager.Settings", "ListConnections", &()).await.unwrap_or_default();
    for path in saved {
        let all: HashMap<String, Props> = call(bus, NAME, path.as_str(), "org.freedesktop.NetworkManager.Settings.Connection", "GetSettings", &()).await.unwrap_or_default();
        let Some(about) = all.get("connection") else { continue };
        match get::<String>(about, "type").unwrap_or_default().as_str() {
            "802-11-wireless" => if let Some(name) = all.get("802-11-wireless").and_then(|w| get::<Vec<u8>>(w, "ssid")) {
                known.insert(String::from_utf8_lossy(&name).into(), path);
            },
            "vpn" | "wireguard" => {
                let on = active.iter().find(|(_, c, _)| c.as_ref() == Some(&path)).map(|(a, ..)| a.clone());
                net.vpns.push(Saved { name: get(about, "id").unwrap_or_default(), on: on.is_some(), path, active: on });
            }
            _ => {}
        }
    }
    net.vpns.sort_by_key(|v| v.name.to_lowercase());
    for device in paths(&root, "Devices") {
        let about = all(bus, device.as_str(), ".Device").await;
        if get::<bool>(&about, "Managed") == Some(false) {
            continue;
        }
        match get::<u32>(&about, "DeviceType") {
            Some(1) => net.cables.push((get(&about, "Interface").unwrap_or_default(), get::<u32>(&about, "State") == Some(100))),
            Some(2) => {
                net.wifi = Some(get(&root, "WirelessEnabled").unwrap_or(false));
                let air = all(bus, device.as_str(), ".Device.Wireless").await;
                let on = get::<OwnedObjectPath>(&air, "ActiveAccessPoint").unwrap_or_default();
                for path in paths(&air, "AccessPoints") {
                    let about = all(bus, path.as_str(), ".AccessPoint").await;
                    let name = String::from_utf8_lossy(&get::<Vec<u8>>(&about, "Ssid").unwrap_or_default()).into_owned();
                    let keys = get::<u32>(&about, "WpaFlags").unwrap_or(0) | get::<u32>(&about, "RsnFlags").unwrap_or(0);
                    let spot = Spot {
                        strength: get(&about, "Strength").unwrap_or(0), locked: keys != 0 || get::<u32>(&about, "Flags").unwrap_or(0) & 1 != 0,
                        // 0x200: a company's, with names; old WEP has neither of the two
                        hard: keys & 0x200 != 0, on: path == on, known: known.get(&name).cloned(), device: device.clone(), name, path,
                    };
                    // a network can have many of these, and the best one counts
                    match net.spots.iter_mut().find(|s| s.name == spot.name) {
                        _ if spot.name.trim_matches('\0').is_empty() => {}
                        Some(old) => if !old.on && (spot.on || spot.strength > old.strength) { *old = spot },
                        None => net.spots.push(spot),
                    }
                }
            }
            _ => {}
        }
    }
    net.sort();
    net.there = net.wifi.is_some() || !net.cables.is_empty();
    net
}

async fn act(bus: &Connection, wish: Wish) -> zbus::Result<()> {
    let none = ObjectPath::try_from("/")?;
    match wish {
        Wish::Wifi(on) => call(bus, NAME, ROOT, "org.freedesktop.DBus.Properties", "Set", &(NAME, "WirelessEnabled", Variant::from(on))).await,
        Wish::Scan => {
            let root = all(bus, ROOT, "").await;
            for device in paths(&root, "Devices") {
                // it says no to other kinds of cards, and when it has just done so
                let _: zbus::Result<()> = call(bus, NAME, device.as_str(), "org.freedesktop.NetworkManager.Device.Wireless", "RequestScan", &(HashMap::<&str, Variant>::new(),)).await;
            }
            Ok(())
        }
        Wish::Join(spot, password) => match spot.known {
            Some(known) if password.is_empty() => {
                let _: OwnedObjectPath = call(bus, NAME, ROOT, NAME, "ActivateConnection", &(&known, &spot.device, &spot.path)).await?;
                Ok(())
            }
            known => {
                let mut about: HashMap<&str, HashMap<&str, Variant>> = HashMap::new();
                if !password.is_empty() {
                    about.insert("802-11-wireless-security", HashMap::from([("psk", Variant::from(password))]));
                }
                let (saved, active): (OwnedObjectPath, OwnedObjectPath) = call(bus, NAME, ROOT, NAME, "AddAndActivateConnection", &(about, &spot.device, &spot.path)).await?;
                let done = joined(bus, &active).await;
                // the one with the wrong password goes
                let old = if done { known } else { Some(saved) };
                if let Some(old) = old {
                    let _: zbus::Result<()> = call(bus, NAME, old.as_str(), "org.freedesktop.NetworkManager.Settings.Connection", "Delete", &()).await;
                }
                if done { Ok(()) } else { Err(zbus::Error::Failure(format!("{} said no. Is the password right?", spot.name))) }
            }
        },
        Wish::Leave(spot) => call(bus, NAME, spot.device.as_str(), "org.freedesktop.NetworkManager.Device", "Disconnect", &()).await,
        Wish::Forget(spot) => match spot.known {
            Some(known) => call(bus, NAME, known.as_str(), "org.freedesktop.NetworkManager.Settings.Connection", "Delete", &()).await,
            None => Ok(()),
        },
        Wish::Vpn(Saved { active: Some(active), .. }) => call(bus, NAME, ROOT, NAME, "DeactivateConnection", &(active,)).await,
        Wish::Vpn(vpn) => {
            let _: OwnedObjectPath = call(bus, NAME, ROOT, NAME, "ActivateConnection", &(&vpn.path, &none, &none)).await?;
            Ok(())
        }
    }
}

/// Waits until a new connection is up, or gone.
async fn joined(bus: &Connection, active: &OwnedObjectPath) -> bool {
    for _ in 0..120 {
        // 2: up; 3 and 4: going and gone, and then there is nothing to ask anymore
        match get::<u32>(&all(bus, active.as_str(), ".Connection.Active").await, "State") {
            Some(2) => return true,
            Some(0 | 1) => std::thread::sleep(Duration::from_millis(250)),
            _ => return false,
        }
    }
    false
}

pub fn start(state: &Rune) -> Line<Wish> {
    listen(&state.handle, Place::System, "The network says no", &[
        "type='signal',sender='org.freedesktop.NetworkManager',interface='org.freedesktop.DBus.Properties',path_namespace='/org/freedesktop/NetworkManager'",
        "type='signal',sender='org.freedesktop.NetworkManager',interface='org.freedesktop.NetworkManager.Settings'",
        "type='signal',sender='org.freedesktop.DBus',member='NameOwnerChanged',arg0='org.freedesktop.NetworkManager'",
    ], 30, look, act, |state, mut net: Net| {
        if state.drops(crate::bar::BarPart::Network) {
            crate::drops::keep_order(&mut net.spots, &state.net.spots, |s| s.name.clone());
        }
        if state.net != net {
            state.ui.signs.net = net.sign();
            state.net = net;
            state.queue_redraw();
        }
    })
}

