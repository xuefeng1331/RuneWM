//! The input method that is on, and the others there are, from Fcitx.

use zbus::Connection;

use crate::{
    bus::{Line, Place, Props, call, is_there, listen},
    config::{ImeShows, Look},
    state::Rune,
};

const NAME: &str = "org.fcitx.Fcitx5";
const PATH: &str = "/controller";
const CONTROLLER: &str = "org.fcitx.Fcitx.Controller1";

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Method {
    pub id: String,
    pub name: String,
    /// a few letters
    pub label: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Methods {
    pub now: String,
    pub all: Vec<Method>,
}

impl Methods {
    /// What the bar shows; nothing if there is only one.
    pub fn sign(&self, look: &Look) -> String {
        let Some(now) = self.all.iter().find(|m| m.id == self.now).filter(|_| self.all.len() > 1) else { return String::new() };
        let own = look.ime_names.split(',').filter_map(|one| one.trim().split_once(char::is_whitespace))
            .find(|(which, _)| [&now.label, &now.id, &now.name].iter().any(|n| n.eq_ignore_ascii_case(which)));
        match own {
            Some((_, words)) => crate::text::fit(words.trim(), 16),
            None if look.ime_shows == ImeShows::Name => crate::text::fit(&now.name, 16),
            None => crate::text::fit(if now.label.is_empty() { &now.id } else { &now.label }, 4),
        }
    }
}

pub enum Wish {
    Use(String),
    Toggle,
}

/// id, name, its own name, icon, label, language, addon, can be set up, layout, more
type Entry = (String, String, String, String, String, String, String, bool, String, Props);

async fn look(bus: &Connection) -> Methods {
    // asking would start it
    if !is_there(bus, NAME).await {
        return Methods::default();
    }
    let mut now: String = call(bus, NAME, PATH, CONTROLLER, "CurrentInputMethod", &()).await.unwrap_or_default();
    let group: String = call(bus, NAME, PATH, CONTROLLER, "CurrentInputMethodGroup", &()).await.unwrap_or_default();
    let full: zbus::Result<(String, String, String, Props, Vec<Entry>)> = call(bus, NAME, PATH, CONTROLLER, "FullInputMethodGroupInfo", &(group.as_str(),)).await;
    let all: Vec<Method> = match full {
        Ok((.., all)) => all.into_iter().map(|e| {
            // some have no letters of their own, but all know their language, such as vi or zh_CN
            let label = if e.4.is_empty() { e.5.split('_').next().unwrap_or_default().into() } else { e.4 };
            Method { id: e.0, name: e.1, label }
        }).collect(),
        // an older one
        Err(_) => {
            let few: zbus::Result<(String, Vec<(String, String)>)> = call(bus, NAME, PATH, CONTROLLER, "InputMethodGroupInfo", &(group,)).await;
            few.map(|(_, all)| all).unwrap_or_default().into_iter().map(|(id, _)| Method { name: id.clone(), label: String::new(), id }).collect()
        }
    };
    // it doesn't say before something was typed somewhere; until then it is the first one
    if now.is_empty() && let Some(first) = all.first() {
        now = first.id.clone();
    }
    Methods { now, all }
}

async fn act(bus: &Connection, wish: Wish) -> zbus::Result<()> {
    match wish {
        Wish::Use(id) => call(bus, NAME, PATH, CONTROLLER, "SetCurrentIM", &(id,)).await,
        Wish::Toggle => call(bus, NAME, PATH, CONTROLLER, "Toggle", &()).await,
    }
}

pub fn start(state: &Rune) -> Line<Wish> {
    listen(&state.handle, Place::User(state.bus_address.clone()), "Fcitx doesn't answer", &[
        "type='signal',sender='org.freedesktop.DBus',member='NameOwnerChanged',arg0='org.fcitx.Fcitx5'",
        "type='signal',interface='org.fcitx.Fcitx.Controller1'",
    ], 3, look, act, |state, methods: Methods| {
        if state.methods != methods {
            state.ui.signs.ime = methods.sign(&state.config.look);
            state.methods = methods;
            state.queue_redraw();
        }
    })
}
