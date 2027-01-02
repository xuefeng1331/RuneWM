//! Notifications: the org.freedesktop.Notifications service, and the cards it puts in a corner.

use std::{collections::HashMap, sync::{Arc, atomic::{AtomicI32, Ordering::Relaxed}}, time::Duration};

use smithay::reexports::calloop::{
    LoopHandle, channel,
    timer::{TimeoutAction, Timer},
};
use tracing::{info, warn};
use zbus::{OwnedVariant, names::BusName};

use crate::{
    canvas::{Canvas, Picture, Px, px, zoom},
    config::{Cards, Config, Corner, Countdown, Effect, Look, NoteClick, NotePicture, NoteStyle},
    frame,
    motion::{Moves, Run},
    state::Rune,
    text::{CH, CW, Fonts, char_cols, fit, text_cols},
    theme::{ink, light},
};

const PATH: &str = "/org/freedesktop/Notifications";
const NAME: &str = "org.freedesktop.Notifications";
const PAD: i32 = 16;
const BUTTON: i32 = 28;
/// how wide and high the picture of a message is: six letters, or three lines
const PICTURE: i32 = 60;
/// what waiting while somebody reads can take, if they have gone away in the middle of it
const LONGEST_WAIT: Duration = Duration::from_secs(60);

/// How many pixels a picture needs; 0 if nobody wants any.
static SIZE: AtomicI32 = AtomicI32::new(0);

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
    /// the program makes a sound itself, or wants none
    silent: bool,
    /// milliseconds; below zero means we decide, zero means until it is clicked
    timeout: i32,
    /// as a canvas has it, `SIZE` wide and high at that time
    picture: Option<Arc<Vec<u8>>>,
    /// how many of this program it stands for
    many: u32,
}

type Raw = (i32, i32, i32, bool, i32, i32, Vec<u8>);

/// Red, green, blue and maybe alpha in rows, to the order a tray icon has. Whatever doesn't add up is nothing.
fn argb((w, h, row, alpha, bits, channels, data): &Raw) -> Option<Vec<u8>> {
    let (w, h, row, channels) = (*w as usize, *h as usize, *row as usize, *channels as usize);
    let fits = (1..=2048).contains(&w) && (1..=2048).contains(&h) && *bits == 8 && channels == 3 + *alpha as usize && row >= w * channels
        && row <= 1 << 16 && data.len() >= row * (h - 1) + w * channels;
    fits.then(|| (0..h).flat_map(|y| data[y * row..][..w * channels].chunks_exact(channels)).flat_map(|p| [if *alpha { p[3] } else { 255 }, p[0], p[1], p[2]]).collect())
}

