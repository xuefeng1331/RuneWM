//! The bar without a mouse: arrows go from part to part, and Enter clicks on one.

use smithay::{input::keyboard::Keysym, utils::{Logical, Point}};

use crate::{
    bar::{BarPart, on_side},
    canvas::Px,
    config::Bar,
    input::{Hit, LEFT, MIDDLE, RIGHT},
    state::Rune,
    ui::Ui,
};

impl Ui {
    /// All parts as they are seen from one end of the bar to the other. The small ones in a big one count, the big one doesn't.
    fn along(&self, side: bool) -> Vec<(Px, BarPart)> {
        let big = |i: usize, r: &Px| self.parts[i + 1..].iter().any(|(small, _)| r.contains_rect(*small));
        let mut all: Vec<_> = self.parts.iter().enumerate().filter(|(i, (r, _))| !big(*i, r)).map(|(_, part)| *part).collect();
        all.sort_by_key(|(r, _)| if side { (r.loc.y, r.loc.x) } else { (r.loc.x, r.loc.y) });
        all
    }

    /// Where the keys are on the bar: this one of all parts of its kind, or the last there is.
    fn walked(&self, side: bool) -> Option<(usize, Vec<(Px, BarPart)>)> {
        let ((part, nth), all) = (self.walk?, self.along(side));
        let at = all.iter().enumerate().filter(|(_, (_, p))| *p == part).map(|(i, _)| i).take(nth + 1).last();
        // it may be gone, such as the icon of an app that has quit
        (!all.is_empty()).then(|| (at.unwrap_or(0), all))
    }
}

impl Rune {
    /// The part of the bar that keys go to now.
    pub fn walking(&self) -> Option<(Px, BarPart)> {
        self.ui.walked(on_side(&self.config.look)).map(|(at, all)| all[at])
    }

    /// Where the bar is used: at the part the keys are on, or at the pointer.
    pub fn bar_point(&self) -> Point<i32, Logical> {
        match self.walking() {
            Some((r, _)) => r.loc + Point::from((r.size.w / 2, r.size.h / 2)),
            None => self.pointer.current_location().to_i32_floor(),
        }
    }

    /// Whether a window fills the screen, and the bar can't be seen.
    pub fn bar_covered(&self) -> bool {
        self.wm.visible().iter().any(|w| w.fullscreen)
    }

    pub fn walk_bar(&mut self) {
        if self.ui.walk.is_some() || self.barred() || self.bar_covered() || self.config.look.bar == Bar::Off {
            return self.leave_bar();
        }
        self.close_menu();
        self.park(true);
        self.walk_to(self.ui.along(on_side(&self.config.look)), 0);
    }

    pub fn leave_bar(&mut self) {
        if self.ui.walk.take().is_some() {
            self.watch_bar();
            self.rest_on_bar();
            self.queue_redraw();
            // later, as this may be in the middle of a key
            self.handle.insert_idle(|state| state.refocus());
        }
    }

    fn walk_to(&mut self, all: Vec<(Px, BarPart)>, at: usize) {
        let Some((_, part)) = all.get(at) else { return };
        self.ui.walk = Some((*part, all[..at].iter().filter(|(_, p)| p == part).count()));
        self.watch_bar();
        self.rest_on_bar();
        self.queue_redraw();
    }

    /// Whether the bar knows what to do with a key. Everything else is for the app, as always.
    pub fn walk_wants(&self, sym: Keysym) -> bool {
        use Keysym as K;
        matches!(sym, K::Left | K::Right | K::Up | K::Down | K::Tab | K::ISO_Left_Tab | K::Home | K::End | K::Return | K::KP_Enter | K::space | K::Menu | K::Delete | K::Escape)
    }

    pub fn walk_key(&mut self, sym: Keysym) {
        use Keysym as K;
        let (side, shift) = (on_side(&self.config.look), self.keyboard.modifier_state().shift);
        let Some((at, all)) = self.ui.walked(side) else { return self.leave_bar() };
        let (on, last) = (all[at].1, all.len() - 1);
        let (back, forth, up, down) = if side { (K::Up, K::Down, K::Right, K::Left) } else { (K::Left, K::Right, K::Up, K::Down) };
        match sym {
            K::Escape => self.leave_bar(),
            K::Home => self.walk_to(all, 0),
            K::End => self.walk_to(all, last),
            _ if sym == back || sym == K::ISO_Left_Tab || sym == K::Tab && shift => self.walk_to(all, at.checked_sub(1).unwrap_or(last)),
            _ if sym == forth || sym == K::Tab => self.walk_to(all, if at == last { 0 } else { at + 1 }),
            _ if sym == up || sym == down => self.wheel_on_bar(Some(on), if sym == up { -1.0 } else { 1.0 }),
            _ => {
                let button = match sym { K::Menu => RIGHT, K::Delete => MIDDLE, _ if shift => RIGHT, _ => LEFT };
                self.press(button, &Hit::Bar(Some(on)));
                // off to somewhere else, so the keys go along
                if !self.ui.busy() && matches!(on, BarPart::Workspace(_) | BarPart::Window(_) | BarPart::Overview | BarPart::Own(_) | BarPart::Tray(_)) {
                    self.leave_bar();
                }
                self.watch_bar();
                self.rest_on_bar();
            }
        }
    }
}
