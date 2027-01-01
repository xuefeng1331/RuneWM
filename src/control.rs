//! The control center: what is switched often, in one place. Tiles, things to pull, the music, what was missed, and a row of buttons.

use crate::{
    canvas::{Canvas, Px, px},
    config::{Field, Look, MenuAt, SavePower, WindowMode},
    display::Night,
    drops::Act,
    input::{Action, Area},
    menu::{Form, Item},
    state::Rune,
    text::{CH, CW, Fonts, Rgb, fit, text_cols},
    theme::{ink, mix},
    ui::BarPart,
};

crate::config::named!(TileStyle { Letters = "letters", Filled = "filled", Plain = "plain" });

/// between two tiles
const GAP: i32 = 8;
/// between the tiles and what is below them
const APART: i32 = 12;
/// of a tile, at its right end: this opens more about it
pub const MORE: i32 = 3 * CW;

/// How it is set up.
#[derive(Clone, Debug, PartialEq)]
pub struct Control {
    /// what is in it, from the top
    pub parts: String,
    pub tiles: String,
    pub sliders: String,
    pub buttons: String,
    pub style: TileStyle,
    /// how many tiles are beside each other
    pub columns: i32,
    pub width: i32,
    /// how many notifications
    pub notes: i32,
    pub title: String,
    pub at: MenuAt,
    pub own: Vec<OwnTile>,
}

/// A tile of the user's own.
#[derive(Clone, Debug, PartialEq)]
pub struct OwnTile {
    pub name: String,
    pub sign: char,
    /// in the words of a shortcut
    pub what: String,
}

impl Default for Control {
    fn default() -> Self {
        Self {
            parts: PARTS.join(" "), tiles: "network bluetooth quiet night awake mode snow windows".into(), sliders: SLIDERS.join(" "),
            buttons: "settings lock power".into(), style: TileStyle::Letters, columns: 2, width: 520, notes: 3,
            title: "Control center".into(), at: MenuAt::Button, own: Vec::new(),
        }
    }
}

pub const PARTS: [&str; 5] = ["tiles", "sliders", "music", "notifications", "buttons"];
pub const SLIDERS: [&str; 3] = ["volume", "mic", "brightness"];
/// Every tile there is. Each can be a button, too.
pub const TILES: [&str; 24] = [
    "network", "bluetooth", "quiet", "night", "awake", "mode", "snow", "windows", "sound", "mic", "saver", "animations", "language", "ime",
    "look", "wallpaper", "screenshot", "color", "overview", "clipboard", "screen", "settings", "lock", "power",
];

/// One more tile of the user's: a name, a letter, and what a shortcut can do.
pub fn own_tile(line: &str) -> Result<OwnTile, String> {
    let mut words = line.splitn(3, char::is_whitespace);
    let (name, sign, what) = (words.next().unwrap_or(""), words.next().unwrap_or(""), words.next().unwrap_or("").trim());
    let mut letters = sign.chars();
    let (Some(sign), None, false) = (letters.next(), letters.next(), what.is_empty()) else {
        return Err(format!("tile needs a name, one letter, and what a key can do, such as Steam ᛋ run steam; got {line:?}"));
    };
    if TILES.contains(&name) {
        return Err(format!("there is a tile called {name:?} already, so yours needs another name"));
    }
    crate::keys::action(what)?;
    Ok(OwnTile { name: name.into(), sign, what: what.into() })
}

/// Whether the control center stays open when this was done, because it can be seen there or done again.
fn stays(action: &Action) -> bool {
    match action {
        Action::Set(..) | Action::Volume(_) | Action::Mute | Action::MuteMic | Action::Player(_) | Action::Language(_) | Action::Awake
            | Action::Wallpaper(_) | Action::Look(_) => true,
        Action::Many(all) => all.iter().all(stays),
        _ => false,
    }
}

/// Where each of them is, from the first line on, and how high all of it is. More tiles beside each other if there is no room.
pub fn lay(items: &[Item], set: &Control, (left, wide): (i32, i32), row: i32, most: i32) -> (Vec<Px>, i32) {
    let few = set.columns.max(1);
    (few..few.max(4)).map(|columns| placed(items, set.style, columns, (left, wide), row)).find(|(_, high)| *high <= most)
        .unwrap_or_else(|| placed(items, set.style, few.max(4), (left, wide), row))
}

