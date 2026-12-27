//! The wallpaper: snow over mountains at night, all characters.

use crate::{
    text::{Grid, Rgb, Style, text_cols},
    ui::theme::*,
};

/// The same number for the same place every time, 0 to 1.
fn noise(x: i32, y: i32, seed: u32) -> f32 {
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

fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    let part = |shift: u32| {
        let (a, b) = (((a >> shift) & 255) as f32, ((b >> shift) & 255) as f32);
        ((a + (b - a) * t.clamp(0.0, 1.0)) as u32) << shift
    };
    part(16) | part(8) | part(0)
}

pub fn landscape(cols: i32, rows: i32) -> Grid {
    let mut g = Grid::new(cols, rows, Style::new(DIM, BG));
    let on = |fg| Style::new(fg, BG);

    for y in 0..rows {
        for x in 0..cols {
            let n = noise(x, y, 1);
            let star = match n {
                n if n > 0.997 => Some(('*', 0x9fb4d0)),
                n if n > 0.990 => Some(('+', 0x55657f)),
                n if n > 0.965 => Some(('.', 0x44526a)),
                _ => None,
            };
            if let Some((ch, color)) = star {
                g.put(x, y, ch, on(color));
            }
        }
    }

    moon(&mut g, cols * 3 / 4, rows * 2 / 7, (rows as f32 / 7.5).max(3.0));

    let tall = rows as f32;
    // how far down it starts, how high it rises, rock, snow, seed
    range(&mut g, tall * 0.86, tall * 0.62, 0x1c2536, 0x51627e, 11);
    range(&mut g, tall * 1.00, tall * 0.52, 0x2a3750, 0xa9c4e2, 29);
    trees(&mut g, cols, rows);

    // big slow flakes in front of everything
    for y in 0..rows - 2 {
        for x in 0..cols {
            if noise(x, y, 77) > 0.9935 {
                g.put(x, y, if noise(x, y, 78) > 0.5 { '*' } else { '\'' }, on(0xdcebfa));
            }
        }
    }
    let name = "雪風";
    g.text(cols - text_cols(name) - 3, rows - 2, name, on(ICE).bold());
    g
}

fn moon(g: &mut Grid, cx: i32, cy: i32, r: f32) {
    const SHADES: &[u8] = b".:-=+*#%@";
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
            let shade = ((light - crater).max(0.0) * SHADES.len() as f32) as usize;
            g.put(x, y, SHADES[shade.min(SHADES.len() - 1)] as char, Style::new(mix(0x1a2233, 0xe6f1fb, light + 0.08), BG));
        }
    }
}

fn range(g: &mut Grid, base: f32, height: f32, rock: Rgb, snow: Rgb, seed: u32) {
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
            g.put(x, y, ch, Style::new(color, BG));
        }
    }
}

fn trees(g: &mut Grid, cols: i32, rows: i32) {
    // a snowfield for them to stand on
    let ground = |x: i32| rows - 4 - (ridge(x, 63, &[(38.0, 3.2), (11.0, 0.8)])) as i32;
    for x in 0..cols {
        for y in ground(x).max(0)..rows {
            let n = noise(x, y, 45);
            let ch = if y == ground(x) { '_' } else if n > 0.93 { '~' } else if n > 0.8 { '.' } else { ' ' };
            g.put(x, y, ch, Style::new(if y == ground(x) { 0xa9c4e2 } else { 0x5f7894 }, BG));
        }
    }
    // the far ones first
    for (row, (gap, low, high, color)) in [(9.0, 3.0, 3.0, 0x35506a), (17.0, 6.0, 5.0, 0x6d93b3)].into_iter().enumerate() {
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
                        let shade = if ch == '*' { 0xdcebfa } else { color };
                        g.put(x + dx, foot - size + i, ch, Style::new(shade, BG));
                    }
                }
            }
            g.text(x, foot, "|", Style::new(color, BG));
            x += (gap * (0.55 + noise(x, 3, seed))) as i32;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fits_any_screen() {
        for (w, h) in [(0, 0), (1, 1), (12, 4), (192, 54), (384, 108)] {
            let g = landscape(w, h);
            assert_eq!((g.w, g.h), (w, h));
        }
        assert!(landscape(192, 54).row(52).contains("雪風"));
    }
}
