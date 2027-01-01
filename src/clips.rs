//! What was copied before, only in memory, and only if the user wants that. Never what an app calls a secret.

use std::{
    collections::VecDeque,
    fs::File,
    io::{Read, Write},
    os::fd::{AsRawFd, OwnedFd},
    sync::{Arc, atomic::{AtomicBool, Ordering::Relaxed}},
    time::{Duration, Instant},
};

use smithay::{
    reexports::calloop::channel,
    utils::IsAlive,
    wayland::selection::{
        SelectionSource, SelectionTarget,
        data_device::{current_data_device_selection_userdata, request_data_device_client_selection, set_data_device_selection},
    },
    xwayland::xwm::X11Wm,
};

use crate::{
    menu::{Choice, Item},
    state::Rune,
    text::text_cols,
};

/// the longest text that is kept
pub const LONGEST: usize = 1 << 20;
/// all of them together
const MOST: usize = 8 << 20;
/// how text is called, the best name first
pub const TEXT: [&str; 5] = ["text/plain;charset=utf-8", "UTF8_STRING", "text/plain", "TEXT", "STRING"];
/// password managers say this about what they copy
const SECRET: &str = "x-kde-passwordManagerHint";

/// An app has left since anybody looked.
pub static LEFT: AtomicBool = AtomicBool::new(false);

#[derive(Default)]
pub struct Clips {
    /// the newest first
    all: VecDeque<Arc<str>>,
    /// as which kind of text the newest can be read, if it is one
    kind: Option<&'static str>,
    /// where the newest is from, if that was a Wayland app
    source: Option<SelectionSource>,
    /// how often something was copied; an answer to an older one comes too late
    count: u64,
    /// the first of all is the last thing that was copied, and not a picture or a secret since
    latest: bool,
}

impl Clips {
    /// Only so many from now on. What is too much is forgotten at once.
    pub fn at_most(&mut self, most: usize) {
        self.all.truncate(most);
        self.latest &= most > 0;
    }

    fn forget(&mut self, which: Option<&str>) {
        // an older one says nothing about what is in the clipboard
        self.latest &= which.is_some_and(|text| self.all.front().is_some_and(|newest| **newest != *text));
        self.all.retain(|t| which.is_some_and(|text| **t != *text));
    }

    fn keep(&mut self, text: Arc<str>, most: usize) {
        if most == 0 || text.trim().is_empty() || text.len() > LONGEST {
            return;
        }
        self.all.retain(|old| *old != text);
        self.all.push_front(text);
        self.latest = true;
        self.all.truncate(most);
        while self.all.iter().map(|t| t.len()).sum::<usize>() > MOST {
            self.all.pop_back();
        }
    }

    pub fn items(&self, most: usize) -> Vec<Item> {
        if most == 0 {
            return vec![Item::new("Remember what I copy", "until you log out", Choice::Remember).with_icon('\u{f014c}')];
        }
        let mut all: Vec<Item> = self.all.iter().map(|text| {
            let words: String = text.chars().take(4000).collect::<String>().to_lowercase();
            Item::new(one_line(text), size(text), Choice::Clip(text.clone())).with_icon(sign(text)).found_by(words)
        }).collect();
        if !all.is_empty() {
            all.push(Item::new("Forget all of it", "", Choice::Forget(None)).with_icon('\u{f0a7a}'));
        }
        all
    }
}

/// The beginning of it, without tabs and new lines.
fn one_line(text: &str) -> String {
    text.split_whitespace().take(60).collect::<Vec<_>>().join(" ").chars().take(300).collect()
}

/// More than can be seen in one line.
fn size(text: &str) -> String {
    match (text.trim().lines().count(), text_cols(text.trim())) {
        (2.., _) => format!("{} lines", text.trim().lines().count()),
        (_, 60..) => format!("{} letters", text.trim().chars().count()),
        _ => String::new(),
    }
}

/// What kind of text it is.
fn sign(text: &str) -> char {
    let text = text.trim();
    let one = !text.contains(char::is_whitespace);
    match text {
        _ if one && (text.starts_with("https://") || text.starts_with("http://")) => '\u{f0337}',
        _ if one && text.contains('@') && text.contains('.') => '\u{f01ee}',
        _ if one && text.strip_prefix('#').is_some_and(|c| matches!(c.len(), 3 | 6 | 8) && c.chars().all(|c| c.is_ascii_hexdigit())) => '\u{f03d8}',
        _ if text.starts_with('/') || text.starts_with("~/") || text.starts_with("file://") => '\u{f0214}',
        _ if text.contains('\n') => '\u{f09a8}',
        _ => '\u{f0284}',
    }
}

