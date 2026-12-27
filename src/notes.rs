//! Notifications: the org.freedesktop.Notifications service, and the cards it puts at the top right.

use std::{collections::HashMap, time::Duration};

use smithay::reexports::calloop::{
    LoopHandle, channel,
    timer::{TimeoutAction, Timer},
};
use tracing::{info, warn};
use zbus::{OwnedVariant, names::BusName};

use crate::{
    canvas::{Picture, Px, px},
    config::{Corner, Effect, Look},
    frame,
    motion::{Moves, Run},
    state::Rune,
    text::{CH, CW, Fonts, char_cols, fit, text_cols},
    theme::ink,
};

const PATH: &str = "/org/freedesktop/Notifications";
const NAME: &str = "org.freedesktop.Notifications";
const WIDTH: i32 = 400;
const PAD: i32 = 16;
const LINES: usize = 5;
const BUTTON: i32 = 28;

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
        ("RuneWM", "RuneWM", env!("CARGO_PKG_VERSION"), "1.2")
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
pub fn start(handle: &LoopHandle<'static, Rune>, bus: Option<String>) {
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
        let builder = match &bus {
            Some(address) => zbus::connection::Builder::address(address.as_str()),
            None => zbus::connection::Builder::session(),
        };
        let bus = zbus::block_on(
            builder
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
pub fn wrap(text: &str, cols: i32) -> Vec<String> {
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

/// The card that asks about a new screen setting.
const TRIAL: u32 = u32::MAX - 1;

/// One that went away without being clicked.
pub struct Past {
    pub app: String,
    pub summary: String,
    pub body: String,
    /// the time of day
    pub when: String,
    pub stamp: u64,
}

pub struct Note {
    message: Message,
    /// told apart from the message it replaced, whose timer may still be running
    stamp: u64,
    /// where it is on screen, in pixels
    pub rect: Px,
    /// what its frame takes on each side, and above and below
    rim: (i32, i32),
    /// where each button is, inside of that
    buttons: Vec<Px>,
    pub picture: Picture,
    pub came: Run,
    pub moves: Moves,
}

/// A card on its way out.
pub struct Leaving {
    pub picture: Picture,
    pub rect: Px,
    pub run: Run,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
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
        if !self.rect.contains((x, y)) {
            return None;
        }
        let at = (x - self.rect.loc.x - self.rim.0, y - self.rect.loc.y - self.rim.1);
        Some(match self.buttons.iter().position(|r| r.contains(at)) {
            Some(i) => NotePart::Action(i),
            None if close_button().contains(at) => NotePart::Close,
            None => NotePart::Body,
        })
    }

    /// What the card says, in one line.
    pub fn says(&self) -> String {
        let m = &self.message;
        let buttons = self.actions().take(self.buttons.len()).map(|(_, label)| format!("[{label}]"));
        [m.app.clone(), m.summary.clone(), m.body.replace('\n', " ")].into_iter().chain(buttons).collect::<Vec<_>>().join("|")
    }

    /// The middle of each button on screen.
    pub fn button_spots(&self) -> impl Iterator<Item = (i32, i32)> {
        let from = (self.rect.loc.x + self.rim.0, self.rect.loc.y + self.rim.1);
        self.buttons.iter().map(move |r| (from.0 + r.loc.x + r.size.w / 2, from.1 + r.loc.y + r.size.h / 2))
    }

    /// The buttons that are shown; "default" is a click on the card itself.
    fn actions(&self) -> impl Iterator<Item = &(String, String)> {
        self.message.actions.iter().filter(|(key, label)| key != "default" && !label.is_empty())
    }

    fn draw(&mut self, hot: Option<NotePart>, look: &Look, fonts: &mut Fonts) {
        let (m, t) = (&self.message, &look.theme);
        let cols = (WIDTH - 2 * PAD) / CW;
        let mut body = wrap(&m.body, cols);
        if body.len() > LINES {
            body.truncate(LINES);
            body[LINES - 1] = fit(&format!("{}…", body[LINES - 1]), cols);
        }
        let mut summary = wrap(&m.summary, cols);
        summary.truncate(2);
        let labels: Vec<String> = self.actions().map(|(_, label)| fit(label, 16)).collect();
        // the app's name, the text, the buttons
        let text = 12 + CH + 4;
        let mut h = text + (summary.len() + body.len()) as i32 * CH + 14;
        self.buttons.clear();
        let mut x = PAD;
        for label in &labels {
            let wide = text_cols(label) * CW + 24;
            if x + wide > WIDTH - PAD {
                break;
            }
            self.buttons.push(px(x, h - 4, wide, BUTTON));
            x += wide + 8;
        }
        if !self.buttons.is_empty() {
            h += BUTTON + 10;
        }
        // whole letters, for the frames that are made of them
        let h = (h + CH - 1) / CH * CH;
        self.rim = frame::rim(look);
        self.rect.size = (WIDTH + 2 * self.rim.0, h + 2 * self.rim.1).into();
        let (buttons, critical) = (&self.buttons, m.critical);
        let app = if m.app.is_empty() { "message" } else { &m.app };
        self.picture.show((look.stamp, self.stamp, hot), || {
            let mut c = frame::sheet(look, WIDTH, h);
            c.text(fonts, PAD, 12, &fit(app, cols - 4), if critical { t.alert } else { t.accent }, false);
            let r = close_button();
            let lit = hot == Some(NotePart::Close);
            if lit {
                c.round(r, 6, t.alert);
            }
            let (x, y) = ((r.loc.x + r.size.w / 2) as f32, (r.loc.y + r.size.h / 2) as f32);
            let colour = if lit { ink(t.alert) } else { t.dim };
            c.stroke((x - 4.0, y - 4.0), (x + 4.0, y + 4.0), 1.6, colour);
            c.stroke((x - 4.0, y + 4.0), (x + 4.0, y - 4.0), 1.6, colour);
            for (i, line) in summary.iter().chain(&body).enumerate() {
                c.text(fonts, PAD, text + i as i32 * CH, line, t.text, i < summary.len());
            }
            for (i, (r, label)) in buttons.iter().zip(&labels).enumerate() {
                let lit = hot == Some(NotePart::Action(i));
                c.round(*r, 7, if lit { t.accent } else { t.raised });
                c.text(fonts, r.loc.x + 12, r.loc.y + (BUTTON - CH) / 2, label, if lit { ink(t.accent) } else { t.text }, lit);
            }
            frame::framed(c, "", critical.then_some(t.alert), look, fonts)
        });
    }
}

fn close_button() -> Px {
    px(WIDTH - 36, 10, 26, 24)
}

/// The room for cards that don't cover an open menu of the bar: they move over.
pub fn clear_of(room: Px, menu: Option<Px>, corner: Corner) -> Px {
    let Some(m) = menu else { return room };
    let left = matches!(corner, Corner::TopLeft | Corner::BottomLeft);
    let (from, to, need) = (room.loc.x, room.loc.x + room.size.w, WIDTH + 2 * PAD);
    match left {
        true if m.loc.x < from + need && to - (m.loc.x + m.size.w) >= need => px(m.loc.x + m.size.w, room.loc.y, to - m.loc.x - m.size.w, room.size.h),
        false if m.loc.x + m.size.w > to - need && m.loc.x - from >= need => px(from, room.loc.y, m.loc.x - from, room.size.h),
        _ => room,
    }
}

/// Draws the cards and puts them in a row from a corner of `room`; what doesn't fit waits beyond the edge
/// as a whole, as half a card can't be read.
pub fn draw(notes: &mut [Note], room: Px, corner: Corner, hot: Option<(u32, NotePart)>, look: &Look, fonts: &mut Fonts, now: Duration) {
    let apart = look.gaps.max(8);
    let low = matches!(corner, Corner::BottomLeft | Corner::BottomRight);
    let left = matches!(corner, Corner::TopLeft | Corner::BottomLeft);
    let mut used = apart;
    for note in notes {
        let id = note.id();
        note.draw(hot.and_then(|(at, part)| (at == id).then_some(part)), look, fonts);
        if used > apart && used < room.size.h && used + note.rect.size.h > room.size.h {
            // behind the bar, too, if that is there
            used = room.size.h + 200;
        }
        let x = room.loc.x + if left { apart } else { (room.size.w - note.rect.size.w - apart).max(0) };
        let y = room.loc.y + if low { room.size.h - used - note.rect.size.h } else { used };
        note.rect.loc = (x, y).into();
        note.moves.go(note.rect, now, 200, look);
        used += note.rect.size.h + apart;
    }
}

impl Rune {
    fn add_note(&mut self, message: Message) {
        // our own are answers to something the user just did
        if self.config.quiet && !message.critical && ![u32::MAX, TRIAL].contains(&message.id) {
            self.note_stamp += 1;
            self.keep_note(&message, self.note_stamp);
            self.tell("NotificationClosed", (message.id, Gone::Expired as u32));
            return;
        }
        self.note_stamp += 1;
        let (id, stamp) = (message.id, self.note_stamp);
        let wait = match message.timeout {
            0 => None,
            _ if message.critical => None,
            ms if ms < 0 => Some(self.config.notes_time as u64 * 1000),
            ms => Some((ms as u64).max(1000)),
        };
        let note = Note {
            message, stamp, rect: Px::default(), rim: (0, 0), buttons: Vec::new(), picture: Picture::default(),
            came: Run::new(self.time(), self.config.look.menu_time as u32 * 5 / 4, &self.config.look), moves: Moves::default(),
        };
        match self.ui.notes.iter_mut().find(|n| n.id() == id) {
            // stays where it was
            Some(old) => *old = Note { came: old.came, moves: std::mem::take(&mut old.moves), rect: old.rect, ..note },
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

    /// For the list in the bar.
    fn keep_note(&mut self, m: &Message, stamp: u64) {
        self.past.push_back(Past { app: m.app.clone(), summary: m.summary.clone(), body: m.body.clone(), when: Self::time_of_day(), stamp });
        if self.past.len() > 50 {
            self.past.pop_front();
        }
        if self.ui.menu.as_ref().is_none_or(|menu| menu.kind != crate::menu::Kind::Drop(crate::ui::BarPart::Notifications)) {
            self.ui.signs.missed += 1;
        }
        self.queue_redraw();
    }

    /// A card of our own.
    pub fn say(&mut self, summary: &str, body: &str) {
        // far away from the numbers the service gives out, and always the same: the newest one counts
        self.add_note(Message { id: u32::MAX, app: "RuneWM".into(), summary: summary.into(), body: body.into(), timeout: 12_000, ..Default::default() });
    }

    /// Something that can't wait; it stays until it is clicked.
    pub fn warn(&mut self, summary: &str, body: &str) {
        self.add_note(Message { id: u32::MAX - 2, app: "RuneWM".into(), summary: summary.into(), body: body.into(), critical: true, timeout: -1, ..Default::default() });
    }

    /// Asks whether the new look of the screen is any good. No answer is a no.
    pub fn ask_to_keep(&mut self) {
        let button = |key: &str, label: &str| (key.to_string(), label.to_string());
        self.add_note(Message {
            id: TRIAL, app: "RuneWM".into(), summary: "Keep the screen like this?".into(), timeout: 12_000,
            actions: vec![button("keep", "Keep"), button("back", "Go back")], ..Default::default()
        });
    }

    pub fn drop_note(&mut self, id: u32, why: Gone) {
        let Some(i) = self.ui.notes.iter().position(|n| n.id() == id) else { return };
        if id == TRIAL {
            self.end_trial(false);
        }
        let (note, now) = (self.ui.notes.remove(i), self.time());
        // our own are old news by then
        if matches!(why, Gone::Expired) && id < TRIAL - 1 {
            self.keep_note(&note.message, note.stamp);
        }
        if self.config.look.cards().1 != Effect::Off && note.rect.size.w > 0 {
            let run = Run::new(now, self.config.look.menu_time as u32, &self.config.look).after(note.came.at(now));
            self.ui.notes_gone.push(Leaving { rect: note.moves.shown(now), picture: note.picture, run });
        }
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
        if id == TRIAL {
            self.end_trial(key.as_deref() == Some("keep"));
        } else if let Some(key) = key {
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
