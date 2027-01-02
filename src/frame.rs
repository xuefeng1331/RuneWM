//! The frames around windows: the room they take, what they look like, and which part the mouse is on.

use std::{borrow::Cow, time::Duration};

use crate::{
    canvas::{Canvas, Picture, Px, px},
    config::{Buttons, ButtonsWhen, Frame, Look, PanelFrame, Side, Title, TitleBold},
    shapes::{Blend, Paint},
    text::{CH, CW, Fonts, Rgb, fit, text_cols},
    theme::{ink, mix},
};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Part {
    Title,
    Minimize,
    Maximize,
    Close,
    /// the title of another window that shares this place, by its number
    Tab(usize),
    /// left, right, bottom
    Edge { left: bool, right: bool, bottom: bool },
}

/// How far an app is from the edge of its window's area, in pixels. The gap to the next window is part of it.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Geo {
    pub side: i32,
    pub top: i32,
    pub bottom: i32,
}

/// from a corner to the title or the buttons
const INDENT: i32 = 14;
/// edges can be grabbed this far in, however thin they are
const GRIP: i32 = 5;
const CORNER: i32 = 30;

pub fn radius(look: &Look) -> i32 {
    if look.frame == Frame::Round { look.radius } else { 0 }
}

/// Half of what is between two windows. Retro is a grid of letters without any holes.
fn gap(look: &Look) -> i32 {
    match look.frame {
        Frame::Retro => 0,
        // letters are big, and the app needs some room, too
        Frame::Own => (look.gaps / 2).min(12),
        _ => look.gaps / 2,
    }
}

/// Far enough from a corner that it doesn't get in the way.
fn indent(look: &Look) -> i32 {
    INDENT.max(radius(look) * 6 / 10)
}

pub fn width(look: &Look) -> i32 {
    // two lines and the space between them
    if look.frame == Frame::Double { 6 } else { look.border }
}

pub fn has_row(look: &Look) -> bool {
    look.title != Title::Off || look.buttons() != Buttons::Off
}

/// Where the title and the buttons begin; they are taller than the line they sit on, and may use some of the gap.
fn lift(look: &Look) -> i32 {
    (look.gaps / 2 - 4).max(0)
}

impl Geo {
    pub fn of(look: &Look) -> Self {
        let gap = gap(look);
        if look.frame.written() {
            return Self { side: gap + CW, top: gap + CH, bottom: gap + CH };
        }
        let edge = gap + width(look);
        Self { side: edge, top: if has_row(look) { lift(look) + CH } else { edge }, bottom: edge }
    }

    pub fn content(&self, area: Px) -> Px {
        px(
            area.loc.x + self.side, area.loc.y + self.top,
            (area.size.w - 2 * self.side).max(1), (area.size.h - self.top - self.bottom).max(1),
        )
    }

    pub fn around(&self, content: Px) -> Px {
        px(
            content.loc.x - self.side, content.loc.y - self.top,
            content.size.w + 2 * self.side, content.size.h + self.top + self.bottom,
        )
    }
}

/// What can be seen of a window with its frame, inside an area of this size.
pub fn whole(look: &Look, w: i32, h: i32) -> Px {
    let (gap, top) = (gap(look), if has_row(look) && !look.frame.written() { lift(look) } else { gap(look) });
    px(gap, top, w - 2 * gap, h - top - gap)
}

/// The line itself, inside an area of this size.
pub fn line(look: &Look, w: i32, h: i32) -> Px {
    let gap = gap(look);
    let top = if has_row(look) && !look.frame.written() { lift(look) + (CH - width(look)) / 2 } else { gap };
    px(gap, top, w - 2 * gap, h - top - gap)
}

/// Minimize, maximize and close, where they are words.
fn labels(look: &Look) -> Vec<&str> {
    match look.buttons() {
        Buttons::Text => look.button_text.split_whitespace().collect(),
        _ if look.frame.written() => vec!["[_]", "[+]", "[x]"],
        _ => Vec::new(),
    }
}

fn label_of(look: &Look, part: Part) -> &str {
    labels(look)[match part { Part::Minimize => 0, Part::Maximize => 1, _ => 2 }]
}

/// The letters of a frame, from the top left corner around.
fn letters(look: &Look, focused: bool) -> Vec<char> {
    match (look.frame, focused) {
        (Frame::Own, _) => look.frame_text.chars().collect(),
        (_, true) => "╔═╗║╝═╚║".chars().collect(),
        (_, false) => "┌─┐│┘─└│".chars().collect(),
    }
}