/// Everything out of a pipe, unless it is too much or takes too long.
pub fn drain(mut from: File, longest: usize, within: Duration) -> Option<Vec<u8>> {
    let (start, mut all, mut part) = (Instant::now(), Vec::new(), [0; 16384]);
    loop {
        let left = within.checked_sub(start.elapsed())?;
        let mut wait = libc::pollfd { fd: from.as_raw_fd(), events: libc::POLLIN, revents: 0 };
        // SAFETY: one pollfd, and the file is open as long as this runs
        if unsafe { libc::poll(&mut wait, 1, left.as_millis() as i32 + 1) } < 1 {
            continue;
        }
        match from.read(&mut part) {
            Ok(0) => return Some(all),
            Ok(n) if all.len() + n <= longest => all.extend(&part[..n]),
            _ => return None,
        }
    }
}

/// Hands a text to an app that wants to paste it.
/// shortcut: a thread waits as long as the app doesn't read; give it a time limit if one ever hangs for real
pub fn hand_over(text: Arc<str>, fd: OwnedFd) {
    // most apps give us a pipe that doesn't wait, and a long text would end where it is full
    // SAFETY: only changes how writes to a file behave that is open and ours
    unsafe { libc::fcntl(fd.as_raw_fd(), libc::F_SETFL, 0) };
    std::thread::spawn(move || {
        let _ = File::from(fd).write_all(text.as_bytes());
    });
}

impl Rune {
    fn clips_most(&self) -> usize {
        self.config.look.lists.clips as usize
    }

    /// An app copied something, or cleared the clipboard. From an X11 app there is no source.
    pub fn copied(&mut self, source: Option<SelectionSource>, kinds: Vec<String>) {
        self.clips.count += 1;
        self.clips.source = source;
        self.clips.latest = false;
        self.clips.kind = TEXT.into_iter().find(|t| kinds.iter().any(|k| k == t));
        if self.clips_most() == 0 || self.clips.kind.is_none() || kinds.iter().any(|k| k == SECRET) {
            return;
        }
        let count = self.clips.count;
        // smithay takes it only after this
        self.handle.insert_idle(move |state| if state.clips.count == count {
            state.read_clip(|state, text| {
                let most = state.clips_most();
                state.clips.keep(text, most);
                // it was so quick to go that this is all that is left of it
                state.keep_after_all();
                state.renew_clips();
            })
        });
    }

    /// Puts what is in the clipboard where somebody writes in one of our menus.
    pub fn paste_here(&mut self) {
        let put = |state: &mut Rune, text: Arc<str>| {
            if let Some(menu) = &mut state.ui.menu {
                menu.put(&text);
                state.queue_redraw();
            }
        };
        match self.own_clip() {
            Some(text) => put(self, text),
            None => self.read_clip(put),
        }
    }

    /// Asks whoever copied something for the text, and does something with it once it is here.
    fn read_clip(&mut self, then: impl Fn(&mut Rune, Arc<str>) + 'static) {
        let (Some(kind), count) = (self.clips.kind.map(String::from), self.clips.count) else { return };
        let Ok((reader, writer)) = std::io::pipe() else { return };
        let from_x11 = self.clips.source.is_none();
        let asked = match &mut self.x11.wm {
            Some(wm) if from_x11 => wm.send_selection(SelectionTarget::Clipboard, kind, writer.into(), self.handle.clone()).is_ok(),
            _ => request_data_device_client_selection(&self.seat, kind, writer.into()).is_ok(),
        };
        let (out, news) = channel::channel::<Vec<u8>>();
        let added = self.handle.insert_source(news, move |event, _, state| {
            if let channel::Event::Msg(data) = event && let Ok(text) = String::from_utf8(data) && state.clips.count == count {
                then(state, text.into());
            }
        });
        if asked && added.is_ok() {
            std::thread::spawn(move || {
                if let Some(data) = drain(File::from(OwnedFd::from(reader)), LONGEST, Duration::from_secs(5)) {
                    let _ = out.send(data);
                }
            });
        }
    }

    /// Puts a text into the clipboard, for all apps.
    pub fn copy(&mut self, text: Arc<str>) {
        let kinds: Vec<String> = TEXT.iter().map(|t| t.to_string()).collect();
        self.clips.count += 1;
        (self.clips.source, self.clips.kind) = (None, Some(TEXT[0]));
        if let Some(wm) = &mut self.x11.wm {
            offer(wm, kinds.clone());
        }
        let most = self.clips_most();
        self.clips.keep(text.clone(), most);
        set_data_device_selection(&self.dh, &self.seat, kinds, Some(text));
    }

    /// The text that is in the clipboard, if it is ours.
    pub fn own_clip(&self) -> Option<Arc<str>> {
        current_data_device_selection_userdata(&self.seat).and_then(|text| text.clone())
    }

    /// An app is gone, and maybe what was copied from it, too. We still know it.
    pub fn save_clip(&mut self) {
        if LEFT.swap(false, Relaxed) {
            self.keep_after_all();
        }
    }

