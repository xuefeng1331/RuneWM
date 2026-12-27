//! Notifications: the org.freedesktop.Notifications service, and the cards it puts at the top right.

use std::{collections::HashMap, time::Duration};

use smithay::reexports::calloop::{
    LoopHandle, channel,
    timer::{TimeoutAction, Timer},
};
use tracing::{info, warn};
use zbus::{OwnedVariant, names::BusName};

use crate::{
    layout::Rect,
    state::Glyph,
    text::{Fonts, Grid, Panel, Style, char_cols, fit, text_cols},
    ui::theme::*,
};

const PATH: &str = "/org/freedesktop/Notifications";
const NAME: &str = "org.freedesktop.Notifications";
const WIDTH: i32 = 46;
const LINES: usize = 5;

/// Why a card went away, as the specification counts.
#[derive(Clone, Copy)]
pub enum Gone {
    Expired = 1,
    Dismissed = 2,
    ByApp = 3,
}

#[derive(Debug, Default)]
struct Message {
    id: u32,
    app: String,
    summary: String,
    body: String,
    /// what to tell the app, and what the button says
    actions: Vec<(String, String)>,
    critical: bool,
    /// milliseconds; below zero means we decide, zero means until it is clicked
    timeout: i32,
}

enum Event {
    Ready(zbus::Connection),
    Show(Message),
    Close(u32),
}

struct Server {
    out: channel::Sender<Event>,
    last: u32,
}

#[zbus::interface(name = "org.freedesktop.Notifications")]
impl Server {
    fn get_capabilities(&self) -> Vec<&'static str> {
        vec!["actions", "body"]
    }

    #[zbus(out_args("name", "vendor", "version", "spec_version"))]
    fn get_server_information(&self) -> (&'static str, &'static str, &'static str, &'static str) {
        ("glyphwm", "glyphwm", env!("CARGO_PKG_VERSION"), "1.2")
    }

    #[allow(clippy::too_many_arguments)]
    fn notify(
        &mut self,
        app_name: String,
        replaces_id: u32,
        _app_icon: String,
        summary: String,
        body: String,
        actions: Vec<String>,
        hints: HashMap<String, OwnedVariant>,
        expire_timeout: i32,
    ) -> u32 {
        let id = if replaces_id != 0 { replaces_id } else {
            self.last = self.last.checked_add(1).unwrap_or(1);
            self.last
        };
        let critical = hints.get("urgency").and_then(|v| u8::try_from(v).ok()) == Some(2);
        let _ = self.out.send(Event::Show(Message {
            id, critical, app: plain(&app_name), summary: plain(&summary), body: plain(&body), timeout: expire_timeout,
            actions: actions.as_chunks::<2>().0.iter().map(|[key, label]| (key.clone(), plain(label))).collect(),
        }));
        id
    }

    fn close_notification(&self, id: u32) {
        let _ = self.out.send(Event::Close(id));
    }
}

/// Starts the service. If another program already shows notifications, it stays the one that does.
pub fn start(handle: &LoopHandle<'static, Glyph>) {
    let (out, incoming) = channel::channel();
    let added = handle.insert_source(incoming, |event, _, state| {
        let channel::Event::Msg(event) = event else { return };
        match event {
            Event::Ready(bus) => state.bus = Some(bus),
            Event::Show(message) => state.add_note(message),
            Event::Close(id) => state.drop_note(id, Gone::ByApp),
        }
    });
    if let Err(err) = added {
        warn!("no notifications: {err}");
        return;
    }
    // connecting can take a while, or never finish
    std::thread::spawn(move || {
        let server = Server { out: out.clone(), last: 0 };
        let bus = zbus::block_on(
            zbus::connection::Builder::session()
                .allow_name_replacements(false)
                .replace_existing_names(false)
                .serve_at(PATH, server)
                .name(NAME)
                .build(),
        );
        match bus {
            Ok(bus) => { let _ = out.send(Event::Ready(bus)); }
            Err(err) => info!("notifications are shown by someone else, or there is no session bus: {err}"),
        }
    });
}

