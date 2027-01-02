//! Keyboard and mouse: shortcuts, dragging windows, and handing the rest to apps.

use std::{sync::atomic::{AtomicUsize, Ordering::SeqCst}, time::Duration};

use smithay::{
    backend::input::{
        AbsolutePositionEvent, Axis, AxisSource, ButtonState, Event, GestureBeginEvent, GestureEndEvent,
        GesturePinchUpdateEvent as _, GestureSwipeUpdateEvent as _, InputBackend, InputEvent, KeyState,
        KeyboardKeyEvent, Keycode, PointerAxisEvent, PointerButtonEvent, PointerMotionEvent, Switch, SwitchState, SwitchToggleEvent,
    },
    desktop::{WindowSurfaceType, layer_map_for_output, utils::under_from_surface_tree},
    input::{
        keyboard::{FilterResult, Keysym, ModifiersState, keysyms},
        pointer::{
            AxisFrame, ButtonEvent, CursorIcon, CursorImageStatus, GestureHoldBeginEvent, GestureHoldEndEvent,
            GesturePinchBeginEvent, GesturePinchEndEvent, GesturePinchUpdateEvent, GestureSwipeBeginEvent,
            GestureSwipeEndEvent, GestureSwipeUpdateEvent, MotionEvent, RelativeMotionEvent,
        },
    },
    reexports::{
        calloop::timer::{TimeoutAction, Timer},
        wayland_server::protocol::wl_surface::WlSurface,
    },
    utils::{Logical, Point, SERIAL_COUNTER},
    wayland::{
        pointer_constraints::{PointerConstraint, with_pointer_constraint},
        shell::wlr_layer::Layer,
    },
};

use crate::{
    apps::installed,
    config::{BarWheel, Config, Effect, FirstPage, Module, Shots, TitleDoes, TitleWheel},
    display::RISKY,
    drops::Act,
    frame::{Part, part_at},
    layout::{Dir, MIN_H, MIN_W, Rect},
    lens::Zoom,
    looks,
    menu::{Choice, Key, Kind, Menu, Power},
    resets::{self, Reset},
    panel::{Around, Panel},
    quick::Level,
    motion::Run,
    notes::{Gone, NotePart},
    scribe::Stroke,
    settings::{self, What},
    shell::{WORKSPACES, fixed_size},
    state::Rune,
    text::{CH, CW},
    ui::{BarPart, bar_strip, cell_at},
};

/// How many changes of the sound are still being made. Until then an answer about it is an old one.
pub static ASKED: AtomicUsize = AtomicUsize::new(0);

pub const LEFT: u32 = 0x110;
pub const MIDDLE: u32 = 0x112;
pub const RIGHT: u32 = 0x111;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Edges {
    pub left: bool,
    pub right: bool,
    pub top: bool,
    pub bottom: bool,
}

/// A window being moved or resized with the mouse. `cell` is where the pointer grabbed it, and `grab` the pixel.
#[derive(Debug)]
pub enum Drag {
    Move { id: u64, cell: (i32, i32), grab: Point<i32, Logical>, from: Rect, tiled: bool, moved: bool },
    Resize { id: u64, cell: (i32, i32), from: Rect, edges: Edges },
    /// a window without a frame, which goes to the pixel
    Bare { id: u64, grab: Point<i32, Logical>, from: crate::canvas::Px, edges: Option<Edges> },
    /// the settings, held at this pixel
    Menu { grab: Point<i32, Logical> },
}

