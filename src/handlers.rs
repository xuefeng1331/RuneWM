//! Answers to what apps ask for over Wayland. Window decisions live in `shell.rs`.

use std::{borrow::Cow, os::unix::io::OwnedFd, sync::Arc};

use smithay::{
    backend::{allocator::dmabuf::Dmabuf, input::KeyState, input::TabletToolDescriptor, renderer::ImportDma},
    delegate_compositor, delegate_cursor_shape, delegate_data_control, delegate_data_device, delegate_dmabuf,
    delegate_drm_syncobj, delegate_fractional_scale, delegate_input_method_manager, delegate_kde_decoration,
    delegate_layer_shell, delegate_output, delegate_pointer_constraints, delegate_pointer_gestures,
    delegate_presentation, delegate_primary_selection, delegate_relative_pointer, delegate_seat, delegate_security_context, delegate_shm,
    delegate_single_pixel_buffer, delegate_text_input_manager, delegate_viewporter, delegate_virtual_keyboard_manager,
    delegate_idle_inhibit, delegate_idle_notify, delegate_xdg_activation, delegate_xdg_decoration, delegate_xdg_dialog, delegate_xdg_foreign, delegate_xdg_shell,
    desktop::{
        LayerSurface, PopupKeyboardGrab, PopupKind, PopupManager, PopupPointerGrab, PopupUngrabStrategy, Window,
        WindowSurface, WindowSurfaceType, find_popup_root_surface, get_popup_toplevel_coords, layer_map_for_output,
    },
    input::{
        Seat, SeatHandler, SeatState,
        keyboard::{KeyboardTarget, KeysymHandle, LedState, ModifiersState},
        pointer::{CursorImageStatus, CursorImageSurfaceData, Focus, PointerHandle},
    },
    output::Output,
    reexports::{
        calloop::Interest,
        wayland_protocols::xdg::{
            decoration::zv1::server::zxdg_toplevel_decoration_v1::Mode as DecorationMode, shell::server::xdg_toplevel,
        },
        wayland_protocols_misc::server_decoration::server::org_kde_kwin_server_decoration::{
            Mode as KdeMode, OrgKdeKwinServerDecoration,
        },
        wayland_server::{
            Client, Resource, WEnum,
            protocol::{
                wl_buffer::WlBuffer, wl_data_source::WlDataSource, wl_output::WlOutput, wl_seat::WlSeat,
                wl_surface::WlSurface,
            },
        },
    },
    utils::{IsAlive, Logical, Point, Rectangle, Serial},
    wayland::{
        buffer::BufferHandler,
        compositor::{
            BufferAssignment, CompositorClientState, CompositorHandler, CompositorState, SurfaceAttributes,
            SurfaceData, add_blocker, add_pre_commit_hook, get_parent, is_sync_subsurface, with_states,
        },
        dmabuf::{DmabufGlobal, DmabufHandler, DmabufState, ImportNotifier, get_dmabuf},
        drm_syncobj::{DrmSyncobjCachedState, DrmSyncobjHandler, DrmSyncobjState},
        fractional_scale::FractionalScaleHandler,
        idle_inhibit::IdleInhibitHandler,
        idle_notify::{IdleNotifierHandler, IdleNotifierState},
        input_method::{InputMethodHandler, PopupSurface as ImePopup},
        output::OutputHandler,
        security_context::{SecurityContext, SecurityContextHandler, SecurityContextListenerSource},
        pointer_constraints::{PointerConstraintsHandler, with_pointer_constraint},
        seat::WaylandFocus,
        selection::{
            SelectionHandler, SelectionSource, SelectionTarget,
            data_device::{
                ClientDndGrabHandler, DataDeviceHandler, DataDeviceState, ServerDndGrabHandler, set_data_device_focus,
            },
            primary_selection::{PrimarySelectionHandler, PrimarySelectionState, set_primary_focus},
            wlr_data_control::{DataControlHandler, DataControlState},
        },
        shell::{
            kde::decoration::{KdeDecorationHandler, KdeDecorationState},
            wlr_layer::{Layer, LayerSurface as WlrLayerSurface, LayerSurfaceData, WlrLayerShellHandler, WlrLayerShellState},
            xdg::{
                PopupSurface, PositionerState, ShellClient, ToplevelSurface, XdgShellHandler, XdgShellState, XdgToplevelSurfaceData,
                decoration::XdgDecorationHandler,
                dialog::XdgDialogHandler,
            },
        },
        shm::{ShmHandler, ShmState},
        tablet_manager::TabletSeatHandler,
        xdg_activation::{XdgActivationHandler, XdgActivationState, XdgActivationToken, XdgActivationTokenData},
        xdg_foreign::{XdgForeignHandler, XdgForeignState},
    },
};
use tracing::warn;