/// The buttons from the edge inwards, inside an area this wide.
fn buttons(look: &Look, w: i32) -> Vec<(Part, Px)> {
    if look.buttons() == Buttons::Off {
        return Vec::new();
    }
    let texts = labels(look);
    let cols = texts.iter().map(|t| text_cols(t)).max().unwrap_or(1);
    let (from, wide, y) = if look.frame.written() { (gap(look) + CW, cols * CW, gap(look)) } else { (gap(look) + indent(look), look.buttons_width.max(cols * CW + 8), lift(look)) };
    let mut order: Vec<Part> = look.buttons_shown.split_whitespace().map(|w| match w { "minimize" => Part::Minimize, "maximize" => Part::Maximize, _ => Part::Close }).collect();
    if order.is_empty() {
        order = match look.buttons_side {
            Side::Right => vec![Part::Minimize, Part::Maximize, Part::Close],
            Side::Left => vec![Part::Close, Part::Minimize, Part::Maximize],
        };
    }
    if look.buttons_side == Side::Right {
        order.reverse();
    }
    order.into_iter().enumerate().map(|(i, part)| {
        let x = from + i as i32 * wide;
        (part, px(if look.buttons_side == Side::Right { w - x - wide } else { x }, y, wide, CH))
    }).collect()
}

/// Whether the buttons are painted now.
fn seen(look: &Look, info: &Info) -> bool {
    match look.buttons_when {
        ButtonsWhen::Always => true,
        ButtonsWhen::Active => info.focused,
        ButtonsWhen::Pointer => info.hot.is_some_and(|part| !matches!(part, Part::Edge { .. })),
    }
}

/// The user's own colour for a button.
fn button_colour(look: &Look, part: Part) -> Option<Rgb> {
    let all = &look.buttons_colors;
    (!all.is_empty()).then(|| all.nth(match part { Part::Minimize => 0, Part::Maximize => 1, _ => 2 }))
}

/// What is behind a title, and its letters, as far as the user wants other ones.
fn title_colours(look: &Look, lit: f32) -> (Option<Rgb>, Option<Rgb>) {
    let (on, off) = (&look.title_colors, &look.title_colors_inactive);
    let one = |n: usize| {
        let usual = |on: bool| if n == 0 { if on { look.theme.accent } else { look.theme.surface } } else if on { ink(look.theme.accent) } else { look.theme.dim };
        let of = |all: &Blend, on: bool| if all.colours.len() > n { all.nth(n) } else { usual(on) };
        (on.colours.len() > n || off.colours.len() > n).then(|| mix(of(off, false), of(on, true), lit))
    };
    (one(0), one(1))
}

fn bold(look: &Look, focused: bool) -> bool {
    match look.title_bold { TitleBold::Active => focused, TitleBold::Always => true, TitleBold::Never => false }
}

/// As many letters as a title may have.
fn most(look: &Look) -> i32 {
    if look.title_most == 0 { i32::MAX } else { look.title_most }
}

/// From where to where the title can be, inside an area this wide.
fn title_room(look: &Look, w: i32) -> (i32, i32) {
    let line = line(look, w, 0);
    let all = buttons(look, w);
    let (first, last) = (all.iter().map(|(_, r)| r.loc.x).min(), all.iter().map(|(_, r)| r.loc.x + r.size.w).max());
    let (edge, space) = if look.frame.written() { (2 * CW, CW) } else { (indent(look), 10) };
    let (mut from, mut to) = (line.loc.x + edge, line.loc.x + line.size.w - edge);
    if let (Some(first), Some(last)) = (first, last) {
        match look.buttons_side {
            Side::Right => to = first - space,
            Side::Left => from = last + space,
        }
    }
    (from, to)
}

/// Where the titles of windows go that share one place. All are as wide, so none moves when another gets a new name.
fn tabs(look: &Look, w: i32, count: usize) -> Vec<Px> {
    let (from, to) = title_room(look, w);
    if count < 2 || !has_row(look) || to - from < count as i32 * CW {
        return Vec::new();
    }
    let most = if look.tab_width == 0 { i32::MAX } else { look.tab_width };
    let wide = ((to - from) / CW / count as i32).min(most) * CW;
    let y = if look.frame.written() { gap(look) } else { lift(look) };
    (0..count as i32).map(|i| px(from + i * wide, y, wide, CH)).collect()
}