impl Drag {
    pub fn id(&self) -> u64 {
        match self {
            Self::Move { id, .. } | Self::Resize { id, .. } | Self::Bare { id, .. } => *id,
            // no window has that one
            Self::Menu { .. } => u64::MAX,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    Terminal,
    Files,
    Browser,
    Close,
    Kill,
    Fullscreen,
    Maximize,
    Float,
    Flip,
    /// how tiles share the screen: one of them, or so many further in the list
    Tiling(Result<crate::layout::Tiling, i32>),
    /// to the first place
    Promote,
    /// the next window, or the one before
    FocusStep(i32),
    Centre,
    /// to a part of the screen, as a place in `EDGES`
    Snap(usize),
    Minimize,
    RestoreAll,
    Desktop,
    /// all workspaces at once
    Overview,
    /// uses the bar with the keyboard
    WalkBar,
    /// tiles, sliders and more in one menu
    Control,
    /// brings the dock, or uses what is at that place in it, counted from 1
    Dock(usize),
    /// starts and stops it, or winds it up
    Timer(bool),
    /// the screen stays on and nothing locks, or no longer
    Awake,
    Zoom(Zoom),
    /// a color from the screen
    Pick,
    ScreenOff,
    Focus(Dir),
    Push(Dir),
    Go(usize),
    Step(i32),
    Back,
    /// everything on the graphics card once more
    Graphics,
    /// to the window that called last
    Urgent,
    Send { ws: usize, follow: bool },
    Vt(i32),
    Apps,
    Windows,
    Power,
    Settings,
    /// what was copied before
    Clips,
    /// one of the pages of the settings
    Page(&'static str),
    /// keep it over all others, or no longer
    Top,
    /// a command of the user's own
    Run(String),
    /// a setting, and what becomes of it
    Set(String, String),
    /// one after the other
    Many(Vec<Action>),
    /// other shortcuts for a while; empty is the usual ones
    Mode(String),
    /// the window under the mouse goes along with it, or its nearest corner
    Drag,
    Stretch,
    /// letters wider and taller
    Grow(i32, i32),
    /// the workspace beside this one
    Beside(i32),
    /// a window that comes when it is called, and the command that starts it
    Pocket(String, String),
    /// the window with this number, wherever it is
    Show(u64),
    Lock,
    /// change by percent
    Volume(i32),
    Mute,
    MuteMic,
    Screenshot(Area),
    /// what to tell playerctl
    Player(&'static str),
    /// the next keyboard layout, or the one before
    Language(i32),
    /// the next picture of the folder
    /// next, previous, random, or empty for the order of the settings
    Wallpaper(&'static str),
    /// a whole look by its name, `next`, `back`, or `save` and a name
    Look(String),
    /// what to do with notifications
    Notes(&'static str),
    Quit,
    /// somebody else logs in
    SwitchUser,
}

impl Action {
    /// Whether it makes sense while a menu is open; all other keys are for the menu.
    fn over_menus(&self) -> bool {
        use Action::*;
        matches!(self, Vt(_) | Zoom(_) | Apps | Control | Power | Settings | Clips | Page(_) | Lock | Quit | Volume(_) | Mute | MuteMic | Player(_) | Screenshot(_))
    }

    /// Whether it makes sense while all workspaces are shown; other keys are for the overview itself.
    fn over_the_map(&self) -> bool {
        use Action::*;
        matches!(self, Overview | Control | Awake | Zoom(_) | Pick | ScreenOff | Go(_) | Beside(_) | Back | Vt(_) | Apps | Windows | Power | Settings | Lock | Quit | SwitchUser | Volume(_) | Mute | MuteMic | Player(_) | Screenshot(_) | Set(..) | Run(_) | Notes(_))
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Area {
    Pick,
    Screen,
    Window,
}

/// What holding a key down does again and again.
#[derive(Clone)]
enum Held {
    Menu(Key),
    /// for the input method first, and then for the menu
    Write(Stroke, Option<Key>),
    /// keys for a new shortcut
    Heard(ModifiersState, Keysym),
    Action(Action),
    Again(Action),
    Release(Action),
    /// for the icons on the desktop
    Desk(Keysym),
    /// for the overview
    Map(Keysym),
    /// for the bar
    Bar(Keysym),
    /// those in the hand go back
    Icons,
    /// for the lock screen
    Gate(Key),
}

/// Adds up the parts of a notch that fine wheels report. Returns how many notches are full now.
fn whole_notches(turned: &mut i32, notches: f64) -> i32 {
    let parts = (notches * 120.0).round() as i32;
    // the other way round starts at once, whatever was left
    if parts.signum() * turned.signum() < 0 {
        *turned = 0;
    }
    *turned += parts;
    let whole = *turned / 120;
    *turned %= 120;
    whole
}

/// Whether a key may switch the input method: a shortcut, or a key that is made for it.
fn may_switch(sym: Keysym, mods: &ModifiersState) -> bool {
    !sym.is_modifier_key() && (mods.ctrl || mods.alt || mods.logo || mods.shift && sym == Keysym::space || (0xff20..0xff40).contains(&sym.raw()))
}

/// One word for the shell, whatever is in it.
pub fn quoted(text: &str) -> String {
    format!("'{}'", text.replace('\'', r"'\''"))
}

/// What the shell has to do for a picture of the screen; `region` says which part.
fn picture_script(region: &str, set: &Shots, chime: Option<String>) -> String {
    // one of them it has to be, or the picture is lost
    let copy = set.copy || !set.save && set.then.is_empty();
    let folder = match set.folder.strip_prefix("~/") {
        _ if set.folder.is_empty() => "\"$(xdg-user-dir PICTURES)/Screenshots\"".into(),
        Some(rest) => format!("\"$HOME\"/{}", quoted(rest)),
        None => quoted(&set.folder),
    };
    let folder = if set.save { folder } else { "\"$XDG_RUNTIME_DIR/runewm-shots\"".into() };
    let name = if set.save { set.name.as_str() } else { "%s" };
    let done = match (set.save, copy) { (true, true) => "Saved and copied", (true, false) => "Saved", (false, true) => "Copied", _ => "Taken" };
    let mut script = format!("set --; {region}\ndir={folder}; name={}; mkdir -p \"$dir\"\n", quoted(name));
    // two within a second are two pictures
    script += "base=\"$dir/$(date +\"$name\")\"; file=\"$base.png\"; n=1; while [ -e \"$file\" ]; do n=$((n + 1)); file=\"${base}_$n.png\"; done\n";
    if set.delay > 0 {
        script += &format!("sleep {}\n", set.delay);
    }
    script += &format!("if grim {}\"$@\" \"$file\"; then\n", if set.pointer { "-c " } else { "" });
    if let Some(chime) = chime {
        script += &format!("{chime} &\n");
    }
    if set.note {
        script += &format!("notify-send -a Screenshot '{done}' {} &\n", if set.save { "\"$file\"" } else { "''" });
    }
    if copy {
        script += "wl-copy -t image/png < \"$file\"\n";
    }
    if !set.then.is_empty() {
        script += &format!("{} \"$file\"\n", set.then);
    }
    if !set.save {
        script += "rm -f \"$file\"; rmdir \"$dir\"\n";
    }
    script + "else\nnotify-send -a Screenshot -u critical 'The screenshot failed'\nfi"
}

fn vt_key(sym: Keysym) -> Option<Action> {
    let first = keysyms::KEY_XF86Switch_VT_1;
    (first..=keysyms::KEY_XF86Switch_VT_12).contains(&sym.raw()).then(|| Action::Vt((sym.raw() - first + 1) as i32))
}

/// What is under the pointer.
#[derive(Clone, Debug, PartialEq)]
pub enum Hit {
    App(WlSurface, Point<f64, Logical>),
    /// A window's frame, or the gap an app leaves inside it (no part).
    Frame(u64, Option<Part>),
    Bar(Option<BarPart>),
    /// the overview
    Map,
    /// the lock screen, or what can be clicked on it
    Gate(Option<crate::gate::Spot>),
    /// Over an open menu, or anywhere else while one is open (no line).
    Menu(Option<usize>),
    Note(u32, NotePart),
    /// the dock, or something in it
    Dock(Option<u64>),
    /// on the desktop, by its place in the list
    Icon(usize),
    /// and one of its buttons
    Widget(crate::widgets::Which, Option<usize>),
    Nothing,
}

impl Rune {
    pub fn run(&mut self, action: Action) {
        if self.settings_do(&action) {
            return;
        }
        // a notice can be closed by itself, but it goes everywhere with its window
        let id = if matches!(action, Action::Close | Action::Kill) { self.wm.focused() } else { self.wm.front() };
        match (action, id) {
            (Action::Terminal, _) => self.spawn(&self.config.terminal),
            (Action::Files, _) => self.spawn(&self.config.files),
            (Action::Browser, _) => self.spawn(&self.config.browser),
            (Action::Focus(dir), _) => self.focus_towards(dir),
            (Action::Push(dir), _) => self.push_towards(dir),
            (Action::Flip, _) => self.flip_split(),
            (Action::Tiling(to), _) => self.change_tiling(to),
            (Action::Promote, _) => self.promote(),
            (Action::FocusStep(by), _) => self.focus_step(by),
            (Action::Go(ws), _) => self.go_to(ws),
            (Action::Back, _) => self.go_back(),
            (Action::Urgent, _) => self.answer_call(),
            (Action::Graphics, _) => self.renew(),
            (Action::RestoreAll, _) => self.restore_all(),
            (Action::ScreenOff, _) => self.sleep_screen(),
            (Action::Overview, _) => self.toggle_map(),
            (Action::WalkBar, _) => self.walk_bar(),
            (Action::Dock(which), _) => self.dock_key(which),
            (Action::Timer(again), _) => if again { self.wind_timer() } else { self.turn_timer() },
            (Action::Control, _) => self.open_menu(Kind::Drop(BarPart::Control)),
            (Action::Awake, _) => self.toggle_awake(),
            (Action::Desktop, _) => self.show_desktop(!self.wm.bare),
            (Action::Vt(vt), _) => self.backend.change_vt(vt),
            (Action::Wallpaper(way), _) => self.next_wallpaper(way),
            (Action::Look(name), _) => self.wear(&name),
            (Action::Notes(what), _) => self.do_notes(what),
            (Action::Quit, _) => self.say_goodbye(),
            (Action::SwitchUser, _) => self.switch_user(),
            (Action::Apps, _) => self.open_menu(Kind::Apps),
            (Action::Windows, _) => self.open_menu(Kind::Windows),
            (Action::Power, _) => self.open_menu(Kind::Power),
            (Action::Settings, _) => self.open_menu(Kind::Settings),
            (Action::Page(name), _) => self.open_page(name),
            (Action::Clips, _) => self.open_menu(Kind::Clips),
            (Action::Run(command), _) => self.spawn(&command),
            (Action::Set(key, value), _) => {
                self.change(&key, &value);
                if key == "brightness" {
                    self.ui.stats.light = self.ui.stats.light.map(|_| self.config.screen.brightness);
                    self.quick(Level::Brightness);
                }
            }
            (Action::Zoom(zoom), _) => self.magnify(zoom),
            (Action::Pick, _) => self.pick_color(),
            (Action::Many(all), _) => all.into_iter().for_each(|one| self.run(one)),
            (Action::Mode(mode), _) => self.set_mode(mode),
            (Action::Drag, _) => if let Some(id) = self.under_mouse() { self.start_move(id) },
            (Action::Stretch, _) => if let Some(id) = self.under_mouse() { self.stretch(id) },
            (Action::Beside(by), _) => self.go_to((self.wm.ws as i32 + by).clamp(0, WORKSPACES as i32 - 1) as usize),
            (Action::Pocket(name, command), _) => self.pocket(&name, &command),
            (Action::Show(id), _) => if self.wm.get(id).is_some() { self.show(id) },
            (Action::Screenshot(area), _) => self.take_picture(area),
            (Action::Lock, _) if self.config.lock == crate::config::LOCKS[0] => self.lock_up(false),
            (Action::Lock, _) => self.spawn(&self.config.lock),
            (Action::Volume(by), _) => {
                let most = self.config.volume_most;
                let change = format!("{}%{}", by.abs(), if by < 0 { '-' } else { '+' });
                self.audio(&["set-volume", "-l", &format!("{}", most as f32 / 100.0), "@DEFAULT_AUDIO_SINK@", &change]);
                // what will come of it can be seen before it is done
                self.hear_first(false, |volume, _| *volume = (*volume as i32 + by).clamp(0, most.max(*volume as i32)) as u32);
                self.quick(Level::Volume);
                self.chime(|c| &c.volume);
            }
            (Action::Mute, _) => {
                self.audio(&["set-mute", "@DEFAULT_AUDIO_SINK@", "toggle"]);
                self.hear_first(false, |_, muted| *muted = !*muted);
                self.quick(Level::Volume);
            }
            (Action::MuteMic, _) => {
                self.audio(&["set-mute", "@DEFAULT_AUDIO_SOURCE@", "toggle"]);
                self.hear_first(true, |_, muted| *muted = !*muted);
                self.quick(Level::Mic);
            }
            (Action::Language(by), _) => {
                self.next_language(by);
                self.quick(Level::Language);
            }
            (Action::Player(what), _) => self.spawn(&format!("playerctl {what}")),
            (_, None) => {}
            (Action::Close, Some(id)) => self.close(id),
            (Action::Kill, Some(id)) => self.kill(id),
            (Action::Fullscreen, Some(id)) => {
                // a dialog doesn't fill the screen, the window behind it does
                let id = if self.wm.get(id).unwrap().above { self.wm.root(id) } else { id };
                if let Some(win) = self.wm.get(id).filter(|w| !w.above || w.fullscreen) {
                    self.set_fullscreen(id, !win.fullscreen);
                }
            }
            (Action::Maximize, Some(id)) => self.set_maximized(id, !self.wm.get(id).unwrap().maximized),
            (Action::Float, Some(id)) => self.toggle_float(id),
            (Action::Top, Some(id)) => self.toggle_top(id),
            (Action::Centre, Some(id)) => self.centre(id),
            (Action::Snap(edge), Some(id)) => self.snap_to(id, edge),
            (Action::Grow(w, h), Some(id)) => self.grow(id, w, h),
            (Action::Minimize, Some(id)) => self.minimize(id),
            (Action::Send { ws, follow }, Some(id)) => self.send_to(id, ws, follow),
            (Action::Step(by), Some(id)) => {
                let ws = (self.wm.ws as i32 + by).rem_euclid(WORKSPACES as i32) as usize;
                self.send_to(id, ws, true);
            }
        }
    }

    /// Saves a picture of the screen and puts it on the clipboard, with grim and slurp.
    fn take_picture(&self, area: Area) {
        let region = match area {
            Area::Pick => String::from("at=$(slurp -d) || exit; set -- -g \"$at\""),
            Area::Screen => String::new(),
            Area::Window if let Some(menu) = &self.ui.menu => format!("set -- -g '{},{} {}x{}'", menu.rect.loc.x, menu.rect.loc.y, menu.rect.size.w, menu.rect.size.h),
            Area::Window => match self.wm.front().and_then(|id| self.wm.get(id)).filter(|w| !w.fullscreen) {
                Some(win) => {
                    // without the gap around it
                    let area = win.area(self.output_size());
                    let r = crate::frame::whole(win.look(&self.config.look), area.size.w, area.size.h);
                    format!("set -- -g '{},{} {}x{}'", area.loc.x + r.loc.x, area.loc.y + r.loc.y, r.size.w, r.size.h)
                }
                None => String::new(),
            },
        };
        let chimes = &self.config.chimes;
        self.spawn(&picture_script(&region, &self.config.shots, chimes.command(&chimes.shot)));
    }

    /// Changes what the bar says about the speakers, or the microphone, until the real answer comes.
    fn hear_first(&mut self, mic: bool, change: impl FnOnce(&mut u32, &mut bool)) {
        let sound = &mut self.ui.stats.sound;
        if let Some(id) = if mic { &sound.microphones } else { &sound.speakers }.iter().find(|d| d.on).map(|d| d.id) {
            sound.show(id, change);
        }
        self.queue_redraw();
    }

    /// Runs wpctl, then has the bar show what came of it.
    pub fn audio(&self, args: &[&str]) {
        let mut command = std::process::Command::new("wpctl");
        command.args(args).stdin(std::process::Stdio::null());
        let poke = self.poke_stats.clone();
        ASKED.fetch_add(1, SeqCst);
        std::thread::spawn(move || {
            if let Err(err) = command.status() {
                tracing::warn!("wpctl: {err}");
            }
            ASKED.fetch_sub(1, SeqCst);
            poke.map(|p| p.send(()))
        });
    }

    // ---- menus

    /// The screen without the bar.
    pub fn menu_room(&self) -> crate::canvas::Px {
        let size = self.output_size();
        crate::bar::free_of_bar(&self.config.look, (size.w, size.h))
    }

    /// Where the menu of this part may be.
    pub fn drop_room(&self, part: BarPart) -> crate::canvas::Px {
        let room = self.menu_room();
        if matches!(part, BarPart::Dock(_)) { crate::dock::next_to(&self.config, room) } else { room }
    }

    /// Opens a page of the settings; the same one again closes them.
    pub fn open_page(&mut self, name: &str) {
        if !self.ui.typing_in_settings() || self.ui.panel_mut().is_some_and(|p| p.page_name() == name) {
            self.open_menu(Kind::Settings);
        }
        if let Some(panel) = self.ui.panel_mut() {
            panel.go_to(name);
        }
        self.queue_redraw();
    }

    /// Opens a menu; the same one again closes it.
    pub fn open_menu(&mut self, kind: Kind) {
        if kind != Kind::Settings {
            self.park(true);
        }
        let open = self.ui.menu.as_ref().map(|m| m.kind);
        let button = self.ui.button.take();
        self.drop_menu();
        if kind == Kind::Settings && self.ui.parked.is_some() {
            if self.ui.map.as_ref().is_some_and(|m| m.open()) {
                self.leave_map(self.wm.ws);
            }
            return self.call_settings();
        }
        if self.ui.map.as_ref().is_some_and(|m| m.open()) {
            self.leave_map(self.wm.ws);
        }
        if open != Some(kind) && self.output.is_some() {
            let (screen, look) = (self.menu_room(), &self.config.look.clone());
            let time = look.menu_time as u32;
            // the same one may still be on its way out
            let there = self.ui.menu_gone.take_if(|(m, _)| m.kind == kind).map_or(0.0, |(_, run)| 1.0 - run.at(self.time()));
            let run = Run::new(self.time(), if kind == Kind::Windows { time / 2 } else { time }, look).after(1.0 - there);
            let mut menu = match kind {
                Kind::Apps => {
                    let apps = installed(&self.config.terminal);
                    if self.config.dock.on {
                        self.dock.learn(apps.clone());
                    }
                    Menu::apps(apps, look, screen, run)
                }
                Kind::Windows => Menu::windows(&self.wm, look, screen, run),
                Kind::Clips => Menu::clips(self.clips.items(look.lists.clips as usize), look, screen, run),
                Kind::Settings => {
                    let app = self.wm.front().and_then(|id| self.wm.get(id)).map(|w| w.app_id()).unwrap_or_default();
                    let around = Around { modes: self.modes(), fonts: self.fonts.families(), facts: self.facts(), app };
                    self.look_for_sound();
                    self.look_for_me();
                    let mut panel = Panel::new(&self.config, around, Menu::less(screen, crate::frame::rim(look)));
                    if self.config.settings_page == FirstPage::Last {
                        panel.begin_at(self.last_page);
                    }
                    Menu::settings(panel, crate::own::Stand::new(self.wm.ws, self.ui.put), look, screen, run)
                }
                Kind::Choose => match self.browser(screen, run) { Some(menu) => menu, None => return },
                Kind::Power => Menu::power(look, screen, run),
                Kind::Share => {
                    let (title, items) = self.share_items();
                    Menu::question(kind, &title, items, look, screen, run)
                }
                Kind::Hangs(id) => {
                    let (title, items) = self.stuck_items(id);
                    Menu::question(kind, &title, items, look, screen, run)
                }
                Kind::Drop(part) => {
                    self.before_drop(part);
                    let screen = self.drop_room(part);
                    let at = self.pointer.current_location().to_i32_floor::<i32>();
                    let anchor = if matches!(part, BarPart::Desktop | BarPart::Icon | BarPart::Title(_) | BarPart::Widget(_)) { crate::canvas::px(at.x, at.y, 0, 0) } else {
                        // without a button of its own the control center is in the corner where the bar ends
                        let corner = || match part {
                            BarPart::Control => crate::canvas::px(screen.loc.x + screen.size.w, if look.bar == crate::config::Bar::Bottom { screen.loc.y + screen.size.h } else { screen.loc.y }, 0, 0),
                            _ => screen,
                        };
                        let there = if let BarPart::Dock(id) = part { self.dock.place_of(id) } else { self.ui.place_of(part, (at.x, at.y)) };
                        there.unwrap_or_else(corner)
                    };
                    Menu::drop(part, anchor, self.drop_items(part), look, screen, run)
                }
            };
            self.end_drag();
            let part = match kind { Kind::Apps => Some(BarPart::Apps), Kind::Power => Some(BarPart::Power), _ => None };
            menu.hang_on(part.and_then(|part| self.ui.place_of(part, (0, 0))), screen);
            menu.button = menu.button.or(button);
            let mods = self.keyboard.modifier_state();
            menu.held = (mods.alt, mods.ctrl, mods.logo);
            if let Some((names, size)) = menu.wanted_icons() {
                self.fetch_icons(names, size);
            }
            self.ui.menu = Some(menu);
        }
        self.refocus();
        self.pointer_moved();
    }

    /// Takes the menu away; its picture goes slower.
    pub fn drop_menu(&mut self) {
        if self.ui.menu.as_ref().is_some_and(|m| m.kind == Kind::Share) {
            // closing it without an answer is a no
            self.take_ask();
        }
        if let Some(Kind::Drop(part)) = self.ui.menu.as_ref().map(|m| m.kind) {
            self.after_drop(part);
            self.opened.back = false;
        }
        if let Some((menu, panel)) = self.ui.menu.as_ref().and_then(|m| Some((m, m.panel.as_ref()?))) {
            match panel.folder() {
                Some(dir) => self.ui.browsed = Some(dir),
                None => (self.last_page, self.ui.put) = (panel.page(), menu.stand.put),
            }
        }
        if let Some(menu) = self.ui.menu.take()
            && self.config.look.menus().1 != Effect::Off
        {
            let (look, now) = (&self.config.look, self.time());
            let time = look.menu_time as u32 * 2 / 3;
            let run = Run::new(now, if menu.kind == Kind::Windows { time / 2 } else { time }, look).after(menu.open.at(now));
            self.ui.menu_gone = Some((menu, run));
        }
    }

    /// The settings aren't in the way of anything, and stay.
    pub fn close_menu(&mut self) {
        if !self.ui.busy() {
            return;
        }
        self.stop_repeat();
        self.drop_menu();
        self.refocus();
        self.pointer_moved();
    }

    pub fn menu_key(&mut self, key: Key) {
        let Some(menu) = &mut self.ui.menu else { return };
        match key {
            Key::Copy | Key::Cut => {
                if let Some(text) = menu.marked() {
                    if key == Key::Cut {
                        menu.put("");
                    }
                    self.copy(text.into());
                }
                return self.queue_redraw();
            }
            Key::Paste => return self.paste_here(),
            _ => {}
        }
        let more = if key == Key::More { menu.more() } else { None };
        let key = if key == Key::More && menu.kind != Kind::Choose { Key::Choose } else { key };
        if let Some(more) = more {
            self.choose(more);
        } else if key == Key::Close && self.opened.back {
            self.act(Act::Into(BarPart::Control));
        } else if key == Key::Close {
            if menu.is_window() {
                if !menu.panel.as_mut().is_some_and(|p| p.back()) {
                    self.close_settings();
                }
            } else {
                self.close_menu();
            }
        } else if let Some(choice) = menu.key(key) {
            self.choose(choice);
        } else if key == Key::Choose && menu.kind == Kind::Windows {
            // Alt was let go with nothing to switch to
            self.close_menu();
        }
        self.queue_redraw();
    }

    /// Gives a setting a new value: `8`, `+2`, `-2`, or `toggle`.
    pub fn change(&mut self, key: &str, value: &str) {
        // through the file, so what is in it and what is on screen can't be two things
        let saved = self.config.changed(key, value).and_then(|value| {
            self.config.store(key, &value).map_err(|err| format!("{}: {err}", Config::path().display()))
        });
        self.settle(saved);
    }

    /// Something in the file was changed, or couldn't be.
    pub fn settle(&mut self, saved: Result<(), String>) {
        match (saved, self.ui.panel_mut()) {
            (Ok(()), _) => self.reload(),
            (Err(err), Some(panel)) => panel.wrong(err),
            (Err(err), None) => self.say("The settings stay as they are", &err),
        }
        self.queue_redraw();
    }

    /// Settings go back to how they were at first, or that is taken back.
    fn reset(&mut self, which: &Reset) {
        let done = resets::plan(which).and_then(|new| {
            let then = Config::parse(&new).0;
            // nobody should end up with a screen they can't read
            for key in RISKY {
                if then.value(key) != self.config.value(key) {
                    self.try_out(key);
                }
            }
            resets::carry_out(which, new)
        });
        self.settle(done);
    }

    /// Puts a whole look on, or saves the one there is.
    fn wear(&mut self, name: &str) {
        let done = match name.split_once(' ') {
            Some(("save", name)) => looks::save(&self.config, name),
            _ if name == "next" => looks::wear(&self.config, &looks::next(&self.config)),
            _ => looks::wear(&self.config, name),
        };
        self.ui.dressing = done.is_ok();
        self.settle(done);
        self.ui.dressing = false;
        if let Some(panel) = self.ui.panel_mut() {
            panel.dressed();
        }
    }

    pub fn choose(&mut self, choice: Choice) {
        let place = |err| format!("{}: {err}", Config::path().display());
        if self.ui.menu.as_ref().is_some_and(|m| m.kind == Kind::Choose) {
            // back to the settings, which get what was chosen
            self.close_menu();
            if choice == Choice::Close {
                return;
            }
        }
        match &choice {
            Choice::Set(key, value) => {
                if RISKY.contains(key) && self.config.value(key) != *value {
                    self.try_out(key);
                }
                self.change(key, value);
                return self.show_off(key);
            }
            Choice::Sound(key, value) => {
                if let Some(ask) = self.ui.panel_mut().and_then(|p| p.sound(key, value)) {
                    self.audio(&ask.iter().map(String::as_str).collect::<Vec<_>>());
                }
                return self.queue_redraw();
            }
            Choice::Account(key, value) => {
                self.change_me(key, value.clone());
                return self.queue_redraw();
            }
            Choice::Lines(key, lines) => return self.settle(self.config.save_lines(key, lines).map_err(place)),
            Choice::SaveTheme(name) => return self.settle(self.config.save_theme(name)),
            Choice::Look(name) => return self.wear(&name.clone()),
            Choice::Reset(which) => return self.reset(which),
            Choice::Forget(which) => return self.forget_clip(which.clone()),
            Choice::Remember => {
                self.change("clips", "50");
                return self.renew_clips();
            }
            Choice::Act(act) => return self.act(act.clone()),
            Choice::Browse(key) => return self.browse(key),
            Choice::Close => {
                // whatever was being typed counts
                self.park(false);
                return self.close_settings();
            }
            _ => {}
        }
        let ask = self.take_ask();
        self.close_menu();
        self.leave_bar();
        match choice {
            Choice::Set(..) | Choice::Sound(..) | Choice::Account(..) | Choice::Lines(..) | Choice::SaveTheme(_) | Choice::Look(_) | Choice::Reset(_) | Choice::Act(_) | Choice::Close | Choice::Browse(_) | Choice::Forget(_) | Choice::Remember => {}
            Choice::Clip(text) => self.copy(text),
            Choice::Share(what) => if let (Some(what), Some(ask)) = (what, ask) { self.share(what, ask) },
            Choice::EditConfig => self.spawn(&format!("xdg-open {}", quoted(&Config::path().display().to_string()))),
            Choice::Run(command) => self.spawn(&command),
            Choice::RunIn(command) => {
                // what it says can still be read when it is done, stopped with Ctrl+C, or nothing the shell understands
                let stays = quoted("trap : INT; sh -c \"$1\"; exec \"${SHELL:-sh}\"");
                self.spawn(&format!("{} -e sh -c {stays} sh {}", self.config.terminal, quoted(&command)));
            }
            Choice::App(id, command) => {
                crate::launch::Used::note(&id);
                self.spawn(&command);
            }
            Choice::Copy(text) => self.copy(text.into()),
            Choice::Web(address) => self.spawn(&format!("xdg-open {}", quoted(&address))),
            Choice::Window(id) => self.show(id),
            Choice::Power(Power::Lock) => self.run(Action::Lock),
            Choice::Power(Power::User) => self.switch_user(),
            Choice::Power(Power::LogOut) => self.say_goodbye(),
            Choice::Power(Power::Screen) => self.sleep_screen(),
            Choice::Power(Power::Suspend) => self.spawn("systemctl suspend"),
            Choice::Power(Power::Hibernate) => self.spawn("systemctl hibernate"),
            Choice::Power(Power::Firmware) => self.spawn("systemctl reboot --firmware-setup"),
            Choice::Power(Power::Restart) => self.spawn("systemctl reboot"),
            Choice::Power(Power::ShutDown) => self.spawn("systemctl poweroff"),
        }
    }

    /// The settings window plays the animation that has just been chosen in it.
    fn show_off(&mut self, key: &str) {
        let (look, now) = (&self.config.look, self.time());
        let (effect, way, goes, time) = match key {
            "open" | "open_from" | "open_time" | "open_curve" => (look.opens(), look.open_from, false, look.open_time),
            "close" | "close_to" | "close_time" | "close_curve" => (look.closes(), look.close_to, true, look.close_time),
            "menu_open" | "menu_from" | "menu_time" | "calm" | "speed" | "curve" => (look.menus().0, look.menu_from, false, look.menu_time),
            "menu_close" => (look.menus().1, look.menu_from, true, look.menu_time * 2 / 3),
            "pop_size" => (Effect::Pop, look.open_from, false, look.open_time),
            "slide_by" => (Effect::Slide, look.open_from, false, look.open_time),
            key if key.starts_with("runes_") => (Effect::Runes, look.open_from, false, look.open_time),
            "notes_open" | "notes_close" | "notes_from" | "notes" | "notes_style" | "notes_width" | "notes_lines" | "notes_picture" | "notes_countdown" | "notes_margin" => {
                // the one before goes first, or it would only change its words
                self.drop_note(u32::MAX, Gone::Dismissed);
                return self.say("A notification", "This is how it comes and goes. It says what a program has to tell you, and it is only here to show you how it looks.");
            }
            _ => return,
        };
        let run = Run::new(now, time as u32, look);
        let pulled = matches!(settings::find(key).map(|s| s.what), Some(What::Number(..)));
        if let Some(menu) = self.ui.window_mut()
            // while a number is being pulled the one that runs goes on
            && !(pulled && menu.demo.is_some_and(|d| !d.3.over(now)))
        {
            menu.demo = (effect != Effect::Off).then_some((effect, way, goes, run));
        }
        self.queue_redraw();
    }

    pub fn stop_repeat(&mut self) {
        if let Some((_, timer)) = self.repeat.take() {
            self.handle.remove(timer);
        }
    }

    fn start_repeat(&mut self, code: Keycode, held: Held) {
        self.stop_repeat();
        let timer = Timer::from_duration(Duration::from_millis(self.config.repeat_delay as u64));
        let mut waited = false;
        let added = self.handle.insert_source(timer, move |due, _, state| {
            // after a hiccup the key may be up already, and the news of it is still behind us
            waited = !waited && due.elapsed() > Duration::from_millis(50);
            if waited {
                return TimeoutAction::ToDuration(Duration::from_millis(1));
            }
            match held.clone() {
                Held::Menu(key) => state.menu_key(key),
                Held::Write(stroke, key) => state.dictate(stroke.again(), key),
                Held::Action(action) => state.run(action),
                Held::Bar(sym) => state.walk_key(sym),
                Held::Gate(key) => state.gate_key(key),
                Held::Heard(..) | Held::Again(_) | Held::Release(_) | Held::Desk(_) | Held::Map(_) | Held::Icons => {}
            }
            TimeoutAction::ToDuration(Duration::from_millis(1000 / state.config.repeat_rate.max(1) as u64))
        });
        self.repeat = added.ok().map(|timer| (code, timer));
    }

    pub fn input<B: InputBackend>(&mut self, event: InputEvent<B>) {
        let pointer = self.pointer.clone();
        let serial = SERIAL_COUNTER.next_serial();
        match event {
            InputEvent::Keyboard { event } => self.on_key(event.key_code(), event.state(), event.time_msec()),
            InputEvent::PointerMotion { event } => {
                self.on_motion(event.delta(), event.delta_unaccel(), event.time())
            }
            InputEvent::PointerMotionAbsolute { event } => {
                let at = event.position_transformed(self.output_size());
                self.moved();
                self.on_motion_to(at, event.time_msec())
            }
            InputEvent::PointerButton { event } => self.on_button(event.button_code(), event.state(), event.time_msec()),
            InputEvent::PointerAxis { event } => {
                let mut frame = AxisFrame::new(event.time_msec()).source(event.source());
                let mut notches = 0.0;
                for axis in [Axis::Horizontal, Axis::Vertical] {
                    let steps = event.amount_v120(axis);
                    let amount = event.amount(axis).unwrap_or_else(|| steps.unwrap_or(0.0) * 15.0 / 120.0);
                    let mouse = &self.config.mouse;
                    let much = if event.source() == AxisSource::Finger { mouse.pad_scroll } else { mouse.scroll } as f64;
                    let (amount, steps) = (amount * much, steps.map(|s| s * much));
                    if amount != 0.0 {
                        frame = frame.relative_direction(axis, event.relative_direction(axis)).value(axis, amount);
                        if let Some(steps) = steps {
                            frame = frame.v120(axis, steps as i32);
                        }
                    } else if event.source() == AxisSource::Finger {
                        frame = frame.stop(axis);
                    }
                    if axis == Axis::Vertical {
                        // fingers have no clicks. This far is one, as a click takes lists two lines on: they go as far as the fingers
                        notches = steps.map_or(amount / (2 * CH) as f64, |steps| steps / 120.0);
                    }
                }
                self.on_axis(frame, notches);
            }
            InputEvent::GestureSwipeBegin { event } => {
                let (time, fingers) = (event.time_msec(), event.fingers());
                if !self.swipe_begins(fingers) {
                    pointer.gesture_swipe_begin(self, &GestureSwipeBeginEvent { serial, time, fingers })
                }
            }
            InputEvent::GestureSwipeUpdate { event } => {
                let (time, delta) = (event.time_msec(), event.delta());
                if !self.swipe_goes((delta.x, delta.y)) {
                    pointer.gesture_swipe_update(self, &GestureSwipeUpdateEvent { time, delta })
                }
            }
            InputEvent::GestureSwipeEnd { event } => {
                let (time, cancelled) = (event.time_msec(), event.cancelled());
                if !self.swipe_ends(cancelled) {
                    pointer.gesture_swipe_end(self, &GestureSwipeEndEvent { serial, time, cancelled })
                }
            }
            InputEvent::GesturePinchBegin { event } => {
                let (time, fingers) = (event.time_msec(), event.fingers());
                pointer.gesture_pinch_begin(self, &GesturePinchBeginEvent { serial, time, fingers })
            }
            InputEvent::GesturePinchUpdate { event } => {
                let (time, delta, scale, rotation) = (event.time_msec(), event.delta(), event.scale(), event.rotation());
                pointer.gesture_pinch_update(self, &GesturePinchUpdateEvent { time, delta, scale, rotation })
            }
            InputEvent::GesturePinchEnd { event } => {
                let (time, cancelled) = (event.time_msec(), event.cancelled());
                pointer.gesture_pinch_end(self, &GesturePinchEndEvent { serial, time, cancelled })
            }
            InputEvent::GestureHoldBegin { event } => {
                let (time, fingers) = (event.time_msec(), event.fingers());
                pointer.gesture_hold_begin(self, &GestureHoldBeginEvent { serial, time, fingers })
            }
            InputEvent::GestureHoldEnd { event } => {
                let (time, cancelled) = (event.time_msec(), event.cancelled());
                pointer.gesture_hold_end(self, &GestureHoldEndEvent { serial, time, cancelled })
            }
            InputEvent::SwitchToggle { event } if event.switch() == Some(Switch::Lid) => self.lid(event.state() == SwitchState::On),
            // shortcut: no touchscreen or drawing tablet; add when there is one to test with
            _ => {}
        }
    }

    /// Super, or Alt when running in a window: the desktop around it keeps Super.
    fn mods(&self, mut mods: ModifiersState) -> ModifiersState {
        if self.backend.is_window() {
            (mods.logo, mods.alt) = (mods.alt, false);
        }
        mods
    }

    /// Lets go of every key, for when the releases will never come.
    pub fn release_keys(&mut self) {
        let time = self.time().as_millis() as u32;
        for code in self.keyboard.pressed_keys() {
            self.on_key(code, KeyState::Released, time);
        }
    }

    pub fn on_key(&mut self, code: Keycode, state: KeyState, time: u32) {
        let early = self.lock.gate.as_ref().is_some_and(|g| self.time() < g.free);
        self.touched();
        if early && state == KeyState::Pressed {
            // it only says that somebody is back
            self.held_keys.insert(code);
            return self.unlock_own();
        }
        let keyboard = self.keyboard.clone();
        let serial = SERIAL_COUNTER.next_serial();
        if self.repeat.as_ref().is_some_and(|(held, _)| *held == code || state == KeyState::Pressed) {
            self.stop_repeat();
        }
        let mut tapped = None;
        let did = keyboard.input(self, code, state, serial, time, |this, mods, key| {
            let sym = key.raw_latin_sym_or_raw_current_sym();
            // a key like Super does something of its own when nothing else happened while it was down
            let tap = this.tap.take();
            // where a password goes there are no modes
            let mode = if this.barred() { String::new() } else { this.mode.clone() };
            if state == KeyState::Released {
                // keys like Ctrl and Space may have switched the input method
                if sym.is_some_and(|sym| sym.is_modifier_key()) && let Some(line) = &this.lines.ime {
                    line.look();
                }
                if tap == Some(code) && !this.barred() && !this.ui.busy() {
                    // both of a kind are the same here
                    let left = |sym: Keysym| match sym { Keysym::Super_R => Keysym::Super_L, Keysym::Alt_R => Keysym::Alt_L, Keysym::Control_R => Keysym::Control_L, Keysym::Shift_R => Keysym::Shift_L, _ => sym };
                    tapped = sym.and_then(|sym| this.config.binds.find(&mode, ModifiersState::default(), left(sym), true)).map(|b| b.action.clone());
                }
                if let Some(action) = this.on_release.remove(&code) {
                    this.held_keys.remove(&code);
                    return FilterResult::Intercept(Some(Held::Release(action)));
                }
                // letting go of Alt picks the window, or of whatever else was held to open the list
                let holds = |held: (bool, bool, bool)| held.0 && mods.alt || held.1 && mods.ctrl || held.2 && mods.logo;
                if this.ui.menu.as_ref().is_some_and(|m| m.kind == Kind::Windows && m.held != Default::default() && !holds(m.held)) {
                    this.held_keys.remove(&code);
                    return FilterResult::Intercept(Some(Held::Menu(Key::Choose)));
                }
                return if this.held_keys.remove(&code) {
                    // some keys only do something once they are up again, such as Shift for the other input method
                    FilterResult::Intercept(this.dictates().then(|| Held::Write(Stroke::new(code, key.modified_sym(), *mods, false), None)))
                } else {
                    FilterResult::Forward
                };
            }
            // the sign changes while Ctrl is still down; whoever switches has until the line has woken up
            if sym.is_some_and(|sym| may_switch(sym, mods)) && let Some(line) = &this.lines.ime {
                line.look();
            }
            // Ctrl+Alt+F1 only turns into a VT key once the modifiers are applied
            let vt = vt_key(key.modified_sym());
            let away = vt.is_some();
            let real = this.mods(*mods);
            let bind = sym.filter(|_| !away).and_then(|sym| this.config.binds.find(&mode, real, sym, false)).cloned();
            let after = sym.filter(|_| !away).and_then(|sym| this.config.binds.find(&mode, real, sym, true)).cloned();
            let (locked, repeat) = bind.as_ref().map_or((false, false), |b| (b.locked, b.repeat));
            let mut action = vt.or(bind.map(|b| b.action));
            // there is always a way out of a mode
            if action.is_none() && !mode.is_empty() && sym == Some(Keysym::Escape) && !this.ui.busy() {
                action = Some(Action::Mode(String::new()));
            }
            if sym.is_some_and(|s| s.is_modifier_key()) {
                this.tap = Some(code);
            }
            if this.lock.on && !locked && !matches!(action, Some(Action::Vt(_) | Action::Volume(_) | Action::Mute | Action::MuteMic | Action::Player(_))) {
                if this.lock.gate.is_some() {
                    this.held_keys.insert(code);
                    return FilterResult::Intercept(Key::from(*mods, key.modified_sym(), sym).map(Held::Gate));
                }
                // the way out if the lock itself has died
                if action != Some(Action::Lock) || this.lock.surface.as_ref().is_some_and(|s| s.alive()) {
                    return FilterResult::Forward;
                }
            }
            if this.asks.gate.is_some() && !this.lock.on && !locked && !matches!(action, Some(Action::Vt(_) | Action::Volume(_) | Action::Mute | Action::MuteMic | Action::Player(_) | Action::Lock)) {
                this.held_keys.insert(code);
                return FilterResult::Intercept(Key::from(*mods, key.modified_sym(), sym).map(Held::Gate));
            }
            if this.ui.menu.as_ref().and_then(|m| m.panel.as_ref()).is_some_and(|p| p.listening()) && !away && !this.lock.on {
                this.held_keys.insert(code);
                return FilterResult::Intercept(key.raw_latin_sym_or_raw_current_sym().map(|sym| Held::Heard(this.mods(*mods), sym)));
            }
            // the keys of a keyboard that are for sound and light type nothing
            let over = action.as_ref().is_some_and(|a| a.over_menus() || sym.is_some_and(|s| s.raw() >= 0x1008_0000));
            // beside the settings every shortcut does what it always does
            let beside = this.ui.typing_in_settings() && (action.is_some() || this.lens.picking.is_some());
            if this.ui.menu.is_some() && !over && !beside && this.picker().is_none() {
                // everything typed is for the menu
                this.held_keys.insert(code);
                let asked = Key::from(*mods, key.modified_sym(), sym);
                return FilterResult::Intercept(if this.dictates() { Some(Held::Write(Stroke::new(code, key.modified_sym(), *mods, true), asked)) } else { asked.map(Held::Menu) });
            }
            // a film may have started meanwhile
            if this.ui.walk.is_some() && this.bar_covered() {
                this.leave_bar();
            }
            if this.ui.walk.is_some() && !this.lock.on && action != Some(Action::WalkBar) && let Some(sym) = sym.filter(|s| !s.is_modifier_key()) {
                if action.is_none() && !mods.ctrl && !mods.alt && this.walk_wants(sym) {
                    this.held_keys.insert(code);
                    return FilterResult::Intercept(Some(Held::Bar(sym)));
                }
                // somebody goes on typing, or uses a shortcut
                this.leave_bar();
            }
            if sym == Some(Keysym::Escape) && this.carries() {
                this.held_keys.insert(code);
                return FilterResult::Intercept(Some(Held::Icons));
            }
            if this.lens.picking.is_some() && sym == Some(Keysym::Escape) {
                this.held_keys.insert(code);
                return FilterResult::Intercept(Some(Held::Action(Action::Pick)));
            }
            let map = this.ui.map.as_ref().is_some_and(|m| m.open()) && !this.lock.on;
            if map && action.as_ref().is_none_or(|a| !a.over_the_map()) {
                this.held_keys.insert(code);
                return FilterResult::Intercept(Some(key.modified_sym()).filter(|sym| !sym.is_modifier_key()).map(Held::Map));
            }
            if let Some(after) = after.filter(|b| !b.on_modifier()) {
                this.on_release.insert(code, after.action);
                if action.is_none() {
                    this.held_keys.insert(code);
                    return FilterResult::Intercept(None);
                }
            }
            match action {
                None if this.desk_wants(sym, *mods == ModifiersState { caps_lock: mods.caps_lock, num_lock: mods.num_lock, serialized: mods.serialized, ..Default::default() }, mods.ctrl) => {
                    this.held_keys.insert(code);
                    FilterResult::Intercept(sym.map(Held::Desk))
                }
                Some(action) => {
                    this.held_keys.insert(code);
                    FilterResult::Intercept(Some(if repeat { Held::Again(action) } else { Held::Action(action) }))
                }
                None => {
                    if let Some(id) = this.wm.focused().filter(|_| sym.is_some_and(|s| !s.is_modifier_key())) {
                        this.wm.touch(id);
                        this.knock(id, false);
                    }
                    FilterResult::Forward
                }
            }
        });
        let caps = self.keyboard.modifier_state().caps_lock;
        if std::mem::replace(&mut self.ui.caps, caps) != caps {
            self.quick(Level::Caps);
        }
        match did.flatten() {
            Some(Held::Menu(key)) => {
                if state == KeyState::Pressed && key.repeats() {
                    self.start_repeat(code, Held::Menu(key));
                }
                self.menu_key(key);
            }
            Some(Held::Write(stroke, key)) => {
                if key.is_some_and(Key::repeats) {
                    self.start_repeat(code, Held::Write(stroke, key));
                }
                self.dictate(stroke, key);
            }
            Some(Held::Gate(key)) => {
                if state == KeyState::Pressed && key.repeats() {
                    self.start_repeat(code, Held::Gate(key));
                }
                self.gate_key(key);
            }
            Some(Held::Heard(mods, sym)) => {
                if let Some(keys) = crate::keys::pressed(mods, sym)
                    && let Some(choice) = self.ui.menu.as_mut().and_then(|m| m.panel.as_mut()).and_then(|p| p.heard(&keys))
                {
                    self.choose(choice);
                }
                self.queue_redraw();
            }
            Some(Held::Again(action)) => {
                self.start_repeat(code, Held::Action(action.clone()));
                self.run(action);
            }
            Some(Held::Action(action)) => {
                if matches!(action, Action::Volume(_) | Action::Zoom(Zoom::By(_))) {
                    self.start_repeat(code, Held::Action(action.clone()));
                }
                self.run(action);
            }
            Some(Held::Release(action)) => self.run(action),
            Some(Held::Desk(sym)) => self.desk_key(sym),
            Some(Held::Map(sym)) => self.map_key(sym),
            Some(Held::Icons) => {
                self.put_back();
                self.pointer_moved();
            }
            Some(Held::Bar(sym)) => {
                // held down, only the arrows go on
                if matches!(sym, Keysym::Left | Keysym::Right | Keysym::Up | Keysym::Down) {
                    self.start_repeat(code, Held::Bar(sym));
                }
                self.walk_key(sym);
            }
            None => {}
        }
        if let Some(action) = tapped {
            self.run(action);
        }
        // a key may have changed it
        self.show_language();
    }

    /// The bar says which layout is on, where there is more than one.
    pub fn show_language(&mut self) {
        if !self.config.keyboard.contains(',') && self.ui.language.is_empty() {
            return;
        }
        let on = self.keyboard.clone().with_xkb_state(self, |c| c.xkb().lock().unwrap().active_layout().0 as usize);
        let all: Vec<&str> = self.config.keyboard.split(',').collect();
        let now = if all.len() < 2 { String::new() } else { all.get(on).map_or(String::new(), |l| l.trim().to_uppercase()) };
        if now != self.ui.language {
            self.ui.language = now;
            self.queue_redraw();
        }
    }

    fn next_language(&mut self, by: i32) {
        self.keyboard.clone().with_xkb_state(self, |mut c| if by < 0 { c.cycle_prev_layout() } else { c.cycle_next_layout() });
        self.show_language();
    }

    pub fn lock_numbers(&mut self, on: bool) {
        let keyboard = self.keyboard.clone();
        let mods = ModifiersState { num_lock: on, ..keyboard.modifier_state() };
        keyboard.set_modifier_state(mods);
        self.backend.set_leds(keyboard.led_state());
        // whoever has the keyboard hears about it
        if let Some(focus) = keyboard.current_focus() {
            let (seat, mods) = (self.seat.clone(), keyboard.modifier_state());
            smithay::input::keyboard::KeyboardTarget::modifiers(&focus, &seat, self, mods, SERIAL_COUNTER.next_serial());
        }
    }

    pub fn set_mode(&mut self, mode: String) {
        if !mode.is_empty() && !self.config.binds.has_mode(&mode) {
            self.say(&format!("There is no mode called {mode}"), "A mode needs shortcuts, such as bind = [name] h = narrower");
            return;
        }
        self.mode = mode;
        self.queue_redraw();
    }

    /// The window the mouse is on, its frame included.
    fn under_mouse(&self) -> Option<u64> {
        self.window_at(&self.hit(self.pointer.current_location())).map(|id| self.wm.holder(id))
    }

    /// Changes the size with the corner that is nearest to the mouse.
    fn stretch(&mut self, id: u64) {
        let r = self.wm.get(id).unwrap().rect;
        let (x, y) = cell_at(self.pointer.current_location());
        let (left, top) = (x < r.x + r.w / 2, y < r.y + r.h / 2);
        self.start_resize(id, Edges { left, right: !left, top, bottom: !top });
    }

    /// A shortcut with the mouse, if there is one for this. Returns whether there was.
    /// The magnifier works wherever the pointer is, and needs no keys while a color is picked.
    fn wheel_zooms(&mut self, notches: f64) -> bool {
        let mods = self.mods(self.keyboard.modifier_state());
        let zoom = match self.config.binds.find(&self.mode, mods, crate::keys::scroll(notches > 0.0), false).map(|b| &b.action) {
            Some(Action::Zoom(zoom)) => *zoom,
            _ if self.lens.picking.is_some() => Zoom::By(-notches.signum() as i32),
            _ => return false,
        };
        if !self.lock.on {
            self.magnify(zoom);
        }
        !self.lock.on
    }

    fn mouse_bind(&mut self, sym: Keysym) -> bool {
        if self.ui.busy() || self.barred() {
            return false;
        }
        let mods = self.mods(self.keyboard.modifier_state());
        let Some(action) = self.config.binds.find(&self.mode, mods, sym, false).map(|b| b.action.clone()) else { return false };
        if matches!(action, Action::Drag | Action::Stretch) && matches!(self.hit(self.pointer.current_location()), Hit::Menu(_)) {
            self.unpark();
            self.refocus();
            if action == Action::Drag {
                self.start_settings();
            }
            return true;
        }
        // taking a window along only makes sense where there is one
        if matches!(action, Action::Drag | Action::Stretch) && self.under_mouse().is_none() {
            return false;
        }
        self.run(action);
        true
    }

    pub fn clamp_to_output(&self, at: Point<f64, Logical>) -> Point<f64, Logical> {
        let size = self.output_size();
        (at.x.clamp(0.0, size.w as f64 - 1.0), at.y.clamp(0.0, size.h as f64 - 1.0)).into()
    }

    pub fn hit(&self, at: Point<f64, Logical>) -> Hit {
        let Some(output) = &self.output else { return Hit::Nothing };
        let screen = self.output_size();
        let (x, y) = (at.x.floor() as i32, at.y.floor() as i32);
        if let Some(gate) = &self.lock.gate {
            return Hit::Gate(gate.spot_at(x, y));
        }
        if self.lock.on {
            let under = self.lock.surface.as_ref().and_then(|s| {
                under_from_surface_tree(s.wl_surface(), at, (0, 0), WindowSurfaceType::ALL)
            });
            return under.map_or(Hit::Nothing, |(surface, origin)| Hit::App(surface, origin.to_f64()));
        }
        if let Some(gate) = &self.asks.gate {
            return Hit::Gate(gate.spot_at(x, y));
        }
        if let Some(hit) = self.picker().and_then(|l| {
            let origin = layer_map_for_output(output).layer_geometry(&l)?.loc;
            let (surface, offset) = l.surface_under(at - origin.to_f64(), WindowSurfaceType::ALL)?;
            Some(Hit::App(surface, (origin + offset).to_f64()))
        }) {
            return hit;
        }
        // a note may be a warning, or ask about what was just set
        if let Some(hit) = self.ui.notes.iter().find_map(|n| Some(Hit::Note(n.id(), n.part_at(x, y)?))) {
            return hit;
        }
        if let Some(menu) = self.ui.menu.as_ref().filter(|m| !m.is_window() || m.holds()) {
            return Hit::Menu(menu.line_at(x, y));
        }
        if self.ui.map.as_ref().is_some_and(|m| m.open()) {
            let bar = self.config.look.bar != crate::config::Bar::Off && bar_strip(&self.config.look, (screen.w, screen.h)).contains((x, y));
            return if bar { Hit::Bar(self.ui.bar_part((x, y))) } else { Hit::Map };
        }
        let on_layer = |layer: Layer| {
            let map = layer_map_for_output(output);
            map.layers_on(layer).rev().find_map(|l| {
                let origin = map.layer_geometry(l)?.loc;
                let (surface, offset) = l.surface_under(at - origin.to_f64(), WindowSurfaceType::ALL)?;
                Some(Hit::App(surface, (origin + offset).to_f64()))
            })
        };
        if let Some(hit) = on_layer(Layer::Overlay) {
            return hit;
        }
        let loose = |w: &smithay::xwayland::X11Surface| {
            let (surface, origin) = under_from_surface_tree(&w.wl_surface()?, at, w.geometry().loc, WindowSurfaceType::ALL)?;
            Some(Hit::App(surface, origin.to_f64()))
        };
        if let Some(hit) = self.x11.loose.iter().rev().find_map(loose) {
            return hit;
        }
        let windows = self.wm.visible();
        let in_window = |win: &crate::shell::Win, kinds| {
            let origin = win.origin(screen);
            let (surface, offset) = win.window.surface_under(at - origin.to_f64(), kinds)?;
            Some(Hit::App(surface, (origin + offset).to_f64()))
        };
        let popups = WindowSurfaceType::POPUP | WindowSurfaceType::SUBSURFACE;
        if let Some(hit) = windows.iter().find_map(|w| in_window(w, popups)) {
            return hit;
        }
        if !self.wm.has_fullscreen() {
            if let Some(hit) = on_layer(Layer::Top) {
                return hit;
            }
            if self.bar_there() && bar_strip(&self.config.look, (screen.w, screen.h)).contains((x, y)) {
                return Hit::Bar(self.ui.bar_part((x, y)));
            }
            if let Some(thing) = self.dock.at(x, y) {
                return Hit::Dock(thing);
            }
        }
        let own = self.settings_at((x, y));
        for win in windows {
            if let Some(own) = own.filter(|own| !own.stand.is_under(win)) {
                return Hit::Menu(own.line_at(x, y));
            }
            if win.fullscreen {
                let main = WindowSurfaceType::TOPLEVEL | WindowSurfaceType::SUBSURFACE;
                return in_window(win, main).unwrap_or(Hit::Frame(win.id, None));
            }
            let area = win.area(screen);
            if area.contains((x, y)) {
                if win.bare.is_some() {
                    // where its app lets clicks through there is nothing
                    match in_window(win, WindowSurfaceType::TOPLEVEL | WindowSurfaceType::SUBSURFACE) { Some(hit) => return hit, None => continue }
                }
                let part = part_at(win.look(&self.config.look), (area.size.w, area.size.h), (x - area.loc.x, y - area.loc.y), win.tabs.len());
                let main = WindowSurfaceType::TOPLEVEL | WindowSurfaceType::SUBSURFACE;
                return part.is_none().then(|| in_window(win, main)).flatten().unwrap_or(Hit::Frame(win.id, part));
            }
        }
        if let Some(own) = own {
            return Hit::Menu(own.line_at(x, y));
        }
        on_layer(Layer::Bottom).or_else(|| self.desk_hit((x, y).into())).or_else(|| on_layer(Layer::Background)).unwrap_or(Hit::Nothing)
    }

    /// The frame part under the pointer, to light it up.
    pub fn hot_part(&self) -> Option<(u64, Part)> {
        match self.hover {
            Hit::Frame(id, Some(part)) if self.drag.is_none() => Some((id, part)),
            _ => None,
        }
    }

    fn window_at(&self, hit: &Hit) -> Option<u64> {
        match hit {
            Hit::Frame(id, _) => Some(*id),
            Hit::App(surface, _) => self.wm.id_of(&crate::handlers::root_of(surface)),
            _ => None,
        }
    }

    pub fn on_motion(&mut self, delta: Point<f64, Logical>, delta_unaccel: Point<f64, Logical>, utime: u64) {
        self.moved();
        let pointer = self.pointer.clone();
        let at = pointer.current_location();
        let under = if self.drag.is_some() { None } else { self.app_under(at) };
        // a game may hold the mouse still, or keep it inside its window
        let (mut locked, mut confined) = (false, None);
        if let Some((surface, origin)) = &under {
            with_pointer_constraint(surface, &pointer, |constraint| {
                let Some(constraint) = constraint.filter(|c| c.is_active()) else { return };
                if constraint.region().is_some_and(|r| !r.contains((at - *origin).to_i32_round())) {
                    return;
                }
                match &*constraint {
                    PointerConstraint::Locked(_) => locked = true,
                    PointerConstraint::Confined(c) => confined = Some(c.region().cloned()),
                }
            });
        }
        pointer.relative_motion(self, under.clone(), &RelativeMotionEvent { delta, delta_unaccel, utime });
        if locked {
            pointer.frame(self);
            return;
        }
        let to = self.clamp_to_output(at + delta);
        if let (Some(region), Some((surface, origin))) = (confined, &under) {
            let stays = self.app_under(to).is_some_and(|(s, _)| s == *surface)
                && region.is_none_or(|r| r.contains((to - *origin).to_i32_round()));
            if !stays {
                pointer.frame(self);
                return;
            }
        }
        self.on_motion_to(to, (utime / 1000) as u32);
    }

    fn app_under(&self, at: Point<f64, Logical>) -> Option<(WlSurface, Point<f64, Logical>)> {
        match self.hit(at) {
            Hit::App(surface, origin) => Some((surface, origin)),
            _ => None,
        }
    }

    pub fn on_motion_to(&mut self, at: Point<f64, Logical>, time: u32) {
        let at = self.clamp_to_output(at);
        let pointer = self.pointer.clone();
        self.follow_pointer(pointer.current_location(), at);
        let serial = SERIAL_COUNTER.next_serial();
        self.drag_to(at);
        if self.ui.map.is_some() {
            self.point_at_map(at.to_i32_floor());
        }
        if self.holds_desk() {
            self.pull_desk(at.to_i32_floor());
        }
        self.pull_dock(at.to_i32_floor());
        let below = if self.drag.is_some() { Hit::Nothing } else { self.hit(at) };
        let free = !self.lock.on && self.ui.map.is_none();
        self.feel_files(if free { &below } else { &Hit::Bar(None) }, at.to_i32_floor());
        if free {
            self.rest_with_files(&below);
            self.gather_icons(&below);
        }
        let hit = if self.holds_desk() { self.below_icons(below) } else { below };
        let focus = match &hit {
            Hit::App(surface, origin) => Some((surface.clone(), *origin)),
            _ => None,
        };
        // the keyboard follows the mouse, but only when it crosses into another window
        let window = self.window_at(&hit);
        if let Some(id) = window
            && self.config.follow_mouse
            && self.drag.is_none()
            && !pointer.is_grabbed()
            && window != self.window_at(&self.hover)
        {
            self.focus(id);
        }
        if self.config.follow_mouse && self.drag.is_none() && self.ui.parked.is_some() && matches!(hit, Hit::Menu(_)) && !self.ui.busy() {
            self.unpark();
            self.refocus();
        }
        if focus.is_none() && !pointer.is_grabbed() {
            self.cursor_status = CursorImageStatus::Named(self.frame_cursor(&hit));
        }
        if hit != self.hover && let Some(menu) = self.ui.pointed() {
            menu.point_at(if let Hit::Menu(line) = &hit { *line } else { None });
        }
        if self.barred() {
            self.gate_points(if let Hit::Gate(spot) = &hit { *spot } else { None });
        }
        self.hover = hit;
        pointer.motion(self, focus.clone(), &MotionEvent { location: at, serial, time });
        if pointer.current_location() != at && !pointer.is_grabbed() {
            // the menu of an app was gone already, and only noticed it now
            pointer.motion(self, focus.clone(), &MotionEvent { location: at, serial, time });
        }
        pointer.frame(self);
        if let Some((surface, origin)) = focus {
            with_pointer_constraint(&surface, &pointer, |constraint| {
                if let Some(constraint) = constraint.filter(|c| !c.is_active())
                    && constraint.region().is_none_or(|r| r.contains((at - origin).to_i32_round()))
                {
                    constraint.activate();
                }
            });
        }
        // last, because new settings look again at where the pointer is
        let pulled = self.ui.menu.as_mut().and_then(|m| m.pull(at.x as i32));
        if let Some(choice) = pulled {
            self.choose(choice);
        }
        self.feel_corner(at);
        self.rest_on_bar();
        self.rest_on_notes();
        self.queue_redraw();
    }

    /// Finds out whether a window came, went or grew under a pointer that stands still.
    pub fn look_below(&mut self) {
        if self.drag.is_none() && !self.holds_desk() && self.hit(self.pointer.current_location()) != self.hover {
            self.pointer_moved();
        }
    }

    /// Something moved under a pointer that stood still.
    pub fn pointer_moved(&mut self) {
        // the window that slid under it must not take the keyboard
        let at = self.pointer.current_location();
        self.hover = self.hit(at);
        self.on_motion_to(at, self.time().as_millis() as u32);
    }

    fn frame_cursor(&self, hit: &Hit) -> CursorIcon {
        let edges = match (&self.drag, hit) {
            (Some(Drag::Move { .. } | Drag::Menu { .. } | Drag::Bare { edges: None, .. }), _) => return CursorIcon::Grabbing,
            (Some(Drag::Bare { edges: Some(edges), .. }), _) => *edges,
            (Some(Drag::Resize { edges, .. }), _) => *edges,
            (None, Hit::Frame(_, Some(Part::Edge { left, right, bottom }))) => {
                Edges { left: *left, right: *right, top: false, bottom: *bottom }
            }
            (None, Hit::Frame(_, Some(Part::Close | Part::Maximize | Part::Minimize | Part::Tab(_)))) => return CursorIcon::Pointer,
            (None, Hit::Menu(_)) if !self.ui.busy() && self.ui.window().and_then(|m| m.panel.as_ref()).is_some_and(|p| p.on_text()) => return CursorIcon::Text,
            (None, Hit::Bar(Some(_)) | Hit::Dock(Some(_)) | Hit::Menu(Some(_)) | Hit::Note(..) | Hit::Icon(_) | Hit::Widget(_, Some(_)) | Hit::Gate(Some(_))) => return CursorIcon::Pointer,
            _ => return CursorIcon::Default,
        };
        match (edges.left || edges.right, edges.top || edges.bottom) {
            (true, true) if edges.left == edges.top => CursorIcon::NwseResize,
            (true, true) => CursorIcon::NeswResize,
            (true, false) => CursorIcon::EwResize,
            (false, true) => CursorIcon::NsResize,
            (false, false) => CursorIcon::Default,
        }
    }

    pub fn on_button(&mut self, button: u32, state: ButtonState, time: u32) {
        self.moved();
        // whatever it does can be seen right away, and not with the next thing that moves
        self.queue_redraw();
        self.leave_bar();
        self.tap = None;
        let pointer = self.pointer.clone();
        let serial = SERIAL_COUNTER.next_serial();
        if state == ButtonState::Released {
            // a drag that a key started ends with any button
            if self.drag.is_some() && [0, button].contains(&self.drag_button) {
                self.end_drag();
            }
            if button == LEFT && self.holds_desk() {
                self.drop_desk();
                self.end_offer();
                self.pointer_moved();
            }
            if button == LEFT && self.dock.held() {
                self.drop_dock();
                self.pointer_moved();
            }
            if button == LEFT {
                self.release_map(self.pointer.current_location().to_i32_floor());
            }
            if button == self.drag_button {
                self.drag_button = 0;
            }
            if let Some(menu) = &mut self.ui.menu {
                menu.release();
            }
            if self.held_buttons.remove(&button) {
                return;
            }
        } else if self.drag.is_some() || self.holds_desk() || self.dock.held() {
            // a second button during a drag means nothing
            self.held_buttons.insert(button);
            return;
        } else if self.lens.picking.is_some() && !self.lock.on {
            // nobody else hears of this click, not even an open menu of an app
            self.held_buttons.insert(button);
            return self.end_pick(button == LEFT);
        } else if self.press_words(pointer.current_location().to_i32_floor(), button == LEFT) {
            self.held_buttons.insert(button);
            return;
        } else if !pointer.is_grabbed() {
            let hit = self.hit(pointer.current_location());
            if !matches!(hit, Hit::Icon(_) | Hit::Menu(_)) {
                self.leave_icons();
            }
            match hit {
                // a menu on top of them is the one that is clicked
                _ if self.ui.busy() => {}
                Hit::Menu(_) => {
                    self.unpark();
                    self.refocus();
                }
                Hit::Bar(_) | Hit::Dock(_) | Hit::Note(..) | Hit::Gate(_) | Hit::Map => {}
                _ => {
                    self.park(false);
                    self.refocus();
                }
            }
            if self.window_at(&hit).is_some() || matches!(hit, Hit::Icon(_) | Hit::Widget(..) | Hit::Nothing) {
                self.put_back_pockets(self.window_at(&hit));
            }
            if let Some(id) = self.window_at(&hit) {
                self.focus(id);
                self.wm.touch(id);
                self.knock(id, false);
            } else if let Hit::App(surface, _) = &hit
                && let Some(layer) = self.layer_of(&crate::handlers::root_of(surface))
                && layer.can_receive_keyboard_focus()
            {
                self.set_focus(Some(crate::handlers::KeyFocus::Layer(layer)));
            }
            self.drag_button = button;
            if self.mouse_bind(crate::keys::button(button)) || self.press(button, &hit) {
                self.held_buttons.insert(button);
                return;
            }
        }
        pointer.button(self, &ButtonEvent { button, state, serial, time });
        pointer.frame(self);
    }

    /// Presses that are for the WM. Returns false when the app should get it.
    pub fn press(&mut self, button: u32, hit: &Hit) -> bool {
        let window = self.window_at(hit);
        self.enough_said();
        if let (Hit::Bar(_), Some(name)) = (hit, match button { LEFT => Some("left"), MIDDLE => Some("middle"), RIGHT => Some("right"), _ => None })
            && !self.lock.on && self.own_click(name)
        {
            return true;
        }
        // a menu that opens now comes from there
        self.ui.button = match hit {
            Hit::Bar(Some(part)) => self.ui.place_of(*part, self.bar_point().into()),
            _ => None,
        };
        match (hit, window) {
            (Hit::App(..), _) => return false,
            (Hit::Gate(Some(spot)), _) if button == LEFT => self.gate_click(*spot),
            (Hit::Gate(_), _) => self.gate_aside(),
            (Hit::Map, _) => self.press_map(button, self.pointer.current_location().to_i32_floor()),
            // nothing is there, so it is about the bar itself
            (Hit::Bar(None), _) if button == RIGHT && !self.lock.on => self.act(Act::Page("Bar")),
            (Hit::Bar(Some(BarPart::Tray(id))), _) => self.press_tray(*id, button == LEFT, button == MIDDLE),
            // the quick way, without a menu
            (Hit::Bar(Some(part)), _) if button != LEFT => match part {
                BarPart::Volume => self.run(Action::Mute),
                BarPart::Mic => self.run(Action::MuteMic),
                BarPart::Media => self.act(Act::Play("PlayPause")),
                BarPart::Notifications => self.change("quiet", "toggle"),
                BarPart::Ime => if let Some(line) = &self.lines.ime { line.ask(crate::ime::Wish::Toggle) },
                BarPart::Language => self.next_language(-1),
                BarPart::Tiling => self.change_tiling(Err(-1)),
                BarPart::Window(id) => if button == MIDDLE { self.close(*id) } else { self.open_menu(Kind::Drop(BarPart::Window(*id))) },
                // as beside the parts
                _ if button == RIGHT => self.act(Act::Page("Bar")),
                _ => {}
            },
            (Hit::Bar(Some(part)), _) => match part {
                BarPart::Workspace(ws) => self.go_to(*ws),
                BarPart::Window(id) => {
                    let front = self.wm.front() == Some(*id);
                    if front { self.minimize(*id) } else { self.show(*id) }
                }
                BarPart::WindowMode => {
                    let free = self.config.window_mode == crate::config::WindowMode::Free;
                    self.change("window_mode", if free { "tiles" } else { "free" });
                }
                BarPart::Tiling => self.change_tiling(Err(1)),
                BarPart::Overview => self.toggle_map(),
                BarPart::Apps => self.open_menu(Kind::Apps),
                BarPart::Power => self.open_menu(Kind::Power),
                BarPart::Settings => self.open_menu(Kind::Settings),
                BarPart::Mode => self.set_mode(String::new()),
                BarPart::Language => self.next_language(1),
                BarPart::Own(i) => if let Some(own) = self.config.look.own.get(*i) { self.spawn(&own.click) },
                BarPart::Tray(_) => {}
                part => self.open_menu(Kind::Drop(*part)),
            },
            (Hit::Dock(thing), _) => self.press_dock(*thing, (button == LEFT, button == MIDDLE)),
            (Hit::Note(id, part), _) => {
                self.click_note(*id, if button == LEFT { *part } else { NotePart::Close });
            }
            (Hit::Menu(_), _) if button == LEFT && self.press_text() => {}
            (Hit::Menu(None), _) => {
                let at = self.pointer.current_location().to_i32_floor();
                let Some(menu) = &mut self.ui.menu else { return true };
                // the first click outside is for the list or the field that is open
                if let Some(done) = menu.panel.as_mut().and_then(|p| p.leave()) {
                    if let Some(choice) = done {
                        self.choose(choice);
                    }
                } else if menu.panel.is_some() && menu.rect.contains(at) {
                    if button == LEFT {
                        self.start_settings();
                    }
                } else if !menu.rect.contains(at) {
                    let was = menu.kind;
                    self.close_menu();
                    // the menu of something else on the desktop
                    let hit = self.hit(self.pointer.current_location());
                    if button == RIGHT && matches!(hit, Hit::Icon(_) | Hit::Widget(..) | Hit::Nothing) {
                        self.press_desk(&hit, false, false);
                        return true;
                    }
                    // from one menu of the bar straight to the next
                    let next = self.ui.bar_part((at.x, at.y)).filter(|part| matches!(was, Kind::Drop(before) if before != *part));
                    if next.is_some() {
                        return self.press(button, &Hit::Bar(next));
                    }
                }
            }
            (Hit::Icon(_) | Hit::Widget(..) | Hit::Nothing, _) if [LEFT, RIGHT].contains(&button) && !self.lock.on => {
                let more = self.keyboard.modifier_state();
                self.press_desk(hit, button == LEFT, more.ctrl || more.shift);
            }
            // an app from the list can be put on the desktop
            (Hit::Menu(Some(line)), _) if button == RIGHT && self.ui.menu.as_ref().is_some_and(|m| m.kind == Kind::Apps) => {
                let command = self.ui.menu.as_mut().and_then(|m| { m.point_at(Some(*line)); m.chosen() });
                let app = installed(&self.config.terminal).into_iter().find(|a| command == Some(Choice::App(a.id.clone(), a.command.clone())));
                if let Some(app) = app.filter(|_| self.config.icons.on) {
                    self.close_menu();
                    self.desk_job(crate::files::Job::Add(app.file));
                    self.say(&format!("{} is on the desktop", app.name), "");
                }
            }
            (Hit::Menu(Some(line)), _) if button == RIGHT => {
                let more = self.ui.menu.as_mut().and_then(|m| { m.point_at(Some(*line)); m.more() });
                if let Some(more) = more {
                    self.choose(more);
                }
            }
            (Hit::Menu(Some(line)), _) if button == LEFT => {
                let (at, now) = (self.pointer.current_location(), self.time());
                if let Some(menu) = &mut self.ui.menu {
                    menu.point_at(Some(*line));
                    if menu.slipped(at.to_i32_floor(), now) {
                        return true;
                    }
                    if let Some(choice) = menu.click(at.x as i32) {
                        self.choose(choice);
                    }
                }
            }
            (Hit::Frame(id, Some(Part::Tab(i))), _) if button == LEFT || button == MIDDLE => {
                let tab = self.wm.get(*id).and_then(|w| w.tabs.get(*i)).map(|t| t.0);
                if let Some(tab) = tab.filter(|tab| self.wm.get(*tab).is_some()) {
                    if button == MIDDLE { self.close(tab) } else { self.start_move(tab) }
                }
            }
            (Hit::Frame(id, Some(part)), _) if button == LEFT => match part {
                Part::Tab(_) => {}
                Part::Close => self.close(*id),
                Part::Minimize => self.minimize(*id),
                Part::Maximize => self.set_maximized(*id, !self.wm.get(*id).unwrap().maximized),
                Part::Title => {
                    let (now, last) = (self.time(), self.title_click);
                    self.title_click = Some((*id, now));
                    let twice = last.is_some_and(|(before, then)| before == *id && now.saturating_sub(then) < Duration::from_millis(400));
                    let does = self.config.title_double;
                    let can = does != TitleDoes::Maximize || fixed_size(&self.wm.get(*id).unwrap().window).is_none();
                    if twice && can && does != TitleDoes::Nothing {
                        self.title_click = None;
                        self.on_title(*id, does);
                    } else {
                        self.start_move(*id);
                    }
                }
                Part::Edge { left, right, bottom } => {
                    self.start_resize(*id, Edges { left: *left, right: *right, top: false, bottom: *bottom })
                }
            },
            (Hit::Frame(id, Some(Part::Title)), _) if button == MIDDLE => self.on_title(*id, self.config.title_middle),
            (Hit::Frame(id, Some(Part::Title)), _) if button == RIGHT => self.on_title(*id, self.config.title_right),
            _ => {}
        }
        true
    }

    /// A press on text that is being written in a menu: it moves the caret, and a second one right after it marks a word.
    fn press_text(&mut self) -> bool {
        let (at, now) = (self.pointer.current_location().to_i32_floor::<i32>(), self.time());
        let again = |(then, x, y, _): &(Duration, i32, i32, u32)| now.saturating_sub(*then) < Duration::from_millis(400) && (x - at.x).abs() < 5 && (y - at.y).abs() < 5;
        let times = self.text_click.filter(again).map_or(1, |(.., times)| times % 3 + 1);
        self.text_click = Some((now, at.x, at.y, times));
        let on_it = self.ui.menu.as_mut().is_some_and(|m| m.press_text(at.x, at.y, times));
        if on_it {
            self.queue_redraw();
        }
        on_it
    }

    fn on_title(&mut self, id: u64, does: TitleDoes) {
        let action = match does {
            TitleDoes::Nothing => return,
            TitleDoes::Menu => return self.open_menu(Kind::Drop(BarPart::Title(id))),
            TitleDoes::Maximize => Action::Maximize,
            TitleDoes::Fullscreen => Action::Fullscreen,
            TitleDoes::Minimize => Action::Minimize,
            TitleDoes::Float => Action::Float,
            TitleDoes::Top => Action::Top,
            TitleDoes::Close => Action::Close,
        };
        self.with_window(id, action);
    }

    /// The wheel on a part of the bar, or on the bar itself; or the keys that do the same.
    pub fn wheel_on_bar(&mut self, part: Option<BarPart>, notches: f64) {
        if self.own_click(if notches > 0.0 { "down" } else { "up" }) {
            return;
        }
        if let Some(part) = &part {
            let by: i32 = if notches > 0.0 { -5 } else { 5 };
            match part {
                BarPart::Workspace(_) => return self.run(Action::Beside(-by.signum())),
                BarPart::Volume => return self.run(Action::Volume(by)),
                BarPart::Mic => return self.audio(&["set-volume", "-l", "1.0", "@DEFAULT_AUDIO_SOURCE@", &format!("{}%{}", by.abs(), if by < 0 { '-' } else { '+' })]),
                BarPart::Brightness => return self.act(Act::Light((self.ui.stats.light.unwrap_or(100) + by).clamp(10, 100))),
                BarPart::Tiling => return self.change_tiling(Err(-by.signum())),
                BarPart::Media => return self.act(Act::Play(if by > 0 { "Previous" } else { "Next" })),
                BarPart::Tray(id) => return self.scroll_tray(*id, -by.signum()),
                _ => {}
            }
        }
        let by = notches.signum() as i32;
        match self.config.look.bars.wheel {
            BarWheel::Workspaces => self.run(Action::Beside(by)),
            BarWheel::Volume => self.run(Action::Volume(-5 * by)),
            BarWheel::Windows => {
                let mut here: Vec<u64> = self.wm.wins.iter().filter(|w| w.ws == self.wm.ws && w.listed() && !w.minimized).map(|w| w.id).collect();
                here.sort_unstable();
                let at = here.iter().position(|id| Some(*id) == self.wm.front()).map_or(0, |i| i as i32 + by);
                if let Some(id) = here.get(at.rem_euclid(here.len().max(1) as i32) as usize) {
                    self.show(*id);
                }
            }
            BarWheel::Off => {}
        }
    }

    /// How solid a window is now, by itself or by the settings.
    pub fn opacity_of(&self, id: u64) -> i32 {
        let Some(win) = self.wm.get(id) else { return 100 };
        let look = win.look.as_deref().unwrap_or(&self.config.look);
        (look.seen((self.wm.front() == Some(id)) as u8 as f32, win.opacity).0 * 100.0).round() as i32
    }

    pub fn on_axis(&mut self, frame: AxisFrame, mut notches: f64) {
        self.moved();
        self.tap = None;
        let pointer = self.pointer.clone();
        let hit = self.hit(pointer.current_location());
        let whole = whole_notches(&mut self.turned, notches);
        // fine wheels report parts of a notch; an app gets all of them, but one notch does one thing here
        if whole == 0 && notches != 0.0 {
            let mods = self.mods(self.keyboard.modifier_state());
            let ours = !matches!(hit, Hit::App(..)) || self.ui.busy() || self.lens.picking.is_some()
                || self.config.binds.find(&self.mode, mods, crate::keys::scroll(notches > 0.0), false).is_some();
            if ours && !self.lock.on {
                return;
            }
        }
        notches = whole as f64;
        if notches != 0.0 && self.wheel_zooms(notches) {
            return;
        }
        if let Some(menu) = self.ui.pointed().filter(|m| !m.is_window() || matches!(hit, Hit::Menu(_))) {
            menu.wheel(notches.signum() as i32 * (notches != 0.0) as i32);
            self.queue_redraw();
            return;
        }
        // shortcuts count on titles, too
        if matches!(hit, Hit::Frame(..)) && notches != 0.0 && self.mouse_bind(crate::keys::scroll(notches > 0.0)) {
            return;
        }
        if let Hit::Frame(id, Some(Part::Tab(_))) = hit && notches != 0.0 && !self.lock.on {
            self.focus(id);
            return self.focus_step(notches.signum() as i32);
        }
        if let Hit::Frame(id, Some(Part::Title)) = hit && notches != 0.0 && !self.lock.on {
            let by = notches.signum() as i32;
            match self.config.title_wheel {
                TitleWheel::Nothing => {}
                TitleWheel::Opacity => {
                    let now = self.opacity_of(id);
                    if let Some(win) = self.wm.get_mut(id) {
                        win.opacity = Some((now - 5 * by).clamp(20, 100));
                    }
                    self.queue_redraw();
                }
                TitleWheel::Workspace => {
                    let ws = self.wm.get(id).map_or(0, |w| w.ws as i32) + by;
                    if (0..WORKSPACES as i32).contains(&ws) { self.send_to(id, ws as usize, true) }
                }
            }
            return;
        }
        if let Hit::Dock(thing) = hit && notches != 0.0 {
            return self.wheel_dock(thing, notches.signum() as i32);
        }
        if let Hit::Bar(part) = hit && notches != 0.0 && !self.lock.on {
            // it is about the part below the pointer
            self.leave_bar();
            // beside the numbers it's still the workspaces
            let at = pointer.current_location().to_i32_floor();
            let beside = self.ui.spots.iter().any(|(r, module)| *module == Module::Workspaces && r.contains(at));
            return self.wheel_on_bar(part.or(beside.then_some(BarPart::Workspace(self.wm.ws))), notches);
        }
        if notches != 0.0 && self.mouse_bind(crate::keys::scroll(notches > 0.0)) {
            return;
        }
        pointer.axis(self, frame);
        pointer.frame(self);
    }

    // ---- dragging

    /// The app under the pointer loses it for the length of the drag.
    pub fn begin(&mut self, drag: Drag) {
        let pointer = self.pointer.clone();
        let (serial, time) = (SERIAL_COUNTER.next_serial(), self.time().as_millis() as u32);
        pointer.unset_grab(self, serial, time);
        self.drag = Some(drag);
        self.cursor_status = CursorImageStatus::Named(self.frame_cursor(&Hit::Nothing));
        pointer.motion(self, None, &MotionEvent { location: pointer.current_location(), serial, time });
        pointer.frame(self);
        self.queue_redraw();
    }

    pub fn start_move(&mut self, id: u64) {
        let Some(win) = self.wm.get(id).filter(|w| !w.fullscreen) else { return };
        let (from, tiled, bare) = (win.rect, !win.floating, win.bare);
        let at = self.pointer.current_location();
        self.focus(self.wm.last_on(id));
        if let Some((from, _)) = bare {
            return self.begin(Drag::Bare { id, grab: at.to_i32_floor(), from, edges: None });
        }
        self.begin(Drag::Move { id, cell: cell_at(at), grab: at.to_i32_floor(), from, tiled, moved: false });
    }

    pub fn start_resize(&mut self, id: u64, edges: Edges) {
        let Some(win) = self.wm.get(id).filter(|w| !w.fullscreen && !w.maximized) else { return };
        let (from, bare) = (win.rect, win.bare);
        let cell = cell_at(self.pointer.current_location());
        self.focus(self.wm.last_on(id));
        if let Some((from, _)) = bare {
            return self.begin(Drag::Bare { id, grab: self.pointer.current_location().to_i32_floor(), from, edges: Some(edges) });
        }
        self.begin(Drag::Resize { id, cell, from, edges });
    }

    fn drag_to(&mut self, at: Point<f64, Logical>) {
        let ((x, y), at) = (cell_at(at), at.to_i32_floor::<i32>());
        let area = self.usable();
        let ws = self.wm.ws;
        let carried = self.config.look.animations;
        match &mut self.drag {
            None => {}
            Some(Drag::Menu { grab }) => {
                let to = at - *grab;
                self.drag_settings(to);
            }
            Some(Drag::Bare { id, grab, from, edges }) => {
                let (id, by, mut to) = (*id, at - *grab, *from);
                match edges {
                    None => to.loc += by,
                    Some(e) => {
                        let pull = |by: i32, low: bool, high: bool| if low { -by } else if high { by } else { 0 };
                        let size = (to.size.w + pull(by.x, e.left, e.right), to.size.h + pull(by.y, e.top, e.bottom));
                        let size: smithay::utils::Size<i32, Logical> = (size.0.max(MIN_W * CW), size.1.max(MIN_H * CH)).into();
                        // the other side stays where it is
                        if e.left { to.loc.x += to.size.w - size.w }
                        if e.top { to.loc.y += to.size.h - size.h }
                        to.size = size;
                    }
                }
                self.lay(id, to);
            }
            Some(Drag::Move { id, cell, grab, from, tiled, moved }) => {
                if (x, y) == *cell && !*moved {
                    return;
                }
                let (id, tiled, grab) = (*id, *tiled, *grab);
                let first = !std::mem::replace(moved, true);
                self.title_click = None;
                let Some(win) = self.wm.get_mut(id) else { return };
                let snapped = win.unsnapped.take();
                if let Some((before, slack)) = snapped {
                    (win.float_rect, win.slack) = (Some(before), slack);
                }
                if first && (tiled || win.maximized || snapped.is_some()) {
                    // it lifts off smaller, still under the pointer
                    win.maximized = false;
                    win.floating = true;
                    let (w, h) = win.float_rect.map_or((from.w * 3 / 5, from.h * 3 / 5), |r| (r.w, r.h));
                    let (w, h) = (w.clamp(MIN_W, area.w), h.clamp(MIN_H, area.h));
                    let grip = ((cell.0 - from.x) * w / from.w.max(1)).clamp(0, w - 1);
                    *from = Rect::new(cell.0 - grip, cell.1, w, h);
                    if win.float_rect.is_none() {
                        win.slack = (0, 0);
                    }
                    self.wm.trees[ws].remove(id);
                }
                let from = *from;
                let to = Point::from((from.x * CW, from.y * CH)) + at - grab;
                let to = if tiled { to } else { self.magnets(id, to, (from.w * CW, from.h * CH)) };
                // the title bar always stays reachable
                let (left, right) = ((area.x + 4 - from.w) * CW, (area.x + area.w - 4) * CW);
                let to = Point::from((to.x.clamp(left, right), to.y.clamp(area.y * CH, (area.y + area.h - 1) * CH)));
                let r = Rect::new((to.x + CW / 2).div_euclid(CW), (to.y + CH / 2).div_euclid(CH), from.w, from.h);
                let win = self.wm.get_mut(id).unwrap();
                if carried {
                    // on screen it follows the mouse exactly, and the cells only count when it is let go
                    win.moves.carry(to);
                }
                if win.float_rect != Some(r) || first {
                    win.float_rect = Some(r);
                    self.arrange();
                }
                // where it would land may have changed
                self.queue_redraw();
            }
            Some(Drag::Resize { id, cell, from, edges }) => {
                let (id, edges, from) = (*id, *edges, *from);
                let (dx, dy) = (x - cell.0, y - cell.1);
                let Some(win) = self.wm.get_mut(id) else { return };
                if win.floating {
                    let mut r = from;
                    if edges.right { r.w = (from.w + dx).clamp(MIN_W, area.x + area.w - from.x) }
                    if edges.bottom { r.h = (from.h + dy).clamp(MIN_H, area.y + area.h - from.y) }
                    if edges.left {
                        let left = (from.x + dx).clamp(area.x.min(from.x), from.x + from.w - MIN_W);
                        (r.x, r.w) = (left, from.x + from.w - left);
                    }
                    if edges.top {
                        let top = (from.y + dy).clamp(area.y, from.y + from.h - MIN_H);
                        (r.y, r.h) = (top, from.y + from.h - top);
                    }
                    if win.float_rect == Some(r) {
                        return;
                    }
                    (win.float_rect, win.slack, win.unsnapped) = (Some(r), (0, 0), None);
                } else {
                    let tree = &mut self.wm.trees[ws];
                    if edges.right { tree.set_edge(id, Dir::Right, from.x + from.w + dx, area); }
                    if edges.left { tree.set_edge(id, Dir::Left, from.x + dx, area); }
                    if edges.bottom { tree.set_edge(id, Dir::Down, from.y + from.h + dy, area); }
                    if edges.top { tree.set_edge(id, Dir::Up, from.y + dy, area); }
                }
                self.arrange();
            }
        }
    }

    /// Forgets the drag; what was carried settles where it is.
    pub fn drop_drag(&mut self) -> Option<Drag> {
        let (drag, now) = (self.drag.take()?, self.time());
        if let Some(win) = self.wm.get_mut(drag.id()) {
            win.moves.drop(now, &self.config.look);
        }
        Some(drag)
    }

    pub fn end_drag(&mut self) {
        let (to, landing) = (self.over_workspace(), self.landing());
        let Some(drag) = self.drop_drag() else { return };
        if let Drag::Move { id, tiled, moved: true, from, .. } = drag {
            if let Some(to) = to {
                // dropped on a workspace number: it goes there
                if let Some(win) = self.wm.get_mut(id) {
                    win.floating = !tiled;
                    win.float_rect = Some(from);
                }
                self.send_to(id, to, false);
            } else if let Some(landing) = landing {
                self.land(id, landing);
            }
        }
        self.arrange();
        self.pointer_moved();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fine_wheels() {
        let mut turned = 0;
        let mut turn = |parts: &[f64]| parts.iter().map(|n| whole_notches(&mut turned, *n)).collect::<Vec<_>>();
        assert_eq!(turn(&[1.0, 2.0, -1.0]), [1, 2, -1], "an ordinary one");
        assert_eq!(turn(&[0.125; 8]).iter().sum::<i32>(), 1);
        assert_eq!(turn(&[1.0 / 3.0; 3]), [0, 0, 1]);
        assert_eq!(turn(&[0.875, -0.125, -0.875]), [0, 0, -1], "back again");
        assert_eq!(turn(&[0.0, 0.0]), [0, 0], "fingers on a touchpad");
    }

    #[test]
    fn screens_of_the_system() {
        assert_eq!(vt_key(Keysym::XF86_Switch_VT_3), Some(Action::Vt(3)));
        assert_eq!(vt_key(Keysym::F3), None);
    }
}

#[cfg(test)]
mod picture_tests {
    use super::*;

    #[test]
    fn scripts_are_shell() {
        let evil = Shots { folder: "~/a'b $(touch x)".into(), name: "it's %Y $(touch y)".into(), then: "satty -f".into(), delay: 3, pointer: true, ..Default::default() };
        for set in [Shots::default(), evil.clone(), Shots { save: false, copy: false, then: String::new(), ..evil }] {
            let script = picture_script("set -- -g '0,0 5x5'", &set, None);
            let ok = std::process::Command::new("sh").args(["-n", "-c", &script]).status().unwrap().success();
            assert!(ok, "{script}");
            assert!(!script.contains("\"$(touch") && (set.save || script.contains("wl-copy")), "{script}");
        }
    }
}