use crate::{
    input::{Edges, Hit},
    shell::{Answered, Waiting},
    state::{ClientState, Rune},
};

/// What the keyboard can be given to. The pointer only ever points at plain surfaces.
#[derive(Debug, Clone, PartialEq)]
#[allow(clippy::large_enum_variant)] // short-lived, and there is only ever one or two
pub enum KeyFocus {
    Window(Window),
    Layer(LayerSurface),
    Popup(PopupKind),
    Lock(WlSurface),
}

impl IsAlive for KeyFocus {
    fn alive(&self) -> bool {
        match self {
            Self::Window(w) => w.alive(),
            Self::Layer(l) => l.alive(),
            Self::Popup(p) => p.alive(),
            Self::Lock(s) => s.alive(),
        }
    }
}

impl WaylandFocus for KeyFocus {
    fn wl_surface(&self) -> Option<Cow<'_, WlSurface>> {
        match self {
            Self::Window(w) => w.wl_surface(),
            Self::Layer(l) => Some(Cow::Borrowed(l.wl_surface())),
            Self::Popup(p) => Some(Cow::Borrowed(p.wl_surface())),
            Self::Lock(s) => Some(Cow::Borrowed(s)),
        }
    }
}

impl From<PopupKind> for KeyFocus {
    fn from(popup: PopupKind) -> Self {
        Self::Popup(popup)
    }
}

impl From<KeyFocus> for WlSurface {
    fn from(focus: KeyFocus) -> Self {
        // only popup grabs ask for this, and those always start from a Wayland surface
        focus.wl_surface().expect("a popup grab without a surface").into_owned()
    }
}

/// Hands a keyboard call on to the surface or X11 window behind the focus.
macro_rules! to_target {
    ($self:ident, $target:ident => $call:expr) => {
        match $self {
            KeyFocus::Window(w) => match w.underlying_surface() {
                WindowSurface::Wayland(t) => { let $target = t.wl_surface(); $call }
                WindowSurface::X11($target) => $call,
            },
            KeyFocus::Layer(l) => { let $target = l.wl_surface(); $call }
            KeyFocus::Popup(p) => { let $target = p.wl_surface(); $call }
            KeyFocus::Lock($target) => $call,
        }
    };
}

impl KeyboardTarget<Rune> for KeyFocus {
    fn enter(&self, seat: &Seat<Rune>, data: &mut Rune, keys: Vec<KeysymHandle<'_>>, serial: Serial) {
        to_target!(self, t => KeyboardTarget::enter(t, seat, data, keys, serial))
    }
    fn leave(&self, seat: &Seat<Rune>, data: &mut Rune, serial: Serial) {
        to_target!(self, t => KeyboardTarget::leave(t, seat, data, serial))
    }
    fn key(&self, seat: &Seat<Rune>, data: &mut Rune, key: KeysymHandle<'_>, state: KeyState, serial: Serial, time: u32) {
        to_target!(self, t => KeyboardTarget::key(t, seat, data, key, state, serial, time))
    }
    fn modifiers(&self, seat: &Seat<Rune>, data: &mut Rune, modifiers: ModifiersState, serial: Serial) {
        to_target!(self, t => KeyboardTarget::modifiers(t, seat, data, modifiers, serial))
    }
}

pub fn root_of(surface: &WlSurface) -> WlSurface {
    let mut root = surface.clone();
    while let Some(parent) = get_parent(&root) {
        root = parent;
    }
    root
}

impl BufferHandler for Rune {
    fn buffer_destroyed(&mut self, _: &WlBuffer) {}
}

impl CompositorHandler for Rune {
    fn compositor_state(&mut self) -> &mut CompositorState {
        &mut self.proto.compositor
    }

