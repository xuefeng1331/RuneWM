//! What can be on the wallpaper besides icons: a clock, a calendar, and whatever a command of the user's prints.

use crate::{
    canvas::{Canvas, Px, px},
    config::{ClockStyle, Config, Look, Place, WidgetFrame, Widgets},
    drops::Act,
    frame,
    modules::Module,
    players::Player,
    stats::{Stats, clock, month, uptime},
    text::{CH, CW, Fonts, Grid, Rgb, char_cols, fit, text_cols},
    theme::mix,
};

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Which {
    Clock, Calendar, System, Music, Notes, Picture,
    /// one of the user's, by its place in the list
    Own(usize),
}

/// The ones that are always there, by the name of their setting. `config.widgets.places` has the same order.
pub const WIDGETS: [(&str, &str, Which); 6] = [
    ("widget_clock", "Clock", Which::Clock), ("widget_calendar", "Calendar", Which::Calendar), ("widget_system", "System", Which::System),
    ("widget_music", "Music", Which::Music), ("widget_notes", "Notes", Which::Notes), ("widget_picture", "Letterscape", Which::Picture),
];

/// Some letters that look alike.
#[derive(Clone, PartialEq, Debug, Hash)]
pub struct Bit {
    pub text: String,
    pub ink: Rgb,
    pub bold: bool,
    /// what is behind them, if not the widget itself
    pub paper: Option<Rgb>,
}

pub type Line = Vec<Bit>;

fn bit(text: impl Into<String>, ink: Rgb) -> Bit {
    Bit { text: text.into(), ink, bold: false, paper: None }
}

/// What a widget shows, and what can be pressed in it: a line, from and to a column.
#[derive(Default)]
pub struct Sheet {
    pub title: String,
    pub lines: Vec<Line>,
    pub buttons: Vec<(i32, i32, i32, Act)>,
}

/// Where a widget gets what it shows.
pub struct Facts<'a> {
    pub config: &'a Config,
    pub stats: &'a Stats,
    pub player: Option<&'a Player>,
    pub notes: &'a [String],
    pub art: Option<&'a Grid>,
    pub own: &'a [Module],
}

/// How wide the ones are that would change with what they say.
const WIDE: i32 = 34;

/// Letters nobody can read are not worth painting: this many columns and lines.
const MOST: (usize, usize) = (200, 80);

