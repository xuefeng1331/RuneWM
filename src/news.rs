//! Tells scripts what happens: `runewm msg events`, and `on = event command` in the settings.

use std::{io::{Read, Write}, os::unix::net::UnixStream, time::Duration};

use tracing::warn;

use crate::state::Rune;

/// What `on` can wait for.
pub const EVENTS: [&str; 17] = [
    "open", "close", "focus", "title", "state", "move", "workspace", "mode", "lock", "unlock", "screen", "settings", "share", "notification", "timer", "quit", "urgent",
];

/// More programs than this in a second are a mistake, such as two of them answering each other.
const MOST: u32 = 20;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct One {
    pub id: u64,
    pub app: String,
    pub title: String,
    /// counted from 1
    pub ws: usize,
    /// floating, maximized, fullscreen, minimized, top, urgent, stuck
    pub is: [bool; 7],
}

/// How things were when we last looked.
#[derive(Clone, Debug, Default, PartialEq)]
struct Seen {
    wins: Vec<One>,
    focus: u64,
    ws: usize,
    mode: String,
    locked: bool,
    sharing: bool,
    screen: (i32, i32, f64),
    settings: u32,
}

#[derive(Default)]
pub struct News {
    seen: Option<Seen>,
    readers: Vec<UnixStream>,
    /// goes up with every change of the settings
    pub settings: u32,
    /// programs started since this moment
    started: (Duration, u32),
}

/// Text as JSON wants it.
pub fn quote(text: &str) -> String {
    let mut out = String::from("\"");
    for c in text.chars() {
        match c {
            '"' => out += "\\\"",
            '\\' => out += "\\\\",
            c if (c as u32) < 0x20 || c as u32 == 0x7f => out += &format!("\\u{:04x}", c as u32),
            c => out.push(c),
        }
    }
    out + "\""
}

impl One {
    /// The inside of a JSON object.
    pub fn json(&self) -> String {
        let [floating, maximized, fullscreen, minimized, top, urgent, stuck] = self.is;
        format!(
            "\"id\":{},\"app\":{},\"title\":{},\"workspace\":{},\"floating\":{floating},\"maximized\":{maximized},\"fullscreen\":{fullscreen},\"minimized\":{minimized},\"top\":{top},\"urgent\":{urgent},\"stuck\":{stuck}",
            self.id, quote(&self.app), quote(&self.title), self.ws,
        )
    }
}

/// What happened in between, each with the window it is about.
fn changes(old: &Seen, new: &Seen) -> Vec<(&'static str, Option<One>)> {
    let mut out = Vec::new();
    let find = |all: &Seen, id: u64| all.wins.iter().find(|w| w.id == id).cloned();
    out.extend(old.wins.iter().filter(|w| find(new, w.id).is_none()).map(|w| ("close", Some(w.clone()))));
    for w in &new.wins {
        let Some(was) = find(old, w.id) else {
            out.push(("open", Some(w.clone())));
            continue;
        };
        let what = [("title", (&was.title, &was.app) != (&w.title, &w.app)), ("move", was.ws != w.ws), ("state", was.is != w.is), ("urgent", !was.is[5] && w.is[5])];
        out.extend(what.into_iter().filter(|(_, yes)| *yes).map(|(name, _)| (name, Some(w.clone()))));
    }
    let now = find(new, new.focus);
    let what = [
        ("workspace", old.ws != new.ws), ("focus", old.focus != new.focus), ("mode", old.mode != new.mode),
        ("lock", !old.locked && new.locked), ("unlock", old.locked && !new.locked), ("screen", old.screen != new.screen),
        ("share", old.sharing != new.sharing), ("settings", old.settings != new.settings),
    ];
    out.extend(what.into_iter().filter(|(_, yes)| *yes).map(|(name, _)| (name, now.clone())));
    out
}

impl Rune {
    pub fn about(&self, w: &crate::shell::Win) -> One {
        One { id: w.id, app: w.app_id(), title: w.title(), ws: w.ws + 1, is: [w.floating, w.maximized, w.fullscreen, w.minimized, w.top, w.calls.is_some(), w.hangs] }
    }

    /// From now on this one hears everything.
    pub fn add_reader(&mut self, stream: UnixStream) -> Result<(), String> {
        self.news.readers.retain(|r| !gone(r));
        if self.news.readers.len() >= 64 {
            return Err("too many are listening already".into());
        }
        stream.set_nonblocking(true).map_err(|err| err.to_string())?;
        self.news.readers.push(stream);
        Ok(())
    }

    /// Looks for changes and tells whoever wants to know. Costs nothing if nobody does.
    pub fn tell_news(&mut self) {
        if self.news.readers.is_empty() && self.config.on.is_empty() {
            self.news.seen = None;
            return;
        }
        let size = self.output_size();
        let new = Seen {
            wins: self.wm.wins.iter().map(|w| self.about(w)).collect(), focus: self.wm.focused().unwrap_or(0), ws: self.wm.ws + 1,
            mode: self.mode.clone(), locked: self.lock.on, sharing: self.ui.sharing, screen: (size.w, size.h, self.zoom()), settings: self.news.settings,
        };
        let Some(old) = self.news.seen.replace(new.clone()).filter(|old| *old != new) else { return };
        for (event, window) in changes(&old, &new) {
            self.announce(event, window);
        }
    }

