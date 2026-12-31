//! The wallpapers, all characters.

use std::{
    io::Write,
    path::Path,
    process::{Command, Output, Stdio},
    sync::Mutex,
};

use crate::{
    config::{Fit, Inks, Keep, Look, Paper},
    text::{Grid, Rgb, Style, text_cols},
    theme::{Theme, mix},
};

pub const OWN: [&str; 8] = ["mountains", "aurora", "ocean", "city", "yggdrasil", "stars", "runes", "plain"];

/// Whether a wallpaper is one of ours, not a picture file.
pub fn ours(name: &str) -> bool {
    OWN.contains(&name)
}

/// Whether this one moves now.
pub fn moves(look: &Look) -> bool {
    look.endless() && !look.calm && look.wallpaper_moves && ["runes", "ocean", "aurora"].contains(&look.wallpaper.as_str())
}

/// One of ours. `tick` is only for the one that moves.
pub fn paper(look: &Look, cols: i32, rows: i32, tick: u64) -> Grid {
    let t = &look.theme;
    let mut g = match look.wallpaper.as_str() {
        "mountains" => landscape(t, cols, rows),
        "stars" => space(t, cols, rows),
        "runes" => rain(t, &look.magic(), cols, rows, tick),
        "aurora" => aurora(t, cols, rows, tick),
        "ocean" => ocean(t, cols, rows, tick),
        "city" => city(t, cols, rows),
        "yggdrasil" => {
            let narrow: Vec<char> = look.magic().into_iter().filter(|c| crate::text::char_cols(*c) == 1).collect();
            yggdrasil(t, if narrow.is_empty() { &['*'] } else { &narrow }, cols, rows)
        }
        _ => Grid::new(cols, rows, Style::new(t.dim, t.background)),
    };
    darker(&mut g, look);
    g
}

/// Towards the background colour, as far as the user wants it.
fn darker(g: &mut Grid, look: &Look) {
    if look.wallpaper_dim > 0 {
        g.colours(|c| mix(c, look.theme.background, look.wallpaper_dim as f32 / 100.0));
    }
}

/// Art out of a text file, in the middle of the screen.
fn drawing(look: &Look, text: &str, cols: i32, rows: i32) -> Grid {
    let t = &look.theme;
    let mut g = Grid::new(cols, rows, Style::new(t.dim, t.background));
    // no line is ever wider than the screen, so a file that isn't art does no harm
    let lines: Vec<String> = text.lines().take(rows.max(0) as usize).map(|l| l.replace('\t', "    ").chars().take(cols.max(0) as usize).collect()).collect();
    let wide = lines.iter().map(|l| text_cols(l)).max().unwrap_or(0);
    let (left, top) = ((cols - wide) / 2, (rows - lines.len() as i32) / 2);
    for (y, line) in lines.iter().enumerate() {
        let mut x = left;
        for ch in line.chars() {
            let along = (x - left) as f32 / wide.max(1) as f32 * 0.5 + y as f32 / lines.len() as f32 * 0.5;
            if ch != ' ' {
                g.put(x, top + y as i32, ch, Style::new(mix(t.accent, t.accent2, along), t.background));
            }
            x += crate::text::char_cols(ch);
        }
    }
    darker(&mut g, look);
    g
}

/// A picture file, when it was changed, and its hue if it has one. Nothing there yet: it is still looked at.
type Hue = (String, Option<std::time::SystemTime>, Option<Option<f32>>);
static HUES: Mutex<Vec<Hue>> = Mutex::new(Vec::new());

fn changed(file: &str) -> Option<std::time::SystemTime> {
    std::fs::metadata(file).and_then(|m| m.modified()).ok()
}

/// The main hue of the wallpaper, if it is a picture that has one, and whether it has been looked at. Until then it is the one before.
pub fn hue(look: &Look) -> (Option<f32>, bool) {
    if ours(&look.wallpaper) || look.wallpaper.to_lowercase().ends_with(".txt") {
        return (None, true);
    }
    let file = file_of(look);
    let when = changed(&file);
    let all = HUES.lock().unwrap();
    let here = all.iter().find(|(f, w, _)| *f == file && *w == when);
    let known = here.and_then(|h| h.2).or_else(|| all.iter().rev().find_map(|h| h.2));
    (known.flatten(), here.is_some())
}

/// Finds the hue of a picture.
pub fn find_hue(file: String) {
    let when = changed(&file);
    HUES.lock().unwrap().push((file.clone(), when, None));
    let then = ["-alpha", "off", "-resize", "64x64!", "-colorspace", "sRGB", "-depth", "8", "rgb:-"].map(String::from);
    let found = magick(Path::new(&file), Some((64, 64)), &[], &then).ok().and_then(|out| main_hue(&out.stdout));
    let mut all = HUES.lock().unwrap();
    all.retain(|(f, ..)| *f != file);
    all.push((file, when, Some(found)));
}

