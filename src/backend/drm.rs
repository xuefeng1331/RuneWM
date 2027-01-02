//! The real screen, straight from the kernel, with the keyboard and mouse next to it.

use std::{error::Error, io::ErrorKind, os::fd::{AsFd, AsRawFd}, path::Path, time::Duration};

use smithay::{
    backend::{
        allocator::{
            Fourcc,
            format::FormatSet,
            gbm::{GbmAllocator, GbmBufferFlags, GbmDevice},
        },
        drm::{
            DrmDevice, DrmDeviceFd, DrmDeviceNotifier, DrmError, DrmEvent, DrmEventTime, DrmNode, NodeType,
            compositor::{FrameError, FrameFlags, PrimaryPlaneElement},
            exporter::gbm::GbmFramebufferExporter,
            output::{DrmOutput, DrmOutputManager, DrmOutputRenderElements},
        },
        egl::{EGLContext, EGLDevice, EGLDisplay, context::ContextPriority},
        input::InputEvent,
        libinput::{LibinputInputBackend, LibinputSessionInterface},
        renderer::{ImportDma, element::RenderElementStates, gles::GlesRenderer},
        session::{Event as SessionEvent, Session, libseat::LibSeatSession},
        udev::{UdevBackend, UdevEvent, all_gpus, primary_gpu},
    },
    desktop::utils::OutputPresentationFeedback,
    input::keyboard::LedState,
    reexports::{
        calloop::LoopHandle,
        drm::control::{Device as _, Mode as DrmMode, ModeFlags, ModeTypeFlags, connector, crtc},
        input::{AccelProfile, ClickMethod, Device as InputDevice, DeviceCapability, Libinput, ScrollMethod, SendEventsMode},
        rustix::fs::OFlags,
        wayland_protocols::wp::presentation_time::server::wp_presentation_feedback::Kind,
    },
    output::OutputModeSource,
    utils::{Clock, DeviceFd, Monotonic, Physical, Size},
    wayland::presentation::Refresh,
};
use tracing::{error, info, warn};

use crate::{
    backend::Backend,
    config::{HoldScroll, Mouse, Pad, PadClick, PadScroll},
    display::{Mode, Screen, choose, inside, transform, turned},
    render::{BACKGROUND, Final},
    state::Rune,
    text::color,
};

type Allocator = GbmAllocator<DrmDeviceFd>;
type Exporter = GbmFramebufferExporter<DrmDeviceFd>;
type Feedback = Option<OutputPresentationFeedback>;

const FORMATS: [Fourcc; 4] = [Fourcc::Xrgb8888, Fourcc::Xbgr8888, Fourcc::Argb8888, Fourcc::Abgr8888];

pub struct Drm {
    // dropped top to bottom: the screen before the card it is on
    screen: Option<Lit>,
    /// what the monitor can do
    pub modes: Vec<Mode>,
    manager: DrmOutputManager<Allocator, Exporter, Feedback, DrmDeviceFd>,
    pub renderer: GlesRenderer,
    pub node: DrmNode,
    pub fd: DrmDeviceFd,
    session: LibSeatSession,
    keyboards: Vec<InputDevice>,
    mice: Vec<InputDevice>,
    /// The last frame didn't make it to the screen.
    failed: bool,
    /// Nothing of ours has been on the screen yet.
    fresh: bool,
    /// The kernel will say when the frame on its way here is shown.
    flying: Option<crtc::Handle>,
    /// It will also say so about frames of screens that are gone by then.
    owed: Vec<crtc::Handle>,
    /// so a problem that comes back every frame is logged once
    last_error: String,
    /// the laptop is closed, so nobody sees its own screen
    pub shut: bool,
}

/// The smallest is the one to use.
fn rank(name: &str, current: bool, shut: bool) -> (bool, bool) {
    (shut && inside(name), !current)
}

fn name(monitor: &connector::Info) -> String {
    format!("{}-{}", monitor.interface().as_str(), monitor.interface_id())
}

/// The monitor that is on.
struct Lit {
    connector: connector::Handle,
    name: String,
    mode: DrmMode,
    rotate: i32,
    output: DrmOutput<Allocator, Exporter, Feedback, DrmDeviceFd>,
    /// when it was turned on, or got back from another console
    since: Duration,
}

/// What the rest of the WM wants to know about a monitor.
pub struct Monitor {
    pub name: String,
    pub size: Size<i32, Physical>,
    pub refresh: i32,
    pub millimetres: (i32, i32),
}