impl Facts<'_> {
    pub fn sheet(&self, which: Which) -> Sheet {
        let (t, set) = (&self.config.look.theme, &self.config.widgets);
        let title = WIDGETS.iter().find(|(.., w)| *w == which).map_or("", |(_, name, _)| name).to_string();
        let mut sheet = Sheet { title, ..Default::default() };
        match which {
            Which::Clock => {
                // the time is title enough
                sheet.title.clear();
                sheet.lines = time(&said(&set.clock_text), set, &self.config.look);
                let wide = sheet.lines.iter().map(|l| cols(l)).max().unwrap_or(0);
                let date = said(&set.clock_date);
                if !date.trim().is_empty() {
                    if set.clock_style != ClockStyle::Plain {
                        sheet.lines.push(Line::new());
                    }
                    let left = ((wide - text_cols(&date)) / 2).max(0) as usize;
                    sheet.lines.push(vec![bit(" ".repeat(left) + &date, t.text)]);
                }
            }
            Which::Calendar => {
                let (name, weeks) = month(0, self.config.sunday);
                sheet.title = name;
                // months with six weeks are rare, and the others don't need the room
                let used = weeks.len() - weeks.last().is_some_and(|(days, _)| days.trim().is_empty()) as usize;
                sheet.lines = weeks[..used].iter().enumerate().map(|(i, (days, today))| match today {
                    None => vec![bit(days.clone(), if i == 0 { t.dim } else { t.text })],
                    Some(column) => {
                        let at = *column as usize * 4;
                        let day = Bit { bold: true, paper: Some(t.accent), ..bit(&days[at..at + 2], crate::theme::ink(t.accent)) };
                        vec![bit(&days[..at], t.text), day, bit(&days[at + 2..], t.text)]
                    }
                }).collect();
            }
            Which::System => {
                let s = self.stats;
                let level = |name: &str, percent: u64, says: String| {
                    let full = (percent.min(100) as usize * 16 + 50) / 100;
                    vec![bit(format!("{name:<6}"), t.dim), bit("■".repeat(full), t.accent), bit("·".repeat(16 - full), t.dim), bit(format!("{says:>12}"), t.text)]
                };
                let plain = |name: &str, says: String| vec![bit(format!("{name:<6}"), t.dim), bit(format!("{says:>28}"), t.text)];
                let cpu = s.cpu.back().copied().unwrap_or(0) as u64;
                sheet.lines.push(level("cpu", cpu, format!("{cpu}%")));
                sheet.lines.push(level("ram", (s.ram_gib / s.ram_total.max(0.1) * 100.0) as u64, format!("{:.1} GB", s.ram_gib)));
                if let Some(disk) = &s.disk {
                    sheet.lines.push(level("disk", disk.percent(), format!("{}%", disk.percent())));
                }
                if let Some((percent, charging)) = s.battery {
                    sheet.lines.push(level("power", percent as u64, format!("{percent}%{}", if charging { " +" } else { "" })));
                }
                if let Some(temp) = s.temp {
                    sheet.lines.push(plain("temp", format!("{temp} °C")));
                }
                let (come, go) = (crate::bar::rate(s.traffic.0), crate::bar::rate(s.traffic.1));
                sheet.lines.push(plain("net", format!("{} in {} out", come.trim(), go.trim())));
                let up = uptime();
                sheet.lines.push(plain("up", format!("{} h {:02} min", up / 60, up % 60)));
            }
            Which::Music => {
                let Some(player) = self.player else {
                    sheet.lines = vec![vec![bit(format!("{:<1$}", "Nothing is playing", WIDE as usize), t.dim)]];
                    return sheet;
                };
                let wide = |text: &str| { let text = fit(text, WIDE); let left = WIDE - text_cols(&text); text + &" ".repeat(left.max(0) as usize) };
                sheet.lines.push(vec![Bit { bold: true, ..bit(wide(&player.title), t.text) }]);
                sheet.lines.push(vec![bit(wide(&player.artist), t.dim)]);
                sheet.lines.push(Line::new());
                let row = sheet.lines.len() as i32;
                let mut line = Line::new();
                for (sign, act) in [("[<<]", "Previous"), (if player.plays { "[||]" } else { "[ >]" }, "PlayPause"), ("[>>]", "Next")] {
                    line.push(bit(if line.is_empty() { "     " } else { "      " }, t.dim));
                    let from = cols(&line);
                    line.push(Bit { bold: true, ..bit(sign, t.accent) });
                    sheet.buttons.push((row, from, from + 4, Act::Play(act)));
                }
                sheet.lines.push(line);
            }
            Which::Notes => {
                sheet.lines = self.notes.iter().flat_map(|l| if l.trim().is_empty() { vec![String::new()] } else { crate::notes::wrap(l, WIDE) })
                    .take(30).map(|l| {
                        let done = l.starts_with("[x]") || l.starts_with("- [x]");
                        vec![bit(l, if done { t.dim } else { t.text })]
                    }).collect();
                if sheet.lines.iter().all(|l| cols(l) == 0) {
                    sheet.lines = vec![vec![bit("Click to write something down", t.dim)]];
                }
            }
            Which::Picture => {
                sheet.title.clear();
                let Some(art) = self.art else {
                    sheet.lines = vec![vec![bit("Choose a picture in the settings", t.dim)]];
                    return sheet;
                };
                sheet.lines = (0..art.h).map(|y| (0..art.w).filter_map(|x| art.get(x, y)).filter(|c| c.ch != '\0')
                    .map(|c| Bit { bold: c.bold, ..bit(c.ch, c.fg) }).collect()).collect();
            }
            Which::Own(i) => {
                sheet.title = set.own.get(i).map_or(String::new(), |o| o.name.clone());
                sheet.lines = painted(self.own.get(i).map_or("", |m| &m.says), t.text);
                if sheet.lines.is_empty() {
                    sheet.lines = vec![vec![bit("...", t.dim)]];
                }
            }
        }
        sheet
    }

    /// Something that is different whenever the sheet is.
    pub fn stamp(&self, which: Which) -> String {
        let minute = || said("%F %H:%M");
        match which {
            Which::Clock => said(&self.config.widgets.clock_text) + &said(&self.config.widgets.clock_date),
            Which::Calendar => said("%F"),
            Which::System => format!("{:?}{}", self.stats, minute()),
            Which::Music => self.player.map(|p| format!("{}\n{}\n{}", p.title, p.artist, p.plays)).unwrap_or_default(),
            Which::Notes => self.notes.join("\n"),
            Which::Picture => self.art.map_or(String::new(), |g| (0..g.h).map(|y| g.row(y)).collect()),
            Which::Own(i) => self.own.get(i).map_or(String::new(), |m| m.says.clone()),
        }
    }
}

