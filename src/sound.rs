//! The speakers and microphones for the settings window, through wpctl.

use std::{collections::BTreeMap, process::{Command, Stdio}, sync::Mutex};

use smithay::reexports::calloop::channel;

use crate::{lists::Choices, settings::List, state::Rune};

#[derive(Clone, Debug, PartialEq)]
pub struct Device {
    pub id: u32,
    pub name: String,
    /// percent
    pub volume: u32,
    pub muted: bool,
    /// the one that is used
    pub on: bool,
}

/// An app that plays something, or listens.
#[derive(Clone, Debug, PartialEq)]
pub struct Voice {
    pub id: u32,
    pub name: String,
    pub volume: u32,
    pub muted: bool,
    pub listens: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sound {
    pub speakers: Vec<Device>,
    pub microphones: Vec<Device>,
    pub apps: Vec<Voice>,
}

impl Sound {
    /// What `wpctl status` says.
    fn read(text: &str) -> Self {
        let mut sound = Self::default();
        let mut list: Option<&mut Vec<Device>> = None;
        let mut apps = false;
        for whole in text.lines().skip_while(|l| *l != "Audio").skip(1).take_while(|l| !l.is_empty()) {
            let line = whole.trim_matches(|c: char| " │├└─".contains(c));
            if let Some(head) = line.strip_suffix(':') {
                apps = head == "Streams";
                list = match head {
                    "Sinks" => Some(&mut sound.speakers),
                    "Sources" => Some(&mut sound.microphones),
                    _ => None,
                };
            } else if apps {
                // what goes in and out of an app stands further to the right, below its name
                let inner = whole.chars().take_while(|c| !c.is_ascii_digit()).count() > 10;
                match line.split_once(". ") {
                    Some((_, port)) if inner => if let Some(app) = sound.apps.last_mut() { app.listens |= port.starts_with("input_") },
                    Some((id, name)) => if let Ok(id) = id.parse() { sound.apps.push(Voice { id, name: name.trim().into(), volume: 100, muted: false, listens: false }) },
                    None => {}
                }
            } else if let Some(list) = &mut list
                && let Some(device) = Device::read(line)
            {
                list.push(device);
            }
        }
        // two of the same name need to be told apart
        for i in 1..sound.apps.len() {
            let same = sound.apps[..i].iter().filter(|a| a.name.split(" #").next() == Some(&sound.apps[i].name)).count();
            if same > 0 {
                sound.apps[i].name += &format!(" #{}", same + 1);
            }
        }
        sound
    }

    /// Asks for all of it; how loud each app is takes a question for each.
    pub fn ask(apps: bool) -> Self {
        let ask = |args: &[&str]| {
            let done = Command::new("wpctl").args(args).stdin(Stdio::null()).stderr(Stdio::null()).output();
            done.map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default()
        };
        let mut sound = Self::read(&ask(&["status"]));
        if apps {
            for app in &mut sound.apps {
                (app.volume, app.muted) = parse_volume(&ask(&["get-volume", &app.id.to_string()])).unwrap_or((100, false));
            }
        }
        sound
    }

    /// Changes what is shown for a device or an app, before it is really done.
    pub fn show(&mut self, id: u32, change: impl FnOnce(&mut u32, &mut bool)) {
        let devices = self.speakers.iter_mut().chain(&mut self.microphones).map(|d| (d.id, &mut d.volume, &mut d.muted));
        if let Some((_, volume, muted)) = devices.chain(self.apps.iter_mut().map(|a| (a.id, &mut a.volume, &mut a.muted))).find(|(i, ..)| *i == id) {
            change(volume, muted);
        }
    }

    /// The same for the one that is used.
    pub fn take(&mut self, id: u32) {
        for side in [&mut self.speakers, &mut self.microphones] {
            if side.iter().any(|d| d.id == id) {
                side.iter_mut().for_each(|d| d.on = d.id == id);
            }
        }
    }

    /// Whether this is a setting of the sound page.
    pub fn knows(&self, key: &str) -> bool {
        crate::settings::PAGES.iter().flat_map(|p| p.groups).flat_map(|g| g.all).any(|s| s.live && s.key == key)
    }

    fn side(&self, key: &str) -> &[Device] {
        if key.starts_with("speakers") { &self.speakers } else { &self.microphones }
    }

    fn on(&self, key: &str) -> Option<&Device> {
        self.side(key).iter().find(|d| d.on)
    }

    /// A setting of the sound page, as it is now.
    pub fn value(&self, key: &str) -> String {
        let on = self.on(key);
        if key.ends_with("_volume") { on.map_or(0, |d| d.volume).to_string() } else { on.map_or(String::new(), |d| d.name.clone()) }
    }

    pub fn choices(&self, list: List) -> Choices {
        let all = if list == List::Speakers { &self.speakers } else { &self.microphones };
        all.iter().map(|d| (d.name.clone(), d.name.clone())).collect()
    }

