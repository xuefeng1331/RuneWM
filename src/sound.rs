//! The speakers and microphones for the settings window, through wpctl.

use std::process::Stdio;

use smithay::reexports::calloop::channel;

use crate::{lists::Choices, settings::List, state::Rune};

#[derive(Clone, Debug, PartialEq)]
pub struct Device {
    pub id: u32,
    pub name: String,
    /// percent
    pub volume: u32,
    /// the one that is used
    pub on: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sound {
    pub speakers: Vec<Device>,
    pub microphones: Vec<Device>,
}

impl Sound {
    /// What `wpctl status` says.
    fn read(text: &str) -> Self {
        let mut sound = Self::default();
        let mut list: Option<&mut Vec<Device>> = None;
        for line in text.lines().skip_while(|l| *l != "Audio").skip(1).take_while(|l| !l.is_empty()) {
            let line = line.trim_matches(|c: char| " │├└─".contains(c));
            if let Some(head) = line.strip_suffix(':') {
                list = match head {
                    "Sinks" => Some(&mut sound.speakers),
                    "Sources" => Some(&mut sound.microphones),
                    _ => None,
                };
            } else if let Some(list) = &mut list
                && let Some(device) = Device::read(line)
            {
                list.push(device);
            }
        }
        sound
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
        Some(Self { id: id.parse().ok()?, name: name.trim().into(), volume: (level * 100.0).round() as u32, on })
    }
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
            let mut wpctl = self.command("wpctl");
            std::thread::spawn(move || {
                let said = wpctl.arg("status").stdin(Stdio::null()).stderr(Stdio::null()).output();
                let _ = out.send(Sound::read(&said.map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default()));
            });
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

Video
 ├─ Sinks:
 │      99. Camera
";

    #[test]
    fn reads_and_changes() {
        let mut s = Sound::read(STATUS);
        let names = |all: &[Device]| all.iter().map(|d| (d.id, d.name.clone(), d.volume, d.on)).collect::<Vec<_>>();
        assert_eq!(names(&s.speakers), [(51, "HDMI  2. Output".to_string(), 100, false), (53, "Built-in Audio Analog Stereo".into(), 45, true)]);
        assert_eq!(names(&s.microphones), [(54, "Mic [USB]".to_string(), 70, true)]);
        assert_eq!((s.value("speakers"), s.value("microphone_volume")), ("Built-in Audio Analog Stereo".to_string(), "70".to_string()));
        assert_eq!(s.set("speakers", "HDMI  2. Output").unwrap(), ["set-default", "51"]);
        assert_eq!(s.set("speakers_volume", "30").unwrap(), ["set-volume", "51", "30%"]);
        assert_eq!((s.value("speakers"), s.value("speakers_volume")), ("HDMI  2. Output".to_string(), "30".to_string()));
        assert_eq!(s.set("speakers", "gone"), None);
        assert_eq!(Sound::read("Could not connect to PipeWire"), Sound::default());
    }
}