/// Which part of the frame is at (x, y) in an area of this size; none is the app.
pub fn part_at(look: &Look, (w, h): (i32, i32), (x, y): (i32, i32), tabs: usize) -> Option<Part> {
    let geo = Geo::of(look);
    let inside = |r: Px| r.contains((x, y));
    if !inside(px(0, 0, w, h)) {
        return None;
    }
    if let Some((part, _)) = buttons(look, w).into_iter().find(|(_, r)| inside(*r)) {
        return Some(part);
    }
    if let Some(i) = self::tabs(look, w, tabs).into_iter().position(inside) {
        return Some(Part::Tab(i));
    }
    if y < geo.top.max(GRIP) {
        return Some(Part::Title);
    }
    let (side, bottom) = (geo.side.max(GRIP), geo.bottom.max(GRIP));
    if (side..w - side).contains(&x) && y < h - bottom {
        return None;
    }
    let low = y >= h - bottom;
    // the corners reach a bit further, so they can be hit
    let near = |far: i32| far < if low { CORNER.max(radius(look) + 8) } else { side };
    let corner = !low && y >= h - bottom - CORNER / 2;
    Some(Part::Edge { left: near(x), right: near(w - 1 - x), bottom: low || corner })
}

pub struct Info<'a> {
    /// the area, in pixels
    pub size: (i32, i32),
    pub title: &'a str,
    /// the windows that share its place, and which one it is; empty if it is alone there
    pub tabs: (&'a [(u64, String)], usize),
    pub focused: bool,
    pub maximized: bool,
    /// it wants the user, or doesn't answer; the title says so, too
    pub wants: bool,
    /// how far the light has come since the focus changed
    pub lit: f32,
    pub hot: Option<Part>,
}

/// Paints what is written on a frame, and tells where in the area each piece goes: the title and the buttons, and all the
/// letters if it is made of them. Lines are drawn by the graphics card, see `paint`.
pub fn draw(pieces: &mut [Picture; 4], info: &Info, look: &Look, fonts: &mut Fonts) -> [(i32, i32); 4] {
    let (w, h) = info.size;
    let geo = Geo::of(look);
    let line = line(look, w, h);
    let lit = (info.lit * 250.0) as u8;
    let all = (w, info.focused, lit, look.stamp);
    if !look.frame.written() {
        pieces[1..].iter_mut().for_each(|p| *p = Picture::default());
        if has_row(look) {
            pieces[0].show((&all, info.title, info.tabs, info.maximized, info.hot), || {
                let mut c = Canvas::new(w, geo.top);
                chips(&mut c, info, look, fonts);
                c
            });
        } else {
            pieces[0] = Picture::default();
        }
        return Default::default();
    }
    let hue = |x: i32, y: i32| colour(look, info.focused, info.lit, line, x + line.loc.x, y + line.loc.y);
    let (gap, w, h) = (line.loc.x, line.size.w, line.size.h);
    let tall = (h - 2 * CH).max(1);
    pieces[0].show((&all, h, info.title, info.tabs, info.maximized, info.hot), || {
        let mut c = Canvas::new(w, CH);
        written_top(&mut c, info, look, &hue, fonts);
        c
    });
    let l = letters(look, info.focused);
    pieces[1].show((all, h), || {
        let mut canvas = Canvas::new(w, CH);
        row(&mut canvas, fonts, [l[6], l[5], l[4]], &|x, y| ink_of(look, info.focused, &hue, x, h - CH + y), look.theme.background);
        canvas
    });
    for (piece, (letter, x)) in pieces[2..].iter_mut().zip([(l[7], 0), (l[3], w - CW)]) {
        piece.show((&all, tall, h, x), || {
            let mut canvas = Canvas::new(CW, tall);
            canvas.rect(px(0, 0, CW, tall), look.theme.background);
            for y in (0..tall).step_by(CH as usize) {
                canvas.text(fonts, 0, y, &letter.to_string(), ink_of(look, info.focused, &hue, x, CH + y), false);
            }
            canvas
        });
    }
    [(gap, gap), (gap, gap + h - CH), (gap, gap + CH), (gap + w - CW, gap + CH)]
}

/// The colours of the line with the focus, and without it.
pub fn blends(look: &Look) -> [Blend; 2] {
    let t = &look.theme;
    let or = |own: &Blend, usual: &[Rgb]| if own.colours.is_empty() { Blend::of(usual, 45.0) } else { own.clone() };
    [or(&look.frame_colors, &[t.accent, t.accent2]), or(&look.frame_colors_inactive, &[t.line])]
}

