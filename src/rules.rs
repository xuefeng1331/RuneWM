//! What happens to windows of some apps as they open.

use crate::layout::{MIN_H, MIN_W, Rect};

/// A length in pixels, or a part of the screen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Len {
    Pixels(f32),
    Percent(f32),
}

impl Len {
    fn parse(text: &str) -> Option<Self> {
        let (number, make): (_, fn(f32) -> Self) = match text.strip_suffix('%') {
            Some(rest) => (rest, Self::Percent),
            None => (text, Self::Pixels),
        };
        number.parse().ok().filter(|n: &f32| (0.0..=20_000.0).contains(n)).map(make)
    }

    /// in cells of this size
    fn cells(self, whole: i32, cell: i32) -> i32 {
        match self {
            Self::Pixels(n) => (n / cell as f32).round() as i32,
            Self::Percent(n) => (whole as f32 * n / 100.0).round() as i32,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Rule {
    /// parts of names, in small letters
    app: Vec<String>,
    title: Vec<String>,
    pub float: Option<bool>,
    pub top: bool,
    pub maximize: bool,
    pub fullscreen: bool,
    /// counted from 0
    pub workspace: Option<usize>,
    pub stay: bool,
    pub size: Option<(Len, Len)>,
    pub at: Option<(Len, Len)>,
    /// percent
    pub opacity: Option<i32>,
    /// settings that are different for it
    pub look: Vec<(String, String)>,
}

/// Words, where "a few of them" can stand together.
fn words(text: &str) -> Vec<String> {
    let (mut out, mut word, mut quoted) = (Vec::new(), String::new(), false);
    for c in text.chars() {
        match c {
            '"' => quoted = !quoted,
            c if c.is_whitespace() && !quoted => out.extend(Some(std::mem::take(&mut word)).filter(|w| !w.is_empty())),
            c => word.push(c),
        }
    }
    out.extend(Some(word).filter(|w| !w.is_empty()));
    out
}

impl Rule {
    /// `app:mpv title:"my film" float top size 40% 40% at 58% 56%`
    pub fn parse(text: &str) -> Result<Self, String> {
        let mut rule = Self::default();
        let all = words(text);
        let mut words = all.iter().map(String::as_str);
        let mut does = false;
        while let Some(word) = words.next() {
            if let Some(name) = word.strip_prefix("app:").filter(|n| !n.is_empty()) {
                rule.app.push(name.to_lowercase());
                continue;
            }
            if let Some(name) = word.strip_prefix("title:").filter(|n| !n.is_empty()) {
                rule.title.push(name.to_lowercase());
                continue;
            }
            does = true;
            if let Some((key, value)) = word.split_once('=') {
                rule.look.push((key.into(), value.into()));
                continue;
            }
            let mut two = || Some((Len::parse(words.next()?)?, Len::parse(words.next()?)?));
            match word {
                "float" => rule.float = Some(true),
                "tile" => rule.float = Some(false),
                "top" => rule.top = true,
                "maximize" => rule.maximize = true,
                "fullscreen" => rule.fullscreen = true,
                "stay" => rule.stay = true,
                "size" => rule.size = Some(two().ok_or("size needs a width and a height, such as 800 600 or 50% 50%")?),
                "at" => rule.at = Some(two().ok_or("at needs two places, such as 100 100 or 10% 10%")?),
                "workspace" => rule.workspace = Some(words.next().and_then(|n| n.parse().ok()).filter(|n| (1..=crate::shell::WORKSPACES).contains(n))
                    .ok_or(format!("workspace needs a number from 1 to {}", crate::shell::WORKSPACES))? - 1),
                "opacity" => rule.opacity = Some(words.next().and_then(|n| n.trim_end_matches('%').parse().ok()).filter(|n| (20..=100).contains(n))
                    .ok_or("opacity needs a number from 20 to 100")?),
                _ => return Err(format!("a rule doesn't know {word:?}")),
            }
        }
        if rule.app.is_empty() && rule.title.is_empty() {
            return Err(format!("a rule needs app: or title: to know whose it is, got {text:?}"));
        }
        if !does {
            return Err(format!("this rule does nothing: {text:?}"));
        }
        Ok(rule)
    }

    fn fits(&self, app: &str, title: &str) -> bool {
        self.app.iter().all(|a| app.contains(a)) && self.title.iter().all(|t| title.contains(t))
    }

    /// Where a floating window goes in `area`, which has the size `now` if nothing else is asked for.
    pub fn place(&self, now: Rect, area: Rect, cell: (i32, i32)) -> Rect {
        let (w, h) = self.size.map_or((now.w, now.h), |(w, h)| (w.cells(area.w, cell.0).clamp(MIN_W, area.w), h.cells(area.h, cell.1).clamp(MIN_H, area.h)));
        match self.at {
            Some((x, y)) => Rect::new(area.x + x.cells(area.w, cell.0), area.y + y.cells(area.h, cell.1), w, h).clamp_to(area),
            None if self.size.is_some() => Rect::centred_in(w, h, area),
            None => now,
        }
    }
}

/// Everything the rules say about a window; later ones have the last word.
pub fn about(rules: &[Rule], app: &str, title: &str) -> Rule {
    let (app, title) = (app.to_lowercase(), title.to_lowercase());
    let mut all = rules.iter().filter(|r| r.fits(&app, &title)).fold(Rule::default(), |all, r| Rule {
        float: r.float.or(all.float), top: r.top || all.top, maximize: r.maximize || all.maximize, fullscreen: r.fullscreen || all.fullscreen,
        workspace: r.workspace.or(all.workspace), stay: r.stay || all.stay, size: r.size.or(all.size), at: r.at.or(all.at),
        opacity: r.opacity.or(all.opacity), look: [all.look, r.look.clone()].concat(), app: all.app, title: all.title,
    });
    // a small film from the browser is there to be seen while doing something else
    if title.replace('-', " ").contains("picture in picture") && all.float != Some(false) {
        (all.float, all.top) = (Some(true), true);
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reading_and_matching() {
        let r = Rule::parse("app:MPV title:\"my film\" float top size 40% 300 at 58% 56% workspace 3 opacity 90%").unwrap();
        assert_eq!((r.float, r.top, r.workspace, r.opacity), (Some(true), true, Some(2), Some(90)));
        assert_eq!((r.size, r.app.as_slice()), (Some((Len::Percent(40.0), Len::Pixels(300.0))), &["mpv".to_string()][..]));
        assert!(r.fits("mpv", "this is my film.mkv") && !r.fits("mpv", "film") && !r.fits("vlc", "my film"));
        for bad in ["", "float", "app: float", "app:x", "app:x dance", "app:x size 3", "app:x size a b", "app:x workspace 11", "app:x opacity 5"] {
            assert!(Rule::parse(bad).is_err(), "{bad}");
        }
        let all = [Rule::parse("app:a float").unwrap(), Rule::parse("app:b top").unwrap(), Rule::parse("title:x tile opacity 50").unwrap()];
        let r = about(&all, "Ab", "X");
        assert_eq!((r.float, r.top, r.opacity), (Some(false), true, Some(50)));
        assert_eq!(about(&all, "z", "z"), Rule::default());
        assert!(about(&[], "firefox", "Picture-in-Picture").top && about(&[], "", "Picture in picture").float == Some(true));
        assert!(!about(&[Rule::parse("title:picture tile").unwrap()], "", "Picture in picture").top);
    }

    #[test]
    fn places() {
        let (area, now) = (Rect::new(0, 2, 192, 52), Rect::new(50, 10, 40, 20));
        let at = |text: &str| Rule::parse(&format!("app:x {text}")).unwrap().place(now, area, (10, 20));
        assert_eq!(at("float"), now);
        assert_eq!(at("size 50% 50%"), Rect::new(48, 15, 96, 26));
        assert_eq!(at("size 400 200 at 100% 100%"), Rect::new(152, 44, 40, 10));
        assert_eq!(at("at 100 40"), Rect::new(10, 4, 40, 20));
    }
}