/// Text without the simple HTML some apps send although we don't offer it, and without control characters.
fn plain(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(c) = rest.chars().next() {
        let known = |tag: &str| {
            let name = tag.trim_start_matches('/').split([' ', '/']).next().unwrap_or_default().to_lowercase();
            ["b", "i", "u", "a", "img", "br", "p", "span"].contains(&name.as_str())
        };
        if c == '<' && let Some(end) = rest.find('>').filter(|end| known(&rest[1..*end])) {
            rest = &rest[end + 1..];
            continue;
        }
        let entity = [("&lt;", '<'), ("&gt;", '>'), ("&amp;", '&'), ("&quot;", '"'), ("&apos;", '\''), ("&#39;", '\'')];
        if let Some((code, ch)) = entity.iter().find(|(code, _)| rest.starts_with(code)) {
            out.push(*ch);
            rest = &rest[code.len()..];
            continue;
        }
        match c {
            '\n' => out.push('\n'),
            c if c.is_control() => out.push(' '),
            c => out.push(c),
        }
        rest = &rest[c.len_utf8()..];
    }
    out.trim().to_string()
}

/// Breaks text into lines, between words where it can.
fn wrap(text: &str, cols: i32) -> Vec<String> {
    let mut lines = Vec::new();
    for paragraph in text.lines().map(str::trim).filter(|l| !l.is_empty()) {
        let mut line = String::new();
        for word in paragraph.split_whitespace() {
            if !line.is_empty() && text_cols(&line) + 1 + text_cols(word) > cols {
                lines.push(std::mem::take(&mut line));
            }
            if !line.is_empty() {
                line.push(' ');
            }
            // Chinese has no spaces, links have none either
            for ch in word.chars() {
                if text_cols(&line) + char_cols(ch) > cols {
                    lines.push(std::mem::take(&mut line));
                }
                line.push(ch);
            }
        }
        lines.push(line);
    }
    lines
}

pub struct Note {
    message: Message,
    /// told apart from the message it replaced, whose timer may still be running
    stamp: u64,
    pub rect: Rect,
    /// columns of each button in the last line
    buttons: Vec<(i32, i32)>,
    pub panel: Panel,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum NotePart {
    Body,
    Close,
    Action(usize),
}

impl Note {
    pub fn id(&self) -> u32 {
        self.message.id
    }

    pub fn part_at(&self, x: i32, y: i32) -> Option<NotePart> {
        let r = self.rect;
        if !r.contains(x, y) {
            return None;
        }
        let (x, y) = (x - r.x, y - r.y);
        let button = self.buttons.iter().position(|(from, to)| (*from..*to).contains(&x)).filter(|_| y == r.h - 2);
        Some(match button {
            Some(i) => NotePart::Action(i),
            None if y == 0 && (r.w - 4..r.w - 1).contains(&x) => NotePart::Close,
            None => NotePart::Body,
        })
    }

    /// The buttons that are shown; "default" is a click on the card itself.
    fn actions(&self) -> impl Iterator<Item = &(String, String)> {
        self.message.actions.iter().filter(|(key, label)| key != "default" && !label.is_empty())
    }