/// How the line around a window is drawn. `lit` is how far the light has come since the focus came or went.
pub fn paint(look: &Look, focused: bool, lit: f32, now: Duration) -> Paint {
    let [mut own, rest] = blends(look);
    if focused && look.frame_spin > 0.0 && look.endless() {
        own.angle += (now.as_secs_f64() / look.frame_spin as f64).fract() as f32 * 360.0;
    }
    let first = rest.at(0.0);
    let blend = if focused { own } else if lit >= 1.0 { rest } else { own.towards(&rest, lit) };
    Paint {
        radius: radius(look) as f32, width: width(look) as f32, split: look.frame == Frame::Double, blend,
        lit: (focused && lit < 1.0).then_some((lit, first, indent(look) as f32)), ..Paint::default()
    }
}

/// The colour of a letter of a frame. The user's own ones get the light that runs around, too.
fn ink_of(look: &Look, focused: bool, hue: &dyn Fn(i32, i32) -> Rgb, x: i32, y: i32) -> Rgb {
    let own = if focused { &look.frame_colors } else { &look.frame_colors_inactive };
    match look.frame {
        _ if look.frame == Frame::Own || !own.colours.is_empty() => hue(x + CW / 2, y + CH / 2),
        _ if focused => look.theme.accent,
        _ => look.theme.dim,
    }
}

/// The colour of the line at a place in the area. With the focus, light runs both ways around from the title.
fn colour(look: &Look, focused: bool, lit: f32, line: Px, x: i32, y: i32) -> Rgb {
    let [own, rest] = blends(look);
    let (x, y) = ((x - line.loc.x) as f32, (y - line.loc.y) as f32);
    let (w, h) = (line.size.w as f32, line.size.h as f32);
    let at = |blend: &Blend| {
        let (sin, cos) = blend.angle.to_radians().sin_cos();
        blend.at(((x - w / 2.0) * cos + (y - h / 2.0) * sin) / (w * cos.abs() + h * sin.abs()).max(1.0) + 0.5)
    };
    let (own, rest) = (at(&own), at(&rest));
    if !focused {
        return mix(own, rest, lit);
    }
    if lit >= 1.0 {
        return own;
    }
    let start = INDENT as f32;
    let nearest = y.min(h - y).min(x).min(w - x);
    let way = if nearest == y { (x - start).abs() }
        else if nearest == x { start + y }
        else if nearest == w - x { (w - start + y).min(start + 2.0 * h + w - y) }
        else { (start + h + x).min(w - start + h + w - x) };
    let (way, front) = (way / (w + h), lit * 1.15);
    if way > front {
        return rest;
    }
    mix(own, 0xffffff, (1.0 - (front - way) / 0.14).max(0.0) * 0.85)
}

/// The look with the frame that menus, notifications and widgets have.
fn panels(look: &Look) -> Cow<'_, Look> {
    if look.panel_frame == PanelFrame::Same && look.panel_colors.is_empty() {
        return Cow::Borrowed(look);
    }
    let mut own = look.clone();
    if !look.panel_colors.is_empty() {
        own.frame_colors = look.panel_colors.clone();
    }
    let frame = match look.panel_frame {
        PanelFrame::Same => return Cow::Owned(own),
        PanelFrame::Round => Frame::Round,
        PanelFrame::Square => Frame::Square,
        PanelFrame::Double => Frame::Double,
        PanelFrame::Retro => Frame::Retro,
        PanelFrame::Own => Frame::Own,
    };
    (own.frame, own.border, own.radius) = (frame, look.panel_border, look.panel_radius);
    Cow::Owned(own)
}

/// How much the frame of one of our own panels takes on each side, and above and below.
pub fn rim(look: &Look) -> (i32, i32) {
    rim_as(&panels(look))
}

/// The same for the frame of a window.
pub fn rim_as(look: &Look) -> (i32, i32) {
    if look.frame.written() { (CW, CH) } else { (0, 0) }
}

/// Something to paint one of our own panels on.
pub fn sheet(look: &Look, w: i32, h: i32) -> Canvas {
    sheet_of(look, w, h, crate::canvas::zoom())
}

pub fn sheet_of(look: &Look, w: i32, h: i32, zoom: f32) -> Canvas {
    sheet_as(&panels(look), w, h, zoom)
}

