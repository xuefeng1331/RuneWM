//! The character grid: fonts, box lines, and panels that redraw only the cells that changed.

use std::{collections::HashMap, rc::Rc};

use ab_glyph::{Font, FontRef, GlyphId, point};
use smithay::{
    backend::{
        allocator::Fourcc,
        renderer::{Color32F, element::memory::MemoryRenderBuffer},
    },
    utils::{Buffer, Rectangle, Transform},
};
use unicode_width::UnicodeWidthChar;

use crate::canvas::near;

/// One character cell in pixels. 1920x1080 is exactly 192x54 cells.
pub const CW: i32 = 10;
pub const CH: i32 = 20;
/// how much of a cell's height a letter's own measure takes
const EM: f32 = 0.8;

/// 0xRRGGBB
pub type Rgb = u32;

pub fn color(rgb: Rgb) -> Color32F {
    let part = |shift: u32| ((rgb >> shift) & 255) as f32 / 255.0;
    Color32F::new(part(16), part(8), part(0), 1.0)
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Cell {
    /// '\0' marks the right half of a wide character
    pub ch: char,
    pub fg: Rgb,
    pub bg: Rgb,
    pub bold: bool,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Style {
    pub fg: Rgb,
    pub bg: Rgb,
    pub bold: bool,
}

impl Style {
    pub const fn new(fg: Rgb, bg: Rgb) -> Self {
        Self { fg, bg, bold: false }
    }
    pub const fn bold(self) -> Self {
        Self { bold: true, ..self }
    }
}

/// Columns a character takes: 0 (dropped), 1 or 2.
// shortcut: combining marks are dropped, fine for precomposed text; compose first if decomposed titles turn up
pub fn char_cols(ch: char) -> i32 {
    ch.width().unwrap_or(0) as i32
}

pub fn text_cols(s: &str) -> i32 {
    s.chars().map(char_cols).sum()
}

/// Cut to at most `max` columns, ending in '…' when something was cut.
/// Programs whose titles are written for search engines.
const BROWSERS: [&str; 16] = ["chrom", "firefox", "brave", "vivaldi", "librewolf", "zen", "edge", "opera", "thorium", "floorp", "waterfox", "helium",
    "epiphany", "falkon", "qutebrowser", "mullvad"];

/// The title of a page without the sentence about it: the page, its site and the browser.
pub fn brief(title: &str, app: &str) -> String {
    let app = app.to_lowercase();
    if !BROWSERS.iter().any(|b| app.contains(b)) {
        return title.into();
    }
    let even = [" \u{2014} ", " \u{2013} ", " | ", " \u{b7} ", " \u{2022} "].iter().fold(title.to_string(), |t, line| t.replace(line, " - "));
    let mut parts: Vec<&str> = even.split(" - ").map(str::trim).filter(|p| !p.is_empty()).collect();
    let browser = parts.pop().unwrap_or_default();
    // GitHub: "owner/name: what it is about", and its own name only for those who aren't logged in
    let repo = |page: &str| page.split(": ").next().filter(|r| r.split('/').count() == 2 && !r.contains(' ') && !r.starts_with('/') && !r.ends_with('/')).map(String::from);
    let page = match parts.as_slice() {
        [] => return title.into(),
        ["GitHub", page, ..] => format!("{} GitHub", repo(page).unwrap_or_else(|| fit(page, 40))),
        [page] if page.contains(": ") && let Some(repo) = repo(page) => format!("{repo} GitHub"),
        [page] => fit(page, 40),
        [page, .., site] => format!("{} - {}", fit(page, 40), fit(site, 24)),
    };
    format!("{page} - {browser}")
}

/// Cuts off the beginning: of a path the end is what matters.
pub fn fit_end(s: &str, max: i32) -> String {
    let mut from = s;
    while text_cols(from) > max - 1 && text_cols(s) > max {
        from = &from[from.chars().next().map_or(0, char::len_utf8)..];
    }
    if from.len() < s.len() { format!("…{from}") } else { s.into() }
}

pub fn fit(s: &str, max: i32) -> String {
    if text_cols(s) <= max {
        return s.chars().filter(|c| char_cols(*c) > 0).collect();
    }
    let mut out = String::new();
    let mut used = 0;
    for ch in s.chars() {
        let cols = char_cols(ch);
        if used + cols > max - 1 {
            break;
        }
        if cols > 0 {
            out.push(ch);
            used += cols;
        }
    }
    if max > 0 {
        out.push('…');
    }
    out
}

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Grid {
    pub w: i32,
    pub h: i32,
    cells: Vec<Cell>,
}

impl Grid {
    pub fn new(w: i32, h: i32, style: Style) -> Self {
        let (w, h) = (w.max(0), h.max(0));
        let blank = Cell { ch: ' ', fg: style.fg, bg: style.bg, bold: false };
        Self { w, h, cells: vec![blank; (w * h) as usize] }
    }

    pub fn get(&self, x: i32, y: i32) -> Option<&Cell> {
        ((0..self.w).contains(&x) && (0..self.h).contains(&y)).then(|| &self.cells[(y * self.w + x) as usize])
    }

    /// Changes every colour in it.
    pub fn colours(&mut self, change: impl Fn(Rgb) -> Rgb) {
        for cell in &mut self.cells {
            (cell.fg, cell.bg) = (change(cell.fg), change(cell.bg));
        }
    }

    fn set(&mut self, x: i32, y: i32, cell: Cell) {
        if (0..self.w).contains(&x) && (0..self.h).contains(&y) {
            self.cells[(y * self.w + x) as usize] = cell;
        }
    }

    pub fn put(&mut self, x: i32, y: i32, ch: char, style: Style) {
        let Style { fg, bg, bold } = style;
        // never leave half of a wide character behind
        if self.get(x, y).is_some_and(|c| c.ch == '\0') {
            self.set(x - 1, y, Cell { ch: ' ', ..*self.get(x - 1, y).unwrap() });
        }
        let cols = char_cols(ch);
        let last = x + cols - 1;
        if self.get(last + 1, y).is_some_and(|c| c.ch == '\0') {
            self.set(last + 1, y, Cell { ch: ' ', ..*self.get(last + 1, y).unwrap() });
        }
        match cols {
            0 => {}
            2 if x + 1 >= self.w || x < 0 => {
                self.set(x, y, Cell { ch: ' ', fg, bg, bold });
                self.set(x + 1, y, Cell { ch: ' ', fg, bg, bold });
            }
            2 => {
                self.set(x, y, Cell { ch, fg, bg, bold });
                self.set(x + 1, y, Cell { ch: '\0', fg, bg, bold });
            }
            _ => self.set(x, y, Cell { ch, fg, bg, bold }),
        }
    }

    /// Writes text and returns the column after it.
    pub fn text(&mut self, mut x: i32, y: i32, s: &str, style: Style) -> i32 {
        for ch in s.chars() {
            self.put(x, y, ch, style);
            x += char_cols(ch);
        }
        x
    }

    pub fn fill(&mut self, x: i32, y: i32, w: i32, h: i32, ch: char, style: Style) {
        for row in y..y + h {
            for col in x..x + w {
                self.put(col, row, ch, style);
            }
        }
    }

    pub fn frame(&mut self, x: i32, y: i32, w: i32, h: i32, double: bool, style: Style) {
        if w < 2 || h < 2 {
            return;
        }
        let [hor, ver, tl, tr, bl, br] =
            if double { ['═', '║', '╔', '╗', '╚', '╝'] } else { ['─', '│', '┌', '┐', '└', '┘'] };
        self.fill(x + 1, y, w - 2, 1, hor, style);
        self.fill(x + 1, y + h - 1, w - 2, 1, hor, style);
        self.fill(x, y + 1, 1, h - 2, ver, style);
        self.fill(x + w - 1, y + 1, 1, h - 2, ver, style);
        self.put(x, y, tl, style);
        self.put(x + w - 1, y, tr, style);
        self.put(x, y + h - 1, bl, style);
        self.put(x + w - 1, y + h - 1, br, style);
    }

    /// Plain text of one row, for tests and `runewm msg state`.
    pub fn row(&self, y: i32) -> String {
        (0..self.w).filter_map(|x| self.get(x, y)).map(|c| c.ch).filter(|c| *c != '\0').collect()
    }
}

pub struct Mask {
    /// pixels in a row
    pub w: i32,
    pub alpha: Vec<u8>,
}

pub struct Fonts {
    db: fontdb::Database,
    regular: FontRef<'static>,
    bold: FontRef<'static>,
    /// opened as characters need them, in the order they are tried
    fallback: Vec<FontRef<'static>>,
    preferred: Vec<fontdb::ID>,
    masks: HashMap<(char, bool, i32, i32), Rc<Mask>>,
    icons: HashMap<(char, i32), Rc<Mask>>,
    /// bytes in the two above
    kept: usize,
    /// symbols that are written in letters
    signs: HashMap<char, String>,
}

const FAMILIES: &[&str] = &["JetBrainsMono Nerd Font Mono", "JetBrainsMono NFM", "JetBrains Mono", "Noto Sans Mono", "DejaVu Sans Mono"];
/// Hardly any system has runes, and without them there isn't much left of us. So these come along.
static RUNES: &[u8] = include_bytes!("../data/fonts/NotoSansRunic-Regular.ttf");
const FALLBACK: &[&str] = &["Noto Sans Mono CJK SC", "Noto Sans CJK SC", "Noto Sans Mono", "DejaVu Sans Mono", "Noto Sans Symbols2"];

fn open(db: &mut fontdb::Database, id: fontdb::ID) -> Option<FontRef<'static>> {
    // SAFETY: the font file is mapped read-only and system fonts are replaced by rename, not rewritten in place
    let (data, index) = unsafe { db.make_shared_face_data(id)? };
    // fonts live as long as the WM does, so the mapping is never freed
    let data: &'static _ = Box::leak(Box::new(data));
    FontRef::try_from_slice_and_index(data.as_ref().as_ref(), index).ok()
}

impl Fonts {
    /// `family` is the user's choice; empty, or one that isn't there, means the usual ones.
    pub fn load(family: &str) -> Result<Self, String> {
        let mut db = fontdb::Database::new();
        db.load_system_fonts();
        let find = |db: &fontdb::Database, name: &str, weight| {
            db.query(&fontdb::Query { families: &[fontdb::Family::Name(name)], weight, ..Default::default() })
        };
        let pick = |db: &mut fontdb::Database, weight| {
            std::iter::once(&family).chain(FAMILIES).find_map(|name| find(db, name, weight).and_then(|id| open(db, id)))
        };
        let regular = pick(&mut db, fontdb::Weight::NORMAL).ok_or("no monospace font found (tried JetBrains Mono, Noto Sans Mono, DejaVu Sans Mono)")?;
        let bold = pick(&mut db, fontdb::Weight::BOLD).unwrap_or_else(|| regular.clone());
        let preferred = FALLBACK.iter().filter_map(|name| find(&db, name, fontdb::Weight::NORMAL)).collect();
        Ok(Self { db, regular, bold, fallback: FontRef::try_from_slice(RUNES).into_iter().collect(), preferred, masks: HashMap::new(), icons: HashMap::new(), kept: 0, signs: HashMap::new() })
    }

    /// The fonts that can be used here: all their letters are equally wide.
    pub fn families(&self) -> Vec<String> {
        let mut all: Vec<String> = self.db.faces().filter(|f| f.monospaced).filter_map(|f| f.families.first().map(|(name, _)| name.clone())).collect();
        all.sort();
        all.dedup();
        all
    }

    fn font_for(&mut self, ch: char, bold: bool) -> Option<(FontRef<'static>, GlyphId)> {
        let main = if bold { &self.bold } else { &self.regular };
        let has = |f: &FontRef<'static>| {
            let id = f.glyph_id(ch);
            (id.0 != 0 && f.outline(id).is_some()).then(|| (f.clone(), id))
        };
        if let Some(hit) = has(main).or_else(|| self.fallback.iter().find_map(has)) {
            return Some(hit);
        }
        let ids: Vec<_> = self.preferred.iter().copied().chain(self.db.faces().map(|f| f.id)).collect();
        for id in ids {
            // look before opening: this walks every installed font for a rare character
            let covers = self.db.with_face_data(id, |data, index| {
                FontRef::try_from_slice_and_index(data, index)
                    .is_ok_and(|f| { let g = f.glyph_id(ch); g.0 != 0 && f.outline(g).is_some() })
            });
            if covers == Some(true)
                && let Some(font) = open(&mut self.db, id)
            {
                let glyph = font.glyph_id(ch);
                self.fallback.push(font.clone());
                return Some((font, glyph));
            }
        }
        None
    }

    /// One character in a square of its own, centred by what can be seen of it.
    pub fn icon(&mut self, ch: char, size: i32) -> Rc<Mask> {
        if let Some(mask) = self.icons.get(&(ch, size)) {
            return mask.clone();
        }
        let mut alpha = vec![0u8; (size * size) as usize];
        if let Some(sign) = self.signs.get(&ch).cloned() {
            self.write_sign(&sign, size, &mut alpha);
        } else if let Some((font, id)) = self.font_for(ch, false) {
            let at = |scale: f32, x, y| font.outline_glyph(id.with_scale_and_position(scale, point(x, y)));
            let room = size as f32 - 1.0;
            if let Some(b) = at(100.0, 0.0, 0.0).map(|o| o.px_bounds()) {
                let scale = 100.0 * (room / b.width()).min(room / b.height());
                let b = at(scale, 0.0, 0.0).map_or(b, |o| o.px_bounds());
                let middle = |from: f32, to: f32| ((size as f32 - (to - from)) / 2.0).floor() - from;
                if let Some(outline) = at(scale, middle(b.min.x, b.max.x), middle(b.min.y, b.max.y)) {
                    let b = outline.px_bounds();
                    outline.draw(|gx, gy, cover| {
                        let (x, y) = (b.min.x as i32 + gx as i32, b.min.y as i32 + gy as i32);
                        if (0..size).contains(&x) && (0..size).contains(&y) {
                            alpha[(y * size + x) as usize] = (cover.clamp(0.0, 1.0) * 255.0) as u8;
                        }
                    });
                }
            }
        }
        let mask = self.keep(size, alpha);
        self.icons.insert((ch, size), mask.clone());
        mask
    }

    /// What was drawn once is used again, until it gets too much. Then it starts over: what can be seen is back with the next frame.
    fn keep(&mut self, w: i32, alpha: Vec<u8>) -> Rc<Mask> {
        // normal letters take 200 bytes, so that's 20000 of them, or 50 digits of a huge clock
        const MOST: usize = 4 << 20;
        self.kept += alpha.len();
        if self.kept > MOST {
            (self.masks, self.icons, self.kept) = (HashMap::new(), HashMap::new(), alpha.len());
        }
        Rc::new(Mask { w, alpha })
    }

    /// Takes the signs that this look has for symbols.
    pub fn wear(&mut self, look: &crate::config::Look) {
        let mut signs: HashMap<char, String> = if look.signs == crate::signs::Signs::Letters { crate::signs::all().map(|(c, l)| (c, l.into())).collect() } else { HashMap::new() };
        signs.extend(look.own_signs.iter().cloned());
        if signs != self.signs {
            self.signs = signs;
            self.icons.clear();
        }
    }

    /// One or two letters in a square, what can be seen of them in its middle.
    fn write_sign(&mut self, sign: &str, size: i32, alpha: &mut [u8]) {
        let (high, cols) = (size * 6 / 5, text_cols(sign).max(1));
        let wide = (size * 3 / 5).min(size / cols).max(1);
        let mut all = vec![0u8; (wide * cols * high) as usize];
        let mut x = 0;
        for ch in sign.chars() {
            let mask = self.sized(ch, true, wide, high);
            for (i, a) in mask.alpha.iter().enumerate().filter(|(_, a)| **a > 0) {
                let (at, y) = (x + i as i32 % mask.w, i as i32 / mask.w);
                if at < wide * cols {
                    all[(y * wide * cols + at) as usize] = *a;
                }
            }
            x += char_cols(ch) * wide;
        }
        let seen = |along: bool| {
            let at = all.iter().enumerate().filter(|(_, a)| **a > 60).map(|(i, _)| if along { i as i32 % (wide * cols) } else { i as i32 / (wide * cols) });
            at.fold(None, |b: Option<(i32, i32)>, n| Some(b.map_or((n, n), |(from, to)| (from.min(n), to.max(n)))))
        };
        let (Some((left, right)), Some((top, bottom))) = (seen(true), seen(false)) else { return };
        let (dx, dy) = ((size - 1 - left - right) / 2, (size - 1 - top - bottom) / 2);
        for (i, a) in all.iter().enumerate().filter(|(_, a)| **a > 0) {
            let (x, y) = (i as i32 % (wide * cols) + dx, i as i32 / (wide * cols) + dy);
            if (0..size).contains(&x) && (0..size).contains(&y) {
                alpha[(y * size + x) as usize] = *a;
            }
        }
    }

    pub fn mask(&mut self, ch: char, bold: bool) -> Rc<Mask> {
        self.sized(ch, bold, CW, CH)
    }

    /// A character in a cell of this many pixels; wide ones take two.
    pub fn sized(&mut self, ch: char, bold: bool, w: i32, h: i32) -> Rc<Mask> {
        let key = (ch, bold, w, h);
        if let Some(mask) = self.masks.get(&key) {
            return mask.clone();
        }
        let w = char_cols(ch).max(1) * w;
        let mut alpha = vec![0u8; (w * h) as usize];
        if !draw_box(ch, w, h, &mut alpha) && !draw_rune(ch, w, h, &mut alpha) && !ch.is_whitespace() {
            match self.font_for(ch, bold) {
                Some((font, id)) => draw_glyph(&font, id, w, h, &mut alpha),
                // nothing on this system can draw it (colour emoji mostly): a hollow box
                None => hollow(w, h, &mut alpha),
            }
        }
        let mask = self.keep(w, alpha);
        self.masks.insert(key, mask.clone());
        mask
    }
}

