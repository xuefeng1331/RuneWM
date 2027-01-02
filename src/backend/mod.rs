//! Where the picture goes: nowhere (tests), a window, or the real screen.

pub mod drm;
pub mod headless;
pub mod winit;

use std::time::Duration;

use smithay::{
    backend::{
        drm::DrmDeviceFd,
        egl::EGLDevice,
        renderer::{
            ImportDma, ImportMemWl,
            element::RenderElementStates,
            gles::GlesRenderer,
        },
    },
    desktop::utils::OutputPresentationFeedback,
    input::keyboard::LedState,
    output::{Mode, Output, PhysicalProperties, Scale, Subpixel},
    reexports::wayland_protocols::wp::{
        linux_dmabuf::zv1::server::zwp_linux_dmabuf_feedback_v1::TrancheFlags,
        presentation_time::server::wp_presentation_feedback::Kind,
    },
    utils::{Clock, Monotonic, Physical, Size},
    wayland::{
        dmabuf::DmabufFeedbackBuilder,
        drm_syncobj::{DrmSyncobjState, supports_syncobj_eventfd},
        presentation::Refresh,
    },
};
use tracing::warn;

use crate::{config::Mouse, render::Final, state::Rune};

pub enum Backend {
    /// taken out of the state while it draws
    Busy,
    Headless(Box<headless::Headless>),
    Winit(Box<winit::Winit>),
    Drm(Box<drm::Drm>),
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
            Self::Drm(b) => Some(&mut b.renderer),
        }
    }

    /// Draws a frame. Tells whether anything changed; nothing at all when there is no screen to draw on.
    pub fn draw(&mut self, elements: &[Final]) -> Option<(bool, RenderElementStates)> {
        match self {
            Self::Busy => None,
            Self::Headless(b) => b.draw(elements),
            Self::Winit(b) => b.draw(elements),
            Self::Drm(b) => b.draw(elements),
        }
    }

    /// Sends the drawn frame out. True when the screen will call `frame_done` itself.
    pub fn submit(&mut self, mut feedback: OutputPresentationFeedback, clock: &Clock<Monotonic>, frame: Duration) -> bool {
        let shown = match self {
            Self::Busy => return false,
            Self::Headless(_) => false,
            Self::Winit(b) => b.submit(),
            Self::Drm(b) => return b.submit(feedback),
        };
        feedback.presented(clock.now(), Refresh::fixed(frame), 0, Kind::Vsync);
        shown
    }

    /// Whether the last frame got lost, so it has to be drawn again.
    pub fn take_failed(&mut self) -> bool {
        if let Self::Drm(b) = self { b.take_failed() } else { false }
    }

    pub fn set_mouse(&mut self, mouse: &Mouse) {
        if let Self::Drm(b) = self {
            b.set_mouse(mouse);
        }
    }

    /// Turns the monitor off until `wake`.
    pub fn blank(&mut self) {
        if let Self::Drm(b) = self {
            b.blank();
        }
    }

    /// A new renderer, as nothing of the old one works anymore.
    pub fn renew(&mut self, size: Size<i32, Physical>) -> Result<(), Box<dyn std::error::Error>> {
        match self {
            Self::Headless(b) => b.renew(size),
            Self::Drm(b) => b.renew(),
            Self::Busy | Self::Winit(_) => Err("not in a window".into()),
        }
    }

    pub fn wake(&mut self) {
        if let Self::Drm(b) = self {
            b.forget_frames();
        }
    }

    pub fn set_leds(&mut self, leds: LedState) {
        if let Self::Drm(b) = self {
            b.set_leds(leds);
        }
    }

    pub fn change_vt(&mut self, vt: i32) {
        if let Self::Drm(b) = self {
            b.change_vt(vt);
        }
    }

    /// The card, for apps that say themselves when the GPU is done with a picture.
    pub fn card(&self) -> Option<DrmDeviceFd> {
        match self {
            Self::Drm(b) => Some(b.fd.clone()),
            Self::Headless(b) => b.fd.clone(),
            _ => None,
        }
    }
}

impl Rune {
    /// Adds the monitor, or gives it a new size.
    pub fn set_screen(&mut self, name: &str, size: Size<i32, Physical>, refresh: i32, millimetres: (i32, i32)) {
        let mode = Mode { size, refresh };
        if self.output.is_none() {
            let zoom = self.zoom();
            self.pointer.set_location((size.w as f64 / 2.0 / zoom, size.h as f64 / 2.0 / zoom).into());
        }
        let output = self.output.get_or_insert_with(|| {
            let physical = PhysicalProperties {
                size: millimetres.into(), subpixel: Subpixel::Unknown, make: "RuneWM".into(), model: name.into(),
            };
            let output = Output::new(name.into(), physical);
            output.create_global::<Rune>(&self.dh);
            output
        });
        let scale = self.config.screen.scale as f64;
        let scale = if scale == 1.0 { Scale::Integer(1) } else { Scale::Fractional(scale) };
        output.change_current_state(Some(mode), None, Some(scale), Some((0, 0).into()));
        output.set_preferred(mode);
        self.space.map_output(output, (0, 0));
        smithay::desktop::layer_map_for_output(output).arrange();
        self.pointer.set_location(self.clamp_to_output(self.pointer.current_location()));
        self.resize_lock();
        self.dress_x11();
        self.wm.jump = true;
        self.load_paper();
        self.refit();
        self.arrange();
    }

    /// Looks which monitor is plugged in. Without one everything stays as it was, just unseen.
    pub fn find_monitor(&mut self) {
        let Backend::Drm(drm) = &mut self.backend else { return };
        let before = drm.name().to_string();
        let found = drm.find_monitor(&self.config.screen);
        if drm.take_failed() {
            // the frame on its way to the old one won't arrive
            self.frame_done();
        }
        if let Some(m) = found {
            self.set_screen(&m.name, m.size, m.refresh, m.millimetres);
            self.queue_redraw();
            if before != m.name {
                // the one before may have been off
                self.touched();
            }
        }
    }

    /// After another console or sleep.
    pub fn back_on_screen(&mut self) {
        if let Backend::Drm(drm) = &mut self.backend
            && drm.start_over()
        {
            self.find_monitor();
        }
        if self.x11.waits {
            self.start_xwayland();
        }
        self.touched();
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
            Ok(Some(node)) => {
                let mut builder = DmabufFeedbackBuilder::new(node.dev_id(), formats.clone());
                // so a full-screen game can go to the monitor without being copied first
                if let Backend::Drm(drm) = &self.backend
                    && let Some(direct) = drm.screen_formats()
                {
                    builder = builder.add_preference_tranche(node.dev_id(), Some(TrancheFlags::Scanout), direct);
                }
                builder.build().ok()
            }
            _ => None,
        };
        if let Some(card) = self.backend.card().filter(supports_syncobj_eventfd) {
            self.proto.syncobj = Some(DrmSyncobjState::new::<Rune>(&dh, card));
        }
        self.proto.dmabuf_global = Some(match feedback {
            Some(feedback) => self.proto.dmabuf.create_global_with_default_feedback::<Rune>(&dh, &feedback),
            None => {
                warn!("the GPU has no render node, using the older dmabuf protocol");
                self.proto.dmabuf.create_global::<Rune>(&dh, formats)
            }
        });
    }
}