    fn client_compositor_state<'a>(&self, client: &'a Client) -> &'a CompositorClientState {
        if let Some(x) = client.get_data::<smithay::xwayland::XWaylandClientData>() {
            return &x.compositor_state;
        }
        &client.get_data::<ClientState>().expect("every client is added with ClientState").compositor
    }

    /// The last chance to see what a window looked like, if its app was killed. A destruction hook would come too late.
    fn destroyed(&mut self, surface: &WlSurface) {
        self.remember(surface);
    }

    fn new_surface(&mut self, surface: &WlSurface) {
        // don't show a GPU buffer before the GPU has finished drawing it
        add_pre_commit_hook::<Self, _>(surface, |state, _, surface| {
            let removed = |states: &SurfaceData| {
                matches!(states.cached_state.get::<SurfaceAttributes>().pending().buffer, Some(BufferAssignment::Removed))
            };
            if with_states(surface, removed) {
                state.remember(surface);
            }
            let (acquire, dmabuf) = with_states(surface, |states| {
                if let Some(data) = states.data_map.get::<XdgToplevelSurfaceData>() {
                    let size = data.lock().unwrap().last_acked.as_ref().and_then(|s| s.size);
                    states.cached_state.get::<Answered>().pending().0 = size;
                }
                let acquire = states.cached_state.get::<DrmSyncobjCachedState>().pending().acquire_point.clone();
                let dmabuf = match states.cached_state.get::<SurfaceAttributes>().pending().buffer.as_ref() {
                    Some(BufferAssignment::NewBuffer(buffer)) => get_dmabuf(buffer).cloned().ok(),
                    _ => None,
                };
                (acquire, dmabuf)
            });
            let (Some(dmabuf), Some(client)) = (dmabuf, surface.client()) else { return };
            let done = move |state: &mut Rune| {
                let dh = state.dh.clone();
                state.client_compositor_state(&client).blocker_cleared(state, &dh);
            };
            if let Some(Ok((blocker, source))) = acquire.map(|point| point.generate_blocker()) {
                if state.handle.insert_source(source, move |_, _, state| { done(state); Ok(()) }).is_ok() {
                    add_blocker(surface, blocker);
                }
            } else if let Ok((blocker, source)) = dmabuf.generate_blocker(Interest::READ)
                && state.handle.insert_source(source, move |_, _, state| { done(state); Ok(()) }).is_ok()
            {
                add_blocker(surface, blocker);
            }
        });
    }

    fn commit(&mut self, surface: &WlSurface) {
        smithay::backend::renderer::utils::on_commit_buffer_handler::<Self>(surface);
        self.queue_redraw();
        self.popups.commit(surface);

        if !is_sync_subsurface(surface) {
            let root = root_of(surface);
            if let Some(window) = self.wm.window_of(&root) {
                window.on_commit();
            }
            if root == *surface {
                self.window_commit(surface);
            }
            if !self.ui.shots.is_empty() && let Some(shot) = self.wm.id_of(&root).and_then(|id| self.ui.shots.get_mut(&id)) {
                shot.1 = false;
            }
            if let Some(map) = &mut self.ui.map && let Some(id) = self.wm.id_of(&root) {
                map.changed(self.wm.get(id).map(|w| w.ws));
            }
        }

        if let Some(PopupKind::Xdg(popup)) = self.popups.find_popup(surface)
            && !popup.is_initial_configure_sent()
            && let Err(err) = popup.send_configure()
        {
            warn!("popup configure failed: {err}");
        }

        self.layer_commit(surface);

        // a cursor or drag picture may move its hotspot when it changes
        let delta = || {
            with_states(surface, |s| s.cached_state.get::<SurfaceAttributes>().current().buffer_delta.take())
                .unwrap_or_default()
        };
        if matches!(&self.cursor_status, CursorImageStatus::Surface(s) if s == surface) {
            let delta = delta();
            with_states(surface, |states| {
                if let Some(attrs) = states.data_map.get::<CursorImageSurfaceData>() {
                    attrs.lock().unwrap().hotspot -= delta;
                }
            });
        } else if let Some((icon, offset)) = &mut self.dnd_icon
            && icon == surface
        {
            *offset += delta();
        }
    }
}
delegate_compositor!(Rune);

impl ShmHandler for Rune {
    fn shm_state(&self) -> &ShmState {
        &self.proto.shm
    }
}
delegate_shm!(Rune);