/// The hue most of the colour in these pixels has. Nearly grey ones don't count.
fn main_hue(pixels: &[u8]) -> Option<f32> {
    let mut parts = [(0.0f32, 0.0f32); 24];
    for p in pixels.as_chunks::<3>().0 {
        let (_, strength, hue) = crate::theme::to_oklch((p[0] as Rgb) << 16 | (p[1] as Rgb) << 8 | p[2] as Rgb);
        if strength > 0.03 {
            let part = &mut parts[(hue / 15.0) as usize % 24];
            *part = (part.0 + strength * hue.to_radians().cos(), part.1 + strength * hue.to_radians().sin());
        }
    }
    // with those beside it, so that one between two parts counts as well
    let with = |i: usize| [23, 0, 1].iter().map(|by| parts[(i + by) % 24]).fold((0.0, 0.0), |a, b| (a.0 + b.0, a.1 + b.1));
    let (x, y) = (0..24).map(with).max_by(|a, b| a.0.hypot(a.1).total_cmp(&b.0.hypot(b.1)))?;
    (x.hypot(y) > pixels.len() as f32 / 3.0 * 0.004).then(|| y.atan2(x).to_degrees().rem_euclid(360.0))
}

/// Where the picture of a look is.
pub fn file_of(look: &Look) -> String {
    match (look.wallpaper.strip_prefix("~/"), std::env::var("HOME")) {
        (Some(rest), Ok(home)) => format!("{home}/{rest}"),
        _ => look.wallpaper.clone(),
    }
}

/// What a file became.
pub enum Made {
    Letters(Grid),
    /// as it is: blue, green, red and alpha of every pixel of as many cells. Empty once it is on the screen
    Photo(Vec<u8>),
}

/// Everything `picture` looks at; with the same again there is nothing to make again.
pub type Source = (String, Option<std::time::SystemTime>, String, Theme, (i32, i32), (Paper, Fit, Keep, Inks, i32));

pub fn source(look: &Look, cells: (i32, i32)) -> Source {
    let file = file_of(look);
    let saved = std::fs::metadata(&file).and_then(|m| m.modified()).ok();
    let how = (look.wallpaper_as, look.wallpaper_fit, look.wallpaper_keep, look.wallpaper_colors, look.wallpaper_dim);
    (file, saved, look.wallpaper_letters.clone(), look.theme, cells, how)
}

/// Runs ImageMagick on a picture file, with `first` before its name and `then` after it. A drawing is made as big as
/// `size` before that, or as big as it says itself.
pub fn magick(file: &Path, size: Option<(i32, i32)>, first: &[&str], then: &[String]) -> std::io::Result<Output> {
    static ONE: Mutex<()> = Mutex::new(());
    let mut make = Command::new("magick");
    make.args(first);
    if !file.extension().is_some_and(|e| e.eq_ignore_ascii_case("svg") || e.eq_ignore_ascii_case("svgz")) {
        return make.arg(format!("{}[0]", file.display())).args(then).stdin(Stdio::null()).output();
    }
    let mut draw = Command::new("rsvg-convert");
    if let Some((wide, high)) = size {
        draw.args(["-a", "-w", &wide.to_string(), "-h", &high.to_string()]);
    }
    match draw.arg("--").arg(file).stdin(Stdio::null()).stderr(Stdio::null()).output() {
        Ok(done) if done.status.success() && !done.stdout.is_empty() => {
            let mut run = make.arg("png:-").args(then).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn()?;
            // it reads everything before it writes anything; if it doesn't want to, it says why
            let _ = run.stdin.take().unwrap().write_all(&done.stdout);
            run.wait_with_output()
        }
        // magick may start all of Inkscape for it, and two of those at once don't get along
        _ => {
            let _one = ONE.lock();
            make.arg(file).args(then).stdin(Stdio::null()).output()
        }
    }
}

/// How a picture becomes as big as the screen, for ImageMagick.
fn sized(look: &Look, w: i32, h: i32) -> Vec<String> {
    let t = &look.theme;
    let (screen, back) = (format!("{w}x{h}"), format!("#{:06x}", t.background));
    let side = match look.wallpaper_keep { Keep::Center => "center", Keep::Top => "north", Keep::Bottom => "south", Keep::Left => "west", Keep::Right => "east" };
    let mut all: Vec<String> = vec!["-auto-orient".into(), "-background".into(), back.clone(), "-alpha".into(), "remove".into()];
    let mut add = |words: &[&str]| all.extend(words.iter().map(|w| w.to_string()));
    match look.wallpaper_fit {
        Fit::Fill => add(&["-resize", &format!("{screen}^"), "-gravity", side, "-extent", &screen]),
        Fit::Whole => add(&["-resize", &screen, "-gravity", side, "-extent", &screen]),
        Fit::Stretch => add(&["-resize", &format!("{screen}!")]),
        Fit::Center => add(&["-gravity", side, "-extent", &screen]),
        // a tiny one would take for ever, letter by letter
        Fit::Tile => add(&["-write", "mpr:tile", "+delete", "-size", &screen, "tile:mpr:tile"]),
    }
    let colour = |c: Rgb| format!("xc:#{c:06x}");
    match look.wallpaper_colors {
        Inks::Own => {}
        Inks::Gray => add(&["-colorspace", "Gray", "-colorspace", "sRGB"]),
        // from dark to light through the colours of the theme
        Inks::Theme => add(&["-colorspace", "Gray", "-colorspace", "sRGB", "(", "-size", "1x1", &colour(t.background), &colour(mix(t.background, t.accent2, 0.6)),
            &colour(t.accent), &colour(t.text), "+append", "-filter", "Triangle", "-resize", "256x1!", ")", "-clut"]),
    }
    all
}

