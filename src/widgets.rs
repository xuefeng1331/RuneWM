//! What can be on the wallpaper besides icons: a clock, a calendar, and whatever a command of the user's prints.

use crate::{
    canvas::{Canvas, Px, px},
    config::{ClockStyle, Config, Degrees, Look, Place, WidgetFrame, Widgets},
    drops::{Act, Do},
    frame,
    handy::{Clockwork, Task, task},
    modules::Module,
    weather::No,
    players::Player,
    stats::{Stats, clock, month, uptime},
    text::{CH, CW, Fonts, Grid, Rgb, char_cols, fit, text_cols},
    theme::mix,
};

/// Whether one of those that are always there is called that, such as clock.
pub fn named(name: &str) -> bool {
    WIDGETS.iter().any(|(key, ..)| key.strip_prefix("widget_") == Some(name))
}

/// The settings with the colours that only this widget has, if it has some.
pub fn dressed(config: &Config, which: Which) -> Option<Config> {
    let set = &config.widgets;
    let name = match which {
        Which::Own(i) => set.own.get(i)?.name.as_str(),
        _ => WIDGETS.iter().find(|(.., w)| *w == which)?.0.strip_prefix("widget_")?,
    };
    let colours = &set.dress.iter().find(|(n, _)| n == name)?.1;
    let mut own = config.clone();
    let t = &mut own.look.theme;
    (t.accent, t.accent2) = (colours[0], colours[0]);
    if let Some(behind) = colours.get(2) {
        (t.surface, t.background) = (*behind, *behind);
    }
    if let Some(text) = colours.get(1) {
        (t.text, t.dim) = (*text, mix(t.surface, *text, 0.6));
    }
    Some(own)
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Which {
    Clock, Calendar, System, Music, Notes, Picture, Rune, Pc, Graph, Countdown, Todo, Timer, Weather, Keys,
    /// one of the user's, by its place in the list
    Own(usize),
}

/// The ones that are always there, by the name of their setting. `config.widgets.places` has the same order.
pub const WIDGETS: [(&str, &str, Which); 14] = [
    ("widget_clock", "Clock", Which::Clock), ("widget_calendar", "Calendar", Which::Calendar), ("widget_system", "System", Which::System),
    ("widget_music", "Music", Which::Music), ("widget_notes", "Notes", Which::Notes), ("widget_picture", "Letterscape", Which::Picture),
    ("widget_rune", "Rune of the day", Which::Rune), ("widget_pc", "This PC", Which::Pc), ("widget_graph", "Graph", Which::Graph), ("widget_countdown", "Countdown", Which::Countdown),
    ("widget_todo", "To do", Which::Todo), ("widget_timer", "Timer", Which::Timer), ("widget_weather", "Weather", Which::Weather), ("widget_keys", "Shortcuts", Which::Keys),
];

pub fn is_on(set: &Widgets, which: Which) -> bool {
    WIDGETS.iter().zip(set.places).any(|((.., w), place)| *w == which && place != Place::Off)
}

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
    /// with the colours that widgets have
    pub config: &'a Config,
    pub stats: &'a Stats,
    pub player: Option<&'a Player>,
    pub notes: &'a [String],
    pub art: Option<&'a Grid>,
    pub own: &'a [Module],
    pub tasks: &'a [String],
    pub timer: &'a Clockwork,
    /// nothing if nobody has said where
    pub weather: Option<&'a Module>,
    pub now: std::time::Duration,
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
                sheet.lines = big_clock(&said(&set.clock_text), &said(&set.clock_date), set, &self.config.look);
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
            Which::Rune => {
                let (letter, name, says) = rune_of(&set.rune_letter);
                sheet.lines = crate::text::big_rune(letter, set.rune_size).unwrap_or_default().into_iter().enumerate().map(|(row, line)| {
                    let ink = mix(t.accent, t.accent2, row as f32 / set.rune_size.max(1) as f32);
                    line.into_iter().map(|near| {
                        let ch = match near { n if n > 0.62 => '@', n if n > 0.4 => '%', n if n > 0.2 => '+', n if n > 0.0 => '.', _ => ' ' };
                        bit(ch, mix(t.surface, ink, 0.35 + 0.65 * near.min(0.7) / 0.7))
                    }).collect()
                }).collect();
                let wide = sheet.lines.iter().map(|l| cols(l)).max().unwrap_or(0);
                sheet.lines.push(Line::new());
                sheet.lines.push(vec![Bit { bold: true, ..bit(name, t.text) }]);
                sheet.lines.push(vec![bit(says, t.dim)]);
                centred(&mut sheet.lines, wide.max(24));
            }
            Which::Pc => {
                let logo = if set.pc_logo { painted(include_str!("../data/logo.ansi"), t.accent) } else { Vec::new() };
                let wide = logo.iter().map(|l| cols(l)).max().unwrap_or(0);
                let mut says: Vec<(&str, String)> = pc().iter().map(|(what, is)| (*what, is.clone())).collect();
                let s = self.stats;
                says.push(("memory", format!("{:.1} of {:.1} GB", s.ram_gib, s.ram_total)));
                if let Some(disk) = &s.disk {
                    says.push(("disk", format!("{} of {} GB", disk.used / 1_000_000_000, disk.all / 1_000_000_000)));
                }
                let up = uptime();
                says.push(("up", format!("{} h {:02} min", up / 60, up % 60)));
                says.push(("theme", self.config.look.theme_name.clone()));
                let first = (logo.len().saturating_sub(says.len() + 2)) / 2;
                sheet.lines = (0..logo.len().max(says.len() + 2)).map(|row| {
                    let mut line = logo.get(row).cloned().unwrap_or_default();
                    if wide > 0 {
                        line.push(bit(" ".repeat((wide + 3 - cols(&line)) as usize), t.dim));
                    }
                    let row = row.wrapping_sub(first);
                    if let Some((what, is)) = says.get(row) {
                        line.push(bit(format!("{what:<8}"), t.accent));
                        line.push(bit(format!("{:<1$}", fit(is, 32), 32), t.text));
                    } else if row == says.len() + 1 {
                        // the colours of the theme
                        for ink in [t.accent, t.accent2, t.alert, t.text, t.dim, t.line, t.raised] {
                            line.push(bit("███", ink));
                        }
                    }
                    line
                }).collect();
            }
            Which::Graph => {
                let (wide, high) = (set.graph_size.0 as usize, set.graph_size.1);
                let which = set.graph_of as usize;
                let all = &self.stats.long;
                let seen: Vec<f32> = all.iter().skip(all.len().saturating_sub(wide)).map(|n| n[which]).collect();
                let now = seen.last().copied().unwrap_or(0.0);
                // percent have a top; the network is as high as its highest
                let top = if which < 2 { 100.0 } else { seen.iter().copied().fold(1024.0, f32::max) };
                let says = if which < 2 { format!("{now:.0}%") } else { crate::bar::rate(now as u64).trim().to_string() };
                sheet.title = format!("{} {says}", ["Processor", "Memory", "Download", "Upload"][which]);
                sheet.lines = (0..high).map(|row| {
                    let ink = mix(t.accent, t.accent2, row as f32 / high as f32);
                    let mut line = String::from(" ").repeat(wide - seen.len());
                    line.extend(seen.iter().map(|n| {
                        let tall = (n / top * (high * 8) as f32).round() as i32 - (high - 1 - row) * 8;
                        // there is always a floor to see
                        match if row == high - 1 { tall.max(1) } else { tall } { ..=0 => ' ', n @ 1..=7 => ['▁', '▂', '▃', '▄', '▅', '▆', '▇'][n as usize - 1], _ => '█' }
                    }));
                    vec![bit(line, ink)]
                }).collect();
            }
            Which::Countdown => {
                let left = crate::stats::until(&set.countdown_to).unwrap_or(0);
                let (days, hours, minutes) = (left / 86_400, left / 3600 % 24, left / 60 % 60);
                let big = Widgets { clock_style: plainer(set.clock_style), ..set.clone() };
                sheet.lines = time(&if days > 0 { days.to_string() } else { format!("{hours}:{minutes:02}") }, &big, &self.config.look);
                sheet.lines.push(Line::new());
                let word = |n: i64, one: &str| format!("{n} {one}{}", if n == 1 { "" } else { "s" });
                let says = match (left, days) {
                    (0, _) => String::from("It is time for"),
                    (_, 0) => String::from("hours until"),
                    (_, 1) => format!("day and {} until", word(hours, "hour")),
                    _ => format!("days and {} until", word(hours, "hour")),
                };
                sheet.lines.push(vec![bit(says, t.dim)]);
                sheet.lines.push(vec![Bit { bold: true, ..bit(set.countdown_text.clone(), t.text) }]);
                let wide = sheet.lines.iter().map(|l| cols(l)).max().unwrap_or(0);
                centred(&mut sheet.lines, wide.max(26));
            }
            Which::Todo => self.tasks_on(&mut sheet),
            Which::Timer => {
                let timer = self.timer;
                sheet.title = if timer.rest { "Break".into() } else { sheet.title };
                let left = self.timer.left(self.now, set).as_millis().div_ceil(1000);
                let big = Widgets { clock_style: plainer(set.clock_style), ..set.clone() };
                sheet.lines = time(&format!("{:02}:{:02}", left / 60, left % 60), &big, &self.config.look);
                sheet.lines.push(Line::new());
                let start = if timer.runs() { "[pause]" } else if timer.is_new() { "[start]" } else { "[go on]" };
                let row = sheet.lines.len() as i32;
                sheet.lines.push(vec![Bit { bold: true, ..bit(start, t.accent) }, bit("   ", t.dim), bit("[reset]", if timer.is_new() { t.dim } else { t.accent })]);
                let wide = sheet.lines.iter().map(|l| cols(l)).max().unwrap_or(0).max(24);
                let from = (wide - 17) / 2;
                centred(&mut sheet.lines, wide);
                sheet.buttons = vec![(row, from, from + 7, Act::Desk(Do::Timer)), (row, from + 10, from + 17, Act::Desk(Do::Wind))];
            }
            Which::Weather => self.weather_on(&mut sheet),
            Which::Keys => {
                let all = crate::handy::shortcuts(self.config);
                let wide = all.iter().map(|(keys, _)| text_cols(keys)).max().unwrap_or(0);
                sheet.lines = all.iter().map(|(keys, says)| {
                    vec![Bit { bold: true, ..bit(keys.clone() + &" ".repeat((wide - text_cols(keys) + 2) as usize), t.accent) }, bit(fit(says, 44), t.text)]
                }).collect();
                if sheet.lines.is_empty() {
                    sheet.lines = vec![vec![bit("None of these has a shortcut", t.dim)]];
                }
            }
            Which::Own(i) => {
                sheet.title = set.own.get(i).map_or(String::new(), |o| o.name.clone());
                sheet.lines = painted(self.own.get(i).map_or("", |m| &m.says), t.text);
                if sheet.lines.is_empty() {
                    sheet.lines = vec![vec![bit("...", t.dim)]];
                }
            }
        }
        // only a frame made of letters has room for a title; and a month without its name says nothing
        let written = set.frame == WidgetFrame::Frame && frame::rim(&self.config.look).1 > 0;
        if !set.titles && !(which == Which::Calendar && !written) {
            sheet.title.clear();
        }
        if !written && !sheet.title.is_empty() {
            let title = std::mem::take(&mut sheet.title);
            sheet.lines.insert(0, vec![Bit { bold: true, ..bit(title, t.text) }]);
            sheet.buttons.iter_mut().for_each(|b| b.0 += 1);
        }
        sheet
    }

    /// Something that is different whenever the sheet is.
    pub fn stamp(&self, which: Which) -> String {
        let minute = || said("%F %H:%M");
        match which {
            Which::Clock => said(&self.config.widgets.clock_text) + &said(&self.config.widgets.clock_date) + &minute(),
            Which::Rune => said("%F"),
            Which::Pc => format!("{:.1} {:?} {}", self.stats.ram_gib, self.stats.disk, minute()),
            Which::Graph => format!("{:?}", self.stats.long),
            Which::Countdown => minute(),
            Which::Calendar => said("%F"),
            Which::System => format!("{:?}{}", self.stats, minute()),
            Which::Music => self.player.map(|p| format!("{}\n{}\n{}", p.title, p.artist, p.plays)).unwrap_or_default(),
            Which::Notes => self.notes.join("\n"),
            Which::Picture => self.art.map_or(String::new(), |g| (0..g.h).map(|y| g.row(y)).collect()),
            Which::Own(i) => self.own.get(i).map_or(String::new(), |m| m.says.clone()),
            Which::Todo => self.tasks.join("\n"),
            Which::Timer => format!("{} {} {} {}", self.timer.left(self.now, &self.config.widgets).as_millis().div_ceil(1000), self.timer.runs(), self.timer.rest, self.timer.is_new()),
            // today is another day tomorrow
            Which::Weather => self.weather.map_or(String::new(), |m| m.says.clone()) + &said("%F"),
            Which::Keys => String::new(),
        }
    }

    fn tasks_on(&self, sheet: &mut Sheet) {
        let (t, set) = (&self.config.look.theme, &self.config.widgets);
        let all: Vec<(usize, Task)> = self.tasks.iter().enumerate().filter_map(|(i, l)| Some((i, task(l)?))).collect();
        let is_done = |task: &Task| matches!(task, Task::Do { done: true, .. });
        let (done, many) = (all.iter().filter(|(_, t)| is_done(t)).count(), all.iter().filter(|(_, t)| matches!(t, Task::Do { .. })).count());
        if many > 0 {
            sheet.title = format!("{}, {done} of {many} done", sheet.title);
        }
        let mut left = all.iter().filter(|(_, t)| set.todo_done || !is_done(t));
        while (sheet.lines.len() as i32) < set.todo_lines && let Some((i, task)) = left.next() {
            match task {
                Task::Head(text) => {
                    if !sheet.lines.is_empty() {
                        sheet.lines.push(Line::new());
                    }
                    sheet.lines.push(vec![Bit { bold: true, ..bit(fit(text, WIDE), t.accent2) }]);
                }
                Task::Do { done, text } => for (n, part) in crate::notes::wrap(text, WIDE - 4).into_iter().enumerate() {
                    // all lines of it can be pressed
                    sheet.buttons.push((sheet.lines.len() as i32, 0, WIDE, Act::Desk(Do::Tick(*i, self.tasks[*i].clone()))));
                    let sign = match (n, done) { (0, true) => "[x] ", (0, false) => "[ ] ", _ => "    " };
                    sheet.lines.push(vec![bit(sign, if *done { t.dim } else { t.accent }), bit(part, if *done { t.dim } else { t.text })]);
                },
            }
        }
        let left = left.filter(|(_, t)| !matches!(t, Task::Head(_))).count();
        if left > 0 {
            sheet.lines.push(vec![bit(format!("and {left} more"), t.dim)]);
        }
        if many == 0 {
            sheet.lines.push(vec![bit("Nothing to do", t.dim)]);
        }
        sheet.lines.push(Line::new());
        let row = sheet.lines.len() as i32;
        let mut line = vec![Bit { bold: true, ..bit("[+ add]", t.accent) }];
        sheet.buttons.push((row, 0, 7, Act::Desk(Do::Ask(Which::Todo))));
        if done > 0 {
            line.push(bit(" ".repeat(WIDE as usize - 7 - 12), t.dim));
            line.push(bit("[clear done]", t.accent));
            sheet.buttons.push((row, WIDE - 12, WIDE, Act::Desk(Do::Sweep)));
        } else {
            // so it stays as wide as it is
            line.push(bit(" ".repeat(WIDE as usize - 7), t.dim));
        }
        sheet.lines.push(line);
    }

    fn weather_on(&self, sheet: &mut Sheet) {
        let (t, set) = (&self.config.look.theme, &self.config.widgets);
        if set.weather_place.is_empty() {
            sheet.lines = vec![vec![bit(format!("{:<1$}", "No place yet", WIDE as usize), t.dim)], Line::new(), vec![Bit { bold: true, ..bit("[choose a place]", t.accent) }]];
            sheet.buttons.push((2, 0, 16, Act::Desk(Do::Ask(Which::Weather))));
            return;
        }
        let says = self.weather.map_or("", |m| m.says.as_str());
        let plain = |text: &str| vec![bit(format!("{text:<0$}", WIDE as usize), t.dim)];
        if says.is_empty() {
            sheet.lines = vec![plain("Asking for the weather...")];
            return;
        }
        let is = match crate::weather::read(says) {
            Ok(is) => is,
            Err(No::Answer(why)) => {
                sheet.lines = crate::notes::wrap(&why, WIDE).iter().map(|l| plain(l)).collect();
                return;
            }
            Err(No::Place(why)) => {
                sheet.lines = crate::notes::wrap(&why, WIDE).iter().map(|l| plain(l)).collect();
                sheet.lines.extend([Line::new(), vec![Bit { bold: true, ..bit("[choose another place]", t.accent) }]]);
                sheet.buttons.push((sheet.lines.len() as i32 - 1, 0, 22, Act::Desk(Do::Ask(Which::Weather))));
                return;
            }
        };
        let grade = |n: f32| format!("{:.0}°", if n.round() == 0.0 { 0.0 } else { n });
        let fahrenheit = set.weather_units == Degrees::Fahrenheit;
        let mut beside = vec![
            vec![Bit { bold: true, ..bit(fit(&is.place, WIDE - 14), t.text) }],
            vec![Bit { bold: true, ..bit(format!("{} {}", grade(is.temp), crate::weather::word(is.code)), t.accent) }],
            vec![bit(format!("feels like {}", grade(is.feels)), t.dim)],
            vec![bit(format!("wind {:.0} {}", is.wind, if fahrenheit { "mph" } else { "km/h" }), t.dim)],
            vec![bit(format!("humidity {:.0}%", is.wet), t.dim)],
        ].into_iter();
        for row in crate::weather::drawing(is.code, is.day) {
            let mut line: Line = row.into_iter().map(|(c, kind)| {
                Bit { bold: true, ..bit(c, match kind { crate::weather::Kind::Light => t.accent, crate::weather::Kind::Cloud => mix(t.dim, t.text, 0.5), crate::weather::Kind::Drop => t.accent2 }) }
            }).collect();
            line.push(bit(' ', t.dim));
            line.extend(beside.next().unwrap_or_default());
            let own = cols(&line);
            line.push(bit(" ".repeat((WIDE - own).max(0) as usize), t.dim));
            sheet.lines.push(line);
        }
        // the first one is today, unless the answer is from yesterday
        let days = is.days.iter().skip(1).take(set.weather_days as usize);
        if set.weather_days > 0 {
            sheet.lines.push(Line::new());
        }
        for (day, code, high, low) in days {
            sheet.lines.push(vec![
                bit(format!("{day}  "), t.dim), bit(format!("{:<17}", crate::weather::word(*code)), t.text),
                bit(format!("{:>6}", grade(*high)), t.text), bit(format!("{:>6}", grade(*low)), t.dim),
            ]);
        }
    }
}

