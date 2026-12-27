//! Everything the WM shows by itself.

use smithay::{backend::renderer::element::Id, utils::{Logical, Point}};

pub use crate::bar::{BarPart, Signs, bar_strip, beside_bar};
use crate::{
    snap::Preview,
    canvas::{Picture, Px},
    config::Module,
    menu::Menu,
    motion::{Run, Shot},
    notes::{Note, Leaving},
    snow::Snow,
    stats::Stats,
    text::{CH, CW, Panel},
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
    pub wallpaper: Panel,
    /// a picture turned into letters, once it is ready
    pub paper: Option<crate::art::Made>,
    /// what that was made of, or is being made of
    pub paper_of: Option<crate::art::Source>,
    /// what the wallpaper was made for, and the step of a moving one
    pub paper_key: Option<(PaperKey, u64)>,
    pub intro: Option<Intro>,
    /// told apart from other plain rectangles: what lies under a menu, and under a new wallpaper
    pub shade: Id,
    pub under: Id,
    pub tint: Id,
    /// where a dragged window would land
    pub preview: Option<Preview>,
    pub pane: Id,
    pub snow: Snow,
    pub menu: Option<Menu>,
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
    /// the widest each of them has been
    pub(crate) wide: Vec<i32>,
    /// somebody sees the screen, or a part of it
    pub sharing: bool,
    pub signs: Signs,
    pub mode: String,
    /// the keyboard layout that is on, if there are more
    pub language: String,
}

impl Default for Ui {
    fn default() -> Self {
        Self {
            bar: Picture::default(), parts: Vec::new(), landed: None, chip: (0.0, 0, None), bar_shown: (true, None), wallpaper: Panel::new(), paper: None, paper_of: None,
            paper_key: None, intro: None, shade: Id::new(), under: Id::new(), tint: Id::new(), preview: None, pane: Id::new(),
            snow: Snow::default(), menu: None, menu_gone: None, button: None, notes: Vec::new(), notes_gone: Vec::new(), stats: Stats::default(), says: Vec::new(), spots: Vec::new(), wide: Vec::new(), sharing: false, signs: Signs::default(),
             language: String::new(), mode: String::new(),
        }
    }
}

pub fn cell_at(at: Point<f64, Logical>) -> (i32, i32) {
    ((at.x / CW as f64).floor() as i32, (at.y / CH as f64).floor() as i32)
}

impl Ui {
    /// Whether something of ours has the keyboard to itself.
    pub fn modal(&self) -> bool {
        self.menu.is_some()
    }
}