/// A picture file in letters: light places get dense ones, each in the colour of its place. A text file stays as it is.
pub fn picture(look: &Look, cols: i32, rows: i32) -> Result<Made, String> {
    let file = file_of(look);
    if !std::path::Path::new(&file).is_file() {
        return Err(format!("there is no picture {file:?}"));
    }
    if file.to_lowercase().ends_with(".txt") {
        let text = crate::source::load(std::path::Path::new(&file)).map_err(|why| format!("{file}: {why}"))?;
        return Ok(Made::Letters(drawing(look, &text, cols, rows)));
    }
    // it has to cover the screen, and a cell is twice as high as wide
    let (w, h) = (cols * 10, rows * 20);
    let photo = look.wallpaper_as == Paper::Picture;
    let (small, kind, all) = if photo { (format!("{w}x{h}!"), "bgra:-", w * h * 4) } else { (format!("{cols}x{rows}!"), "rgb:-", cols * rows * 3) };
    let mut then = sized(look, w, h);
    if photo && look.wallpaper_dim > 0 {
        then.extend(["-fill".into(), format!("#{:06x}", look.theme.background), "-colorize".into(), look.wallpaper_dim.to_string()]);
    }
    then.extend(["-resize", &small, "-colorspace", "sRGB", "-alpha", "off", "-depth", "8", kind].map(String::from));
    // these two show it as big as it is
    let size = (![Fit::Center, Fit::Tile].contains(&look.wallpaper_fit)).then_some((w.max(h), w.max(h)));
    let out = magick(Path::new(&file), size, &[], &then).map_err(|err| format!("ImageMagick: {err}"))?;
    if photo && out.stdout.len() == all as usize {
        return Ok(Made::Photo(out.stdout));
    }
    if out.stdout.len() != all as usize {
        return Err(format!("{file:?} can't be read as a picture: {}", String::from_utf8_lossy(&out.stderr).lines().next().unwrap_or("?")));
    }
    let mut g = Grid::new(cols, rows, Style::new(look.theme.dim, look.theme.background));
    let shades: Vec<char> = look.wallpaper_letters.chars().collect();
    for (i, p) in out.stdout.as_chunks::<3>().0.iter().enumerate() {
        let (x, y) = (i as i32 % cols, i as i32 / cols);
        let c = (p[0] as Rgb) << 16 | (p[1] as Rgb) << 8 | p[2] as Rgb;
        let shade = (crate::theme::light(c).sqrt() * shades.len() as f32 - noise(x, y, 9) * 0.8).max(0.0) as usize;
        let ch = shades[shade.min(shades.len() - 1)];
        g.put(x, y, ch, Style::new(mix(c, 0xffffff, 0.12), mix(0x000000, c, 0.42)));
    }
    darker(&mut g, look);
    Ok(Made::Letters(g))
}

const SHADES: &[u8] = b" .:-=+*#%@";

/// The same number for the same place every time, 0 to 1.
pub fn noise(x: i32, y: i32, seed: u32) -> f32 {
    let mut n = (x as u32).wrapping_mul(0x9e37_79b1) ^ (y as u32).wrapping_mul(0x85eb_ca77) ^ seed.wrapping_mul(0xc2b2_ae3d);
    n = (n ^ (n >> 15)).wrapping_mul(0x2c1b_3c6d);
    n = (n ^ (n >> 12)).wrapping_mul(0x297a_2d39);
    (n ^ (n >> 15)) as f32 / u32::MAX as f32
}

/// Straight lines between random heights: jagged at every size, like rock.
pub fn ridge(x: i32, seed: u32, widths: &[(f32, f32)]) -> f32 {
    widths.iter().enumerate().map(|(i, (width, height))| {
        let at = x as f32 / width;
        let (left, part) = (at.floor() as i32, at.fract());
        let peak = |k: i32| noise(k, i as i32, seed);
        (peak(left) * (1.0 - part) + peak(left + 1) * part) * height
    }).sum()
}

