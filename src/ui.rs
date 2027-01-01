//! Everything the WM shows by itself.

use smithay::{backend::renderer::element::Id, utils::{Logical, Point}};

use std::time::Duration;

pub use crate::bar::{BarPart, Signs, bar_strip, beside_bar};
use crate::{
    snap::Preview,
    canvas::{Canvas, Picture, Px},
    config::{Look, Module, Place},
    menu::Menu,
    motion::{Run, Shot},
    notes::{Note, Leaving},
    snow::Snow,
    stats::Stats,
    text::{CH, CW, Fonts, Panel, text_cols},
};

/// A new wallpaper on its way.
pub struct Intro {
    pub run: Run,
    pub new: Option<Shot>,
    pub old: Option<Shot>,
}

/// The look, the size in cells, whether it is a picture.
type PaperKey = (u64, (i32, i32), bool);

pub struct Ui {
    pub bar: Picture,
    /// where on screen each part of the bar was drawn
    pub parts: Vec<(Px, BarPart)>,
    /// the workspace a window has just been sent to
    pub landed: Option<(usize, Run)>,
    /// the chip on the current workspace: where it came from, where it goes
    pub(crate) chip: (f32, usize, Option<Run>),
    /// whether a hiding bar is out, and since when
    pub bar_shown: (bool, Option<Run>),
    /// since when the pointer is away from a bar that hides
    pub bar_left: Option<Duration>,
    pub wallpaper: Panel,
    /// the name on the wallpaper
    pub sigil: Picture,
    /// a picture turned into letters, once it is ready
    pub paper: Option<crate::art::Made>,
    /// what that was made of, or is being made of
    pub paper_of: Option<crate::art::Source>,
    /// what the wallpaper was made for, and the step of a moving one
    pub paper_key: Option<(PaperKey, u64)>,
    pub intro: Option<Intro>,
    /// how everything looked before, on its way out
    pub shed: Option<(Shot, Run)>,
    pub gauge: Option<crate::quick::Gauge>,
    /// whether Caps Lock is on
    pub caps: bool,
    /// a whole look is being put on
    pub dressing: bool,
    /// how many parts of a picture are menus and the like
    pub over: usize,
    /// told apart from other plain rectangles: what lies under a menu, and under a new wallpaper
    pub shade: Id,
    pub under: Id,
    pub tint: Id,
    /// where a dragged window would land
    pub preview: Option<Preview>,
    /// small pictures of windows for their list, and whether they are as the windows are
    pub shots: std::collections::HashMap<u64, (crate::motion::Shot, bool)>,
    /// all workspaces at once
    pub map: Option<crate::overview::Map>,
    pub pane: Id,
    pub snow: Snow,
    pub menu: Option<Menu>,
    /// the settings while something else has the keyboard
    pub parked: Option<Menu>,
    /// where they stood last
    pub put: Option<(i32, i32)>,
    /// what the next window to choose a picture is for
    pub browses: Option<crate::browse::Browse>,
    /// the folder somebody was in last
    pub browsed: Option<std::path::PathBuf>,
    pub menu_gone: Option<(Menu, Run)>,
    /// the part of the bar that was just pressed
    pub button: Option<Px>,
    pub notes: Vec<Note>,
    pub notes_gone: Vec<Leaving>,
    pub stats: Stats,
    /// what the user's own parts of the bar say
    pub(crate) says: Vec<String>,
    /// where each part of the bar is
    pub spots: Vec<(Px, Module)>,
    /// the part that keys go to, and which of those that are alike
    pub walk: Option<(BarPart, usize)>,
    /// the widest each of them has been
    pub(crate) wide: Vec<i32>,
    /// somebody sees the screen, or a part of it
    pub sharing: bool,
    pub signs: Signs,
    /// what the pointer rests on
    pub tip: Option<crate::tips::Tip>,
    /// what the input method suggests
    pub shelf: crate::scribe::Shelf,
    pub mode: String,
    /// the keyboard layout that is on, if there are more
    pub language: String,
}

impl Default for Ui {
    fn default() -> Self {
        Self {
            bar: Picture::default(), parts: Vec::new(), landed: None, chip: (0.0, 0, None), bar_shown: (true, None), bar_left: None, wallpaper: Panel::new(), sigil: Picture::default(), paper: None, paper_of: None,
            paper_key: None, intro: None, shed: None, gauge: None, caps: false, dressing: false, over: 0, shade: Id::new(), under: Id::new(), tint: Id::new(), preview: None, shots: Default::default(), map: None, pane: Id::new(),
            snow: Snow::default(), menu: None, parked: None, put: None, browses: None, browsed: None, menu_gone: None, button: None, notes: Vec::new(), notes_gone: Vec::new(), stats: Stats::default(), says: Vec::new(), spots: Vec::new(), walk: None, wide: Vec::new(), sharing: false, signs: Signs::default(), tip: None, shelf: Default::default(),
             language: String::new(), mode: String::new(),
        }
    }
}

pub fn cell_at(at: Point<f64, Logical>) -> (i32, i32) {
    ((at.x / CW as f64).floor() as i32, (at.y / CH as f64).floor() as i32)
}

/// From the sigil to the upper or lower edge. Letters have some air of their own above and below, so it looks like the 30 beside it.
pub const SIGIL: i32 = 32;

impl Ui {
    /// Paints the name on the wallpaper, and tells where it goes in this room.
    pub fn sigil(&mut self, look: &Look, room: Px, fonts: &mut Fonts) -> Point<i32, Logical> {
        const BESIDE: i32 = 6;
        let size = look.signature_size;
        // never wider than the screen
        let text = crate::text::fit(&crate::stats::filled(&look.signature), (((room.size.w - 60) as f32 / (CW as f32 * size)) as i32).max(1));
        let cols = text_cols(&text).max(1);
        self.sigil.show((look.stamp, &text), || {
            let (wide, tall) = (cols * CW + 1 + 2 * BESIDE, CH + 1);
            let mut c = Canvas::zoomed(wide, tall, crate::canvas::zoom() * size);
            // no line of the wallpaper goes through it
            if crate::art::ours(&look.wallpaper) {
                c.rect(crate::canvas::px(0, 0, wide, tall), look.theme.background);
            }
            let mut x = BESIDE;
            for ch in text.chars() {
                let along = (x - BESIDE) as f32 / ((cols - 1) * CW).max(1) as f32;
                let ink = if look.signature_colors.is_empty() { look.theme.accent } else { look.signature_colors.at(along) };
                // a dark edge, or it can't be seen on every picture
                if !crate::art::ours(&look.wallpaper) {
                    c.text(fonts, x + 1, 1, &ch.to_string(), 0x000000, true);
                }
                x = c.text(fonts, x, 0, &ch.to_string(), ink, true);
            }
            c
        });
        let (w, h) = (((cols * CW + 1) as f32 * size) as i32, ((CH + 1) as f32 * size) as i32);
        let Place::At(x, y) = look.signature_place else { return room.loc };
        let along = |from: i32, room: i32, own: i32, part: f32| from + ((room - own) as f32 * part / 100.0) as i32;
        (along(room.loc.x + 30, room.size.w - 60, w, x) - (BESIDE as f32 * size) as i32, along(room.loc.y + SIGIL, room.size.h - 2 * SIGIL, h, y)).into()
    }

    /// Whether something of ours has the keyboard to itself.
    pub fn modal(&self) -> bool {
        self.menu.is_some() || self.map.as_ref().is_some_and(|m| m.open())
    }
}
