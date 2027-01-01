//! One line of text that somebody is writing: where the caret is, what is marked, and what the keys and the mouse do to it.

use std::{cell::Cell, ops::Range};

use crate::{
    canvas::{Canvas, px},
    menu::{Key, To},
    text::{CH, CW, Fonts, Rgb, char_cols},
};

/// More than anybody writes into one line, so a whole book in the clipboard does no harm.
const LONGEST: usize = 4000;

#[derive(Clone, Debug, Default)]
pub struct Typed {
    text: Vec<char>,
    /// the caret is before this letter
    at: usize,
    /// the other end of what is marked, or where the caret is
    from: usize,
    /// a password: it can't be seen, and not be copied
    pub secret: bool,
    /// the first letter that could be seen when it was painted last
    first: Cell<usize>,
    /// where that was, from the left
    place: Cell<i32>,
    /// a word that an input method is still at, and where its caret is. It counts as written, but the input method may change all of it
    word: (Vec<char>, usize),
    /// where the caret was painted
    caret: Cell<(i32, i32)>,
}

/// What there is room for: the letters, and in columns where the caret is and what is marked.
struct Seen {
    text: String,
    caret: i32,
    marked: Range<i32>,
    under: Range<i32>,
}

/// The colors of a text, of what is behind its marked part, and of the caret.
pub struct Inks {
    pub text: Rgb,
    pub marked: Rgb,
    pub caret: Rgb,
}

fn in_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

impl Typed {
    /// The caret is at the end.
    pub fn new(text: &str) -> Self {
        let mut new = Self::default();
        new.put(text);
        new
    }

    pub fn text(&self) -> String {
        self.whole().0.text.iter().collect()
    }

    pub fn is_empty(&self) -> bool {
        self.text.is_empty() && self.word.0.is_empty()
    }

    /// The word of an input method takes the place of the one before, and of what is marked. Tells whether anything is different.
    pub fn set_word(&mut self, word: &str, at: usize) -> bool {
        let word: Vec<char> = word.chars().filter(|c| !c.is_control()).take(LONGEST).collect();
        let new = (at.min(word.len()), word);
        if (self.word.1, &self.word.0) == (new.0, &new.1) {
            return false;
        }
        if !new.1.is_empty() && !self.range().is_empty() {
            self.put("");
        }
        self.word = (new.1, new.0);
        true
    }

    /// As if the word was written already, and where it is.
    fn whole(&self) -> (Self, Range<usize>) {
        let mut all = self.clone();
        let (word, at) = std::mem::take(&mut all.word);
        if word.is_empty() {
            return (all, 0..0);
        }
        let from = all.at;
        all.text.splice(from..from, word.iter().copied());
        (all.at, all.from) = (from + at, from + at);
        (all, from..from + word.len())
    }

    /// The word an input method is still at.
    pub fn unsure(&self) -> String {
        self.word.0.iter().collect()
    }

    /// Where the caret was painted.
    pub fn caret(&self) -> (i32, i32) {
        self.caret.get()
    }

    pub fn clear(&mut self) {
        *self = Self { secret: self.secret, ..Self::default() };
    }

    /// Everything a picture of it depends on.
    pub fn state(&self) -> (&[char], usize, usize, &(Vec<char>, usize)) {
        (&self.text, self.at, self.from, &self.word)
    }

    /// The text before the caret and after it.
    pub fn halves(&self) -> (String, String) {
        (self.text[..self.at].iter().collect(), self.text[self.at..].iter().collect())
    }

    fn range(&self) -> Range<usize> {
        self.at.min(self.from)..self.at.max(self.from)
    }

    /// What can be copied.
    pub fn marked(&self) -> Option<String> {
        Some(self.range()).filter(|r| !r.is_empty() && !self.secret).map(|r| self.text[r].iter().collect())
    }