fn placed(items: &[Item], style: TileStyle, columns: i32, (left, wide): (i32, i32), row: i32) -> (Vec<Px>, i32) {
    let high = match style { TileStyle::Letters => 4 * CH, TileStyle::Filled => 56, TileStyle::Plain => 48 };
    // frames of letters need whole ones, and have room around them already
    let (gap, letter) = if style == TileStyle::Letters { (0, CW) } else { (GAP, 1) };
    // filled tiles would touch the line below the title
    let (mut out, mut y) = (Vec::new(), if style == TileStyle::Filled { GAP / 2 } else { 0 });
    let kind = |i: &Item| match i.form { Form::Tile(_) => 0, Form::Button => 1, _ => 2 };
    for part in items.chunk_by(|a, b| !b.begins && kind(a) == kind(b)) {
        if part[0].begins && !out.is_empty() {
            y += APART;
        }
        let count = part.len() as i32;
        let (cols, gap, letter, high) = match kind(&part[0]) {
            0 => (columns, gap, letter, high),
            1 => (count, GAP, 1, row.max(CH + 16)),
            _ => (1, 0, 1, row),
        };
        let one = (wide - (cols - 1) * gap) / cols / letter * letter;
        for i in 0..count {
            let (x, line) = (i % cols, i / cols);
            // the last one ends where everything else does
            let x = if x == cols - 1 { left + wide - one } else { left + x * (one + gap) };
            out.push(px(x, y + line * (high + gap), one, high));
        }
        y += (count + cols - 1) / cols * (high + gap) - gap;
    }
    (out, y)
}

/// The next one that way, as the eye sees it; around at the ends.
pub fn next(places: &[Px], at: usize, down: bool, can: impl Fn(usize) -> bool) -> Option<usize> {
    let from = places.get(at)?;
    let middle = |r: &Px| r.loc.x + r.size.w / 2;
    let ahead = |r: &Px| if down { r.loc.y - from.loc.y } else { from.loc.y - r.loc.y };
    let all = || places.iter().enumerate().filter(|(i, r)| can(*i) && r.loc.y != from.loc.y);
    let line = all().map(|(_, r)| ahead(r)).filter(|d| *d > 0).min().or_else(|| all().map(|(_, r)| ahead(r)).min())?;
    all().filter(|(_, r)| ahead(r) == line).min_by_key(|(_, r)| (middle(r) - middle(from)).abs()).map(|(i, _)| i)
}

impl Item {
    /// Only what it does.
    fn into_button(mut self) -> Self {
        (self.form, self.note, self.more) = (Form::Button, String::new(), None);
        self
    }

    /// A press on its end, or with the other button, shows this.
    fn with_more(mut self, part: BarPart) -> Self {
        self.more = Some(Act::Into(part));
        self
    }
}

fn on_off(on: bool) -> &'static str {
    if on { "on" } else { "off" }
}

impl Rune {
    /// The menu, with as many notifications as there is room for.
    pub fn control_items(&self) -> (String, Vec<Item>) {
        let set = &self.config.look.lists.control;
        let rim = crate::frame::rim(&self.config.look);
        // the title and the space around it
        let most = self.menu_room().size.h - 2 * rim.1 - 4 * CH;
        let title = crate::stats::filled(&set.title);
        for notes in (0..=set.notes).rev() {
            let items = self.control_with(notes as usize);
            if notes == 0 || lay(&items, set, (0, set.width), self.config.look.lists.row, most).1 <= most {
                return (title, items);
            }
        }
        (title, Vec::new())
    }

    fn control_with(&self, notes: usize) -> Vec<Item> {
        let set = &self.config.look.lists.control;
        let mut out: Vec<Item> = Vec::new();
        for part in set.parts.split_whitespace() {
            let mut new: Vec<Item> = match part {
                "tiles" => set.tiles.split_whitespace().filter_map(|t| self.knob(t)).collect(),
                "sliders" => set.sliders.split_whitespace().filter_map(|t| self.pulled(t)).collect(),
                "music" => self.control_music(),
                "notifications" => self.control_notes(notes),
                // only what it does; how things are is for the tiles
                _ => set.buttons.split_whitespace().filter_map(|t| self.knob(t)).map(Item::into_button).collect(),
            };
            if let Some(first) = new.first_mut() {
                first.begins = true;
            }
            out.extend(new);
        }
        if out.is_empty() {
            out.push(Item::act(Form::Line, '\u{f0493}', "Choose what is in here", "", Act::Page("Control center")));
        }
        out
    }