impl DmabufHandler for Rune {
    fn dmabuf_state(&mut self) -> &mut DmabufState {
        &mut self.proto.dmabuf
    }
    fn dmabuf_imported(&mut self, _: &DmabufGlobal, dmabuf: Dmabuf, notifier: ImportNotifier) {
        if self.backend.renderer().is_some_and(|r| r.import_dmabuf(&dmabuf, None).is_ok()) {
            let _ = notifier.successful::<Self>();
        } else {
            notifier.failed();
        }
    }
}
delegate_dmabuf!(Rune);

impl DrmSyncobjHandler for Rune {
    fn drm_syncobj_state(&mut self) -> Option<&mut DrmSyncobjState> {
        self.proto.syncobj.as_mut()
    }
}
delegate_drm_syncobj!(Rune);

impl SeatHandler for Rune {
    type KeyboardFocus = KeyFocus;
    type PointerFocus = WlSurface;
    type TouchFocus = WlSurface;

    fn seat_state(&mut self) -> &mut SeatState<Self> {
        &mut self.seat_state
    }
    fn focus_changed(&mut self, seat: &Seat<Self>, target: Option<&KeyFocus>) {
        let client = target.and_then(|t| t.wl_surface()).and_then(|s| self.dh.get_client(s.id()).ok());
        set_data_device_focus(&self.dh, seat, client.clone());
        set_primary_focus(&self.dh, seat, client);
    }
    fn cursor_image(&mut self, _: &Seat<Self>, image: CursorImageStatus) {
        self.cursor_status = image;
        self.queue_redraw();
    }
    fn led_state_changed(&mut self, _: &Seat<Self>, leds: LedState) {
        self.backend.set_leds(leds);
    }
}
delegate_seat!(Rune);
delegate_cursor_shape!(Rune);
delegate_relative_pointer!(Rune);
delegate_pointer_gestures!(Rune);
delegate_virtual_keyboard_manager!(Rune);
delegate_text_input_manager!(Rune);
delegate_viewporter!(Rune);
delegate_presentation!(Rune);
delegate_single_pixel_buffer!(Rune);

// needed by cursor-shape; there is no tablet support
impl TabletSeatHandler for Rune {
    fn tablet_tool_image(&mut self, _: &TabletToolDescriptor, _: CursorImageStatus) {}
}

impl PointerConstraintsHandler for Rune {
    fn new_constraint(&mut self, surface: &WlSurface, pointer: &PointerHandle<Self>) {
        if pointer.current_focus().as_ref() == Some(surface) {
            with_pointer_constraint(surface, pointer, |constraint| {
                if let Some(constraint) = constraint {
                    constraint.activate();
                }
            });
        }
    }
    /// Where a game wants the cursor once it lets go of it.
    fn cursor_position_hint(&mut self, surface: &WlSurface, pointer: &PointerHandle<Self>, at: Point<f64, Logical>) {
        let active = with_pointer_constraint(surface, pointer, |c| c.is_some_and(|c| c.is_active()));
        if active && let Some(origin) = self.surface_origin(surface) {
            pointer.set_location(self.clamp_to_output(origin + at));
        }
    }
}
delegate_pointer_constraints!(Rune);

impl IdleNotifierHandler for Rune {
    fn idle_notifier_state(&mut self) -> &mut IdleNotifierState<Self> {
        &mut self.proto.idle
    }
}
delegate_idle_notify!(Rune);

impl IdleInhibitHandler for Rune {
    fn inhibit(&mut self, surface: WlSurface) {
        self.awake.push(surface);
        self.check_awake();
    }
    fn uninhibit(&mut self, surface: WlSurface) {
        if let Some(i) = self.awake.iter().position(|s| *s == surface) {
            self.awake.swap_remove(i);
        }
        self.check_awake();
    }
}
delegate_idle_inhibit!(Rune);

impl Rune {
    /// Looks whether anything still keeps the screen on; crashed apps don't say goodbye.
    pub fn check_awake(&mut self) {
        self.awake.retain(|s| s.alive());
        self.proto.idle.set_is_inhibited(!self.awake.is_empty() || self.stay_awake);
    }
}

impl FractionalScaleHandler for Rune {
    fn new_fractional_scale(&mut self, surface: WlSurface) {
        crate::display::suggest_to(&surface, self.zoom());
    }
}
delegate_fractional_scale!(Rune);

impl OutputHandler for Rune {}
delegate_output!(Rune);

// ---- clipboard and drag and drop

impl SelectionHandler for Rune {
    /// a text of ours; nothing if an X11 app has it
    type SelectionUserData = Option<std::sync::Arc<str>>;

