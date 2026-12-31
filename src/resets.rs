//! Back to how it was at first: one setting, a page, or everything. The last time can be taken back.

use crate::{
    config::{Config, template, with_all, without},
    settings::{self, What},
    source,
};
use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq)]
pub enum Reset {
    /// these settings
    Of(Vec<&'static str>),
    All,
    /// takes the last one back
    Undo,
}

fn kept() -> PathBuf {
    crate::log_path().with_file_name("before-reset")
}

/// Everything the file itself says, in order.
fn own(text: &str) -> Vec<(String, String)> {
    source::read(text, &Config::dir()).lines.into_iter().filter(|l| l.own).map(|l| (l.key, l.value)).collect()
}

/// The text of the settings with these as they were at first.
fn cleared(text: &str, keys: &[&str]) -> String {
    let (template, usual) = (template(), Config::default());
    let theirs: Vec<String> = source::read(text, &Config::dir()).lines.into_iter().filter(|l| !l.own).map(|l| l.key).collect();
    let mut text = text.to_string();
    for key in keys {
        text = without(&text, key, &template);
        // an included file still says something else, so ours has to come after it
        if let Some(s) = settings::find(key).filter(|s| s.what != What::Lines && theirs.iter().any(|k| k == key)) {
            // a colour is the one of the theme again, whichever that is
            let value = if s.what == What::Colour { String::new() } else { usual.value(key) };
            text += &format!("{}\n", format!("{key} = {value}").trim_end());
        }
    }
    text
}

/// The text from before a reset, word for word, and in it whatever was set since then.
fn restored(now: &str, before: &str, after: &str) -> String {
    let (new, old) = (own(now), own(after));
    let said = |all: &[(String, String)], key: &str| all.iter().filter(|(k, _)| k == key).map(|(_, v)| v.clone()).collect::<Vec<_>>();
    let mut keys: Vec<&String> = new.iter().chain(&old).map(|(key, _)| key).collect();
    keys.sort();
    keys.dedup();
    let mut text = before.to_string();
    for key in keys {
        let value = said(&new, key);
        if value != said(&old, key) {
            text = with_all(&text, key, &value);
        }
    }
    // words and files are not settings, but may be new as well
    for line in now.lines().filter(|l| l.split_once('=').is_some_and(|(key, _)| key.trim() == "include" || key.trim().starts_with('$'))) {
        if ![after, before].iter().any(|t| t.lines().any(|l| l == line)) {
            text += &format!("{line}\n");
        }
    }
    text
}

/// What is kept: the text before the reset and the one after it, with the length of the first above them.
fn pack(before: &str, after: &str) -> String {
    format!("{}\n{before}{after}", before.len())
}

fn unpack(kept: &str) -> Option<(&str, &str)> {
    let (long, both) = kept.split_once('\n')?;
    both.split_at_checked(long.parse().ok()?)
}

/// Whether there is something to take back.
pub fn can_undo() -> bool {
    !cfg!(test) && kept().exists()
}

/// What the file will say.
pub fn plan(which: &Reset) -> Result<String, String> {
    let now = std::fs::read_to_string(Config::path()).unwrap_or_else(|_| template());
    Ok(match which {
        Reset::Of(keys) => cleared(&now, keys),
        Reset::All => template(),
        Reset::Undo => {
            let kept = source::load(&kept()).map_err(|_| "there is nothing to take back")?;
            let (before, after) = unpack(&kept).ok_or("there is nothing to take back")?;
            restored(&now, before, after)
        }
    })
}

/// Writes it, and keeps what was there.
pub fn carry_out(which: &Reset, new: String) -> Result<(), String> {
    let place = |err: std::io::Error| format!("{}: {err}", kept().display());
    if *which != Reset::Undo {
        // without a way back nothing is taken away
        let now = std::fs::read_to_string(Config::path()).unwrap_or_else(|_| template());
        std::fs::create_dir_all(kept().parent().unwrap()).and_then(|()| std::fs::write(kept(), pack(&now, &new))).map_err(place)?;
    }
    Config::rewrite(|_| new).map_err(|err| format!("{}: {err}", Config::path().display()))?;
    // only once it is back where it belongs
    if *which == Reset::Undo { std::fs::remove_file(kept()).map_err(place) } else { Ok(()) }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MINE: &str = "# mine\ngaps = 3\nradius = 20\nbind = super+x = close\nbind = super+y = close\nsignature = me\n";

    #[test]
    fn some_or_all() {
        let one = cleared(MINE, &["gaps", "bind"]);
        let now = Config::parse(&one).0;
        assert_eq!((now.value("gaps"), now.values("bind").len(), now.value("radius")), (Config::default().value("gaps"), 0, "20".into()), "{one}");
        assert!(one.contains("# mine") && one.contains("signature = me"));
        // a second time changes nothing
        assert_eq!(cleared(&one, &["gaps", "bind"]), one);
    }

    #[test]
    fn and_back() {
        let one = cleared(MINE, &["gaps", "bind", "radius"]);
        assert_eq!(restored(&one, MINE, &one), MINE, "word for word");
        // something was set meanwhile: that stays, and the others are back
        let two = crate::config::with(&one, "radius", "5");
        let back = Config::parse(&restored(&two, MINE, &one)).0;
        assert_eq!((back.value("gaps"), back.values("bind").len(), back.value("radius"), back.value("signature")), ("3".into(), 2, "5".into(), "me".into()));
        let all = Config::parse(&restored(&crate::config::with(&template(), "border", "4"), MINE, &template())).0;
        assert_eq!((all.value("gaps"), all.values("bind").len(), all.value("border")), ("3".into(), 2, "4".into()));
        // words, other files and comments come back too, and new ones stay
        let rich = "# my pink\n$pink = #ff9ec4\ninclude = rice.conf\naccent = $pink\n";
        let now = crate::config::with(&template(), "gaps", "7") + "$blue = #0000ff\n";
        assert_eq!(restored(&now, rich, &template()), format!("{rich}gaps = 7\n$blue = #0000ff\n"));
        assert_eq!(unpack(&pack("ä\n1\n", "b\n")), Some(("ä\n1\n", "b\n")));
        assert_eq!([unpack(""), unpack("9\nx"), unpack("1\nä"), unpack("abc\nx")], [None; 4]);
    }
}
