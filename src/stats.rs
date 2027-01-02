//! CPU, memory and volume for the bar, gathered on a thread of their own so a slow answer never holds up a frame.

use std::{
    collections::VecDeque,
    path::Path,
    sync::{atomic::{AtomicBool, Ordering::Relaxed}, mpsc},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use smithay::reexports::calloop::{LoopHandle, channel};

use crate::{config::{RESTING, SavePower}, sound::Sound, state::Rune};

/// how many measurements the bar shows
const HISTORY: usize = 60;

#[derive(Clone, Debug, PartialEq)]
pub struct Stats {
    /// percent, newest last; always as many, so the bar never has to make room
    pub cpu: VecDeque<u8>,
    /// the last minutes: percent of processor and memory, bytes a second in and out
    pub long: VecDeque<[f32; 4]>,
    pub ram_gib: f32,
    /// all there is
    pub ram_total: f32,
    pub sound: Sound,
    /// percent, and whether it is being charged; nothing on a computer without one
    pub battery: Option<(u8, bool)>,
    /// degrees
    pub temp: Option<i32>,
    pub disk: Option<Disk>,
    /// bytes a second, in and out
    pub traffic: (u64, u64),
    /// percent of the lamp of the screen, if it has one of its own
    pub light: Option<i32>,
}

/// Bytes.
#[derive(Clone, Debug, PartialEq)]
pub struct Disk {
    pub used: u64,
    pub all: u64,
}

impl Disk {
    pub fn percent(&self) -> u64 {
        (100 * self.used).checked_div(self.all).unwrap_or(0)
    }
}

impl Default for Stats {
    fn default() -> Self {
        Self { cpu: VecDeque::from([0; HISTORY]), long: VecDeque::new(), ram_gib: 0.0, ram_total: 0.0, sound: Sound::default(), battery: None, temp: None, disk: None, traffic: (0, 0), light: None }
    }
}

impl Stats {
    fn add_cpu(&mut self, percent: u8) {
        self.cpu.pop_front();
        self.cpu.push_back(percent);
    }

    /// Of the speakers in use: percent, and whether they are muted.
    pub fn volume(&self) -> Option<(u32, bool)> {
        self.sound.speakers.iter().find(|d| d.on).map(|d| (d.volume, d.muted))
    }

    pub fn mic(&self) -> Option<(u32, bool)> {
        self.sound.microphones.iter().find(|d| d.on).map(|d| (d.volume, d.muted))
    }

    /// Memory in use, as wide as all of it would be.
    pub fn ram_text(&self) -> String {
        let wide = format!("{:.1}", self.ram_total).len();
        format!("{:>wide$.1}G", self.ram_gib)
    }
}

/// Asks for fresh numbers now instead of at the next tick.
pub type Poke = mpsc::Sender<()>;

pub fn start(handle: &LoopHandle<'static, Rune>) -> Poke {
    let (out, incoming) = channel::channel();
    let (poke, poked) = mpsc::channel();
    let added = handle.insert_source(incoming, |event, _, state| {
        if let channel::Event::Msg(stats) = event
            && state.ui.stats != stats
        {
            state.warn_of_battery(state.ui.stats.battery, stats.battery);
            let old = std::mem::replace(&mut state.ui.stats, stats);
            state.save_power();
            // what a key just did is shown already, and this may be from before it
            if crate::input::ASKED.load(std::sync::atomic::Ordering::SeqCst) > 0 {
                state.ui.stats.sound = old.sound;
            }
            state.queue_redraw();
        }
    });
    if let Err(err) = added {
        tracing::warn!("no stats in the bar: {err}");
    }
    std::thread::spawn(move || {
        let mut stats = Stats::default();
        let mut before = cpu_times();
        let mut ticks = 0u32;
        let mut sent = traffic_now();
        const TICK: Duration = Duration::from_secs(2);
        let mut last = Instant::now();
        loop {
            // being poked early only refreshes the sound, and so does an open menu of it
            let left = TICK.saturating_sub(last.elapsed());
            let _ = poked.recv_timeout(if APPS.load(Relaxed) { left.min(Duration::from_millis(700)) } else { left });
            let tick = last.elapsed() >= TICK;
            if tick {
                last = Instant::now();
                let all = traffic_now();
                stats.traffic = (all.0.saturating_sub(sent.0) / TICK.as_secs(), all.1.saturating_sub(sent.1) / TICK.as_secs());
                sent = all;
                let now = cpu_times();
                stats.add_cpu(busy(before, now));
                before = now;
                ticks += 1;
                // starting up leaves a lot of small change behind; after that once a minute is enough
                if ticks % 30 == 2 {
                    give_back();
                }
            }
            if tick || stats.ram_gib == 0.0 {
                (stats.ram_gib, stats.ram_total) = std::fs::read_to_string("/proc/meminfo").map(|t| ram(&t)).unwrap_or_default();
            }
            if tick {
                let ram = stats.ram_gib / stats.ram_total.max(0.1) * 100.0;
                stats.long.push_back([stats.cpu.back().copied().unwrap_or(0) as f32, ram, stats.traffic.0 as f32, stats.traffic.1 as f32]);
                // as many as the widest graph has columns
                if stats.long.len() > 120 {
                    stats.long.pop_front();
                }
            }
            stats.sound = Sound::ask(APPS.load(Relaxed));
            stats.battery = battery(Path::new("/sys/class/power_supply"));
            stats.temp = temp(Path::new("/sys/class/hwmon"));
            stats.disk = disk();
            stats.light = crate::display::lit_now();
            if out.send(stats.clone()).is_err() {
                return;
            }
        }
    });
    let _ = poke.send(());
    poke
}

/// Gives memory that isn't used anymore back to the system.
fn give_back() {
    #[cfg(target_env = "gnu")]
    // SAFETY: both lock what they look at
    unsafe {
        if libc::mallinfo2().fordblks > 4 << 20 {
            libc::malloc_trim(0);
        }
    }
}

/// All CPU time so far, and the idle part of it.
fn cpu_times() -> (u64, u64) {
    let text = std::fs::read_to_string("/proc/stat").unwrap_or_default();
    let line = text.lines().next().unwrap_or_default();
    // user nice system idle iowait irq softirq steal
    let n: Vec<u64> = line.split_whitespace().skip(1).take(8).filter_map(|w| w.parse().ok()).collect();
    (n.iter().sum(), n.get(3).unwrap_or(&0) + n.get(4).unwrap_or(&0))
}

fn busy(before: (u64, u64), now: (u64, u64)) -> u8 {
    let (all, idle) = (now.0.saturating_sub(before.0), now.1.saturating_sub(before.1));
    (100 * all.saturating_sub(idle)).checked_div(all).unwrap_or(0).min(100) as u8
}

/// In use, and all of it.
fn ram(meminfo: &str) -> (f32, f32) {
    let kib = |key: &str| {
        let line = meminfo.lines().find_map(|l| l.strip_prefix(key));
        line.and_then(|l| l.split_whitespace().next()?.parse::<f32>().ok()).unwrap_or(0.0)
    };
    let all = kib("MemTotal:");
    ((all - kib("MemAvailable:")).max(0.0) / 1048576.0, all / 1048576.0)
}

/// All batteries of the computer together. Those of a mouse or a headset don't count.
fn battery(supplies: &Path) -> Option<(u8, bool)> {
    let mut found = Vec::new();
    for dir in std::fs::read_dir(supplies).ok()?.flatten().map(|e| e.path()) {
        let read = |name: &str| std::fs::read_to_string(dir.join(name)).unwrap_or_default().trim().to_string();
        if read("type") == "Battery" && read("scope") != "Device" && let Ok(percent) = read("capacity").parse::<u32>() {
            found.push((percent.min(100), read("status")));
        }
    }
    let percent = found.iter().map(|(p, _)| p).sum::<u32>().checked_div(found.len() as u32)?;
    Some((percent as u8, !found.iter().any(|(_, status)| status == "Discharging")))
}

impl Rune {
    /// Lets everything stand still that would move for ever, or not any more.
    pub fn save_power(&mut self) {
        let rest = match self.config.screen.save_power {
            SavePower::Never => false,
            SavePower::Always => true,
            SavePower::Battery => self.ui.stats.battery.is_some_and(|(_, charging)| !charging),
        };
        // nobody watches a lock screen for long
        let rest = rest || self.lock.gate.is_some() && self.time().saturating_sub(self.last_touch) >= Duration::from_secs(60);
        if RESTING.swap(rest, std::sync::atomic::Ordering::Relaxed) != rest {
            self.queue_redraw();
        }
    }

    /// Says so before the light goes out.
    fn warn_of_battery(&mut self, before: Option<(u8, bool)>, now: Option<(u8, bool)>) {
        if now.is_none_or(|(_, charging)| charging) {
            self.unwarn();
        }
        let (Some((now, false)), before) = (now, before.map_or(100, |(b, charging)| if charging { 100 } else { b })) else { return };
        if [15, 7, 3].iter().any(|mark| now <= *mark && before > *mark) {
            self.warn(&format!("The battery is at {now}%"), "Time to plug it in.");
        }
    }
}

/// How warm the processor is, in degrees.
fn temp(all: &Path) -> Option<i32> {
    let read = |path: std::path::PathBuf| std::fs::read_to_string(path).ok();
    std::fs::read_dir(all).ok()?.flatten().map(|e| e.path()).find_map(|dir| {
        let name = read(dir.join("name"))?;
        ["coretemp", "k10temp", "zenpower", "cpu_thermal"].contains(&name.trim()).then_some(())?;
        Some(read(dir.join("temp1_input"))?.trim().parse::<i32>().ok()? / 1000)
    })
}

/// The disk the user's files are on.
fn disk() -> Option<Disk> {
    let home = std::ffi::CString::new(std::env::var("HOME").unwrap_or("/".into())).ok()?;
    // SAFETY: a plain call that fills our own memory
    let s = unsafe {
        let mut s: libc::statvfs = std::mem::zeroed();
        (libc::statvfs(home.as_ptr(), &mut s) == 0).then_some(s)?
    };
    let size = s.f_frsize as u64;
    Some(Disk { used: (s.f_blocks as u64 - s.f_bfree as u64) * size, all: (s.f_blocks as u64 - s.f_bfree as u64 + s.f_bavail as u64) * size })
}

/// All bytes that came in and went out so far, through real cards.
fn traffic(text: &str, real: impl Fn(&str) -> bool) -> (u64, u64) {
    text.lines().filter_map(|l| l.split_once(':')).filter(|(name, _)| real(name.trim())).fold((0, 0), |sum, (_, rest)| {
        let n = |at: usize| rest.split_whitespace().nth(at).and_then(|n| n.parse::<u64>().ok()).unwrap_or(0);
        (sum.0 + n(0), sum.1 + n(8))
    })
}

fn traffic_now() -> (u64, u64) {
    traffic(&std::fs::read_to_string("/proc/net/dev").unwrap_or_default(), |name| Path::new("/sys/class/net").join(name).join("device").exists())
}

/// In minutes.
pub fn uptime() -> u64 {
    let text = std::fs::read_to_string("/proc/uptime").unwrap_or_default();
    text.split('.').next().and_then(|s| s.parse::<u64>().ok()).unwrap_or(0) / 60
}

/// Seconds until a day: `2027-01-01`, or `12-24` for every year, both with a time after it if one wants. Zero once it has begun.
pub fn until(text: &str) -> Option<i64> {
    let (date, time) = text.trim().split_once(' ').unwrap_or((text.trim(), ""));
    let parts: Vec<i32> = date.split('-').map(|n| n.parse().ok()).collect::<Option<_>>()?;
    let (hour, minute) = if time.is_empty() { (0, 0) } else { let (h, m) = time.trim().split_once(':')?; (h.parse().ok()?, m.parse().ok()?) };
    let (year, month, day) = match parts[..] { [y, m, d] => (Some(y), m, d), [m, d] => (None, m, d), _ => return None };
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) || !(0..24).contains(&hour) || !(0..60).contains(&minute) || year.is_some_and(|y| !(1970..=9999).contains(&y)) {
        return None;
    }
    // SAFETY: plain libc calls on our own memory
    unsafe {
        let time = seconds();
        let mut now: libc::tm = std::mem::zeroed();
        libc::localtime_r(&time, &mut now);
        let to = |year: i32| {
            let mut t: libc::tm = std::mem::zeroed();
            (t.tm_year, t.tm_mon, t.tm_mday, t.tm_hour, t.tm_min, t.tm_isdst) = (year - 1900, month - 1, day, hour, minute, -1);
            libc::mktime(&mut t)
        };
        let this = now.tm_year + 1900;
        // the whole day counts as the day
        let next = year.map_or_else(|| if to(this) + 86_400 > time { to(this) } else { to(this + 1) }, to);
        Some((next - time).max(0))
    }
}

