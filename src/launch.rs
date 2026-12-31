//! What the app menu knows besides the names of the apps: their tiles, how often each was opened, sums, and the web.

use std::{
    collections::HashMap,
    hash::{DefaultHasher, Hash, Hasher},
    path::{Path, PathBuf},
    sync::{Mutex, mpsc},
    time::{SystemTime, UNIX_EPOCH},
};

use smithay::reexports::calloop::channel;

use crate::{
    apps::App,
    art,
    canvas::{Canvas, px, zoom},
    config::{AppOrder, Look},
    state::Rune,
    text::{Fonts, Rgb},
    theme::{Theme, from_oklch, light},
    tray,
};

/// The rune that a name begins with. What has no rune stays as it is.
pub fn rune_of(name: &str) -> char {
    let mut letters = name.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase);
    let (Some(first), second) = (letters.next(), letters.next()) else { return '?' };
    match (first, second) {
        ('t', Some('h')) => 'ᚦ',
        ('e', Some('i')) => 'ᛇ',
        ('n', Some('g')) => 'ᛜ',
        _ => match first {
            'a' => 'ᚨ', 'b' => 'ᛒ', 'c' | 'k' | 'q' => 'ᚲ', 'd' => 'ᛞ', 'e' => 'ᛖ', 'f' => 'ᚠ', 'g' => 'ᚷ', 'h' => 'ᚺ',
            'i' => 'ᛁ', 'j' | 'y' => 'ᛃ', 'l' => 'ᛚ', 'm' => 'ᛗ', 'n' => 'ᚾ', 'o' => 'ᛟ', 'p' => 'ᛈ', 'r' => 'ᚱ',
            's' => 'ᛊ', 't' => 'ᛏ', 'u' => 'ᚢ', 'v' | 'w' => 'ᚹ', 'x' | 'z' => 'ᛉ',
            other => other.to_uppercase().next().unwrap_or(other),
        },
    }
}

/// A sign for what an app is good for, from the categories in its file.
pub fn sign_of(categories: &str) -> char {
    let has = |all: &[&str]| categories.split(';').any(|c| all.contains(&c));
    // the ones that say more come first
    let signs: [(&[&str], char); 22] = [
        (&["TerminalEmulator"], '\u{f018d}'), (&["WebBrowser"], '\u{f059f}'), (&["FileManager", "FileTools"], '\u{f024b}'),
        (&["Email"], '\u{f01ee}'), (&["InstantMessaging", "Chat", "IRCClient", "VideoConference"], '\u{f0361}'),
        (&["TextEditor", "WordProcessor"], '\u{f09ed}'), (&["IDE", "Development", "Building", "Debugger"], '\u{f0169}'),
        (&["Game", "ArcadeGame", "ActionGame"], '\u{f0297}'), (&["Music", "Audio", "Mixer", "Midi"], '\u{f075a}'),
        (&["Video", "Player", "TV", "AudioVideo"], '\u{f0381}'), (&["Photography", "Graphics", "Viewer", "2DGraphics", "3DGraphics"], '\u{f0976}'),
        (&["Calculator"], '\u{f00ec}'), (&["Calendar", "Clock"], '\u{f00ed}'), (&["Printing"], '\u{f042a}'),
        (&["Security"], '\u{f0498}'), (&["Monitor"], '\u{f0128}'), (&["PackageManager"], '\u{f03d3}'),
        (&["Settings", "DesktopSettings", "HardwareSettings"], '\u{f0493}'), (&["Office", "Spreadsheet", "Presentation"], '\u{f0219}'),
        (&["Education", "Science", "Math"], '\u{f0474}'), (&["Network", "P2P", "RemoteAccess"], '\u{f06f3}'), (&["System", "Utility"], '\u{f09a0}'),
    ];
    signs.iter().find(|(all, _)| has(all)).map_or('\u{f08c6}', |(_, sign)| *sign)
}

