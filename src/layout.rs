//! Tiling, in whole cells. A workspace is a tree of splits; the leaves are window ids.

use crate::{config::named, text::{CH, CW}};

named!(/// How the tiles of a workspace share the screen.
    Tiling { Halves = "halves", Main = "main", Columns = "columns", Rows = "rows", Grid = "grid", Tabs = "tabs" });
named!(/// Where the big window is.
    MainSide { Left = "left", Right = "right", Top = "top", Bottom = "bottom", Middle = "middle" });
named!(/// Which place a new tile takes in a row of them.
    NewPlace { After = "after", First = "first", Last = "last" });

impl Tiling {
    /// It in three letters, for the bar.
    pub fn sign(self) -> &'static str {
        match self {
            Self::Halves => "[\\]",
            Self::Main => "[]=",
            Self::Columns => "|||",
            Self::Rows => "===",
            Self::Grid => "[#]",
            Self::Tabs => "[_]",
        }
    }
}

/// Everything about how tiles share the screen.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Plan {
    pub kind: Tiling,
    pub side: MainSide,
    /// percent of the screen for the big window
    pub main: i32,
    /// how many big ones there are
    pub count: i32,
}

impl Default for Plan {
    fn default() -> Self {
        Self { kind: Tiling::Halves, side: MainSide::Left, main: 55, count: 1 }
    }
}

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
    /// in the order they were put there, which is not always the one on the screen
    order: Vec<u64>,
    plan: Plan,
    /// the big window's share of the screen, once somebody dragged its edge
    main: Option<f32>,
    /// windows came or went, so it has to be built again. Until then the edges stay where the user put them.
    stale: bool,
}

fn split(across: bool, ratio: f32, a: Node, b: Node) -> Node {
    Node::Split { across, ratio, a: a.into(), b: b.into() }
}

/// Side by side or below each other, all of the same size. There has to be at least one.
fn line(across: bool, mut nodes: Vec<Node>) -> Node {
    let mut whole = nodes.pop().unwrap();
    for (behind, node) in nodes.into_iter().rev().enumerate() {
        whole = split(across, 1.0 / (behind + 2) as f32, node, whole);
    }
    whole
}

fn leaves(ids: &[u64]) -> Vec<Node> {
    ids.iter().map(|id| Node::Leaf(*id)).collect()
}