pub fn sheet_as(look: &Look, w: i32, h: i32, zoom: f32) -> Canvas {
    let mut c = Canvas::zoomed(w, h, zoom);
    c.round(px(0, 0, w, h), radius(look), look.theme.surface);
    c
}

/// Gives a panel its frame, in another colour if there is one.
pub fn framed(inside: Canvas, title: &str, other: Option<Rgb>, look: &Look, fonts: &mut Fonts) -> Canvas {
    framed_as(inside, title, other, &panels(look), fonts)
}

/// Gives a panel the same frame as the window with the focus.
pub fn framed_as(mut inside: Canvas, title: &str, other: Option<Rgb>, look: &Look, fonts: &mut Fonts) -> Canvas {
    let t = &look.theme;
    if !look.frame.written() {
        let whole = px(0, 0, inside.w, inside.h);
        let hue = |x: i32, y: i32| other.unwrap_or_else(|| colour(look, true, 1.0, whole, x, y));
        match look.frame {
            Frame::Double => for far in [0, 4] {
                inside.ring(px(far, far, whole.size.w - 2 * far, whole.size.h - 2 * far), radius(look), 2, hue);
            },
            _ => inside.ring(whole, radius(look), look.border.max(1), hue),
        }
        return inside;
    }
    let (w, h) = (inside.w + 2 * CW, inside.h + 2 * CH);
    let whole = px(0, 0, w, h);
    let hue = |x: i32, y: i32| colour(look, true, 1.0, whole, x, y);
    let ink = |x: i32, y: i32| other.unwrap_or_else(|| ink_of(look, true, &hue, x, y));
    let l = letters(look, true);
    let mut c = Canvas::zoomed(w, h, inside.zoom);
    c.rect(whole, t.surface);
    for (y, line) in [(0, [l[0], l[1], l[2]]), (h - CH, [l[6], l[5], l[4]])] {
        for x in (0..w).step_by(CW as usize) {
            let letter = if x == 0 { line[0] } else if x + CW >= w { line[2] } else { line[1] };
            c.text(fonts, x, y, &letter.to_string(), ink(x, y), false);
        }
    }
    for y in (CH..h - CH).step_by(CH as usize) {
        c.text(fonts, 0, y, &l[7].to_string(), ink(0, y), false);
        c.text(fonts, w - CW, y, &l[3].to_string(), ink(w - CW, y), false);
    }
    let title = fit(title, w / CW - 8);
    if !title.is_empty() {
        c.rect(px(2 * CW, 0, (text_cols(&title) + 4) * CW, CH), t.surface);
        let x = c.text(fonts, 2 * CW, 0, "[ ", ink(2 * CW, 0), false);
        let x = c.text(fonts, x, 0, &title, t.text, true);
        c.text(fonts, x, 0, " ]", ink(x, 0), false);
    }
    c.paste(&inside, CW, CH);
    c
}