/// Numbers that aren't the time of day need digits.
fn plainer(style: ClockStyle) -> ClockStyle {
    match style { ClockStyle::Hands | ClockStyle::Binary => ClockStyle::Blocks, own => own }
}

/// Every line in the middle of the widest.
fn centred(lines: &mut [Line], wide: i32) {
    let wide = lines.iter().map(|l| cols(l)).max().unwrap_or(0).max(wide);
    for line in lines {
        let own = cols(line);
        if own > 0 && own < wide {
            let left = (wide - own) / 2;
            line.insert(0, bit(" ".repeat(left as usize), 0));
            // or it is in the middle of nothing
            line.push(bit(" ".repeat((wide - own - left) as usize), 0));
        }
    }
}

/// The old letters, what they were called and what they stand for.
const RUNES: [(char, &str, &str); 24] = [
    ('ᚠ', "Fehu", "cattle, wealth"), ('ᚢ', "Uruz", "wild ox, strength"), ('ᚦ', "Thurisaz", "giant, thorn"), ('ᚨ', "Ansuz", "god, spoken word"),
    ('ᚱ', "Raido", "ride, journey"), ('ᚲ', "Kaunan", "torch or ulcer"), ('ᚷ', "Gebo", "gift"), ('ᚹ', "Wunjo", "joy"),
    ('ᚺ', "Hagalaz", "hail"), ('ᚾ', "Naudiz", "need"), ('ᛁ', "Isaz", "ice"), ('ᛃ', "Jera", "year, good harvest"),
    ('ᛇ', "Eihwaz", "yew tree"), ('ᛈ', "Perthro", "nobody knows for sure"), ('ᛉ', "Algiz", "elk, protection"), ('ᛊ', "Sowilo", "sun"),
    ('ᛏ', "Tiwaz", "the god Tyr"), ('ᛒ', "Berkanan", "birch"), ('ᛖ', "Ehwaz", "horse"), ('ᛗ', "Mannaz", "human"),
    ('ᛚ', "Laguz", "water, lake"), ('ᛜ', "Ingwaz", "the god Ing"), ('ᛞ', "Dagaz", "day"), ('ᛟ', "Othala", "home, heritage"),
];

