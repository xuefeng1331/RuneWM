//! Draws into a texture nobody sees. Used by the tests, through `runewm msg`.

use std::{error::Error, fs::OpenOptions, os::fd::OwnedFd};

use smithay::{
    backend::{
        allocator::{Fourcc, gbm::GbmDevice},
        drm::DrmDeviceFd,
        egl::{EGLContext, EGLDevice, EGLDisplay},
        renderer::{
            Bind, ExportMem, Offscreen, Texture,
            damage::OutputDamageTracker,
            element::RenderElementStates,
            gles::{GlesRenderer, GlesTexture},
        },
    },
    utils::{DeviceFd, Physical, Rectangle, Size, Transform},
};
use tracing::error;

use crate::{display::Mode, render::{BACKGROUND, Final}, text::color};

pub struct Headless {
    pub renderer: GlesRenderer,
    pub fd: Option<DrmDeviceFd>,
    target: GlesTexture,
    damage: OutputDamageTracker,
}

impl Headless {
    pub fn new(size: Size<i32, Physical>) -> Result<Self, Box<dyn Error>> {
        let buffer = size.to_logical(1).to_buffer(1, Transform::Normal);
        let finish = |mut renderer: GlesRenderer, fd| {
            let target = renderer.create_buffer(Fourcc::Xrgb8888, buffer)?;
            Ok(Self { renderer, fd, target, damage: OutputDamageTracker::new(size, 1.0, Transform::Normal) })
        };
        // Mesa without a card: what Intel and AMD cards also run on, for tests on a PC that has neither
        if std::env::var_os("RUNEWM_SOFTWARE").is_some() {
            let device = EGLDevice::enumerate()?.find(EGLDevice::is_software).ok_or("Mesa can't draw without a card here")?;
            // SAFETY: the display and context are made here and only used on this thread
            return finish(unsafe { GlesRenderer::new(EGLContext::new(&EGLDisplay::new(device)?)?)? }, None);
        }
        let node = std::fs::read_dir("/dev/dri")?
            .filter_map(|entry| Some(entry.ok()?.path()))
            .find(|path| path.file_name().is_some_and(|n| n.to_string_lossy().starts_with("renderD")))
            .ok_or("there is no GPU render node in /dev/dri")?;
        let card = OpenOptions::new().read(true).write(true).open(node)?;
        let fd = DrmDeviceFd::new(DeviceFd::from(OwnedFd::from(card)));
        let gbm = GbmDevice::new(fd.clone())?;
        // SAFETY: the display and context are made here and only used on this thread
        finish(unsafe { GlesRenderer::new(EGLContext::new(&EGLDisplay::new(gbm)?)?)? }, Some(fd))
    }

    /// As if the card had been reset.
    pub fn renew(&mut self, size: Size<i32, Physical>) -> Result<(), Box<dyn Error>> {
        let display = self.renderer.egl_context().display().clone();
        // SAFETY: the context is made here and only used on this thread
        self.renderer = unsafe { GlesRenderer::new(EGLContext::new(&display)?)? };
        self.resize(size)
    }

    /// Made up, so there is something to choose from.
    pub fn modes(&self) -> Vec<Mode> {
        [(1920, 1080, 100_000), (1920, 1080, 60_000), (1280, 720, 60_000)].into_iter()
            .map(|(w, h, refresh)| Mode { size: (w, h), refresh, wanted: w == 1920 }).collect()
    }

    pub fn resize(&mut self, size: Size<i32, Physical>) -> Result<(), Box<dyn Error>> {
        self.target = self.renderer.create_buffer(Fourcc::Xrgb8888, size.to_logical(1).to_buffer(1, Transform::Normal))?;
        self.damage = OutputDamageTracker::new(size, 1.0, Transform::Normal);
        Ok(())
    }

    /// What a monitor would show now, put together from all the changes since the start.
    pub fn shown(&mut self) -> Result<Vec<u8>, Box<dyn Error>> {
        let all = Rectangle::from_size(self.target.size());
        let target = self.renderer.bind(&mut self.target)?;
        let mapping = self.renderer.copy_framebuffer(&target, all, Fourcc::Xrgb8888)?;
        Ok(self.renderer.map_texture(&mapping)?.to_vec())
    }

    pub fn draw(&mut self, elements: &[Final]) -> Option<(bool, RenderElementStates)> {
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