/// The one the user wants, or the best there is.
fn pick_mode(modes: &[DrmMode], screen: &Screen) -> Option<DrmMode> {
    let whole = modes.iter().any(|m| !m.flags().contains(ModeFlags::INTERLACE));
    // half pictures only if there is nothing else
    let usable: Vec<_> = modes.iter().filter(|m| !whole || !m.flags().contains(ModeFlags::INTERLACE)).collect();
    choose(&usable.iter().map(|m| as_mode(m)).collect::<Vec<_>>(), screen).map(|i| *usable[i])
}

fn as_mode(mode: &DrmMode) -> Mode {
    let (w, h) = mode.size();
    Mode { size: (w as i32, h as i32), refresh: refresh(mode), wanted: mode.mode_type().contains(ModeTypeFlags::PREFERRED) }
}

/// In thousandths of a hertz.
fn refresh(mode: &DrmMode) -> i32 {
    smithay::output::Mode::from(*mode).refresh
}

/// Whether a cable with a monitor is in one of the card's sockets.
fn has_monitor(all: &Path, card: &Path) -> bool {
    let Some(card) = card.file_name().map(|n| format!("{}-", n.to_string_lossy())) else { return false };
    std::fs::read_dir(all).into_iter().flatten().flatten().any(|e| {
        e.file_name().to_string_lossy().starts_with(&card) && std::fs::read_to_string(e.path().join("status")).is_ok_and(|s| s.trim() == "connected")
    })
}

/// How many monitors on this card are on.
fn lit_monitors(all: &Path, card: &Path) -> usize {
    let Some(card) = card.file_name().map(|n| format!("{}-", n.to_string_lossy())) else { return 0 };
    std::fs::read_dir(all).into_iter().flatten().flatten().filter(|e| {
        e.file_name().to_string_lossy().starts_with(&card) && std::fs::read_to_string(e.path().join("enabled")).is_ok_and(|s| s.trim() == "enabled")
    }).count()
}

/// The desktop before may have left its pointer or a video on layers of their own, above everything we draw.
fn clear_layers(device: &DrmDevice) {
    let Ok(resources) = device.resource_handles() else { return };
    for crtc in resources.crtcs() {
        let Ok(planes) = device.planes(crtc) else { continue };
        for plane in planes.cursor.iter().chain(&planes.overlay).map(|p| p.handle) {
            let used = device.get_plane(plane).is_ok_and(|p| p.framebuffer().is_some());
            if used && let Err(err) = device.set_plane(plane, *crtc, None, 0, (0, 0, 0, 0), (0, 0, 0, 0)) {
                warn!("something of the desktop before stays on the screen: {err}");
            }
        }
    }
}

/// Whether we may change what the monitors show. The kernel says so to whoever asks about a program that doesn't exist, as libdrm does.
fn ours_now(card: &DeviceFd) -> bool {
    const AUTH_MAGIC: u64 = 0x4004_6411;
    let mut nobody = 0u32;
    // SAFETY: the kernel only reads this number
    let done = unsafe { libc::ioctl(card.as_fd().as_raw_fd(), AUTH_MAGIC as _, &raw mut nobody) };
    done == 0 || std::io::Error::last_os_error().raw_os_error() != Some(libc::EACCES)
}

/// Opens the card. Whoever opens it is asked only once whether it may be ours, so after a no it has to be given back and opened again.
fn take_card(session: &mut LibSeatSession, card: &Path, flags: OFlags) -> Result<(DrmDeviceFd, (DrmDevice, DrmDeviceNotifier)), Box<dyn Error>> {
    let raw = DeviceFd::from(session.open(card, flags)?);
    let fd = DrmDeviceFd::new(raw.clone());
    // The monitor goes on showing what it shows until we have something, or it would be black for a moment.
    // Only others have to go dark, as we use one.
    let others = lit_monitors(Path::new("/sys/class/drm"), card) > 1;
    // turning monitors off fails if the card isn't ours. When nothing is turned off, only asking tells
    let done = if ours_now(&raw) { DrmDevice::new(fd.clone(), others).map_err(Box::<dyn Error>::from) } else { Err("another program still has it".into()) };
    match done {
        Ok(device) => {
            if !others {
                clear_layers(&device.0);
            }
            Ok((fd, device))
        }
        Err(err) => {
            drop(fd);
            if let Ok(raw) = raw.try_into() {
                session.close(raw)?;
            }
            Err(err)
        }
    }
}

