//! What is in the menus of the bar, and what happens when something in them is chosen.

use crate::{
    apps::in_path,
    bar::rate,
    blue,
    config::Place,
    desk::word,
    files::{self, File, Job},
    ime,
    input::Action,
    menu::{Form, Item, Kind},
    net, players,
    share::What,
    shell::WORKSPACES,
    stats::clock,
    state::Rune,
    text::fit,
    ui::BarPart,
    widgets::{WIDGETS, Which},
};

/// Nothing in an open list moves away from under the pointer: what was there stays in its place, and what is new comes after it.
pub fn keep_order<T, K: PartialEq>(new: &mut [T], old: &[T], who: impl Fn(&T) -> K) {
    new.sort_by_key(|n| old.iter().position(|o| who(o) == who(n)).unwrap_or(usize::MAX));
}

#[derive(Clone, PartialEq, Debug)]
pub enum Act {
    Nothing,
    /// one of the apps that see something, or all of them
    StopSharing(Option<u64>),
    /// whether the app that asks gets the same again next time
    KeepShare,
    /// of a speaker, a microphone or an app, in percent
    Volume(u32, i32),
    Mute(u32),
    /// a speaker or microphone
    Use(u32),
    Light(i32),
    /// a page of the settings
    Page(&'static str),
    Set(&'static str, String),
    Run(String),
    Play(&'static str),
    Method(String),
    /// a part of the menu of an icon
    TrayPart(u32, i32),
    TrayChoose(u32, i32),
    Wifi(bool),
    /// a network with this name
    Join(String),
    Password(String, String),
    Leave(String),
    Vpn(String),
    ForgetSpot(String),
    /// shows what can be forgotten, or goes back
    Forgetting(bool),
    Bluetooth(bool),
    /// a Bluetooth device, by its place
    Connect(blue::Thing),
    ForgetThing(blue::Thing),
    Answer(bool),
    /// something in the list of notifications
    Seen(u64),
    ClearSeen,
    /// that many months on
    Month(i32),
    Desk(Do),
    /// the menu of another part, at the same place, and from there back again
    Into(BarPart),
    /// in the words of a shortcut
    Deed(String),
    /// the night light, on or off
    Night,
    /// a power mode
    Profile(String),
    /// something in the dock: another window of it, whether it stays there, and none of its windows
    Start(u64),
    Keep(u64),
    CloseAll(u64),
    /// something with this window
    Win(u64, Action),
    /// how much can be seen through it
    See(u64, i32),
}

/// What can be done with the desktop, and with the icons that are picked.
#[derive(Clone, PartialEq, Debug)]
pub enum Do {
    Page(Page),
    Open,
    /// with an app, by its place in the list
    With(usize),
    Show,
    Rename(String),
    /// a line of the list is done, or isn't: its place, and all of it
    Tick(usize, String),
    /// what a widget needs to know, and the answer
    Ask(Which),
    Tell(Which, String),
    Sweep,
    /// starts the timer or stops it, and winds it up again
    Timer,
    Wind,
    Trash,
    EmptyTrash,
    Allow,
    Copy,
    Paste,
    NewFolder,
    NewText,
    Wallpaper,
    NextWallpaper,
    Terminal,
    Widget(crate::widgets::Which, bool),
}

/// What a menu of the desktop shows.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Page { #[default] Main, Order, With, Rename, Empty, Widgets, Send, Quit, Ask }

impl Act {
    /// The same for something that was pulled to `to` percent.
    pub fn at(&self, to: i32) -> Self {
        match self {
            Self::Volume(id, _) => Self::Volume(*id, to),
            Self::Light(_) => Self::Light(to.max(10)),
            Self::See(id, _) => Self::See(*id, to.max(20)),
            act => act.clone(),
        }
    }

    /// The same with what was typed.
    pub fn with(&self, text: &str) -> Self {
        match self {
            Self::Password(name, _) => Self::Password(name.clone(), text.into()),
            Self::Desk(Do::Rename(_)) => Self::Desk(Do::Rename(text.into())),
            Self::Desk(Do::Tell(which, _)) => Self::Desk(Do::Tell(*which, text.into())),
            act => act.clone(),
        }
    }

    /// What the icon in front of something to pull does.
    pub fn other(&self) -> Option<Self> {
        match self {
            Self::Volume(id, _) => Some(Self::Mute(*id)),
            _ => None,
        }
    }
}

fn line(icon: char, label: impl Into<String>, note: impl Into<String>, act: Act) -> Item {
    Item::act(Form::Line, icon, label, note, act)
}

/// `on` or `off`
trait ToWord { fn to_word(self) -> String; }
impl ToWord for bool {
    fn to_word(self) -> String { if self { "on" } else { "off" }.into() }
}

fn widget_icon(which: Which) -> char {
    match which {
        Which::Clock => '\u{f0954}',
        Which::Calendar => '\u{f00ed}',
        Which::System => '\u{f0ee0}',
        Which::Music => '\u{f075a}',
        Which::Notes => '\u{f039a}',
        Which::Picture => '\u{f02e9}',
        Which::Rune => '\u{f01c8}',
        Which::Pc => '\u{f0379}',
        Which::Graph => '\u{f012a}',
        Which::Countdown => '\u{f051f}',
        Which::Todo => '\u{f012c}',
        Which::Timer => '\u{f13ab}',
        Which::Weather => '\u{f0590}',
        Which::Keys => '\u{f0634}',
        Which::Own(_) => '\u{f018d}',
    }
}

fn switch(icon: char, label: &str, on: bool, act: Act) -> Item {
    Item::act(Form::Switch(on), icon, label, "", act)
}

/// What a menu of the bar has open in itself.
#[derive(Default)]
pub struct Opened {
    pub forgetting: bool,
    /// the network that waits for its password
    pub spot: Option<String>,
    /// months from now
    pub month: i32,
    pub page: Page,
    /// it was opened from the control center
    pub back: bool,
    /// what a file can be opened with
    pub apps: Vec<crate::apps::App>,
}

impl Rune {
    pub fn drop_items(&self, part: BarPart) -> (String, Vec<Item>) {
        let (title, mut items) = self.part_items(part);
        if self.opened.back {
            items.push(line('\u{f0141}', "Control center", "back", Act::Into(BarPart::Control)));
        }
        (title, items)
    }

    fn part_items(&self, part: BarPart) -> (String, Vec<Item>) {
        match part {
            BarPart::Control => self.control_items(),
            BarPart::Desktop => self.desktop_items(),
            BarPart::Icon => self.icon_items(),
            BarPart::Dock(id) => self.dock_items(id),
            BarPart::Widget(which) => self.widget_items(which),
            BarPart::Window(id) | BarPart::Title(id) => self.window_items(id),
            BarPart::Sharing => ("Who can see your screen".into(), self.sharing_items()),
            BarPart::Volume | BarPart::Mic => ("Sound".into(), self.sound_items()),
            BarPart::Brightness => ("Brightness".into(), vec![Item::act(Form::Slide(self.ui.stats.light.unwrap_or(100)), '\u{f00df}', "Screen", "", Act::Light(0))]),
            BarPart::Network => ("Network".into(), self.network_items()),
            BarPart::Bluetooth => ("Bluetooth".into(), self.bluetooth_items()),
            BarPart::Notifications => ("Notifications".into(), self.seen_items()),
            BarPart::Clock => self.calendar_items(),
            BarPart::System => ("Your computer".into(), self.system_items()),
            BarPart::Media => self.media_items(),
            BarPart::Ime => {
                let mut out: Vec<Item> = self.methods.all.iter().map(|m| {
                    line(' ', m.name.clone(), if m.id == self.methods.now { "in use" } else { "" }, Act::Method(m.id.clone()))
                }).collect();
                if in_path("fcitx5-configtool") {
                    out.push(line('\u{f0493}', "Set up", "", Act::Run("fcitx5-configtool".into())));
                }
                ("Input method".into(), out)
            }
            BarPart::Tray(id) => self.tray_items(id),
            _ => Default::default(),
        }
    }

    /// Everything that can be done with a window. Nothing once it is gone, and then the menu goes, too.
    fn window_items(&self, id: u64) -> (String, Vec<Item>) {
        let Some(win) = self.wm.get(id) else { return Default::default() };
        let does = |icon, label: &str, note: &str, action| line(icon, label, note, Act::Win(id, action));
        let title = crate::text::fit(&win.name(&self.config.look), 34);
        if self.opened.page == Page::Send {
            let mut out: Vec<Item> = (0..WORKSPACES).map(|ws| {
                let many = self.wm.wins.iter().filter(|w| w.ws == ws && w.bare.is_none()).count();
                let note = match many { _ if ws == win.ws => "it is here".into(), 0 => String::new(), 1 => "1 window".into(), n => format!("{n} windows") };
                does(' ', &format!("Workspace {}", ws + 1), &note, Action::Send { ws, follow: false })
            }).collect();
            out.push(line('\u{f0141}', "Back", "", Act::Desk(Do::Page(Page::Main))));
            return (title, out);
        }
        if self.opened.page == Page::Quit {
            return ("What isn't saved there is lost".into(), vec![
                line('\u{f0156}', "Leave it open", "", Act::Desk(Do::Page(Page::Main))),
                does('\u{f068c}', "Force it to quit", "", Action::Kill),
            ]);
        }
        let mut out = Vec::new();
        if win.minimized {
            out.push(does('\u{f05b2}', "Bring it back", "", Action::Show(id)));
        } else {
            out.push(does('\u{f05b0}', "Hide", "", Action::Minimize));
            if crate::shell::fixed_size(&win.window).is_none() {
                out.push(does('\u{f05af}', if win.maximized { "Smaller again" } else { "As big as possible" }, "", Action::Maximize));
            }
            out.push(does('\u{f0293}', if win.fullscreen { "Leave fullscreen" } else { "Fullscreen" }, "", Action::Fullscreen));
            if self.config.window_mode == crate::config::WindowMode::Tiles && win.pocket.is_none() {
                out.push(switch('\u{f0e4c}', "Floats over the tiles", win.floating, Act::Win(id, Action::Float)));
            }
            out.push(switch('\u{f0403}', "Always on top", win.top, Act::Win(id, Action::Top)));
        }
        out.push(line('\u{f0735}', "To another workspace", "more", Act::Desk(Do::Page(Page::Send))));
        out.push(Item::act(Form::Slide(self.opacity_of(id)), '\u{f05cc}', "Opacity", "", Act::See(id, 100)));
        out.push(does('\u{f0156}', "Close", "", Action::Close));
        out.push(line('\u{f068c}', "Force it to quit", "more", Act::Desk(Do::Page(Page::Quit))));
        (title, out)
    }

    /// Does something with a window, wherever it is; never with another one.
    pub fn with_window(&mut self, id: u64, action: Action) {
        match action {
            _ if self.wm.get(id).is_none() => {}
            Action::Close => self.close(id),
            Action::Kill => self.kill(id),
            Action::Send { ws, follow } => self.send_to(id, ws, follow),
            action => {
                self.show(id);
                if self.wm.front() == Some(id) {
                    self.run(action);
                }
            }
        }
    }

    fn sharing_items(&self) -> Vec<Item> {
        let all = self.shared();
        let mut out = Vec::new();
        for (app, what, _) in &all {
            let what = match what {
                What::Screen => "the whole screen".into(),
                What::Window(id) => self.wm.get(*id).map_or("a window".into(), |w| w.name(&self.config.look)),
            };
            out.push(Item::text('\u{f0118}', app.clone(), what));
        }
        for (app, _, id) in &all {
            out.push(line('\u{f04db}', if all.len() == 1 { "Stop sharing".into() } else { format!("Stop {app}") }, "", Act::StopSharing(Some(*id))));
        }
        if all.len() > 1 {
            out.push(line('\u{f04db}', "Stop all of them", "", Act::StopSharing(None)));
        }
        out
    }

    fn sound_items(&self) -> Vec<Item> {
        let sound = &self.ui.stats.sound;
        let mut out = Vec::new();
        let slide = |id: u32, name: &str, volume: u32, muted: bool, icons: [char; 2]| {
            Item::act(Form::Slide(volume.min(100) as i32), icons[muted as usize], name, if muted { "mute" } else { "" }, Act::Volume(id, 0))
        };
        for (head, all, icons) in [("Speakers", &sound.speakers, ['\u{f057e}', '\u{f075f}']), ("Microphone", &sound.microphones, ['\u{f036c}', '\u{f036d}'])] {
            if all.is_empty() {
                continue;
            }
            out.push(Item::head(head));
            out.extend(all.iter().find(|d| d.on).map(|d| slide(d.id, "Volume", d.volume, d.muted, icons)));
            // with only one there is nothing to choose
            for d in all.iter().filter(|_| all.len() > 1) {
                out.push(line(' ', d.name.clone(), if d.on { "in use" } else { "" }, Act::Use(d.id)));
            }
        }
        for (head, listens, icons) in [("Apps that play", false, ['\u{f075a}', '\u{f075f}']), ("Apps that listen", true, ['\u{f036c}', '\u{f036d}'])] {
            let all: Vec<_> = sound.apps.iter().filter(|a| a.listens == listens).collect();
            if !all.is_empty() {
                out.push(Item::head(head));
                out.extend(all.into_iter().map(|a| slide(a.id, &a.name, a.volume, a.muted, icons)));
            }
        }
        if out.is_empty() {
            out.push(Item::text('\u{f075f}', "No speakers and no microphone", ""));
        }
        out.push(line('\u{f0493}', "Sound settings", "", Act::Page("Sound")));
        out
    }

    fn network_items(&self) -> Vec<Item> {
        let net = &self.net;
        let mut out = Vec::new();
        for (name, on) in &net.cables {
            out.push(Item::text('\u{f0200}', format!("Cable {name}"), if *on { if net.stuck { "no internet" } else { "connected" } } else { "not connected" }));
        }
        if let Some(on) = net.wifi {
            out.push(switch('\u{f0928}', "Wi-Fi", on, Act::Wifi(!on)));
            for spot in &net.spots {
                let name = spot.name.clone();
                if self.opened.forgetting {
                    if spot.known.is_some() {
                        out.push(line('\u{f0a7a}', format!("Forget {name}"), "", Act::ForgetSpot(name)));
                    }
                    continue;
                }
                let note = match () {
                    _ if spot.on && net.joining => "connecting",
                    _ if spot.on && net.stuck => "no internet",
                    _ if spot.on => "connected",
                    _ if spot.known.is_some() => "saved",
                    _ if spot.locked => "locked",
                    _ => "open",
                };
                out.push(line(net::bars(spot.strength), name.clone(), note, if spot.on { Act::Leave(name.clone()) } else { Act::Join(name.clone()) }));
                if self.opened.spot.as_ref() == Some(&name) {
                    out.push(Item::act(Form::Secret, '\u{f033e}', "Password", "", Act::Password(name, String::new())));
                }
            }
            if on && net.spots.is_empty() {
                out.push(Item::text(' ', "Looking for networks…", ""));
            }
        }
        if !net.vpns.is_empty() && !self.opened.forgetting {
            out.push(Item::head("VPN"));
            out.extend(net.vpns.iter().map(|v| switch('\u{f0582}', &v.name, v.on, Act::Vpn(v.name.clone()))));
        }
        if net.spots.iter().any(|s| s.known.is_some()) || self.opened.forgetting {
            let on = self.opened.forgetting;
            out.push(line('\u{f0a7a}', if on { "Back" } else { "Forget a network" }, "", Act::Forgetting(!on)));
        }
        if let Some(run) = self.first_of(&["nm-connection-editor", "nmtui"]) {
            out.push(line('\u{f0493}', "More network settings", "", Act::Run(run)));
        }
        out
    }

    fn bluetooth_items(&self) -> Vec<Item> {
        let blue = &self.blue;
        let mut out = vec![switch('\u{f00af}', "Bluetooth", blue.on, Act::Bluetooth(!blue.on))];
        if let Some(q) = &self.question {
            out.push(Item::head(&q.says));
            if q.answer.is_some() {
                out.extend([line('\u{f012c}', "Yes, it's the same", "", Act::Answer(true)), line('\u{f0156}', "No", "", Act::Answer(false))]);
            }
        }
        if !blue.on {
            return out;
        }
        let mut near = false;
        for t in &blue.things {
            if self.opened.forgetting {
                if t.known {
                    out.push(line('\u{f0a7a}', format!("Forget {}", t.name), "", Act::ForgetThing(t.clone())));
                }
                continue;
            }
            if !t.known && !near {
                near = true;
                out.push(Item::head("Near you"));
            }
            let note = match (t.on, t.battery) {
                (true, Some(percent)) => format!("connected {percent}%"),
                (true, None) => "connected".into(),
                _ => String::new(),
            };
            out.push(line(t.icon(), t.name.clone(), note, Act::Connect(t.clone())));
        }
        if blue.finding && !near && !self.opened.forgetting {
            out.push(Item::text(' ', "Looking for devices…", ""));
        }
        if blue.things.iter().any(|t| t.known) || self.opened.forgetting {
            let on = self.opened.forgetting;
            out.push(line('\u{f0a7a}', if on { "Back" } else { "Forget a device" }, "", Act::Forgetting(!on)));
        }
        out
    }

    fn seen_items(&self) -> Vec<Item> {
        let quiet = self.config.quiet;
        let mut out = vec![switch('\u{f009b}', "Do not disturb", quiet, Act::Set("quiet", if quiet { "off" } else { "on" }.into()))];
        for past in self.past.iter().rev() {
            let title = if past.summary.is_empty() { &past.app } else { &past.summary };
            out.push(line('\u{f009a}', title.clone(), past.when.clone(), Act::Seen(past.stamp)));
            out.extend(crate::notes::wrap(&past.body, 40).into_iter().take(2).map(|text| Item::text(' ', text, "")));
        }
        if self.past.is_empty() {
            out.push(Item::text(' ', "All quiet", ""));
        } else {
            out.push(line('\u{f0a7a}', "Clear all", "", Act::ClearSeen));
        }
        out
    }

    fn calendar_items(&self) -> (String, Vec<Item>) {
        let (title, weeks) = crate::stats::month(self.opened.month, self.config.sunday);
        let mut out: Vec<Item> = weeks.into_iter().map(|(text, today)| Item::act(Form::Week(today), ' ', text, "", Act::Nothing)).collect();
        out.push(line('\u{f0142}', "Next month", "", Act::Month(1)));
        out.push(line('\u{f0141}', "Month before", "", Act::Month(-1)));
        if self.opened.month != 0 {
            out.push(line('\u{f00ed}', "Today", "", Act::Month(-self.opened.month)));
        }
        (title, out)
    }

    fn system_items(&self) -> Vec<Item> {
        let s = &self.ui.stats;
        let gb = |bytes: u64| format!("{:.0}", bytes as f64 / 1e9);
        let mut out = vec![
            Item::text('\u{f0ee0}', "Processor", format!("{}%", s.cpu.back().unwrap_or(&0))),
            Item::text('\u{efc5}', "Memory", format!("{:.1} of {:.1} GB", s.ram_gib, s.ram_total)),
        ];
        out.extend(s.temp.map(|t| Item::text('\u{f050f}', "Temperature", format!("{t} °C"))));
        out.extend(s.disk.as_ref().map(|d| Item::text('\u{f02ca}', "Disk", format!("{} of {} GB", gb(d.used), gb(d.all)))));
        out.push(Item::text('\u{f04e2}', "Network", format!("{} in, {} out", rate(s.traffic.0).trim(), rate(s.traffic.1).trim())));
        out.extend(s.battery.map(|(level, charging)| Item::text('\u{f0079}', "Battery", format!("{level}%{}", if charging { ", charging" } else { "" }))));
        let up = crate::stats::uptime();
        out.push(Item::text('\u{f0954}', "Running for", if up >= 1440 { format!("{} d {} h", up / 1440, up / 60 % 24) } else { format!("{} h {} min", up / 60, up % 60) }));
        if let Some(run) = self.first_of(&["btop", "htop", "top"]) {
            out.push(line('\u{f04c5}', "Task manager", "", Act::Run(run)));
        }
        out
    }

    fn media_items(&self) -> (String, Vec<Item>) {
        let Some(p) = &self.player else { return Default::default() };
        let mut out = vec![Item::head(&fit(&p.title, 42))];
        if !p.artist.is_empty() {
            out.push(Item::text('\u{f075a}', p.artist.clone(), ""));
        }
        out.push(line(if p.plays { '\u{f03e4}' } else { '\u{f040a}' }, if p.plays { "Pause" } else { "Play" }, "", Act::Play("PlayPause")));
        out.push(line('\u{f04ad}', "Next", "", Act::Play("Next")));
        out.push(line('\u{f04ae}', "Previous", "", Act::Play("Previous")));
        (if p.app.is_empty() { "Music".into() } else { fit(&p.app, 30) }, out)
    }

    fn desktop_items(&self) -> (String, Vec<Item>) {
        let c = &self.config;
        let act = |icon, label: &str, act| line(icon, label, "", Act::Desk(act));
        let back = || line('\u{f0141}', "Back", "", Act::Desk(Do::Page(Page::Main)));
        match self.opened.page {
            Page::Order => {
                let now = c.value("icons_order");
                let one = |(value, says): (&str, &str)| line(' ', says, if now == value { "now" } else { "" }, Act::Set("icons_order", value.into()));
                let all = [("own", "Own order"), ("name", "Name"), ("kind", "Kind"), ("date", "Date"), ("size", "Size")];
                ("Sort icons by".into(), all.into_iter().map(one).chain([back()]).collect())
            }
            Page::Widgets => {
                let own = c.widgets.own.iter().enumerate().map(|(i, o)| (Which::Own(i), o.name.as_str(), o.place));
                let all = WIDGETS.iter().zip(c.widgets.places).map(|((_, name, which), place)| (*which, *name, place)).chain(own);
                let mut out: Vec<Item> = all.map(|(which, name, place)| {
                    let on = place != Place::Off;
                    switch(widget_icon(which), name, on, Act::Desk(Do::Widget(which, !on)))
                }).collect();
                out.push(switch('\u{f033e}', "Lock places", c.widgets.fixed, Act::Set("widget_fixed", (!c.widgets.fixed).to_word())));
                out.push(back());
                ("Widgets".into(), out)
            }
            _ => {
                let mut out = Vec::new();
                if c.icons.on {
                    out.push(act('\u{f0257}', "New folder", Do::NewFolder));
                    out.push(act('\u{f0214}', "New text file", Do::NewText));
                    if in_path("wl-paste") {
                        out.push(act('\u{f0192}', "Paste files", Do::Paste));
                    }
                    out.push(line('\u{f04ba}', "Sort icons by", "more", Act::Desk(Do::Page(Page::Order))));
                }
                out.push(switch('\u{f003b}', "Icons", c.icons.on, Act::Set("icons", (!c.icons.on).to_word())));
                out.push(line('\u{f056e}', "Widgets", "more", Act::Desk(Do::Page(Page::Widgets))));
                if !c.paper_folder.is_empty() {
                    out.push(act('\u{f04ad}', "Next wallpaper", Do::NextWallpaper));
                }
                out.push(line('\u{f0e09}', "Change the wallpaper", "", Act::Page("Wallpaper")));
                out.push(act('\u{f018d}', "Open a terminal here", Do::Terminal));
                out.push(line('\u{f0493}', "Desktop settings", "", Act::Page("Desktop")));
                ("Desktop".into(), out)
            }
        }
    }

    fn icon_items(&self) -> (String, Vec<Item>) {
        let picked = self.picked();
        let act = |icon, label: &str, act| line(icon, label, "", Act::Desk(act));
        let back = || line('\u{f0141}', "Back", "", Act::Desk(Do::Page(Page::Main)));
        let [file] = picked.as_slice() else {
            let mut out = Vec::new();
            if !picked.is_empty() {
                out.push(act('\u{f03cc}', "Open all", Do::Open));
                out.push(act('\u{f018f}', "Copy", Do::Copy));
                out.push(act('\u{f0a7a}', "Move to the trash", Do::Trash));
            }
            return (format!("{} things", picked.len()), out);
        };
        let mut out = Vec::new();
        match (self.opened.page, file.kind) {
            (Page::With, _) => {
                out.extend(self.opened.apps.iter().enumerate().map(|(i, app)| line(' ', app.name.clone(), "", Act::Desk(Do::With(i)))));
                out.push(back());
                return ("Open with".into(), out);
            }
            (Page::Rename, _) => out = vec![
                Item::act(Form::Write, '\u{f03eb}', "Name", "", Act::Desk(Do::Rename(String::new()))),
                act('\u{f0156}', "Leave it as it is", Do::Page(Page::Main)),
            ],
            (Page::Empty, _) => out = vec![
                Item::head("What is in it can't be brought back"),
                act('\u{f0a79}', "Empty the trash", Do::EmptyTrash),
                act('\u{f0156}', "Keep it", Do::Page(Page::Main)),
            ],
            (_, files::Kind::Home) => out.push(act('\u{f03cc}', "Open", Do::Open)),
            (_, files::Kind::Trash) => {
                out.push(act('\u{f03cc}', "Open", Do::Open));
                if file.full {
                    out.push(line('\u{f0a79}', "Empty the trash", "", Act::Desk(Do::Page(Page::Empty))));
                }
            }
            (_, kind) => {
                if file.strange {
                    out.push(Item::head("Nobody has said yet that this app is safe"));
                    out.push(act('\u{f0565}', "I know it, let it start", Do::Allow));
                } else {
                    out.push(act('\u{f03cc}', "Open", Do::Open));
                }
                if kind != files::Kind::App {
                    out.push(line('\u{f0cf8}', "Open with", "more", Act::Desk(Do::Page(Page::With))));
                }
                out.push(act('\u{f0256}', "Show in the folder", Do::Show));
                if kind == files::Kind::Picture {
                    out.push(act('\u{f0e09}', "Use as wallpaper", Do::Wallpaper));
                }
                if in_path("wl-copy") {
                    out.push(act('\u{f018f}', "Copy", Do::Copy));
                }
                if kind != files::Kind::App {
                    out.push(line('\u{f03eb}', "Rename", "", Act::Desk(Do::Page(Page::Rename))));
                }
                out.push(act('\u{f0a7a}', "Move to the trash", Do::Trash));
            }
        }
        (file.name.clone(), out)
    }

    fn widget_items(&self, which: Which) -> (String, Vec<Item>) {
        let name = match which {
            Which::Own(i) => self.config.widgets.own.get(i).map_or("Widget", |o| o.name.as_str()),
            which => WIDGETS.iter().find(|(.., w)| *w == which).map_or("Widget", |(_, name, _)| name),
        };
        let fixed = self.config.widgets.fixed;
        if self.opened.page == Page::Ask {
            let (title, what) = if which == Which::Weather { ("The weather of", "City") } else { ("What is to do", "Text") };
            return (title.into(), vec![Item::act(Form::Write, '\u{f03eb}', what, "", Act::Desk(Do::Tell(which, String::new())))]);
        }
        let mut out = match which {
            Which::Todo => vec![line('\u{f0257}', "Add something", "", Act::Desk(Do::Ask(which)))],
            Which::Weather => vec![line('\u{f03eb}', "Another place", "", Act::Desk(Do::Ask(which)))],
            _ => Vec::new(),
        };
        out.extend([
            line('\u{f0156}', "Take it away", "", Act::Desk(Do::Widget(which, false))),
            switch('\u{f033e}', "Lock places", fixed, Act::Set("widget_fixed", (!fixed).to_word())),
            line('\u{f056e}', "All widgets", "more", Act::Desk(Do::Page(Page::Widgets))),
            line('\u{f0493}', "Widget settings", "", Act::Page("Desktop")),
        ]);
        (name.into(), out)
    }

    /// Shows another page of the menu of the desktop that is open.
    pub fn turn_page(&mut self, page: Page) {
        self.opened.page = page;
        let mut before = String::new();
        match page {
            Page::With => self.opened.apps = crate::apps::installed(&self.config.terminal),
            Page::Rename => before = self.picked().first().map(|f| f.name.clone()).unwrap_or_default(),
            _ => {}
        }
        if let Some(menu) = &mut self.ui.menu {
            // all widgets are in the other menu
            if page == Page::Widgets {
                menu.kind = Kind::Drop(BarPart::Desktop);
            }
            menu.ask_for_text(&before);
        }
        self.renew_drop();
        self.queue_redraw();
    }

    fn desk_act(&mut self, what: Do) {
        if let Do::Page(page) = what {
            return self.turn_page(page);
        }
        if let Do::Widget(which, on) = what {
            let place = if !on { Place::Off } else {
                // away from the icons, which begin on the left
                match which { Which::Clock => Place::At(50.0, 0.0), Which::Picture => Place::At(50.0, 50.0), Which::Music | Which::Notes => Place::At(100.0, 100.0), _ => Place::At(100.0, 0.0) }
            };
            if self.ui.menu.as_ref().is_some_and(|m| m.kind == Kind::Drop(BarPart::Widget(which))) {
                self.close_menu();
            }
            return self.put_widget(which, place);
        }
        match what {
            Do::Tick(at, line) => return self.tick(at, &line),
            Do::Ask(which) => return self.ask_at_widget(which, Page::Ask),
            Do::Tell(Which::Weather, place) => {
                self.close_menu();
                return self.change("widget_weather_place", place.trim());
            }
            Do::Tell(which, text) => {
                self.add_task(&text);
                // there may be more to write down
                return if text.trim().is_empty() { self.close_menu() } else { self.ask_at_widget(which, Page::Ask) };
            }
            Do::Sweep => return self.sweep_tasks(),
            Do::Timer => return self.turn_timer(),
            Do::Wind => return self.wind_timer(),
            _ => {}
        }
        let app = if let Do::With(i) = what { self.opened.apps.get(i).cloned() } else { None };
        self.close_menu();
        let files: Vec<File> = self.picked().into_iter().cloned().collect();
        let real: Vec<_> = files.iter().filter(|f| f.real()).map(|f| f.path.clone()).collect();
        let first = files.first().map(|f| f.path.clone());
        match (what, first) {
            (Do::Open, _) => files.iter().for_each(|f| self.open_icon(f)),
            (Do::With(_), Some(path)) => if let Some(app) = app { self.spawn(&format!("{} {}", app.command, word(&path))) },
            (Do::Show, Some(path)) => if let Some(folder) = path.parent() { self.spawn(&format!("{} {}", self.config.files, word(folder))) },
            (Do::Rename(name), Some(path)) => self.desk_job(Job::Rename(path, name)),
            (Do::Allow, Some(path)) => self.desk_job(Job::Allow(path)),
            (Do::Wallpaper, Some(path)) => self.change("wallpaper", &path.to_string_lossy()),
            (Do::Trash, _) if !real.is_empty() => self.desk_job(Job::Trash(real)),
            (Do::Copy, _) if !real.is_empty() => {
                let list: Vec<String> = real.iter().map(|p| crate::files::uri(p)).collect();
                self.spawn(&format!("printf '%s\\r\\n' {} | wl-copy -t text/uri-list", list.iter().map(|u| format!("'{u}'")).collect::<Vec<_>>().join(" ")));
            }
            (Do::EmptyTrash, _) => self.desk_job(Job::EmptyTrash),
            (Do::NewFolder, _) => self.desk_job(Job::NewFolder),
            (Do::NewText, _) => self.desk_job(Job::NewText),
            (Do::Paste, _) => {
                let mut paste = self.command("wl-paste");
                paste.args(["-n", "-t", "text/uri-list"]);
                self.desk_job(Job::Paste(paste));
            }
            (Do::NextWallpaper, _) => self.next_wallpaper(""),
            (Do::Terminal, _) => {
                let folder = self.desk_folder();
                self.spawn(&format!("cd {} && {}", word(&folder), self.config.terminal));
            }
            _ => {}
        }
    }

    /// The first of these programs that is there, ready to run. All but the first letterless ones need a terminal.
    fn first_of(&self, programs: &[&str]) -> Option<String> {
        let found = programs.iter().find(|p| in_path(p))?;
        Some(if *found == "nm-connection-editor" { found.to_string() } else { format!("{} -e {found}", self.config.terminal) })
    }

    /// Gets things ready for a menu of the bar that is about to open.
    pub fn before_drop(&mut self, part: BarPart) {
        self.opened = Opened::default();
        match part {
            BarPart::Volume | BarPart::Mic => crate::stats::listen_to_apps(true),
            BarPart::Network => if let Some(line) = &self.lines.net { line.ask(net::Wish::Scan) },
            BarPart::Bluetooth if self.blue.on => self.ask_blue(|a| blue::Wish::Find(a, true)),
            BarPart::Notifications => self.ui.signs.missed = 0,
            BarPart::Control => {
                self.ui.signs.missed = 0;
                self.control_used = true;
                self.start_lines();
            }
            _ => {}
        }
        if let (BarPart::Volume | BarPart::Mic | BarPart::Control, Some(poke)) = (part, &self.poke_stats) {
            let _ = poke.send(());
        }
    }

    pub fn after_drop(&mut self, part: BarPart) {
        match part {
            BarPart::Volume | BarPart::Mic => crate::stats::listen_to_apps(false),
            BarPart::Network => self.net.sort(),
            BarPart::Bluetooth => {
                self.blue.sort();
                self.ask_blue(|a| blue::Wish::Find(a, false));
                // nobody is there to answer
                self.act(Act::Answer(false));
            }
            _ => {}
        }
    }

    /// Whether the menu of this part is open.
    pub fn drops(&self, part: BarPart) -> bool {
        self.ui.menu.as_ref().is_some_and(|m| m.kind == Kind::Drop(part))
    }

    /// Keeps the open menu of the bar as things are. Runs every loop.
    pub fn renew_drop(&mut self) {
        let Some(Kind::Drop(part)) = self.ui.menu.as_ref().map(|m| m.kind) else { return };
        let new = self.drop_items(part);
        if new.1.is_empty() {
            return self.close_menu();
        }
        let (room, now) = (self.drop_room(part), self.time());
        if let Some(menu) = &mut self.ui.menu {
            menu.renew(new, room, &self.config.look, now);
        }
    }

    fn ask_net(&self, name: &str, wish: impl FnOnce(net::Spot) -> net::Wish) {
        if let (Some(spot), Some(line)) = (self.net.spots.iter().find(|s| s.name == name), &self.lines.net) {
            line.ask(wish(spot.clone()));
        }
    }

    pub fn act(&mut self, act: Act) {
        match act {
            Act::Nothing => {}
            Act::StopSharing(which) => self.stop_sharing(which),
            Act::KeepShare => self.keep_share(),
            Act::Volume(id, to) => {
                self.ui.stats.sound.show(id, |volume, muted| (*volume, *muted) = (to as u32, false));
                crate::sound::pull(self, id, to);
            }
            Act::Mute(id) => {
                self.ui.stats.sound.show(id, |_, muted| *muted = !*muted);
                self.audio(&["set-mute", &id.to_string(), "toggle"]);
            }
            Act::Use(id) => {
                self.ui.stats.sound.take(id);
                self.audio(&["set-default", &id.to_string()]);
            }
            Act::Light(to) => {
                self.ui.stats.light = Some(to);
                self.change("brightness", &to.to_string());
            }
            Act::Page(name) => {
                self.open_page(name);
            }
            Act::Set(key, value) => self.change(key, &value),
            Act::Desk(what) => self.desk_act(what),
            Act::Run(command) => {
                self.close_menu();
                self.spawn(&command);
            }
            Act::Play(what) => if let (Some(player), Some(line)) = (self.player.clone(), &self.lines.media) {
                line.ask(players::Wish { player, what });
            },
            Act::Method(id) => {
                if let Some(line) = &self.lines.ime {
                    line.ask(ime::Wish::Use(id));
                }
                self.close_menu();
            }
            Act::TrayPart(id, part) => self.tray_menu(id, part),
            Act::TrayChoose(id, entry) => self.choose_tray(id, entry),
            Act::Wifi(on) => if let Some(line) = &self.lines.net {
                self.net.wifi = Some(on);
                line.ask(net::Wish::Wifi(on));
            },
            Act::Join(name) => {
                let Some(spot) = self.net.spots.iter().find(|s| s.name == name) else { return };
                if spot.known.is_none() && spot.hard {
                    match self.first_of(&["nm-connection-editor", "nmtui"]) {
                        Some(run) => self.act(Act::Run(run)),
                        None => self.say("This network needs more than a password", "Please set it up with nm-connection-editor."),
                    }
                } else if spot.known.is_none() && spot.locked {
                    self.opened.spot = if self.opened.spot.as_ref() == Some(&name) { None } else { Some(name) };
                    if let Some(menu) = &mut self.ui.menu {
                        menu.ask_for_text("");
                    }
                } else {
                    self.ask_net(&name, |s| net::Wish::Join(s, String::new()));
                }
            }
            Act::Password(name, password) => {
                // no network takes less
                if password.chars().count() < 8 {
                    return self.say("That's too short", "A Wi-Fi password has at least 8 letters.");
                }
                self.opened.spot = None;
                self.ask_net(&name, |s| net::Wish::Join(s, password));
            }
            Act::Leave(name) => self.ask_net(&name, net::Wish::Leave),
            Act::ForgetSpot(name) => self.ask_net(&name, net::Wish::Forget),
            Act::Vpn(name) => if let (Some(vpn), Some(line)) = (self.net.vpns.iter().find(|v| v.name == name), &self.lines.net) {
                line.ask(net::Wish::Vpn(vpn.clone()));
            },
            Act::Forgetting(on) => self.opened = Opened { forgetting: on, back: self.opened.back, ..Default::default() },
            Act::Into(part) => {
                let Some(Kind::Drop(was)) = self.ui.menu.as_ref().map(|m| m.kind) else { return };
                self.after_drop(was);
                self.before_drop(part);
                self.opened.back = part != BarPart::Control;
                if let Some(menu) = &mut self.ui.menu {
                    menu.turn_into(part);
                }
                self.renew_drop();
                // back at the tile it was opened from, or at the first line of what is new
                if let Some(menu) = &mut self.ui.menu {
                    menu.mark_way(&if part == BarPart::Control { Act::Into(was) } else { Act::Nothing });
                }
            }
            Act::Deed(what) => self.do_deed(&what),
            Act::Night => self.flip_night(),
            Act::Profile(name) => if let Some(line) = &self.lines.profiles {
                self.profiles.now = name.clone();
                line.ask(name);
            },
            Act::Bluetooth(on) => {
                self.ask_blue(|a| blue::Wish::Power(a, on));
                self.blue.on = on;
                if on {
                    self.ask_blue(|a| blue::Wish::Find(a, true));
                }
            }
            Act::Connect(thing) => if let Some(line) = &self.lines.blue { line.ask(blue::Wish::Connect(thing)) },
            Act::ForgetThing(thing) => self.ask_blue(|a| blue::Wish::Forget(a, thing)),
            Act::Answer(yes) => if let Some(answer) = self.question.take().and_then(|q| q.answer) {
                let _ = answer.send(yes);
            },
            Act::Seen(stamp) => self.go_to_seen(stamp),
            Act::ClearSeen => self.past.clear(),
            Act::Month(by) => self.opened.month += by,
            Act::Start(id) => {
                self.close_menu();
                self.start_thing(id);
            }
            Act::Keep(id) => {
                self.close_menu();
                self.keep_thing(id);
            }
            Act::CloseAll(id) => {
                self.close_menu();
                self.close_things(id);
            }
            Act::See(id, to) => if let Some(win) = self.wm.get_mut(id) {
                win.opacity = Some(to);
            },
            Act::Win(id, action) => {
                self.close_menu();
                self.with_window(id, action);
            }
        }
        self.queue_redraw();
    }

    /// The window of the app that said something, if it has one. The message goes from the list.
    fn go_to_seen(&mut self, stamp: u64) {
        let Some(at) = self.past.iter().position(|p| p.stamp == stamp) else { return };
        let app = self.past.remove(at).map(|p| p.app.to_lowercase()).unwrap_or_default();
        let window = self.wm.wins.iter().find(|w| {
            let id = w.app_id().to_lowercase();
            !app.is_empty() && !id.is_empty() && (id.contains(&app) || app.contains(&id))
        }).map(|w| w.id);
        if let Some(id) = window {
            self.close_menu();
            self.show(id);
        }
    }

    /// The date for the list of notifications.
    pub fn time_of_day() -> String {
        clock(c"%H:%M")
    }
}
