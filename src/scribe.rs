//! Lets Fcitx write into our own fields, such as those of the settings. It hears every key first, as it does in any app,
//! and we draw the word it is at and what it suggests. It never hears what goes into a field for a password.

use std::{
    collections::{HashMap, VecDeque},
    future::poll_fn,
    num::NonZeroU32,
    pin::Pin,
    sync::{Arc, Mutex, mpsc},
    time::Duration,
};

use smithay::{
    input::keyboard::{Keycode, Keysym, ModifiersState},
    reexports::calloop::channel,
    utils::{Logical, Point, Size},
};
use tracing::info;
use zbus::{Connection, DynamicType, MessageStream, connection::Builder, export::futures_core::Stream, message::{Message, Type}};

use crate::{
    bus::call,
    canvas::{Canvas, Picture, Px, px},
    config::Look,
    menu::Key,
    state::Rune,
    text::{CH, CW, Fonts, fit, text_cols},
    ui::Ui,
};

const NAME: &str = "org.fcitx.Fcitx5";
const CONTEXT: &str = "org.fcitx.Fcitx.InputContext1";
/// the word it is at shows up in the field (and its parts look different), it hears that a key is held down, and we draw the rest
const ABLE: u64 = 1 << 1 | 1 << 4 | 1 << 38 | 1 << 39;
const HELD: u32 = 1 << 31;
/// A dictionary may have to be read first. After that long it isn't coming back, and the keys do what they say on them.
const PATIENCE: Duration = Duration::from_millis(1500);

/// A key the way X11 would tell it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stroke {
    sym: u32,
    code: u32,
    mods: u32,
    down: bool,
}

impl Stroke {
    pub fn new(code: Keycode, sym: Keysym, mods: ModifiersState, down: bool) -> Self {
        let on = [(mods.shift, 1), (mods.caps_lock, 2), (mods.ctrl, 4), (mods.alt, 8), (mods.num_lock, 16), (mods.logo, 64), (mods.iso_level3_shift, 128)];
        Self { sym: sym.raw(), code: code.raw(), mods: on.iter().filter(|(on, _)| *on).map(|(_, bit)| bit).sum(), down }
    }

    pub fn again(self) -> Self {
        Self { mods: self.mods | HELD, ..self }
    }
}

enum Ask {
    /// somebody writes in a field now; each time has a number, so what is late for the last one isn't taken for this one
    On(u64),
    Off,
    Stroke(Stroke),
    /// the word it is at is done
    Done,
    Pick(i32),
}

enum News {
    /// there is no Fcitx
    Nobody,
    /// whether it took the key that waits longest
    Took(bool),
    Put(String),
    /// the word it is at, and where its caret is
    Word(String, usize),
    Words(Words),
    Key(Key),
}

/// What it has to say besides: suggestions, each with the key for it, or just its name.
#[derive(Clone, Debug, Default, Hash, PartialEq)]
pub struct Words {
    above: String,
    all: Vec<(String, String)>,
    at: i32,
    down: bool,
    /// there are more before or after these
    more: (bool, bool),
}

impl Words {
    fn is_empty(&self) -> bool {
        self.above.is_empty() && self.all.is_empty()
    }
}

/// The list of suggestions on the screen.
#[derive(Default)]
pub struct Shelf {
    words: Words,
    pub picture: Picture,
    pub rect: Px,
    places: Vec<Px>,
}

#[derive(Default)]
pub struct Scribe {
    line: Option<mpsc::Sender<Ask>>,
    turn: u64,
    on: bool,
    deaf: bool,
    /// what it has been asked about, and since when
    waits: VecDeque<(Option<Key>, Duration)>,
}

/// What an answer on the bus is about.
enum About {
    Turn(u64),
    Key,
}

/// Who writes for us, and under which name.
#[derive(Clone, PartialEq)]
struct Pen {
    owner: String,
    path: String,
}

type Asked = Arc<Mutex<HashMap<NonZeroU32, About>>>;
type Parts = Vec<(String, i32)>;

