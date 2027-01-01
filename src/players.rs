//! What is playing, from every program that can say so (MPRIS).

use zbus::Connection;

use crate::{
    bus::{Line, Place, Props, call, get, listen, props},
    state::Rune,
};

const PLAYER: &str = "org.mpris.MediaPlayer2.Player";
const PATH: &str = "/org/mpris/MediaPlayer2";

#[derive(Clone, Debug, PartialEq)]
pub struct Player {
    /// on the bus
    name: String,
    /// as people know it
    pub app: String,
    pub plays: bool,
    pub title: String,
    pub artist: String,
}

impl Player {
    pub fn says(&self) -> String {
        if self.artist.is_empty() { self.title.clone() } else { format!("{} - {}", self.title, self.artist) }
    }
}

pub struct Wish {
    pub player: Player,
    /// PlayPause, Next or Previous
    pub what: &'static str,
}

/// The one that plays, or else one that could.
async fn look(bus: &Connection) -> Option<Player> {
    let names: Vec<String> = call(bus, "org.freedesktop.DBus", "/org/freedesktop/DBus", "org.freedesktop.DBus", "ListNames", &()).await.unwrap_or_default();
    let mut best: Option<Player> = None;
    for name in names.into_iter().filter(|n| n.starts_with("org.mpris.MediaPlayer2.")) {
        let now = props(bus, &name, PATH, PLAYER).await;
        let Some(song) = get::<Props>(&now, "Metadata") else { continue };
        let title = get::<String>(&song, "xesam:title").unwrap_or_default();
        let state = get::<String>(&now, "PlaybackStatus").unwrap_or_default();
        if title.is_empty() || state == "Stopped" || best.as_ref().is_some_and(|b| b.plays) {
            continue;
        }
        let app = get(&props(bus, &name, PATH, "org.mpris.MediaPlayer2").await, "Identity").unwrap_or_default();
        let artist = get::<Vec<String>>(&song, "xesam:artist").unwrap_or_default().join(", ");
        let one = Player { name, app, plays: state == "Playing", title, artist };
        if best.is_none() || one.plays {
            best = Some(one);
        }
    }
    best
}

async fn act(bus: &Connection, wish: Wish) -> zbus::Result<()> {
    call(bus, &wish.player.name, PATH, PLAYER, wish.what, &()).await
}

pub fn start(state: &Rune) -> Line<Wish> {
    listen(&state.handle, Place::User(state.bus_address.clone()), "The player doesn't answer", &[
        "type='signal',path='/org/mpris/MediaPlayer2',interface='org.freedesktop.DBus.Properties'",
        "type='signal',sender='org.freedesktop.DBus',member='NameOwnerChanged',arg0namespace='org.mpris.MediaPlayer2'",
    ], 3, look, act, |state, player: Option<Player>| {
        state.ui.signs.media = player.as_ref().map(|p| (p.plays, p.says(), p.title.clone()));
        state.player = player;
        state.queue_redraw();
    })
}
