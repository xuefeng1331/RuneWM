//! Where things come from and where they go: the direction of an animation, found from the place of the thing or of the button behind it.

use smithay::utils::{Logical, Point};

use crate::canvas::Px;

/// What an animation runs along. The middle of a side is 0 or 1, and `dir` points where it goes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Course {
    /// in rings, from a point of the thing, in its own pixels
    Round((f32, f32)),
    /// from the edges inwards
    Edges,
    /// straight on; both parts together are as long as 1
    Line((f32, f32)),
    /// from the line in the middle to both sides, across (x) or down (y)
    Middle((f32, f32)),
    /// the other way round
    Sides((f32, f32)),
}

/// What is known about the thing that comes or goes.
#[derive(Clone, Copy, Debug)]
pub struct Place {
    pub area: Px,
    /// what it lies in
    pub room: Px,
    /// the button behind it
    pub button: Option<Px>,
    pub pointer: Point<i32, Logical>,
    /// any number that stays the same as long as the animation runs
    pub dice: u32,
}

crate::config::named!(/// Where an animation begins, as the user says it.
    Way {
        Auto = "auto", Center = "center", Edges = "edges", Left = "left", Right = "right", Top = "top", Bottom = "bottom",
        TopLeft = "topleft", TopRight = "topright", BottomLeft = "bottomleft", BottomRight = "bottomright",
        Doors = "doors", Curtain = "curtain", Pointer = "pointer", Random = "random",
    });
crate::config::named!(/// How letters spread along the way.
    Pattern { Wave = "wave", Streaks = "streaks", Blinds = "blinds", Spiral = "spiral", Chess = "chess", Scatter = "scatter" });
crate::config::named!(/// Which way workspaces go. Auto is the way the bar runs.
    Travel { Auto = "auto", Across = "across", Down = "down" });

/// Straight on, from the side `(x, y)` points to: -1 is left or above, 1 is right or below.
fn from_side(x: i32, y: i32) -> Course {
    let long = (x.abs() + y.abs()).max(1) as f32;
    Course::Line((-x as f32 / long, -y as f32 / long))
}

fn middle(area: Px) -> (i32, i32) {
    (area.loc.x + area.size.w / 2, area.loc.y + area.size.h / 2)
}

impl Way {
    pub fn course(self, place: &Place) -> Course {
        let Place { area, room, .. } = *place;
        let (w, h) = (area.size.w as f32, area.size.h as f32);
        let point = |(x, y): (i32, i32)| Course::Round(((x - area.loc.x) as f32, (y - area.loc.y) as f32));
        match self {
            Self::Auto => match place.button {
                Some(button) => beside(area, button),
                None => {
                    let ((x, y), (mx, my)) = (middle(area), middle(room));
                    // near the middle is the middle
                    let side = |off: i32, all: i32| if off.abs() * 10 > all { off.signum() } else { 0 };
                    match (side(x - mx, room.size.w), side(y - my, room.size.h)) {
                        (0, 0) => Course::Round((w / 2.0, h / 2.0)),
                        (x, y) => from_side(x, y),
                    }
                }
            },
            Self::Center => Course::Round((w / 2.0, h / 2.0)),
            Self::Edges => Course::Edges,
            Self::Left => from_side(-1, 0),
            Self::Right => from_side(1, 0),
            Self::Top => from_side(0, -1),
            Self::Bottom => from_side(0, 1),
            Self::TopLeft => from_side(-1, -1),
            Self::TopRight => from_side(1, -1),
            Self::BottomLeft => from_side(-1, 1),
            Self::BottomRight => from_side(1, 1),
            Self::Doors => Course::Middle((1.0, 0.0)),
            Self::Curtain => Course::Sides((1.0, 0.0)),
            Self::Pointer => point(place.button.map_or((place.pointer.x, place.pointer.y), middle)),
            Self::Random => {
                const ANY: [Way; 12] = [
                    Way::Center, Way::Edges, Way::Left, Way::Right, Way::Top, Way::Bottom, Way::TopLeft, Way::TopRight, Way::BottomLeft,
                    Way::BottomRight, Way::Doors, Way::Curtain,
                ];
                // numbers that follow each other shouldn't give ways that do
                ANY[(place.dice.wrapping_mul(2_654_435_761) >> 16) as usize % ANY.len()].course(place)
            }
        }
    }
}

/// From the side of `area` where `button` is; from the nearest corner if it is on top of it.
fn beside(area: Px, button: Px) -> Course {
    let side = |from: i32, size: i32, b: i32, long: i32| if b + long <= from { -1 } else if b >= from + size { 1 } else { 0 };
    let x = side(area.loc.x, area.size.w, button.loc.x, button.size.w);
    let y = side(area.loc.y, area.size.h, button.loc.y, button.size.h);
    // a menu that opens right at the pointer touches it with a corner
    if (x, y) != (0, 0) && button.size.w > 0 {
        return from_side(x, y);
    }
    let ((bx, by), (mx, my)) = (middle(button), middle(area));
    match ((bx - mx).signum(), (by - my).signum()) {
        (0, 0) => Course::Round((area.size.w as f32 / 2.0, area.size.h as f32 / 2.0)),
        (x, y) => from_side(x, y),
    }
}