/// The month that many from now: its name, and its weeks in columns of three letters, each with the column that is today.
pub fn month(from_now: i32, sunday: bool) -> (String, Vec<(String, Option<u8>)>) {
    // SAFETY: plain libc calls on our own memory
    let (now, first, days, name) = unsafe {
        let time = seconds();
        let mut now: libc::tm = std::mem::zeroed();
        libc::localtime_r(&time, &mut now);
        // noon, so a change of the clocks doesn't matter; the day before the next month is the last of this one
        let day = |month: i32, day: i32| {
            let mut t: libc::tm = std::mem::zeroed();
            (t.tm_year, t.tm_mon, t.tm_mday, t.tm_hour, t.tm_isdst) = (now.tm_year, now.tm_mon + month, day, 12, -1);
            libc::mktime(&mut t);
            t
        };
        let (first, last) = (day(from_now, 1), day(from_now + 1, 0));
        let mut buffer = [0u8; 64];
        let len = libc::strftime(buffer.as_mut_ptr().cast(), buffer.len(), c"%B %Y".as_ptr(), &first);
        (now.tm_mday, first.tm_wday, last.tm_mday, String::from_utf8_lossy(&buffer[..len]).into_owned())
    };
    (name, weeks(if sunday { first } else { (first + 6) % 7 }, days, (from_now == 0).then_some(now), sunday))
}