/// The colours of an app: its own hue, as bright as all the others. Behind, and in front.
pub fn tile(name: &str, theme: &Theme) -> (Rgb, Rgb) {
    let mut hash = DefaultHasher::new();
    name.hash(&mut hash);
    let hue = (hash.finish() % 24) as f32 * 15.0;
    if light(theme.background) > 0.5 { (from_oklch(0.88, 0.05, hue), from_oklch(0.42, 0.11, hue)) } else { (from_oklch(0.33, 0.055, hue), from_oklch(0.84, 0.1, hue)) }
}

/// The first letter of an app as a rune, on a tile of its own colour.
pub fn rune_tile(c: &mut Canvas, name: &str, (x, y): (i32, i32), size: i32, radius: i32, theme: &Theme, fonts: &mut Fonts) {
    let (back, front) = tile(name, theme);
    c.round(px(x, y, size, size), radius, back);
    c.icon(fonts, rune_of(name), (x + size / 2, y + size / 2), size * 3 / 5, front);
}

/// Which apps were opened how often, and when for the last time.
#[derive(Default, Debug, PartialEq)]
pub struct Used(HashMap<String, (u32, u64)>);

fn used_file() -> PathBuf {
    crate::log_path().with_file_name("apps")
}

impl Used {
    pub fn load() -> Self {
        Self::read(&std::fs::read_to_string(used_file()).unwrap_or_default())
    }

    fn read(text: &str) -> Self {
        Self(text.lines().filter_map(|l| {
            let mut words = l.splitn(3, ' ');
            let (count, last) = (words.next()?.parse().ok()?, words.next()?.parse().ok()?);
            Some((words.next()?.to_string(), (count, last)))
        }).collect())
    }

    fn text(&self) -> String {
        let mut lines: Vec<_> = self.0.iter().map(|(id, (count, last))| format!("{count} {last} {id}\n")).collect();
        lines.sort();
        lines.concat()
    }

    /// Remembers that an app was opened now.
    pub fn note(id: &str) {
        let mut used = Self::load();
        let one = used.0.entry(id.replace('\n', " ")).or_default();
        *one = (one.0.saturating_add(1), SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs()));
        let file = used_file();
        if let Err(err) = std::fs::create_dir_all(file.parent().unwrap()).and_then(|()| std::fs::write(&file, used.text())) {
            tracing::debug!("nobody will know that {id} was used: {err}");
        }
    }

    pub fn sort(&self, apps: &mut [App], look: &Look) {
        let first: Vec<String> = named(&look.lists.apps_first).collect();
        let place = |a: &App| first.iter().position(|f| is(a, f)).unwrap_or(first.len());
        let of = |a: &App| self.0.get(&a.id).copied().unwrap_or_default();
        // stable: what is alike stays sorted by name
        match look.lists.apps_order {
            AppOrder::Name => {}
            AppOrder::Often => apps.sort_by_key(|a| std::cmp::Reverse(of(a).0)),
            AppOrder::Last => apps.sort_by_key(|a| std::cmp::Reverse(of(a).1)),
        }
        apps.sort_by_key(place);
    }
}

/// Names with commas between them.
fn named(list: &str) -> impl Iterator<Item = String> {
    list.split(',').map(|n| n.trim().to_lowercase()).filter(|n| !n.is_empty())
}

pub fn is(app: &App, name: &str) -> bool {
    app.name.to_lowercase() == name || app.id.to_lowercase() == name || app.id.to_lowercase().rsplit('.').next() == Some(name)
}

/// The apps as the menu shows them: in their order, without the hidden ones.
pub fn listed(mut apps: Vec<App>, look: &Look) -> Vec<App> {
    let hidden: Vec<String> = named(&look.lists.apps_hidden).collect();
    apps.retain(|a| !hidden.iter().any(|h| is(a, h)));
    Used::load().sort(&mut apps, look);
    apps
}