    fn new_selection(&mut self, target: SelectionTarget, source: Option<SelectionSource>, _: Seat<Self>) {
        if target == SelectionTarget::Clipboard {
            let kinds = source.as_ref().map(|s| s.mime_types()).unwrap_or_default();
            self.copied(source.clone(), kinds);
        }
        if let Some(wm) = &mut self.x11.wm
            && let Err(err) = wm.new_selection(target, source.map(|s| s.mime_types()))
        {
            warn!("could not offer the clipboard to X11 apps: {err}");
        }
    }

    /// Only X11 apps leave a selection with us instead of with a Wayland client, and we have what was copied before.
    fn send_selection(&mut self, target: SelectionTarget, mime: String, fd: OwnedFd, _: Seat<Self>, own: &Self::SelectionUserData) {
        if let Some(text) = own {
            return crate::clips::hand_over(text.clone(), fd);
        }
        if let Some(wm) = &mut self.x11.wm
            && let Err(err) = wm.send_selection(target, mime, fd, self.handle.clone())
        {
            warn!("could not paste from an X11 app: {err}");
        }
    }
}
impl DataDeviceHandler for Rune {
    fn data_device_state(&self) -> &DataDeviceState {
        &self.proto.data_device
    }
}
impl ClientDndGrabHandler for Rune {
    fn started(&mut self, source: Option<WlDataSource>, icon: Option<WlSurface>, _: Seat<Self>) {
        self.dnd_icon = icon.map(|icon| (icon, Point::default()));
        self.dnd_source = source;
        // a slow app may only begin after the last move of the mouse, and then nobody else looks where that is
        let at = self.pointer.current_location();
        let below = if self.lock.on || self.ui.map.is_some() { Hit::Bar(None) } else { self.hit(at) };
        self.feel_files(&below, at.to_i32_floor());
        self.queue_redraw();
    }
    fn takes(&mut self) -> bool {
        // nobody moved the mouse, but something else may be in front by now
        self.desk.takes.is_some() && self.desk.open && self.ui.map.is_none() && !self.lock.on
    }
    fn dropped(&mut self, target: Option<WlSurface>, validated: bool, _: Seat<Self>) {
        self.dnd_icon = None;
        let (source, place) = (self.dnd_source.take(), self.desk.takes.take());
        if let (None, true, Some(source), Some(place)) = (target, validated, source, place) {
            self.take_files(source, place);
        }
        self.queue_redraw();
    }
}
/// Icons of the desktop on their way into an app.
impl ServerDndGrabHandler for Rune {
    fn accept(&mut self, kind: Option<String>, _: Seat<Self>) {
        // an app that answers late has no say in what the pointer looks like
        if !self.desk.offers {
            return;
        }
        self.cursor_status = CursorImageStatus::Named(if kind.is_some() { smithay::input::pointer::CursorIcon::Copy } else { smithay::input::pointer::CursorIcon::NoDrop });
        self.queue_redraw();
    }
    fn send(&mut self, kind: String, fd: OwnedFd, _: Seat<Self>, own: Option<&std::sync::Arc<dyn std::any::Any + Send + Sync>>) {
        let Some(given) = own.and_then(|own| own.downcast_ref::<Vec<std::path::PathBuf>>()) else { return };
        crate::clips::hand_over(crate::files::as_text(given, &kind).into(), fd);
    }
}
delegate_data_device!(Rune);

impl PrimarySelectionHandler for Rune {
    fn primary_selection_state(&self) -> &PrimarySelectionState {
        &self.proto.primary_selection
    }
}
delegate_primary_selection!(Rune);

impl DataControlHandler for Rune {
    fn data_control_state(&self) -> &DataControlState {
        &self.proto.data_control
    }
}
delegate_data_control!(Rune);

impl SecurityContextHandler for Rune {
    /// Flatpak asks for a door of its own for every app, so we know who comes through it.
    fn context_created(&mut self, door: SecurityContextListenerSource, context: SecurityContext) {
        let app = context.app_id.unwrap_or_default();
        let name = app.clone();
        let added = self.handle.insert_source(door, move |stream, _, state| {
            let trusted = state.config.trusted_apps.split(',').any(|a| !app.is_empty() && a.trim() == app);
            let client = ClientState { boxed: true, trusted, ..ClientState::default() };
            if let Err(err) = state.dh.insert_client(stream, Arc::new(client)) {
                warn!("could not add {app}: {err}");
            }
        });
        if let Err(err) = added {
            warn!("no door for the sandbox of {name:?}: {err}");
        }
    }
}
delegate_security_context!(Rune);

