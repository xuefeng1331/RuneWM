//! Runs in a window on another desktop.

use std::error::Error;

use smithay::{
    backend::{
        renderer::{damage::OutputDamageTracker, element::RenderElementStates, gles::GlesRenderer},
        winit::{self, WinitEvent, WinitGraphicsBackend},
    },
    reexports::{calloop::LoopHandle, winit::{dpi::LogicalSize, window::Window}},
    utils::{Physical, Rectangle, Size, Transform},
};
use tracing::error;

use crate::{render::{BACKGROUND, Elem}, state::Glyph, text::color};

pub struct Winit {
    pub graphics: WinitGraphicsBackend<GlesRenderer>,
    damage: OutputDamageTracker,
    size: Size<i32, Physical>,
    /// what the last draw changed
    changed: Vec<Rectangle<i32, Physical>>,
}

// GL's rows start at the bottom
fn tracker(size: Size<i32, Physical>) -> OutputDamageTracker {
    OutputDamageTracker::new(size, 1.0, Transform::Flipped180)
}

impl Winit {
    pub fn new(handle: &LoopHandle<'static, Glyph>) -> Result<(Self, Size<i32, Physical>), Box<dyn Error>> {
        let window = Window::default_attributes().with_title("glyphwm").with_inner_size(LogicalSize::new(1280, 800));
        let (graphics, events) = winit::init_from_attributes::<GlesRenderer>(window)?;
        graphics.window().set_cursor_visible(false);
        handle
            .insert_source(events, |event, _, state| match event {
                WinitEvent::Resized { size, .. } => {
                    state.set_screen("window", size, 60_000, (0, 0));
                    // the old frame may never be shown at all now
                    state.frame_done();
                    state.queue_redraw();
                }
                WinitEvent::Input(event) => state.input(event),
                WinitEvent::Redraw => state.frame_done(),
                WinitEvent::CloseRequested => state.running = false,
                WinitEvent::Focus(focused) => {
                    if !focused {
                        state.release_keys();
                    }
                }
            })
            .map_err(|err| err.error)?;
        let size = graphics.window_size();
        Ok((Self { graphics, damage: tracker(size), size, changed: Vec::new() }, size))
    }

    pub fn draw(&mut self, elements: &[Elem]) -> Option<(bool, RenderElementStates)> {
        let size = self.graphics.window_size();
        if size.w <= 0 || size.h <= 0 {
            return None;
        }
        if size != self.size {
            (self.size, self.damage) = (size, tracker(size));
        }
        let (renderer, mut target) = match self.graphics.bind() {
            Ok(bound) => bound,
            Err(err) => {
                error!("the window can't be drawn on: {err}");
                return None;
            }
        };
        // shortcut: age 0 draws the whole window each time, NVIDIA can't tell the age here; matters only if
        // window mode becomes more than a way to try things
        match self.damage.render_output(renderer, &mut target, 0, elements, color(BACKGROUND)) {
            Ok(result) => {
                self.changed = result.damage.cloned().unwrap_or_default();
                Some((!self.changed.is_empty(), result.states))
            }
            Err(err) => {
                error!("drawing failed: {err}");
                None
            }
        }
    }

    pub fn submit(&mut self) -> bool {
        if let Err(err) = self.graphics.submit(Some(&self.changed)) {
            error!("could not show the frame: {err}");
            return false;
        }
        // comes back as a Redraw event once the other desktop is ready for more
        self.graphics.window().request_redraw();
        true
    }
}