/// The result of a sum such as `12 * (3 + 4)`. A number alone is none.
pub fn sum(text: &str) -> Option<String> {
    let text: Vec<char> = text.trim().trim_start_matches('=').chars().filter(|c| !c.is_whitespace()).collect();
    if text.len() > 200 || !text.iter().any(char::is_ascii_digit) {
        return None;
    }
    let mut sum = Sum { text: &text, at: 0, did: false };
    let is = sum.added(0)?;
    if sum.at != text.len() || !sum.did || !is.is_finite() {
        return None;
    }
    // as many places as a float is sure of
    let rounded: f64 = format!("{is:.11e}").parse().ok()?;
    Some(if rounded == 0.0 { "0".into() } else if (1e-9..1e15).contains(&rounded.abs()) { rounded.to_string() } else { format!("{rounded:e}") })
}

struct Sum<'a> {
    text: &'a [char],
    at: usize,
    /// something was worked out
    did: bool,
}

impl Sum<'_> {
    fn next(&mut self, one_of: &[char]) -> Option<char> {
        let c = *self.text.get(self.at).filter(|c| one_of.contains(c))?;
        self.at += 1;
        Some(c)
    }

    fn added(&mut self, deep: u32) -> Option<f64> {
        let mut all = self.times(deep)?;
        while let Some(sign) = self.next(&['+', '-', '−']) {
            let next = self.times(deep)?;
            all = if sign == '+' { all + next } else { all - next };
            self.did = true;
        }
        Some(all)
    }

    fn times(&mut self, deep: u32) -> Option<f64> {
        let mut all = self.signed(deep)?;
        while let Some(sign) = self.next(&['*', '/', '×', '÷', 'x', '%']) {
            // 20% is 0.2, but 20 % 6 is what is left
            if sign == '%' && !self.text.get(self.at).is_some_and(|c| c.is_ascii_digit() || *c == '(') {
                (all, self.did) = (all / 100.0, true);
                continue;
            }
            let next = self.signed(deep)?;
            all = match sign { '/' | '÷' => all / next, '%' => all % next, _ => all * next };
            self.did = true;
        }
        Some(all)
    }

    fn signed(&mut self, deep: u32) -> Option<f64> {
        if deep > 60 {
            return None;
        }
        match self.next(&['-', '−', '+']) {
            Some('+') => self.signed(deep + 1),
            Some(_) => Some(-self.signed(deep + 1)?),
            None => {
                let base = self.number(deep)?;
                if self.next(&['^']).is_none() {
                    return Some(base);
                }
                self.did = true;
                Some(base.powf(self.signed(deep + 1)?))
            }
        }
    }

    fn number(&mut self, deep: u32) -> Option<f64> {
        if self.next(&['(']).is_some() {
            let inner = self.added(deep + 1)?;
            // the last bracket may still be missing
            return if self.next(&[')']).is_some() || self.at == self.text.len() { Some(inner) } else { None };
        }
        let digits: String = self.text[self.at..].iter().take_while(|c| c.is_ascii_digit() || **c == '.').collect();
        self.at += digits.len();
        digits.parse().ok()
    }
}

/// Where to look something up on the web.
pub fn web(engine: &str, words: &str) -> String {
    let mut out = engine.to_string();
    for byte in words.trim().bytes() {
        match byte {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(byte as char),
            _ => out += &format!("%{byte:02X}"),
        }
    }
    out
}

/// Pictures of icons by their name. None is one that can't be shown.
pub type Icons = HashMap<String, Option<Canvas>>;

/// A place for things that can be made again.
pub fn cache(name: &str) -> PathBuf {
    std::env::var_os("XDG_CACHE_HOME").map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".cache")).join("runewm").join(name)
}

/// The pixels of a file, `wide` times `high` of them, from the disk if they were made before.
/// shortcut: old ones are never thrown away, an icon is 10 kB and a wallpaper 100 kB; clean up when that gets big
fn kept(file: &Path, (wide, high): (i32, i32), folder: &Path, make: impl FnOnce() -> Option<Vec<u8>>) -> Option<Vec<u8>> {
    let mut hash = DefaultHasher::new();
    (file, file.metadata().ok().and_then(|m| m.modified().ok()), wide, high).hash(&mut hash);
    let kept = folder.join(format!("{:016x}", hash.finish()));
    let fits = |data: &Vec<u8>| data.len() == (wide * high * 4) as usize;
    if let Some(data) = std::fs::read(&kept).ok().filter(fits) {
        return Some(data);
    }
    let data = make().filter(fits)?;
    let _ = std::fs::create_dir_all(folder).and_then(|()| std::fs::write(&kept, &data));
    Some(data)
}

