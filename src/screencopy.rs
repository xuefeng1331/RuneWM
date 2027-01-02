//! wlr-screencopy: lets grim, OBS and friends take pictures of the screen. Smithay has no helper for it.

use std::sync::Mutex;

use smithay::{
    reexports::{
        wayland_protocols_wlr::screencopy::v1::server::{
            zwlr_screencopy_frame_v1::{self as frame, ZwlrScreencopyFrameV1},
            zwlr_screencopy_manager_v1::{self as manager, ZwlrScreencopyManagerV1},
        },
        wayland_server::{
            Client, DataInit, Dispatch, DisplayHandle, GlobalDispatch, New, Resource,
            protocol::{wl_buffer::WlBuffer, wl_shm},
        },
    },
    utils::{Logical, Physical, Rectangle, Size},
    wayland::shm::with_buffer_contents_mut,
};

use crate::state::Rune;

pub struct Frame {
    /// none when there was nothing to take a picture of
    region: Option<Rectangle<i32, Physical>>,
    cursor: bool,
    used: Mutex<bool>,
}

/// A picture that is wanted as soon as something changes.
pub struct Waiting {
    frame: ZwlrScreencopyFrameV1,
    buffer: WlBuffer,
}

/// Who gets to know that we have it.
type Who = fn(&Client) -> bool;

pub fn offer(dh: &DisplayHandle, who: Who) {
    dh.create_global::<Rune, ZwlrScreencopyManagerV1, _>(3, who);
}

impl GlobalDispatch<ZwlrScreencopyManagerV1, Who> for Rune {
    fn bind(
        _: &mut Self, _: &DisplayHandle, _: &Client, manager: New<ZwlrScreencopyManagerV1>, _: &Who,
        init: &mut DataInit<'_, Self>,
    ) {
        init.init(manager, ());
    }

    fn can_view(client: Client, who: &Who) -> bool {
        who(&client)
    }
}

impl Dispatch<ZwlrScreencopyManagerV1, ()> for Rune {
    fn request(
        state: &mut Self, _: &Client, _: &ZwlrScreencopyManagerV1, request: manager::Request, _: &(), _: &DisplayHandle,
        init: &mut DataInit<'_, Self>,
    ) {
        let screen = state.output.is_some().then(|| Rectangle::from_size(state.pixels()));
        let (new, region, cursor) = match request {
            manager::Request::CaptureOutput { frame, overlay_cursor, .. } => (frame, screen, overlay_cursor),
            manager::Request::CaptureOutputRegion { frame, overlay_cursor, x, y, width, height, .. } => {
                let asked = Rectangle::<i32, Logical>::new((x, y).into(), Size::from((width.max(0), height.max(0))));
                let asked = asked.to_f64().to_physical(state.zoom()).to_i32_round();
                (frame, screen.and_then(|s| s.intersection(asked)).filter(|r| !r.is_empty()), overlay_cursor)
            }
            _ => return,
        };
        let frame = init.init(new, Frame { region, cursor: cursor != 0, used: Mutex::new(false) });
        match region {
            Some(Rectangle { size, .. }) => {
                let (w, h) = (size.w as u32, size.h as u32);
                frame.buffer(wl_shm::Format::Xrgb8888, w, h, w * 4);
                if frame.version() >= 3 {
                    frame.buffer_done();
                }
            }
            None => frame.failed(),
        }
    }
}

impl Dispatch<ZwlrScreencopyFrameV1, Frame> for Rune {
    fn request(
        state: &mut Self, _: &Client, frame: &ZwlrScreencopyFrameV1, request: frame::Request, data: &Frame,
        _: &DisplayHandle, _: &mut DataInit<'_, Self>,
    ) {
        let (buffer, wait) = match request {
            frame::Request::Copy { buffer } => (buffer, false),
            frame::Request::CopyWithDamage { buffer } => (buffer, true),
            _ => return,
        };
        if std::mem::replace(&mut *data.used.lock().unwrap(), true) {
            frame.post_error(frame::Error::AlreadyUsed, "this frame was already copied");
            return;
        }
        if wait {
            state.copies.push(Waiting { frame: frame.clone(), buffer });
        } else {
            state.copy_to(frame, data, &buffer, false);
        }
    }

    fn destroyed(state: &mut Self, _: smithay::reexports::wayland_server::backend::ClientId, frame: &ZwlrScreencopyFrameV1, _: &Frame) {
        state.copies.retain(|w| w.frame != *frame);
    }
}

impl Rune {
    /// Hands out the pictures that were waiting for a change.
    pub fn finish_copies(&mut self) {
        for Waiting { frame, buffer } in std::mem::take(&mut self.copies) {
            if let Some(data) = frame.data::<Frame>() {
                self.copy_to(&frame, data, &buffer, true);
            }
        }
    }

    fn copy_to(&mut self, frame: &ZwlrScreencopyFrameV1, data: &Frame, buffer: &WlBuffer, with_damage: bool) {
        let Some(region) = data.region else { return };
        let (w, h) = (region.size.w as usize, region.size.h as usize);
        let fits = with_buffer_contents_mut(buffer, |_, len, b| {
            let end = b.offset as i64 + b.stride as i64 * b.height as i64;
            (b.width, b.height, b.stride) == (region.size.w, region.size.h, region.size.w * 4)
                && matches!(b.format, wl_shm::Format::Xrgb8888 | wl_shm::Format::Argb8888)
                && b.offset >= 0 && end <= len as i64
        });
        if !matches!(fits, Ok(true)) {
            frame.post_error(frame::Error::InvalidBuffer, "the buffer is not the kind that was offered");
            return;
        }
        // the screen may have changed size since the offer
        let picture = self.screenshot(data.cursor).ok().filter(|(size, _)| Rectangle::from_size(*size).contains_rect(region));
        let Some((size, pixels)) = picture else {
            frame.failed();
            return;
        };
        let copied = with_buffer_contents_mut(buffer, |ptr, _, b| {
            for row in 0..h {
                let from = ((region.loc.y as usize + row) * size.w as usize + region.loc.x as usize) * 4;
                let line = &pixels[from..from + w * 4];
                // SAFETY: the check above has shown the whole picture lies inside the pool
                unsafe {
                    let to = ptr.add(b.offset as usize + row * b.stride as usize);
                    std::ptr::copy_nonoverlapping(line.as_ptr(), to, line.len());
                }
            }
        });
        if copied.is_err() {
            frame.failed();
            return;
        }
        frame.flags(frame::Flags::empty());
        if with_damage {
            frame.damage(0, 0, w as u32, h as u32);
        }
        let now = self.time();
        frame.ready((now.as_secs() >> 32) as u32, now.as_secs() as u32, now.subsec_nanos());
    }
}
