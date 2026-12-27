//! Where floating windows were when they were closed, and where a new one has the most room.

use crate::layout::Rect;

/// the oldest are forgotten
const MOST: usize = 300;

/// One for each app, the last one closed at the end.
#[derive(Default, Debug, PartialEq)]
pub struct Places(Vec<(String, Rect, bool)>);

fn file() -> std::path::PathBuf {
    crate::log_path().with_file_name("places")
}

impl Places {
    pub fn load() -> Self {
        Self::read(&std::fs::read_to_string(file()).unwrap_or_default())
    }

    fn read(text: &str) -> Self {
        Self(text.lines().filter_map(|line| {
            let words: Vec<&str> = line.splitn(6, ' ').collect();
            let [x, y, w, h, big, app] = words[..] else { return None };
            let all: Vec<i32> = [x, y, w, h].iter().filter_map(|n| n.parse().ok()).collect();
            // whatever is in the file, it is a window that can be used
            let fits = all.len() == 4 && all.iter().all(|n| (-10_000..10_000).contains(n)) && all[2] > 0 && all[3] > 0;
            fits.then(|| (app.to_string(), Rect::new(all[0], all[1], all[2], all[3]), big == "big"))
        }).collect())
    }

    fn text(&self) -> String {
        self.0.iter().map(|(app, r, big)| format!("{} {} {} {} {} {app}\n", r.x, r.y, r.w, r.h, if *big { "big" } else { "-" })).collect()
    }

    pub fn of(&self, app: &str) -> Option<(Rect, bool)> {
        self.0.iter().find(|(a, ..)| a == app).map(|(_, r, big)| (*r, *big))
    }

    /// Remembers it, also for the next time RuneWM runs.
    pub fn keep(&mut self, app: &str, place: Rect, big: bool) {
        let app = app.replace(['\n', '\r'], " ");
        if app.trim().is_empty() || self.of(&app) == Some((place, big)) {
            return;
        }
        self.0.retain(|(a, ..)| *a != app);
        self.0.push((app, place, big));
        self.0.drain(..self.0.len().saturating_sub(MOST));
        if let Err(err) = std::fs::create_dir_all(file().parent().unwrap()).and_then(|()| std::fs::write(file(), self.text())) {
            tracing::debug!("places of windows are only known until the end: {err}");
        }
    }
}

/// Where a window of this size hides the least of the others; as near to the middle as it can be.
pub fn roomiest((w, h): (i32, i32), others: &[Rect], area: Rect) -> (i32, i32) {
    let (right, low) = ((area.x + area.w - w).max(area.x), (area.y + area.h - h).max(area.y));
    let middle = ((area.x + right) / 2, (area.y + low) / 2);
    // it is best next to an edge of something, or in the middle
    let mut across = vec![middle.0, area.x, right];
    let mut down = vec![middle.1, area.y, low];
    for r in others {
        across.extend([r.x + r.w, r.x - w]);
        down.extend([r.y + r.h, r.y - h]);
    }
    let hides = |x: i32, y: i32| -> i64 {
        others.iter().map(|r| ((x + w).min(r.x + r.w) - x.max(r.x)).max(0) as i64 * ((y + h).min(r.y + r.h) - y.max(r.y)).max(0) as i64).sum()
    };
    across.iter().flat_map(|x| down.iter().map(move |y| (*x, *y)))
        .filter(|(x, y)| (area.x..=right).contains(x) && (area.y..=low).contains(y))
        // a letter is twice as high as wide
        .min_by_key(|(x, y)| (hides(*x, *y), (x - middle.0).abs() + 2 * (y - middle.1).abs()))
        .unwrap_or(middle)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_what_it_wrote() {
        let some = Places(vec![("a b c".into(), Rect::new(-3, 2, 80, 20), false), ("mpv".into(), Rect::new(1, 2, 3, 4), true)]);
        assert_eq!(Places::read(&some.text()), some);
        assert_eq!(some.of("mpv"), Some((Rect::new(1, 2, 3, 4), true)));
        for bad in ["", "1 2 3", "1 2 3 4 - ", "x 2 3 4 - app", "1 2 0 4 - app", "1 2 99999999999 4 - app", "1 2 -5 4 big app"] {
            assert!(Places::read(bad).0.iter().all(|(a, ..)| a.is_empty()), "{bad:?}");
        }
    }

    #[test]
    fn finds_room() {
        let area = Rect::new(0, 2, 192, 52);
        assert_eq!(roomiest((60, 20), &[], area), (66, 18), "alone it is in the middle");
        let one = Rect::new(66, 18, 60, 20);
        let (x, y) = roomiest((60, 20), &[one], area);
        assert!(x + 60 <= one.x || x >= one.x + one.w || y + 20 <= one.y || y >= one.y + one.h, "{x} {y}");
        // left and right are taken, only the middle is free
        assert_eq!(roomiest((60, 52), &[Rect::new(0, 2, 60, 52), Rect::new(130, 2, 62, 52)], area).0, 66);
        // bigger than the screen
        assert_eq!(roomiest((300, 90), &[one], area), (0, 2));
        // nowhere is room, and still it is somewhere on the screen
        let (x, y) = roomiest((60, 20), &[area], area);
        assert!(area.x <= x && x + 60 <= area.w && area.y <= y && y + 20 <= area.y + area.h);
    }
}