/// An icon as a canvas has it.
fn made(name: &str, real: i32, folder: &Path) -> Option<Vec<u8>> {
    let file = tray::find_for(name, real)?;
    kept(&file, (real, real), folder, || tray::load(&file, real))
}

/// A picture as small as it is in the gallery; what is too much at the sides is cut off.
pub fn smaller(file: &Path, (wide, high): (i32, i32)) -> Option<Vec<u8>> {
    let size = format!("{wide}x{high}");
    // big pictures would take all threads and a lot of memory for something this small
    let first = ["-limit", "thread", "2", "-limit", "memory", "256MiB", "-limit", "map", "512MiB", "-define", &format!("jpeg:size={}x{}", wide * 2, high * 2)];
    let then = ["-auto-orient", "-thumbnail", &format!("{size}^"), "-gravity", "center", "-extent", &size, "-colorspace", "sRGB", "-background", "black", "-alpha", "remove", "-alpha", "on", "-depth", "8", "bgra:-"];
    crate::art::magick(file, Some((wide.max(high), wide.max(high))), &first, &then.map(String::from)).ok().map(|out| out.stdout)
}

impl Rune {
    /// Makes pictures small for the gallery in the settings. They come one by one.
    pub fn fetch_papers(&self, files: Vec<(String, (i32, i32))>) {
        let (out, news) = channel::channel::<(String, (i32, i32), Option<Vec<u8>>)>();
        let added = self.handle.insert_source(news, |event, _, state| {
            // the settings may be closed again
            if let (channel::Event::Msg((name, size, data)), Some(panel)) = (event, state.ui.menu.as_mut().and_then(|m| m.panel.as_mut())) {
                panel.small_one(name, size, data);
                state.queue_redraw();
            }
        });
        if added.is_err() {
            return;
        }
        let (folder, zoom) = (cache("papers"), zoom());
        std::thread::spawn(move || {
            // one at a time, however fast somebody scrolls
            static TURN: Mutex<()> = Mutex::new(());
            for (name, size) in files {
                let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
                let file = PathBuf::from(art::file_of(&Look { wallpaper: name.clone(), ..Default::default() }));
                let real = ((size.0 as f32 * zoom).ceil() as i32, (size.1 as f32 * zoom).ceil() as i32);
                let data = kept(&file, real, &folder, || smaller(&file, real));
                if out.send((name, size, data)).is_err() {
                    return;
                }
            }
        });
    }

    /// Looks for the icons of the apps in the menu, the first ones first. They come one by one.
    pub fn fetch_icons(&self, names: Vec<String>, size: i32) {
        let real = (size as f32 * zoom()).ceil() as i32;
        self.icons_for(names, real, move |state, name, data| {
            // it may be closed again, or another size
            if let Some(menu) = state.ui.menu.as_mut().filter(|m| m.kind == crate::menu::Kind::Apps && m.tile_size() == size) {
                let mut canvas = Canvas::new(size, size);
                let fits = data.filter(|d| d.len() == canvas.data().len()).map(|d| canvas.fill(d));
                menu.icons.insert(name, fits.map(|()| canvas));
                state.queue_redraw();
            }
        });
    }