async fn hire(bus: &Connection, old: Option<Pen>) -> zbus::Result<Pen> {
    // asking Fcitx itself would start it
    let owner: String = call(bus, "org.freedesktop.DBus", "/org/freedesktop/DBus", "org.freedesktop.DBus", "GetNameOwner", &(NAME,)).await?;
    if let Some(pen) = old.filter(|p| p.owner == owner) {
        return Ok(pen);
    }
    let about = vec![("program", "runewm")];
    let (path, _): (zbus::OwnedObjectPath, Vec<u8>) = call(bus, &owner, "/org/freedesktop/portal/inputmethod", "org.fcitx.Fcitx.InputMethod1", "CreateInputContext", &(about,)).await?;
    let pen = Pen { owner, path: path.to_string() };
    tell(bus, &pen, "SetCapability", &(ABLE,), None).await?;
    Ok(pen)
}

/// Doesn't wait for the answer: it comes in line with everything else it says.
async fn tell<B: serde::Serialize + DynamicType>(bus: &Connection, pen: &Pen, what: &str, body: &B, asked: Option<(&Asked, About)>) -> zbus::Result<()> {
    let letter = Message::method_call(pen.path.as_str(), what).destination(pen.owner.as_str()).interface(CONTEXT).build(body)?;
    if let Some((asked, about)) = asked {
        asked.lock().unwrap().insert(letter.primary_header().serial_num(), about);
    }
    bus.send(&letter).await
}

/// What a signal of Fcitx says.
fn heard(letter: &Message) -> Option<News> {
    let (header, body) = (letter.header(), letter.body());
    Some(match header.member()?.as_str() {
        "CommitString" => News::Put(body.deserialize::<String>().ok()?),
        "UpdateFormattedPreedit" => {
            let (parts, at): (Parts, i32) = body.deserialize().ok()?;
            let word: String = parts.into_iter().map(|p| p.0).collect();
            // it counts bytes
            let at = usize::try_from(at).ok().and_then(|at| word.get(..at)).map_or(word.chars().count(), |before| before.chars().count());
            News::Word(word, at)
        }
        "UpdateClientSideUI" => {
            type Side = (Parts, i32, Parts, Parts, Vec<(String, String)>, i32, i32, bool, bool);
            let (word, _, above, below, all, at, way, before, after): Side = body.deserialize().ok()?;
            let above: Vec<String> = [word, above, below].into_iter().map(|parts| parts.into_iter().map(|p| p.0).collect::<String>()).filter(|s| !s.trim().is_empty()).collect();
            News::Words(Words { above: above.join(" "), all, at, down: way == 1, more: (before, after) })
        }
        "ForwardKey" => {
            let (sym, mods, up): (u32, u32, bool) = body.deserialize().ok()?;
            let mods = ModifiersState { shift: mods & 1 != 0, ctrl: mods & 4 != 0, alt: mods & 8 != 0, logo: mods & 64 != 0, ..Default::default() };
            News::Key(Key::from(mods, Keysym::new(sym), None).filter(|_| !up)?)
        }
        _ => return None,
    })
}

/// Everything Fcitx says, in the order in which it said it: first the words that a key made, then that it took the key.
async fn listen(mut letters: MessageStream, pen: Arc<Mutex<Option<Pen>>>, asked: Asked, out: channel::Sender<(u64, News)>) {
    let mut turn = 0;
    while let Some(Ok(letter)) = poll_fn(|cx| Pin::new(&mut letters).poll_next(cx)).await {
        let header = letter.header();
        let news = match letter.message_type() {
            Type::MethodReturn | Type::Error => match header.reply_serial().and_then(|serial| asked.lock().unwrap().remove(&serial)) {
                Some(About::Turn(new)) => {
                    turn = new;
                    continue;
                }
                Some(About::Key) => News::Took(letter.body().deserialize::<bool>().unwrap_or(false)),
                None => continue,
            },
            // nobody else gets to write here
            Type::Signal if pen.lock().unwrap().as_ref().is_some_and(|p| {
                header.sender().is_some_and(|s| s.as_str() == p.owner) && header.path().is_some_and(|at| at.as_str() == p.path)
            }) => match heard(&letter) {
                Some(news) => news,
                None => continue,
            },
            _ => continue,
        };
        if out.send((turn, news)).is_err() {
            return;
        }
    }
}

