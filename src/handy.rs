//! Two widgets that do something: a list of what is to do, and a timer.

use std::{io::Error, time::Duration};

use smithay::reexports::calloop::timer::{TimeoutAction, Timer};

use crate::{bar::BarPart, config::{Config, Widgets}, desk::full, drops::Page, menu::Kind, state::Rune, widgets::Which};

/// What a line of the list is.
#[derive(Debug, PartialEq)]
pub enum Task<'a> {
    Head(&'a str),
    Do { done: bool, text: &'a str },
}

/// Where the box of a line is or would be, and whether it is ticked, if there is one.
fn place(line: &str) -> (usize, Option<bool>) {
    let text = line.trim_start();
    let text = text.strip_prefix("- ").or_else(|| text.strip_prefix("* ")).unwrap_or(text).trim_start();
    (line.len() - text.len(), match text.get(..3) { Some("[ ]") => Some(false), Some("[x]" | "[X]") => Some(true), _ => None })
}

/// The list is a plain text file, or one in Markdown: `- [ ] water the plants`.
pub fn task(line: &str) -> Option<Task<'_>> {
    if line.trim_start().starts_with('#') {
        return Some(Task::Head(line.trim().trim_start_matches('#').trim()));
    }
    let (at, done) = place(line);
    let text = line[at + if done.is_some() { 3 } else { 0 }..].trim();
    (!text.is_empty()).then_some(Task::Do { done: done == Some(true), text })
}

/// The same line, but done, or not done anymore. Everything else about it stays.
fn turned(line: &str) -> String {
    let (at, done) = place(line);
    match (task(line), done) {
        (Some(Task::Do { .. }), Some(done)) => format!("{}{}{}", &line[..at], if done { "[ ]" } else { "[x]" }, &line[at + 3..]),
        (Some(Task::Do { .. }), None) => format!("{}[x] {}", &line[..at], &line[at..]),
        _ => line.into(),
    }
}

/// How far the timer is.
#[derive(Default)]
pub struct Clockwork {
    /// when it is over, while it runs
    ends: Option<Duration>,
    /// what is left while it stands still; nothing if it is as it was wound up
    left: Option<Duration>,
    /// it is a break
    pub rest: bool,
    /// the one that was started last is the only one that counts
    turn: u64,
}

impl Clockwork {
    pub fn runs(&self) -> bool {
        self.ends.is_some()
    }

    /// As it is before it was touched.
    pub fn is_new(&self) -> bool {
        self.ends.is_none() && self.left.is_none() && !self.rest
    }

    pub fn left(&self, now: Duration, set: &Widgets) -> Duration {
        let all = Duration::from_secs(60 * if self.rest { set.timer_break } else { set.timer_minutes } as u64);
        self.ends.map_or(self.left.unwrap_or(all), |ends| ends.saturating_sub(now))
    }
}

impl Rune {
    /// Changes the list in its file.
    fn change_tasks(&mut self, change: impl FnOnce(&mut Vec<String>)) {
        let path = full(&self.config.widgets.todo_file);
        let saved = (|| {
            let text = match std::fs::exists(&path)? { true => crate::source::load(&path).map_err(Error::other)?, false => String::new() };
            // it was mended so it can be shown, but writing that back would break it for good
            if text.contains(char::REPLACEMENT_CHARACTER) {
                return Err(Error::other("not all of it is text"));
            }
            let mut lines: Vec<String> = text.lines().map(String::from).collect();
            change(&mut lines);
            let end = if text.contains("\r\n") { "\r\n" } else { "\n" };
            crate::source::save(&path, &lines.iter().map(|l| format!("{l}{end}")).collect::<String>())?;
            Ok::<_, Error>(lines)
        })();
        match saved {
            // the one who looks after files will say the same in a moment
            Ok(lines) => self.desk.found.tasks = lines.into_iter().take(crate::files::LINES).collect(),
            Err(err) => self.say("The list can't be changed", &format!("{}: {err}", path.display())),
        }
        self.queue_redraw();
    }

    /// Something is done, or isn't.
    pub fn tick(&mut self, at: usize, line: &str) {
        self.change_tasks(|lines| {
            // somebody may have changed the file a moment ago
            let at = if lines.get(at).is_some_and(|l| l == line) { Some(at) } else { lines.iter().position(|l| l == line) };
            if let Some(line) = at.and_then(|at| lines.get_mut(at)) {
                *line = turned(line);
            }
        });
    }

    pub fn add_task(&mut self, text: &str) {
        let text = text.trim();
        if !text.is_empty() {
            self.change_tasks(|lines| lines.push(format!("- [ ] {text}")));
        }
    }