    /// Puts this where the caret is, in place of what is marked.
    pub fn put(&mut self, text: &str) {
        let marked = self.range();
        let room = LONGEST.saturating_sub(self.text.len() - marked.len());
        // a line has no end of a line in it
        let new: Vec<char> = text.trim_end_matches(['\n', '\r']).chars().map(|c| if c.is_control() { ' ' } else { c }).take(room).collect();
        (self.at, self.from) = (marked.start + new.len(), marked.start + new.len());
        self.text.splice(marked, new);
    }

    pub fn mark_all(&mut self) {
        (self.from, self.at) = (0, self.text.len());
    }

    /// Marks the word the caret is in, or right behind.
    pub fn mark_word(&mut self) {
        let Some(last) = self.text.len().checked_sub(1) else { return };
        if self.secret {
            return self.mark_all();
        }
        let mut i = self.at.min(last);
        if i > 0 && i == self.at && !in_word(self.text[i]) && in_word(self.text[i - 1]) {
            i -= 1;
        }
        let other = |c: &char| in_word(*c) != in_word(self.text[i]);
        let from = self.text[..i].iter().rposition(other).map_or(0, |p| p + 1);
        let to = self.text[i..].iter().position(other).map_or(self.text.len(), |p| i + p);
        (self.from, self.at) = (from, to);
    }

    /// The beginning of the word before the caret, or the end of the one after it.
    fn word(&self, by: i32) -> usize {
        if self.secret {
            return if by < 0 { 0 } else { self.text.len() };
        }
        let step = |ahead: &[char]| {
            let gap = ahead.iter().take_while(|c| !in_word(**c)).count();
            gap + ahead[gap..].iter().take_while(|c| in_word(**c)).count()
        };
        if by < 0 {
            self.at - step(&self.text[..self.at].iter().rev().copied().collect::<Vec<_>>())
        } else {
            self.at + step(&self.text[self.at..])
        }
    }

    /// Does what a key does in a line of text. Tells whether it wrote something; nothing if the key has no meaning here.
    pub fn key(&mut self, key: Key) -> Option<bool> {
        let (marked, end) = (self.range(), self.text.len());
        let to = match key {
            Key::Type(c) => {
                self.put(c.encode_utf8(&mut [0; 4]));
                return Some(true);
            }
            Key::Erase | Key::EraseWord | Key::Delete | Key::DeleteWord | Key::Clear => {
                if marked.is_empty() {
                    self.from = match key {
                        Key::Erase => self.at.saturating_sub(1),
                        Key::EraseWord => self.word(-1),
                        Key::Delete => (self.at + 1).min(end),
                        Key::DeleteWord => self.word(1),
                        _ => 0,
                    };
                }
                self.put("");
                return Some(true);
            }
            Key::All => {
                self.mark_all();
                return Some(false);
            }
            // from something marked it goes to its end first
            Key::Side(by) if !marked.is_empty() => if by < 0 { marked.start } else { marked.end },
            Key::Side(by) | Key::Mark(To::Side(by)) => self.at.saturating_add_signed(by as isize).min(end),
            Key::Word(by) | Key::Mark(To::Word(by)) => self.word(by),
            Key::Home | Key::Mark(To::Home) => 0,
            Key::End | Key::Mark(To::End) => end,
            _ => return None,
        };
        self.at = to;
        if !matches!(key, Key::Mark(_)) {
            self.from = to;
        }
        Some(false)
    }

    /// Where it is going to be painted, for a click that comes before that.
    pub fn begins_at(&self, x: i32) {
        self.place.set(x);
    }

    /// The caret goes to the pixel of a click. `pulls`: with the button held, what is on the way gets marked.
    pub fn point(&mut self, x: i32, pulls: bool) {
        let first = self.first.get().min(self.text.len());
        let mut left = x - self.place.get();
        self.at = if left < 0 {
            first.saturating_sub(1)
        } else {
            // the nearer side of a letter
            first + self.text[first..].iter().take_while(|c| {
                let wide = self.cols(**c) * CW;
                let over = left >= (wide + 1) / 2;
                left -= wide;
                over
            }).count()
        };
        if !pulls {
            self.from = self.at;
        }
    }

