//! X11 apps and most games, through Xwayland. Their windows live in the same list as all others.

use std::{os::fd::OwnedFd, process::Stdio, time::Duration};

use smithay::{
    delegate_xwayland_keyboard_grab, delegate_xwayland_shell,
    desktop::Window,
    reexports::{
        calloop::timer::{TimeoutAction, Timer},
        wayland_server::{Client, backend::DisconnectReason, protocol::wl_surface::WlSurface},
    },
    utils::{Logical, Rectangle, Size},
    wayland::{
        selection::{
            SelectionTarget,
            data_device::{
                clear_data_device_selection, current_data_device_selection_userdata, request_data_device_client_selection,
                set_data_device_selection,
            },
            primary_selection::{
                clear_primary_selection, current_primary_selection_userdata, request_primary_client_selection,
                set_primary_selection,
            },
        },
        xwayland_keyboard_grab::XWaylandKeyboardGrabHandler,
        xwayland_shell::{XWaylandShellHandler, XWaylandShellState},
    },
    xwayland::{
        X11Surface, X11Wm, XWayland, XWaylandEvent, XwmHandler,
        xwm::{Reorder, ResizeEdge, WmWindowProperty, XwmId},
    },
};
use tracing::{info, warn};

use crate::{
    backend::Backend,
    handlers::KeyFocus,
    input::Edges,
    shell::Waiting,
    state::Rune,
};

#[derive(Default)]
pub struct X11 {
    pub display: Option<u32>,
    pub wm: Option<X11Wm>,
    /// the ones before it: drawings and pastes that were under way can still ask for theirs
    gone: Vec<X11Wm>,
    client: Option<Client>,
    /// it starts when we are back on the screen
    pub waits: bool,
    /// menus, tooltips and the like, which place themselves; bottom to top
    pub loose: Vec<X11Surface>,
}

impl Rune {
    pub fn start_xwayland(&mut self) {
        self.x11.waits = matches!(&self.backend, Backend::Drm(drm) if !drm.xwayland_may_start());
        if self.x11.waits {
            return info!("X11 apps have to wait, another console is in front");
        }
        let env = std::iter::empty::<(String, String)>();
        let (server, client) = match XWayland::spawn(&self.dh, None, env, true, Stdio::null(), Stdio::null(), |_| {}) {
            Ok(started) => started,
            Err(err) => {
                warn!("no X11 apps, Xwayland did not start: {err}");
                return;
            }
        };
        (self.x11.display, self.x11.client) = (Some(server.display_number()), Some(client.clone()));
        let added = self.handle.clone().insert_source(server, move |event, _, state| match event {
            XWaylandEvent::Ready { x11_socket, display_number } => {
                match X11Wm::start_wm(state.handle.clone(), x11_socket, client.clone()) {
                    Ok(wm) => {
                        info!("X11 apps on :{display_number}");
                        state.x11.wm = Some(wm);
                        state.dress_x11();
                    }
                    Err(err) => warn!("no X11 apps: {err}"),
                }
            }
            XWaylandEvent::Error => {
                warn!("Xwayland stopped while starting");
                state.x11.display = None;
            }
        });
        if let Err(err) = added {
            warn!("no X11 apps: {err}");
        }
    }

    /// The arrow over X11 windows that don't set one, and which screen is the main one.
    pub fn dress_x11(&mut self) {
        let Some(wm) = &mut self.x11.wm else { return };
        // smithay skips every event that follows this request, until the next one: so never last
        if let Err(err) = wm.set_randr_primary_output(self.output.as_ref()) {
            tracing::debug!("no main screen for X11 apps: {err}");
        }
        let image = &self.cursor.frame(Default::default(), Duration::ZERO).0.image;
        let size = (image.width as u16, image.height as u16).into();
        if let Err(err) = wm.set_cursor(&image.pixels_rgba, size, (image.xhot as u16, image.yhot as u16).into()) {
            warn!("no arrow for X11 apps: {err}");
        }
    }

    fn x11_id(&self, surface: &X11Surface) -> Option<u64> {
        self.wm.wins.iter().find(|w| w.window.x11_surface() == Some(surface)).map(|w| w.id)
    }