fn draw_glyph(font: &FontRef<'static>, id: GlyphId, w: i32, h: i32, alpha: &mut [u8]) {
    let upem = font.units_per_em().unwrap_or(1000.0);
    let (asc, desc) = (font.ascent_unscaled(), font.descent_unscaled());
    // shrink characters that are too wide for their cells (icons, fallback fonts)
    let full = EM * h as f32;
    let advance = font.h_advance_unscaled(id) / upem * full;
    let em = if advance > w as f32 + 0.5 { full * w as f32 / advance } else { full };
    let unit = em / upem;
    let x = ((w as f32 - font.h_advance_unscaled(id) * unit) / 2.0).max(0.0);
    let baseline = ((h as f32 - (asc - desc) * unit) / 2.0 + asc * unit).round();
    let Some(outline) = font.outline_glyph(id.with_scale_and_position((asc - desc) * unit, point(x, baseline))) else {
        return;
    };
    let bounds = outline.px_bounds();
    outline.draw(|gx, gy, cover| {
        let (px, py) = (bounds.min.x as i32 + gx as i32, bounds.min.y as i32 + gy as i32);
        if (0..w).contains(&px) && (0..h).contains(&py) {
            alpha[(py * w + px) as usize] = (cover.clamp(0.0, 1.0) * 255.0) as u8;
        }
    });
}