    /// A press of the mouse: the second one marks a word, the third one all of it.
    pub fn press(&mut self, x: i32, times: u32) {
        match times {
            1 => self.point(x, false),
            2 => self.mark_word(),
            _ => self.mark_all(),
        }
    }

    fn cols(&self, c: char) -> i32 {
        if self.secret { 1 } else { char_cols(c) }
    }

    fn wide(&self, part: Range<usize>) -> i32 {
        self.text[part].iter().map(|c| self.cols(*c)).sum()
    }

    /// `under` is what gets a line under it.
    fn seen(&self, cols: i32, under: Range<usize>) -> Seen {
        let (at, end, room) = (self.at, self.text.len(), (cols - 1).max(1));
        // the letter before the caret stays in sight, and the one after it
        let (mut first, near) = (self.first.get().min(at.saturating_sub(1)), (at + 1).min(end));
        let mut wide = self.wide(first..near);
        while wide > room && first < at {
            wide -= self.cols(self.text[first]);
            first += 1;
        }
        // no empty room at the end while something is hidden at the beginning
        let mut wide = self.wide(first..end);
        while first > 0 && wide + self.cols(self.text[first - 1]) <= room {
            first -= 1;
            wide += self.cols(self.text[first]);
        }
        self.first.set(first);

        let (mut text, mut used, mut last) = (String::new(), 0, first);
        while last < end && used + self.cols(self.text[last]) <= cols {
            let (c, wide) = (self.text[last], self.cols(self.text[last]));
            let hides = last == first && first > 0 || last + 1 < end && used + wide + self.cols(self.text[last + 1]) > cols;
            match wide {
                0 => {}
                // there is more on this side
                _ if hides => text.extend(['…', ' '].iter().take(wide as usize)),
                _ => text.push(if self.secret { '•' } else { c }),
            }
            used += wide;
            last += 1;
        }
        let marked = self.range();
        let col = |i: usize| self.wide(first..i.clamp(first, last));
        Seen { text, caret: col(at), marked: col(marked.start)..col(marked.end), under: col(under.start)..col(under.end) }
    }