fn new_renderer(display: &EGLDisplay) -> Result<GlesRenderer, Box<dyn Error>> {
    // not every driver lets anybody go first
    let context = EGLContext::new_with_priority(display, ContextPriority::High).or_else(|_| EGLContext::new(display))?;
    // SAFETY: the context was made just now, and is only used on this thread
    Ok(unsafe { GlesRenderer::new(context)? })
}

impl Drm {
    pub fn new(handle: &LoopHandle<'static, Rune>) -> Result<Self, Box<dyn Error>> {
        let mut tries = 0;
        let (mut session, mut session_events) = loop {
            match LibSeatSession::new() {
                // seatd lets nobody in while the consoles are being switched
                Err(_) if tries < 5 => {
                    tries += 1;
                    std::thread::sleep(Duration::from_millis(200));
                }
                done => break done.map_err(|err| format!("can't take over the screen, is this a text console (Ctrl+Alt+F3)? {err}"))?,
            }
        };
        let seat = session.seat();

        let cards: Vec<_> = primary_gpu(&seat)?.into_iter().chain(all_gpus(&seat)?).filter(|path| DrmNode::from_path(path).is_ok()).collect();
        let card = match std::env::var_os("RUNEWM_CARD") {
            Some(own) => own.into(),
            // the one the PC started with, unless the monitor is on another
            None => cards.iter().find(|c| has_monitor(Path::new("/sys/class/drm"), c)).or(cards.first()).ok_or("there is no graphics card")?.clone(),
        };
        info!("using {}", card.display());
        session_events.wait_active(Duration::from_secs(10));
        let flags = OFlags::RDWR | OFlags::CLOEXEC | OFlags::NOCTTY | OFlags::NONBLOCK;
        let mut tries = 0;
        let (fd, (device, vblanks)) = loop {
            let done = take_card(&mut session, Path::new(&card), flags);
            match done {
                // the desktop before is still leaving or the consoles were switched, and the card belongs to somebody else for a moment
                Err(err) if tries < 20 => {
                    warn!("the graphics card isn't ready: {err}");
                    tries += 1;
                    std::thread::sleep(Duration::from_millis(100));
                    session_events.wait_active(Duration::from_secs(10));
                }
                done => break done?,
            }
        };
        let card_id = DrmNode::from_file(&fd)?.dev_id();
        let gbm = GbmDevice::new(fd.clone())?;

        // SAFETY: the display and context are made here and only used on this thread
        let display = unsafe { EGLDisplay::new(gbm.clone())? };
        let node = EGLDevice::device_for_display(&display)
            .and_then(|device| device.try_get_render_node())
            .ok()
            .flatten()
            .unwrap_or(DrmNode::from_file(&fd)?);
        let renderer = new_renderer(&display)?;
        let formats = renderer.egl_context().dmabuf_render_formats().clone();

        let manager = DrmOutputManager::new(
            device,
            GbmAllocator::new(gbm.clone(), GbmBufferFlags::RENDERING | GbmBufferFlags::SCANOUT),
            GbmFramebufferExporter::new(gbm.clone(), Some(node)),
            Some(gbm),
            FORMATS,
            formats,
        );

        handle.insert_source(vblanks, |event, meta, state| match event {
            DrmEvent::VBlank(crtc) => {
                let time = meta.as_ref().and_then(|m| match m.time {
                    DrmEventTime::Monotonic(time) if !time.is_zero() => Some(time),
                    _ => None,
                });
                let frame = state.frame_time();
                if let Backend::Drm(drm) = &mut state.backend
                    && drm.shown(crtc, time, meta.as_ref().map_or(0, |m| m.sequence), &state.clock, frame)
                {
                    let lost = drm.take_failed();
                    state.frame_done();
                    if lost {
                        state.queue_redraw();
                    }
                }
            }
            DrmEvent::Error(err) => error!("graphics card: {err}"),
        })?;

        let mut libinput = Libinput::new_with_udev::<LibinputSessionInterface<LibSeatSession>>(session.clone().into());
        libinput.udev_assign_seat(&seat).map_err(|()| "can't open the keyboard and mouse")?;
        handle.insert_source(LibinputInputBackend::new(libinput.clone()), |mut event, _, state| {
            if let Backend::Drm(drm) = &mut state.backend {
                match &mut event {
                    InputEvent::DeviceAdded { device } => {
                        if device.has_capability(DeviceCapability::Keyboard) {
                            device.led_update(state.keyboard.led_state().into());
                            drm.keyboards.push(device.clone());
                        }
                        if device.has_capability(DeviceCapability::Pointer) {
                            drm.mice.push(device.clone());
                            drm.set_mouse(&state.config.mouse);
                        }
                    }
                    InputEvent::DeviceRemoved { device } => {
                        drm.keyboards.retain(|k| k != device);
                        drm.mice.retain(|m| m != device);
                    }
                    _ => {}
                }
            }
            state.input(event);
        }).map_err(|err| err.error)?;

        handle.insert_source(session_events, move |event, (), state| match event {
            // another console is in front now
            SessionEvent::PauseSession => {
                info!("leaving the screen");
                libinput.suspend();
                state.release_keys();
                if let Backend::Drm(drm) = &mut state.backend {
                    drm.manager.pause();
                }
            }
            SessionEvent::ActivateSession => {
                info!("back on the screen");
                if libinput.resume().is_err() {
                    error!("can't open the keyboard and mouse again");
                }
                if let Backend::Drm(drm) = &mut state.backend
                    && let Err(err) = drm.manager.activate(false)
                {
                    error!("can't take the screen back: {err}");
                }
                state.back_on_screen();
            }
        }).map_err(|err| err.error)?;

        handle.insert_source(UdevBackend::new(&seat)?, move |event, _, state| match event {
            UdevEvent::Changed { device_id } if device_id == card_id => state.find_monitor(),
            UdevEvent::Removed { device_id } if device_id == card_id => {
                error!("the graphics card is gone");
                state.running = false;
            }
            // shortcut: one card, the one the PC started with; more would need copying between them
            _ => {}
        }).map_err(|err| err.error)?;

        Ok(Self {
            screen: None,
            modes: Vec::new(),
            manager,
            renderer,
            node,
            fd,
            session,
            keyboards: Vec::new(),
            mice: Vec::new(),
            failed: false,
            fresh: true,
            flying: None,
            owed: Vec::new(),
            last_error: String::new(),
            shut: false,
        })
    }

