//! Says what a part of the bar is while the pointer rests on it.

use std::time::Duration;

use smithay::{
    reexports::calloop::timer::{TimeoutAction, Timer},
    utils::{Logical, Size},
};

use crate::{
    bar::BarPart,
    canvas::{Canvas, Picture, Px, px},
    config::{Bar, Look, Module},
    input::Hit,
    shell::Wm,
    state::Rune,
    stats::clock,
    text::{CH, CW, Fonts, fit, text_cols},
    ui::Ui,
};

/// how long the pointer has to rest
const LONGEST: i32 = 60;

pub struct Tip {
    on: (BarPart, Option<Module>),
    due: Duration,
    /// somebody clicked, so they know what it is
    done: bool,
    pub picture: Picture,
    pub rect: Px,
    pub says: String,
}

/// A few words in a small box.
pub fn note(says: &str, look: &Look, fonts: &mut Fonts) -> Canvas {
    let (w, h, t) = ((text_cols(says) + 2) * CW, CH + 10, look.theme);
    let mut c = Canvas::new(w, h);
    let radius = if look.frame.written() { 0 } else { 6 };
    c.round(px(0, 0, w, h), radius, t.surface);
    c.ring(px(0, 0, w, h), radius, 1, |_, _| t.line);
    c.text(fonts, CW, 5, says, t.text, false);
    c
}

impl Ui {
    /// What there is to say about a part that it doesn't say itself.
    fn about(&self, part: BarPart, module: Option<Module>, wm: &Wm, look: &Look) -> String {
        let (s, signs) = (&self.stats, &self.signs);
        let level = |what: &str, at: Option<(u32, bool)>| at.map_or(what.into(), |(n, muted)| format!("{what} {n}%{}", if muted { ", muted" } else { "" }));
        match part {
            BarPart::Apps => "App menu".into(),
            BarPart::Workspace(ws) => {
                let here: Vec<String> = wm.wins.iter().filter(|w| w.ws == ws && w.pocket.is_none()).map(|w| fit(&w.name(look), 24)).collect();
                match here.len() {
                    0 => format!("Workspace {}, empty", ws + 1),
                    1..4 => format!("Workspace {}: {}", ws + 1, here.join(", ")),
                    n => format!("Workspace {}: {n} windows", ws + 1),
                }
            }
            BarPart::Window(id) => wm.get(id).map(|w| w.title()).unwrap_or_default(),
            BarPart::Tray(id) => signs.tray.iter().find(|t| t.0 == id).map(|t| t.2.clone()).unwrap_or_default(),
            BarPart::Clock => clock(c"%A, %d %B %Y"),
            BarPart::System => match module {
                Some(Module::Ram) => format!("Memory: {:.1} of {:.1} GB in use", s.ram_gib, s.ram_total),
                Some(Module::Temp) => s.temp.map_or(String::new(), |t| format!("The processor has {t} °C")),
                Some(Module::Disk) => s.disk.as_ref().map_or(String::new(), |d| format!("Disk: {}% in use", d.percent())),
                Some(Module::Traffic) => "Coming in and going out, each second".into(),
                Some(Module::Battery) => s.battery.map_or(String::new(), |(n, charging)| format!("Battery {n}%{}", if charging { ", charging" } else { "" })),
                _ => format!("Processor: {}% busy", s.cpu.back().copied().unwrap_or(0)),
            },
            BarPart::Media => signs.media.as_ref().map_or(String::new(), |(plays, what, _)| format!("{what}{}", if *plays { "" } else { ", paused" })),
            BarPart::Volume => level("Sound", s.volume()),
            BarPart::Mic => level("Microphone", s.mic()),
            BarPart::Network => match &signs.net { Some((_, name)) if !name.is_empty() => format!("Network: {name}"), _ => "Not connected".into() },
            BarPart::Bluetooth => match &signs.blue {
                Some((true, with)) if !with.is_empty() => format!("Bluetooth: {with}"),
                Some((true, _)) => "Bluetooth is on".into(),
                _ => "Bluetooth is off".into(),
            },
            BarPart::Brightness => s.light.map_or(String::new(), |n| format!("Brightness {n}%")),
            BarPart::Notifications => match signs.missed { _ if signs.quiet => "Do not disturb".into(), 0 => "No new notifications".into(), 1 => "1 new notification".into(), n => format!("{n} new notifications") },
            BarPart::Overview => "Overview".into(),
            BarPart::Tiling => format!("Layout: {}", signs.tiling.1),
            BarPart::WindowMode => format!("Window mode: {}", if signs.free { "free" } else { "tiles" }),
            BarPart::Ime => format!("Input method: {}", signs.ime),
            BarPart::Language => format!("Keyboard layout: {}", self.language),
            BarPart::Control => "Control center".into(),
            BarPart::Settings => "Settings".into(),
            BarPart::Power => "Power".into(),
            BarPart::Sharing => "Your screen is being shared".into(),
            BarPart::Mode => format!("Leave {}", self.mode),
            BarPart::Own(i) => self.says.get(i).zip(look.own.get(i)).map_or(String::new(), |(says, own)| format!("{}: {says}", own.name)),
            BarPart::Desktop | BarPart::Icon | BarPart::Dock(_) | BarPart::Title(_) | BarPart::Widget(_) => String::new(),
        }
    }