// ---- typing Chinese and Vietnamese (fcitx)

impl InputMethodHandler for Rune {
    fn new_popup(&mut self, surface: ImePopup) {
        if let Err(err) = self.popups.track_popup(PopupKind::from(surface)) {
            warn!("input method popup: {err}");
        }
    }
    fn popup_repositioned(&mut self, _: ImePopup) {
        self.queue_redraw();
    }
    fn dismiss_popup(&mut self, surface: ImePopup) {
        if let Some(parent) = surface.get_parent().map(|p| p.surface.clone()) {
            let _ = PopupManager::dismiss_popup(&parent, &PopupKind::from(surface));
        }
    }
    fn parent_geometry(&self, parent: &WlSurface) -> Rectangle<i32, Logical> {
        self.wm.window_of(parent).map(|w| w.geometry()).unwrap_or_default()
    }
}
delegate_input_method_manager!(Rune);

// ---- windows

impl XdgShellHandler for Rune {
    fn xdg_shell_state(&mut self) -> &mut XdgShellState {
        &mut self.proto.xdg_shell
    }

    fn client_pong(&mut self, client: ShellClient) {
        self.answered(|w| w.toplevel().is_some_and(|t| t.client() == client));
    }

    fn new_toplevel(&mut self, surface: ToplevelSurface) {
        // it gets its size at its first commit, once it has said what it is
        self.wm.waiting.push(Waiting::new(Window::new_wayland_window(surface)));
    }

    fn toplevel_destroyed(&mut self, surface: ToplevelSurface) {
        self.wm.waiting.retain(|w| w.window.toplevel() != Some(&surface));
        if let Some(id) = self.wm.id_of(surface.wl_surface()) {
            self.unmap(id);
        }
    }

    fn title_changed(&mut self, surface: ToplevelSurface) {
        if self.wm.id_of(surface.wl_surface()).is_some() {
            self.queue_redraw();
        }
    }

    fn parent_changed(&mut self, surface: ToplevelSurface) {
        if let Some(id) = self.wm.id_of(surface.wl_surface()) {
            self.float_late(id);
        }
    }

    fn new_popup(&mut self, surface: PopupSurface, _: PositionerState) {
        self.place_popup(&surface);
        if let Err(err) = self.popups.track_popup(PopupKind::from(surface)) {
            warn!("popup: {err}");
        }
    }

    fn reposition_request(&mut self, surface: PopupSurface, positioner: PositionerState, token: u32) {
        surface.with_pending_state(|state| {
            state.geometry = positioner.get_geometry();
            state.positioner = positioner;
        });
        self.place_popup(&surface);
        surface.send_repositioned(token);
    }

    fn popup_destroyed(&mut self, _: PopupSurface) {
        self.queue_redraw();
    }

    fn grab(&mut self, surface: PopupSurface, _: WlSeat, serial: Serial) {
        let popup = PopupKind::Xdg(surface);
        let Ok(root) = find_popup_root_surface(&popup) else { return };
        let focus = match self.wm.window_of(&root) {
            Some(window) => KeyFocus::Window(window.clone()),
            None => match self.layer_of(&root) {
                Some(layer) => KeyFocus::Layer(layer),
                None => return,
            },
        };
        let seat = self.seat.clone();
        let Ok(mut grab) = self.popups.grab_popup(focus, popup, &seat, serial) else { return };
        let (keyboard, pointer) = (self.keyboard.clone(), self.pointer.clone());
        let before = grab.previous_serial().unwrap_or(serial);
        if (keyboard.is_grabbed() && !(keyboard.has_grab(serial) || keyboard.has_grab(before)))
            || (pointer.is_grabbed() && !(pointer.has_grab(serial) || pointer.has_grab(before)))
        {
            grab.ungrab(PopupUngrabStrategy::All);
            return;
        }
        keyboard.set_focus(self, grab.current_grab(), serial);
        keyboard.set_grab(self, PopupKeyboardGrab::new(&grab), serial);
        pointer.set_grab(self, PopupPointerGrab::new(&grab), serial, Focus::Keep);
    }

