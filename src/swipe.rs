//! Swipes over a touchpad with three or four fingers. Workspaces and the overview follow the fingers, everything else
//! happens once they have gone far enough.

use crate::{
    config::Switch,
    input::Action,
    motion::Run,
    shell::WORKSPACES,
    state::Rune,
};

/// The four ways are left, right, up and down, in this order.
type Way = usize;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Holds {
    /// not far enough to know
    Nothing,
    /// happens as soon as it is far enough
    Waits,
    /// workspaces, from this one, and the way they go
    Spaces(usize, i32),
    /// the overview, on its way open or (false) closed
    Map(bool),
    /// it has happened, or something came between
    Done,
}

#[derive(Clone, Copy, Debug)]
pub struct Swipe {
    fingers: u32,
    sum: (f64, f64),
    last: (f64, f64),
    way: Way,
    holds: Holds,
}

/// How far that is in one of the four ways.
fn along(way: Way, (x, y): (f64, f64)) -> f64 {
    [-x, x, -y, y][way]
}

fn way((x, y): (f64, f64)) -> Way {
    if x.abs() > y.abs() { (x > 0.0) as Way } else { 2 + (y > 0.0) as Way }
}

/// Where workspaces are while a hand holds them: at both ends they give in only a bit.
fn pulled(from: usize, by: f64) -> f32 {
    let (at, last) = (from as f64 + by.clamp(-1.0, 1.0), (WORKSPACES - 1) as f64);
    let over = at - at.clamp(0.0, last);
    (at - over * 0.85) as f32
}

impl Rune {
    /// Whether it is for the desktop. If not, the app under the pointer gets it.
    pub fn swipe_begins(&mut self, fingers: u32) -> bool {
        let ours = (3..=4).contains(&fingers) && self.deeds(fingers).iter().any(|d| !d.is_empty());
        if !ours || self.barred() || self.drag.is_some() || !self.held_buttons.is_empty() {
            return false;
        }
        self.moved();
        self.swipe = Some(Swipe { fingers, sum: (0.0, 0.0), last: (0.0, 0.0), way: 0, holds: Holds::Nothing });
        true
    }

    fn deeds(&self, fingers: u32) -> &[String] {
        let first = 4 * (fingers as usize - 2);
        &self.config.deeds[first..first + 4]
    }

    pub fn swipe_goes(&mut self, (x, y): (f64, f64)) -> bool {
        let Some(mut swipe) = self.swipe else { return false };
        self.moved();
        swipe.sum = (swipe.sum.0 + x, swipe.sum.1 + y);
        swipe.last = (x, y);
        let long = self.config.mouse.swipe as f64;
        if swipe.holds == Holds::Nothing && swipe.sum.0.hypot(swipe.sum.1) >= 12.0_f64.min(long) {
            swipe.way = way(swipe.sum);
            swipe.holds = self.take_hold(&swipe);
        }
        let far = along(swipe.way, swipe.sum);
        match swipe.holds {
            Holds::Waits if far >= long => {
                swipe.holds = Holds::Done;
                if let Some(action) = self.deed(&swipe) {
                    self.run(action);
                }
            }
            Holds::Spaces(from, by) => {
                if self.wm.ws == from {
                    self.wm.hand = Some(pulled(from, far / (3.0 * long) * by as f64));
                } else {
                    swipe.holds = Holds::Done;
                }
                self.queue_redraw();
            }
            Holds::Map(opens) => {
                let part = (far / (3.0 * long)).clamp(0.0, 1.0) as f32;
                match self.ui.map.as_mut().filter(|m| m.open()) {
                    Some(map) => map.hand = Some(if opens { part } else { 1.0 - part }),
                    None => swipe.holds = Holds::Done,
                }
                self.queue_redraw();
            }
            _ => {}
        }
        self.swipe = Some(swipe);
        true
    }

    fn deed(&self, swipe: &Swipe) -> Option<Action> {
        crate::keys::action(&self.deeds(swipe.fingers)[swipe.way]).ok()
    }

    fn take_hold(&mut self, swipe: &Swipe) -> Holds {
        let look = &self.config.look;
        let moves = look.animations && !look.calm;
        if self.ui.map.as_ref().is_some_and(|m| m.open()) && swipe.way >= 2 {
            // up and down both close it
            return if moves { Holds::Map(false) } else { self.leave_map(self.wm.ws); Holds::Done };
        }
        match self.deed(swipe) {
            Some(Action::Beside(by)) if moves && look.switches() == Switch::Slide && self.ui.map.is_none() => {
                self.show_desktop(false);
                self.arrange_beside();
                Holds::Spaces(self.wm.ws, by)
            }
            Some(Action::Overview) if moves => {
                self.toggle_map();
                Holds::Map(true)
            }
            Some(_) => Holds::Waits,
            None => Holds::Done,
        }
    }

    pub fn swipe_ends(&mut self, cancelled: bool) -> bool {
        let Some(swipe) = self.swipe.take() else { return false };
        let long = self.config.mouse.swipe as f64;
        // a quick flick counts for more than its way
        let far = along(swipe.way, (swipe.sum.0 + 8.0 * swipe.last.0, swipe.sum.1 + 8.0 * swipe.last.1));
        let done = |far: f64| !cancelled && far >= long;
        match swipe.holds {
            Holds::Waits if done(far) => if let Some(action) = self.deed(&swipe) {
                self.run(action);
            },
            Holds::Spaces(from, by) => {
                let to = from as i32 + if done(far) { by } else if done(-far) { -by } else { 0 };
                self.let_go(to.clamp(0, WORKSPACES as i32 - 1) as usize);
            }
            Holds::Map(opens) => {
                let run = Run::new(self.time(), self.config.overview.time as u32, &self.config.look);
                let now = self.time();
                match self.ui.map.as_mut().filter(|m| m.open()) {
                    Some(map) if done(far) == opens => map.turn(1.0, run, now),
                    Some(_) => self.leave_map(self.wm.ws),
                    None => {}
                }
            }
            _ => {}
        }
        self.queue_redraw();
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ways_and_ends() {
        assert_eq!([(-9.0, 2.0), (9.0, -2.0), (1.0, -5.0), (-1.0, 5.0)].map(way), [0, 1, 2, 3]);
        for w in 0..4 {
            let there = [(-9.0, 0.0), (9.0, 0.0), (0.0, -9.0), (0.0, 9.0)][w];
            assert_eq!((way(there), along(w, there)), (w, 9.0));
        }
        assert_eq!((pulled(3, 0.5), pulled(3, -4.0), pulled(3, 4.0)), (3.5, 2.0, 4.0));
        // nothing is beyond the first and the last
        assert!((-0.2..0.0).contains(&pulled(0, -1.0)) && pulled(0, 1.0) == 1.0);
        assert!((9.0..9.2).contains(&pulled(WORKSPACES - 1, 1.0)));
    }
}