/// Runes are straight strokes only, so they are drawn here and never depend on a font.
#[rustfmt::skip]
const STROKES: &[(char, &[[f32; 4]])] = &[
    ('ᚠ', &[[3., 4., 3., 16.], [3., 9., 7.5, 5.], [3., 13., 7.5, 9.]]),
    ('ᚢ', &[[3., 16., 3., 4.], [3., 4., 7.5, 8.], [7.5, 8., 7.5, 16.]]),
    ('ᚦ', &[[3., 4., 3., 16.], [3., 7., 7.5, 10.], [7.5, 10., 3., 13.]]),
    ('ᚨ', &[[3., 4., 3., 16.], [3., 4., 7.5, 8.], [3., 8., 7.5, 12.]]),
    ('ᚱ', &[[3., 4., 3., 16.], [3., 4., 7.5, 7.], [7.5, 7., 3., 10.], [3., 10., 7.5, 16.]]),
    ('ᚲ', &[[7., 5., 3., 10.], [3., 10., 7., 15.]]),
    ('ᚷ', &[[2., 5., 8., 15.], [8., 5., 2., 15.]]),
    ('ᚹ', &[[3., 4., 3., 16.], [3., 4., 7.5, 7.], [7.5, 7., 3., 10.]]),
    ('ᚺ', &[[2.5, 4., 2.5, 16.], [7.5, 4., 7.5, 16.], [2.5, 8., 7.5, 12.]]),
    ('ᚾ', &[[5., 4., 5., 16.], [2.5, 8., 7.5, 12.]]),
    ('ᛇ', &[[5., 4., 5., 16.], [5., 4., 8., 7.], [5., 16., 2., 13.]]),
    ('ᛉ', &[[5., 4., 5., 16.], [5., 10., 2., 5.], [5., 10., 8., 5.]]),
    ('ᛊ', &[[7., 4., 3., 8.], [3., 8., 7., 12.], [7., 12., 3., 16.]]),
    ('ᛏ', &[[5., 4., 5., 16.], [5., 4., 2., 8.], [5., 4., 8., 8.]]),
    ('ᛒ', &[[3., 4., 3., 16.], [3., 4., 7.5, 7.], [7.5, 7., 3., 10.], [3., 10., 7.5, 13.], [7.5, 13., 3., 16.]]),
    ('ᛟ', &[[5., 4., 8., 8.], [8., 8., 2., 16.], [5., 4., 2., 8.], [2., 8., 8., 16.]]),
    // the ones that look like other letters
    ('ᛁ', &[[5., 4., 5., 16.]]),
    ('ᛃ', &[[5., 4., 2.5, 7.5], [2.5, 7.5, 5., 11.], [5., 9., 7.5, 12.5], [7.5, 12.5, 5., 16.]]),
    ('ᛈ', &[[3., 4., 3., 16.], [3., 4., 5.5, 7.], [5.5, 7., 8., 4.], [3., 16., 5.5, 13.], [5.5, 13., 8., 16.]]),
    ('ᛖ', &[[2.5, 4., 2.5, 16.], [7.5, 4., 7.5, 16.], [2.5, 4., 5., 7.5], [5., 7.5, 7.5, 4.]]),
    ('ᛗ', &[[2.5, 4., 2.5, 16.], [7.5, 4., 7.5, 16.], [2.5, 4., 7.5, 10.], [7.5, 4., 2.5, 10.]]),
    ('ᛚ', &[[3., 4., 3., 16.], [3., 4., 7.5, 8.]]),
    ('ᛜ', &[[5., 6., 8., 10.], [8., 10., 5., 14.], [5., 14., 2., 10.], [2., 10., 5., 6.]]),
    ('ᛞ', &[[2.5, 4., 2.5, 16.], [7.5, 4., 7.5, 16.], [2.5, 4., 7.5, 16.], [7.5, 4., 2.5, 16.]]),
];

