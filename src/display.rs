//! The monitor: its size and speed, how big things are on it, its light, and when it goes dark.

use std::time::Duration;

use smithay::{
    desktop::{PopupManager, layer_map_for_output, utils::with_surfaces_surface_tree},
    reexports::{
        calloop::timer::{TimeoutAction, Timer},
        wayland_server::protocol::wl_surface::WlSurface,
    },
    utils::{Physical, Size, Transform},
    wayland::{
        compositor::{SurfaceData, send_surface_state, with_states},
        fractional_scale::with_fractional_scale,
        seat::WaylandFocus,
    },
};
use tracing::info;

use crate::{
    backend::Backend,
    input::Action,
    motion::{Run, ease, lerp},
    state::Rune,
};

#[derive(Clone, Debug, PartialEq)]
pub struct Screen {
    /// nothing is what the monitor asks for
    pub resolution: Option<(i32, i32)>,
    /// in hertz; nothing is as fast as it goes
    pub refresh: Option<f32>,
    pub scale: f32,
    /// degrees, clockwise
    pub rotate: i32,
    /// percent
    pub brightness: i32,
    pub night: Night,
    /// kelvin
    pub warmth: i32,
    /// minutes without a key or the mouse; 0 is never
    pub screen_off: f32,
    pub lock_after: f32,
}

impl Default for Screen {
    fn default() -> Self {
        Self {
            resolution: None, refresh: None, scale: 1.0, rotate: 0, brightness: 100, night: Night::Off, warmth: 4000,
            screen_off: 0.0, lock_after: 0.0,
        }
    }
}

/// When the light is warm.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Night {
    Off,
    On,
    /// from one minute of the day to another
    Between(i32, i32),
}

impl Night {
    /// `on`, `off`, or `20:00-07:00`
    pub fn parse(text: &str) -> Option<Self> {
        let minute = |t: &str| {
            let (h, m) = t.trim().split_once(':')?;
            let (h, m) = (h.parse::<i32>().ok()?, m.parse::<i32>().ok()?);
            ((0..24).contains(&h) && (0..60).contains(&m)).then_some(h * 60 + m)
        };
        match text {
            "on" => Some(Self::On),
            "off" => Some(Self::Off),
            _ => text.split_once('-').and_then(|(from, to)| Some(Self::Between(minute(from)?, minute(to)?))),
        }
    }

    pub fn text(self) -> String {
        let clock = |m: i32| format!("{:02}:{:02}", m / 60, m % 60);
        match self {
            Self::Off => "off".into(),
            Self::On => "on".into(),
            Self::Between(from, to) => format!("{}-{}", clock(from), clock(to)),
        }
    }

    fn now(self, minute: i32) -> bool {
        match self {
            Self::Off => false,
            Self::On => true,
            Self::Between(from, to) if from <= to => (from..to).contains(&minute),
            // over midnight
            Self::Between(from, to) => minute >= from || minute < to,
        }
    }
}

/// How much of the red, green and blue of 6500 K is left when the light is this warm.
fn warm(kelvin: i32) -> [f32; 3] {
    // Tanner Helland's curves
    let t = kelvin.clamp(1000, 6500) as f32 / 100.0;
    let green = |t: f32| 99.470_8 * t.ln() - 161.119_57;
    let blue = |t: f32| if t <= 19.0 { 0.0 } else { 138.517_73 * (t - 10.0).ln() - 305.044_8 };
    [1.0, (green(t) / green(65.0)).clamp(0.0, 1.0), (blue(t) / blue(65.0)).clamp(0.0, 1.0)]
}

/// The light that is on, and where it is going.
pub struct Light {
    from: [f32; 3],
    to: [f32; 3],
    run: Option<Run>,
    now: [f32; 3],
}

impl Default for Light {
    fn default() -> Self {
        Self { from: [1.0; 3], to: [1.0; 3], run: None, now: [1.0; 3] }
    }
}

/// A size and a speed the monitor can do.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mode {
    pub size: (i32, i32),
    /// thousandths of a hertz
    pub refresh: i32,
    /// the monitor would like this one
    pub wanted: bool,
}

/// The one that comes closest to what the user wants. Monitors often ask for 60 Hz and can do more.
pub fn choose(modes: &[Mode], screen: &Screen) -> Option<usize> {
    let size = screen.resolution.filter(|size| modes.iter().any(|m| m.size == *size))
        .or(modes.iter().find(|m| m.wanted).or(modes.first()).map(|m| m.size))?;
    let speed = |m: &Mode| match screen.refresh {
        Some(hz) => -(m.refresh - (hz * 1000.0) as i32).abs(),
        None => m.refresh,
    };
    modes.iter().enumerate().filter(|(_, m)| m.size == size).max_by_key(|(_, m)| speed(m)).map(|(i, _)| i)
}