fn said(format: &str) -> String {
    std::ffi::CString::new(format).map(|f| clock(&f)).unwrap_or_default()
}

fn cols(line: &[Bit]) -> i32 {
    line.iter().map(|b| text_cols(&b.text)).sum()
}

/// Three dots wide and five high, a bit for each.
fn dots(c: char) -> Option<([u8; 5], i32)> {
    let wide = |rows| Some((rows, 3));
    match c {
        '0' => wide([7, 5, 5, 5, 7]),
        '1' => wide([2, 6, 2, 2, 7]),
        '2' => wide([7, 1, 7, 4, 7]),
        '3' => wide([7, 1, 7, 1, 7]),
        '4' => wide([5, 5, 7, 1, 1]),
        '5' => wide([7, 4, 7, 1, 7]),
        '6' => wide([7, 4, 7, 5, 7]),
        '7' => wide([7, 1, 1, 1, 1]),
        '8' => wide([7, 5, 7, 5, 7]),
        '9' => wide([7, 5, 7, 1, 7]),
        '-' => wide([0, 0, 7, 0, 0]),
        '/' => wide([1, 1, 2, 4, 4]),
        'A' => wide([7, 5, 7, 5, 5]),
        'P' => wide([7, 5, 7, 4, 4]),
        'M' => wide([5, 7, 7, 5, 5]),
        ':' => Some(([0, 1, 0, 1, 0], 1)),
        '.' => Some(([0, 0, 0, 0, 1], 1)),
        ' ' => Some(([0; 5], 1)),
        _ => None,
    }
}

/// The same made of lines, for digits and what stands between them.
fn strokes(c: char) -> Option<[&'static str; 3]> {
    Some(match c {
        '0' => ["┏━┓", "┃ ┃", "┗━┛"],
        '1' => ["╺┓ ", " ┃ ", "╺┻╸"],
        '2' => ["┏━┓", "┏━┛", "┗━╸"],
        '3' => ["┏━┓", "╺━┫", "┗━┛"],
        '4' => ["╻ ╻", "┗━┫", "  ╹"],
        '5' => ["┏━╸", "┗━┓", "┗━┛"],
        '6' => ["┏━╸", "┣━┓", "┗━┛"],
        '7' => ["┏━┓", "  ┃", "  ╹"],
        '8' => ["┏━┓", "┣━┫", "┗━┛"],
        '9' => ["┏━┓", "┗━┫", "┗━┛"],
        '-' => ["   ", "╺━╸", "   "],
        ':' => [" ", "•", "•"],
        '.' => [" ", " ", "•"],
        ' ' => [" ", " ", " "],
        _ => return None,
    })
}