/// The one that was chosen, or the one of today.
fn rune_of(letter: &str) -> (char, &'static str, &'static str) {
    let chosen = letter.trim().chars().next().and_then(|c| RUNES.iter().find(|r| r.0 == c));
    // all of them come before one comes again
    let day = said("%s").parse::<i64>().unwrap_or(0) / 86_400;
    *chosen.unwrap_or(&RUNES[(day * 7).rem_euclid(24) as usize])
}

/// What doesn't change about the computer.
fn pc() -> &'static [(&'static str, String)] {
    static PC: std::sync::OnceLock<Vec<(&str, String)>> = std::sync::OnceLock::new();
    PC.get_or_init(|| {
        let read = |path: &str| std::fs::read_to_string(path).unwrap_or_default();
        let after = |text: &str, key: &str, sep: char| text.lines().find_map(|l| Some(l.strip_prefix(key)?.split_once(sep)?.1.trim().trim_matches('"').to_string()));
        let cpu = after(&read("/proc/cpuinfo"), "model name", ':').map(|n| {
            // (R), (TM) and the speed are only noise
            let n = n.replace("(R)", "").replace("(TM)", "").replace(" CPU", "");
            n.split(" @").next().unwrap_or(&n).split(" with ").next().unwrap_or(&n).split_whitespace().collect::<Vec<_>>().join(" ")
        });
        let all = [("system", after(&read("/etc/os-release"), "PRETTY_NAME", '=')), ("kernel", Some(read("/proc/sys/kernel/osrelease").trim().to_string())), ("cpu", cpu), ("gpu", gpu(std::path::Path::new("/sys/class/drm")))];
        all.into_iter().filter_map(|(what, is)| Some((what, is.filter(|i| !i.is_empty())?))).chain([("desktop", format!("RuneWM {}", env!("CARGO_PKG_VERSION")))]).collect()
    })
}