    fn draw(&mut self, hot: Option<NotePart>, fonts: &mut Fonts) {
        let m = &self.message;
        let (plain, line) = (Style::new(TEXT, BAR), Style::new(if m.critical { WARM } else { ICE }, BAR));
        let inner = WIDTH - 4;
        let body = wrap(&m.body, inner);
        let cut = body.len() > LINES;
        let summary = wrap(&m.summary, inner);
        let labels: Vec<String> = self.actions().map(|(_, label)| format!("[ {} ]", fit(label, 16))).collect();
        let rows = summary.len().min(2) + body.len().min(LINES) + !labels.is_empty() as usize;
        (self.rect.w, self.rect.h) = (WIDTH, rows.max(1) as i32 + 2);
        let mut g = Grid::new(WIDTH, self.rect.h, plain);
        g.frame(0, 0, WIDTH, self.rect.h, m.critical, line);
        let app = if m.app.is_empty() { "message" } else { &m.app };
        g.text(2, 0, &format!("[ {} ]", fit(app, WIDTH - 14)), line);
        let lit = |on: bool, style| if on { Style::new(BG, ICE) } else { style };
        g.text(WIDTH - 4, 0, "[x]", lit(hot == Some(NotePart::Close), line));
        let mut y = 1;
        for text in summary.iter().take(2) {
            g.text(2, y, text, plain.bold());
            y += 1;
        }
        for (i, text) in body.iter().take(LINES).enumerate() {
            let last = cut && i == LINES - 1;
            g.text(2, y, &if last { fit(&format!("{text}…"), inner) } else { text.clone() }, plain);
            y += 1;
        }
        self.buttons.clear();
        let mut x = 2;
        for (i, label) in labels.iter().enumerate() {
            let end = x + text_cols(label);
            if end > WIDTH - 2 {
                break;
            }
            g.text(x, y, label, lit(hot == Some(NotePart::Action(i)), line));
            self.buttons.push((x, end));
            x = end + 1;
        }
        self.panel.update(g, fonts);
    }
}

/// Draws the cards and puts them under each other; what doesn't fit waits below the edge.
pub fn draw(notes: &mut [Note], cols: i32, hot: Option<(u32, NotePart)>, fonts: &mut Fonts) {
    let mut y = 2;
    for note in notes {
        let id = note.id();
        note.draw(hot.and_then(|(at, part)| (at == id).then_some(part)), fonts);
        (note.rect.x, note.rect.y) = ((cols - WIDTH - 1).max(0), y);
        y += note.rect.h;
    }
}

impl Glyph {
    fn add_note(&mut self, message: Message) {
        self.note_stamp += 1;
        let (id, stamp) = (message.id, self.note_stamp);
        let wait = match message.timeout {
            0 => None,
            _ if message.critical => None,
            ms if ms < 0 => Some(6000),
            ms => Some((ms as u64).max(1000)),
        };
        let note = Note { message, stamp, rect: Rect::new(0, 0, 0, 0), buttons: Vec::new(), panel: Panel::new() };
        match self.ui.notes.iter_mut().find(|n| n.id() == id) {
            Some(old) => *old = note,
            None => self.ui.notes.push(note),
        }
        // a program gone wild can't bury the screen
        while self.ui.notes.len() > 20 {
            let oldest = self.ui.notes[0].id();
            self.drop_note(oldest, Gone::Expired);
        }
        if let Some(ms) = wait {
            let _ = self.handle.insert_source(Timer::from_duration(Duration::from_millis(ms)), move |_, _, state| {
                if state.ui.notes.iter().any(|n| n.id() == id && n.stamp == stamp) {
                    state.drop_note(id, Gone::Expired);
                }
                TimeoutAction::Drop
            });
        }
        self.queue_redraw();
    }

    pub fn drop_note(&mut self, id: u32, why: Gone) {
        let Some(i) = self.ui.notes.iter().position(|n| n.id() == id) else { return };
        self.ui.notes.remove(i);
        self.tell("NotificationClosed", (id, why as u32));
        self.queue_redraw();
        self.pointer_moved();
    }

    pub fn click_note(&mut self, id: u32, part: NotePart) {
        let Some(note) = self.ui.notes.iter().find(|n| n.id() == id) else { return };
        let key = match part {
            NotePart::Close => None,
            NotePart::Body => note.message.actions.iter().find(|(key, _)| key == "default").map(|(key, _)| key.clone()),
            NotePart::Action(i) => note.actions().nth(i).map(|(key, _)| key.clone()),
        };
        if let Some(key) = key {
            // lets the app come to the front
            let token = self.proto.activation.create_external_token(None).0.to_string();
            self.tell("ActivationToken", (id, token));
            self.tell("ActionInvoked", (id, key));
        }
        self.drop_note(id, Gone::Dismissed);
    }

    fn tell<B: serde::Serialize + zbus::zvariant::DynamicType + Send + 'static>(&mut self, signal: &'static str, body: B) {
        let Some(bus) = &self.bus else { return };
        // in order, and never holding up the screen
        let (bus, before) = (bus.clone(), self.telling.take());
        self.telling = Some(std::thread::spawn(move || {
            before.map(|t| t.join());
            if let Err(err) = zbus::block_on(bus.emit_signal(None::<BusName<'_>>, PATH, NAME, signal, &body)) {
                warn!("could not answer a notification: {err}");
            }
        }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn markup_goes_text_stays() {
        assert_eq!(plain("<b>Hi</b> <a href=\"x\">you</a> &amp; me"), "Hi you & me");
        assert_eq!(plain("1 < 2 > 0 <3 a\tb"), "1 < 2 > 0 <3 a b");
        assert_eq!(plain("&amp;lt;<br/>"), "&lt;");
        assert_eq!(plain("<"), "<");
    }

    #[test]
    fn lines_fit() {
        assert_eq!(wrap("one two three", 7), ["one two", "three"]);
        assert_eq!(wrap("a\n\nb", 7), ["a", "b"]);
        assert_eq!(wrap("abcdefghij k", 4), ["abcd", "efgh", "ij k"]);
        assert_eq!(wrap("漢字漢字", 5), ["漢字", "漢字"]);
        assert!(wrap("  ", 5).is_empty());
    }
}