/// Snow over mountains at night.
fn landscape(t: &Theme, cols: i32, rows: i32) -> Grid {
    let mut g = Grid::new(cols, rows, Style::new(t.dim, t.background));
    stars(&mut g, t);
    moon(&mut g, t, cols * 3 / 4, rows * 2 / 7, (rows as f32 / 7.5).max(3.0));

    let tall = rows as f32;
    let shade = |c, much| mix(t.background, c, much);
    let snow = mix(t.text, t.accent, 0.4);
    // how far down it starts, how high it rises, rock, snow, seed
    range(&mut g, t, tall * 0.86, tall * 0.62, shade(t.dim, 0.17), shade(t.dim, 0.7), 11);
    range(&mut g, t, tall * 1.00, tall * 0.52, shade(t.dim, 0.33), shade(snow, 0.85), 29);
    trees(&mut g, t, cols, rows);
    g
}

fn stars(g: &mut Grid, t: &Theme) {
    let on = |much| Style::new(mix(t.background, t.text, much), t.background);
    for y in 0..g.h {
        for x in 0..g.w {
            let n = noise(x, y, 1);
            let star = match n {
                n if n > 0.997 => Some(('*', 0.72)),
                n if n > 0.990 => Some(('+', 0.4)),
                n if n > 0.965 => Some(('.', 0.32)),
                _ => None,
            };
            if let Some((ch, color)) = star {
                g.put(x, y, ch, on(color));
            }
        }
    }
}

/// A planet with a ring.
fn space(t: &Theme, cols: i32, rows: i32) -> Grid {
    let mut g = Grid::new(cols, rows, Style::new(t.dim, t.background));
    stars(&mut g, t);
    let r = rows as f32 * 0.27;
    let (cx, cy) = (cols as f32 * 0.66, rows as f32 * 0.5);
    let turn = 0.42f32;
    for y in 0..rows {
        for x in 0..cols {
            let (dx, dy) = ((x as f32 - cx) / 2.0 / r, (y as f32 - cy) / r);
            let d = dx * dx + dy * dy;
            // the ring lies flat and tilted; half of it is behind the planet
            let (along, across) = (dx * turn.cos() - dy * turn.sin(), (dx * turn.sin() + dy * turn.cos()) / 0.24);
            let far = along.hypot(across);
            if (1.45..2.15).contains(&far) && (d > 1.0 || across > 0.0) && noise((far * 40.0) as i32, 3, 8) > 0.22 {
                let ch = SHADES[2 + (noise((far * 40.0) as i32, 1, 4) * 7.0) as usize] as char;
                g.put(x, y, ch, Style::new(mix(t.accent2, t.background, (far - 1.45) * 0.75), t.background));
            } else if d <= 1.0 {
                let light = ((1.0 - d).sqrt() * 0.55 - dx * 0.6 - dy * 0.45).clamp(0.0, 1.0);
                let band = noise((dy * 9.0 + dx * 2.0) as i32, 0, 21) * 0.24;
                let shade = ((light - band).max(0.0) * SHADES.len() as f32 + 1.0) as usize;
                let colour = mix(mix(t.background, t.accent2, 0.25), mix(t.accent, t.text, 0.4), light);
                g.put(x, y, SHADES[shade.min(SHADES.len() - 1)] as char, Style::new(colour, t.background));
            }
        }
    }
    g
}

/// Runes falling like rain.
fn rain(t: &Theme, all: &[char], cols: i32, rows: i32, tick: u64) -> Grid {
    let mut g = Grid::new(cols, rows, Style::new(t.dim, t.background));
    let roll = |x: i32, y: i32, seed| noise(x, y, seed);
    for x in (0..cols).step_by(2) {
        let (tail, slow) = (8.0 + roll(x, 1, 3) * 18.0, 1 + (roll(x, 2, 3) * 3.0) as u64);
        let round = rows as f32 + tail + roll(x, 3, 3) * 30.0;
        let head = ((tick / slow) as f32 + roll(x, 4, 3) * round) % round;
        for y in 0..rows {
            let behind = head - y as f32;
            if (0.0..tail).contains(&behind) {
                // each place changes now and then
                let beat = ((tick / 9) as f32 + roll(x, y, 5) * 16.0) as i32 / 4;
                let ch = all[(roll(x + beat * 31, y, 6) * all.len() as f32) as usize % all.len()];
                let colour = if behind < 1.0 { t.text } else { mix(t.accent, t.background, 0.15 + behind / tail * 0.85) };
                g.put(x, y, ch, Style::new(colour, t.background));
            }
        }
    }
    g
}

fn moon(g: &mut Grid, t: &Theme, cx: i32, cy: i32, r: f32) {
    let shades = &SHADES[1..];
    for y in (cy - r as i32 - 1)..=(cy + r as i32 + 1) {
        for x in (cx - 2 * r as i32 - 2)..=(cx + 2 * r as i32 + 2) {
            // cells are twice as high as wide
            let (dx, dy) = ((x - cx) as f32 / 2.0 / r, (y - cy) as f32 / r);
            let d = dx * dx + dy * dy;
            if d > 1.0 {
                continue;
            }
            let light = (0.62 * (1.0 - d).sqrt() - 0.62 * dx - 0.35 * dy).clamp(0.0, 1.0);
            let crater = noise(x / 3, y / 2, 5) * 0.22;
            let shade = ((light - crater).max(0.0) * shades.len() as f32) as usize;
            let colour = mix(mix(t.background, t.dim, 0.18), t.text, light * 1.05 + 0.08);
            g.put(x, y, shades[shade.min(shades.len() - 1)] as char, Style::new(colour, t.background));
        }
    }
}