    fn complain(&mut self, what: &str, err: impl std::fmt::Display) {
        let text = format!("{what}: {err}");
        if text != self.last_error {
            error!("{text}");
            self.last_error = text;
        }
    }

    /// Finds a plugged in monitor and turns it on. The one in use stays while it is there and can be seen.
    pub fn find_monitor(&mut self, wish: &Screen) -> Option<Monitor> {
        if !self.manager.device().is_active() {
            return None;
        }
        let resources = match self.manager.device().resource_handles() {
            Ok(resources) => resources,
            Err(err) => {
                self.complain("can't list the monitors", err);
                return None;
            }
        };
        let current = self.screen.as_ref().map(|s| s.connector);
        let mut plugged: Vec<_> = resources
            .connectors()
            .iter()
            .filter_map(|c| self.manager.device().get_connector(*c, true).ok())
            .filter(|c| c.state() == connector::State::Connected)
            .collect();
        plugged.sort_by_key(|c| rank(&name(c), Some(c.handle()) == current, self.shut));

        for monitor in plugged {
            let Some(mode) = pick_mode(monitor.modes(), wish) else { continue };
            let name = name(&monitor);
            let known = self.screen.as_ref().is_some_and(|s| s.connector == monitor.handle() && s.mode == mode && s.rotate == wish.rotate);
            if !known && let Err(err) = self.turn_on(&monitor, mode, wish.rotate) {
                self.complain(&format!("can't use the monitor on {name}"), err);
                continue;
            }
            self.modes = monitor.modes().iter().map(as_mode).collect();
            let (w, h) = mode.size();
            let (mm_w, mm_h) = monitor.size().unwrap_or_default();
            if !known {
                info!("{name}: {w}x{h} at {} Hz", refresh(&mode) as f64 / 1000.0);
            }
            return Some(Monitor {
                name,
                size: turned((w as i32, h as i32), wish.rotate).into(),
                refresh: refresh(&mode),
                millimetres: turned((mm_w as i32, mm_h as i32), wish.rotate),
            });
        }
        if self.screen.take().is_some() {
            self.owed.extend(self.flying.take());
            info!("no monitor is plugged in");
            self.failed = true;
        }
        None
    }

