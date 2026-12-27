//! CPU, memory and volume for the bar, gathered on a thread of their own so a slow answer never holds up a frame.

use std::{
    collections::VecDeque,
    path::Path,
    process::{Command, Stdio},
    sync::mpsc,
    time::Duration,
};

use smithay::reexports::calloop::{LoopHandle, channel};

use crate::state::Rune;

/// how many measurements the bar shows
const HISTORY: usize = 10;

#[derive(Clone, Debug, PartialEq)]
pub struct Stats {
    /// percent, newest last; always as many, so the bar never has to make room
    pub cpu: VecDeque<u8>,
    pub ram_gib: f32,
    /// all there is
    pub ram_total: f32,
    /// percent, and whether it is muted
    pub volume: Option<(u32, bool)>,
    /// percent, and whether it is being charged; nothing on a computer without one
    pub battery: Option<(u8, bool)>,
}

impl Default for Stats {
    fn default() -> Self {
        Self { cpu: VecDeque::from([0; HISTORY]), ram_gib: 0.0, ram_total: 0.0, volume: None, battery: None }
    }
}

impl Stats {
    fn add_cpu(&mut self, percent: u8) {
        self.cpu.pop_front();
        self.cpu.push_back(percent);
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
            state.ui.stats = stats;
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
        loop {
            // being poked early only refreshes the volume
            let tick = matches!(poked.recv_timeout(Duration::from_secs(2)), Err(mpsc::RecvTimeoutError::Timeout));
            if tick {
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
            stats.volume = volume();
            stats.battery = battery(Path::new("/sys/class/power_supply"));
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
    /// Says so before the light goes out.
    fn warn_of_battery(&mut self, before: Option<(u8, bool)>, now: Option<(u8, bool)>) {
        let (Some((now, false)), before) = (now, before.map_or(100, |(b, charging)| if charging { 100 } else { b })) else { return };
        if [15, 7, 3].iter().any(|mark| now <= *mark && before > *mark) {
            self.warn(&format!("The battery is at {now}%"), "Time to plug it in.");
        }
    }
}

fn volume() -> Option<(u32, bool)> {
    let out = Command::new("wpctl").args(["get-volume", "@DEFAULT_AUDIO_SINK@"]).stdin(Stdio::null()).output().ok()?;
    parse_volume(&String::from_utf8_lossy(&out.stdout))
}

fn parse_volume(text: &str) -> Option<(u32, bool)> {
    let level: f32 = text.strip_prefix("Volume:")?.split_whitespace().next()?.parse().ok()?;
    Some(((level * 100.0).round() as u32, text.contains("MUTED")))
}

/// Local time, in the way of `date +format`.
pub fn clock(format: &std::ffi::CStr) -> String {
    let mut buffer = [0u8; 256];
    // SAFETY: plain libc calls on our own memory; strftime writes at most the buffer's length
    let len = unsafe {
        let now = libc::time(std::ptr::null_mut());
        let mut parts: libc::tm = std::mem::zeroed();
        libc::localtime_r(&now, &mut parts);
        libc::strftime(buffer.as_mut_ptr().cast(), buffer.len(), format.as_ptr(), &parts)
    };
    String::from_utf8_lossy(&buffer[..len]).into_owned()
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
    fn always_as_wide() {
        let mut s = Stats { ram_total: 15.6, ..Stats::default() };
        for i in 0..30 {
            s.add_cpu(i);
            s.ram_gib = i as f32 / 2.0;
            assert_eq!((s.cpu.len(), s.ram_text().len()), (HISTORY, 5));
        }
        assert_eq!((s.cpu[0], s.cpu[HISTORY - 1]), (20, 29), "the newest is on the right");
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
        assert_eq!(parse_volume("Volume: 0.45\n"), Some((45, false)));
        assert_eq!(parse_volume("Volume: 1.00 [MUTED]\n"), Some((100, true)));
        assert_eq!(parse_volume("oops"), None);
        assert_eq!(clock(c"%H:%M").len(), 5);
    }
}