fn work(address: Option<String>, words: mpsc::Receiver<Ask>, out: channel::Sender<(u64, News)>) -> zbus::Result<()> {
    let builder = match &address {
        Some(address) => Builder::address(address.as_str()),
        None => Builder::session(),
    };
    let bus = zbus::block_on(builder.method_timeout(PATIENCE).build())?;
    let (pen, asked) = (Arc::new(Mutex::new(None::<Pen>)), Asked::default());
    // it has to be there before the first question is asked
    let listener = listen(MessageStream::from(&bus), pen.clone(), asked.clone(), out.clone());
    std::thread::spawn(move || zbus::block_on(listener));
    let (mut now, mut turn) = (None::<Pen>, 0);
    // waiting for a word inside of block_on would hold up the one who reads the answers
    while let Ok(ask) = words.recv() {
        if let Ask::On(new) = ask {
            turn = new;
            now = zbus::block_on(hire(&bus, now.take())).ok();
            pen.lock().unwrap().clone_from(&now);
            asked.lock().unwrap().clear();
        }
        let Some(pen) = &now else {
            let news = match ask {
                Ask::On(_) => News::Nobody,
                Ask::Stroke(_) => News::Took(false),
                _ => continue,
            };
            if out.send((turn, news)).is_err() {
                break;
            }
            continue;
        };
        zbus::block_on(async {
            match ask {
                Ask::On(turn) => tell(&bus, pen, "FocusIn", &(), Some((&asked, About::Turn(turn)))).await,
                Ask::Off => tell(&bus, pen, "FocusOut", &(), None).await,
                Ask::Stroke(s) => tell(&bus, pen, "ProcessKeyEvent", &(s.sym, s.code, s.mods, !s.down, 0u32), Some((&asked, About::Key))).await,
                Ask::Done => tell(&bus, pen, "Reset", &(), None).await,
                Ask::Pick(n) => tell(&bus, pen, "SelectCandidate", &(n,), None).await,
            }
        })?;
    }
    Ok(())
}

impl Ui {
    /// Paints what Fcitx suggests, under the caret. Returns whether there is anything.
    pub fn draw_words(&mut self, look: &Look, screen: Size<i32, Logical>, fonts: &mut Fonts) -> bool {
        let Some((x, y)) = self.menu.as_mut().and_then(|m| m.caret()).filter(|_| !self.shelf.words.is_empty()) else {
            self.shelf.rect = Px::default();
            return false;
        };
        let Shelf { words, picture, rect, places } = &mut self.shelf;
        let key = (look.stamp, &*words, screen.w);
        picture.show(key, || {
            let (canvas, all) = paint(words, look, screen.w, fonts);
            *places = all;
            canvas
        });
        let (w, h) = picture.size();
        // over the field if there is no room under it, never on it
        let y = if y + CH + 8 + h > screen.h { y - 8 - h } else { y + CH + 8 };
        *rect = px(x.min(screen.w - w - 4).max(4), y.max(4), w, h);
        true
    }
}