    fn turn_on(&mut self, monitor: &connector::Info, mode: DrmMode, rotate: i32) -> Result<(), Box<dyn Error>> {
        self.screen = None;
        self.owed.extend(self.flying.take());
        let device = self.manager.device();
        let resources = device.resource_handles()?;
        // the one that drives it already, if there is one: changing it would make the monitor look for a signal again
        let crtc = monitor
            .current_encoder()
            .and_then(|e| device.get_encoder(e).ok()?.crtc())
            .into_iter()
            .chain(monitor.encoders().iter().filter_map(|e| device.get_encoder(*e).ok()).flat_map(|e| resources.filter_crtcs(e.possible_crtcs())))
            .next()
            .ok_or("nothing on the card can drive it")?;
        let mut planes = device.planes(&crtc)?;
        // overlay planes are trouble on NVIDIA, and there is nothing here to put on them
        planes.overlay.clear();
        let size = (mode.size().0 as i32, mode.size().1 as i32).into();
        let output = self.manager.initialize_output::<_, Final>(
            crtc,
            mode,
            &[monitor.handle()],
            OutputModeSource::Static { size, scale: 1.0.into(), transform: transform(rotate) },
            Some(planes),
            &mut self.renderer,
            &DrmOutputRenderElements::default(),
        )?;
        self.screen = Some(Lit { connector: monitor.handle(), name: name(monitor), mode, rotate, output, since: Clock::<Monotonic>::new().now().into() });
        self.failed = true;
        Ok(())
    }

    /// Formats a full-screen app can hand to the monitor directly.
    pub fn screen_formats(&self) -> Option<FormatSet> {
        let usable = self.renderer.dmabuf_formats();
        self.screen.as_ref().map(|screen| {
            screen.output.with_compositor(|c| c.surface().plane_info().formats.iter().filter(|f| usable.contains(f)).copied().collect())
        })
    }

    pub fn draw(&mut self, elements: &[Final]) -> Option<(bool, RenderElementStates)> {
        if !self.manager.device().is_active() {
            return None;
        }
        let screen = self.screen.as_mut()?;
        let flags = FrameFlags::ALLOW_PRIMARY_PLANE_SCANOUT | FrameFlags::ALLOW_CURSOR_PLANE_SCANOUT;
        match screen.output.render_frame(&mut self.renderer, elements, color(BACKGROUND), flags) {
            Ok(frame) => {
                if frame.needs_sync()
                    && let PrimaryPlaneElement::Swapchain(element) = &frame.primary_element
                    && let Err(err) = element.sync.wait()
                {
                    warn!("could not wait for the GPU: {err}");
                }
                Some((!frame.is_empty, frame.states))
            }
            Err(err) => {
                self.complain("drawing failed", err);
                self.forget_frames();
                Some((false, RenderElementStates::default()))
            }
        }
    }

    /// Sends the frame off. False when the screen didn't take it.
    pub fn submit(&mut self, feedback: OutputPresentationFeedback) -> bool {
        let Some(screen) = &mut self.screen else { return false };
        match screen.output.queue_frame(Some(feedback)) {
            Ok(()) => {
                self.last_error.clear();
                self.fresh = false;
                self.flying = Some(screen.output.crtc());
                true
            }
            Err(err) => {
                let why = if let FrameError::DrmError(DrmError::Access(err)) = &err { Some(err.source.kind()) } else { None };
                // the kernel gives the screen to another console a moment before we hear of it
                let taken = why == Some(ErrorKind::PermissionDenied);
                // the frame from before the sleep is still on its way after all
                let busy = why == Some(ErrorKind::ResourceBusy) && Duration::from(Clock::<Monotonic>::new().now()) < screen.since + Duration::from_secs(1);
                if !taken && !busy {
                    self.complain("the screen didn't take the frame", err);
                    // what the one before left doesn't go together with ours, so everything off once, and again
                    if std::mem::take(&mut self.fresh)
                        && let Err(err) = self.manager.device_mut().reset_state()
                    {
                        warn!("could not reset the card: {err}");
                    }
                }
                self.forget_frames();
                false
            }
        }
    }

    /// Start over with a whole new picture.
    pub fn forget_frames(&mut self) {
        self.failed = true;
        if let Some(screen) = &self.screen {
            screen.output.with_compositor(|c| {
                c.reset_buffers();
                if let Err(err) = c.reset_state() {
                    warn!("could not reset the screen: {err}");
                }
            });
        }
    }