fn range(g: &mut Grid, t: &Theme, base: f32, height: f32, rock: Rgb, snow: Rgb, seed: u32) {
    let rise = |x| ridge(x, seed, &[(46.0, 0.72), (17.0, 0.2), (6.0, 0.08)]) * height;
    for x in 0..g.w {
        let (here, before, after) = (rise(x), rise(x - 1), rise(x + 1));
        let top = (base - here) as i32;
        // light comes from the left, where the moon isn't: it looks better
        let slope = after - before;
        for y in top.max(0)..g.h {
            let down = (y - top) as f32;
            let grain = noise(x, y, seed + 1);
            // snow lies deeper on high ground and ends in ragged tongues
            let depth = (here / height - 0.36) * height * 0.62 + (noise(x / 2, 0, seed + 2) - 0.5) * 5.0;
            let lit = slope > 0.0;
            let (ch, color) = if y == top {
                let ch = if slope.abs() < 0.12 { '_' } else if lit { '/' } else { '\\' };
                (ch, if depth > 0.0 { snow } else { mix(rock, snow, 0.5) })
            } else if down < depth {
                let ch = match (lit, grain) {
                    (true, n) if n > 0.62 => '#',
                    (true, n) if n > 0.3 => '*',
                    (true, _) => '+',
                    (false, n) if n > 0.6 => ':',
                    (false, n) if n > 0.35 => '.',
                    _ => ' ',
                };
                (ch, mix(snow, rock, if lit { down / depth * 0.55 } else { 0.45 }))
            } else {
                let ch = match (lit, grain) {
                    (true, n) if n > 0.72 => '/',
                    (true, n) if n > 0.4 => ':',
                    (false, n) if n > 0.8 => '\\',
                    (_, n) if n > 0.25 => '.',
                    _ => ' ',
                };
                (ch, if lit { mix(rock, snow, 0.16) } else { rock })
            };
            g.put(x, y, ch, Style::new(color, t.background));
        }
    }
}

fn trees(g: &mut Grid, t: &Theme, cols: i32, rows: i32) {
    let on = |c, much| Style::new(mix(t.background, c, much), t.background);
    let snow = mix(t.text, t.accent, 0.4);
    // a snowfield for them to stand on
    let ground = |x: i32| rows - 4 - (ridge(x, 63, &[(38.0, 3.2), (11.0, 0.8)])) as i32;
    for x in 0..cols {
        for y in ground(x).max(0)..rows {
            let n = noise(x, y, 45);
            let ch = if y == ground(x) { '_' } else if n > 0.93 { '~' } else if n > 0.8 { '.' } else { ' ' };
            g.put(x, y, ch, if y == ground(x) { on(snow, 0.85) } else { on(t.accent, 0.55) });
        }
    }
    // the far ones first
    for (row, (gap, low, high, color)) in [(9.0, 3.0, 3.0, on(t.accent, 0.3)), (17.0, 6.0, 5.0, on(t.accent, 0.64))].into_iter().enumerate() {
        let seed = 41 + row as u32 * 10;
        let mut x = -3;
        while x < cols + 6 {
            let size = (low + noise(x, 0, seed) * high) as i32;
            let foot = ground(x) + 1 + row as i32;
            for i in 0..size {
                let half = i + 1 - (i / 3) * 2;
                for dx in -half..=half {
                    let ch = match dx {
                        _ if i == 0 => [' ', '^', ' '][(dx + 1) as usize],
                        d if d == -half => '/',
                        d if d == half => '\\',
                        _ if i % 3 == 2 => '_',
                        _ if noise(x + dx, foot - i, seed + 1) > 0.72 => '*',
                        _ => ' ',
                    };
                    if i > 0 || dx == 0 {
                        g.put(x + dx, foot - size + i, ch, if ch == '*' { on(t.text, 0.95) } else { color });
                    }
                }
            }
            g.text(x, foot, "|", color);
            x += (gap * (0.55 + noise(x, 3, seed))) as i32;
        }
    }
}

