//! Tiling, in whole cells. A workspace is a tree of splits; the leaves are window ids.

use crate::text::{CH, CW};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Rect {
    pub const fn new(x: i32, y: i32, w: i32, h: i32) -> Self {
        Self { x, y, w, h }
    }
    pub fn contains(&self, x: i32, y: i32) -> bool {
        (self.x..self.x + self.w).contains(&x) && (self.y..self.y + self.h).contains(&y)
    }
    /// Everything but the one-cell frame.
    pub fn inner(&self) -> Rect {
        Rect::new(self.x + 1, self.y + 1, (self.w - 2).max(1), (self.h - 2).max(1))
    }
    /// Moved (and shrunk if it must be) to lie inside `area`.
    pub fn clamp_to(&self, area: Rect) -> Rect {
        let (w, h) = (self.w.min(area.w), self.h.min(area.h));
        Rect::new(self.x.clamp(area.x, area.x + area.w - w), self.y.clamp(area.y, area.y + area.h - h), w, h)
    }
    /// It may hang over the edge, as long as its title can be grabbed.
    pub fn within_reach(&self, area: Rect) -> Rect {
        Rect { x: self.x.clamp(area.x + 4 - self.w, area.x + area.w - 4), y: self.y.clamp(area.y, area.y + area.h - 1), ..*self }
    }
    pub fn centred_in(w: i32, h: i32, area: Rect) -> Rect {
        Rect::new(area.x + (area.w - w) / 2, area.y + (area.h - h) / 2, w, h).clamp_to(area)
    }
}

/// The smallest tile, frame included.
pub const MIN_W: i32 = 12;
pub const MIN_H: i32 = 4;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Dir {
    Left,
    Right,
    Up,
    Down,
}

#[derive(Clone, Debug, PartialEq)]
enum Node {
    Leaf(u64),
    Split { across: bool, ratio: f32, a: Box<Node>, b: Box<Node> },
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tree {
    root: Option<Node>,
}

/// `across`: the halves sit side by side.
fn halves(area: Rect, across: bool, ratio: f32) -> (Rect, Rect) {
    let cut = |len: i32, min: i32| {
        let at = (len as f32 * ratio).round() as i32;
        if len >= 2 * min { at.clamp(min, len - min) } else { len / 2 }
    };
    if across {
        let w = cut(area.w, MIN_W);
        (Rect { w, ..area }, Rect { x: area.x + w, w: area.w - w, ..area })
    } else {
        let h = cut(area.h, MIN_H);
        (Rect { h, ..area }, Rect { y: area.y + h, h: area.h - h, ..area })
    }
}

impl Node {
    fn arrange(&self, area: Rect, out: &mut Vec<(u64, Rect)>) {
        match self {
            Node::Leaf(id) => out.push((*id, area)),
            Node::Split { across, ratio, a, b } => {
                let (first, second) = halves(area, *across, *ratio);
                a.arrange(first, out);
                b.arrange(second, out);
            }
        }
    }

    fn has(&self, id: u64) -> bool {
        match self {
            Node::Leaf(leaf) => *leaf == id,
            Node::Split { a, b, .. } => a.has(id) || b.has(id),
        }
    }

    fn leaf_mut(&mut self, id: u64) -> Option<&mut Node> {
        match self {
            Node::Leaf(leaf) => (*leaf == id).then_some(self),
            Node::Split { a, b, .. } => a.leaf_mut(id).or_else(|| b.leaf_mut(id)),
        }
    }

    /// The tree without `id`; its sibling takes the space.
    fn without(self, id: u64) -> Option<Node> {
        match self {
            Node::Leaf(leaf) => (leaf != id).then_some(Node::Leaf(leaf)),
            Node::Split { across, ratio, a, b } => match (a.without(id), b.without(id)) {
                (Some(a), Some(b)) => Some(Node::Split { across, ratio, a: a.into(), b: b.into() }),
                (one, other) => one.or(other),
            },
        }
    }

    fn rename(&mut self, f: &impl Fn(u64) -> u64) {
        match self {
            Node::Leaf(id) => *id = f(*id),
            Node::Split { a, b, .. } => {
                a.rename(f);
                b.rename(f);
            }
        }
    }