/// Rows of about as many columns; the last ones are wider if there are fewer of them.
fn grid(ids: &[u64], area: Rect) -> Node {
    let n = ids.len();
    let mut cols = (n as f32).sqrt().ceil() as usize;
    // a tall screen has more rows than columns
    if area.w * CW < area.h * CH {
        cols = n.div_ceil(cols);
    }
    line(false, ids.chunks(cols.max(1)).map(|row| line(true, leaves(row))).collect())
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
        if self.plan.kind == Tiling::Tabs {
            out.iter_mut().for_each(|(_, r)| *r = area);
        }
        out
    }

    /// The windows, in order.
    pub fn ids(&self) -> Vec<u64> {
        match self.plan.kind {
            Tiling::Halves => self.arrange(Rect::new(0, 0, 1, 1)).into_iter().map(|(id, _)| id).collect(),
            _ => self.order.clone(),
        }
    }

    /// Gives a new one another place in the row.
    pub fn put(&mut self, id: u64, place: NewPlace) {
        if place != NewPlace::After && self.has(id) {
            self.order.retain(|o| *o != id);
            self.order.insert(if place == NewPlace::First { 0 } else { self.order.len() }, id);
            self.stale = true;
        }
    }

    pub fn kind(&self) -> Tiling {
        self.plan.kind
    }

    /// Builds it after a plan. What the user did to the edges stays as long as the windows are the same.
    pub fn shape(&mut self, plan: Plan, area: Rect) {
        let same = self.plan == plan;
        if same && (plan.kind == Tiling::Halves || !self.stale) {
            return;
        }
        let ids = self.ids();
        if !same {
            self.main = None;
        }
        let main = self.main.unwrap_or(plan.main as f32 / 100.0);
        (self.plan, self.order, self.stale) = (plan, ids.clone(), false);
        if ids.len() < 2 {
            return;
        }
        let fits = |across: bool| if across { area.w >= ids.len() as i32 * MIN_W } else { area.h >= ids.len() as i32 * MIN_H };
        let big = plan.count.clamp(1, ids.len() as i32) as usize;
        self.root = Some(match plan.kind {
            Tiling::Halves => {
                let mut new = Self::default();
                for (i, id) in ids.iter().enumerate() {
                    if !new.insert(*id, i.checked_sub(1).map(|before| ids[before]), None, area) {
                        return;
                    }
                }
                self.root = new.root;
                return;
            }
            Tiling::Columns if fits(true) => line(true, leaves(&ids)),
            Tiling::Rows if fits(false) => line(false, leaves(&ids)),
            Tiling::Main if ids.len() > big => {
                let (first, rest) = ids.split_at(big);
                let across = matches!(plan.side, MainSide::Left | MainSide::Right | MainSide::Middle);
                let room = if across { area.h / MIN_H } else { area.w / MIN_W } as usize;
                // in a row, as long as they fit there
                let others = |ids: &[u64]| if ids.len() > room { grid(ids, area) } else { line(!across, leaves(ids)) };
                let one = others(first);
                match plan.side {
                    MainSide::Middle if rest.len() > 1 => {
                        // the first of the others is on the right, the next on the left
                        let (left, right): (Vec<_>, Vec<_>) = rest.iter().enumerate().partition(|(i, _)| i % 2 == 1);
                        let side = |all: Vec<(usize, &u64)>| others(&all.into_iter().map(|(_, id)| *id).collect::<Vec<_>>());
                        let beside = (1.0 - main) / 2.0;
                        split(true, beside, side(left), split(true, main / (1.0 - beside), one, side(right)))
                    }
                    MainSide::Left | MainSide::Top | MainSide::Middle => split(across, main, one, others(rest)),
                    MainSide::Right | MainSide::Bottom => split(across, 1.0 - main, others(rest), one),
                }
            }
            Tiling::Main => line(matches!(plan.side, MainSide::Top | MainSide::Bottom), leaves(&ids)),
            _ => grid(&ids, area),
        });
    }

    pub fn has(&self, id: u64) -> bool {
        self.root.as_ref().is_some_and(|r| r.has(id))
    }

    /// Splits `target` (else the biggest tile) for `id`, on `side` or along its longer edge.
    /// Returns false, changing nothing, when no tile is big enough to split.
    pub fn insert(&mut self, id: u64, target: Option<u64>, side: Option<Dir>, area: Rect) -> bool {
        let Some(root) = &mut self.root else {
            self.root = Some(Node::Leaf(id));
            (self.order, self.stale) = (vec![id], true);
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
            let before = matches!(side, Some(Dir::Left | Dir::Up)) as usize;
            *node = Node::Split { across, ratio: 0.5, a, b };
            let at = self.order.iter().position(|o| Some(*o) == target).or_else(|| self.order.iter().position(|o| *o == leaf)).unwrap_or(0);
            self.order.insert((at + 1 - before).min(self.order.len()), id);
            self.stale = true;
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
        self.order.insert(if matches!(side, Dir::Left | Dir::Up) { 0 } else { self.order.len() }, id);
        self.stale = true;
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
        if self.has(id) {
            self.root = self.root.take().and_then(|r| r.without(id));
            self.order.retain(|o| *o != id);
            self.stale = self.root.is_some();
        }
    }

    pub fn swap(&mut self, one: u64, other: u64) {
        if self.has(one) && self.has(other)
            && let Some(root) = &mut self.root
        {
            let swap = |id| if id == one { other } else if id == other { one } else { id };
            root.rename(&swap);
            self.order.iter_mut().for_each(|id| *id = swap(*id));
        }
    }

    /// Returns whether there is anything on that side to share the room with.
    pub fn set_edge(&mut self, id: u64, side: Dir, at: i32, area: Rect) -> bool {
        if self.plan.kind == Tiling::Tabs || !self.has(id) || !self.root.as_mut().is_some_and(|root| root.set_edge(id, side, at, area)) {
            return false;
        }
        // the big window keeps its size when others come and go
        if self.plan.kind == Tiling::Main && self.plan.side != MainSide::Middle && !self.stale && self.order.len() > self.plan.count as usize
            && let Some(Node::Split { ratio, .. }) = &self.root
        {
            self.main = Some(if matches!(self.plan.side, MainSide::Left | MainSide::Top) { *ratio } else { 1.0 - ratio });
        }
        true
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
    fn plans() {
        let at = |t: &Tree, id| t.place(id, AREA).unwrap();
        for kind in [Tiling::Halves, Tiling::Main, Tiling::Columns, Tiling::Rows, Tiling::Grid] {
            for side in [MainSide::Left, MainSide::Right, MainSide::Top, MainSide::Bottom, MainSide::Middle] {
                for count in 1..=3 {
                    for n in 1..=30 {
                        let mut t = filled(n);
                        t.shape(Plan { kind, side, count, ..Plan::default() }, AREA);
                        check(&t, AREA, n as usize);
                        let mut ids = t.ids();
                        ids.sort();
                        assert_eq!(ids, (1..=n).collect::<Vec<_>>());
                    }
                }
            }
        }
        // all columns are as wide, give or take one
        let mut t = filled(5);
        let columns = Plan { kind: Tiling::Columns, ..Plan::default() };
        t.shape(columns, AREA);
        assert!(t.arrange(AREA).iter().all(|(_, r)| r.h == 53 && (38..=39).contains(&r.w)), "{:?}", t.arrange(AREA));
        // an edge stays until windows come or go
        t.set_edge(1, Dir::Right, 20, AREA);
        t.shape(columns, AREA);
        assert_eq!(at(&t, 1).w, 20);
        t.swap(1, 5);
        t.shape(columns, AREA);
        assert_eq!((at(&t, 5).w, t.ids()), (20, vec![5, 2, 3, 4, 1]));
        t.remove(2);
        t.shape(columns, AREA);
        assert_eq!((at(&t, 5).w, t.ids()), (48, vec![5, 3, 4, 1]));
        // tabs all have the whole room
        t.shape(Plan { kind: Tiling::Tabs, ..columns }, AREA);
        assert!(t.arrange(AREA).iter().all(|(_, r)| *r == AREA) && t.ids() == [5, 3, 4, 1]);
        assert!(!t.set_edge(5, Dir::Right, 20, AREA));
    }

    #[test]
    fn the_big_window() {
        let at = |t: &Tree, id| t.place(id, AREA).unwrap();
        let plan = |side, count| Plan { kind: Tiling::Main, side, main: 60, count };
        let mut t = filled(4);
        t.shape(plan(MainSide::Left, 1), AREA);
        assert_eq!((at(&t, 1), at(&t, 2).x, at(&t, 4).w), (Rect::new(0, 1, 115, 53), 115, 77));
        // it keeps its place on any side, and the size somebody gave it
        t.shape(plan(MainSide::Right, 1), AREA);
        assert_eq!((at(&t, 1).x, at(&t, 2).x), (77, 0));
        t.set_edge(1, Dir::Left, 100, AREA);
        t.remove(3);
        t.shape(plan(MainSide::Right, 1), AREA);
        assert_eq!((at(&t, 1).x, t.ids()), (100, vec![1, 2, 4]));
        t.remove(4);
        t.remove(2);
        t.shape(plan(MainSide::Right, 1), AREA);
        assert_eq!(at(&t, 1), AREA);
        assert!(t.insert(9, Some(1), None, AREA));
        t.shape(plan(MainSide::Right, 1), AREA);
        assert_eq!((at(&t, 1).x, t.ids()), (100, vec![1, 9]));
        // a new one may take its place, or the end of the row
        assert!(t.insert(7, Some(1), None, AREA) && t.insert(8, Some(1), None, AREA));
        t.put(7, NewPlace::First);
        t.put(8, NewPlace::Last);
        t.shape(plan(MainSide::Middle, 1), AREA);
        assert_eq!(t.ids(), [7, 1, 9, 8]);
        let middle = at(&t, 7);
        assert!((middle.x - (AREA.w - middle.x - middle.w)).abs() <= 1 && (middle.w - 115).abs() <= 1, "{middle:?}");
        assert!(at(&t, 1).x > middle.x && at(&t, 9).x < middle.x && at(&t, 8).x > middle.x);
        // two big ones, above the others
        t.shape(plan(MainSide::Top, 2), AREA);
        assert!(at(&t, 7).h == 32 && at(&t, 1).h == 32 && at(&t, 9).y == 33, "{:?}", t.arrange(AREA));
    }

    #[test]
    fn clamping_keeps_windows_reachable() {
        assert_eq!(Rect::new(-20, 90, 30, 10).clamp_to(AREA), Rect::new(0, 44, 30, 10));
        assert_eq!(Rect::new(5, 5, 500, 500).clamp_to(AREA), AREA);
        assert_eq!(Rect::centred_in(92, 13, AREA), Rect::new(50, 21, 92, 13));
    }
}