/// The name of the graphics card, from the list of names that systems have.
fn gpu(cards: &std::path::Path) -> Option<String> {
    let mut all: Vec<_> = std::fs::read_dir(cards).ok()?.flatten().map(|e| e.path().join("device")).filter(|p| p.join("vendor").exists()).collect();
    all.sort();
    let id = |path: std::path::PathBuf| Some(std::fs::read_to_string(path).ok()?.trim().trim_start_matches("0x").to_string());
    let names = ["/usr/share/hwdata/pci.ids", "/usr/share/misc/pci.ids"].iter().find_map(|p| std::fs::read(p).ok())?;
    let names = String::from_utf8_lossy(&names);
    let (vendor, device) = all.iter().find_map(|p| Some((id(p.join("vendor"))?, id(p.join("device"))?)))?;
    let mut lines = names.lines().skip_while(|l| !l.starts_with(&vendor));
    let maker = match vendor.as_str() { "10de" => "NVIDIA", "1002" => "AMD", "8086" => "Intel", _ => lines.clone().next()?.get(4..)?.trim() };
    lines.next();
    let name = lines.take_while(|l| l.starts_with('\t') || l.starts_with('#')).find_map(|l| l.strip_prefix('\t')?.strip_prefix(device.as_str()))?.trim();
    // GA107 [GeForce RTX 3050 6GB]: people know the name in the brackets
    let name = name.split_once('[').map_or(name, |(_, n)| n.trim_end_matches(']'));
    Some(format!("{maker} {name}"))
}