    /// Moves the split line that forms `side` of `id` to cell `at`. The innermost such split wins.
    fn set_edge(&mut self, id: u64, side: Dir, at: i32, area: Rect) -> bool {
        let Node::Split { across, ratio, a, b } = self else { return false };
        let (first, second) = halves(area, *across, *ratio);
        let in_a = a.has(id);
        if if in_a { a.set_edge(id, side, at, first) } else { b.set_edge(id, side, at, second) } {
            return true;
        }
        let ours = match side {
            Dir::Right => *across && in_a,
            Dir::Left => *across && !in_a,
            Dir::Down => !*across && in_a,
            Dir::Up => !*across && !in_a,
        };
        if ours {
            let (from, len, min) = if *across { (area.x, area.w, MIN_W) } else { (area.y, area.h, MIN_H) };
            if len >= 2 * min {
                *ratio = (at - from).clamp(min, len - min) as f32 / len as f32;
            }
        }
        ours
    }

    fn flip_parent(&mut self, id: u64) {
        if let Node::Split { across, a, b, .. } = self {
            if **a == Node::Leaf(id) || **b == Node::Leaf(id) {
                *across = !*across;
            } else {
                a.flip_parent(id);
                b.flip_parent(id);
            }
        }
    }
}

impl Tree {
    pub fn arrange(&self, area: Rect) -> Vec<(u64, Rect)> {
        let mut out = Vec::new();
        if let Some(root) = &self.root {
            root.arrange(area, &mut out);
        }
        out
    }

    pub fn has(&self, id: u64) -> bool {
        self.root.as_ref().is_some_and(|r| r.has(id))
    }

    /// Splits `target` (else the biggest tile) for `id`, on `side` or along its longer edge.
    /// Returns false, changing nothing, when no tile is big enough to split.
    pub fn insert(&mut self, id: u64, target: Option<u64>, side: Option<Dir>, area: Rect) -> bool {
        let Some(root) = &mut self.root else {
            self.root = Some(Node::Leaf(id));
            return true;
        };
        let mut tiles = Vec::new();
        root.arrange(area, &mut tiles);
        tiles.sort_by_key(|(leaf, r)| (Some(*leaf) != target, -(r.w * r.h)));
        for (leaf, r) in tiles {
            let wide = r.w * CW >= r.h * CH;
            let wanted = side.filter(|_| Some(leaf) == target);
            let across = wanted.map_or(wide, |s| matches!(s, Dir::Left | Dir::Right));
            let fits = |across: bool| if across { r.w >= 2 * MIN_W } else { r.h >= 2 * MIN_H };
            let across = if fits(across) { across } else if fits(!across) { !across } else { continue };
            let node = root.leaf_mut(leaf).unwrap();
            let (new, old) = (Box::new(Node::Leaf(id)), Box::new(Node::Leaf(leaf)));
            let (a, b) = if matches!(wanted, Some(Dir::Left | Dir::Up)) { (new, old) } else { (old, new) };
            *node = Node::Split { across, ratio: 0.5, a, b };
            return true;
        }
        false
    }

    /// Puts `id` on one side of everything else. Returns false, changing nothing, when there is no room.
    pub fn insert_beside(&mut self, id: u64, side: Dir, area: Rect) -> bool {
        let across = matches!(side, Dir::Left | Dir::Right);
        if self.root.is_some() && if across { area.w < 2 * MIN_W } else { area.h < 2 * MIN_H } {
            return false;
        }
        let new = Node::Leaf(id);
        self.root = Some(match self.root.take() {
            None => new,
            Some(old) => {
                let (a, b) = if matches!(side, Dir::Left | Dir::Up) { (new, old) } else { (old, new) };
                Node::Split { across, ratio: 0.5, a: a.into(), b: b.into() }
            }
        });
        true
    }

    pub fn place(&self, id: u64, area: Rect) -> Option<Rect> {
        self.arrange(area).into_iter().find(|(leaf, _)| *leaf == id).map(|(_, r)| r)
    }

    pub fn remove(&mut self, id: u64) {
        self.root = self.root.take().and_then(|r| r.without(id));
    }