/// The title and the buttons that sit on the line on top.
fn chips(c: &mut Canvas, info: &Info, look: &Look, fonts: &mut Fonts) {
    let t = &look.theme;
    let w = c.w;
    let y = lift(look);
    let lit = if info.focused { info.lit } else { 1.0 - info.lit };
    let all = buttons(look, w);
    let (first, last) = (all.iter().map(|(_, r)| r.loc.x).min(), all.iter().map(|(_, r)| r.loc.x + r.size.w).max());
    let (from, to) = title_room(look, w);
    let seen = seen(look, info);
    if let (Some(first), Some(last), true) = (first, last, seen) {
        c.round(px(first, y, last - first, CH), 6, t.surface);
    }
    for (part, r) in all.into_iter().filter(|_| seen) {
        let hot = info.hot == Some(part);
        let back = button_colour(look, part).unwrap_or(if part == Part::Close { t.alert } else { t.accent });
        let (cx, cy) = (r.loc.x + r.size.w / 2, r.loc.y + r.size.h / 2);
        let mut c_mark = mix(t.dim, button_colour(look, part).unwrap_or(t.text), lit);
        if look.buttons() == Buttons::Dots {
            let own = button_colour(look, part).unwrap_or(match part { Part::Close => 0xff5f57, Part::Minimize => 0xfebc2e, _ => 0x28c840 });
            c.round(px(cx - 6, cy - 6, 12, 12), 6, if hot { own } else { mix(t.line, own, lit) });
            if !hot {
                continue;
            }
            c_mark = mix(own, 0x000000, 0.85);
        } else if hot {
            c.round(r, 6, back);
            c_mark = ink(back);
        }
        if look.buttons() == Buttons::Text {
            let text = label_of(look, part);
            c.text(fonts, cx - text_cols(text) * CW / 2, r.loc.y, text, c_mark, hot);
            continue;
        }
        let small = if look.buttons() == Buttons::Dots { 2.5 } else { 4.0 };
        let (x, y) = (cx as f32, cy as f32);
        match part {
            Part::Close => {
                c.stroke((x - small, y - small), (x + small, y + small), 1.6, c_mark);
                c.stroke((x - small, y + small), (x + small, y - small), 1.6, c_mark);
            }
            Part::Maximize if look.buttons() == Buttons::Dots => {
                c.stroke((x - small, y), (x + small, y), 1.6, c_mark);
                c.stroke((x, y - small), (x, y + small), 1.6, c_mark);
            }
            // the square behind peeks out when it goes back to its place
            Part::Maximize if info.maximized => {
                c.ring(px(cx - 5, cy - 2, 8, 8), 1, 1, |_, _| c_mark);
                c.stroke((x - 2.0, y - 4.5), (x + 4.5, y - 4.5), 1.0, c_mark);
                c.stroke((x + 4.5, y - 4.5), (x + 4.5, y + 2.0), 1.0, c_mark);
            }
            Part::Maximize => c.ring(px(cx - 5, cy - 5, 10, 10), 2, 1, |_, _| c_mark),
            _ => c.stroke((x - small, y), (x + small, y), 1.6, c_mark),
        }
    }

    let slots = tabs(look, w, info.tabs.0.len());
    for (i, (r, (_, title))) in slots.iter().zip(info.tabs.0).enumerate() {
        let (own, hot) = (i == info.tabs.1, info.hot == Some(Part::Tab(i)));
        let back = if own { mix(t.raised, t.accent, lit) } else if hot { t.raised } else { t.surface };
        let front = if own { mix(t.text, ink(t.accent), lit) } else if hot { t.text } else { t.dim };
        c.round(px(r.loc.x, y, r.size.w - 4, CH), 6, back);
        let title = fit(title, (r.size.w - 4) / CW - 1);
        c.text(fonts, r.loc.x + (r.size.w - 4 - text_cols(&title) * CW) / 2, y, &title, front, own && info.focused);
    }
    let cols = (to - from) / CW - 2;
    if look.title == Title::Off || cols < 2 || !slots.is_empty() {
        return;
    }
    let title = fit(info.title, cols.min(most(look)));
    let wide = (text_cols(&title) + 2) * CW;
    let x = match look.title {
        Title::Center => ((w - wide) / 2).clamp(from, to - wide),
        _ => from,
    };
    let (back, front) = if info.wants { (Some(t.alert), Some(ink(t.alert))) } else { title_colours(look, lit) };
    c.round(px(x, y, wide, CH), 6, back.unwrap_or(mix(t.surface, t.accent, lit)));
    c.text(fonts, x + CW, y, &title, front.unwrap_or(mix(t.dim, ink(t.accent), lit)), bold(look, info.focused));
}

/// `╔═╗` pulled out as wide as the canvas. The last one stands at the very end, wherever that is.
fn row(c: &mut Canvas, fonts: &mut Fonts, [first, middle, last]: [char; 3], front: &dyn Fn(i32, i32) -> Rgb, back: Rgb) {
    let w = c.w;
    c.rect(px(0, 0, w, CH), back);
    for x in (0..w).step_by(CW as usize) {
        c.text(fonts, x, 0, &(if x == 0 { first } else { middle }).to_string(), front(x, 0), false);
    }
    c.rect(px(w - CW, 0, CW, CH), back);
    c.text(fonts, w - CW, 0, &last.to_string(), front(w - CW, 0), false);
}