fn paint(words: &Words, look: &Look, room: i32, fonts: &mut Fonts) -> (Canvas, Vec<Px>) {
    const ROW: i32 = CH + 8;
    let t = look.theme;
    let says: Vec<(String, String)> = words.all.iter().map(|(key, word)| (key.trim().trim_end_matches('.').to_string(), fit(word, 40))).collect();
    let wide = |(key, word): &(String, String)| (text_cols(key) + text_cols(word) + 3) * CW;
    let arrows = if words.more == (false, false) { 0 } else { 5 * CW };
    let (sum, most) = (says.iter().map(wide).sum::<i32>(), says.iter().map(wide).max().unwrap_or(0));
    // beside each other, or below each other if they want to be or are too long
    let down = words.down || sum + arrows > room.min(100 * CW);
    let top = if words.above.is_empty() { 0 } else { ROW };
    let above = fit(&words.above, 60);
    let w = (if down { most } else { sum + arrows }).max((text_cols(&above) + 2) * CW) + 8;
    let lines = match says.len() as i32 { 0 => 0, n if down => n + (arrows > 0) as i32, _ => 1 };
    let h = top + lines * ROW + 8;
    let mut c = Canvas::new(w, h);
    let radius = if look.frame.written() { 0 } else { 8 };
    c.round(px(0, 0, w, h), radius, t.surface);
    c.ring(px(0, 0, w, h), radius, 1, |_, _| t.line);
    if top > 0 {
        c.text(fonts, 4 + CW, 8, &above, t.dim, false);
    }
    let (mut x, mut y, mut places) = (4, 4 + top, Vec::new());
    for (i, one) in says.iter().enumerate() {
        let (r, on) = (px(x, y, if down { w - 8 } else { wide(one) }, ROW), i as i32 == words.at);
        if on {
            c.round(r, radius.min(6), t.accent);
        }
        let (key, word) = if on { (t.background, t.background) } else { (t.dim, t.text) };
        c.text(fonts, x + CW, y + 4, &one.0, key, false);
        c.text(fonts, x + (text_cols(&one.0) + 2) * CW, y + 4, &one.1, word, on);
        places.push(r);
        if down { y += ROW } else { x += r.size.w }
    }
    if arrows > 0 {
        let ink = |there: bool| if there { t.text } else { t.line };
        c.text(fonts, x + CW, y + 4, "‹", ink(words.more.0), false);
        c.text(fonts, x + 3 * CW, y + 4, "›", ink(words.more.1), false);
    }
    (c, places)
}

impl Rune {
    /// Fcitx hears of it when somebody starts to write in a field of ours, and when they stop.
    pub fn sort_scribe(&mut self) {
        let on = !self.lock.on && self.asks.gate.is_none() && self.ui.menu.as_mut().is_some_and(|m| m.writing().is_some());
        if on == self.scribe.on {
            return;
        }
        if !on {
            // the settings may still be there, behind an app
            self.ui.menu.iter_mut().chain(&mut self.ui.parked).for_each(|m| m.settle());
        }
        self.ui.shelf.words = Words::default();
        let turn = self.scribe.turn + 1;
        self.scribe = Scribe { line: self.scribe.line.take(), turn, on, ..Default::default() };
        if on && self.scribe.line.is_none() {
            let ((line, words), (out, news)) = (mpsc::channel(), channel::channel());
            let added = self.handle.insert_source(news, |event, _, state| {
                if let channel::Event::Msg((turn, news)) = event && turn == state.scribe.turn {
                    state.written(news);
                }
            });
            if added.is_err() {
                return;
            }
            let address = self.bus_address.clone();
            std::thread::spawn(move || {
                let gone = out.clone();
                if let Err(err) = work(address, words, out) {
                    info!("Fcitx can't write in our own fields: {err}");
                    let _ = gone.send((turn, News::Nobody));
                }
            });
            self.scribe.line = Some(line);
        }
        self.ask_scribe(if on { Ask::On(turn) } else { Ask::Off });
    }

    fn ask_scribe(&mut self, ask: Ask) {
        if self.scribe.line.as_ref().is_some_and(|line| line.send(ask).is_err()) {
            // the bus is gone; the next field tries again
            self.scribe.line = None;
            self.unheard();
        }
    }

    /// Whether Fcitx gets to hear the keys now.
    pub fn dictates(&mut self) -> bool {
        self.sort_scribe();
        let now = self.time();
        if self.scribe.waits.front().is_some_and(|(_, since)| now > *since + PATIENCE) {
            info!("Fcitx doesn't answer, so the keys go straight to the field");
            self.scribe.turn += 1;
            self.unheard();
        }
        self.scribe.on && !self.scribe.deaf
    }