/// A line of letters that lean the way it goes.
fn stroke(g: &mut Grid, from: (f32, f32), to: (f32, f32), wide: f32, style: Style, seed: u32) {
    let (dx, dy) = (to.0 - from.0, to.1 - from.1);
    let steps = (dx.abs().max(dy.abs()) * 2.0).ceil().max(1.0) as i32;
    // a cell is twice as high as wide
    let lean = dx / 2.0 / dy.abs().max(0.01) * if dy < 0.0 { 1.0 } else { -1.0 };
    let ch = if lean.abs() < 0.3 { '|' } else if lean.abs() > 2.4 { '_' } else if lean > 0.0 { '/' } else { '\\' };
    for i in 0..=steps {
        let part = i as f32 / steps as f32;
        let (x, y) = (from.0 + dx * part, from.1 + dy * part);
        let half = wide / 2.0;
        let (first, last) = ((x - half).round() as i32, (x + half).round() as i32);
        for at in first..=last {
            let bark = noise(at, y as i32, seed);
            let edge = at == first || at == last;
            g.put(at, y.round() as i32, if edge { ch } else if bark > 0.75 { ':' } else if bark > 0.5 { '|' } else { ' ' }, style);
        }
    }
}

/// The world tree. Its leaves are runes.
fn yggdrasil(t: &Theme, magic: &[char], cols: i32, rows: i32) -> Grid {
    let mut g = Grid::new(cols, rows, Style::new(t.dim, t.background));
    stars(&mut g, t);
    let tall = rows as f32;
    let foot = (cols as f32 * 0.5, tall * 0.86);
    let bark = |much| Style::new(mix(t.background, mix(t.dim, t.text, 0.25), much), t.background);
    // the ground it holds together
    for x in 0..cols {
        let top = (foot.1 + 1.0 + ridge(x, 83, &[(31.0, 2.2), (9.0, 0.9)]) + ((x as f32 - foot.0) / cols as f32).powi(2) * tall * 0.2) as i32;
        for y in top..rows {
            let n = noise(x, y, 84);
            let ch = if y == top { '_' } else if n > 0.985 { magic[(n * 7919.0) as usize % magic.len()] } else if n > 0.86 { '.' } else { ' ' };
            let glow = y > top && n > 0.985;
            g.put(x, y, ch, Style::new(if glow { mix(t.background, t.accent2, 0.6) } else { mix(t.background, t.dim, if y == top { 0.75 } else { 0.35 }) }, t.background));
        }
    }
    for i in 0..7 {
        let side = i as f32 - 3.0;
        let (mid, end) = ((foot.0 + side * 5.0, foot.1 + 1.5), (foot.0 + side * (13.0 + noise(i, 0, 85) * 7.0), foot.1 + 3.0 + noise(i, 1, 85) * tall * 0.08));
        stroke(&mut g, (foot.0 + side, foot.1 - 1.0), mid, 2.0, bark(0.75), 86);
        stroke(&mut g, mid, end, 1.0, bark(0.55), 87);
    }
    let mut leaves = Vec::new();
    let crown = (foot.0, foot.1 - tall * 0.24);
    stroke(&mut g, foot, crown, (tall / 9.0).max(1.0), bark(0.9), 88);
    branch(&mut g, crown, -1.05, tall * 0.17, 0, &bark, &mut leaves, 1);
    branch(&mut g, crown, -0.35, tall * 0.19, 0, &bark, &mut leaves, 2);
    branch(&mut g, crown, 0.4, tall * 0.19, 0, &bark, &mut leaves, 3);
    branch(&mut g, crown, 1.1, tall * 0.17, 0, &bark, &mut leaves, 4);
    let wide = tall * 0.075;
    for (i, (cx, cy)) in leaves.into_iter().enumerate() {
        for y in (cy - wide) as i32..=(cy + wide) as i32 {
            for x in (cx - wide * 2.0) as i32..=(cx + wide * 2.0) as i32 {
                let far = ((x as f32 - cx) / 2.0 / wide).hypot((y as f32 - cy) / wide);
                let n = noise(x, y, 91);
                if far < 0.55 + n * 0.5 && noise(x, y, 92) > 0.46 {
                    let light = (0.95 - far * 0.35 - (y as f32 / tall) * 0.5 + (noise(i as i32, 0, 93) - 0.5) * 0.4).clamp(0.25, 1.0);
                    let colour = mix(t.accent2, t.accent, noise(x / 3, y / 2, 94));
                    let style = Style::new(mix(t.background, mix(colour, t.text, (light - 0.7).max(0.0)), light), t.background);
                    g.put(x, y, magic[(n * 7919.0) as usize % magic.len()], style);
                }
            }
        }
    }
    g
}

#[allow(clippy::too_many_arguments)]
fn branch(g: &mut Grid, from: (f32, f32), angle: f32, long: f32, depth: i32, bark: &impl Fn(f32) -> Style, leaves: &mut Vec<(f32, f32)>, seed: i32) {
    let to = (from.0 + angle.sin() * long * 2.0, from.1 - angle.cos() * long);
    stroke(g, from, to, 3.0 - depth as f32, bark(0.85 - depth as f32 * 0.12), 89);
    if depth >= 3 {
        return leaves.push(to);
    }
    let count = 2 + (noise(seed, depth, 95) > 0.55) as i32;
    for i in 0..count {
        let off = (i as f32 - (count - 1) as f32 / 2.0) * 0.72 + (noise(seed, i, 96) - 0.5) * 0.5;
        // boughs hang a little towards their ends
        branch(g, to, (angle + off).clamp(-1.75, 1.75), long * (0.62 + noise(seed, i, 97) * 0.2), depth + 1, bark, leaves, seed * 5 + i + 1);
    }
}