    /// The pixels of these icons, that many real ones on each side.
    pub fn icons_for(&self, names: Vec<String>, real: i32, mut then: impl FnMut(&mut Rune, String, Option<Vec<u8>>) + 'static) {
        let (out, news) = channel::channel::<(String, Option<Vec<u8>>)>();
        let added = self.handle.insert_source(news, move |event, _, state| {
            if let channel::Event::Msg((name, data)) = event {
                then(state, name, data);
            }
        });
        if added.is_err() || names.is_empty() {
            return;
        }
        let folder = cache("icons");
        std::thread::spawn(move || {
            let (ask, asks) = mpsc::channel();
            names.into_iter().for_each(|name| ask.send(name).unwrap());
            drop(ask);
            let asks = Mutex::new(asks);
            std::thread::scope(|all| for _ in 0..3 {
                let (asks, folder, out) = (&asks, &folder, out.clone());
                all.spawn(move || loop {
                    let Ok(name) = asks.lock().unwrap().try_recv() else { return };
                    let data = made(&name, real, folder);
                    if out.send((name, data)).is_err() {
                        return;
                    }
                });
            });
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sums() {
        for (text, is) in [
            ("2+2", "4"), ("12 * (3 + 4)", "84"), ("0.1+0.2", "0.3"), ("-3^2", "-9"), ("2^-1", "0.5"), ("2^3^2", "512"), ("10/4", "2.5"),
            ("7%4", "3"), ("200*15%", "30"), ("50%", "0.5"), ("=1-1", "0"), ("(1+2", "3"), ("3x4", "12"), ("9÷3×2", "6"), ("1/3", "0.333333333333"),
            ("2^100", "1267650600228000000000000000000"),
        ] {
            let got = sum(text);
            assert!(got.as_deref() == Some(is) || text == "2^100" && got.as_ref().is_some_and(|g| g.starts_with("1.2676506002")), "{text}: {got:?}");
        }
        // names, numbers alone, half a sum, and what has no result
        for text in ["", "42", "7zip", "firefox", "2+", "1/0", "()", "3 4", "1..2+1", "x", "-", "0/0", "4k", "-5"] {
            assert_eq!(sum(text), None, "{text}");
        }
        assert_eq!(sum(&"(".repeat(150)), None);
        assert_eq!(sum(&("-".repeat(150) + "1+1")), None);
    }

    #[test]
    fn runes_and_the_web() {
        assert_eq!(["Firefox", "Thunar", "Vesktop", "7zip", "微信", "...", "Kitty"].map(rune_of), ['ᚠ', 'ᚦ', 'ᚹ', '7', '微', '?', 'ᚲ']);
        assert_eq!(web("https://a.b/?q=", " a&b=ç "), "https://a.b/?q=a%26b%3D%C3%A7");
        assert_eq!(sign_of("Network;WebBrowser;"), '\u{f059f}');
    }

    #[test]
    fn what_was_used() {
        let used = Used::read("3 100 b\nnonsense\n1 900 a b\n9 x c\n");
        assert_eq!(used.text(), "1 900 a b\n3 100 b\n");
        assert_eq!(Used::read(&used.text()), used);
        let app = |id: &str| { let mut app = App::default(); (app.id, app.name) = (id.into(), id.to_uppercase()); app };
        let mut look = Look::default();
        let mut order = |order, first: &str| {
            (look.lists.apps_order, look.lists.apps_first) = (order, first.into());
            let mut all = ["a", "a b", "b", "org.c"].map(app).to_vec();
            used.sort(&mut all, &look);
            all.into_iter().map(|a| a.id).collect::<Vec<_>>().join("|")
        };
        assert_eq!(order(AppOrder::Name, ""), "a|a b|b|org.c");
        assert_eq!(order(AppOrder::Often, ""), "b|a b|a|org.c");
        assert_eq!(order(AppOrder::Last, "C, nothing"), "org.c|a b|b|a");
    }

    #[test]
    fn tiles_can_be_read() {
        for name in crate::theme::all() {
            let theme = crate::theme::named(&name).unwrap();
            for app in ["Firefox", "Kitty", "Steam", "GIMP", "a", "b"] {
                let (back, front) = tile(app, &theme);
                assert!((light(back) - light(front)).abs() > 0.3, "{name} {app} {back:06x} {front:06x}");
            }
        }
    }
}
