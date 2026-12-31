//! Back to how it was at first: one setting, a page, or everything. The last time can be taken back.

use crate::{
    config::{Config, template, with_all, without},
    settings::{self, What},
    source,
};
use std::{hash::{DefaultHasher, Hash, Hasher}, path::PathBuf};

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

fn mark(text: &str) -> String {
    let mut hasher = DefaultHasher::new();
    text.hash(&mut hasher);
    format!("{:016x}", hasher.finish())
}

/// What the file itself says about a setting, line by line.
fn said(text: &str, key: &str) -> Vec<String> {
    source::read(text, &Config::dir()).lines.into_iter().filter(|l| l.own && l.key == key).map(|l| l.value).collect()
}

/// The text of the settings with these as they were at first.
fn cleared(text: &str, keys: &[&str]) -> String {
    let (template, usual) = (template(), Config::default());
    let theirs: Vec<String> = source::read(text, &Config::dir()).lines.into_iter().filter(|l| !l.own).map(|l| l.key).collect();
    let mut text = text.to_string();
    for key in keys {
        text = without(&text, key, &template);
        // an included file still says something else, so ours has to come after it
        if theirs.iter().any(|k| k == key) && settings::find(key).is_some_and(|s| s.what != What::Lines) {
            text += &format!("{key} = {}\n", usual.value(key));
        }
    }
    text
}

/// The text from before a reset, as far as nothing else was set since then.
fn restored(now: &str, before: &str, after: &str) -> String {
    if mark(now) == after {
        return before.into();
    }
    let usual = Config::default();
    let mut keys: Vec<String> = source::read(before, &Config::dir()).lines.into_iter().filter(|l| l.own).map(|l| l.key).collect();
    keys.sort();
    keys.dedup();
    keys.into_iter().fold(now.to_string(), |text, key| {
        let (there, old) = (said(&text, &key), said(before, &key));
        let untouched = there.is_empty() || there == [usual.value(&key)];
        if untouched && there != old { with_all(&text, &key, &old) } else { text }
    })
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
            let (after, before) = kept.split_once('\n').ok_or("there is nothing to take back")?;
            restored(&now, before, after)
        }
    })
}

/// Writes it, and keeps what was there.
pub fn carry_out(which: &Reset, new: String) -> Result<(), String> {
    let place = |err: std::io::Error| format!("{}: {err}", kept().display());
    let mut done = Ok(());
    if *which != Reset::Undo {
        // without a way back nothing is taken away
        let now = std::fs::read_to_string(Config::path()).unwrap_or_else(|_| template());
        std::fs::create_dir_all(kept().parent().unwrap()).and_then(|()| std::fs::write(kept(), format!("{}\n{now}", mark(&new)))).map_err(place)?;
    } else {
        done = std::fs::remove_file(kept()).map_err(place);
    }
    Config::rewrite(|_| new).map_err(|err| format!("{}: {err}", Config::path().display()))?;
    done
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
        assert_eq!(restored(&one, MINE, &mark(&one)), MINE, "word for word");
        // something was set meanwhile: that stays, and the others are back
        let two = crate::config::with(&one, "radius", "5");
        let back = Config::parse(&restored(&two, MINE, &mark(&one))).0;
        assert_eq!((back.value("gaps"), back.values("bind").len(), back.value("radius"), back.value("signature")), ("3".into(), 2, "5".into(), "me".into()));
        let all = Config::parse(&restored(&crate::config::with(&template(), "border", "4"), MINE, "")).0;
        assert_eq!((all.value("gaps"), all.values("bind").len(), all.value("border")), ("3".into(), 2, "4".into()));
    }
}