/// Windows that are still lit, late at night.
fn city(t: &Theme, cols: i32, rows: i32) -> Grid {
    let mut g = Grid::new(cols, rows, Style::new(t.dim, t.background));
    stars(&mut g, t);
    moon(&mut g, t, cols / 5, rows / 4, (rows as f32 / 9.0).max(3.0));
    let ground = rows - (rows / 12).max(1);
    for (layer, (low, high, wall, light)) in [(0.34, 0.42, 0.07, 0.35), (0.2, 0.42, 0.13, 0.62), (0.08, 0.3, 0.2, 1.0)].into_iter().enumerate() {
        let seed = 110 + layer as u32 * 10;
        let mut x = -(noise(layer as i32, 0, 109) * 9.0) as i32;
        while x < cols {
            let w = 9 + (noise(x, 0, seed) * 13.0) as i32;
            let h = ((low + noise(x, 1, seed) * high) * rows as f32) as i32;
            let (top, back) = (ground - h, mix(t.background, t.dim, wall));
            let line = Style::new(mix(t.background, t.dim, wall * 2.6 + 0.12), back);
            for y in top..ground {
                for at in x..x + w {
                    let (dx, dy) = (at - x, y - top);
                    let window = dx > 1 && dx < w - 2 && dx % 3 != 1 && dy > 0 && dy % 2 == 1;
                    // whole floors sleep, and single rooms don't
                    let lit = noise(at / 3 * 3 + x, y, seed + 2) > if noise(x, y, seed + 3) > 0.7 { 0.45 } else { 0.78 };
                    let ch = if y == top { '▁' } else if dx == 0 || dx == w - 1 { '│' } else if window { '▪' } else { ' ' };
                    let warm = mix(mix(t.accent, t.accent2, noise(at / 3, y, seed + 4)), t.text, 0.35);
                    let style = if window { Style::new(if lit { mix(back, warm, light) } else { mix(back, t.dim, 0.16) }, back) } else { line };
                    // the roof is drawn on whatever is behind it
                    let behind = g.get(at, y).map_or(t.background, |c| c.bg);
                    g.put(at, y, ch, if y == top { Style::new(line.fg, behind) } else { style });
                }
            }
            if noise(x, 5, seed) > 0.6 {
                let (at, high) = (x + w / 2, 2 + (noise(x, 6, seed) * 4.0) as i32);
                let mut mast = |y: i32, ch, ink| {
                    let behind = g.get(at, y).map_or(t.background, |c| c.bg);
                    g.put(at, y, ch, Style::new(ink, behind));
                };
                (1..=high).for_each(|i| mast(top - i, '│', line.fg));
                mast(top - high - 1, '•', mix(t.background, t.alert, light));
            }
            x += w + (noise(x, 7, seed) * 3.0) as i32;
        }
    }
    for y in ground..rows {
        for x in 0..cols {
            let up = g.get(x, 2 * ground - y - 1).copied();
            let n = noise(x, y, 141);
            // the water keeps a little of the light above it
            let colour = up.filter(|c| c.ch == '▪').map_or(mix(t.background, t.dim, 0.3), |c| mix(t.background, c.fg, 0.7));
            g.put(x, y, if y == ground { '▔' } else if n > 0.72 { '~' } else if n > 0.5 { '-' } else { ' ' }, Style::new(colour, t.background));
        }
    }
    g
}

/// A calm sea with the moon in it.
fn ocean(t: &Theme, cols: i32, rows: i32, tick: u64) -> Grid {
    let mut g = Grid::new(cols, rows, Style::new(t.dim, t.background));
    stars(&mut g, t);
    let sea = (rows as f32 * 0.56) as i32;
    let mx = cols * 3 / 5;
    moon(&mut g, t, mx, rows * 3 / 10, (rows as f32 / 6.0).max(3.0));
    // the numbers start again before they get too big
    let time = (tick % 60_000) as f32 * 0.05;
    for y in sea..rows {
        let near = (y - sea) as f32 / (rows - sea).max(1) as f32;
        let long = 3.0 + near * 11.0;
        for x in 0..cols {
            let at = x as f32;
            let swell = (at / long + time * (0.5 + near) + noise(y, 0, 151) * 6.3).sin() + 0.6 * (at / long * 0.43 - time * 0.4 + y as f32 * 1.7).sin();
            let ch = match swell { s if s > 1.05 => '≈', s if s > 0.55 => '~', s if s > 0.1 => '-', s if s > -0.35 => '.', _ => ' ' };
            // the light on the water gets wider towards us, and breaks with the waves
            let off = (at - mx as f32).abs() / (4.0 + near * cols as f32 * 0.11);
            let glitter = off < 0.55 + swell * 0.45;
            let light = if glitter { 0.95 - off * 0.45 } else { 0.18 + near * 0.32 + swell.max(0.0) * 0.12 };
            let colour = if glitter { mix(t.accent, t.text, 0.7 - off * 0.5) } else { mix(t.accent2, t.accent, near) };
            g.put(x, y, if glitter && ch == ' ' { '-' } else { ch }, Style::new(mix(t.background, colour, light.clamp(0.0, 1.0)), t.background));
        }
    }
    g
}

