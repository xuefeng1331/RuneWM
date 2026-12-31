//! The power modes of the computer: save power, balanced, full speed. power-profiles-daemon or tuned knows them.

use std::collections::HashMap;

use zbus::{Connection, OwnedVariant};

use crate::{
    bus::{Line, Place, Props, call, get, listen, props},
    state::Rune,
};

/// The same service under its new and its old name.
const NAMES: [(&str, &str); 2] = [("org.freedesktop.UPower.PowerProfiles", "/org/freedesktop/UPower/PowerProfiles"), ("net.hadess.PowerProfiles", "/net/hadess/PowerProfiles")];

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Profiles {
    pub all: Vec<String>,
    pub now: String,
}

/// What it is called for people.
pub fn says(name: &str) -> String {
    match name {
        "power-saver" => "Save power".into(),
        "balanced" => "Balanced".into(),
        "performance" => "Full speed".into(),
        other => other.into(),
    }
}

fn read(props: &Props) -> Option<Profiles> {
    let all: Vec<HashMap<String, OwnedVariant>> = get(props, "Profiles")?;
    let all: Vec<String> = all.iter().filter_map(|p| get(p, "Profile")).collect();
    Some(Profiles { now: get(props, "ActiveProfile")?, all }).filter(|p| !p.all.is_empty())
}

async fn look(bus: &Connection) -> Profiles {
    for (name, path) in NAMES {
        if let Some(found) = read(&props(bus, name, path, name).await) {
            return found;
        }
    }
    Profiles::default()
}

async fn act(bus: &Connection, wish: String) -> zbus::Result<()> {
    let mut end = Ok(());
    for (name, path) in NAMES {
        end = call(bus, name, path, "org.freedesktop.DBus.Properties", "Set", &(name, "ActiveProfile", zbus::Variant::from(wish.as_str()))).await;
        if end.is_ok() {
            break;
        }
    }
    end
}

pub fn start(state: &Rune) -> Line<String> {
    listen(&state.handle, Place::System, "The power mode doesn't change", &[
        "type='signal',path='/org/freedesktop/UPower/PowerProfiles',member='PropertiesChanged'",
        "type='signal',path='/net/hadess/PowerProfiles',member='PropertiesChanged'",
    ], 5, look, act, |state, found: Profiles| {
        state.profiles = found;
        state.gate_modes();
        state.queue_redraw();
    })
}