    /// If nothing is known of what was copied, it may still be on its way: then the source stays until it is here.
    fn keep_after_all(&mut self) {
        if self.clips.source.as_ref().is_some_and(|s| !s.alive()) {
            self.last_clip();
        }
    }

    /// The last text comes back into the clipboard, if it was the last thing that was copied.
    pub fn last_clip(&mut self) -> bool {
        let text = self.clips.all.front().filter(|_| self.clips_most() > 0 && self.clips.latest).cloned();
        text.map(|text| self.copy(text)).is_some()
    }

    pub fn forget_clip(&mut self, which: Option<Arc<str>>) {
        self.clips.forget(which.as_deref());
        self.renew_clips();
    }

    pub fn renew_clips(&mut self) {
        let (items, now) = (self.clips.items(self.clips_most()), self.time());
        if let Some(menu) = self.ui.menu.as_mut().filter(|m| m.kind == crate::menu::Kind::Clips) {
            menu.other(items, &self.config.look, now);
            self.queue_redraw();
        }
    }
}

fn offer(wm: &mut X11Wm, kinds: Vec<String>) {
    if let Err(err) = wm.new_selection(SelectionTarget::Clipboard, Some(kinds)) {
        tracing::warn!("could not offer the clipboard to X11 apps: {err}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_the_newest() {
        let mut clips = Clips::default();
        for text in ["one", "two", "  \n ", "three", "one", "four"] {
            clips.keep(text.into(), 3);
        }
        assert_eq!(clips.all.iter().map(|t| &**t).collect::<Vec<_>>(), ["four", "one", "three"]);
        clips.keep("x".repeat(LONGEST + 1).into(), 3);
        assert_eq!(clips.all.len(), 3, "too long");
        (0..20).for_each(|n| clips.keep(n.to_string().repeat(LONGEST / 2).into(), 100));
        assert!(clips.all.iter().map(|t| t.len()).sum::<usize>() <= MOST && clips.all.len() > 5);
        clips.keep("off".into(), 0);
        assert!(!clips.all.iter().any(|t| &**t == "off"));
        assert_eq!(Clips::default().items(5).len(), 0);
        assert_eq!(clips.items(0).len(), 1);
    }

    #[test]
    fn forgets() {
        let mut clips = Clips::default();
        ["one", "two", "three"].iter().for_each(|t| clips.keep((*t).into(), 9));
        clips.forget(Some("one"));
        assert!(clips.latest && clips.all.len() == 2, "three is still in the clipboard");
        clips.forget(Some("three"));
        assert!(!clips.latest && clips.all.len() == 1);
        clips.keep("four".into(), 9);
        clips.at_most(1);
        assert!(clips.latest && clips.all.len() == 1);
        clips.at_most(0);
        assert!(!clips.latest && clips.all.is_empty());
        clips.keep("five".into(), 9);
        clips.forget(None);
        assert!(!clips.latest && clips.all.is_empty());
    }

    #[test]
    fn all_of_a_long_text() {
        let (mut reader, writer) = std::io::pipe().unwrap();
        // SAFETY: the pipe is open
        unsafe { libc::fcntl(writer.as_raw_fd(), libc::F_SETFL, libc::O_NONBLOCK) };
        hand_over("x".repeat(300_000).into(), writer.into());
        std::thread::sleep(Duration::from_millis(50));
        let mut all = Vec::new();
        reader.read_to_end(&mut all).unwrap();
        assert_eq!(all.len(), 300_000);
    }

    #[test]
    fn says_what_it_is() {
        assert_eq!(one_line("  a\n\tb   c \n"), "a b c");
        assert_eq!((size("a\nb\n"), size("short"), size(&"x".repeat(70))), ("2 lines".into(), String::new(), "70 letters".into()));
        let signs: Vec<char> = ["https://a.b/c", "#ff00aa", "#hello!", "/etc/fstab", "some words"].map(sign).into();
        assert_eq!(signs, ['\u{f0337}', '\u{f03d8}', '\u{f0284}', '\u{f0214}', '\u{f0284}']);
    }

    #[test]
    fn nobody_waits_for_ever() {
        let (reader, mut writer) = std::io::pipe().unwrap();
        writer.write_all(b"half of").unwrap();
        // the app never closes its end
        assert_eq!(drain(File::from(OwnedFd::from(reader)), 100, Duration::from_millis(50)), None);
        let (reader, mut writer) = std::io::pipe().unwrap();
        writer.write_all(b"all of it").unwrap();
        drop(writer);
        assert_eq!(drain(File::from(OwnedFd::from(reader)), 100, Duration::from_secs(5)).as_deref(), Some(b"all of it".as_slice()));
        let (reader, mut writer) = std::io::pipe().unwrap();
        writer.write_all(b"too much").unwrap();
        assert_eq!(drain(File::from(OwnedFd::from(reader)), 4, Duration::from_secs(5)), None);
    }
}