    fn pulled(&self, name: &str) -> Option<Item> {
        let sound = &self.ui.stats.sound;
        let slide = |all: &[crate::sound::Device], label: &str, icons: [char; 2]| {
            let d = all.iter().find(|d| d.on)?;
            Some(Item::act(Form::Slide(d.volume.min(100) as i32), icons[d.muted as usize], label, if d.muted { "mute" } else { "" }, Act::Volume(d.id, 0)))
        };
        match name {
            "volume" => slide(&sound.speakers, "Volume", ['\u{f057e}', '\u{f075f}']),
            "mic" => slide(&sound.microphones, "Microphone", ['\u{f036c}', '\u{f036d}']),
            _ => self.ui.stats.light.map(|now| Item::act(Form::Slide(now), '\u{f00df}', "Brightness", "", Act::Light(0))),
        }
    }

    fn control_music(&self) -> Vec<Item> {
        let Some(p) = &self.player else { return Vec::new() };
        let button = |icon, label, what| Item::act(Form::Button, icon, label, "", Act::Play(what));
        vec![
            Item::text('\u{f075a}', if p.artist.is_empty() { p.app.clone() } else { p.artist.clone() }, p.title.clone()),
            button('\u{f04ae}', "Previous", "Previous"),
            if p.plays { button('\u{f03e4}', "Pause", "PlayPause") } else { button('\u{f040a}', "Play", "PlayPause") },
            button('\u{f04ad}', "Next", "Next"),
        ]
    }

    fn control_notes(&self, most: usize) -> Vec<Item> {
        if self.past.is_empty() {
            return vec![Item::text('\u{f009a}', "Notifications", "all quiet")];
        }
        let mut out: Vec<Item> = self.past.iter().rev().take(most).map(|p| {
            Item::act(Form::Line, '\u{f009a}', if p.summary.is_empty() { &p.app } else { &p.summary }.clone(), p.when.clone(), Act::Seen(p.stamp))
        }).collect();
        let all = match self.past.len() { 1 => "1 notification".into(), n => format!("All {n} notifications") };
        if self.past.len() > most {
            out.push(Item::act(Form::Line, ' ', all, "more", Act::Into(BarPart::Notifications)));
        }
        out
    }