/// The time in big letters.
fn time(text: &str, set: &Widgets, look: &Look) -> Vec<Line> {
    let t = &look.theme;
    let text = text.trim();
    let mut rows: Vec<String> = Vec::new();
    if set.clock_style == ClockStyle::Lines && let Some(all) = text.chars().map(strokes).collect::<Option<Vec<_>>>() {
        rows = (0..3).map(|row| all.iter().map(|s| s[row]).collect::<Vec<_>>().join(" ")).collect();
    } else if !matches!(set.clock_style, ClockStyle::Plain | ClockStyle::Lines) && let Some(all) = text.chars().map(|c| Some((c, dots(c)?))).collect::<Option<Vec<_>>>() {
        let size = set.clock_size.clamp(1, 4) as usize;
        let magic = look.magic();
        for y in 0..5 * size {
            let mut row = String::new();
            for (i, (c, (dots, wide))) in all.iter().enumerate() {
                if i > 0 {
                    row += &"  ".repeat(size);
                }
                for x in 0..*wide as usize * 2 * size {
                    let on = dots[y / size] >> (*wide as usize - 1 - x / (2 * size)) & 1 == 1;
                    row.push(match set.clock_style {
                        _ if !on => ' ',
                        ClockStyle::Digits => *c,
                        ClockStyle::Runes => {
                            // others every minute, but always the same ones for the same time
                            let seed = text.bytes().fold(7u32, |s, b| s.wrapping_mul(31).wrapping_add(b as u32));
                            let narrow: Vec<char> = magic.iter().copied().filter(|c| char_cols(*c) == 1).collect();
                            let some = (crate::art::noise((i * 40 + x) as i32, y as i32, seed) * narrow.len() as f32) as usize;
                            narrow.get(some).copied().unwrap_or('#')
                        }
                        _ => set.clock_letter.chars().next().filter(|c| char_cols(*c) == 1).unwrap_or('█'),
                    });
                }
            }
            rows.push(row);
        }
    }
    if rows.is_empty() {
        return vec![vec![Bit { bold: true, ..bit(text, t.accent) }]];
    }
    let wide = rows.iter().map(|r| text_cols(r)).max().unwrap_or(1).max(1) as f32;
    rows.into_iter().map(|row| row.chars().enumerate().map(|(x, c)| {
        let ink = mix(t.accent, t.accent2, x as f32 / wide);
        // runes are thin: behind them is the digit they are carved into
        let paper = (set.clock_style == ClockStyle::Runes && c != ' ').then(|| mix(t.surface, ink, 0.3));
        Bit { paper, ..bit(c, ink) }
    }).collect()).collect()
}

/// The sixteen colours programs know, from black to white; the last eight are the bright ones.
const SIXTEEN: [Rgb; 16] = [
    0x2a2a37, 0xe06c75, 0x98c379, 0xe5c07b, 0x61afef, 0xc678dd, 0x56b6c2, 0xc8ccd4,
    0x5c6370, 0xff7a85, 0xb5e890, 0xffd68a, 0x82c4ff, 0xdd9bf0, 0x7fd8e4, 0xffffff,
];

/// One of 256.
fn colour(n: u32) -> Rgb {
    let part = |n: u32| if n == 0 { 0 } else { 55 + n * 40 };
    match n {
        0..=15 => SIXTEEN[n as usize],
        16..=231 => part((n - 16) / 36) << 16 | part((n - 16) / 6 % 6) << 8 | part((n - 16) % 6),
        _ => (8 + (n.min(255) - 232) * 10) * 0x010101,
    }
}

/// Text with the colour codes that programs write.
pub fn painted(text: &str, plain: Rgb) -> Vec<Line> {
    let mut lines = Vec::new();
    let (mut ink, mut paper, mut bold, mut turned) = (None, None, false, false);
    for source in text.lines().take(MOST.1) {
        let (mut line, mut bits, mut wide) = (Line::new(), String::new(), 0);
        let mut chars = source.chars().peekable();
        let bit = |bits: &mut String, ink: Option<Rgb>, paper: Option<Rgb>, bold, turned| {
            let (ink, paper) = if turned { (paper.unwrap_or(0), Some(ink.unwrap_or(plain))) } else { (ink.unwrap_or(plain), paper) };
            Bit { text: std::mem::take(bits), ink, bold, paper }
        };
        while let Some(c) = chars.next() {
            if c != '\u{1b}' {
                let cols = if c == '\t' { 8 - wide % 8 } else { char_cols(c).max(0) as usize };
                if wide + cols <= MOST.0 && (c == '\t' || !c.is_control()) {
                    wide += cols;
                    if c == '\t' { bits += &" ".repeat(cols) } else { bits.push(c) }
                }
                continue;
            }
            if chars.next_if_eq(&'[').is_none() {
                // a title or a link: up to its end
                if chars.next_if_eq(&']').is_some() {
                    while let Some(c) = chars.next() {
                        if c == '\u{7}' || c == '\u{1b}' && chars.next_if_eq(&'\\').is_some() {
                            break;
                        }
                    }
                } else if chars.next().is_some_and(|c| "()*+".contains(c)) {
                    // which letters it wants
                    chars.next();
                }
                continue;
            }
            let mut code = String::new();
            let end = loop {
                match chars.next() {
                    Some(c) if ('@'..='~').contains(&c) => break c,
                    Some(c) => code.push(c),
                    None => break ' ',
                }
            };
            if end != 'm' {
                continue;
            }
            if !bits.is_empty() {
                line.push(bit(&mut bits, ink, paper, bold, turned));
            }
            let mut codes = code.split([';', ':']).map(|n| n.parse::<u32>().unwrap_or(0));
            while let Some(n) = codes.next() {
                let mut long = || match codes.next() {
                    Some(5) => codes.next().map(|n| colour(n.min(255))),
                    Some(2) => { let mut part = || codes.next().unwrap_or(0).min(255); Some(part() << 16 | part() << 8 | part()) }
                    _ => None,
                };
                match n {
                    0 => (ink, paper, bold, turned) = (None, None, false, false),
                    1 => bold = true,
                    22 => bold = false,
                    7 => turned = true,
                    27 => turned = false,
                    30..=37 => ink = Some(colour(n - 30)),
                    90..=97 => ink = Some(colour(n - 82)),
                    40..=47 => paper = Some(colour(n - 40)),
                    100..=107 => paper = Some(colour(n - 92)),
                    38 => ink = long(),
                    48 => paper = long(),
                    39 => ink = None,
                    49 => paper = None,
                    _ => {}
                }
            }
        }
        if !bits.is_empty() {
            line.push(bit(&mut bits, ink, paper, bold, turned));
        }
        lines.push(line);
    }
    lines
}