impl Course {
    /// Which side something slides in from, as a part of the distance.
    pub fn slides(self) -> (f32, f32) {
        match self {
            Self::Line((x, y)) => {
                // as far on a diagonal as straight on
                let long = (x * x + y * y).sqrt().max(0.01);
                (-x / long, -y / long)
            }
            // from below, when there is no side to come from
            _ => (0.0, 1.0),
        }
    }

    /// The point that stays where it is while something grows, in parts of its size.
    pub fn holds(self, size: (i32, i32)) -> (f32, f32) {
        match self {
            Self::Round((x, y)) => (x / size.0.max(1) as f32, y / size.1.max(1) as f32),
            Self::Line((x, y)) => {
                let end = |d: f32| if d == 0.0 { 0.5 } else { 0.5 - d.signum() * 0.5 };
                (end(x), end(y))
            }
            _ => (0.5, 0.5),
        }
    }

    /// The same way from its other end.
    pub fn back(self) -> Self {
        match self {
            Self::Line((x, y)) => Self::Line((-x, -y)),
            Self::Middle(dir) => Self::Sides(dir),
            Self::Sides(dir) => Self::Middle(dir),
            way => way,
        }
    }

    /// For the shader: its kind, and its two numbers.
    pub fn numbers(self) -> (f32, (f32, f32)) {
        match self {
            Self::Round(at) => (0.0, at),
            Self::Line(dir) => (1.0, dir),
            Self::Edges => (2.0, (1.0, 1.0)),
            Self::Middle(dir) => (3.0, dir),
            Self::Sides(dir) => (4.0, dir),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{canvas::px, config::Field};

    fn place(area: Px, button: Option<Px>) -> Place {
        Place { area, room: px(0, 0, 1920, 1080), button, pointer: (500, 400).into(), dice: 7 }
    }

    #[test]
    fn windows_come_from_where_they_are() {
        let auto = |x, y, w, h| Way::Auto.course(&place(px(x, y, w, h), None));
        assert_eq!(auto(0, 0, 1920, 1080), Course::Round((960.0, 540.0)));
        assert_eq!(auto(0, 40, 960, 1040), Course::Line((1.0, 0.0)));
        assert_eq!(auto(960, 40, 960, 1040), Course::Line((-1.0, 0.0)));
        assert_eq!(auto(0, 540, 1920, 540), Course::Line((0.0, -1.0)));
        assert_eq!(auto(960, 0, 960, 540), Course::Line((-0.5, 0.5)));
    }

    #[test]
    fn menus_come_from_their_button() {
        let from = |area, button| Way::Auto.course(&place(area, Some(button)));
        // under a bar at the top, even when it hangs over to one side
        assert_eq!(from(px(1400, 50, 480, 300), px(1500, 4, 60, 32)), Course::Line((0.0, 1.0)));
        assert_eq!(from(px(1400, 700, 480, 300), px(1500, 1040, 60, 32)), Course::Line((0.0, -1.0)));
        assert_eq!(from(px(80, 300, 480, 300), px(4, 400, 60, 60)), Course::Line((1.0, 0.0)));
        assert_eq!(from(px(1300, 300, 480, 300), px(1850, 400, 60, 60)), Course::Line((-1.0, 0.0)));
        // at the pointer, whichever way it had room for
        assert_eq!(from(px(500, 400, 300, 300), px(500, 400, 0, 0)), Course::Line((0.5, 0.5)));
        assert_eq!(from(px(200, 100, 300, 300), px(500, 400, 0, 0)), Course::Line((-0.5, -0.5)));
        // and out of the button itself
        assert_eq!(Way::Pointer.course(&place(px(1400, 50, 480, 300), Some(px(1500, 4, 60, 32)))), Course::Round((130.0, -30.0)));
    }

    #[test]
    fn every_way_leads_somewhere() {
        for name in Way::NAMES {
            for dice in 0..40 {
                let area = px(100, 100, 0, 0);
                let course = Way::read(name).unwrap().course(&Place { dice, ..place(area, None) });
                let ((x, y), (kind, (a, b))) = (course.holds((0, 0)), course.numbers());
                assert!([x, y, kind, a, b, course.slides().0, course.slides().1].iter().all(|n| n.is_finite()), "{name}: {course:?}");
            }
        }
        assert_eq!(from_side(-1, 0).slides(), (-1.0, 0.0));
        assert_eq!((from_side(-1, 0).holds((9, 9)), from_side(1, 1).holds((9, 9))), ((0.0, 0.5), (1.0, 1.0)));
    }
}