    /// Paints the tip if it is time for it. Returns whether there is one to show.
    pub fn draw_tip(&mut self, wm: &Wm, look: &Look, strip: Px, screen: Size<i32, Logical>, fonts: &mut Fonts, now: Duration) -> bool {
        let Some((part, module)) = self.tip.as_ref().filter(|t| now >= t.due && !t.done && self.menu.is_none()).map(|t| t.on) else { return false };
        let says = fit(self.about(part, module, wm, look).trim(), LONGEST);
        let Some(anchor) = self.parts.iter().rfind(|(_, p)| *p == part).map(|(r, _)| *r) else { return false };
        let Some(tip) = &mut self.tip else { return false };
        // the parts of the system are all the same to click on, but not to look at
        let anchor = self.spots.iter().find(|(_, m)| part == BarPart::System && Some(*m) == module).map_or(anchor, |(r, _)| *r);
        if says.is_empty() {
            return false;
        }
        let (w, h) = ((text_cols(&says) + 2) * CW, CH + 10);
        let middle = (anchor.loc.x + (anchor.size.w - w) / 2, anchor.loc.y + (anchor.size.h - h) / 2);
        let (x, y) = match look.bar {
            Bar::Left => (strip.loc.x + strip.size.w + 6, middle.1),
            Bar::Right => (strip.loc.x - w - 6, middle.1),
            Bar::Bottom => (middle.0, strip.loc.y - h - 6),
            _ => (middle.0, strip.loc.y + strip.size.h + 6),
        };
        tip.rect = px(x.min(screen.w - w - 4).max(4), y.min(screen.h - h - 4).max(4), w, h);
        tip.picture.show((look.stamp, &says), || note(&says, look, fonts));
        tip.says = says;
        true
    }
}

impl Rune {
    /// The pointer is on something else now, or not.
    pub fn rest_on_bar(&mut self) {
        let (at, walking) = (self.bar_point(), self.walking());
        let on = match walking.map_or(self.hover.clone(), |(_, part)| Hit::Bar(Some(part))) {
            Hit::Bar(Some(part)) if self.config.look.bars.tips && self.drag.is_none() && !self.ui.busy() && !self.lock.on => {
                Some((part, self.ui.spots.iter().find(|(r, _)| r.contains(at)).map(|(_, m)| *m)))
            }
            _ => None,
        };
        let (now, rest) = (self.time(), Duration::from_millis(self.config.look.bars.tips_after as u64));
        match (&self.ui.tip, on) {
            (Some(tip), Some(on)) if tip.on == on => {}
            (before, Some(on)) => {
                // whoever has read one doesn't wait for the next
                let wait = if walking.is_some() || before.as_ref().is_some_and(|t| now >= t.due && !t.done) { Duration::ZERO } else { rest };
                self.ui.tip = Some(Tip { on, due: now + wait, done: false, picture: Picture::default(), rect: px(0, 0, 0, 0), says: String::new() });
                let _ = self.handle.insert_source(Timer::from_duration(wait), move |_, _, state| {
                    if state.ui.tip.as_ref().is_some_and(|t| t.on == on) {
                        state.queue_redraw();
                    }
                    TimeoutAction::Drop
                });
            }
            (None, None) => {}
            (Some(_), None) => self.ui.tip = None,
        }
    }

    pub fn enough_said(&mut self) {
        if let Some(tip) = &mut self.ui.tip {
            tip.done = true;
        }
    }

    /// What the user wants a button of the mouse to do on the part of the bar under the pointer.
    pub fn own_click(&mut self, button: &str) -> bool {
        let at = self.bar_point();
        let look = &self.config.look;
        let part = self.ui.spots.iter().find(|(r, _)| r.contains(at)).and_then(|(_, m)| look.part_look(*m));
        let what: Vec<String> = part.map_or(Vec::new(), |p| p.clicks.iter().filter(|(b, _)| *b == button).map(|(_, a)| a.clone()).collect());
        what.iter().filter_map(|a| crate::keys::action(a).ok()).for_each(|a| self.run(a));
        !what.is_empty()
    }
}