    /// One of the tiles. Nothing if this computer has nothing for it.
    pub fn knob(&self, name: &str) -> Option<Item> {
        let (c, stats) = (&self.config, &self.ui.stats);
        let tile = |form, icon, label: &str, note: &str, act| Some(Item::act(form, icon, label, note, act));
        let set = |key: &'static str, on: bool, icon, label: &str| tile(Form::Tile(Some(on)), icon, label, on_off(on), Act::Set(key, on_off(!on).into()));
        // what only does something
        let does = |icon, label: &str, note: &str, what: &str| tile(Form::Tile(None), icon, label, note, Act::Deed(what.into()));
        match name {
            "network" => match (self.net.wifi, self.net.cables.first()) {
                (Some(on), _) => {
                    let spot = self.net.spots.iter().find(|s| s.on);
                    let note = match spot { _ if !on => "off", Some(_) if self.net.joining => "connecting", Some(s) => s.name.as_str(), None => "not connected" };
                    tile(Form::Tile(Some(on)), spot.map_or('\u{f0928}', |s| crate::net::bars(s.strength)), "Wi-Fi", note, Act::Wifi(!on)).map(|i| i.with_more(BarPart::Network))
                }
                (None, Some((_, on))) => {
                    let note = match () { _ if !on => "not connected", _ if self.net.stuck => "no internet", _ => "connected" };
                    tile(Form::Tile(Some(*on)), '\u{f0200}', "Cable", note, Act::Into(BarPart::Network))
                }
                _ => None,
            },
            "bluetooth" => {
                let (on, with) = self.ui.signs.blue.as_ref()?;
                let note = if with.is_empty() { on_off(*on) } else { with };
                tile(Form::Tile(Some(*on)), if *on { '\u{f00af}' } else { '\u{f00b2}' }, "Bluetooth", note, Act::Bluetooth(!on)).map(|i| i.with_more(BarPart::Bluetooth))
            }
            "quiet" => set("quiet", c.quiet, '\u{f009b}', "Do not disturb").map(|i| i.with_more(BarPart::Notifications)),
            "night" => {
                let on = c.screen.night != Night::Off;
                let note = if let Night::Between(..) = c.screen.night { c.value("night") } else { on_off(on).into() };
                tile(Form::Tile(Some(on)), '\u{f00df}', "Night light", &note, Act::Night)
            }
            "awake" => tile(Form::Tile(Some(self.stay_awake)), '\u{f0954}', "Stay awake", on_off(self.stay_awake), Act::Deed("awake".into())),
            "mode" => {
                let all = &self.profiles.all;
                let at = all.iter().position(|p| *p == self.profiles.now)?;
                tile(Form::Tile(None), '\u{f04c5}', "Power mode", &crate::profiles::says(&all[at]), Act::Profile(all[(at + 1) % all.len()].clone()))
            }
            "snow" => set("snow", c.look.snow, '\u{f0717}', "Snow"),
            "animations" => set("animations", c.look.animations, '\u{f070e}', "Animations"),
            "windows" => {
                let free = c.window_mode == WindowMode::Free;
                tile(Form::Tile(None), if free { '\u{f05b2}' } else { '\u{f0574}' }, "Window mode", if free { "free" } else { "tiles" }, Act::Set("window_mode", if free { "tiles" } else { "free" }.into()))
            }
            "sound" => {
                let (now, muted) = stats.volume()?;
                tile(Form::Tile(Some(!muted)), if muted { '\u{f075f}' } else { '\u{f057e}' }, "Sound", &if muted { "muted".into() } else { format!("{now}%") }, Act::Deed("mute".into()))
                    .map(|i| i.with_more(BarPart::Volume))
            }
            "mic" => {
                let (now, muted) = stats.mic()?;
                tile(Form::Tile(Some(!muted)), if muted { '\u{f036d}' } else { '\u{f036c}' }, "Microphone", &if muted { "muted".into() } else { format!("{now}%") }, Act::Deed("mic".into()))
                    .map(|i| i.with_more(BarPart::Mic))
            }
            "saver" => {
                let now = c.screen.save_power;
                let next = if now == SavePower::Always { SavePower::Battery } else { SavePower::Always };
                tile(Form::Tile(Some(now == SavePower::Always)), '\u{f0079}', "Save power", if now == SavePower::Battery { "on battery" } else { now.name() }, Act::Set("save_power", next.text()))
            }
            "language" if c.keyboard.contains(',') => does('\u{f030c}', "Keyboard layout", &self.ui.language, "language next"),
            "ime" => {
                let now = self.methods.all.iter().find(|m| m.id == self.methods.now).filter(|_| self.methods.all.len() > 1)?;
                tile(Form::Tile(None), '\u{f05ca}', "Input method", &now.name, Act::Into(BarPart::Ime))
            }
            "look" => does('\u{f0068}', "Next look", "", "look next"),
            "wallpaper" if !c.paper_folder.is_empty() => does('\u{f0e09}', "Next wallpaper", "", "wallpaper"),
            "screenshot" => does('\u{f02e9}', "Screenshot", "", "screenshot"),
            "color" => does('\u{f03d8}', "Color picker", "", "pick color"),
            "overview" => does('\u{f0570}', "Overview", "", "overview"),
            "clipboard" if c.look.lists.clips > 0 => does('\u{f014c}', "Clipboard", "", "clipboard"),
            "screen" => does('\u{f0d90}', "Screen off", "", "screen off"),
            "settings" => does('\u{f0493}', "Settings", "", "settings"),
            "lock" => does('\u{f033e}', "Lock", "", "lock"),
            "power" => does('\u{f0425}', "Power", "", "power"),
            _ => {
                let own = c.look.lists.control.own.iter().find(|o| o.name == name)?;
                // something that is on or off shows which one it is
                let on = match crate::keys::action(&own.what) {
                    Ok(Action::Set(key, _)) => match c.value(&key).as_str() { "on" => Some(true), "off" => Some(false), _ => None },
                    Ok(Action::Awake) => Some(self.stay_awake),
                    _ => None,
                };
                tile(Form::Tile(on), own.sign, &own.name.replace('_', " "), on.map_or("", on_off), Act::Deed(own.what.clone()))
            }
        }
    }