/// How far what is in a widget is from its corner.
pub fn rim(config: &Config) -> (i32, i32) {
    let out = if config.widgets.frame == WidgetFrame::Frame { frame::rim(&config.look) } else { (0, 0) };
    (out.0 + CW, out.1 + CH / 2)
}

pub fn paint(sheet: &Sheet, config: &Config, fonts: &mut Fonts) -> Canvas {
    let (look, set) = (&config.look, &config.widgets);
    let wide = sheet.lines.iter().map(|l| cols(l)).max().unwrap_or(0).max(if set.frame == WidgetFrame::Frame { text_cols(&sheet.title) + 6 } else { 1 });
    let (w, h) = ((wide + 2) * CW, (sheet.lines.len().max(1) as i32 + 1) * CH);
    let bare = set.frame == WidgetFrame::None;
    let mut c = if bare { Canvas::new(w, h) } else { frame::sheet(look, w, h) };
    for (row, line) in sheet.lines.iter().enumerate() {
        let (mut x, y) = (CW, CH / 2 + row as i32 * CH);
        for bit in line {
            let to = text_cols(&bit.text) * CW;
            if let Some(paper) = bit.paper {
                c.rect(px(x, y, to, CH), paper);
            } else if bare && !bit.text.trim().is_empty() {
                backing(&mut c, px(x, y, to, CH), look);
            }
            x = c.text(fonts, x, y, &bit.text, bit.ink, bit.bold);
        }
    }
    if set.frame == WidgetFrame::Frame { frame::framed(c, &sheet.title, None, look, fonts) } else { c }
}

/// Text right on the wallpaper has to be read, even if the wallpaper is made of letters.
pub fn backing(c: &mut Canvas, r: Px, look: &Look) {
    c.strength = 0.75;
    c.round(px(r.loc.x - 4, r.loc.y, r.size.w + 8, r.size.h), 6, look.theme.background);
    c.strength = 1.0;
}

/// Where widgets of these sizes go. Those that share a corner stand below each other.
pub fn places(all: &[(Place, (i32, i32))], room: Px) -> Vec<Px> {
    const APART: i32 = 20;
    let spot = |place: Place| match place { Place::At(x, y) => (x, y), Place::Off => (0.0, 0.0) };
    all.iter().enumerate().map(|(i, (place, (w, h)))| {
        let (x, y) = spot(*place);
        // the ones that were dragged somewhere stay there
        let same = |other: &Place| place.named() && other == place;
        let (before, whole) = (
            all[..i].iter().filter(|(p, _)| same(p)).map(|(_, s)| s.1 + APART).sum::<i32>(),
            all.iter().filter(|(p, _)| same(p)).map(|(_, s)| s.1 + APART).sum::<i32>() - APART,
        );
        let high = if place.named() { whole } else { *h };
        let along = |from: i32, room: i32, size: i32, at: f32| from + ((room - size).max(0) as f32 * at / 100.0).round() as i32;
        px(along(room.loc.x, room.size.w, *w, x), along(room.loc.y, room.size.h, high, y) + if place.named() { before } else { 0 }, *w, *h)
    }).collect()
}