/// The picture that comes with a message, the best one of those there are.
fn picture_of(hints: &HashMap<String, OwnedVariant>, icon: &str, size: i32) -> Option<Vec<u8>> {
    let hint = |names: &[&str]| names.iter().find_map(|n| hints.get(*n)).and_then(|v| v.try_clone().ok());
    if let Some(raw) = hint(&["image-data", "image_data", "icon_data"]).and_then(|v| Raw::try_from(v).ok()) {
        return argb(&raw).map(|data| crate::tray::shrink(&data, raw.0, raw.1, size));
    }
    let named = hint(&["image-path", "image_path"]).and_then(|v| String::try_from(v).ok());
    [named.as_deref(), Some(icon)].into_iter().flatten().filter(|n| !n.is_empty()).find_map(|name| {
        let file = if name.starts_with("file://") { crate::files::listed(name).into_iter().next()? } else { crate::tray::find(name, None)? };
        crate::tray::load(&file, size)
    })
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
        vec!["actions", "body", "icon-static", "persistence"]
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
        app_icon: String,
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
        let silent = hints.get("suppress-sound").and_then(|v| bool::try_from(v).ok()) == Some(true);
        let critical = hints.get("urgency").and_then(|v| u8::try_from(v).ok()) == Some(2);
        let size = SIZE.load(Relaxed);
        let picture = if size > 0 { picture_of(&hints, &app_icon, size).map(Arc::new) } else { None };
        let _ = self.out.send(Event::Show(Message {
            picture, many: 1, id, critical, silent, app: plain(&app_name), summary: plain(&summary), body: plain(&body), timeout: expire_timeout,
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
const WARNING: u32 = u32::MAX - 2;
/// From here on they are RuneWM's own, which quiet hours don't stop.
const OURS: u32 = u32::MAX - 3;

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
    /// when it goes, and how long it was there for in all
    due: Option<(Duration, Duration)>,
    /// somebody has been reading since then
    held: Option<Duration>,
    /// where it is on screen, in pixels
    pub rect: Px,
    /// what its frame takes on each side, and above and below
    rim: (i32, i32),
    /// where each button is, inside of that
    buttons: Vec<Px>,
    close: Px,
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
            None if self.close.contains(at) => NotePart::Close,
            None => NotePart::Body,
        })
    }

    /// What the card says, in one line.
    pub fn says(&self) -> String {
        let m = &self.message;
        let buttons = self.actions().take(self.buttons.len()).map(|(_, label)| format!("[{label}]"));
        [if m.many > 1 { format!("{} {}", m.app, m.many) } else { m.app.clone() }, m.summary.clone(), m.body.replace('\n', " ")].into_iter().chain(buttons).collect::<Vec<_>>().join("|")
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

    /// How much of its time is left, from 1 to 0, while there is an end to it.
    fn left(&self, now: Duration) -> Option<f32> {
        let (due, all) = self.due?;
        let now = self.held.unwrap_or(now);
        Some((due.saturating_sub(now).as_secs_f32() / all.as_secs_f32().max(0.001)).clamp(0.0, 1.0))
    }

    fn draw(&mut self, hot: Option<NotePart>, config: &Config, fonts: &mut Fonts, now: Duration) {
        let (look, set) = (&config.look, &config.cards);
        let (m, t) = (&self.message, &look.theme);
        let w = set.width / CW * CW;
        let line = set.style == NoteStyle::Line;
        let wide = zoomed_picture();
        let picture = m.picture.as_ref().filter(|p| set.picture != NotePicture::Off && p.len() == (wide * wide * 4) as usize);
        // in one line there is only room for a small one
        let big = if line { CH } else { PICTURE };
        let left = PAD + if picture.is_some() { big + CW } else { 0 };
        let cols = ((w - left - PAD) / CW).max(8);
        let app = if m.app.is_empty() { "message" } else { &m.app };
        let app = if m.many > 1 { format!("{app}  {}", m.many) } else { app.to_string() };
        let named = set.style == NoteStyle::Card;
        let lines = set.lines as usize;
        // the button to close it stands beside the first line
        let mut body = wrap(&m.body, cols - if named || !m.summary.trim().is_empty() { 0 } else { 3 });
        if body.len() > lines {
            body.truncate(lines);
            body[lines - 1] = fit(&format!("{}…", body[lines - 1]), cols);
        }
        let mut summary = wrap(&m.summary, cols - if named { 0 } else { 3 });
        summary.truncate(2);
        if line {
            (body, summary) = (Vec::new(), vec![String::new()]);
        }
        let labels: Vec<String> = self.message.actions.iter().filter(|(key, label)| key != "default" && !label.is_empty()).map(|(_, label)| fit(label, 16)).collect();
        // the app's name, the text, the buttons
        let text = if named { 12 + CH + 4 } else if line { 0 } else { 10 };
        let rows = (summary.len() + body.len()) as i32 * CH;
        let mut h = if line { CH } else { (text + rows + 14).max(if picture.is_some() { big + 20 } else { 0 }) };
        self.buttons.clear();
        if !line {
            let mut x = PAD;
            for label in &labels {
                let wide = text_cols(label) * CW + 24;
                if x + wide > w - PAD {
                    break;
                }
                self.buttons.push(px(x, h - 4, wide, BUTTON));
                x += wide + 8;
            }
            if !self.buttons.is_empty() {
                h += BUTTON + 10;
            }
        }
        let foot = h;
        if set.countdown == Countdown::Letters && self.due.is_some() && !line {
            h += CH;
        }
        // whole letters, for the frames that are made of them, and all of it in the middle of what that leaves
        let whole = if line { 2 * CH } else { (h + CH - 1) / CH * CH };
        let down = if line { 0 } else { (whole - h) / 2 };
        let (h, text, foot) = (whole, text + down, foot + down);
        self.buttons.iter_mut().for_each(|r| r.loc.y += down);
        self.close = if line { px(w - 34, (h - 24) / 2, 26, 24) } else { px(w - 36, 10 + down, 26, 24) };
        self.rim = frame::rim(look);
        self.rect.size = (w + 2 * self.rim.0, h + 2 * self.rim.1).into();
        // it goes down one letter after the other, so it is painted again only that often
        let steps = (w - 2 * PAD) / CW;
        let left_over = self.left(now).filter(|_| set.countdown != Countdown::Off).map(|t| (t * steps as f32).ceil() as i32);
        let (buttons, critical, close) = (&self.buttons, m.critical, self.close);
        let own = |n: usize| set.colors.colours.get(n).map(|_| set.colors.nth(n));
        let alert = own(1).unwrap_or(t.alert);
        let name = if critical { alert } else { own(0).unwrap_or(t.accent) };
        self.picture.show((look.stamp, self.stamp, hot, left_over, (w, h), set.style as u8, set.picture as u8, name), || {
            let mut c = frame::sheet(look, w, h);
            if let Some(data) = picture {
                let at = if line { (PAD, (h - big) / 2) } else { (PAD, down + if named { 14 } else { 10 }) };
                show(&mut c, fonts, (data, zoomed_picture()), at, big, (set.picture == NotePicture::Letters && !line).then_some(2), look);
            }
            if line {
                let room = (w - left - 40) / CW;
                let y = (h - CH) / 2;
                let app = fit(&app, room / 3);
                let x = c.text(fonts, left, y, &app, name, false) + CW;
                let room = room - text_cols(&app) - 1;
                let head = fit(m.summary.lines().next().unwrap_or(""), room);
                let x = c.text(fonts, x, y, &head, t.text, true) + CW;
                let room = room - text_cols(&head) - 1;
                if room > 3 {
                    c.text(fonts, x, y, &fit(&m.body.split_whitespace().collect::<Vec<_>>().join(" "), room), t.dim, false);
                }
            } else if named {
                c.text(fonts, left, 12 + down, &fit(&app, cols - 4), name, false);
            }
            let lit = hot == Some(NotePart::Close);
            if lit {
                c.round(close, 6, t.alert);
            }
            let (x, y) = ((close.loc.x + close.size.w / 2) as f32, (close.loc.y + close.size.h / 2) as f32);
            let colour = if lit { ink(t.alert) } else { t.dim };
            c.stroke((x - 4.0, y - 4.0), (x + 4.0, y + 4.0), 1.6, colour);
            c.stroke((x - 4.0, y + 4.0), (x + 4.0, y - 4.0), 1.6, colour);
            for (i, words) in summary.iter().chain(&body).enumerate() {
                c.text(fonts, left, text + i as i32 * CH, words, if critical && !named && i == 0 { alert } else { t.text }, i < summary.len());
            }
            for (i, (r, label)) in buttons.iter().zip(&labels).enumerate() {
                let lit = hot == Some(NotePart::Action(i));
                c.round(*r, 7, if lit { t.accent } else { t.raised });
                c.text(fonts, r.loc.x + 12, r.loc.y + (BUTTON - CH) / 2, label, if lit { ink(t.accent) } else { t.text }, lit);
            }
            match (left_over, set.countdown) {
                (Some(n), Countdown::Letters) if !line => {
                    let on = c.text(fonts, PAD, foot - 4, &"#".repeat(n.max(0) as usize), name, false);
                    c.text(fonts, on, foot - 4, &"-".repeat((steps - n).max(0) as usize), t.line, false);
                }
                (Some(n), _) => {
                    let (y, long) = (h - if line { 6 } else { 9 }, w - 2 * PAD);
                    c.rect(px(PAD, y, long, 2), t.line);
                    c.rect(px(PAD, y, long * n / steps.max(1), 2), name);
                }
                _ => {}
            }
            frame::framed(c, "", critical.then_some(alert), look, fonts)
        });
    }
}

/// The side of a picture in real pixels.
fn zoomed_picture() -> i32 {
    // as many as a canvas of that size has
    (PICTURE as f32 * zoom()).ceil() as i32
}

/// Puts a picture of `wide` times `wide` pixels somewhere, as it is or made of letters. `small`: how many of those are as high as a usual one.
pub fn show(c: &mut Canvas, fonts: &mut Fonts, (data, wide): (&[u8], i32), (x, y): (i32, i32), size: i32, letters: Option<i32>, look: &Look) {
    let Some(small) = letters else {
        // smaller, for a line
        let real = (size as f32 * c.zoom).ceil() as i32;
        let mut picture = Canvas::zoomed(size, size, c.zoom);
        if real == wide {
            picture.fill(data.to_vec());
        } else {
            // the order that it wants
            let turned: Vec<u8> = data.as_chunks::<4>().0.iter().flat_map(|[b, g, r, a]| [*a, *r, *g, *b]).collect();
            picture.fill(crate::tray::shrink(&turned, wide, wide, real));
        }
        return c.paste(&picture, x, y);
    };
    // small letters, or nobody can tell what it is
    let mut picture = Canvas::zoomed(small * size, small * size, c.zoom / small as f32);
    let (cols, rows) = (small * size / CW, small * size / CH);
    for (row, col) in (0..rows).flat_map(|r| (0..cols).map(move |c| (r, c))) {
        let part = |n: i32, all: i32| (n * wide / all)..((n + 1) * wide / all);
        let (mut sum, mut n) = ([0u32; 4], 0u32);
        for at in part(row, rows).flat_map(|py| part(col, cols).map(move |px| ((py * wide + px) * 4) as usize)) {
            sum.iter_mut().zip(&data[at..at + 4]).for_each(|(s, d)| *s += *d as u32);
            n += 1;
        }
        let [b, g, r, a] = sum.map(|s| s / n.max(1));
        if a < 40 {
            continue;
        }
        let own = [r, g, b].map(|p| (p * 255 / a).min(255));
        let much = (light(own[0] << 16 | own[1] << 8 | own[2]) - light(look.theme.surface)).abs() * a as f32 / 255.0;
        let letter = ["-", "=", "+", "*", "#", "%", "@"][((much * 2.0).min(1.0) * 6.0) as usize];
        // letters are mostly holes, so what is there has to shine
        let most = own.into_iter().max().unwrap_or(0).max(1);
        let [r, g, b] = own.map(|p| p * (most + 255 * 2) / (3 * most));
        let hue = r << 16 | g << 8 | b;
        picture.text(fonts, col * CW, row * CH, letter, hue, true);
    }
    c.paste(&picture, x, y);
}

/// From the edge of the screen, and from one card to the next.
fn gaps(config: &Config) -> (i32, i32) {
    let usual = |own: i32| if own > 0 { own } else { config.look.gaps.max(8) };
    (usual(config.cards.margin), usual(config.cards.gap))
}

/// The room for cards that don't cover an open menu of the bar: they move over.
pub fn clear_of(room: Px, menu: Option<Px>, config: &Config) -> Px {
    let Some(m) = menu else { return room };
    let left = match config.notes {
        Corner::TopLeft | Corner::BottomLeft => true,
        Corner::TopRight | Corner::BottomRight => false,
        Corner::Top | Corner::Bottom => return room,
    };
    let (from, to, need) = (room.loc.x, room.loc.x + room.size.w, config.cards.width + 2 * gaps(config).0.max(PAD));
    match left {
        true if m.loc.x < from + need && to - (m.loc.x + m.size.w) >= need => px(m.loc.x + m.size.w, room.loc.y, to - m.loc.x - m.size.w, room.size.h),
        false if m.loc.x + m.size.w > to - need && m.loc.x - from >= need => px(from, room.loc.y, m.loc.x - from, room.size.h),
        _ => room,
    }
}

/// Draws the cards and puts them in a row from a corner of `room`; what doesn't fit waits beyond the edge
/// as a whole, as half a card can't be read.
pub fn draw(notes: &mut [Note], room: Px, config: &Config, hot: Option<(u32, NotePart)>, fonts: &mut Fonts, now: Duration) {
    let (edge, apart) = gaps(config);
    let corner = config.notes;
    let low = matches!(corner, Corner::BottomLeft | Corner::Bottom | Corner::BottomRight);
    let mut used = edge;
    let count = notes.len();
    for i in 0..count {
        let note = &mut notes[if config.cards.newest_first { count - 1 - i } else { i }];
        let id = note.id();
        note.draw(hot.and_then(|(at, part)| (at == id).then_some(part)), config, fonts, now);
        if used > edge && used < room.size.h && used + note.rect.size.h > room.size.h {
            // behind the bar, too, if that is there
            used = room.size.h + 200;
        }
        let free = room.size.w - note.rect.size.w;
        let x = room.loc.x + match corner {
            Corner::TopLeft | Corner::BottomLeft => edge,
            Corner::Top | Corner::Bottom => (free / 2).max(0),
            _ => (free - edge).max(0),
        };
        let y = room.loc.y + if low { room.size.h - used - note.rect.size.h } else { used };
        note.rect.loc = (x, y).into();
        note.moves.go(note.rect, now, 200, &config.look);
        used += note.rect.size.h + apart;
    }
}

impl Cards {
    /// Whether this program is one of those that stay silent.
    fn silent(&self, app: &str) -> bool {
        let app = app.to_lowercase();
        self.quiet_apps.split(',').map(|n| n.trim().to_lowercase()).any(|n| !n.is_empty() && app.contains(&n))
    }
}

impl Rune {
    /// Nobody wants to be disturbed right now.
    pub fn quiet_now(&self) -> bool {
        let set = &self.config.cards;
        self.config.quiet || set.quiet_hours.now(crate::stats::minute_of_day()) || set.quiet_full && self.wm.visible().iter().any(|w| w.fullscreen)
    }

    fn add_note(&mut self, mut message: Message) {
        // our own are answers to something the user just did
        let ours = message.id >= OURS;
        if !ours {
            self.announce("notification", Some(crate::news::One { app: message.app.clone(), title: message.summary.clone(), ..Default::default() }));
        }
        if !ours && (self.config.cards.silent(&message.app) || self.quiet_now() && !message.critical) {
            self.note_stamp += 1;
            self.keep_note(&message, self.note_stamp);
            self.tell("NotificationClosed", (message.id, Gone::Expired as u32));
            return;
        }
        if !message.silent {
            if message.critical { self.chime(|c| &c.warning) } else { self.chime(|c| &c.note) }
        }
        self.note_stamp += 1;
        let (id, stamp, now) = (message.id, self.note_stamp, self.time());
        let set = self.config.cards.clone();
        let usual = self.config.notes_time as u64 * 1000;
        let wait = match message.timeout {
            // the question about the screen has an answer when its time is over
            ms if id == TRIAL => Some(ms as u64),
            _ if message.critical => Some(set.warn_time as u64 * 1000).filter(|ms| *ms > 0),
            _ if !set.own_time && !ours => Some(usual),
            0 => None,
            ms if ms < 0 => Some(usual),
            ms => Some((ms as u64).max(1000)),
        };
        // the last one of the same program makes room
        let same = |n: &&Note| n.message.app == message.app && n.id() != id && n.id() < OURS;
        // but a warning only for another warning
        let same = |n: &&Note| same(n) && (message.critical || !n.message.critical);
        if set.group && !ours && !message.app.is_empty() && let Some(old) = self.ui.notes.iter().find(same) {
            message.many = old.message.many + 1;
            let old = old.id();
            let at = self.ui.notes.iter().position(|n| n.id() == old).unwrap();
            let gone = self.ui.notes.remove(at);
            self.keep_note(&gone.message, gone.stamp);
            self.tell("NotificationClosed", (old, Gone::Expired as u32));
            // it stands where that one stood
            self.ui.notes.insert(at, Note { message: Message { id, ..Default::default() }, ..gone });
        }
        let due = wait.map(|ms| (now + Duration::from_millis(ms), Duration::from_millis(ms)));
        let note = Note {
            message, stamp, due, held: None, close: Px::default(), rect: Px::default(), rim: (0, 0), buttons: Vec::new(), picture: Picture::default(),
            came: Run::new(self.time(), self.config.look.menu_time as u32 * 5 / 4, &self.config.look), moves: Moves::default(),
        };
        match self.ui.notes.iter_mut().find(|n| n.id() == id) {
            // stays where it was
            Some(old) => *old = Note { held: old.held.map(|_| now), came: old.came, moves: std::mem::take(&mut old.moves), rect: old.rect, ..note },
            None => self.ui.notes.push(note),
        }
        // a program gone wild can't bury the screen
        while self.ui.notes.len() > self.config.cards.most.max(1) as usize {
            // what asks something, and warnings, stay longer than the rest
            let can_go = |n: &&Note| !n.message.critical && n.id() < OURS && n.id() != id;
            // nobody but the user answers the question about the screen
            let must_go = |n: &&Note| n.id() != TRIAL && n.id() != id;
            let Some(oldest) = self.ui.notes.iter().find(can_go).or_else(|| self.ui.notes.iter().find(must_go)).map(Note::id) else { break };
            self.drop_note(oldest, Gone::Expired);
        }
        if wait.is_some() {
            let first = self.note_beat(id, stamp).unwrap_or_default();
            let _ = self.handle.insert_source(Timer::from_duration(first), move |_, _, state| {
                match state.note_beat(id, stamp) {
                    Some(next) => TimeoutAction::ToDuration(next),
                    None => TimeoutAction::Drop,
                }
            });
        }
        self.queue_redraw();
    }

    /// Takes a card away when its time is over. Or else tells when to look again.
    fn note_beat(&mut self, id: u32, stamp: u64) -> Option<Duration> {
        let (now, shown) = (self.time(), self.config.cards.countdown != Countdown::Off);
        let note = self.ui.notes.iter_mut().find(|n| n.id() == id && n.stamp == stamp)?;
        let (due, all) = note.due?;
        if let Some(since) = note.held {
            if now.saturating_sub(since) < LONGEST_WAIT {
                return Some(Duration::from_millis(200));
            }
            note.held = None;
        }
        if now >= due {
            self.drop_note(id, Gone::Expired);
            return None;
        }
        // about one letter of the time that is left
        let step = all / 40;
        if shown {
            self.queue_redraw();
        }
        Some((due - now).min(if shown { step.max(Duration::from_millis(30)) } else { Duration::MAX }).max(Duration::from_millis(1)))
    }

    /// While the pointer is on a card, all of them stay.
    pub fn rest_on_notes(&mut self) {
        let on = self.config.cards.wait && matches!(self.hover, crate::input::Hit::Note(id, _) if id != TRIAL);
        let now = self.time();
        for note in self.ui.notes.iter_mut().filter(|n| n.id() != TRIAL) {
            match (on, note.held) {
                (true, None) => note.held = Some(now),
                (false, Some(since)) => {
                    note.held = None;
                    if let Some((due, _)) = &mut note.due {
                        // nobody is thrown out the moment they look away
                        *due = (*due + now.saturating_sub(since)).max(now + Duration::from_secs(1));
                    }
                }
                _ => {}
            }
        }
    }

    /// The size pictures of messages should have now.
    pub fn size_notes(&self) {
        SIZE.store(if self.config.cards.picture == NotePicture::Off { 0 } else { zoomed_picture() }, Relaxed);
    }

    /// For shortcuts.
    pub fn do_notes(&mut self, what: &str) {
        let newest = self.ui.notes.iter().rev().find(|n| n.id() != TRIAL).map(|n| n.id());
        match (what, newest) {
            ("list", _) => self.open_menu(crate::menu::Kind::Drop(crate::ui::BarPart::Notifications)),
            ("clear", _) => {
                let all: Vec<u32> = self.ui.notes.iter().map(|n| n.id()).filter(|id| *id != TRIAL).collect();
                let before = self.ui.notes_gone.len();
                all.into_iter().for_each(|id| self.drop_note(id, Gone::Dismissed));
                // one after the other
                for (card, n) in self.ui.notes_gone.iter_mut().skip(before).zip(0..) {
                    card.run = card.run.later(n * 70);
                }
            }
            ("dismiss", Some(id)) => self.drop_note(id, Gone::Dismissed),
            ("click", Some(id)) => self.click_note(id, NotePart::Body),
            _ => {}
        }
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
        self.add_note(Message { id: WARNING, app: "RuneWM".into(), summary: summary.into(), body: body.into(), critical: true, timeout: -1, ..Default::default() });
    }

    /// It's all right again.
    pub fn unwarn(&mut self) {
        self.drop_note(WARNING, Gone::ByApp);
    }

    /// The timer is over; it stays until somebody has seen it.
    pub fn ring(&mut self, summary: &str, body: &str) {
        self.add_note(Message { id: OURS, app: "Timer".into(), summary: summary.into(), body: body.into(), timeout: 0, ..Default::default() });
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
        if matches!(why, Gone::Expired) && id < OURS {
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
            NotePart::Body if self.config.cards.click == NoteClick::Close => None,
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
    fn pictures_that_come_along() {
        // two pixels in a row that is longer than it needs to be, and no alpha
        let raw = |w, h, row, alpha, data: Vec<u8>| (w, h, row, alpha, 8, if alpha { 4 } else { 3 }, data);
        assert_eq!(argb(&raw(2, 1, 8, false, vec![1, 2, 3, 4, 5, 6, 0, 0])).unwrap(), [255, 1, 2, 3, 255, 4, 5, 6]);
        assert_eq!(argb(&raw(1, 2, 4, true, vec![1, 2, 3, 9, 4, 5, 6, 8])).unwrap(), [9, 1, 2, 3, 8, 4, 5, 6]);
        // the last row may end early, nothing else may
        assert!(argb(&raw(1, 2, 8, false, vec![0; 11])).is_some());
        for bad in [raw(1, 2, 8, false, vec![0; 10]), raw(-1, 2, 8, false, vec![0; 99]), raw(4, 1, 3, false, vec![0; 99]), raw(9999, 9999, 99999, true, vec![0; 99]), (1, 1, 4, true, 16, 4, vec![0; 99]), (1, 1, i32::MIN, true, 8, 4, vec![0; 99])] {
            assert!(argb(&bad).is_none(), "{:?}", bad.0);
        }
        // from the bus to the card
        let value = zbus::Variant::new(raw(2, 1, 6, false, vec![255, 0, 0, 0, 0, 255])).try_to_owned().unwrap();
        let hints = HashMap::from([("image-data".to_string(), value)]);
        assert_eq!(picture_of(&hints, "", 2).unwrap(), [0, 0, 255, 255, 255, 0, 0, 255, 0, 0, 255, 255, 255, 0, 0, 255]);
        assert!(picture_of(&HashMap::new(), "", 2).is_none() && picture_of(&HashMap::new(), "/etc/../etc/nothing", 2).is_none());
    }

    #[test]
    fn who_stays_silent() {
        let cards = Cards { quiet_apps: " discord, Steam ,,".into(), ..Default::default() };
        assert!(cards.silent("Discord") && cards.silent("steam_app_1") && !cards.silent("mail") && !cards.silent(""));
        assert!(!Cards::default().silent("anything"));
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
