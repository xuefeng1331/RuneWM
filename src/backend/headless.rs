//! Draws into a texture nobody sees. Used by the tests, through `glyphwm msg`.

use std::{error::Error, fs::OpenOptions, os::fd::OwnedFd};

use smithay::{
    backend::{
        allocator::{Fourcc, gbm::GbmDevice},
        drm::DrmDeviceFd,
        egl::{EGLContext, EGLDisplay},
        renderer::{
            Bind, Offscreen,
            damage::OutputDamageTracker,
            element::RenderElementStates,
            gles::{GlesRenderer, GlesTexture},
        },
    },
    utils::{DeviceFd, Physical, Size, Transform},
};
use tracing::error;

use crate::{render::{BACKGROUND, Elem}, text::color};

pub struct Headless {
    pub renderer: GlesRenderer,
    pub fd: DrmDeviceFd,
    target: GlesTexture,
    damage: OutputDamageTracker,
}

impl Headless {
    pub fn new(size: Size<i32, Physical>) -> Result<Self, Box<dyn Error>> {
        let node = std::fs::read_dir("/dev/dri")?
            .filter_map(|entry| Some(entry.ok()?.path()))
            .find(|path| path.file_name().is_some_and(|n| n.to_string_lossy().starts_with("renderD")))
            .ok_or("there is no GPU render node in /dev/dri")?;
        let card = OpenOptions::new().read(true).write(true).open(node)?;
        let fd = DrmDeviceFd::new(DeviceFd::from(OwnedFd::from(card)));
        let gbm = GbmDevice::new(fd.clone())?;
        // SAFETY: the display and context are made here and only used on this thread
        let mut renderer = unsafe { GlesRenderer::new(EGLContext::new(&EGLDisplay::new(gbm)?)?)? };
        let buffer = size.to_logical(1).to_buffer(1, Transform::Normal);
        let target = renderer.create_buffer(Fourcc::Xrgb8888, buffer)?;
        Ok(Self { renderer, fd, target, damage: OutputDamageTracker::new(size, 1.0, Transform::Normal) })
    }

    pub fn draw(&mut self, elements: &[Elem]) -> Option<(bool, RenderElementStates)> {
        let mut target = self.renderer.bind(&mut self.target).ok()?;
        match self.damage.render_output(&mut self.renderer, &mut target, 1, elements, color(BACKGROUND)) {
            Ok(result) => Some((result.damage.is_some(), result.states)),
            Err(err) => {
                error!("drawing failed: {err}");
                None
            }
        }
    }
}
