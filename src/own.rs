//! The settings are a window like any other: they stay on their workspace, can be dragged, and somebody else can have the keyboard.

use smithay::utils::{Logical, Point};

use crate::{
    input::{Action, Drag},
    menu::{Kind, Menu},
    panel::Panel,
    shell::Win,
    state::Rune,
    ui::Ui,
};

/// Where the window stands.
#[derive(Clone, Debug, Default)]
pub struct Stand {
    pub ws: usize,
    /// where it was dragged to; nothing is the middle
    pub put: Option<(i32, i32)>,
    /// something else has the keyboard
    pub parked: bool,
    /// and gives it back when it is done
    back: bool,
    /// the free windows that were used since
    over: Vec<u64>,
}

impl Stand {
    pub fn new(ws: usize, put: Option<(i32, i32)>) -> Self {
        Self { ws, put, ..Self::default() }
    }

    pub fn is_under(&self, win: &Win) -> bool {
        self.parked && win.floating && self.over.contains(&win.id)
    }
}

impl Ui {
    /// The settings, whoever has the keyboard.
    pub fn window(&self) -> Option<&Menu> {
        self.menu.as_ref().filter(|m| m.is_window()).or(self.parked.as_ref())
    }

    pub fn window_mut(&mut self) -> Option<&mut Menu> {
        if self.typing_in_settings() { self.menu.as_mut() } else { self.parked.as_mut() }
    }

    pub fn panel_mut(&mut self) -> Option<&mut Panel> {
        self.window_mut()?.panel.as_deref_mut()
    }

    /// All that show small pictures.
    pub fn panels_mut(&mut self) -> impl Iterator<Item = &mut Panel> {
        self.menu.iter_mut().chain(&mut self.parked).filter_map(|m| m.panel.as_deref_mut())
    }

    /// Whether the settings have the keyboard.
    pub fn typing_in_settings(&self) -> bool {
        self.menu.as_ref().is_some_and(Menu::is_window)
    }

    /// Whether a menu is open that has to be closed before anything else can be used.
    pub fn busy(&self) -> bool {
        self.menu.as_ref().is_some_and(|m| !m.is_window())
    }

    /// What the mouse can be on.
    pub fn pointed(&mut self) -> Option<&mut Menu> {
        self.menu.as_mut().or(self.parked.as_mut())
    }
}

impl Rune {
    /// The settings if they can be seen here, and what is at this place in them.
    pub fn settings_at(&self, at: (i32, i32)) -> Option<&Menu> {
        self.ui.window().filter(|m| m.stand.ws == self.wm.ws && m.rect.contains(at) && !(m.stand.parked && self.wm.has_fullscreen()))
    }

    /// Takes the keyboard from the settings. With `back` they get it again when what comes now is done.
    pub fn park(&mut self, back: bool) {
        if !self.ui.typing_in_settings() {
            return;
        }
        // whatever was being typed counts
        if !back && let Some(Some(choice)) = self.ui.panel_mut().and_then(|p| p.leave()) {
            self.choose(choice);
        }
        self.stop_repeat();
        if let Some(mut menu) = self.ui.menu.take() {
            (menu.stand.parked, menu.stand.back) = (true, back);
            menu.release();
            self.ui.parked = Some(menu);
        }
        self.queue_redraw();
    }

    /// Gives it to them.
    pub fn unpark(&mut self) {
        if self.ui.menu.is_none() && let Some(mut menu) = self.ui.parked.take() {
            (menu.stand.parked, menu.stand.back) = (false, false);
            menu.stand.over.clear();
            self.ui.menu = Some(menu);
            self.queue_redraw();
        }
    }

    /// A window is used from now on.
    pub fn park_for(&mut self, id: u64) {
        if self.wm.get(id).is_none_or(|w| w.ws != self.wm.ws) {
            return;
        }
        self.park(false);
        if let Some(menu) = self.ui.parked.as_mut().filter(|m| m.stand.ws == self.wm.ws) {
            menu.stand.back = false;
            menu.stand.over.push(id);
        }
    }

    /// Finds out whether the settings are here, and whether it is their turn.
    pub fn sort_settings(&mut self) {
        let here = self.wm.ws;
        if matches!(self.drag, Some(Drag::Menu { .. })) && let Some(menu) = self.ui.window_mut() {
            menu.stand.ws = here;
        }
        if self.ui.typing_in_settings() && self.ui.window().is_some_and(|m| m.stand.ws != here) {
            self.park(true);
        }
        let free = !self.ui.modal() && !self.barred() && self.ui.walk.is_none();
        // nobody else is there who could have it
        let alone = self.wm.focused().is_none() && self.desk.picked.is_empty();
        if free && self.ui.parked.as_ref().is_some_and(|m| m.stand.ws == here && (m.stand.back || alone)) {
            self.unpark();
        }
    }

    /// Brings the open settings to this workspace.
    pub fn call_settings(&mut self) {
        let here = self.wm.ws;
        self.unpark();
        if let Some(menu) = self.ui.window_mut() {
            menu.stand.ws = here;
        }
        self.refocus();
        self.pointer_moved();
    }

    pub fn close_settings(&mut self) {
        self.stop_repeat();
        self.unpark();
        self.drop_menu();
        self.refocus();
        self.pointer_moved();
    }

    pub fn start_settings(&mut self) {
        let at = self.pointer.current_location().to_i32_floor::<i32>();
        if let Some(menu) = &self.ui.menu {
            let grab = at - menu.rect.loc;
            self.begin(Drag::Menu { grab });
        }
    }

    pub fn drag_settings(&mut self, to: Point<i32, Logical>) {
        let room = self.menu_room();
        if let Some(menu) = &mut self.ui.menu {
            menu.stand.put = Some((to.x, to.y));
            menu.keep_in(room);
        }
    }

    /// What is done to the window with the keyboard, when that is the settings. Returns false for all that isn't about windows.
    pub fn settings_do(&mut self, action: &Action) -> bool {
        if !self.ui.typing_in_settings() {
            return false;
        }
        match action {
            Action::Close | Action::Kill => self.close_settings(),
            Action::Send { ws, follow } => {
                if let Some(menu) = self.ui.window_mut() {
                    menu.stand.ws = *ws;
                }
                if *follow { self.go_to(*ws) } else { self.refocus() }
            }
            Action::Centre => {
                let room = self.menu_room();
                if let Some(menu) = &mut self.ui.menu {
                    menu.stand.put = None;
                    menu.refresh(&self.config, room);
                }
                self.pointer_moved();
            }
            Action::Focus(_) | Action::FocusStep(_) => match self.wm.focused() {
                Some(id) => self.focus(id),
                None => return false,
            },
            // it has one size, and is always there
            Action::Fullscreen | Action::Maximize | Action::Float | Action::Minimize | Action::Top | Action::Snap(_) | Action::Push(_) | Action::Grow(..) => {}
            _ => return false,
        }
        true
    }
}

impl Menu {
    /// Whether others can be used beside it.
    pub fn is_window(&self) -> bool {
        self.kind == Kind::Settings
    }
}
