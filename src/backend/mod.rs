//! Where the picture goes: nowhere (tests), a window, or the real screen.

pub mod headless;
pub mod winit;

use std::time::Duration;

use smithay::{
    backend::{
        egl::EGLDevice,
        renderer::{
            ImportDma, ImportMemWl,
            element::RenderElementStates,
            gles::GlesRenderer,
        },
    },
    desktop::utils::OutputPresentationFeedback,
    input::keyboard::LedState,
    output::{Mode, Output, PhysicalProperties, Subpixel},
    reexports::wayland_protocols::wp::presentation_time::server::wp_presentation_feedback::Kind,
    utils::{Clock, Monotonic, Physical, Size},
    wayland::{dmabuf::DmabufFeedbackBuilder, presentation::Refresh},
};
use tracing::warn;

use crate::{render::Elem, state::Glyph};

pub enum Backend {
    /// taken out of the state while it draws
    Busy,
    Headless(Box<headless::Headless>),
    Winit(Box<winit::Winit>),
}

impl Backend {
    pub fn seat_name(&self) -> &str {
        "seat0"
    }

    /// Runs inside another desktop, which keeps Super for itself.
    pub fn is_window(&self) -> bool {
        matches!(self, Self::Winit(_))
    }

    pub fn renderer(&mut self) -> Option<&mut GlesRenderer> {
        match self {
            Self::Busy => None,
            Self::Headless(b) => Some(&mut b.renderer),
            Self::Winit(b) => Some(b.graphics.renderer()),
        }
    }

    /// Draws a frame. Tells whether anything changed; nothing at all when there is no screen to draw on.
    pub fn draw(&mut self, elements: &[Elem]) -> Option<(bool, RenderElementStates)> {
        match self {
            Self::Busy => None,
            Self::Headless(b) => b.draw(elements),
            Self::Winit(b) => b.draw(elements),
        }
    }

    /// Sends the drawn frame out. True when the screen will call `frame_done` itself.
    pub fn submit(&mut self, mut feedback: OutputPresentationFeedback, clock: &Clock<Monotonic>, frame: Duration) -> bool {
        let shown = match self {
            Self::Busy => return false,
            Self::Headless(_) => false,
            Self::Winit(b) => b.submit(),
        };
        feedback.presented(clock.now(), Refresh::fixed(frame), 0, Kind::Vsync);
        shown
    }

    pub fn set_leds(&mut self, _: LedState) {}

    pub fn change_vt(&mut self, _: i32) {}
}

impl Glyph {
    /// Adds the monitor, or gives it a new size.
    pub fn set_screen(&mut self, name: &str, size: Size<i32, Physical>, refresh: i32) {
        let mode = Mode { size, refresh };
        if self.output.is_none() {
            self.pointer.set_location((size.w as f64 / 2.0, size.h as f64 / 2.0).into());
        }
        let output = self.output.get_or_insert_with(|| {
            let physical = PhysicalProperties {
                size: (0, 0).into(), subpixel: Subpixel::Unknown, make: "glyphwm".into(), model: name.into(),
            };
            let output = Output::new(name.into(), physical);
            output.create_global::<Glyph>(&self.dh);
            output
        });
        output.change_current_state(Some(mode), None, None, Some((0, 0).into()));
        output.set_preferred(mode);
        self.space.map_output(output, (0, 0));
        smithay::desktop::layer_map_for_output(output).arrange();
        self.pointer.set_location(self.clamp_to_output(self.pointer.current_location()));
        self.resize_lock();
        self.dress_x11();
        self.arrange();
    }

    /// Tells apps which picture formats the GPU takes.
    pub fn offer_formats(&mut self) {
        let dh = self.dh.clone();
        let Some(renderer) = self.backend.renderer() else { return };
        self.proto.shm.update_formats(renderer.shm_formats());
        let formats = renderer.dmabuf_formats();
        let node = EGLDevice::device_for_display(renderer.egl_context().display())
            .and_then(|device| device.try_get_render_node());
        let feedback = match node {
            Ok(Some(node)) => DmabufFeedbackBuilder::new(node.dev_id(), formats.clone()).build().ok(),
            _ => None,
        };
        self.proto.dmabuf_global = Some(match feedback {
            Some(feedback) => self.proto.dmabuf.create_global_with_default_feedback::<Glyph>(&dh, &feedback),
            None => {
                warn!("the GPU has no render node, using the older dmabuf protocol");
                self.proto.dmabuf.create_global::<Glyph>(&dh, formats)
            }
        });
    }
}