    fn move_request(&mut self, surface: ToplevelSurface, _: WlSeat, serial: Serial) {
        if let Some(id) = self.may_drag(surface.wl_surface(), serial) {
            self.start_move(id);
        }
    }

    fn resize_request(&mut self, surface: ToplevelSurface, _: WlSeat, serial: Serial, edge: xdg_toplevel::ResizeEdge) {
        use xdg_toplevel::ResizeEdge as E;
        if let Some(id) = self.may_drag(surface.wl_surface(), serial) {
            self.start_resize(id, Edges {
                left: matches!(edge, E::Left | E::TopLeft | E::BottomLeft),
                right: matches!(edge, E::Right | E::TopRight | E::BottomRight),
                top: matches!(edge, E::Top | E::TopLeft | E::TopRight),
                bottom: matches!(edge, E::Bottom | E::BottomLeft | E::BottomRight),
            });
        }
    }

    fn maximize_request(&mut self, surface: ToplevelSurface) {
        self.client_wants(&surface, |w| w.maximized = true, |s, id| s.maximize_for_app(id, true));
    }
    fn unmaximize_request(&mut self, surface: ToplevelSurface) {
        self.client_wants(&surface, |w| w.maximized = false, |s, id| s.maximize_for_app(id, false));
    }
    fn fullscreen_request(&mut self, surface: ToplevelSurface, _: Option<WlOutput>) {
        self.client_wants(&surface, |w| w.fullscreen = true, |s, id| s.set_fullscreen(id, true));
    }
    fn unfullscreen_request(&mut self, surface: ToplevelSurface) {
        self.client_wants(&surface, |w| w.fullscreen = false, |s, id| s.set_fullscreen(id, false));
    }
    fn minimize_request(&mut self, surface: ToplevelSurface) {
        if let Some(id) = self.wm.id_of(surface.wl_surface()) {
            self.minimize(id);
        }
    }
}
delegate_xdg_shell!(Rune);

impl XdgDialogHandler for Rune {
    fn modal_changed(&mut self, surface: ToplevelSurface, _: bool) {
        self.parent_changed(surface);
    }
}
delegate_xdg_dialog!(Rune);

impl Rune {
    /// Does what the client asked and always answers with a configure, as the protocol demands.
    fn client_wants(
        &mut self,
        surface: &ToplevelSurface,
        early: impl FnOnce(&mut Waiting),
        mapped: impl FnOnce(&mut Self, u64),
    ) {
        if let Some(id) = self.wm.id_of(surface.wl_surface()) {
            mapped(self, id);
            surface.send_configure();
        } else if let Some(i) = self.wm.waiting.iter().position(|w| w.window.toplevel() == Some(surface)) {
            early(&mut self.wm.waiting[i]);
            if surface.is_initial_configure_sent() {
                self.configure_waiting(i);
            }
        }
    }

    /// A client may only start a drag from a button press it got itself.
    fn may_drag(&self, surface: &WlSurface, serial: Serial) -> Option<u64> {
        if !self.pointer.has_grab(serial) {
            return None;
        }
        let (focus, _) = self.pointer.grab_start_data()?.focus?;
        focus.id().same_client_as(&surface.id()).then(|| self.wm.id_of(surface)).flatten()
    }

    /// Keeps a menu on the screen.
    fn place_popup(&self, popup: &PopupSurface) {
        let kind = PopupKind::Xdg(popup.clone());
        let Ok(root) = find_popup_root_surface(&kind) else { return };
        let Some(origin) = self.root_origin(&root) else { return };
        let mut target = Rectangle::from_size(self.output_size());
        target.loc -= origin + get_popup_toplevel_coords(&kind);
        popup.with_pending_state(|state| {
            state.geometry = state.positioner.get_unconstrained_geometry(target);
        });
    }
}

// the frame is always ours, whatever the app would like
impl XdgDecorationHandler for Rune {
    fn new_decoration(&mut self, toplevel: ToplevelSurface) {
        toplevel.with_pending_state(|s| s.decoration_mode = Some(DecorationMode::ServerSide));
        if toplevel.is_initial_configure_sent() {
            toplevel.send_pending_configure();
        }
    }
    fn request_mode(&mut self, toplevel: ToplevelSurface, _: DecorationMode) {
        XdgDecorationHandler::new_decoration(self, toplevel);
    }
    fn unset_mode(&mut self, toplevel: ToplevelSurface) {
        XdgDecorationHandler::new_decoration(self, toplevel);
    }
}
delegate_xdg_decoration!(Rune);