/// A clock with hands: a circle of dots, four numbers, and two hands.
fn hands(set: &Widgets, look: &Look) -> Vec<Line> {
    let t = &look.theme;
    let r = set.clock_size.clamp(1, 4) * 4 + 2;
    let mut g = Grid::new(4 * r + 1, 2 * r + 1, crate::text::Style::new(t.text, t.surface));
    let mut put = |angle: f32, far: f32, text: &str, ink: Rgb, bold: bool| {
        let (x, y) = (2 * r + (angle.sin() * far * 2.0).round() as i32, r - (angle.cos() * far).round() as i32);
        let style = crate::text::Style::new(ink, t.surface);
        g.text(x - (text_cols(text) - 1) / 2, y, text, if bold { style.bold() } else { style });
    };
    let turn = std::f32::consts::TAU;
    for i in 0..60 * r {
        put(turn * i as f32 / (60 * r) as f32, r as f32, "·", t.dim, false);
    }
    for i in 0..12 {
        put(turn * i as f32 / 12.0, r as f32 - 0.1, "o", t.accent2, true);
    }
    for (i, n) in ["12", "3", "6", "9"].iter().enumerate() {
        put(turn * i as f32 / 4.0, r as f32 - 1.2, n, t.text, true);
    }
    let now: Vec<f32> = said("%H %M").split(' ').map(|n| n.parse().unwrap_or(0.0)).collect();
    let (hour, minute) = (now[0], now[1]);
    for (part, long, ch, ink) in [((hour + minute / 60.0) / 12.0, 0.52, "#", t.accent), (minute / 60.0, 0.78, "*", t.accent2)] {
        for step in 0..=4 * r {
            put(turn * part, r as f32 * long * step as f32 / (4 * r) as f32, ch, ink, true);
        }
    }
    put(0.0, 0.0, "@", t.text, true);
    (0..g.h).map(|y| (0..g.w).filter_map(|x| g.get(x, y)).filter(|c| c.ch != '\0').map(|c| Bit { bold: c.bold, ..bit(c.ch, c.fg) }).collect()).collect()
}