    /// Takes everything away that is done.
    pub fn sweep_tasks(&mut self) {
        self.change_tasks(|lines| lines.retain(|l| !matches!(task(l), Some(Task::Do { done: true, .. }))));
    }

    /// A menu with a line to write in.
    pub fn ask_at_widget(&mut self, which: Which, page: Page) {
        let kind = Kind::Drop(BarPart::Widget(which));
        if self.ui.menu.as_ref().is_none_or(|m| m.kind != kind) {
            self.open_menu(kind);
        }
        self.turn_page(page);
    }

    /// Starts the timer or lets it stand still.
    pub fn turn_timer(&mut self) {
        let now = self.time();
        let left = self.desk.timer.left(now, &self.config.widgets);
        let timer = &mut self.desk.timer;
        timer.turn += 1;
        if timer.runs() {
            (timer.ends, timer.left) = (None, Some(left));
        } else {
            (timer.ends, timer.left) = (Some(now + left), None);
            let turn = timer.turn;
            let _ = self.handle.insert_source(Timer::from_duration(left), move |_, _, state| {
                if state.desk.timer.turn == turn {
                    state.timer_over();
                }
                TimeoutAction::Drop
            });
        }
        self.queue_redraw();
    }

    pub fn wind_timer(&mut self) {
        self.desk.timer = Clockwork { turn: self.desk.timer.turn + 1, ..Default::default() };
        self.queue_redraw();
    }

    fn timer_over(&mut self) {
        let rest = self.config.widgets.timer_break;
        let was_rest = self.desk.timer.rest;
        self.wind_timer();
        if was_rest {
            self.ring("The break is over", "Start the timer again when you are ready.");
        } else if rest > 0 {
            self.ring("Time is up", &format!("Take a break of {rest} minute{}.", if rest == 1 { "" } else { "s" }));
            self.desk.timer.rest = true;
            self.turn_timer();
        } else {
            self.ring("Time is up", "");
        }
        self.announce("timer", None);
    }
}

/// The shortcuts somebody wants to see: the keys, and what they do. What has none is left out.
pub fn shortcuts(config: &Config) -> Vec<(String, String)> {
    config.widgets.keys_show.split(',').map(str::trim).filter_map(|wanted| {
        let (keys, _) = config.binds.list().find(|(keys, what)| !keys.starts_with('[') && *what == wanted)?;
        let nice = keys.split('+').map(|k| { let mut c = k.chars(); c.next().map_or(String::new(), |f| f.to_uppercase().chain(c).collect()) }).collect::<Vec<_>>().join("+");
        Some((nice, crate::keys::words(wanted)))
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_of_every_kind() {
        let todo = |done, text| Some(Task::Do { done, text });
        assert_eq!(task("- [ ] water the plants"), todo(false, "water the plants"));
        assert_eq!((task("  * [X] a"), task("[x]b"), task("buy ᚠ")), (todo(true, "a"), todo(true, "b"), todo(false, "buy ᚠ")));
        assert_eq!((task("## Home "), task("  "), task("- [ ]  "), task("ᚠᚠ")), (Some(Task::Head("Home")), None, None, todo(false, "ᚠᚠ")));
        // there and back again
        for (open, done) in [("  - [ ] a [ ] b", "  - [x] a [ ] b"), ("[ ] a", "[x] a"), ("- a [ ] b", "- [x] a [ ] b"), ("a", "[x] a")] {
            assert_eq!(turned(open), done);
            assert!(matches!(task(&turned(done)), Some(Task::Do { done: false, .. })), "{done}");
        }
        assert_eq!((turned("# Head"), turned("")), ("# Head".into(), String::new()));
    }

    #[test]
    fn a_timer_that_stands_still() {
        let set = Widgets { timer_minutes: 25, timer_break: 5, ..Default::default() };
        let secs = Duration::from_secs;
        let mut t = Clockwork::default();
        assert!(t.is_new() && t.left(secs(9), &set) == secs(1500));
        t.ends = Some(secs(100));
        assert_eq!((t.left(secs(40), &set), t.left(secs(200), &set)), (secs(60), secs(0)));
        t = Clockwork { rest: true, ..Default::default() };
        assert_eq!(t.left(secs(0), &set), secs(300));
    }

    #[test]
    fn keys_that_are_there() {
        let mut config = Config::default();
        config.widgets.keys_show = "apps, close, nonsense, run nothing at all".into();
        let all = shortcuts(&config);
        assert_eq!(all.len(), 2, "{all:?}");
        assert_eq!(all[0], ("Super+Space".into(), "Show all apps".into()));
    }
}