impl KdeDecorationHandler for Rune {
    fn kde_decoration_state(&self) -> &KdeDecorationState {
        &self.proto.kde_decoration
    }
    fn request_mode(&mut self, _: &WlSurface, decoration: &OrgKdeKwinServerDecoration, mode: WEnum<KdeMode>) {
        // answering a request for Server again would loop with some clients
        if mode != WEnum::Value(KdeMode::Server) {
            decoration.mode(KdeMode::Server);
        }
    }
}
delegate_kde_decoration!(Rune);

/// How long an app may use a token.
const TOKEN: std::time::Duration = std::time::Duration::from_secs(10);

/// A token that nobody clicked for. Its window gets a mark, and nothing else.
struct OnlyCalls;

impl XdgActivationHandler for Rune {
    fn activation_state(&mut self) -> &mut XdgActivationState {
        &mut self.proto.activation
    }
    fn token_created(&mut self, _: XdgActivationToken, data: XdgActivationTokenData) -> bool {
        // only tokens made from a real click or key press bring a window to the front
        let clicked = data.serial.as_ref().is_some_and(|(serial, seat)| {
            Seat::from_resource(seat).as_ref() == Some(&self.seat)
                && self.keyboard.last_enter().is_some_and(|enter| serial.is_no_older_than(&enter))
        });
        if !clicked {
            data.user_data.insert_if_missing_threadsafe(|| OnlyCalls);
        }
        // nobody needs them for longer, or so many of them
        self.proto.activation.retain_tokens(|_, data| data.timestamp.elapsed() < TOKEN);
        self.proto.activation.tokens().count() < 200
    }
    fn request_activation(&mut self, _: XdgActivationToken, data: XdgActivationTokenData, surface: WlSurface) {
        if data.timestamp.elapsed() < TOKEN
            && let Some(id) = self.wm.id_of(&root_of(&surface))
        {
            if data.user_data.get::<OnlyCalls>().is_some() { self.call(id, true) } else { self.show(id) }
        }
    }
}
delegate_xdg_activation!(Rune);

impl XdgForeignHandler for Rune {
    fn xdg_foreign_state(&mut self) -> &mut XdgForeignState {
        &mut self.proto.foreign
    }
}
delegate_xdg_foreign!(Rune);

// ---- layer shell: things like slurp's region picker or an external bar

impl WlrLayerShellHandler for Rune {
    fn shell_state(&mut self) -> &mut WlrLayerShellState {
        &mut self.proto.layer_shell
    }
    fn new_layer_surface(&mut self, surface: WlrLayerSurface, output: Option<WlOutput>, _: Layer, namespace: String) {
        let output = output.as_ref().and_then(Output::from_resource).or_else(|| self.output.clone());
        let Some(output) = output else {
            surface.send_close();
            return;
        };
        if let Err(err) = layer_map_for_output(&output).map_layer(&LayerSurface::new(surface, namespace)) {
            warn!("layer surface: {err}");
        }
    }
    fn layer_destroyed(&mut self, surface: WlrLayerSurface) {
        if let Some(output) = &self.output {
            let mut map = layer_map_for_output(output);
            let layer = map.layers().find(|l| l.layer_surface() == &surface).cloned();
            if let Some(layer) = layer {
                map.unmap_layer(&layer);
            }
        }
        self.arrange();
        self.refocus();
    }
}
delegate_layer_shell!(Rune);

impl Rune {
    pub fn layer_of(&self, surface: &WlSurface) -> Option<LayerSurface> {
        let map = layer_map_for_output(self.output.as_ref()?);
        map.layer_for_surface(surface, WindowSurfaceType::TOPLEVEL).cloned()
    }

    fn layer_commit(&mut self, surface: &WlSurface) {
        let Some(layer) = self.layer_of(surface) else { return };
        let Some(output) = self.output.clone() else { return };
        let before = self.usable();
        let configured = with_states(surface, |states| {
            states.data_map.get::<LayerSurfaceData>().unwrap().lock().unwrap().initial_configure_sent
        });
        layer_map_for_output(&output).arrange();
        if !configured {
            layer.layer_surface().send_configure();
        }
        if self.usable() != before {
            self.arrange();
        }
        self.refocus();
    }
}