    /// What was on its way to the screen may never arrive, and nobody knows what is on it. False if it isn't ours now.
    pub fn start_over(&mut self) -> bool {
        if !self.manager.device().is_active() {
            return false;
        }
        if let Some(screen) = &mut self.screen {
            let _ = screen.output.frame_submitted();
            screen.since = Clock::<Monotonic>::new().now().into();
        }
        self.forget_frames();
        true
    }

    /// The card was reset, and everything on it is gone.
    pub fn renew(&mut self) -> Result<(), Box<dyn Error>> {
        let display = self.renderer.egl_context().display().clone();
        self.renderer = new_renderer(&display)?;
        self.forget_frames();
        Ok(())
    }

    /// The next frame turns it on again.
    pub fn blank(&mut self) {
        if let Some(screen) = &self.screen
            && let Err(err) = screen.output.with_compositor(|c| c.clear())
        {
            warn!("the monitor stays on: {err}");
        }
    }

    /// The monitor in use.
    pub fn name(&self) -> &str {
        self.screen.as_ref().map_or("", |s| &s.name)
    }

    pub fn take_failed(&mut self) -> bool {
        std::mem::take(&mut self.failed)
    }

    /// The monitor started showing a frame. False if that wasn't ours.
    fn shown(&mut self, crtc: crtc::Handle, time: Option<Duration>, count: u32, clock: &Clock<Monotonic>, frame: Duration) -> bool {
        // The last frame of the screen before this one, which the kernel tells us about later. The time alone doesn't say so:
        // the first frame after a switch comes with the time of the last one before it.
        let old = self.screen.as_ref().is_none_or(|s| time.is_none_or(|time| time < s.since));
        if old && let Some(at) = self.owed.iter().position(|c| *c == crtc) {
            self.owed.swap_remove(at);
            return false;
        }
        let Some(screen) = self.screen.as_ref().filter(|s| s.output.crtc() == crtc) else { return false };
        self.flying = None;
        match screen.output.frame_submitted() {
            Ok(feedback) => {
                if let Some(mut feedback) = feedback.flatten() {
                    let (time, exact) = match time {
                        Some(time) => (time.into(), Kind::Vsync | Kind::HwClock | Kind::HwCompletion),
                        None => (clock.now(), Kind::Vsync),
                    };
                    feedback.presented(time, Refresh::fixed(frame), count as u64, exact);
                }
            }
            Err(err) => {
                self.complain("the screen lost a frame", err);
                self.forget_frames();
            }
        }
        true
    }

    pub fn set_leds(&mut self, leds: LedState) {
        for keyboard in &mut self.keyboards {
            keyboard.led_update(leds.into());
        }
    }

    pub fn set_mouse(&mut self, mouse: &Mouse) {
        let profile = if mouse.accel { AccelProfile::Adaptive } else { AccelProfile::Flat };
        for device in &mut self.mice {
            // not every device can do all of it, and that's fine
            let pad = device.config_tap_finger_count() > 0;
            if pad {
                let _ = device.config_accel_set_speed(mouse.pad_speed as f64);
                let _ = device.config_scroll_set_natural_scroll_enabled(mouse.pad_natural);
                let _ = device.config_tap_set_enabled(mouse.tap);
                let _ = device.config_tap_set_drag_enabled(mouse.pad_drag);
                let _ = device.config_tap_set_drag_lock_enabled(mouse.pad_lock);
                let _ = device.config_dwt_set_enabled(mouse.rests);
                let click = match mouse.pad_click {
                    PadClick::Usual => device.config_click_default_method(),
                    PadClick::Areas => Some(ClickMethod::ButtonAreas),
                    PadClick::Fingers => Some(ClickMethod::Clickfinger),
                };
                if let Some(click) = click {
                    let _ = device.config_click_set_method(click);
                }
                let _ = device.config_scroll_set_method(if mouse.pad_edge == PadScroll::Edge { ScrollMethod::Edge } else { ScrollMethod::TwoFinger });
                let _ = device.config_send_events_set_mode(match mouse.pad {
                    Pad::On => SendEventsMode::ENABLED,
                    Pad::Off => SendEventsMode::DISABLED,
                    Pad::Alone => SendEventsMode::DISABLED_ON_EXTERNAL_MOUSE,
                });
            } else {
                let _ = device.config_accel_set_profile(profile);
                let _ = device.config_accel_set_speed(mouse.speed as f64);
                let _ = device.config_scroll_set_natural_scroll_enabled(mouse.natural);
                let _ = device.config_middle_emulation_set_enabled(mouse.both);
                let button = match mouse.hold { HoldScroll::Middle => Some(0x112), HoldScroll::Back => Some(0x113), HoldScroll::Forward => Some(0x114), HoldScroll::Off => None };
                let method = if button.is_some() { Some(ScrollMethod::OnButtonDown) } else { device.config_scroll_default_method() };
                if let Some(button) = button.or(Some(device.config_scroll_default_button()).filter(|b| *b != 0)) {
                    let _ = device.config_scroll_set_button(button);
                }
                let _ = device.config_scroll_set_method(method.unwrap_or(ScrollMethod::NoScroll));
            }
            let _ = device.config_left_handed_set(mouse.left_handed);
        }
    }