fn written_top(c: &mut Canvas, info: &Info, look: &Look, hue: &dyn Fn(i32, i32) -> Rgb, fonts: &mut Fonts) {
    let t = &look.theme;
    let w = c.w;
    let line = if info.focused { t.accent } else { t.dim };
    let l = letters(look, info.focused);
    row(c, fonts, [l[0], l[1], l[2]], &|x, y| ink_of(look, info.focused, hue, x, y), t.background);
    let mut word = |c: &mut Canvas, x: i32, text: &str, front: Rgb, back: Rgb, bold: bool| {
        c.rect(px(x, 0, text_cols(text) * CW, CH), back);
        c.text(fonts, x, 0, text, front, bold)
    };
    let gap = gap(look);
    let all: Vec<_> = buttons(look, w + 2 * gap).into_iter().map(|(part, r)| (part, px(r.loc.x - gap, 0, r.size.w, CH))).collect();
    for (part, r) in all.iter().filter(|_| seen(look, info)) {
        let own = button_colour(look, *part);
        let (front, back) = match info.hot == Some(*part) {
            true => { let back = own.unwrap_or(if *part == Part::Close { t.alert } else { t.accent }); (ink(back), back) }
            false => (own.unwrap_or(line), t.background),
        };
        let text = label_of(look, *part);
        c.rect(px(r.loc.x, 0, r.size.w, CH), back);
        word(c, r.loc.x + (r.size.w - text_cols(text) * CW) / CW / 2 * CW, text, front, back, false);
    }
    let taken = all.iter().map(|(_, r)| r.size.w / CW).sum::<i32>();
    let slots = tabs(look, w + 2 * gap, info.tabs.0.len());
    for (i, (r, (_, title))) in slots.iter().zip(info.tabs.0).enumerate() {
        let (own, hot) = (i == info.tabs.1, info.hot == Some(Part::Tab(i)));
        let (x, cols) = (r.loc.x - gap, r.size.w / CW);
        let title = fit(title, cols - if own { 5 } else { 3 });
        let text = if own { format!("[ {title} ]") } else { format!(" {title} ") };
        let front = if own && info.focused || hot { t.text } else { t.dim };
        word(c, x + (cols - text_cols(&text)) / 2 * CW, &text, front, if hot { t.raised } else { t.background }, own && info.focused);
    }
    let (mut x, room) = (2 * CW + if look.buttons_side == Side::Left { taken * CW } else { 0 }, w / CW - 7 - taken);
    if look.title == Title::Off || room <= 2 || !slots.is_empty() {
        return;
    }
    let title = fit(info.title, room.min(most(look)));
    if look.title == Title::Center {
        x = x.max((w / CW - text_cols(&title) - 4) / 2 * CW);
    }
    let (back, front) = if info.wants { (None, Some(t.alert)) } else { title_colours(look, if info.focused { info.lit } else { 1.0 - info.lit }) };
    let x = word(c, x, "[ ", line, t.background, false);
    let x = word(c, x, &title, front.unwrap_or(if info.focused { t.text } else { line }), back.unwrap_or(t.background), bold(look, info.focused));
    word(c, x, " ]", line, t.background, false);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn look(change: impl FnOnce(&mut Look)) -> Look {
        let mut look = Look { free: true, ..Look::default() };
        change(&mut look);
        look
    }

    #[test]
    fn parts_of_a_frame() {
        let l = Look::default();
        let size = (960, 520);
        let at = |x, y| part_at(&l, size, (x, y), 0);
        for (part, r) in buttons(&l, size.0) {
            assert_eq!(at(r.loc.x, r.loc.y), Some(part));
            assert_eq!(at(r.loc.x + r.size.w - 1, r.loc.y + CH - 1), Some(part));
        }
        assert_eq!(at(300, 5), Some(Part::Title));
        assert_eq!(at(500, 300), None);
        assert_eq!(at(6, 20), None);
        assert_eq!(at(-1, 20), None);
        assert_eq!(at(960, 20), None);
        assert_eq!(at(2, 300), Some(Part::Edge { left: true, right: false, bottom: false }));
        assert_eq!(at(957, 519), Some(Part::Edge { left: false, right: true, bottom: true }));
        assert_eq!(at(957, 505), Some(Part::Edge { left: false, right: true, bottom: true }));
        assert_eq!(at(500, 517), Some(Part::Edge { left: false, right: false, bottom: true }));
        // the thinnest edge there is can still be grabbed
        let thin = look(|l| (l.gaps, l.border) = (0, 1));
        assert_eq!(part_at(&thin, size, (3, 300), 0), Some(Part::Edge { left: true, right: false, bottom: false }));
    }

    #[test]
    fn retro_is_where_it_was() {
        let l = look(|l| l.frame = Frame::Retro);
        let at = |x, y| part_at(&l, (400, 200), (x, y), 0);
        // ...[_][+][x]╗
        for (x, part) in [(300, Part::Minimize), (329, Part::Minimize), (330, Part::Maximize), (389, Part::Close)] {
            assert_eq!(at(x, 10), Some(part), "{x}");
        }
        assert_eq!((at(299, 10), at(395, 10), at(10, 20)), (Some(Part::Title), Some(Part::Title), None));
        // words of your own are as wide as the widest one
        let l = look(|l| (l.gaps, l.frame, l.buttons, l.button_text) = (0, Frame::Own, Buttons::Text, "ᛚ ᛟᛟ x".into()));
        let at = |x| part_at(&l, (400, 200), (x, 10), 0);
        assert_eq!((at(330), at(350), at(389), at(329)), (Some(Part::Minimize), Some(Part::Maximize), Some(Part::Close), Some(Part::Title)));
    }

    #[test]
    fn buttons_of_your_own() {
        let order = |side, shown: &str| {
            let l = look(|l| (l.buttons_side, l.buttons_shown) = (side, shown.into()));
            let mut all = buttons(&l, 600);
            all.sort_by_key(|(_, r)| r.loc.x);
            all.into_iter().map(|(part, _)| part).collect::<Vec<_>>()
        };
        use Part::{Close, Maximize, Minimize};
        // tiles have none, whatever the settings say
        assert!(buttons(&look(|l| (l.free, l.buttons) = (false, Buttons::Dots)), 600).is_empty());
        assert_eq!((order(Side::Right, ""), order(Side::Left, "")), (vec![Minimize, Maximize, Close], vec![Close, Minimize, Maximize]));
        for side in [Side::Right, Side::Left] {
            assert_eq!((order(side, "close maximize"), order(side, "close")), (vec![Close, Maximize], vec![Close]));
        }
        // one that isn't there leaves its room to the title
        assert!(title_room(&look(|l| l.buttons_shown = "close".into()), 600).1 > title_room(&look(|_| ()), 600).1);
    }

    /// Any mix of settings and sizes has to give a frame that leaves room for the app.
    #[test]
    fn every_look_can_be_drawn() {
        let some: Vec<_> = (0..8).map(|i| (i, format!("窗口 number {i}"))).collect();
        let mut fonts = Fonts::load("").unwrap();
        for i in 0..5 * 3 * 4 * 2 * 3 {
            let l = look(|l| {
                l.frame = [Frame::Round, Frame::Square, Frame::Double, Frame::Retro, Frame::Own][i % 5];
                l.title = [Title::Left, Title::Center, Title::Off][i / 5 % 3];
                l.buttons = [Buttons::Icons, Buttons::Dots, Buttons::Text, Buttons::Off][i / 15 % 4];
                l.buttons_side = [Side::Right, Side::Left][i / 60 % 2];
                (l.gaps, l.border) = [(0, 1), (8, 2), (40, 4)][i / 120];
                l.buttons_shown = ["", "close", "maximize minimize"][i % 7 % 3].into();
                l.buttons_when = [ButtonsWhen::Always, ButtonsWhen::Active, ButtonsWhen::Pointer][i % 11 % 3];
                l.title_colors = Blend::parse(["", "#ff0000", "#ff0000 #00ff00"][i % 13 % 3]).unwrap();
                (l.title_most, l.buttons_width) = [(0, 26), (1, 80)][i % 2];
                l.panel_frame = [PanelFrame::Same, PanelFrame::Double, PanelFrame::Retro, PanelFrame::Own][i % 4];
            });
            for size in [(120, 80), (953, 517)] {
                let mut pieces = Default::default();
                for (focused, lit) in [(true, 0.0), (true, 0.4), (false, 1.0)] {
                    let info = Info { size, title: "雪風 — a rather long title of a window", tabs: (&some[..i % 3 * 4], i % 3), focused, maximized: i % 2 == 0, wants: i % 4 == 0, lit, hot: Some(Part::Close) };
                    draw(&mut pieces, &info, &l, &mut fonts);
                }
                let framed = framed(sheet(&l, 200, 100), "a title", None, &l, &mut fonts);
                assert_eq!((framed.w, framed.h), (200 + 2 * rim(&l).0, 100 + 2 * rim(&l).1));
                let geo = Geo::of(&l);
                let area = px(7, 9, size.0, size.1);
                let content = geo.content(area);
                assert!(content.size.w >= 60 && content.size.h >= 15, "{l:?}: {content:?}");
                assert_eq!(geo.around(content), area);
            }
        }
    }
}