    /// It won't say anything about these keys anymore.
    fn unheard(&mut self) {
        self.scribe.deaf = true;
        self.ui.shelf.words = Words::default();
        self.ui.menu.iter_mut().for_each(|m| m.settle());
        for (key, _) in std::mem::take(&mut self.scribe.waits) {
            key.into_iter().for_each(|key| self.menu_key(key));
        }
    }

    /// `key`: what it does if Fcitx doesn't want it.
    pub fn dictate(&mut self, stroke: Stroke, key: Option<Key>) {
        if !self.dictates() {
            return key.into_iter().for_each(|key| self.menu_key(key));
        }
        let now = self.time();
        self.scribe.waits.push_back((key, now));
        self.ask_scribe(Ask::Stroke(stroke));
    }

    fn written(&mut self, news: News) {
        match news {
            News::Nobody => self.unheard(),
            News::Took(took) => {
                if let Some((Some(key), _)) = self.scribe.waits.pop_front()
                    && !took
                {
                    self.menu_key(key);
                }
            }
            News::Key(key) => self.menu_key(key),
            News::Put(text) => {
                let Some(menu) = &mut self.ui.menu else { return };
                menu.word("", 0);
                let mut letters = text.chars();
                match (letters.next(), letters.next()) {
                    // one letter is what its key would have been
                    (Some(c), None) if !c.is_control() => self.menu_key(Key::Type(c)),
                    _ => menu.put(&text),
                }
            }
            News::Word(word, at) => if let Some(menu) = &mut self.ui.menu { menu.word(&word, at) },
            News::Words(words) => self.ui.shelf.words = words,
        }
        self.queue_redraw();
    }

    /// A press of the mouse: on a suggestion it takes that one, and anywhere else the word is done. Returns whether it was for us.
    pub fn press_words(&mut self, at: Point<i32, Logical>, left: bool) -> bool {
        let shelf = &self.ui.shelf;
        if shelf.rect.contains(at) {
            let there = at - shelf.rect.loc;
            if let Some(n) = shelf.places.iter().position(|r| r.contains(there)).filter(|_| left) {
                self.ask_scribe(Ask::Pick(n as i32));
            }
            return true;
        }
        if self.scribe.on && !self.scribe.deaf && let Some(menu) = &mut self.ui.menu {
            menu.settle();
            self.ui.shelf.words = Words::default();
            self.ask_scribe(Ask::Done);
        }
        false
    }

    /// For the tests: the word it is at, and what it suggests.
    pub fn tell_words(&self) -> Option<String> {
        let (shelf, r) = (&self.ui.shelf, self.ui.shelf.rect);
        let all: Vec<String> = shelf.words.all.iter().map(|(key, word)| format!("{key}{word}")).collect();
        (!shelf.words.is_empty()).then(|| format!("words {} {} {} {} {}|{}", r.loc.x, r.loc.y, r.size.w, r.size.h, shelf.words.above, all.join("|")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_list_fits_in_its_box() {
        let mut fonts = Fonts::load("").unwrap();
        let all: Vec<_> = (1..8).map(|n| (format!("{n}. "), "你好".to_string())).collect();
        let words = Words { above: "拼".into(), all, at: 1, down: false, more: (false, true) };
        for (words, room) in [(words.clone(), 1920), (words.clone(), 300), (Words { down: true, ..words }, 1920)] {
            let (c, places) = paint(&words, &Look::default(), room, &mut fonts);
            assert_eq!(places.len(), 7);
            assert!(places.iter().all(|r| r.loc.x >= 0 && r.loc.x + r.size.w <= c.w && r.loc.y + r.size.h <= c.h), "{places:?} in {}x{}", c.w, c.h);
            assert!(places.windows(2).all(|two| two[0].intersection(two[1]).is_none_or(|r| r.is_empty())), "{places:?}");
        }
    }
}