/// The place of a widget that was let go at `at`: a corner or a side if it is close to one.
pub fn place_at(at: Px, room: Px) -> Place {
    let part = |at: i32, from: i32, room: i32, size: i32| {
        let far = if room > size { ((at - from) as f32 / (room - size) as f32 * 100.0).clamp(0.0, 100.0) } else { 50.0 };
        (far * 10.0).round() / 10.0
    };
    let (x, y) = (part(at.loc.x, room.loc.x, room.size.w, at.size.w), part(at.loc.y, room.loc.y, room.size.h, at.size.h));
    let near = |n: f32| [0.0, 50.0, 100.0].into_iter().find(|to| (n - to).abs() < 2.5);
    match (near(x), near(y)) {
        (Some(x), Some(y)) => Place::At(x, y),
        _ => Place::At(x, y),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_of_programs() {
        let says = |text: &str| painted(text, 7).into_iter().map(|l| l.into_iter().map(|b| (b.text, b.ink, b.bold, b.paper)).collect::<Vec<_>>()).collect::<Vec<_>>();
        assert_eq!(says("a\u{1b}[1;31mb\u{1b}[0mc"), [vec![("a".into(), 7, false, None), ("b".into(), SIXTEEN[1], true, None), ("c".into(), 7, false, None)]]);
        // it goes on in the next line
        assert_eq!(says("\u{1b}[48;2;1;2;3mx\ny"), [vec![("x".to_string(), 7, false, Some(0x010203))], vec![("y".into(), 7, false, Some(0x010203))]]);
        assert_eq!(says("\u{1b}[38;5;196mx\u{1b}[7my"), [vec![("x".into(), 0xff0000, false, None), ("y".into(), 0, false, Some(0xff0000))]]);
        assert_eq!(says("\u{1b}]0;title\u{7}a\u{1b}[2Kb\u{1b}[?25lc\u{1b}(Bd\te"), [vec![("abcd    e".to_string(), 7, false, None)]]);
        for odd in ["\u{1b}", "\u{1b}[", "\u{1b}[38;5", "\u{1b}[38m", "\u{1b}[999999999999m", "\u{1b}]", "\u{1b}[48;2;900;1mx"] {
            says(odd);
        }
        assert!(cols(&painted(&"x".repeat(5000), 0)[0]) == 200 && painted(&"\n".repeat(5000), 0).len() == 80);
    }

    #[test]
    fn where_they_go() {
        let room = px(10, 40, 1000, 800);
        let (top, right) = (Place::At(50.0, 0.0), Place::At(100.0, 100.0));
        let all = places(&[(top, (200, 100)), (right, (100, 50)), (top, (400, 100)), (right, (100, 60)), (Place::At(12.5, 30.0), (200, 200))], room);
        assert_eq!(all, [px(410, 40, 200, 100), px(910, 710, 100, 50), px(310, 160, 400, 100), px(910, 780, 100, 60), px(110, 220, 200, 200)]);
        // let go where it is, it stays there
        assert_eq!(place_at(all[4], room), Place::At(12.5, 30.0));
        assert_eq!(place_at(px(20, 55, 200, 100), room), Place::At(0.0, 0.0));
        assert_eq!(place_at(px(-500, 9000, 200, 100), room), Place::At(0.0, 100.0));
        // one that is too big for the screen
        assert_eq!(places(&[(right, (5000, 5000))], room), [px(10, 40, 5000, 5000)]);
    }

    #[test]
    fn every_time_can_be_written() {
        let config = Config::default();
        for style in ClockStyle::NAMES {
            for size in 1..=4 {
                let set = Widgets { clock_style: crate::config::Field::read(style).unwrap(), clock_size: size, ..config.widgets.clone() };
                for text in ["00:00", "12:34:56", "09.41", "11:59 PM", "半 7", ""] {
                    let lines = time(text, &set, &config.look);
                    assert!(!lines.is_empty() && lines.iter().all(|l| cols(l) == cols(&lines[0])), "{style} {text}");
                }
                // it doesn't get wider or narrower from one minute to the next
                assert_eq!(cols(&time("11:11", &set, &config.look)[0]), cols(&time("20:48", &set, &config.look)[0]));
            }
        }
    }
}