    pub fn swap(&mut self, one: u64, other: u64) {
        if self.has(one) && self.has(other)
            && let Some(root) = &mut self.root
        {
            root.rename(&|id| if id == one { other } else if id == other { one } else { id });
        }
    }

    /// Returns whether there is anything on that side to share the room with.
    pub fn set_edge(&mut self, id: u64, side: Dir, at: i32, area: Rect) -> bool {
        self.has(id) && self.root.as_mut().is_some_and(|root| root.set_edge(id, side, at, area))
    }

    pub fn flip(&mut self, id: u64) {
        if let Some(root) = &mut self.root {
            root.flip_parent(id);
        }
    }
}

/// The closest rectangle in a direction, preferring ones that sit straight across from `from`.
pub fn neighbour(from: (u64, Rect), all: &[(u64, Rect)], dir: Dir) -> Option<u64> {
    // twice the centre, to stay in whole numbers
    let mid = |r: Rect| (2 * r.x + r.w, 2 * r.y + r.h);
    let (id, r) = from;
    let (cx, cy) = mid(r);
    all.iter()
        .filter(|(other, _)| *other != id)
        .filter_map(|(other, o)| {
            let (ox, oy) = mid(*o);
            // cells are twice as tall as wide
            let (ahead, aside, facing) = match dir {
                Dir::Left => (cx - ox, (cy - oy).abs() * 2, o.y < r.y + r.h && r.y < o.y + o.h),
                Dir::Right => (ox - cx, (cy - oy).abs() * 2, o.y < r.y + r.h && r.y < o.y + o.h),
                Dir::Up => ((cy - oy) * 2, (cx - ox).abs(), o.x < r.x + r.w && r.x < o.x + o.w),
                Dir::Down => ((oy - cy) * 2, (cx - ox).abs(), o.x < r.x + r.w && r.x < o.x + o.w),
            };
            (ahead > 0).then_some(((!facing, ahead + aside), *other))
        })
        .min_by_key(|(score, _)| *score)
        .map(|(_, other)| other)
}

#[cfg(test)]
mod tests {
    use super::*;

    const AREA: Rect = Rect::new(0, 1, 192, 53);

    /// Tiles cover the area exactly, with no overlap.
    fn check(tree: &Tree, area: Rect, count: usize) {
        let tiles = tree.arrange(area);
        assert_eq!(tiles.len(), count);
        let mut seen = vec![0u8; (area.w * area.h) as usize];
        for (_, r) in &tiles {
            assert!(r.w > 0 && r.h > 0, "{r:?}");
            for y in r.y..r.y + r.h {
                for x in r.x..r.x + r.w {
                    seen[((y - area.y) * area.w + x - area.x) as usize] += 1;
                }
            }
        }
        assert!(seen.iter().all(|n| *n == 1));
    }

    fn filled(n: u64) -> Tree {
        let mut t = Tree::default();
        for id in 1..=n {
            assert!(t.insert(id, id.checked_sub(1).filter(|p| *p > 0), None, AREA));
        }
        t
    }

    #[test]
    fn windows_come_and_go() {
        let mut t = filled(9);
        check(&t, AREA, 9);
        for (left, id) in [5, 1, 9, 3, 2, 8, 7, 4, 6].into_iter().enumerate() {
            t.remove(id);
            assert!(!t.has(id));
            check_or_empty(&t, 8 - left);
        }
        assert_eq!(t, Tree::default());
        t.remove(42);
    }

    fn check_or_empty(t: &Tree, n: usize) {
        if n == 0 { assert!(t.arrange(AREA).is_empty()) } else { check(t, AREA, n) }
    }

    #[test]
    fn stops_splitting_when_tiles_are_too_small() {
        let mut t = Tree::default();
        let mut n = 0;
        while t.insert(n, n.checked_sub(1), None, AREA) {
            n += 1;
            assert!(n < 1000);
        }
        assert!(n > 40, "only {n} windows fit");
        check(&t, AREA, n as usize);
        assert!(t.arrange(AREA).iter().all(|(_, r)| r.w >= MIN_W && r.h >= MIN_H));
        // a monitor swap can leave less room than the tree was made for
        let tiny = Rect::new(0, 0, 100, 30);
        assert_eq!(t.arrange(tiny).len(), n as usize);
    }