    /// Does what a shortcut could do, from a tile.
    pub fn do_deed(&mut self, what: &str) {
        let Ok(action) = crate::keys::action(what) else { return };
        if !stays(&action) {
            self.close_menu();
            self.leave_bar();
        }
        // the menu shouldn't be in the picture
        if let Action::Screenshot(Area::Screen | Area::Window) = action {
            self.ui.menu_gone = None;
        }
        self.run(action);
    }

    /// The night light on or off. Hours that somebody chose come back.
    pub fn flip_night(&mut self) {
        let now = self.config.screen.night;
        let next = match (now, self.night_was.take()) {
            (Night::Off, was) => was.unwrap_or("on".into()),
            (Night::Between(..), _) => {
                self.night_was = Some(self.config.value("night"));
                "off".into()
            }
            _ => "off".into(),
        };
        self.change("night", &next);
    }

    /// Nothing locks, and the screen stays on, until this is switched off again.
    pub fn toggle_awake(&mut self) {
        self.stay_awake = !self.stay_awake;
        self.check_awake();
        self.queue_redraw();
    }
}

/// Whether its name fits beside the icon of a button.
pub fn named(item: &Item, wide: i32) -> bool {
    text_cols(&item.label) * CW + 28 + CW <= wide
}

/// What is behind the words of a tile or a button.
pub fn paint_back(c: &mut Canvas, fonts: &mut Fonts, item: &Item, r: Px, radius: i32, look: &Look) {
    let (t, style) = (&look.theme, look.lists.control.style);
    let on = item.form == Form::Tile(Some(true));
    match style {
        TileStyle::Letters if matches!(item.form, Form::Tile(_)) => {
            let front = if on { t.accent } else { t.line };
            let (cols, rows) = (r.size.w / CW, r.size.h / CH);
            let middle = |ch: char| ch.to_string().repeat((cols - 2).max(0) as usize);
            c.text(fonts, r.loc.x, r.loc.y, &format!("┌{}┐", middle('─')), front, on);
            for row in 1..rows - 1 {
                c.text(fonts, r.loc.x, r.loc.y + row * CH, "│", front, on);
                c.text(fonts, r.loc.x + r.size.w - CW, r.loc.y + row * CH, "│", front, on);
            }
            c.text(fonts, r.loc.x, r.loc.y + (rows - 1) * CH, &format!("└{}┘", middle('─')), front, on);
        }
        TileStyle::Filled | TileStyle::Letters => c.round(r, radius, if on { t.accent } else { t.raised }),
        TileStyle::Plain => {}
    }
}