/// `first` is the column of the first day.
fn weeks(first: i32, days: i32, today: Option<i32>, sunday: bool) -> Vec<(String, Option<u8>)> {
    let names = if sunday { "Su  Mo  Tu  We  Th  Fr  Sa" } else { "Mo  Tu  We  Th  Fr  Sa  Su" };
    let week = |week: i32| {
        let day = |column: i32| Some(week * 7 + column - first + 1).filter(|d| (1..=days).contains(d));
        let text = (0..7).map(|c| day(c).map_or("  ".into(), |d| format!("{d:>2}"))).collect::<Vec<_>>().join("  ");
        (text, (0..7).find(|c| today.is_some() && day(*c) == today).map(|c| c as u8))
    };
    // always six, so the lines below don't jump from month to month
    std::iter::once((names.into(), None)).chain((0..6).map(week)).collect()
}

static APPS: AtomicBool = AtomicBool::new(false);

/// How loud each app is, is only asked for while somebody looks.
pub fn listen_to_apps(on: bool) {
    APPS.store(on, Relaxed);
}

/// Seconds since 1970. `libc::time` may be a few milliseconds behind, and a new second would be shown one second late.
fn seconds() -> libc::time_t {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |t| t.as_secs() as libc::time_t)
}

/// Local time, in the way of `date +format`.
pub fn clock(format: &std::ffi::CStr) -> String {
    let mut buffer = [0u8; 256];
    // SAFETY: plain libc calls on our own memory; strftime writes at most the buffer's length
    let len = unsafe {
        let now = seconds();
        let mut parts: libc::tm = std::mem::zeroed();
        libc::localtime_r(&now, &mut parts);
        libc::strftime(buffer.as_mut_ptr().cast(), buffer.len(), format.as_ptr(), &parts)
    };
    String::from_utf8_lossy(&buffer[..len]).into_owned()
}