    /// Shows the new value right away, and tells what wpctl has to be asked for it.
    pub fn set(&mut self, key: &str, value: &str) -> Option<Vec<String>> {
        let side = if key.starts_with("speakers") { &mut self.speakers } else { &mut self.microphones };
        if key.ends_with("_volume") {
            let device = side.iter_mut().find(|d| d.on)?;
            device.volume = value.parse::<f32>().ok()?.clamp(0.0, 100.0) as u32;
            return Some(vec!["set-volume".into(), device.id.to_string(), format!("{}%", device.volume)]);
        }
        let id = side.iter().find(|d| d.name == value)?.id;
        side.iter_mut().for_each(|d| d.on = d.id == id);
        Some(vec!["set-default".into(), id.to_string()])
    }
}

impl Device {
    /// `*   53. Built-in Audio Analog Stereo        [vol: 0.70 MUTED]`
    fn read(line: &str) -> Option<Self> {
        let (on, line) = line.strip_prefix('*').map_or((false, line), |rest| (true, rest));
        let (id, rest) = line.trim().split_once(". ")?;
        let (name, volume) = rest.rsplit_once("[vol: ").unwrap_or((rest, "0"));
        let level: f32 = volume.split([' ', ']']).next()?.parse().unwrap_or(0.0);
        Some(Self { id: id.parse().ok()?, name: name.trim().into(), volume: (level * 100.0).round() as u32, muted: volume.contains("MUTED"), on })
    }
}

/// `Volume: 0.70 [MUTED]`
fn parse_volume(text: &str) -> Option<(u32, bool)> {
    let level: f32 = text.strip_prefix("Volume:")?.split_whitespace().next()?.parse().ok()?;
    Some(((level * 100.0).round() as u32, text.contains("MUTED")))
}

/// Sets a volume while it is being pulled: one question at a time, and always the newest wish.
pub fn pull(state: &Rune, id: u32, percent: i32) {
    static WISHES: Mutex<BTreeMap<u32, i32>> = Mutex::new(BTreeMap::new());
    static ONE: Mutex<()> = Mutex::new(());
    WISHES.lock().unwrap().insert(id, percent);
    let mut wpctl = state.command("wpctl");
    let poke = state.poke_stats.clone();
    std::thread::spawn(move || {
        let _turn = ONE.lock().unwrap_or_else(|err| err.into_inner());
        // somebody before us may have done it
        let Some((id, percent)) = WISHES.lock().unwrap().pop_first() else { return };
        let _ = wpctl.args(["set-volume", &id.to_string(), &format!("{percent}%")]).stdin(Stdio::null()).status();
        if WISHES.lock().unwrap().is_empty() {
            poke.map(|p| p.send(()));
        }
    });
}

impl Rune {
    /// Asks which devices there are; the settings window hears about it.
    pub fn look_for_sound(&mut self) {
        let (out, incoming) = channel::channel();
        let added = self.handle.insert_source(incoming, |event, _, state| {
            if let channel::Event::Msg(sound) = event
                && let Some(panel) = state.ui.menu.as_mut().and_then(|m| m.panel.as_mut())
            {
                panel.hear(sound);
                state.queue_redraw();
            }
        });
        if added.is_ok() {
            std::thread::spawn(move || { let _ = out.send(Sound::ask(false)); });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const STATUS: &str = "PipeWire 'pipewire-0' [1.6.12]
 └─ Clients:
        32. WirePlumber  [1.6.12]

Audio
 ├─ Devices:
 │      48. GA107 High Definition Audio Controller [alsa]
 │  
 ├─ Sinks:
 │      51. HDMI  2. Output                     [vol: 1.00]
 │  *   53. Built-in Audio Analog Stereo        [vol: 0.45 MUTED]
 │  
 ├─ Sources:
 │  *   54. Mic [USB]                           [vol: 0.70]
 │  
 └─ Streams:
        73. Chromium                                                    
             63. output_FR       > ALC897 Analog:playback_FR\t[active]
        75. Chromium                                                    
             64. output_FR       > ALC897 Analog:playback_FR\t[active]
        77. cava                                                        
             65. monitor_FL     
             81. input_FL        < ALC897 Analog:monitor_FL\t[active]

Video
 ├─ Sinks:
 │      99. Camera
";

    #[test]
    fn reads_and_changes() {
        let mut s = Sound::read(STATUS);
        let names = |all: &[Device]| all.iter().map(|d| (d.id, d.name.clone(), d.volume, d.on)).collect::<Vec<_>>();
        assert_eq!(names(&s.speakers), [(51, "HDMI  2. Output".to_string(), 100, false), (53, "Built-in Audio Analog Stereo".into(), 45, true)]);
        assert_eq!((s.speakers[1].muted, s.microphones[0].muted), (true, false));
        let apps: Vec<_> = s.apps.iter().map(|a| (a.id, a.name.as_str(), a.listens)).collect();
        assert_eq!(apps, [(73, "Chromium", false), (75, "Chromium #2", false), (77, "cava", true)]);
        assert_eq!((parse_volume("Volume: 0.42 [MUTED]\n"), parse_volume("nothing")), (Some((42, true)), None));
        assert_eq!(names(&s.microphones), [(54, "Mic [USB]".to_string(), 70, true)]);
        assert_eq!((s.value("speakers"), s.value("microphone_volume")), ("Built-in Audio Analog Stereo".to_string(), "70".to_string()));
        assert_eq!(s.set("speakers", "HDMI  2. Output").unwrap(), ["set-default", "51"]);
        assert_eq!(s.set("speakers_volume", "30").unwrap(), ["set-volume", "51", "30%"]);
        assert_eq!((s.value("speakers"), s.value("speakers_volume")), ("HDMI  2. Output".to_string(), "30".to_string()));
        assert_eq!(s.set("speakers", "gone"), None);
        assert_eq!(Sound::read("Could not connect to PipeWire"), Sound::default());
    }
}