pub fn turned(size: (i32, i32), rotate: i32) -> (i32, i32) {
    if rotate % 180 == 0 { size } else { (size.1, size.0) }
}

pub fn transform(rotate: i32) -> Transform {
    match rotate {
        90 => Transform::_90,
        180 => Transform::_180,
        270 => Transform::_270,
        _ => Transform::Normal,
    }
}

/// Settings that can leave the user with a screen they can't read.
pub const RISKY: &[&str] = &["resolution", "refresh", "scale", "rotate"];

impl Rune {
    /// What the monitor shows, in its own pixels.
    pub fn pixels(&self) -> Size<i32, Physical> {
        self.output.as_ref().and_then(|o| o.current_mode()).map_or((1920, 1080).into(), |m| m.size)
    }

    /// How many of those one of ours is.
    pub fn zoom(&self) -> f64 {
        self.config.screen.scale as f64
    }

    /// The settings of the monitor have changed.
    pub fn apply_screen(&mut self) {
        match &mut self.backend {
            Backend::Headless(nowhere) => {
                let modes = nowhere.modes();
                let Some(mode) = choose(&modes, &self.config.screen).map(|i| modes[i]) else { return };
                let size = turned(mode.size, self.config.screen.rotate).into();
                if let Err(err) = nowhere.resize(size) {
                    tracing::error!("no picture of this size: {err}");
                    return;
                }
                self.set_screen("headless", size, mode.refresh, (0, 0));
            }
            Backend::Drm(_) => self.find_monitor(),
            _ => self.set_screen("window", self.pixels(), 60_000, (0, 0)),
        }
        self.queue_redraw();
    }

    /// What the monitor can do.
    pub fn modes(&self) -> Vec<Mode> {
        match &self.backend {
            Backend::Headless(nowhere) => nowhere.modes(),
            Backend::Drm(drm) => drm.modes.clone(),
            _ => Vec::new(),
        }
    }

    /// Every surface there is hears how big it should draw itself.
    pub fn tell_scale(&self) {
        let zoom = self.zoom();
        let tell = |surface: &WlSurface| with_surfaces_surface_tree(surface, |surface, states| suggest(surface, states, zoom));
        let with_menus = |surface: &WlSurface| {
            tell(surface);
            PopupManager::popups_for_surface(surface).for_each(|(p, _)| tell(p.wl_surface()));
        };
        self.wm.wins.iter().filter_map(|w| w.window.wl_surface()).for_each(|s| with_menus(&s));
        if let Some(output) = &self.output {
            layer_map_for_output(output).layers().for_each(|l| with_menus(l.wl_surface()));
        }
        if let Some(lock) = &self.lock.surface {
            tell(lock.wl_surface());
        }
    }

    // ---- light

    pub fn light(&self) -> [f32; 3] {
        self.light.now
    }

    /// Lets the light go on towards what it should be now. Returns whether it is on its way.
    pub fn turn_light(&mut self, now: Duration) -> bool {
        let screen = &self.config.screen;
        let tint = if screen.night.now(crate::stats::minute_of_day()) { warm(screen.warmth) } else { [1.0; 3] };
        let to = tint.map(|part| part * screen.brightness as f32 / 100.0);
        let light = &mut self.light;
        if to != light.to {
            (light.from, light.to, light.run) = (light.now, to, Some(Run::new(now, 700, &self.config.look)));
        }
        let t = light.run.map_or(1.0, |run| run.at(now));
        light.now = std::array::from_fn(|i| if t >= 1.0 { to[i] } else { lerp(light.from[i] as f64, to[i] as f64, ease(t)) as f32 });
        t < 1.0
    }

    // ---- nobody there

    /// Somebody used the keyboard or the mouse.
    pub fn touched(&mut self) {
        self.proto.idle.notify_activity(&self.seat);
        self.last_touch = self.time();
        self.left_alone = false;
        if std::mem::take(&mut self.dark) {
            info!("the screen is on again");
            self.backend.wake();
            self.queue_redraw();
        }
    }

    /// Looks every now and then whether anybody is still there.
    pub fn watch_idle(&mut self) {
        let _ = self.handle.insert_source(Timer::from_duration(Duration::from_secs(1)), |_, _, state| {
            state.check_idle();
            TimeoutAction::ToDuration(Duration::from_secs(1))
        });
    }

    /// The mouse was moved or clicked, so its cursor is there again.
    pub fn moved(&mut self) {
        self.touched();
        self.last_move = self.time();
        if std::mem::take(&mut self.cursor_away) {
            self.queue_redraw();
        }
    }