/// A text with `{user}`, `{host}`, `{up}` and the codes of a clock in it, such as `%H:%M`.
pub fn filled(text: &str) -> String {
    if !text.contains(['{', '%']) {
        return text.into();
    }
    let up = || match uptime() { m @ 0..60 => format!("{m}m"), m => format!("{}h {}m", m / 60, m % 60) };
    let host = || std::fs::read_to_string("/proc/sys/kernel/hostname").unwrap_or_default().trim().to_string();
    // a name with a % in it is no code
    let mut text = text.to_string();
    for (word, what) in [("{user}", &(|| std::env::var("USER").unwrap_or_default()) as &dyn Fn() -> String), ("{host}", &host), ("{up}", &up)] {
        if text.contains(word) {
            text = text.replace(word, &what().replace('%', "%%"));
        }
    }
    if !text.contains('%') {
        return text;
    }
    std::ffi::CString::new(text.as_str()).map(|format| clock(&format)).ok().filter(|t| !t.is_empty()).unwrap_or(text)
}

/// Minutes since midnight, here.
pub fn minute_of_day() -> i32 {
    let text = clock(c"%H %M");
    let mut parts = text.split(' ').map(|n| n.parse().unwrap_or(0));
    parts.next().unwrap_or(0) * 60 + parts.next().unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Whatever is measured, the bar stays as wide as it is.
    #[test]
    fn days_to_come() {
        let day = 86_400;
        assert!(until("01-01").is_some_and(|n| n <= 366 * day) && until("2000-01-01") == Some(0));
        let today = clock(c"%m-%d");
        assert_eq!(until(&format!("{today} 00:00")), Some(0), "all of the day is the day");
        assert!(until(&clock(c"%Y-12-31 23:59")).is_some_and(|n| n > 0));
        for bad in ["", "x", "13-01", "00-10", "2027-01", "1-2-3-4", "12-24 25:00", "12-24 1", "99999-01-01", "-1", "2147483647-01-01"] {
            assert!(until(bad).is_none(), "{bad}");
        }
    }

    #[test]
    fn always_as_wide() {
        let mut s = Stats { ram_total: 15.6, ..Stats::default() };
        for i in 0..90 {
            s.add_cpu(i);
            s.ram_gib = i as f32 / 6.0;
            assert_eq!((s.cpu.len(), s.ram_text().len()), (HISTORY, 5));
        }
        assert_eq!((s.cpu[0], s.cpu[HISTORY - 1]), (30, 89), "the newest is on the right");
    }

    #[test]
    fn batteries() {
        let dir = std::env::temp_dir().join(format!("runewm-power-{}", std::process::id()));
        let supply = |name: &str, all: &[(&str, &str)]| {
            std::fs::create_dir_all(dir.join(name)).unwrap();
            all.iter().for_each(|(file, text)| std::fs::write(dir.join(name).join(file), format!("{text}\n")).unwrap());
        };
        supply("AC", &[("type", "Mains"), ("online", "1")]);
        supply("mouse", &[("type", "Battery"), ("scope", "Device"), ("capacity", "5"), ("status", "Discharging")]);
        assert_eq!(battery(&dir), None);
        supply("BAT0", &[("type", "Battery"), ("capacity", "80"), ("status", "Full")]);
        assert_eq!(battery(&dir), Some((80, true)));
        supply("BAT1", &[("type", "Battery"), ("capacity", "40"), ("status", "Discharging")]);
        assert_eq!(battery(&dir), Some((60, false)));
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(battery(&dir), None);
    }

    #[test]
    fn numbers() {
        assert_eq!(busy((100, 50), (200, 125)), 25);
        assert_eq!(busy((100, 50), (100, 50)), 0);
        assert_eq!(busy((200, 50), (100, 90)), 0);
        assert_eq!(ram("MemTotal: 16777216 kB\nMemFree: 1 kB\nMemAvailable:    8388608 kB\n"), (8.0, 16.0));
        assert_eq!(clock(c"%H:%M").len(), 5);
        let dev = "Inter-| Receive\n  lo: 9 1 0 0 0 0 0 0 9 1\neth0: 100 2 0 0 0 0 0 0 50 1 0\nwlan0:7 1 0 0 0 0 0 0 3 1\n";
        assert_eq!(traffic(dev, |n| n != "lo"), (107, 53));
    }

    #[test]
    fn calendar() {
        // a month of 31 days that begins on a Friday
        let all = weeks(4, 31, Some(3), false);
        assert_eq!(all.len(), 7);
        assert_eq!(all[1], ("                 1   2   3".into(), Some(6)));
        assert_eq!(all[2], (" 4   5   6   7   8   9  10".into(), None));
        assert_eq!(all[5].0, "25  26  27  28  29  30  31");
        assert!(all[6].0.trim().is_empty());
        assert_eq!(month(0, false).1.iter().filter(|w| w.1.is_some()).count(), 1, "today is in this month");
        assert!(month(1, false).1.iter().all(|w| w.1.is_none()));
    }

    /// The bar looks exactly when a new second begins, and has to see that one.
    #[test]
    fn clock_is_never_behind() {
        let since = || SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
        let begin = Instant::now();
        while begin.elapsed() < Duration::from_millis(1100) {
            let (before, text, after) = (since().as_secs(), clock(c"%s"), since().as_secs());
            assert!((before..=after).contains(&text.parse().unwrap()), "{text} at {before}");
        }
    }
}