/// The ones magic is made of.
pub fn runes() -> impl Iterator<Item = char> {
    STROKES.iter().map(|(ch, _)| *ch).take(16)
}

/// A rune as big as one wants, made of letters: for each cell how close it is to a stroke, from 0 to 1.
pub fn big_rune(ch: char, rows: i32) -> Option<Vec<Vec<f32>>> {
    let (_, strokes) = STROKES.iter().find(|(c, _)| *c == ch)?;
    // from 1 to 9 across and from 3 to 17 down is where they are
    let tall = 14.0 / rows.max(1) as f32;
    let cols = (8.0 / (tall / 2.0)).round() as i32;
    Some((0..rows).map(|row| (0..cols).map(|col| {
        let (x, y) = (1.0 + (col as f32 + 0.5) * tall / 2.0, 3.0 + (row as f32 + 0.5) * tall);
        let far = strokes.iter().map(|[ax, ay, bx, by]| {
            let (dx, dy) = (bx - ax, by - ay);
            let t = (((x - ax) * dx + (y - ay) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
            (x - ax - dx * t).hypot(y - ay - dy * t)
        }).fold(f32::MAX, f32::min);
        (1.0 - far / 1.15).max(0.0)
    }).collect()).collect())
}

fn draw_rune(ch: char, w: i32, h: i32, alpha: &mut [u8]) -> bool {
    let Some((_, strokes)) = STROKES.iter().find(|(c, _)| *c == ch) else { return false };
    // they are written down for a cell of 10 by 20
    let (sx, sy) = (w as f32 / 10.0, h as f32 / 20.0);
    for (i, a) in alpha.iter_mut().enumerate() {
        let (x, y) = (i as i32 % w, i as i32 / w);
        let cover = strokes.iter().map(|s| near((s[0] * sx, s[1] * sy), (s[2] * sx, s[3] * sy), 1.5 * sy, x, y)).fold(0.0, f32::max);
        *a = (cover * 255.0) as u8;
    }
    true
}

fn hollow(w: i32, h: i32, alpha: &mut [u8]) {
    let (left, top) = (w / 5, h / 5);
    for y in top..h - top {
        for x in left..w - left {
            if y == top || y == h - top - 1 || x == left || x == w - left - 1 {
                alpha[(y * w + x) as usize] = 200;
            }
        }
    }
}

/// Lines and blocks, drawn to the cell edges so neighbours join. Returns false when `ch` isn't one.
fn draw_box(ch: char, w: i32, h: i32, alpha: &mut [u8]) -> bool {
    let mut rect = |x0: i32, y0: i32, x1: i32, y1: i32| {
        for y in y0.max(0)..y1.min(h) {
            for x in x0.max(0)..x1.min(w) {
                alpha[(y * w + x) as usize] = 255;
            }
        }
    };
    // arms (up, right, down, left) and whether they are double
    let (arms, double) = match ch {
        '─' => ([0, 1, 0, 1], false),
        '│' => ([1, 0, 1, 0], false),
        '┌' => ([0, 1, 1, 0], false),
        '┐' => ([0, 0, 1, 1], false),
        '└' => ([1, 1, 0, 0], false),
        '┘' => ([1, 0, 0, 1], false),
        '├' => ([1, 1, 1, 0], false),
        '┤' => ([1, 0, 1, 1], false),
        '┬' => ([0, 1, 1, 1], false),
        '┴' => ([1, 1, 0, 1], false),
        '┼' => ([1, 1, 1, 1], false),
        '═' => ([0, 1, 0, 1], true),
        '║' => ([1, 0, 1, 0], true),
        '╔' => ([0, 1, 1, 0], true),
        '╗' => ([0, 0, 1, 1], true),
        '╚' => ([1, 1, 0, 0], true),
        '╝' => ([1, 0, 0, 1], true),
        '╠' => ([1, 1, 1, 0], true),
        '╣' => ([1, 0, 1, 1], true),
        '╦' => ([0, 1, 1, 1], true),
        '╩' => ([1, 1, 0, 1], true),
        '╬' => ([1, 1, 1, 1], true),
        '█' => { rect(0, 0, w, h); return true }
        '▀' => { rect(0, 0, w, h / 2); return true }
        // one to seven eighths, from the bottom
        '▁'..='▇' => { rect(0, h - (ch as i32 - '▁' as i32 + 1) * h / 8, w, h); return true }
        '▌' => { rect(0, 0, w / 2, h); return true }
        '▐' => { rect(w / 2, 0, w, h); return true }
        '░' | '▒' | '▓' => {
            for y in 0..h {
                for x in 0..w {
                    let on = match ch {
                        '░' => x % 2 == 0 && y % 2 == 0,
                        '▒' => (x + y) % 2 == 0,
                        _ => x % 2 == 1 || y % 2 == 1,
                    };
                    if on {
                        rect(x, y, x + 1, y + 1);
                    }
                }
            }
            return true;
        }
        _ => return false,
    };
    // how thick a line is, and its corner; the two strokes of a double line sit `t` to either side of the middle
    let t = (h / 10).max(1);
    let (cx, cy) = ((w - t) / 2, (h - t) / 2);
    let [up, right, down, left] = arms.map(|a| a == 1);
    if !double {
        if up { rect(cx, 0, cx + t, cy + t) }
        if down { rect(cx, cy, cx + t, h) }
        if left { rect(0, cy, cx + t, cy + t) }
        if right { rect(cx, cy, w, cy + t) }
        return true;
    }
    // each of the two strokes stops at the far stroke when nothing leaves on its side, at the near one otherwise
    for side in [-1, 1] {
        let (x, y) = (cx + side * t, cy + side * t);
        let vertical_leaves = if side < 0 { up } else { down };
        let horizontal_leaves = if side < 0 { left } else { right };
        if right { rect(if vertical_leaves { cx + t } else { cx - t }, y, w, y + t) }
        if left { rect(0, y, if vertical_leaves { cx } else { cx + 2 * t }, y + t) }
        if down { rect(x, if horizontal_leaves { cy + t } else { cy - t }, x + t, h) }
        if up { rect(x, 0, x + t, if horizontal_leaves { cy } else { cy + 2 * t }) }
    }
    true
}

/// A grid that is on screen, with the picture of it.
pub struct Panel {
    grid: Grid,
    pub buffer: MemoryRenderBuffer,
    /// only the graphics card has the picture
    gone: bool,
}

impl Panel {
    pub fn new() -> Self {
        Self { grid: Grid::default(), buffer: MemoryRenderBuffer::new(Fourcc::Argb8888, (1, 1), 1, Transform::Normal, None), gone: false }
    }

    /// For a big one that rarely changes: keeps it on the graphics card only.
    pub fn let_go(&mut self) {
        self.buffer.forget_pixels();
        self.gone = true;
    }

    pub fn grid(&self) -> &Grid {
        &self.grid
    }

    /// Shows pixels instead of letters, as many as in this many cells.
    pub fn show_photo(&mut self, data: &[u8], (w, h): (i32, i32)) {
        let size = (w * CW, h * CH);
        self.buffer = MemoryRenderBuffer::from_slice(data, Fourcc::Argb8888, size, 1, Transform::Normal, Some(vec![Rectangle::from_size(size.into())]));
        // whatever letters come next are all new
        self.grid = Grid::default();
        self.gone = false;
    }

    /// Shows `new`, repainting only cells that differ. Returns whether anything changed.
    pub fn update(&mut self, new: Grid, fonts: &mut Fonts) -> bool {
        if new == self.grid || new.w == 0 || new.h == 0 {
            return false;
        }
        let resized = (new.w, new.h) != (self.grid.w, self.grid.h) || std::mem::take(&mut self.gone);
        let size = (new.w * CW, new.h * CH);
        if resized {
            // not resize(): that keeps the old texture when only the shape changes and not the area
            self.buffer = MemoryRenderBuffer::new(Fourcc::Argb8888, size, 1, Transform::Normal, None);
        }
        let mut render = self.buffer.render();
        if resized {
            render.update_opaque_regions(Some(vec![Rectangle::from_size(size.into())]));
        }
        let old = &self.grid;
        let _ = render.draw(|mem| {
            let mut damage: Vec<Rectangle<i32, Buffer>> = Vec::new();
            for y in 0..new.h {
                let (mut first, mut last) = (i32::MAX, -1);
                for x in 0..new.w {
                    let cell = new.get(x, y).unwrap();
                    if !resized && old.get(x, y) == Some(cell) {
                        continue;
                    }
                    paint(mem, new.w * CW, x, y, cell, fonts);
                    // the right half of a wide character is painted with its left half
                    if cell.ch == '\0' && x > 0 {
                        paint(mem, new.w * CW, x - 1, y, new.get(x - 1, y).unwrap(), fonts);
                        first = first.min(x - 1);
                    }
                    first = first.min(x);
                    last = last.max(x + char_cols(cell.ch).max(1) - 1);
                }
                if last >= 0 {
                    let last = last.min(new.w - 1);
                    damage.push(Rectangle::new((first * CW, y * CH).into(), ((last - first + 1) * CW, CH).into()));
                }
            }
            Ok::<_, std::convert::Infallible>(damage)
        });
        drop(render);
        self.grid = new;
        true
    }
}

fn paint(mem: &mut [u8], width: i32, x: i32, y: i32, cell: &Cell, fonts: &mut Fonts) {
    if cell.ch == '\0' {
        return;
    }
    let mask = fonts.mask(cell.ch, cell.bold);
    let w = mask.w.min(width - x * CW);
    let mix = |shift: u32, a: u32| {
        let (f, b) = ((cell.fg >> shift) & 255, (cell.bg >> shift) & 255);
        ((f * a + b * (255 - a) + 127) / 255) as u8
    };
    for py in 0..CH {
        for px in 0..w {
            let a = mask.alpha[(py * mask.w + px) as usize] as u32;
            let at = (((y * CH + py) * width + x * CW + px) * 4) as usize;
            mem[at..at + 4].copy_from_slice(&[mix(0, a), mix(8, a), mix(16, a), 255]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const S: Style = Style::new(0xffffff, 0x000000);

    fn mask_of(ch: char) -> Vec<u8> {
        let mut a = vec![0; (CW * CH) as usize];
        assert!(draw_box(ch, CW, CH, &mut a), "{ch} isn't drawn by hand");
        a
    }

    #[test]
    fn letters_are_forgotten() {
        let mut fonts = Fonts::load("").unwrap();
        let before = fonts.sized('A', false, 300, 600).alpha.clone();
        for w in 100..300 {
            fonts.sized('A', false, w, 2 * w);
            fonts.icon('A', w);
        }
        let all: usize = fonts.masks.values().chain(fonts.icons.values()).map(|m| m.alpha.len()).sum();
        assert!(all == fonts.kept && all <= 4 << 20, "{all} bytes, said to be {}", fonts.kept);
        assert!(!fonts.masks.contains_key(&('A', false, 300, 600)));
        assert_eq!(fonts.sized('A', false, 300, 600).alpha, before);
    }

    #[test]
    fn pages_have_short_titles() {
        let long = "xuefeng1331/RuneWM: A Wayland window manager made of letters: windows are written in runes, and yes, it snows. - Chromium";
        for (title, app, is) in [
            (long, "chromium", "xuefeng1331/RuneWM GitHub - Chromium"),
            (&format!("GitHub - {long}"), "chromium", "xuefeng1331/RuneWM GitHub - Chromium"),
            ("New Tab - Chromium", "chromium", "New Tab - Chromium"),
            ("owner/model \u{b7} Hugging Face \u{2014} Mozilla Firefox", "firefox", "owner/model - Hugging Face - Mozilla Firefox"),
            ("Official Video: a film with a very long name and even more words | Season 2 | Part 4 - YouTube - Brave", "brave-browser",
                "Official Video: a film with a very long\u{2026} - YouTube - Brave"),
            ("Chromium", "chromium", "Chromium"), ("", "chromium", ""),
            ("src/main.rs: a file - Kate", "org.kde.kate", "src/main.rs: a file - Kate"),
        ] {
            assert_eq!(brief(title, app), is);
        }
    }

    #[test]
    fn runes_come_along() {
        let font = FontRef::try_from_slice(RUNES).unwrap();
        assert!(('ᚠ'..='ᛪ').all(|c| font.glyph_id(c).0 != 0));
    }

    #[test]
    fn fit_cuts_by_columns() {
        assert_eq!(fit("hello", 5), "hello");
        assert_eq!(fit("hello!", 5), "hell…");
        assert_eq!(fit("雪風雪風", 5), "雪風…");
        assert_eq!(fit("雪風雪風", 4), "雪…");
        assert_eq!(fit("a\u{7}b\n", 5), "ab");
        assert_eq!(fit("abc", 0), "");
        assert_eq!(fit("abc", 1), "…");
    }

    #[test]
    fn wide_characters_never_leave_halves() {
        let mut g = Grid::new(6, 1, S);
        assert_eq!(g.text(0, 0, "雪風", S), 4);
        assert_eq!(g.get(1, 0).unwrap().ch, '\0');
        g.put(1, 0, 'x', S);
        assert_eq!(g.row(0), " x風  ");
        g.put(2, 0, 'y', S);
        assert_eq!(g.row(0), " xy   ");
        // no room for the second half
        g.put(5, 0, '雪', S);
        assert_eq!(g.get(5, 0).unwrap().ch, ' ');
        // out of bounds is ignored
        g.text(-3, 0, "雪風ab", S);
        g.text(0, 9, "zz", S);
        g.put(-1, 0, '雪', S);
        assert!((0..6).all(|x| g.get(x, 0).unwrap().ch != '\0' || g.get(x - 1, 0).is_some_and(|c| char_cols(c.ch) == 2)));
    }

    /// Every line character must reach the edges it points at, at the same pixels as a straight line does.
    #[test]
    fn box_lines_join() {
        let row = |a: &[u8], y: i32| a[(y * CW) as usize..((y + 1) * CW) as usize].to_vec();
        let col = |a: &[u8], x: i32| (0..CH).map(|y| a[(y * CW + x) as usize]).collect::<Vec<_>>();
        for (set, hor, ver) in [("┌┐└┘├┤┬┴┼", '─', '│'), ("╔╗╚╝╠╣╦╩╬", '═', '║')] {
            let (h, v) = (mask_of(hor), mask_of(ver));
            let arms = [[0, 1, 1, 0], [0, 0, 1, 1], [1, 1, 0, 0], [1, 0, 0, 1], [1, 1, 1, 0], [1, 0, 1, 1], [0, 1, 1, 1], [1, 1, 0, 1], [1; 4]];
            for (ch, [up, right, down, left]) in set.chars().zip(arms) {
                let m = mask_of(ch);
                for (on, got, want) in [
                    (up, row(&m, 0), row(&v, 0)),
                    (down, row(&m, CH - 1), row(&v, CH - 1)),
                    (left, col(&m, 0), col(&h, 0)),
                    (right, col(&m, CW - 1), col(&h, CW - 1)),
                ] {
                    assert_eq!(got, if on == 1 { want } else { vec![0; got.len()] }, "{ch}");
                }
            }
        }
    }

    #[test]
    fn fonts_draw_latin_vietnamese_chinese_and_icons() {
        let mut fonts = Fonts::load("").unwrap();
        for ch in ['A', 'g', 'ệ', 'Đ', '雪', '風', '…', '\u{f011}'] {
            let mask = fonts.mask(ch, false);
            let ink = mask.alpha.iter().filter(|a| **a > 100).count();
            assert!(ink > 5, "{ch} came out empty");
            assert_eq!(mask.alpha.len() as i32, mask.w * CH);
        }
        assert_eq!(fonts.mask('雪', false).w, 2 * CW);
        for ch in ['\u{f0425}', 'ᚠ'] {
            assert_eq!(fonts.icon(ch, 24).alpha.len(), 24 * 24);
        }
        assert!(runes().all(|r| fonts.mask(r, false).alpha.iter().filter(|a| **a > 100).count() > 10));
        // unknown characters show a box and don't panic
        assert!(fonts.mask('\u{e0fff}', false).alpha.len() >= (CW * CH) as usize);
    }

    #[test]
    fn panel_repaints_only_what_changed_and_matches_a_full_paint() {
        let mut fonts = Fonts::load("").unwrap();
        let pixels = |p: &mut Panel| {
            let mut out = Vec::new();
            let _ = p.buffer.render().draw(|m| { out = m.to_vec(); Ok::<_, ()>(vec![]) });
            out
        };
        let mut a = Grid::new(20, 3, S);
        a.text(0, 1, "ab雪風cd", S);
        let mut b = a.clone();
        b.text(1, 1, "雪", S);
        b.text(8, 2, "x", S.bold());
        let mut step = Panel::new();
        assert!(step.update(a, &mut fonts));
        assert!(step.update(b.clone(), &mut fonts));
        assert!(!step.update(b.clone(), &mut fonts));
        let mut fresh = Panel::new();
        fresh.update(b, &mut fonts);
        assert!(pixels(&mut step) == pixels(&mut fresh), "partial repaint differs from a full one");
    }
}