    fn is_bare(&self, id: u64) -> bool {
        self.wm.get(id).is_some_and(|w| w.bare.is_some())
    }

    /// An app wants a window to be fullscreen, or not any more.
    fn fill(&mut self, window: X11Surface, on: bool) {
        let Some(id) = self.x11_id(&window) else { return };
        if self.is_bare(id) {
            // it hears yes, and lies over its game as before
            let _ = window.set_fullscreen(on);
        } else {
            self.set_fullscreen(id, on);
        }
    }

    /// The window an X11 app may drag now: only while the button is down on one of its own.
    fn x11_drag(&self, surface: &X11Surface) -> Option<u64> {
        let (focus, _) = self.pointer.grab_start_data()?.focus?;
        (Some(focus) == surface.wl_surface()).then(|| self.x11_id(surface)).flatten()
    }
}

impl XWaylandShellHandler for Rune {
    fn xwayland_shell_state(&mut self) -> &mut XWaylandShellState {
        &mut self.proto.xwayland_shell
    }
    /// Only from here on is there something to draw and to type into.
    fn surface_associated(&mut self, _: XwmId, _: WlSurface, _: X11Surface) {
        self.refocus();
        self.queue_redraw();
    }
}
delegate_xwayland_shell!(Rune);

impl XWaylandKeyboardGrabHandler for Rune {
    fn keyboard_focus_for_xsurface(&self, surface: &WlSurface) -> Option<KeyFocus> {
        self.wm.window_of(surface).map(|w| KeyFocus::Window(w.clone()))
    }
}
delegate_xwayland_keyboard_grab!(Rune);

/// X11 allows windows of 65535 x 65535, whose picture takes 16 GB, before anybody could make them smaller.
fn sane(size: Size<i32, Logical>) -> Size<i32, Logical> {
    (size.w.min(8192), size.h.min(8192)).into()
}

impl XwmHandler for Rune {
    fn xwm_state(&mut self, id: XwmId) -> &mut X11Wm {
        self.x11.wm.iter_mut().chain(&mut self.x11.gone).find(|wm| wm.id() == id).expect("none is ever thrown away")
    }

    fn new_window(&mut self, _: XwmId, _: X11Surface) {}
    fn new_override_redirect_window(&mut self, _: XwmId, _: X11Surface) {}

    fn map_window_request(&mut self, _: XwmId, window: X11Surface) {
        let mut asked = window.geometry();
        if sane(asked.size) != asked.size {
            asked.size = sane(asked.size);
            let _ = window.configure(asked);
        }
        if let Err(err) = window.set_mapped(true) {
            warn!("X11 window: {err}");
            return;
        }
        if self.x11_id(&window).is_some() {
            return;
        }
        // old games don't ask for fullscreen, they make a bare window as big as the screen
        let fills = window.is_decorated() && window.geometry().size == self.output_size();
        let (fullscreen, maximized) = (window.is_fullscreen() || fills, window.is_maximized());
        self.map(Waiting { window: Window::new_x11_window(window), fullscreen, maximized });
    }

    fn mapped_override_redirect_window(&mut self, _: XwmId, window: X11Surface) {
        self.x11.loose.push(window);
        self.queue_redraw();
    }

    fn unmapped_window(&mut self, _: XwmId, window: X11Surface) {
        self.x11.loose.retain(|w| *w != window);
        if let Some(id) = self.x11_id(&window) {
            self.unmap(id);
        }
        if !window.is_override_redirect() {
            let _ = window.set_mapped(false);
        }
        self.queue_redraw();
        self.pointer_moved();
    }

    fn destroyed_window(&mut self, xwm: XwmId, window: X11Surface) {
        self.unmapped_window(xwm, window);
    }

