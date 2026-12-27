//! The wallpapers, all characters.

use std::process::{Command, Stdio};

use crate::{
    config::Look,
    text::{Grid, Rgb, Style, text_cols},
    theme::{Theme, mix},
};

/// Whether a wallpaper is one of ours, not a picture file.
pub fn ours(name: &str) -> bool {
    ["mountains", "stars", "runes", "plain"].contains(&name)
}

/// One of ours. `tick` is only for the one that moves.
pub fn paper(look: &Look, cols: i32, rows: i32, tick: u64) -> Grid {
    let t = &look.theme;
    let mut g = match look.wallpaper.as_str() {
        "mountains" => landscape(t, cols, rows),
        "stars" => space(t, cols, rows),
        "runes" => rain(t, &look.magic(), cols, rows, tick),
        _ => Grid::new(cols, rows, Style::new(t.dim, t.background)),
    };
    sign(&mut g, look);
    g
}

fn sign(g: &mut Grid, look: &Look) {
    // above the bar, if that is down there
    let ((x, y), t) = (sign_at(look, g.w, g.h), &look.theme);
    g.text(x, y, &look.signature, Style::new(t.accent, t.background).bold());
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
    sign(&mut g, look);
    g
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
pub type Source = (String, Option<std::time::SystemTime>, String, String, Theme, bool, (i32, i32), crate::config::Paper);

pub fn source(look: &Look, cells: (i32, i32)) -> Source {
    let file = file_of(look);
    let saved = std::fs::metadata(&file).and_then(|m| m.modified()).ok();
    (file, saved, look.wallpaper_letters.clone(), look.signature.clone(), look.theme, look.bar == crate::config::Bar::Bottom, cells, look.wallpaper_as)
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
    let photo = look.wallpaper_as == crate::config::Paper::Picture;
    let (small, kind, all) = if photo { (format!("{w}x{h}!"), "bgra:-", w * h * 4) } else { (format!("{cols}x{rows}!"), "rgb:-", cols * rows * 3) };
    let mut make = Command::new("magick");
    make.arg(format!("{file}[0]"))
        .args(["-auto-orient", "-resize", &format!("{w}x{h}^"), "-gravity", "center", "-extent", &format!("{w}x{h}")])
        .args(["-resize", &small, "-colorspace", "sRGB", "-alpha", "off", "-depth", "8", kind]);
    let out = make.stdin(Stdio::null()).output().map_err(|err| format!("ImageMagick: {err}"))?;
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
    sign(&mut g, look);
    Ok(Made::Letters(g))
}

/// Where the name in the corner of a photo goes, in cells.
pub fn sign_at(look: &Look, cols: i32, rows: i32) -> (i32, i32) {
    (cols - text_cols(&look.signature) - 3, rows - if look.bar == crate::config::Bar::Bottom { 4 } else { 2 })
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
fn ridge(x: i32, seed: u32, widths: &[(f32, f32)]) -> f32 {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fits_any_screen() {
        let mut look = Look::default();
        for name in ["mountains", "stars", "runes", "plain"] {
            look.wallpaper = name.into();
            assert!(ours(name));
            for (w, h) in [(0, 0), (1, 1), (12, 4), (192, 54), (384, 108)] {
                for tick in [0, 1, 1_000_003] {
                    let g = paper(&look, w, h, tick);
                    assert_eq!((g.w, g.h), (w, h));
                }
            }
            assert!(paper(&look, 192, 54, 5).row(52).contains("雪風"), "{name}");
        }
    }

    #[test]
    fn a_missing_picture_is_an_error() {
        let look = Look { wallpaper: "~/no/such/picture.png".into(), ..Default::default() };
        assert!(!ours(&look.wallpaper) && picture(&look, 10, 5).is_err());
    }
}
