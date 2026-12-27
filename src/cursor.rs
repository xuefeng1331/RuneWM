//! The mouse cursor, from an xcursor theme.

use std::{collections::HashMap, time::Duration};

use smithay::{
    backend::{allocator::Fourcc, renderer::element::memory::MemoryRenderBuffer},
    input::pointer::CursorIcon,
    utils::Transform,
};
use tracing::warn;
use xcursor::{CursorTheme, parser::{Image, parse_xcursor}};

pub struct Frame {
    pub buffer: MemoryRenderBuffer,
    pub hot: (i32, i32),
    pub image: Image,
}

pub struct Cursor {
    theme: CursorTheme,
    size: u32,
    /// empty when the theme has no such cursor
    loaded: HashMap<CursorIcon, Vec<Frame>>,
}

impl Cursor {
    pub fn load(theme: &str, size: u32) -> Self {
        Self { theme: CursorTheme::load(theme), size, loaded: HashMap::new() }
    }

    fn read(&self, icon: CursorIcon) -> Vec<Frame> {
        let names = std::iter::once(icon.name()).chain(icon.alt_names().iter().copied());
        let images = names
            .filter_map(|name| self.theme.load_icon(name))
            .filter_map(|path| std::fs::read(path).ok())
            .find_map(|data| parse_xcursor(&data))
            .unwrap_or_default();
        let Some(best) = images.iter().map(|i| i.size).min_by_key(|s| s.abs_diff(self.size)) else { return Vec::new() };
        images.into_iter().filter(|i| i.size == best).map(frame).collect()
    }

    fn ensure(&mut self, icon: CursorIcon) {
        if !self.loaded.contains_key(&icon) {
            let mut frames = self.read(icon);
            if frames.is_empty() && icon == CursorIcon::Default {
                warn!("the cursor theme has no arrow, drawing one");
                frames.push(frame(arrow()));
            }
            self.loaded.insert(icon, frames);
        }
    }

    /// The picture for `icon` now, and how long until the next one if it moves.
    pub fn frame(&mut self, icon: CursorIcon, now: Duration) -> (&Frame, Option<Duration>) {
        self.ensure(icon);
        self.ensure(CursorIcon::Default);
        let icon = if self.loaded[&icon].is_empty() { CursorIcon::Default } else { icon };
        let frames = &self.loaded[&icon];
        let total: u64 = frames.iter().map(|f| f.image.delay as u64).sum();
        if frames.len() < 2 || total == 0 {
            return (&frames[0], None);
        }
        let mut at = now.as_millis() as u64 % total;
        for f in frames {
            let delay = f.image.delay as u64;
            if at < delay {
                return (f, Some(Duration::from_millis(delay - at)));
            }
            at -= delay;
        }
        (&frames[0], None)
    }
}

fn frame(image: Image) -> Frame {
    let size = (image.width as i32, image.height as i32);
    Frame {
        // xcursor calls it rgba, but the bytes are in the file's order, which is Argb8888
        buffer: MemoryRenderBuffer::from_slice(&image.pixels_rgba, Fourcc::Argb8888, size, 1, Transform::Normal, None),
        hot: (image.xhot as i32, image.yhot as i32),
        image,
    }
}

/// A plain arrow for when there is no theme.
fn arrow() -> Image {
    let (w, h) = (12usize, 20usize);
    let mut pixels = vec![0u8; w * h * 4];
    for y in 0..17 {
        for x in 0..=(y * 11 / 16) {
            let edge = x == 0 || x == y * 11 / 16 || y == 16;
            let v = if edge { 0 } else { 255 };
            pixels[(y * w + x) * 4..][..4].copy_from_slice(&[v, v, v, 255]);
        }
    }
    Image {
        size: 20, width: w as u32, height: h as u32, xhot: 0, yhot: 0, delay: 0,
        pixels_argb: Vec::new(), pixels_rgba: pixels,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_missing_theme_still_gives_a_cursor() {
        let mut c = Cursor::load("no-such-theme-anywhere", 24);
        for icon in [CursorIcon::Default, CursorIcon::Text, CursorIcon::NwseResize] {
            let (f, _) = c.frame(icon, Duration::from_millis(12345));
            assert!(f.image.width > 0 && !f.image.pixels_rgba.is_empty());
        }
    }
}