/// The words of a tile or a button. `marked` is the one that Enter would take; `named` is for buttons.
pub fn paint(c: &mut Canvas, fonts: &mut Fonts, item: &Item, r: Px, (marked, named): (bool, bool), look: &Look) {
    let (t, style) = (&look.theme, look.lists.control.style);
    let middle = r.loc.y + r.size.h / 2;
    if item.form == Form::Button {
        let front = if marked { t.text } else { mix(t.text, t.dim, 0.3) };
        let wide = text_cols(&item.label) * CW;
        let x = r.loc.x + (r.size.w - if named { wide + 28 } else { 18 }) / 2;
        c.icon(fonts, item.icon, (x + 9, middle), 18, t.accent);
        if named {
            c.text(fonts, x + 28, middle - CH / 2, &item.label, front, marked);
        }
        return;
    }
    let on = item.form == Form::Tile(Some(true));
    let filled = on && style == TileStyle::Filled;
    let front = if filled { ink(t.accent) } else if on || marked || item.form == Form::Tile(None) { t.text } else { mix(t.text, t.dim, 0.5) };
    let hue = |lit: Rgb, not: Rgb| if filled { ink(t.accent) } else if on || item.form == Form::Tile(None) { lit } else { not };
    let edge = if style == TileStyle::Letters { 2 * CW } else { 14 };
    let (left, end) = (r.loc.x + edge, r.loc.x + r.size.w - edge - if item.more.is_some() { MORE - CW } else { 0 });
    c.icon(fonts, item.icon, (left + 10, middle), 20, hue(t.accent, t.dim));
    let (from, room) = (left + 32, (end - left - 32) / CW);
    let label = fit(&item.label, room);
    if item.note.is_empty() {
        c.text(fonts, from, middle - CH / 2, &label, front, on);
    } else {
        c.text(fonts, from, middle - CH, &label, front, on);
        c.text(fonts, from, middle, &fit(&item.note, room), hue(t.accent, t.dim), false);
    }
    if item.more.is_some() {
        c.text(fonts, r.loc.x + r.size.w - edge - CW, middle - CH / 2, "›", if marked { front } else { hue(t.dim, t.dim) }, true);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(form: Form, begins: bool) -> Item {
        let mut item = Item::act(form, ' ', "x", "", Act::Nothing);
        item.begins = begins;
        item
    }

    /// Tiles beside each other, everything else below, nothing on top of anything.
    #[test]
    fn places() {
        let tile = |begins| item(Form::Tile(None), begins);
        let mut all = vec![tile(true), tile(false), tile(false), item(Form::Slide(3), true), item(Form::Slide(4), false)];
        all.extend([item(Form::Text, true), item(Form::Button, false), item(Form::Button, false), item(Form::Button, false), item(Form::Button, true), item(Form::Button, false)]);
        for style in [TileStyle::Letters, TileStyle::Filled, TileStyle::Plain] {
            let set = Control { style, ..Default::default() };
            let (r, high) = lay(&all, &set, (8, 460), 34, 2000);
            assert_eq!(r.len(), all.len());
            assert!(r[0].loc.y == r[1].loc.y && r[2].loc.y > r[0].loc.y && r[3].size.w >= 450 && r[4].loc.y > r[3].loc.y);
            assert!(r[6].loc.y == r[8].loc.y && r[9].loc.y > r[8].loc.y, "the buttons of the music are a row of their own");
            assert!(r.iter().all(|r| r.loc.x >= 8 && r.loc.x + r.size.w <= 468 && r.loc.y + r.size.h <= high));
            for (i, a) in r.iter().enumerate() {
                assert!(r[i + 1..].iter().all(|b| a.intersection(*b).is_none_or(|x| x.size.w == 0 || x.size.h == 0)), "{style:?}");
            }
            // less room means more beside each other
            assert!(lay(&all, &set, (8, 460), 34, high - 1).1 < high);
        }
    }

    #[test]
    fn arrows() {
        let tile = |begins| item(Form::Tile(None), begins);
        let all = [tile(true), tile(false), tile(false), item(Form::Slide(3), true), item(Form::Button, true), item(Form::Button, false), item(Form::Button, false)];
        let (r, _) = lay(&all, &Control::default(), (0, 480), 34, 2000);
        let go = |at, down| next(&r, at, down, |_| true).unwrap();
        assert_eq!([go(0, true), go(1, true), go(2, true), go(3, true), go(5, true), go(6, true)], [2, 2, 3, 5, 0, 1]);
        assert_eq!([go(0, false), go(3, false), go(4, false)], [4, 2, 3]);
        assert_eq!(next(&r, 2, true, |i| i != 3), Some(4), "what can only be read is passed by");
    }

    #[test]
    fn your_own() {
        assert_eq!(own_tile("My_games ᛋ run steam -silent"), Ok(OwnTile { name: "My_games".into(), sign: 'ᛋ', what: "run steam -silent".into() }));
        for bad in ["", "Steam", "Steam ᛋ", "Steam ᛋᛋ run steam", "Steam ᛋ dance", "snow ᛋ run steam"] {
            assert!(own_tile(bad).is_err(), "{bad}");
        }
        assert!(stays(&crate::keys::action("set snow toggle then mute").unwrap()) && !stays(&crate::keys::action("mute then apps").unwrap()));
    }
}