    #[test]
    fn dropping_on_a_side_puts_it_there() {
        for (side, new, old) in [
            (Dir::Left, (0, 1), (96, 1)),
            (Dir::Right, (96, 1), (0, 1)),
            (Dir::Up, (0, 1), (0, 28)),
            (Dir::Down, (0, 28), (0, 1)),
        ] {
            let mut t = filled(1);
            assert!(t.insert(2, Some(1), Some(side), AREA));
            let at = |id| t.arrange(AREA).into_iter().find(|(i, _)| *i == id).map(|(_, r)| (r.x, r.y)).unwrap();
            assert_eq!((at(2), at(1)), (new, old), "{side:?}");
        }
    }

    #[test]
    fn beside_everything() {
        let mut t = filled(3);
        assert!(t.insert_beside(9, Dir::Left, AREA));
        check(&t, AREA, 4);
        assert_eq!(t.place(9, AREA), Some(Rect::new(0, 1, 96, 53)));
        assert!(t.insert_beside(10, Dir::Down, AREA));
        assert_eq!(t.place(10, AREA), Some(Rect::new(0, 28, 192, 26)));
        assert!(!t.clone().insert_beside(11, Dir::Left, Rect::new(0, 0, 20, 50)));
        let mut empty = Tree::default();
        assert!(empty.insert_beside(1, Dir::Up, AREA) && empty.place(1, AREA) == Some(AREA));
        assert_eq!(empty.place(2, AREA), None);
    }

    #[test]
    fn edges_go_where_they_are_dragged() {
        let mut t = filled(4);
        let rect = |t: &Tree, id| t.arrange(AREA).into_iter().find(|(i, _)| *i == id).unwrap().1;
        t.set_edge(1, Dir::Right, 60, AREA);
        assert_eq!(rect(&t, 1), Rect::new(0, 1, 60, 53));
        t.set_edge(2, Dir::Left, 70, AREA);
        assert_eq!(rect(&t, 1).w, 70);
        t.set_edge(4, Dir::Up, 30, AREA);
        assert_eq!(rect(&t, 2).h, 29);
        // past the limits, and edges that are the screen's own
        t.set_edge(1, Dir::Right, 5000, AREA);
        assert_eq!(rect(&t, 1).w, 192 - MIN_W);
        t.set_edge(1, Dir::Right, -5, AREA);
        assert_eq!(rect(&t, 1).w, MIN_W);
        let before = t.clone();
        t.set_edge(1, Dir::Left, 50, AREA);
        t.set_edge(99, Dir::Left, 50, AREA);
        assert_eq!(t, before);
        check(&t, AREA, 4);
    }

    #[test]
    fn swap_flip_and_focus() {
        let mut t = filled(3);
        let tiles = t.arrange(AREA);
        let go = |id: u64, dir| neighbour(*tiles.iter().find(|(i, _)| *i == id).unwrap(), &tiles, dir);
        assert_eq!(go(1, Dir::Right), Some(2));
        assert_eq!(go(2, Dir::Down), Some(3));
        assert_eq!(go(3, Dir::Left), Some(1));
        assert_eq!(go(3, Dir::Up), Some(2));
        assert_eq!(go(1, Dir::Left), None);
        assert_eq!(go(3, Dir::Down), None);
        let at = |t: &Tree, id| t.arrange(AREA).into_iter().find(|(i, _)| *i == id).unwrap().1;
        t.swap(1, 3);
        assert_eq!((at(&t, 3), at(&t, 1)), (tiles[0].1, tiles[2].1));
        t.swap(1, 77);
        assert!(t.has(1) && !t.has(77));
        t.flip(1);
        assert_eq!(at(&t, 1).h, 53);
        check(&t, AREA, 3);
    }

    #[test]
    fn clamping_keeps_windows_reachable() {
        assert_eq!(Rect::new(-20, 90, 30, 10).clamp_to(AREA), Rect::new(0, 44, 30, 10));
        assert_eq!(Rect::new(5, 5, 500, 500).clamp_to(AREA), AREA);
        assert_eq!(Rect::centred_in(92, 13, AREA), Rect::new(50, 21, 92, 13));
    }
}