    /// Whoever opens a card while nobody has the right to the screen gets it, and then we can't have it back. Inside Xwayland, Mesa does that
    /// if there is no render node. So there it has to wait until the right is ours.
    pub fn xwayland_may_start(&self) -> bool {
        // the same question as drmIsMaster in libdrm: 0 is never a good number, but without the right the kernel doesn't even look at it
        const AUTH_MAGIC: u64 = 0x4004_6411;
        // SAFETY: the kernel only reads this number
        let asked = || unsafe { libc::ioctl(self.fd.as_fd().as_raw_fd(), AUTH_MAGIC, &0u32) };
        self.node.ty() == NodeType::Render || asked() == 0 || std::io::Error::last_os_error().raw_os_error() != Some(libc::EACCES)
    }

    /// Goes to another console, and the monitor keeps our last picture until somebody else has one.
    pub fn leave_picture(&mut self, vt: i32) {
        // somebody else is in front, and doesn't have to notice
        if !self.session.is_active() {
            return;
        }
        let Some(screen) = &self.screen else { return };
        let shown = self.manager.device().get_crtc(screen.output.crtc()).ok().and_then(|c| c.framebuffer());
        if let Some(picture) = shown {
            // struct drm_mode_closefb: its number, and room that isn't used
            let mut close = [u32::from(picture), 0];
            const CLOSE: u64 = 0xC008_64D0;
            // SAFETY: the kernel reads these two numbers. Old kernels don't know it, and then it is black for a moment as it used to be
            if unsafe { libc::ioctl(self.fd.as_fd().as_raw_fd(), CLOSE as _, close.as_mut_ptr()) } < 0 {
                info!("the picture goes with us: {}", std::io::Error::last_os_error());
            }
        }
        // from then on nothing here touches the monitor anymore
        self.change_vt(vt);
        for _ in 0..100 {
            if std::fs::read_to_string("/sys/class/tty/tty0/active").is_ok_and(|front| front.trim() == format!("tty{vt}")) {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        // so nothing is put back as it was before us
        self.manager.pause();
    }

    pub fn change_vt(&mut self, vt: i32) {
        if let Err(err) = self.session.change_vt(vt) {
            warn!("could not switch to console {vt}: {err}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_card_with_the_monitor() {
        let dir = std::env::temp_dir().join(format!("runewm-cards-{}", std::process::id()));
        for (socket, status) in [("card0-HDMI-A-1", "disconnected"), ("card1-DP-1", "connected"), ("card10-DP-1", "disconnected")] {
            std::fs::create_dir_all(dir.join(socket)).unwrap();
            std::fs::write(dir.join(socket).join("status"), format!("{status}\n")).unwrap();
        }
        let on = |card: &str| has_monitor(&dir, Path::new(card));
        assert_eq!((on("/dev/dri/card0"), on("/dev/dri/card1"), on("/dev/dri/card10"), on("/")), (false, true, false, false));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn which_monitor() {
        let best = |current: &str, shut| ["DP-1", "eDP-1", "HDMI-A-1"].into_iter().min_by_key(|name| rank(name, *name == current, shut)).unwrap();
        assert_eq!((best("", false), best("eDP-1", false), best("HDMI-A-1", false)), ("DP-1", "eDP-1", "HDMI-A-1"));
        // the screen of a closed laptop is the last one to take
        assert_eq!((best("eDP-1", true), best("HDMI-A-1", true)), ("DP-1", "HDMI-A-1"));
    }
}