    /// Writes it with its caret. Returns where the caret is.
    pub fn paint(&self, c: &mut Canvas, fonts: &mut Fonts, (x, y): (i32, i32), cols: i32, inks: &Inks, bold: bool) -> i32 {
        let (whole, under) = self.whole();
        let seen = whole.seen(cols, under);
        self.first.set(whole.first.get());
        self.place.set(x);
        if !seen.marked.is_empty() {
            c.round(px(x + seen.marked.start * CW - 1, y, (seen.marked.end - seen.marked.start) * CW + 2, CH), 3, inks.marked);
        }
        c.text(fonts, x, y, &seen.text, inks.text, bold);
        if !seen.under.is_empty() {
            c.rect(px(x + seen.under.start * CW, y + CH - 2, (seen.under.end - seen.under.start) * CW, 1), inks.caret);
        }
        let caret = x + seen.caret * CW;
        self.caret.set((caret, y));
        c.round(px(caret - 1, y + 1, 2, CH - 2), 1, inks.caret);
        caret
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn says(t: &Typed) -> String {
        let (before, after) = t.halves();
        format!("{before}|{after}")
    }

    #[test]
    fn keys_go_everywhere() {
        let mut t = Typed::new("power apps window_mode");
        for (key, then) in [
            (Key::Word(-1), "power apps |window_mode"), (Key::Word(-1), "power |apps window_mode"), (Key::Side(-1), "power| apps window_mode"),
            (Key::Word(1), "power apps| window_mode"), (Key::Type('x'), "power appsx| window_mode"), (Key::Erase, "power apps| window_mode"),
            (Key::Delete, "power apps|window_mode"), (Key::EraseWord, "power |window_mode"), (Key::Home, "|power window_mode"), (Key::Erase, "|power window_mode"),
            (Key::End, "power window_mode|"), (Key::Delete, "power window_mode|"), (Key::Clear, "|"), (Key::Side(1), "|"),
        ] {
            assert!(t.key(key).is_some());
            assert_eq!(says(&t), then, "after {key:?}");
        }
        assert_eq!(t.key(Key::Move(1)), None);
        let mut t = Typed::new("power apps");
        t.key(Key::Home);
        t.key(Key::DeleteWord);
        assert_eq!(says(&t), "| apps");
    }

    #[test]
    fn marked_text_is_replaced() {
        let mut t = Typed::new("power apps title");
        t.key(Key::Mark(To::Word(-1)));
        assert_eq!(t.marked().as_deref(), Some("title"));
        t.key(Key::Type('c'));
        assert_eq!((says(&t).as_str(), t.marked()), ("power apps c|", None));
        // a click between two letters, a double click, and pulling
        t.seen(40, 0..0);
        t.point(7 * CW + 1, false);
        assert_eq!(says(&t), "power a|pps c");
        t.mark_word();
        assert_eq!(t.marked().as_deref(), Some("apps"));
        t.put("clock\nbattery\n");
        assert_eq!(says(&t), "power clock battery| c");
        t.point(0, false);
        t.point(5 * CW, true);
        assert_eq!(t.marked().as_deref(), Some("power"));
        // to the side of what is marked, not one letter on
        t.key(Key::Side(-1));
        assert_eq!(says(&t), "|power clock battery c");
        t.key(Key::All);
        t.key(Key::Erase);
        assert!(t.is_empty());
        t.mark_word();
        // nobody reads a password
        let mut t = Typed { secret: true, ..Typed::new("my word") };
        t.mark_word();
        assert_eq!((t.marked(), t.range()), (None, 0..7));
    }

    #[test]
    fn a_word_that_is_not_done() {
        let mut t = Typed::new("xin  nam");
        t.point(4 * CW, false);
        assert!(t.set_word("việt", 4) && !t.set_word("việt", 4));
        assert_eq!((t.text().as_str(), says(&t).as_str()), ("xin việt nam", "xin | nam"));
        let (whole, under) = t.whole();
        let seen = whole.seen(40, under);
        assert_eq!((seen.text.as_str(), seen.caret, seen.under), ("xin việt nam", 8, 4..8));
        // it goes away as it came, and what was marked is gone once there is one
        t.set_word("", 0);
        assert_eq!(t.text(), "xin  nam");
        t.mark_all();
        t.set_word("你", 0);
        assert_eq!((t.text().as_str(), t.is_empty()), ("你", false));
        t.set_word("", 0);
        assert!(t.is_empty());
    }

    #[test]
    fn long_ones_follow_the_caret() {
        let mut t = Typed::new("abcdefghijklmnopqrstuvwxyz");
        let seen = |t: &Typed| { let s = t.seen(10, 0..0); (s.text, s.caret) };
        assert_eq!(seen(&t), ("…stuvwxyz".into(), 9));
        // what is there stays where it is until the caret gets to its edge
        t.key(Key::Side(-1));
        assert_eq!(seen(&t), ("…stuvwxyz".into(), 8));
        t.point(3 * CW, false);
        assert_eq!((says(&t).as_str(), seen(&t).1), ("abcdefghijklmnopqrst|uvwxyz", 3));
        t.key(Key::Home);
        assert_eq!(seen(&t), ("abcdefghi…".into(), 0));
        t.key(Key::Mark(To::End));
        let s = t.seen(10, 0..0);
        assert_eq!((s.text.as_str(), s.marked), ("…stuvwxyz", 0..9));
        // wide letters, and ones without any width
        let mut t = Typed::new("雪風e\u{301}x");
        assert_eq!((t.seen(20, 0..0).text.as_str(), t.seen(20, 0..0).caret), ("雪風ex", 6));
        t.point(2 * CW, false);
        assert_eq!(says(&t), "雪|風e\u{301}x");
        // in no room at all nothing breaks
        for cols in 0..4 {
            t.seen(cols, 0..0);
        }
        assert_eq!(Typed::new(&"x".repeat(9999)).text.len(), LONGEST);
    }
}