    fn check_idle(&mut self) {
        // a clock with seconds in it; the others turn over on the minute
        if ["%S", "%T", "%s", "%c", "%r", "%X"].iter().any(|s| self.config.look.clock.contains(s)) {
            self.queue_redraw();
        }
        let hide = self.config.cursor_hide;
        let away = hide > 0.0 && self.drag.is_none() && self.time().saturating_sub(self.last_move).as_secs_f32() >= hide;
        if away != std::mem::replace(&mut self.cursor_away, away) {
            self.queue_redraw();
        }
        // a film is running
        if !self.awake.is_empty() {
            self.last_touch = self.time();
            return;
        }
        let idle = self.time().saturating_sub(self.last_touch).as_secs_f32() / 60.0;
        let screen = &self.config.screen;
        let (off, lock) = (screen.screen_off, screen.lock_after);
        if lock > 0.0 && idle >= lock && !self.lock.on && !std::mem::replace(&mut self.left_alone, true) {
            self.run(Action::Lock);
        }
        if off > 0.0 && idle >= off && !self.dark && self.output.is_some() {
            info!("nobody is there, the screen goes off");
            self.dark = true;
            self.backend.blank();
            // the frame on its way won't arrive
            self.frame_done();
        }
    }

    // ---- trying a new setting

    /// Changes a setting that may be a mistake; without a yes it is taken back.
    pub fn try_out(&mut self, key: &'static str) {
        let old = self.config.value(key);
        let trial = self.trial.get_or_insert_default();
        if !trial.iter().any(|(k, _)| *k == key) {
            trial.push((key, old));
        }
        self.ask_to_keep();
    }

    /// The answer, or that there was none.
    pub fn end_trial(&mut self, keep: bool) {
        let Some(old) = self.trial.take().filter(|_| !keep) else { return };
        for (key, value) in old {
            if let Err(err) = crate::config::Config::save(key, &value) {
                self.say("The settings can't be saved", &err.to_string());
            }
        }
        self.reload();
    }
}

/// How big a surface should be drawn.
pub fn suggest(surface: &WlSurface, states: &SurfaceData, zoom: f64) {
    with_fractional_scale(states, |s| s.set_preferred_scale(zoom));
    send_surface_state(surface, states, zoom.ceil() as i32, Transform::Normal);
}

pub fn suggest_to(surface: &WlSurface, zoom: f64) {
    with_states(surface, |states| suggest(surface, states, zoom));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nights() {
        let night = Night::parse("20:00-07:30").unwrap();
        assert_eq!(night, Night::Between(1200, 450));
        assert_eq!([1199, 1200, 0, 449, 450].map(|m| night.now(m)), [false, true, true, true, false]);
        assert_eq!([59, 60, 119, 120].map(|m| Night::Between(60, 120).now(m)), [false, true, true, false]);
        assert_eq!(night.text(), "20:00-07:30");
        for bad in ["", "20-7", "25:00-07:00", "20:00", "maybe", "20:60-07:00"] {
            assert_eq!(Night::parse(bad), None, "{bad}");
        }
    }

    #[test]
    fn warmer_is_redder() {
        assert_eq!(warm(6500), [1.0; 3]);
        let mut before = 3.0;
        for kelvin in [6500, 5000, 4000, 3000, 1900, 1000] {
            let [r, g, b] = warm(kelvin);
            assert!(r == 1.0 && g <= 1.0 && b <= g && g + b < before && b >= 0.0, "{kelvin}: {g} {b}");
            before = g + b;
        }
    }

    #[test]
    fn the_right_mode() {
        let mode = |w, h, refresh, wanted| Mode { size: (w, h), refresh, wanted };
        let modes = [mode(1920, 1080, 60_000, true), mode(1920, 1080, 100_000, false), mode(1280, 720, 60_000, false), mode(1280, 720, 50_000, false)];
        let pick = |resolution, refresh| choose(&modes, &Screen { resolution, refresh, ..Screen::default() });
        assert_eq!((pick(None, None), pick(None, Some(60.0)), pick(None, Some(75.0))), (Some(1), Some(0), Some(0)));
        assert_eq!((pick(Some((1280, 720)), None), pick(Some((1280, 720)), Some(50.0))), (Some(2), Some(3)));
        assert_eq!(pick(Some((640, 480)), None), Some(1), "one it can't do is as good as none");
        assert_eq!(choose(&[], &Screen::default()), None);
        assert_eq!((turned((3, 2), 90), turned((3, 2), 180)), ((2, 3), (3, 2)));
    }
}