/// Each digit is a column: 8, 4, 2 and 1 from the top.
fn binary(set: &Widgets, look: &Look) -> Vec<Line> {
    let t = &look.theme;
    let digits: Vec<u32> = said(if set.clock_text.contains("%S") { "%H%M%S" } else { "%H%M" }).chars().filter_map(|c| c.to_digit(10)).collect();
    [8, 4, 2, 1].map(|value| digits.iter().enumerate().flat_map(|(i, d)| {
        let on = d & value > 0;
        // the first digit of an hour is never more than 2, that of a minute never more than 5
        let can = i % 2 == 1 || value <= if i == 0 { 2 } else { 4 };
        let apart = if i == 0 { "" } else if i % 2 == 0 { "   " } else { " " };
        [bit(apart, 0), Bit { bold: on, ..bit(if !can { "  " } else if on { "██" } else { "··" }, if on { mix(t.accent, t.accent2, i as f32 / digits.len() as f32) } else { t.dim }) }]
    }).collect::<Line>()).into_iter().flat_map(|l| [l, Line::new()]).take(7).collect()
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

/// The time in big letters, and the date below it.
pub fn big_clock(now: &str, date: &str, set: &Widgets, look: &Look) -> Vec<Line> {
    let mut lines = time(now, set, look);
    if !date.trim().is_empty() {
        if set.clock_style != ClockStyle::Plain {
            lines.push(Line::new());
        }
        lines.push(vec![bit(date, look.theme.text)]);
        centred(&mut lines, 0);
    }
    lines
}

/// The time in big letters.
fn time(text: &str, set: &Widgets, look: &Look) -> Vec<Line> {
    match set.clock_style {
        ClockStyle::Hands => return hands(set, look),
        ClockStyle::Binary => return binary(set, look),
        _ => {}
    }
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

/// `size` is how much bigger than normal text it is.
pub fn paint(sheet: &Sheet, config: &Config, size: f32, fonts: &mut Fonts) -> Canvas {
    paint_as(sheet, &config.look, &config.widgets, size, fonts)
}

pub fn paint_as(sheet: &Sheet, look: &Look, set: &Widgets, size: f32, fonts: &mut Fonts) -> Canvas {
    let wide = sheet.lines.iter().map(|l| cols(l)).max().unwrap_or(0).max(if set.frame == WidgetFrame::Frame { text_cols(&sheet.title) + 6 } else { 1 });
    let (w, h) = ((wide + 2) * CW, (sheet.lines.len().max(1) as i32 + 1) * CH);
    let bare = set.frame == WidgetFrame::None;
    let zoom = crate::canvas::zoom() * size;
    let mut c = if bare { Canvas::zoomed(w, h, zoom) } else { frame::sheet_of(look, w, h, zoom) };
    for (row, line) in sheet.lines.iter().enumerate() {
        let (mut x, y) = (CW, CH / 2 + row as i32 * CH);
        // one for all that stand side by side, or they would cover each other
        for side_by_side in line.split(|b| b.text.trim().is_empty()).filter(|_| bare) {
            let Some(first) = side_by_side.first() else { continue };
            let before: i32 = line.iter().take_while(|b| !std::ptr::eq(*b, first)).map(|b| text_cols(&b.text)).sum();
            backing(&mut c, px(x + before * CW, y, cols(side_by_side) * CW, CH), look);
        }
        for bit in line {
            let to = text_cols(&bit.text) * CW;
            if let Some(paper) = bit.paper {
                c.rect(px(x, y, to, CH), paper);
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

/// Where widgets of these sizes go. Those that share a corner stand below each other, and nobody stands in front of another one.
pub fn places(all: &[(Place, (i32, i32))], room: Px, apart: i32) -> Vec<Px> {
    let spot = |place: Place| match place { Place::At(x, y) => (x, y), Place::Off => (0.0, 0.0) };
    let mut out: Vec<Px> = all.iter().enumerate().map(|(i, (place, (w, h)))| {
        let (x, y) = spot(*place);
        // the ones that were dragged somewhere stay there
        let same = |other: &Place| place.named() && other == place;
        let (before, whole) = (
            all[..i].iter().filter(|(p, _)| same(p)).map(|(_, s)| s.1 + apart).sum::<i32>(),
            all.iter().filter(|(p, _)| same(p)).map(|(_, s)| s.1 + apart).sum::<i32>() - apart,
        );
        let high = if place.named() { whole } else { *h };
        let along = |from: i32, room: i32, size: i32, at: f32| from + ((room - size).max(0) as f32 * at / 100.0).round() as i32;
        px(along(room.loc.x, room.size.w, *w, x), along(room.loc.y, room.size.h, high, y) + if place.named() { before } else { 0 }, *w, *h)
    }).collect();
    for i in 1..out.len() {
        let place = all[i].0;
        if !place.named() {
            continue;
        }
        // those from other corners were here first; if there is no room beside them, it stays
        let (up, mut at) = (spot(place).1 > 50.0, out[i]);
        while let Some(other) = (0..i).find(|o| all[*o].0.named() && out[*o].overlaps(at)) {
            at.loc.y = if up { out[other].loc.y - apart.max(1) - at.size.h } else { out[other].loc.y + out[other].size.h + apart.max(1) };
        }
        if at.loc.y >= room.loc.y && at.loc.y + at.size.h <= room.loc.y + room.size.h && !(0..i).any(|o| all[o].0.named() && out[o].overlaps(at)) {
            out[i] = at;
        }
    }
    out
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
    use crate::config::GraphOf;

    #[test]
    fn every_widget_every_look() {
        let mut config = Config::default();
        let (mut stats, player) = (Stats::default(), None);
        for filled in [0, 3, 120] {
            stats.long = (0..filled).map(|i| [i as f32, 100.0, i as f32 * 1e6, 0.0]).collect();
            for (style, size) in ClockStyle::NAMES.iter().zip([1, 2, 3, 4, 1, 4, 2]) {
                config.widgets.clock_style = crate::config::Field::read(style).unwrap();
                config.widgets.clock_size = size;
                config.widgets.graph_size = (10 * size, size);
                config.widgets.graph_of = [GraphOf::Cpu, GraphOf::Memory, GraphOf::Download, GraphOf::Upload][size as usize - 1];
                config.widgets.rune_size = size * 9;
                config.widgets.countdown_to = ["01-01", "2000-01-01", "2900-02-03 04:05", "nonsense"][size as usize - 1].into();
                let tasks = ["# Home", "- [x] a", "b"].map(String::from);
                let facts = Facts { config: &config, stats: &stats, player, notes: &[], art: None, own: &[], tasks: &tasks[..size as usize - 1], timer: &Clockwork::default(), weather: None, now: Default::default() };
                for (key, _, which) in WIDGETS {
                    let sheet = facts.sheet(which);
                    assert!(!sheet.lines.is_empty() && !facts.stamp(which).is_empty() || which == Which::Music || which == Which::Notes || [Which::Picture, Which::Todo, Which::Keys].contains(&which), "{key}");
                    // what can be pressed is where it is written
                    for (row, from, to, _) in &sheet.buttons {
                        let text: Vec<char> = sheet.lines[*row as usize].iter().flat_map(|b| b.text.chars()).collect();
                        assert!(text[*from as usize] == '[' && (text.get(*to as usize - 1) == Some(&']') || *to == WIDE), "{key} {style} {text:?}");
                    }
                    if which == Which::Graph {
                        assert!(sheet.lines[1..=size as usize].iter().all(|l| cols(l) == 10 * size), "{key} {filled}");
                    }
                }
            }
        }
        // every rune has a drawing, and no two days in a row have the same one
        for (rune, ..) in RUNES {
            assert!(crate::text::big_rune(rune, 10).unwrap().iter().flatten().any(|n| *n > 0.8), "{rune}");
        }
        assert_eq!((rune_of("ᛟ").1, rune_of(" ᚠ ").1), ("Othala", "Fehu"));
        assert!(RUNES.iter().any(|r| *r == rune_of("x")));
    }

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
        let all = places(&[(top, (200, 100)), (right, (100, 50)), (top, (400, 100)), (right, (100, 60)), (Place::At(12.5, 30.0), (200, 200))], room, 20);
        assert_eq!(all, [px(410, 40, 200, 100), px(910, 710, 100, 50), px(310, 160, 400, 100), px(910, 780, 100, 60), px(110, 220, 200, 200)]);
        // let go where it is, it stays there
        assert_eq!(place_at(all[4], room), Place::At(12.5, 30.0));
        assert_eq!(place_at(px(20, 55, 200, 100), room), Place::At(0.0, 0.0));
        assert_eq!(place_at(px(-500, 9000, 200, 100), room), Place::At(0.0, 100.0));
        // from other corners: next to each other, as long as there is room
        let (up, middle, down) = (Place::At(100.0, 0.0), Place::At(100.0, 50.0), Place::At(100.0, 100.0));
        let all = places(&[(up, (200, 500)), (middle, (100, 50)), (middle, (100, 60)), (down, (300, 100)), (Place::At(0.0, 100.0), (900, 100))], room, 20);
        assert!((0..5).all(|a| (0..a).all(|b| !all[a].overlaps(all[b]))), "{all:?}");
        assert_eq!((all[1].loc.y, all[4].loc.y), (560, 620), "{all:?}");
        let full = places(&[(up, (200, 700)), (middle, (100, 200))], room, 20);
        assert_eq!(full[1].loc.y, 340);
        // one that is too big for the screen
        assert_eq!(places(&[(right, (5000, 5000))], room, 20), [px(10, 40, 5000, 5000)]);
    }

    #[test]
    fn every_time_can_be_written() {
        let config = Config::default();
        for style in ClockStyle::NAMES {
            for size in 1..=4 {
                let set = Widgets { clock_style: crate::config::Field::read(style).unwrap(), clock_size: size, ..config.widgets.clone() };
                for text in ["00:00", "12:34:56", "09.41", "11:59 PM", "半 7", ""] {
                    let lines = time(text, &set, &config.look);
                    assert!(!lines.is_empty() && lines.iter().all(|l| l.is_empty() || cols(l) == cols(&lines[0])), "{style} {text}");
                }
                // it doesn't get wider or narrower from one minute to the next
                assert_eq!(cols(&time("11:11", &set, &config.look)[0]), cols(&time("20:48", &set, &config.look)[0]));
            }
        }
    }
}