/// Light that hangs over the mountains like cloth.
fn aurora(t: &Theme, cols: i32, rows: i32, tick: u64) -> Grid {
    let mut g = Grid::new(cols, rows, Style::new(t.dim, t.background));
    stars(&mut g, t);
    let (time, tall) = ((tick % 120_000) as f32 * 0.012, rows as f32);
    for (i, (base, high, much)) in [(0.40, 0.34, 0.55), (0.60, 0.46, 0.95)].into_iter().enumerate() {
        let own = i as f32 * 2.4;
        for x in 0..cols {
            let at = x as f32 / cols.max(1) as f32 * 9.0;
            let hem = (base + 0.07 * (at * 0.9 + time * 0.6 + own).sin() + 0.03 * (at * 2.3 - time + own).sin()) * tall;
            let folds = 0.5 + 0.28 * (at * 5.1 + time * 1.3 + own).sin() + 0.22 * (at * 11.7 - time * 1.9 + own * 3.0).sin();
            let veil = (0.6 + 0.4 * (at * 0.7 - time * 0.35 + own).sin()).max(0.0);
            let up = tall * high * (0.55 + 0.45 * folds);
            for y in (hem - up).max(0.0) as i32..hem.min(tall) as i32 {
                let part = 1.0 - (hem - y as f32) / up.max(1.0);
                let light = part.powf(1.5) * (0.35 + 0.65 * folds) * veil * much * if hem - (y as f32) < 1.0 { 0.6 } else { 1.0 };
                let ch = match light { l if l > 0.52 => '┃', l if l > 0.34 => '│', l if l > 0.2 => '¦', l if l > 0.11 => ':', l if l > 0.05 => '.', _ => continue };
                g.put(x, y, ch, Style::new(mix(t.background, mix(t.accent2, t.accent, part), (light * 1.5).min(1.0)), t.background));
            }
        }
    }
    range(&mut g, t, tall * 1.02, tall * 0.4, mix(t.background, t.dim, 0.16), mix(t.background, mix(t.text, t.accent, 0.4), 0.55), 173);
    g
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hues_of_pictures() {
        let of = |colours: &[(u32, usize)]| {
            let all: Vec<u8> = colours.iter().flat_map(|(c, n)| [(c >> 16) as u8, (c >> 8) as u8, *c as u8].repeat(*n)).collect();
            main_hue(&all)
        };
        let is = |c: u32| crate::theme::to_oklch(c).2;
        // most of it is grey, and there is more blue than orange
        assert!((of(&[(0x808080, 900), (0x2060ff, 60), (0xff8020, 20)]).unwrap() - is(0x2060ff)).abs() < 3.0);
        assert_eq!((of(&[(0x808080, 900)]), of(&[])), (None, None));
        // red lies where the wheel begins and ends
        assert!((of(&[(0xff2050, 50), (0xff2060, 50)]).unwrap() - is(0xff2058)).abs() < 5.0);
    }

    #[test]
    fn fits_any_screen() {
        let mut look = Look::default();
        // the settings know them by name
        let of_pictures = crate::settings::find("wallpaper_fit").unwrap().when;
        assert_eq!(of_pictures, format!("wallpaper!={}", OWN.join("|")));
        for name in OWN {
            look.wallpaper = name.into();
            for (w, h) in [(0, 0), (1, 1), (12, 4), (192, 54), (384, 108)] {
                for tick in [0, 1, 1_000_003] {
                    let g = paper(&look, w, h, tick);
                    assert_eq!((g.w, g.h), (w, h));
                }
            }
            // there is something to see, and all of it can be made darker
            let g = paper(&look, 192, 54, 5);
            assert_eq!((0..54).any(|y| !g.row(y).trim().is_empty()), name != "plain");
            look.wallpaper_dim = 100;
            let g = paper(&look, 192, 54, 5);
            assert!((0..54).all(|y| (0..192).all(|x| g.get(x, y).unwrap().fg == look.theme.background)));
            look.wallpaper_dim = 0;
        }
    }

    #[test]
    fn a_missing_picture_is_an_error() {
        let look = Look { wallpaper: "~/no/such/picture.png".into(), ..Default::default() };
        assert!(!ours(&look.wallpaper) && picture(&look, 10, 5).is_err());
    }
}