    fn configure_request(
        &mut self, _: XwmId, window: X11Surface, x: Option<i32>, y: Option<i32>, w: Option<u32>, h: Option<u32>,
        _: Option<Reorder>,
    ) {
        let mut asked = window.geometry();
        asked.size = (w.map_or(asked.size.w, |w| w as i32), h.map_or(asked.size.h, |h| h as i32)).into();
        let Some(id) = self.x11_id(&window) else {
            asked.loc = (x.unwrap_or(asked.loc.x), y.unwrap_or(asked.loc.y)).into();
            asked.size = sane(asked.size);
            let _ = window.configure(asked);
            return;
        };
        if self.is_bare(id) {
            // the app knows best where its own notice goes
            asked.loc = (x.unwrap_or(asked.loc.x), y.unwrap_or(asked.loc.y)).into();
            self.lay(id, asked);
            let _ = window.configure(None);
            return;
        }
        // windows don't choose their place here, and only floating ones their size
        let area = self.usable();
        let dragged = self.drag.as_ref().is_some_and(|d| d.id() == id);
        let win = self.wm.wins.iter_mut().find(|w| w.id == id).unwrap();
        if win.floating && !win.maximized && !win.fullscreen && !dragged && asked.size != window.geometry().size {
            win.fit(asked.size, (win.rect.x, win.rect.y), area);
            win.drawn = asked.size;
            self.arrange();
        }
        // it waits for an answer, also when that is no
        let _ = window.configure(None);
    }

    fn configure_notify(&mut self, _: XwmId, window: X11Surface, _: Rectangle<i32, Logical>, above: Option<u32>) {
        if let Some(i) = self.x11.loose.iter().position(|w| *w == window) {
            let window = self.x11.loose.remove(i);
            let to = above.and_then(|a| self.x11.loose.iter().position(|w| w.window_id() == a)).map_or(i, |below| below + 1);
            self.x11.loose.insert(to.min(self.x11.loose.len()), window);
            self.queue_redraw();
        }
    }

    fn property_notify(&mut self, _: XwmId, window: X11Surface, property: WmWindowProperty) {
        use WmWindowProperty as P;
        match property {
            P::Title | P::Opacity => self.queue_redraw(),
            // an app that only ever had this off says nothing by it
            P::Hints => if let Some(id) = self.x11_id(&window) { self.call(id, window.hints().is_some_and(|h| h.urgent)) },
            P::MotifHints => if let Some(id) = self.x11_id(&window) { self.sort_bare(id) },
            P::NormalHints | P::TransientFor | P::WindowType => {
                if let Some(id) = self.x11_id(&window) {
                    self.float_late(id);
                }
            }
            _ => {}
        }
    }

    fn maximize_request(&mut self, _: XwmId, window: X11Surface) {
        if let Some(id) = self.x11_id(&window).filter(|id| !self.is_bare(*id)) {
            self.maximize_for_app(id, true);
        }
    }
    fn unmaximize_request(&mut self, _: XwmId, window: X11Surface) {
        if let Some(id) = self.x11_id(&window) {
            self.maximize_for_app(id, false);
        }
    }
    fn fullscreen_request(&mut self, _: XwmId, window: X11Surface) {
        self.fill(window, true);
    }
    fn unfullscreen_request(&mut self, _: XwmId, window: X11Surface) {
        self.fill(window, false);
    }
    fn minimize_request(&mut self, _: XwmId, window: X11Surface) {
        if let Some(id) = self.x11_id(&window) {
            self.minimize(id);
        }
    }
    fn unminimize_request(&mut self, _: XwmId, window: X11Surface) {
        if let Some(id) = self.x11_id(&window) {
            self.show(id);
        }
    }

    /// An app moves between its own windows; it can't take the keyboard from another app.
    fn active_window_request(&mut self, _: XwmId, window: X11Surface) {
        let front = self.wm.focused().and_then(|id| self.wm.get(id));
        let same = match front.map(|w| w.window.x11_surface()) {
            Some(Some(front)) => front.pid().is_some() && front.pid() == window.pid(),
            Some(None) => false,
            None => true,
        };
        // a web page in a game can be a program of its own
        let same = same || self.x11_id(&window).is_some_and(|id| self.is_bare(id) && self.wm.front() == Some(self.wm.holder(id)));
        if let Some(id) = self.x11_id(&window).filter(|id| self.wm.focused() != Some(*id)) {
            if same { self.show(id) } else { self.call(id, true) }
        }
    }