    pub fn announce(&mut self, event: &'static str, window: Option<One>) {
        let about = window.as_ref().map_or(String::new(), |w| match event {
            "notification" => format!(",\"app\":{},\"title\":{}", quote(&w.app), quote(&w.title)),
            _ => format!(",\"window\":{{{}}}", w.json()),
        });
        let line = format!("{{\"event\":\"{event}\",\"workspace\":{},\"mode\":{}{about}}}\n", self.wm.ws + 1, quote(&self.mode));
        // whoever doesn't keep up is let go, as half a line would be worse
        self.news.readers.retain_mut(|r| matches!(r.write(line.as_bytes()), Ok(n) if n == line.len()));
        let commands: Vec<String> = self.config.on.iter().filter(|(name, _)| name == event).map(|(_, command)| command.clone()).collect();
        if commands.is_empty() {
            return;
        }
        let now = self.time();
        // the last chance to do something always counts
        if event == "quit" || now.saturating_sub(self.news.started.0) > Duration::from_secs(1) {
            self.news.started = (now, 0);
        }
        let w = window.unwrap_or_default();
        // as variables: a title can hold anything, and must not become part of a command
        let clean = |text: &str| text.replace('\0', "");
        let vars = [
            ("RUNEWM_EVENT", event.to_string()), ("RUNEWM_WORKSPACE", (self.wm.ws + 1).to_string()), ("RUNEWM_MODE", self.mode.clone()),
            ("RUNEWM_WINDOW", if w.id == 0 { String::new() } else { w.id.to_string() }), ("RUNEWM_APP", clean(&w.app)), ("RUNEWM_TITLE", clean(&w.title)),
        ];
        for command in commands {
            self.news.started.1 += 1;
            match self.news.started.1 {
                n if n <= MOST => { self.start(&command, &vars); }
                n if n == MOST + 1 => warn!("too much happens at once, {} and others are left out", crate::state::program(&command)),
                _ => {}
            }
        }
    }

    /// Everything there is to know, for programs.
    pub fn json(&self) -> String {
        let size = self.output_size();
        let (focus, seen) = (self.wm.focused(), self.wm.visible().iter().map(|w| w.id).collect::<Vec<_>>());
        let wins: Vec<String> = self.wm.wins.iter().map(|w| {
            let at = w.area(size);
            format!(
                "{{{},\"x\":{},\"y\":{},\"width\":{},\"height\":{},\"visible\":{},\"focused\":{},\"pocket\":{}}}", self.about(w).json(),
                at.loc.x, at.loc.y, at.size.w, at.size.h, seen.contains(&w.id), focus == Some(w.id), w.pocket.as_deref().map_or("null".into(), quote),
            )
        }).collect();
        format!(
            "{{\"version\":{},\"screen\":{{\"width\":{},\"height\":{},\"scale\":{}}},\"workspace\":{},\"focus\":{},\"mode\":{},\"locked\":{},\"theme\":{},\"windows\":[{}]}}\n",
            quote(env!("CARGO_PKG_VERSION")), size.w, size.h, self.zoom(), self.wm.ws + 1, focus.map_or("null".into(), |id| id.to_string()),
            quote(&self.mode), self.lock.on, quote(&self.config.look.theme_name), wins.join(","),
        )
    }
}

/// Whether the other side has hung up.
fn gone(stream: &UnixStream) -> bool {
    let mut one = [0];
    matches!((&mut &*stream).read(&mut one), Ok(0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_changed() {
        let one = |id, title: &str, ws| One { id, title: title.into(), ws, ..One::default() };
        let old = Seen { wins: vec![one(1, "a", 1), one(2, "b", 1)], focus: 1, ws: 1, ..Seen::default() };
        let mut new = Seen { wins: vec![one(2, "bb", 2), one(3, "c", 1)], focus: 3, ws: 1, ..Seen::default() };
        new.wins[0].is[0] = true;
        let names = |old, new| changes(old, new).into_iter().map(|(name, w)| (name, w.map_or(0, |w| w.id))).collect::<Vec<_>>();
        assert_eq!(names(&old, &new), [("close", 1), ("title", 2), ("move", 2), ("state", 2), ("open", 3), ("focus", 3)]);
        let later = Seen { mode: "x".into(), locked: true, ..new.clone() };
        assert_eq!(names(&new, &later), [("mode", 3), ("lock", 3)]);
        assert!(names(&old, &old).is_empty());
        assert!(changes(&old, &new).iter().all(|(name, _)| EVENTS.contains(name)));
    }

    #[test]
    fn quoted() {
        assert_eq!(quote("a \"b\" \\ \n雪\u{1b}"), "\"a \\\"b\\\" \\\\ \\u000a雪\\u001b\"");
    }
}