    fn pong(&mut self, _: XwmId, window: X11Surface) {
        self.answered(|w| w.x11_surface() == Some(&window));
    }

    fn attention_request(&mut self, _: XwmId, window: X11Surface, wants: bool) {
        if let Some(id) = self.x11_id(&window) {
            self.call(id, wants);
        }
    }

    fn move_request(&mut self, _: XwmId, window: X11Surface, _: u32) {
        if let Some(id) = self.x11_drag(&window) {
            self.start_move(id);
        }
    }
    fn resize_request(&mut self, _: XwmId, window: X11Surface, _: u32, edge: ResizeEdge) {
        use ResizeEdge as E;
        if let Some(id) = self.x11_drag(&window) {
            self.start_resize(id, Edges {
                left: matches!(edge, E::Left | E::TopLeft | E::BottomLeft),
                right: matches!(edge, E::Right | E::TopRight | E::BottomRight),
                top: matches!(edge, E::Top | E::TopLeft | E::TopRight),
                bottom: matches!(edge, E::Bottom | E::BottomLeft | E::BottomRight),
            });
        }
    }

    // ---- the clipboard, shared both ways

    fn allow_selection_access(&mut self, _: XwmId, _: SelectionTarget) -> bool {
        // the same rule as for Wayland apps: only the one in front may look
        matches!(self.keyboard.current_focus(), Some(KeyFocus::Window(w)) if w.is_x11())
    }

    fn send_selection(&mut self, _: XwmId, target: SelectionTarget, mime: String, fd: OwnedFd) {
        if target == SelectionTarget::Clipboard && let Some(text) = self.own_clip() {
            return crate::clips::hand_over(text, fd);
        }
        let sent = match target {
            SelectionTarget::Clipboard => request_data_device_client_selection(&self.seat, mime, fd).map_err(|e| e.to_string()),
            SelectionTarget::Primary => request_primary_client_selection(&self.seat, mime, fd).map_err(|e| e.to_string()),
        };
        if let Err(err) = sent {
            info!("nothing to paste into an X11 app: {err}");
        }
    }

    fn new_selection(&mut self, _: XwmId, target: SelectionTarget, mimes: Vec<String>) {
        match target {
            SelectionTarget::Clipboard => {
                set_data_device_selection(&self.dh, &self.seat, mimes.clone(), None);
                self.copied(None, mimes);
            }
            SelectionTarget::Primary => set_primary_selection(&self.dh, &self.seat, mimes, None),
        }
    }

    fn cleared_selection(&mut self, _: XwmId, target: SelectionTarget) {
        match target {
            // what is ours stays, and what the app left behind is kept
            SelectionTarget::Clipboard if self.own_clip().is_some() || self.last_clip() => {}
            SelectionTarget::Clipboard if current_data_device_selection_userdata(&self.seat).is_some() => {
                clear_data_device_selection(&self.dh, &self.seat);
            }
            SelectionTarget::Primary if current_primary_selection_userdata(&self.seat).is_some() => {
                clear_primary_selection(&self.dh, &self.seat);
            }
            _ => {}
        }
    }

    fn disconnected(&mut self, _: XwmId) {
        warn!("Xwayland is gone, starting it again");
        self.x11.gone.extend(self.x11.wm.take());
        self.x11.display = None;
        self.x11.loose.clear();
        // it may be alive and only have thrown us out; nobody would see its apps any more
        if let Some(client) = self.x11.client.take() {
            self.dh.backend_handle().kill_client(client.id(), DisconnectReason::ConnectionClosed);
        }
        let gone: Vec<_> = self.wm.wins.iter().filter(|w| w.window.is_x11()).map(|w| w.id).collect();
        for id in gone {
            self.unmap(id);
        }
        let again = |_, _: &mut (), state: &mut Rune| {
            state.start_xwayland();
            TimeoutAction::Drop
        };
        let _ = self.handle.insert_source(Timer::from_duration(Duration::from_secs(1)), again);
    }
}
