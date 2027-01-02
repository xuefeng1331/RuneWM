//! Windows: where they go, which one has the keyboard, and what each command does to them.

use smithay::{
    backend::renderer::utils::with_renderer_surface_state,
    desktop::{PopupKind, PopupManager, Window, WindowSurface, layer_map_for_output},
    reexports::{
        wayland_protocols::xdg::shell::server::xdg_toplevel::State as Tl,
        wayland_server::{DisplayHandle, Resource, protocol::wl_surface::WlSurface},
    },
    utils::{IsAlive, Logical, Point, Rectangle, SERIAL_COUNTER, Size},
    wayland::{
        compositor::{Cacheable, with_states},
        seat::WaylandFocus,
        shell::{
            wlr_layer::{KeyboardInteractivity, Layer},
            xdg::{SurfaceCachedState, ToplevelSurface, XdgToplevelSurfaceData},
        },
    },
    xwayland::xwm::WmWindowType,
};
use std::{rc::Rc, time::Duration};

use tracing::warn;

use crate::{
    canvas::{Picture, Px, px},
    config::{Alone, Beyond, Effect, FloatPlace, Look, NewTiles, PocketAt, WindowMode, Switch},
    frame::Geo,
    handlers::KeyFocus,
    layout::{Dir, MIN_H, MIN_W, Plan, Rect, Tiling, Tree, neighbour},
    ways::Course,
    motion::{Moves, Run, Shot, lerp},
    rules::{self, Rule},
    shapes::Trim,
    snap::Landing,
    state::Rune,
    text::{CH, CW},
};

pub const WORKSPACES: usize = 10;

pub struct Win {
    pub id: u64,
    pub window: Window,
    pub ws: usize,
    pub floating: bool,
    pub maximized: bool,
    pub fullscreen: bool,
    pub minimized: bool,
    /// a dialog or a warning: over everything else
    pub above: bool,
    /// somebody clicked or typed into it, so what it asks for now is what the user wants
    pub used: bool,
    /// the user wants it over everything else, whatever it is
    pub top: bool,
    /// its app wants the user to look at it, since then
    pub calls: Option<Duration>,
    /// its app doesn't answer
    pub hangs: bool,
    /// percent, if a rule has its own idea of it
    pub opacity: Option<i32>,
    /// Where it is, frame included. Set by `arrange`.
    pub rect: Rect,
    /// the same in pixels for a tile, which fills its part of the room to the last one
    pub place: Option<Px>,
    /// Where it was, or would be, when floating.
    pub float_rect: Option<Rect>,
    /// what that was, and its slack, before the window was snapped to a part of the screen
    pub unsnapped: Option<(Rect, (i32, i32))>,
    /// The last size the app drew, to notice when it changes its own size.
    pub drawn: Size<i32, Logical>,
    /// pixels of a floating window's cells it doesn't need, right and bottom
    pub slack: (i32, i32),
    pub geo: Geo,
    /// top, bottom, left, right
    pub frame: [Picture; 4],
    /// where in its area each piece of the frame was last put
    pub places: [(i32, i32); 4],
    pub trim: Trim,
    /// it only comes when this name is called
    pub pocket: Option<String>,
    /// It lies on another window and its app draws all of it, such as the notices of a game: no frame, and it is where the
    /// app wants it. That place, and the corner of the other window when it was there, to go along with that one.
    pub bare: Option<(Px, Point<i32, Logical>)>,
    /// what lies behind it, smaller and smaller
    pub small: Vec<crate::motion::Shot>,
    /// its own look, if a rule gave it one, or it has the screen to itself
    pub look: Option<Rc<Look>>,
    pub alone: Alone,
    /// the windows that share its place, with their titles
    pub tabs: Rc<[(u64, String)]>,
    pub moves: Moves,
    /// it changes size on the way, and is pulled along until the app has caught up
    pub stretch: bool,
    /// it is new here, and still appearing
    pub open: Option<Run>,
    pub had_focus: bool,
    /// since the focus came or went
    pub lit: Option<Run>,
    /// the app as it looked in its old size, and as it is now
    pub old: Option<Shot>,
    pub live: Option<Shot>,
    /// it and its frame in one picture while it is being written, the button it comes from, and its way
    pub whole: Option<Shot>,
    pub drift: crate::snow::Drift,
    pub from: Option<Px>,
    pub course: Course,
    /// the app's last picture, taken when it was about to be gone
    pub last: Option<Shot>,
}

impl Win {
    pub fn title(&self) -> String {
        [title(&self.window), self.app_id()].into_iter().find(|s| !s.trim().is_empty()).unwrap_or_else(|| "untitled".into())
    }

    /// What everybody calls it.
    pub fn name(&self, look: &Look) -> String {
        if look.title_short { crate::text::brief(&self.title(), &self.app_id()) } else { self.title() }
    }

    pub fn app_id(&self) -> String {
        app_id(&self.window)
    }

    /// How it looks: as all others do, unless a rule says something else.
    pub fn look<'a>(&'a self, usual: &'a Look) -> &'a Look {
        self.look.as_deref().unwrap_or(usual)
    }

    /// What its frame says.
    pub fn headline(&self, look: &Look) -> String {
        let sign = if self.hangs { "Doesn't answer: " } else if self.calls.is_some() { "! " } else { "" };
        if look.title_text == "{title}" {
            return sign.to_string() + &self.name(look);
        }
        // the title last: what an app calls itself is not ours to fill in
        let ws = (self.ws + 1).to_string();
        sign.to_string() + &look.title_text.replace("{ws}", &ws).replace("{app}", &self.app_id()).replace("{title}", &self.name(look))
    }

    /// The app's own area, in pixels.
    pub fn content(&self, screen: Size<i32, Logical>) -> Rectangle<i32, Logical> {
        if self.fullscreen {
            return Rectangle::from_size(screen);
        }
        self.geo.content(self.area(screen))
    }

    /// Everything that is the window's, frame and gap included, in pixels.
    pub fn area(&self, screen: Size<i32, Logical>) -> Px {
        if self.fullscreen {
            // the frame is there, just out of sight
            return self.geo.around(Rectangle::from_size(screen));
        }
        if let Some(place) = self.place {
            return place;
        }
        let r = self.rect;
        let slack = if self.floating && !self.maximized { self.slack } else { (0, 0) };
        px(r.x * CW, r.y * CH, r.w * CW - slack.0, r.h * CH - slack.1)
    }

    /// Gives a floating window the cells an app of this size needs, with its corner at a cell.
    pub fn fit(&mut self, size: Size<i32, Logical>, at: (i32, i32), area: Rect) {
        let ((w, h), slack) = cells(self.geo, size);
        let rect = Rect::new(at.0, at.1, w, h).clamp_to(area);
        self.slack = (if rect.w == w { slack.0 } else { 0 }, if rect.h == h { slack.1 } else { 0 });
        self.float_rect = Some(rect);
    }

    /// Where pixel (0, 0) of the app's surface lands; shadows it draws itself hang over the edge.
    pub fn origin(&self, screen: Size<i32, Logical>) -> Point<i32, Logical> {
        let (content, geo) = (self.content(screen), self.window.geometry());
        let mut at = content.loc - geo.loc;
        if self.fullscreen {
            at += Point::from((((content.size.w - geo.size.w) / 2).max(0), ((content.size.h - geo.size.h) / 2).max(0)));
        }
        at
    }

    fn x11_id(&self) -> Option<u32> {
        self.window.x11_surface().map(|x| x.window_id())
    }

    /// Whether the lists of open windows have it.
    pub fn listed(&self) -> bool {
        self.pocket.is_none() && self.bare.is_none()
    }

    /// How solid its app wants all of it to be, from 0 to 1.
    pub fn solid(&self) -> f32 {
        self.window.x11_surface().map_or(1.0, |x| x.opacity())
    }
}

/// The size a picture was drawn for. Kept with the picture, which can arrive long after: it waits for the GPU, and by
/// then the app may have answered newer sizes.
#[derive(Default)]
pub struct Answered(pub Option<Size<i32, Logical>>);

impl Cacheable for Answered {
    fn commit(&mut self, _: &DisplayHandle) -> Self {
        Self(self.0)
    }
    fn merge_into(self, into: &mut Self, _: &DisplayHandle) {
        *into = self;
    }
}

/// A window that has not drawn anything yet.
pub struct Waiting {
    pub window: Window,
    pub fullscreen: bool,
    pub maximized: bool,
}

impl Waiting {
    pub fn new(window: Window) -> Self {
        Self { window, fullscreen: false, maximized: false }
    }
}

#[derive(Default)]
pub struct Wm {
    /// bottom to top
    pub wins: Vec<Win>,
    pub waiting: Vec<Waiting>,
    pub trees: [Tree; WORKSPACES],
    /// how their tiles share the screen, if somebody changed it there
    pub tilings: [Option<Tiling>; WORKSPACES],
    pub ws: usize,
    pub before: usize,
    /// the windows are out of the way, to see the desktop
    pub bare: bool,
    /// least to most recently used
    recent: Vec<u64>,
    last_id: u64,
    /// the next arrangement is just there, nothing glides to it
    pub jump: bool,
    /// the size of the screen the floating windows were placed on
    screen: Size<i32, Logical>,
    /// sliding to another workspace: where the view was
    camera: Option<(f32, Run)>,
    /// the same while fingers hold it
    pub hand: Option<f32>,
    /// the workspace that is going, when they don't slide
    leaving: Option<(usize, Run)>,
    /// how far the windows were out of the way
    lift: Option<(f32, Run)>,
}

/// A workspace on screen: how far from its place, and how much of it is there.
pub type Seen = (usize, (i32, i32), f32);

impl Wm {
    pub fn get(&self, id: u64) -> Option<&Win> {
        self.wins.iter().find(|w| w.id == id)
    }
    pub fn get_mut(&mut self, id: u64) -> Option<&mut Win> {
        self.wins.iter_mut().find(|w| w.id == id)
    }
    /// The user did something in it.
    pub fn touch(&mut self, id: u64) {
        if let Some(win) = self.get_mut(id) {
            win.used = true;
        }
    }
    pub fn id_of(&self, surface: &WlSurface) -> Option<u64> {
        self.wins.iter().find(|w| w.window.wl_surface().as_deref() == Some(surface)).map(|w| w.id)
    }
    pub fn window_of(&self, surface: &WlSurface) -> Option<&Window> {
        let mut all = self.wins.iter().map(|w| &w.window).chain(self.waiting.iter().map(|w| &w.window));
        all.find(|w| w.wl_surface().as_deref() == Some(surface))
    }

    /// The windows of the current workspace that can be seen, front to back.
    pub fn visible(&self) -> Vec<&Win> {
        if self.bare { Vec::new() } else { self.stack(self.ws, false) }
    }

    /// The windows of a workspace, front to back; `all` also has what a fullscreen one hides.
    pub fn stack(&self, ws: usize, all: bool) -> Vec<&Win> {
        let front = self.front_tab(ws);
        let tab = |w: &Win| front.is_some_and(|front| front != w.id && !w.floating && !w.fullscreen && !w.maximized && self.trees[ws].has(w.id));
        let (on, with): (Vec<_>, Vec<_>) = self.wins.iter().enumerate().filter(|(_, w)| w.ws == ws && !w.minimized).partition(|(_, w)| self.holder(w.id) != w.id);
        let here = |w: &&Win| w.ws == ws && !w.minimized && !tab(w);
        let full = self.wins.iter().position(|w| here(&w) && w.fullscreen).filter(|_| !all);
        let over = |i: usize, w: &Win, f: usize| {
            i == f || w.top || (i > f && (w.floating || w.maximized)) || (w.above && self.root(w.id) == self.root(self.wins[f].id))
        };
        let mut out: Vec<_> =
            with.into_iter().filter(|(i, w)| here(w) && full.is_none_or(|f| over(*i, w, f))).map(|(_, w)| w).collect();
        // bottom to top: tiles, then the fullscreen one, then the rest as they are stacked, and dialogs
        out.sort_by_key(|w| if w.fullscreen { 1 } else if w.above || w.top { 3 } else if w.floating || w.maximized { 2 } else { 0 });
        // what has no frame lies right on the window it belongs to, and can't be seen without it
        for (_, w) in on {
            if let Some(i) = out.iter().rposition(|o| self.holder(o.id) == self.holder(w.id)) {
                out.insert(i + 1, w);
            }
        }
        out.reverse();
        out
    }

    /// The tile that is seen where they all share one place.
    fn front_tab(&self, ws: usize) -> Option<u64> {
        let tree = &self.trees[ws];
        (tree.kind() == Tiling::Tabs).then(|| self.recent.iter().rev().copied().find(|id| tree.has(*id))).flatten()
    }

    /// Their titles, if there is more than one.
    pub fn tabs(&self, ws: usize, look: &Look) -> Rc<[(u64, String)]> {
        if self.trees[ws].kind() != Tiling::Tabs {
            return Default::default();
        }
        let ids = self.trees[ws].ids();
        ids.iter().filter(|_| ids.len() > 1).filter_map(|id| self.get(*id).map(|w| (w.id, w.name(look)))).collect()
    }

    pub fn parent_of(&self, window: &Window) -> Option<u64> {
        match window.underlying_surface() {
            WindowSurface::Wayland(t) => self.id_of(&t.parent()?),
            WindowSurface::X11(x) => {
                let parent = x.is_transient_for()?;
                self.wins.iter().find(|w| w.x11_id() == Some(parent)).map(|w| w.id)
            }
        }
    }

    /// The window a dialog belongs to in the end; any other window is its own.
    pub fn root(&self, id: u64) -> u64 {
        // an X11 app can say that two windows belong to each other
        (0..8).try_fold(id, |id, _| self.get(id).and_then(|w| self.parent_of(&w.window)).ok_or(id)).unwrap_or_else(|root| root)
    }

    /// The window with a frame that this one is a part of; any other window is its own.
    pub fn holder(&self, id: u64) -> u64 {
        let on = |id: u64| self.get(id).filter(|w| w.bare.is_some()).and_then(|w| self.parent_of(&w.window));
        // parents in a circle have no first one
        (0..8).try_fold(id, |id, _| on(id).ok_or(id)).err().unwrap_or(id)
    }

    /// The one of a window and what lies on it that was used last.
    pub fn last_on(&self, id: u64) -> u64 {
        self.recent.iter().rev().copied().find(|r| self.holder(*r) == id).unwrap_or(id)
    }

    /// The window the user would say they are in.
    pub fn front(&self) -> Option<u64> {
        self.focused().map(|id| self.holder(id))
    }

    /// A window with all of its dialogs, itself first.
    pub fn family(&self, id: u64) -> Vec<u64> {
        let root = self.root(id);
        let mut all: Vec<_> = self.wins.iter().map(|w| w.id).filter(|w| self.root(*w) == root).collect();
        all.sort_by_key(|w| *w != root);
        all
    }

    /// The dialog that has to be answered before this window goes on.
    fn answer_first(&self, id: u64) -> Option<u64> {
        let asks = |w: &&Win| w.id != id && !w.minimized && is_modal(&w.window) && self.root(w.id) == self.root(id);
        // the newest one: it may be there because of another
        self.wins.iter().rev().filter(asks).max_by_key(|w| w.id).filter(|w| w.id > id).map(|w| w.id)
    }

    fn camera_at(&self, now: Duration) -> f32 {
        if let Some(hand) = self.hand {
            return hand;
        }
        self.camera.map_or(self.ws as f32, |(from, run)| lerp(from as f64, self.ws as f64, run.eased(now)) as f32)
    }

    fn lift_at(&self, now: Duration) -> f32 {
        let to = self.bare as u8 as f64;
        self.lift.map_or(to, |(from, run)| lerp(from as f64, to, run.eased(now).clamp(0.0, 1.0))) as f32
    }

    /// The workspace that turns into this one where it is, without moving away.
    pub fn turns(&self, now: Duration) -> Option<usize> {
        self.leaving.filter(|(old, run)| !run.over(now) && *old != self.ws && self.camera_at(now) == self.ws as f32).map(|(old, _)| old)
    }

    /// Whether workspaces are on the move.
    pub fn changing(&self, now: Duration) -> bool {
        [self.camera.map(|c| c.1), self.leaving.map(|l| l.1), self.lift.map(|l| l.1)].into_iter().flatten().any(|run| !run.over(now))
    }

    /// The workspaces that can be seen now.
    pub fn scene(&self, now: Duration, screen: Size<i32, Logical>, down: bool) -> Vec<Seen> {
        let lift = self.lift_at(now);
        if lift >= 1.0 {
            return Vec::new();
        }
        let y = (lift * screen.h as f32) as i32;
        let camera = self.camera_at(now);
        if camera != self.ws as f32 {
            return (0..WORKSPACES).filter(|ws| (*ws as f32 - camera).abs() < 1.0)
                .map(|ws| {
                    let far = |size: i32| ((ws as f32 - camera) * size as f32).round() as i32;
                    (ws, if down { (0, y + far(screen.h)) } else { (far(screen.w), y) }, 1.0)
                }).collect();
        }
        match self.leaving.filter(|_| self.turns(now).is_some()) {
            Some((old, run)) => vec![(self.ws, (0, y), run.at(now)), (old, (0, y), 1.0 - run.at(now))],
            None => vec![(self.ws, (0, y), 1.0)],
        }
    }

    /// To another workspace without any way there.
    pub fn set_workspace(&mut self, ws: usize) {
        self.settle();
        if ws != self.ws && ws < WORKSPACES {
            (self.before, self.ws, self.jump) = (self.ws, ws, true);
        }
    }

    /// Everything is where it is going to be.
    pub fn settle(&mut self) {
        (self.camera, self.leaving, self.lift, self.hand) = (None, None, None, None);
    }

    pub fn has_fullscreen(&self) -> bool {
        !self.bare && self.wins.iter().any(|w| w.ws == self.ws && w.fullscreen && !w.minimized)
    }

    /// The window the keyboard belongs to on the current workspace.
    pub fn focused(&self) -> Option<u64> {
        // not one that is hidden behind a fullscreen window
        let seen = self.visible();
        self.recent.iter().rev().copied().find(|id| seen.iter().any(|w| w.id == *id))
    }

    pub fn by_last_use(&self) -> impl Iterator<Item = &Win> {
        self.recent.iter().rev().filter_map(|id| self.get(*id)).filter(|w| w.bare.is_none())
    }

    pub fn occupied(&self, ws: usize) -> bool {
        self.wins.iter().any(|w| w.ws == ws)
    }
}

/// The cells a floating window needs around an app of this size, and the pixels of them that are left over.
fn cells(geo: Geo, size: Size<i32, Logical>) -> ((i32, i32), (i32, i32)) {
    let outer = geo.around(px(0, 0, size.w.max(1), size.h.max(1))).size;
    let count = |len: i32, cell: i32, min: i32| {
        let n = ((len + cell - 1) / cell).max(min);
        // a tiny app keeps a frame that can be used
        (n, if n * cell - len >= cell { 0 } else { n * cell - len })
    };
    let ((w, right), (h, below)) = (count(outer.w, CW, MIN_W), count(outer.h, CH, MIN_H));
    ((w, h), (right, below))
}

/// What kind of app it is, as it calls itself.
fn app_id(window: &Window) -> String {
    match window.underlying_surface() {
        WindowSurface::Wayland(t) => with_states(t.wl_surface(), |states| {
            states.data_map.get::<XdgToplevelSurfaceData>().unwrap().lock().unwrap().app_id.clone().unwrap_or_default()
        }),
        WindowSurface::X11(x) => x.class(),
    }
}

fn title(window: &Window) -> String {
    match window.underlying_surface() {
        WindowSurface::Wayland(t) => with_states(t.wl_surface(), |states| {
            states.data_map.get::<XdgToplevelSurfaceData>().unwrap().lock().unwrap().title.clone().unwrap_or_default()
        }),
        WindowSurface::X11(x) => x.title(),
    }
}

/// The one size a window can have, if it can't change it.
pub fn fixed_size(window: &Window) -> Option<Size<i32, Logical>> {
    let (min, max) = match window.underlying_surface() {
        WindowSurface::Wayland(t) => with_states(t.wl_surface(), |states| {
            let mut state = states.cached_state.get::<SurfaceCachedState>();
            (state.current().min_size, state.current().max_size)
        }),
        WindowSurface::X11(x) => (x.min_size()?, x.max_size()?),
    };
    (min == max && max.w > 0 && max.h > 0).then_some(max)
}

/// A window of a game, or of another Windows program, that wants nothing around it.
fn draws_itself(window: &Window) -> bool {
    window.x11_surface().is_some_and(|x| x.draws_itself())
}

/// Its app can't go on before this window is answered.
fn is_modal(window: &Window) -> bool {
    match window.underlying_surface() {
        WindowSurface::Wayland(t) => with_states(t.wl_surface(), |states| {
            states.data_map.get::<XdgToplevelSurfaceData>().is_some_and(|d| d.lock().unwrap().modal)
        }),
        WindowSurface::X11(x) => x.is_popup(),
    }
}

/// Programs that only ever ask or warn, also when no window of theirs is open: passwords, files to pick.
const ASKERS: &[&str] = &["polkit", "pinentry", "askpass", "zenity", "kdialog", "yad", "xdg-desktop-portal", "gcr-prompter", "kwalletd"];

/// Something that waits for an answer, or belongs to another window.
fn is_dialog(window: &Window) -> bool {
    let kind = window.x11_surface().is_some_and(|x| matches!(x.window_type(), Some(WmWindowType::Dialog | WmWindowType::Splash)));
    // a small window that can't change size is a message; a bigger one can be a whole program, such as a calculator
    let message = fixed_size(window).is_some_and(|s| s.w <= 640 && s.h <= 320);
    kind || message || is_child(window) || is_warning(window)
}

fn is_child(window: &Window) -> bool {
    match window.underlying_surface() {
        WindowSurface::Wayland(t) => t.parent().is_some(),
        WindowSurface::X11(x) => x.is_transient_for().is_some(),
    }
}

fn is_warning(window: &Window) -> bool {
    let class = app_id(window).to_lowercase();
    is_modal(window) || ASKERS.iter().any(|name| class.contains(name))
}

fn wants_float(window: &Window) -> bool {
    use WmWindowType as T;
    let tool = window.x11_surface().is_some_and(|x| matches!(x.window_type(), Some(T::Utility | T::Toolbar | T::Menu)));
    tool || fixed_size(window).is_some() || is_dialog(window)
}

/// The part of the room, in pixels, that belongs to these cells of the area.
fn spot(cells: Rect, area: Rect, room: Px) -> Px {
    let x = |n: i32| room.loc.x + (n - area.x) * room.size.w / area.w.max(1);
    let y = |n: i32| room.loc.y + (n - area.y) * room.size.h / area.h.max(1);
    let (left, top) = (x(cells.x), y(cells.y));
    px(left, top, x(cells.x + cells.w) - left, y(cells.y + cells.h) - top)
}

/// What slurp and others like it call themselves.
pub fn picks(layer: &smithay::desktop::LayerSurface) -> bool {
    ["selection", "hyprpicker"].contains(&layer.namespace())
}

impl Rune {
    /// The pixels windows may use: beside the bar, clear of panels that reserve room, and away from the edge.
    pub fn room(&self) -> Px {
        let (all, screen) = (self.whole_room(), self.output_size());
        crate::shapes::inset(all, self.config.look.gaps_out.clamp(0, screen.w.min(screen.h) / 5))
    }

    /// The same, up to the edge.
    fn whole_room(&self) -> Px {
        let zone = match &self.output {
            Some(output) => layer_map_for_output(output).non_exclusive_zone(),
            None => Rectangle::from_size(self.output_size()),
        };
        let screen = self.output_size();
        let free = crate::dock::beside(&self.config, crate::ui::beside_bar(&self.config.look, (screen.w, screen.h)), false);
        zone.intersection(free).unwrap_or(free)
    }

    /// How the tiles of a workspace share the screen.
    pub fn plan(&self, ws: usize) -> Plan {
        let kind = self.wm.tilings[ws].or_else(|| self.config.plans.iter().rev().find(|(at, _)| *at == ws).map(|p| p.1)).unwrap_or(self.config.plan.kind);
        Plan { kind, ..self.config.plan }
    }

    /// Finds a place for a new tile. Returns false, changing nothing, when there is no room.
    fn add_tile(&self, tree: &mut Tree, id: u64, ws: usize, target: Option<u64>, area: Rect) -> bool {
        let plan = self.plan(ws);
        tree.shape(plan, area);
        let side = self.new_side().filter(|_| plan.kind == Tiling::Halves);
        if !tree.insert(id, target, side, area) {
            return false;
        }
        tree.put(id, self.config.new_place);
        tree.shape(plan, area);
        true
    }

    /// How a window looks that may have the screen to itself.
    fn alone(&self, tiles: usize, tabs: bool, maximized: bool) -> Alone {
        match self.config.alone {
            // the tabs are on the frame
            Alone::Bare if tabs && tiles > 1 && !maximized => Alone::Close,
            set if maximized || tiles == 1 || tabs => set,
            _ => Alone::Same,
        }
    }

    /// Another way to share the screen, for this workspace: its name, or how many further in the list.
    pub fn change_tiling(&mut self, to: Result<Tiling, i32>) {
        const ALL: [Tiling; 6] = [Tiling::Halves, Tiling::Main, Tiling::Columns, Tiling::Rows, Tiling::Grid, Tiling::Tabs];
        let ws = self.wm.ws;
        let to = to.unwrap_or_else(|by| {
            let now = ALL.iter().position(|k| *k == self.plan(ws).kind).unwrap_or(0) as i32;
            ALL[(now + by).rem_euclid(ALL.len() as i32) as usize]
        });
        self.wm.tilings[ws] = Some(to);
        // a maximized window would hide the change
        self.wm.wins.iter_mut().filter(|w| w.ws == ws && !w.floating).for_each(|w| w.maximized = false);
        self.arrange();
        self.refocus();
        self.pointer_moved();
    }

    /// Makes a tile the first of its workspace; the first one changes places with the next.
    pub fn promote(&mut self) {
        let ws = self.wm.ws;
        let Some(id) = self.wm.front().filter(|id| self.wm.trees[ws].has(*id)) else { return };
        let ids = self.wm.trees[ws].ids();
        if let Some(other) = if ids[0] == id { ids.get(1) } else { ids.first() } {
            self.wm.trees[ws].swap(id, *other);
            self.arrange();
        }
    }

    /// The cells in there.
    pub fn usable(&self) -> Rect {
        let room = self.room();
        let (left, top) = ((room.loc.x + CW - 1) / CW, (room.loc.y + CH - 1) / CH);
        let (right, bottom) = ((room.loc.x + room.size.w) / CW, (room.loc.y + room.size.h) / CH);
        Rect::new(left, top, (right - left).max(MIN_W), (bottom - top).max(MIN_H))
    }

    /// Called for every commit of a window's main surface.
    pub fn window_commit(&mut self, surface: &WlSurface) {
        let drawn = with_renderer_surface_state(surface, |s| s.buffer().is_some()).unwrap_or(false);
        if let Some(i) = self.wm.waiting.iter().position(|w| w.window.wl_surface().as_deref() == Some(surface)) {
            let Some(toplevel) = self.wm.waiting[i].window.toplevel().cloned() else { return };
            if !toplevel.is_initial_configure_sent() {
                self.configure_waiting(i);
            } else if drawn {
                let waiting = self.wm.waiting.remove(i);
                self.map(waiting);
            }
        } else if let Some(id) = self.wm.id_of(surface) {
            let window = self.wm.get(id).unwrap().window.clone();
            match window.toplevel() {
                Some(toplevel) if !drawn => {
                    // hidden by the app; it may come back, starting over
                    self.unmap(id);
                    toplevel.reset_initial_configure_sent();
                    self.wm.waiting.push(Waiting::new(window));
                }
                Some(toplevel) => self.follow_app_size(id, toplevel),
                None => {}
            }
        }
    }

    /// Tells a new window the size it is about to get, so it draws right the first time.
    pub fn configure_waiting(&mut self, i: usize) {
        let Waiting { window, fullscreen, maximized } = &self.wm.waiting[i];
        let window = window.clone();
        let rule = self.rule_for(&window);
        let (fullscreen, asked) = (*fullscreen || rule.fullscreen, *maximized || rule.maximize);
        let mut maximized = asked;
        let (area, room) = (self.usable(), self.room());
        let ws = rule.workspace.unwrap_or(self.wm.ws);
        let mut alone = Alone::Same;
        let size = if fullscreen {
            Some(self.output_size())
        } else {
            let mut tree = self.wm.trees[ws].clone();
            let floats = self.floats(&window, &rule);
            let tiled = !floats && self.add_tile(&mut tree, 0, ws, self.split_target(ws), area);
            maximized &= !tiled || rule.maximize;
            if tiled || maximized {
                alone = self.alone(tree.ids().len(), tree.kind() == Tiling::Tabs, maximized);
            }
            let asked = rule.size.filter(|_| !tiled && fixed_size(&window).is_none()).map(|_| rule.place(area, area, (CW, CH)));
            let tile = || tree.arrange(area).into_iter().find(|(id, _)| *id == 0).map(|(_, r)| spot(r, area, room));
            let place = match asked {
                _ if alone != Alone::Same => Some(self.whole_room()),
                _ if maximized => Some(room),
                Some(r) => Some(px(0, 0, r.w * CW, r.h * CH)),
                None if tiled => tile(),
                None => None,
            };
            place.map(|r| Geo::of(self.config.window_look(&rule.look, alone).as_deref().unwrap_or(&self.config.look)).content(r).size)
        };
        let geo = Geo::of(self.config.window_look(&rule.look, Alone::Same).as_deref().unwrap_or(&self.config.look));
        let toplevel = window.toplevel().unwrap();
        toplevel.with_pending_state(|s| {
            s.size = size;
            s.bounds = Some(geo.content(px(0, 0, area.w * CW, area.h * CH)).size);
            // one that asked and won't be hears yes first and no once it is there, or it would never notice
            for (state, on) in [(Tl::Fullscreen, fullscreen), (Tl::Maximized, asked)] {
                if on { s.states.set(state) } else { s.states.unset(state) };
            }
            for edge in [Tl::TiledLeft, Tl::TiledRight, Tl::TiledTop, Tl::TiledBottom] {
                s.states.set(edge);
            }
        });
        toplevel.send_configure();
    }

    /// What the user's rules say about a window.
    fn rule_for(&self, window: &Window) -> Rule {
        rules::about(&self.config.rules, &app_id(window), &title(window))
    }

    /// Where the window in the air would land.
    pub fn landing_place(&self) -> Option<Px> {
        Some(match self.landing()? {
            Landing::Tiles(_, r) => spot(r, self.usable(), self.room()),
            Landing::Zone(r) => px(r.x * CW, r.y * CH, r.w * CW, r.h * CH),
            Landing::Maximize(_) => self.room(),
        })
    }

    fn floats(&self, window: &Window, rule: &Rule) -> bool {
        let all = self.config.window_mode == WindowMode::Free;
        rule.float.unwrap_or(all || rule.top || rule.size.is_some() || rule.at.is_some() || wants_float(window))
    }

    /// The tile a new window should share space with.
    fn split_target(&self, ws: usize) -> Option<u64> {
        let tree = &self.wm.trees[ws];
        self.wm.recent.iter().rev().copied().find(|id| tree.has(*id))
    }

    /// Where a new tile goes, if it isn't where there is more room.
    fn new_side(&self) -> Option<Dir> {
        match self.config.new_tiles {
            NewTiles::Auto => None,
            NewTiles::Right => Some(Dir::Right),
            NewTiles::Below => Some(Dir::Down),
        }
    }

    /// Puts a window on screen for the first time.
    pub fn map(&mut self, waiting: Waiting) {
        let Waiting { window, fullscreen, maximized } = waiting;
        let rule = self.rule_for(&window);
        let (fullscreen, maximized) = (fullscreen || rule.fullscreen, maximized || rule.maximize);
        self.wm.last_id += 1;
        let id = self.wm.last_id;
        let parent = self.wm.parent_of(&window);
        let bare = parent.filter(|_| draws_itself(&window)).map(|on| self.lay_on(on, window.geometry()));
        // one that fills the screen asks for all of it, too, and would take it away from its game
        let (fullscreen, maximized) = (fullscreen && bare.is_none(), maximized && bare.is_none());
        let ws = rule.workspace.or(parent.and_then(|p| self.wm.get(p)).map(|p| p.ws)).unwrap_or(self.wm.ws);
        let area = self.usable();
        let pocket = parent.is_none().then(|| self.for_pocket(&window)).flatten();
        let mut floating = pocket.is_some() || bare.is_some() || self.floats(&window, &rule);
        if !floating {
            let target = self.split_target(ws);
            // no room for another tile
            let mut tree = self.wm.trees[ws].clone();
            floating = !self.add_tile(&mut tree, id, ws, target, area);
            self.wm.trees[ws] = tree;
        }
        // many apps remember that they were maximized once, and a new tile would hide all others
        let maximized = maximized && (floating || rule.maximize);
        // a dialog belongs to its window, and a rule knows better
        let alone = floating && parent.is_none() && pocket.is_none() && !is_dialog(&window);
        let known = self.places.of(&app_id(&window)).filter(|_| self.config.float_remember && alone && rule.at.is_none() && rule.size.is_none());
        let maximized = maximized || known.is_some_and(|(_, big)| big);
        let drawn = window.geometry().size;
        let around = parent.and_then(|p| self.wm.get(p)).filter(|p| !p.fullscreen).map_or(area, |p| p.rect);
        // a game keeps the keyboard when something unrelated opens behind it
        let shy = !self.config.new_focus && parent.is_none() && pocket.is_none() && self.wm.focused().is_some();
        let quiet = bare.is_some() && window.x11_surface().is_some_and(|x| x.comes_quietly());
        let hidden = shy || quiet || ws != self.wm.ws || (self.wm.has_fullscreen() && !floating && !fullscreen);
        let look_as = if bare.is_some() { Alone::Bare } else { Alone::Same };
        let (now, own) = (self.time(), self.config.window_look(&rule.look, look_as));
        let look = own.as_deref().unwrap_or(&self.config.look);
        let geo = Geo::of(look);
        let mut win = Win {
            above: self.stays_above(&window), used: false, calls: None, hangs: false, top: rule.top && floating, opacity: rule.opacity, id, window, ws, floating, maximized: false, fullscreen: false, minimized: false,
            rect: area, place: None, float_rect: None, unsnapped: None, drawn, slack: (0, 0), geo,
            frame: Default::default(), places: Default::default(), trim: Trim::default(), moves: Moves::default(), stretch: false,
            bare, small: Vec::new(), open: (look.opens() != Effect::Off && bare.is_none()).then(|| Run::new(now, look.open_time as u32, look).along(look.open_curve)),
            had_focus: false, lit: None, old: None, live: None, whole: None, drift: Default::default(), from: None, course: Course::Edges, last: None, look: own, alone: look_as, tabs: Default::default(), pocket: None,
        };
        if floating && bare.is_none() {
            // as big as it was the last time, if that is up to us
            let before = known.map(|(place, _)| place).filter(|_| fixed_size(&win.window).is_none());
            let (w, h) = before.map_or(cells(geo, drawn).0, |place| (place.w, place.h));
            let mut at = (around.x + (around.w - w) / 2, around.y + (around.h - h) / 2);
            // a bit further than the last one, or it would hide all of it
            let taken = |at: (i32, i32)| self.wm.wins.iter().any(|w| w.ws == ws && w.floating && !w.minimized && (w.rect.x, w.rect.y) == at);
            if parent.is_none() {
                at = match self.config.float_place {
                    FloatPlace::Middle => at,
                    FloatPlace::Mouse => {
                        let mouse = self.pointer.current_location();
                        let at = Rect::new(mouse.x as i32 / CW - w / 2, mouse.y as i32 / CH - h / 2, w, h).clamp_to(area);
                        (at.x, at.y)
                    }
                    FloatPlace::Room => {
                        let others: Vec<Rect> = self.wm.wins.iter().filter(|w| w.ws == ws && w.floating && !w.minimized).map(|w| w.rect).collect();
                        crate::places::roomiest((w, h), &others, area)
                    }
                };
            }
            if let Some((place, _)) = known {
                at = (place.x, place.y);
            }
            while parent.is_none() && taken(at) && at.0 + w + 3 <= area.x + area.w && at.1 + h + 2 <= area.y + area.h {
                at = (at.0 + 3, at.1 + 2);
            }
            win.fit(drawn, at, area);
            let own_size = win.float_rect;
            let part = self.config.float_size;
            if part > 0 && before.is_none() && alone && rule.size.is_none() && fixed_size(&win.window).is_none() {
                let (w, h) = (area.w * part / 100, area.h * part / 100);
                let middle = (own_size.unwrap_or(area).x + own_size.unwrap_or(area).w / 2, own_size.unwrap_or(area).y + own_size.unwrap_or(area).h / 2);
                win.float_rect = Some(Rect::new(middle.0 - w / 2, middle.1 - h / 2, w, h).clamp_to(area));
            }
            if before.is_some() {
                win.float_rect = Some(Rect::new(at.0, at.1, w, h).clamp_to(area));
            }
            if let Some(at) = win.float_rect {
                let place = rule.place(at, area, (CW, CH));
                // an app that doesn't do as it is told keeps its size
                win.float_rect = Some(Rect::new(place.x, place.y, at.w, at.h).clamp_to(area));
            }
            if pocket.is_some() && rule.size.is_none() && fixed_size(&win.window).is_none() {
                let r = self.pocket_place();
                win.float_rect = Some(if rule.at.is_some() { rule.place(r, area, (CW, CH)) } else { r });
            }
            // what was left over from the size the app picked is gone when it gets another one
            if let (Some(now), Some(own)) = (win.float_rect, own_size) && (now.w, now.h) != (own.w, own.h) {
                win.slack = (0, 0);
            }
            win.pocket = pocket;
            win.rect = win.float_rect.unwrap_or(area);
        }
        self.wm.wins.push(win);
        if hidden {
            // next in line, not first
            let at = self.wm.recent.len().saturating_sub(1);
            self.wm.recent.insert(at, id);
        } else {
            self.wm.recent.push(id);
        }
        if maximized {
            self.set_maximized(id, true);
        }
        if fullscreen {
            self.set_fullscreen(id, true);
        }
        self.uncover(id);
        if ws == self.wm.ws {
            self.show_desktop(false);
        }
        self.arrange();
        self.refocus();
        // it was sent to another workspace: go there with it, unless the rule says no
        if rule.workspace.is_some_and(|ws| ws != self.wm.ws) && !rule.stay {
            self.show(id);
        }
    }

    /// Where a window without a frame goes on another one. One that doesn't say where goes to the middle.
    fn lay_on(&self, on: u64, mut asked: Px) -> (Px, Point<i32, Logical>) {
        asked.size = self.small_enough(asked.size);
        let under = self.wm.get(self.wm.holder(on)).map_or_else(Px::default, |w| w.content(self.output_size()));
        if asked.loc == Point::default() {
            asked.loc = under.loc + Point::from(((under.size.w - asked.size.w) / 2, (under.size.h - asked.size.h) / 2));
        }
        (asked, under.loc)
    }

    /// A window without a frame is as big as its app wants, but its picture must not fill the memory.
    fn small_enough(&self, size: Size<i32, Logical>) -> Size<i32, Logical> {
        let screen = self.output_size();
        size.clamp((1, 1), (screen.w * 2, screen.h * 2))
    }

    /// The app, or somebody who drags it, wants a window without a frame somewhere else.
    pub fn lay(&mut self, id: u64, mut at: Px) {
        at.size = self.small_enough(at.size);
        let on = self.wm.get(self.wm.holder(id)).map(|w| w.content(self.output_size()).loc);
        if let Some(bare) = self.wm.get_mut(id).and_then(|w| w.bare.as_mut()) {
            *bare = (at, on.unwrap_or(bare.1));
            self.arrange();
        }
    }

    /// An app can take the frame off a window later, or want one after all.
    pub fn sort_bare(&mut self, id: u64) {
        let Some(win) = self.wm.get(id) else { return };
        let on = self.wm.parent_of(&win.window).filter(|_| draws_itself(&win.window));
        if on.is_some() == win.bare.is_some() {
            return;
        }
        let (at, ws, changes) = (win.content(self.output_size()), win.ws, self.rule_for(&win.window).look);
        let bare = on.map(|on| self.lay_on(on, at));
        let alone = if bare.is_some() { Alone::Bare } else { Alone::Same };
        let (look, area) = (self.config.window_look(&changes, alone), self.usable());
        let geo = Geo::of(look.as_deref().unwrap_or(&self.config.look));
        self.wm.trees[ws].remove(id);
        let win = self.wm.get_mut(id).unwrap();
        (win.bare, win.alone, win.look, win.geo, win.float_rect) = (bare, alone, look, geo, None);
        (win.floating, win.maximized, win.fullscreen, win.open) = (true, false, false, None);
        if bare.is_none() {
            win.fit(at.size, (at.loc.x / CW, at.loc.y / CH), area);
        }
        self.arrange();
    }

    /// Remembers where a floating window is, for the next one of the same app.
    pub fn note_place(&mut self, id: u64) {
        let Some(win) = self.wm.get(id).filter(|w| self.config.float_remember && w.floating && w.pocket.is_none()) else { return };
        if self.wm.parent_of(&win.window).is_none() && !is_dialog(&win.window) && let Some(at) = win.float_rect {
            self.places.keep(&win.app_id(), at, win.maximized);
        }
    }

    /// Takes a window off the screen for good.
    pub fn unmap(&mut self, id: u64) {
        self.leave(id, None);
        self.note_place(id);
        let Some(i) = self.wm.wins.iter().position(|w| w.id == id) else { return };
        let win = self.wm.wins.remove(i);
        self.space.unmap_elem(&win.window);
        self.wm.trees[win.ws].remove(id);
        self.wm.recent.retain(|r| *r != id);
        if self.drag.as_ref().is_some_and(|d| d.id() == id) {
            self.drop_drag();
        }
        self.arrange();
        self.refocus();
    }

    /// A floating app that picked another size than it was given gets a frame that fits.
    fn follow_app_size(&mut self, id: u64, toplevel: &ToplevelSurface) {
        let (area, screen) = (self.usable(), self.output_size());
        let resizing = self.drag.as_ref().is_some_and(|d| d.id() == id);
        let Some(win) = self.wm.get_mut(id) else { return };
        let drawn = win.window.geometry().size;
        if drawn == win.drawn || resizing {
            return;
        }
        win.drawn = drawn;
        // an answer to an older size says nothing about the newest one
        let answered = with_states(toplevel.wl_surface(), |s| s.cached_state.get::<Answered>().current().0);
        let up_to_date = answered == Some(win.content(screen).size);
        if !win.floating || win.maximized || win.fullscreen || !up_to_date {
            return;
        }
        if drawn != win.content(screen).size {
            let before = (win.float_rect, win.slack);
            win.fit(drawn, (win.rect.x, win.rect.y), area);
            if (win.float_rect, win.slack) != before {
                self.arrange();
            }
        }
    }

    /// The settings that say how big frames are have changed: floating windows keep the size of the app.
    pub fn refit(&mut self) {
        // it was made for another screen, or another look
        let had_map = self.ui.map.take().is_some();
        let (area, screen) = (self.usable(), self.output_size());
        // on another screen everything comes back into view; otherwise a window may go on hanging over the edge
        let moved = std::mem::replace(&mut self.wm.screen, screen) != screen;
        for win in &mut self.wm.wins {
            // the rule may be another one now, or gone
            let changes = rules::about(&self.config.rules, &app_id(&win.window), &title(&win.window)).look;
            win.look = self.config.window_look(&changes, win.alone);
            win.geo = Geo::of(win.look(&self.config.look));
            if win.floating && let Some(at) = win.float_rect {
                win.fit(win.window.geometry().size, (at.x, at.y), area);
                if !moved {
                    win.float_rect = win.float_rect.map(|r| Rect { x: at.x, y: at.y, ..r }.within_reach(area));
                }
            }
        }
        if had_map {
            // the map had the keyboard
            self.refocus();
        }
    }

    /// Works out every rectangle on the current workspace and tells the apps.
    pub fn arrange(&mut self) {
        let jump = std::mem::take(&mut self.wm.jump);
        if let Some(map) = &mut self.ui.map {
            // all of them can be seen
            map.changed(None);
            for ws in (0..WORKSPACES).filter(|ws| *ws != self.wm.ws).collect::<Vec<_>>() {
                self.arrange_on(ws, true);
            }
        }
        self.arrange_on(self.wm.ws, jump);
        let (screen, ws) = (self.output_size(), self.wm.ws);
        // the ones that can't be seen aren't active either
        for win in self.wm.wins.iter().filter(|w| w.ws != ws || w.minimized) {
            match win.window.underlying_surface() {
                WindowSurface::Wayland(t) => {
                    t.with_pending_state(|s| s.states.unset(Tl::Activated));
                    if t.is_initial_configure_sent() {
                        t.send_pending_configure();
                    }
                }
                WindowSurface::X11(x) => { let _ = x.set_activated(false); }
            }
        }
        // X11 keeps an order of its own, and Wine goes by it. This is from the top down, whatever Smithay's description says
        if let Some(wm) = &mut self.x11.wm {
            let order: Vec<_> = self.wm.visible().into_iter().filter_map(|w| w.window.x11_surface().cloned()).collect();
            if let Err(err) = wm.update_stacking_order_downwards(order.iter()) {
                warn!("X11 stacking: {err}");
            }
        }
        // the space only knows what can be seen; it tells apps which screen they are on
        let seen: Vec<_> = self.wm.visible().iter().rev().map(|w| (w.window.clone(), w.content(screen).loc)).collect();
        let gone: Vec<_> = self.space.elements().filter(|e| !seen.iter().any(|(w, _)| w == *e)).cloned().collect();
        for window in gone {
            self.space.unmap_elem(&window);
        }
        for (window, at) in seen {
            self.space.map_element(window, at, false);
        }
        self.queue_redraw();
    }

    /// Works out every rectangle on one workspace.
    fn arrange_on(&mut self, ws: usize, jump: bool) {
        let (area, screen) = (self.usable(), self.output_size());
        let plan = self.plan(ws);
        self.wm.trees[ws].shape(plan, area);
        let focused = self.wm.focused();
        let (tiles, room, whole) = (self.wm.trees[ws].arrange(area), self.room(), self.whole_room());
        let lone = [false, true].map(|maximized| self.alone(tiles.len(), plan.kind == Tiling::Tabs, maximized));
        let (now, look) = (self.time(), &self.config.look);
        let resizing = self.drag.as_ref().filter(|d| matches!(d, crate::input::Drag::Resize { .. })).is_some();
        for win in self.wm.wins.iter_mut().filter(|w| w.ws == ws && !w.minimized && w.bare.is_none()) {
            win.place = None;
            if win.maximized {
                (win.rect, win.place) = (area, Some(room));
            } else if let Some((_, tile)) = tiles.iter().find(|(id, _)| *id == win.id) {
                (win.rect, win.place) = (*tile, Some(spot(*tile, area, room)));
            } else if let Some(rect) = win.float_rect {
                win.rect = rect;
            }
            let alone = if win.place.is_none() { Alone::Same } else { lone[win.maximized as usize] };
            if alone != Alone::Same {
                win.place = Some(whole);
            }
            if win.alone != alone {
                win.alone = alone;
                let changes = rules::about(&self.config.rules, &app_id(&win.window), &title(&win.window)).look;
                win.look = self.config.window_look(&changes, alone);
            }
            win.geo = Geo::of(win.look(look));
            let (place, content) = (win.area(screen), win.content(screen));
            if jump || win.open.is_some_and(|run| !run.over(now)) {
                win.moves.jump(place);
            } else if win.moves.go(place, now, if resizing { 70 } else { look.move_time as u32 }, look) {
                // the next frame takes a picture of the old size
                win.old = None;
                win.stretch = !resizing;
            }
            let active = focused == Some(win.id);
            match win.window.underlying_surface() {
                WindowSurface::Wayland(t) => {
                    t.with_pending_state(|s| {
                        s.size = Some(content.size);
                        let mut set = |state, on| if on { s.states.set(state) } else { s.states.unset(state) };
                        set(Tl::Activated, active);
                        set(Tl::Fullscreen, win.fullscreen);
                        set(Tl::Maximized, win.maximized);
                        for edge in [Tl::TiledLeft, Tl::TiledRight, Tl::TiledTop, Tl::TiledBottom] {
                            set(edge, true);
                        }
                    });
                    if t.is_initial_configure_sent() {
                        t.send_pending_configure();
                    }
                }
                WindowSurface::X11(x) => {
                    let result = (|| {
                        if x.geometry() != content {
                            x.configure(content)?;
                        }
                        if x.is_activated() != active { x.set_activated(active)? }
                        if x.is_fullscreen() != win.fullscreen { x.set_fullscreen(win.fullscreen)? }
                        if x.is_maximized() != win.maximized { x.set_maximized(win.maximized)? }
                        Ok::<_, smithay::xwayland::xwm::X11SurfaceError>(())
                    })();
                    if let Err(err) = result {
                        warn!("X11 window: {err}");
                    }
                }
            }
        }
        // these go along with the window they lie on
        let on: Vec<_> = self.wm.wins.iter().filter(|w| w.ws == ws && !w.minimized && w.bare.is_some()).map(|w| (w.id, self.wm.holder(w.id))).collect();
        for (id, holder) in on {
            let corner = self.wm.get(holder).filter(|_| holder != id).map(|w| w.content(screen).loc);
            let win = self.wm.get_mut(id).unwrap();
            let (at, from) = win.bare.as_mut().unwrap();
            at.loc += corner.unwrap_or(*from) - *from;
            *from = corner.unwrap_or(*from);
            let at = *at;
            let (left, top) = (at.loc.x.div_euclid(CW), at.loc.y.div_euclid(CH));
            win.rect = Rect::new(left, top, (at.size.w + CW - 1) / CW, (at.size.h + CH - 1) / CH);
            win.place = Some(at);
            win.moves.jump(at);
            let Some(x) = win.window.x11_surface() else { continue };
            let told = if x.geometry() != at { x.configure(at) } else { Ok(()) };
            if let Err(err) = told.and_then(|()| Ok(x.set_activated(focused == Some(id))?)) {
                warn!("X11 window: {err}");
            }
        }
    }

    /// Gives the keyboard to whatever should have it now.
    /// A program that lets somebody choose a part of the screen. It goes over our menus, or nobody could take a picture of one.
    pub fn picker(&self) -> Option<smithay::desktop::LayerSurface> {
        let map = layer_map_for_output(self.output.as_ref()?);
        map.layers_on(Layer::Overlay).find(|l| picks(l)).cloned()
    }

    pub fn refocus(&mut self) {
        self.sort_settings();
        let layer = self.output.as_ref().and_then(|output| {
            let map = layer_map_for_output(output);
            let current = self.keyboard.current_focus();
            let wants = |l: &&smithay::desktop::LayerSurface| {
                let state = l.cached_state();
                match state.keyboard_interactivity {
                    KeyboardInteractivity::Exclusive => matches!(state.layer, Layer::Top | Layer::Overlay),
                    KeyboardInteractivity::OnDemand => current == Some(KeyFocus::Layer((*l).clone())),
                    KeyboardInteractivity::None => false,
                }
            };
            map.layers().rev().find(wants).cloned()
        });
        let focus = if self.lock.on {
            self.lock.surface.as_ref().map(|s| KeyFocus::Lock(s.wl_surface().clone()))
        } else if self.asks.gate.is_some() || self.ui.modal() && self.picker().is_none() {
            None
        } else if let Some(layer) = layer {
            Some(KeyFocus::Layer(layer))
        } else {
            // an X11 window has no surface at first, and would never hear that it got the keyboard
            let ready = |w: &&Win| w.window.wl_surface().is_some();
            let front = self.wm.focused();
            // it may be in front because the workspace was changed, and is the last one used from now on
            if let Some(id) = front.filter(|id| self.wm.recent.last() != Some(id)) {
                self.wm.recent.retain(|r| *r != id);
                self.wm.recent.push(id);
            }
            if let Some(win) = front.map(|id| self.wm.holder(id)).and_then(|id| self.wm.get_mut(id)) {
                win.calls = None;
            }
            front.and_then(|id| self.wm.get(id)).filter(ready).map(|w| KeyFocus::Window(w.window.clone()))
        };
        self.set_focus(focus);
    }

    pub fn set_focus(&mut self, focus: Option<KeyFocus>) {
        let keyboard = self.keyboard.clone();
        let current = keyboard.current_focus();
        if current == focus {
            return;
        }
        // each app can have an input method of its own
        if let Some(line) = &self.lines.ime {
            line.look();
        }
        // an open menu holds the keyboard for its own window; it closes when another window takes over
        if let Some(KeyFocus::Popup(popup)) = &current {
            let root = smithay::desktop::find_popup_root_surface(popup).ok();
            let same = root
                == focus.as_ref().and_then(|f| f.wl_surface()).map(|s| s.into_owned());
            if same && popup.alive() {
                return;
            }
            let serial = SERIAL_COUNTER.next_serial();
            keyboard.unset_grab(self);
            self.pointer.clone().unset_grab(self, serial, self.time().as_millis() as u32);
            // and the app has to hear that its menu is gone
            for (popup, _) in root.iter().flat_map(PopupManager::popups_for_surface) {
                if let (PopupKind::Xdg(_), Some(root)) = (&popup, &root) {
                    let _ = PopupManager::dismiss_popup(root, &popup);
                }
            }
        }
        keyboard.set_focus(self, focus, SERIAL_COUNTER.next_serial());
        self.queue_redraw();
    }

    /// Makes a window the current one. Floating windows also come to the front.
    pub fn focus(&mut self, id: u64) {
        let id = self.wm.answer_first(id).unwrap_or(id);
        if self.wm.get(id).is_none() {
            return;
        }
        self.park_for(id);
        let change = self.wm.focused() != Some(id);
        self.wm.bare = false;
        for id in [self.wm.holder(id), id] {
            self.wm.recent.retain(|r| *r != id);
            self.wm.recent.push(id);
        }
        if change {
            self.uncover(id);
        }
        if self.raise(id) || change {
            self.arrange();
        }
        self.refocus();
    }

    /// A tile can't come to the front, so a maximized window that is over it goes back to its place.
    fn uncover(&mut self, id: u64) {
        let Some(ws) = self.wm.get(id).filter(|w| !w.floating && !w.maximized && !w.fullscreen).map(|w| w.ws) else { return };
        self.wm.wins.iter_mut().filter(|w| w.ws == ws && w.id != id).for_each(|w| w.maximized = false);
    }

    /// Whether it belongs over every other window. Free windows come to the front one by one, so there only warnings do.
    fn stays_above(&self, window: &Window) -> bool {
        match self.config.window_mode {
            WindowMode::Tiles => is_dialog(window),
            WindowMode::Free => is_warning(window) && !is_child(window),
        }
    }

    /// Brings a floating window to the front; a free one with its dialogs over it. Returns whether anything changed places.
    fn raise(&mut self, id: u64) -> bool {
        if !self.wm.get(id).is_some_and(|w| w.floating || w.maximized) {
            return false;
        }
        let family = match self.wm.holder(id) {
            _ if self.config.window_mode == WindowMode::Free => self.wm.family(id),
            holder if holder != id => vec![holder, id],
            _ => vec![id],
        };
        let before: Vec<u64> = self.wm.wins.iter().map(|w| w.id).collect();
        // stable, so the others and the dialogs keep their order
        self.wm.wins.sort_by_key(|w| match w.id {
            it if !family.contains(&it) => 0,
            it if it == family[0] => 1,
            it => 2 + (it == id) as u8,
        });
        !self.wm.wins.iter().map(|w| w.id).eq(before)
    }

    /// Every window goes the way new ones do from now on.
    pub fn change_mode(&mut self) {
        let free = self.config.window_mode == WindowMode::Free;
        let above: Vec<bool> = self.wm.wins.iter().map(|w| self.stays_above(&w.window)).collect();
        self.wm.wins.iter_mut().zip(above).for_each(|(w, above)| w.above = above);
        let all: Vec<_> = self.wm.wins.iter().filter(|w| w.floating != free && w.pocket.is_none()).map(|w| w.id).collect();
        for id in all {
            let Some(win) = self.wm.get(id) else { continue };
            if !free && self.floats(&win.window, &self.rule_for(&win.window)) {
                continue;
            }
            let win = self.wm.get_mut(id).unwrap();
            let (ws, waits) = (win.ws, win.minimized);
            win.floating = free;
            if free {
                win.float_rect.get_or_insert(win.rect);
                self.wm.trees[ws].remove(id);
            } else {
                win.maximized = false;
                if !waits {
                    self.retile(id);
                }
            }
        }
        self.arrange();
        self.refocus();
    }

    /// Brings a window into view wherever it is, with its dialogs.
    pub fn show(&mut self, id: u64) {
        // somebody who comes from elsewhere goes on where they were
        let to = if self.wm.front() == Some(self.wm.holder(id)) { id } else { self.wm.last_on(id) };
        for id in self.wm.family(id) {
            self.show_one(id);
        }
        self.focus(to);
    }

    fn show_one(&mut self, id: u64) {
        let button = self.window_button(id);
        let Some(win) = self.wm.get_mut(id) else { return };
        if std::mem::take(&mut win.minimized) && self.config.look.opens() != Effect::Off && win.bare.is_none() {
            let look = win.look.clone();
            let look = look.as_deref().unwrap_or(&self.config.look);
            win.open = Some(Run::new(self.clock.now().into(), look.open_time as u32, look).along(look.open_curve));
            win.from = button;
        }
        let ws = win.ws;
        if !win.floating && !self.wm.trees[ws].has(id) {
            self.retile(id);
        }
        // it would stay hidden behind a fullscreen window otherwise
        let family = self.wm.family(id);
        let covered: Vec<_> = self.wm.wins.iter().filter(|w| w.ws == ws && w.fullscreen && !family.contains(&w.id)).map(|w| w.id).collect();
        for other in covered {
            self.set_fullscreen(other, false);
        }
        self.go_to(ws);
        self.focus(id);
        self.arrange();
        self.refocus();
    }

    fn retile(&mut self, id: u64) {
        let area = self.usable();
        let Some(ws) = self.wm.get(id).map(|w| w.ws) else { return };
        let target = self.wm.recent.iter().rev().copied().find(|r| *r != id && self.wm.trees[ws].has(*r));
        let mut tree = self.wm.trees[ws].clone();
        let found = self.add_tile(&mut tree, id, ws, target, area);
        self.wm.trees[ws] = tree;
        if !found {
            let win = self.wm.get_mut(id).unwrap();
            win.floating = true;
            win.float_rect.get_or_insert(Rect::centred_in(area.w / 2, area.h / 2, area));
        }
    }

    /// Hides the windows, or brings them back where they were.
    pub fn show_desktop(&mut self, on: bool) {
        if self.wm.bare != on {
            let now = self.time();
            self.wm.lift = Some((self.wm.lift_at(now), Run::new(now, 320, &self.config.look)));
            self.wm.bare = on;
            self.drop_drag();
            self.arrange();
            self.refocus();
            self.pointer_moved();
        }
    }

    pub fn go_to(&mut self, ws: usize) {
        if ws < WORKSPACES && self.ui.map.as_ref().is_some_and(|m| m.open()) {
            return self.leave_map(ws);
        }
        self.show_desktop(false);
        if ws >= WORKSPACES || ws == self.wm.ws {
            return;
        }
        self.drop_drag();
        let (now, look) = (self.time(), &self.config.look);
        let camera = self.wm.camera_at(now);
        (self.wm.camera, self.wm.leaving, self.wm.hand, self.wm.jump) = (None, None, None, true);
        match look.switches() {
            Switch::Slide => self.wm.camera = Some((camera, Run::new(now, look.switch_time as u32, look).along(look.switch_curve))),
            Switch::Runes | Switch::Unroll | Switch::Glitch => self.wm.leaving = Some((self.wm.ws, Run::new(now, look.switch_time as u32, look))),
            Switch::Fade => self.wm.leaving = Some((self.wm.ws, Run::new(now, look.switch_time as u32 / 2, look))),
            Switch::Off => {}
        }
        self.wm.before = std::mem::replace(&mut self.wm.ws, ws);
        self.arrange();
        self.refocus();
        self.pointer_moved();
        self.quick(crate::quick::Level::Workspace);
    }

    /// The fingers that held the workspaces are gone.
    pub fn let_go(&mut self, ws: usize) {
        if ws != self.wm.ws {
            return self.go_to(ws);
        }
        if let Some(hand) = self.wm.hand.take() {
            let look = &self.config.look;
            self.wm.camera = Some((hand, Run::new(self.time(), look.switch_time as u32, look).along(look.switch_curve)));
            self.queue_redraw();
        }
    }

    /// The workspaces on both sides are as they will be, to be seen before one gets there.
    pub fn arrange_beside(&mut self) {
        let ws = self.wm.ws;
        for ws in [ws.checked_sub(1), Some(ws + 1).filter(|ws| *ws < WORKSPACES)].into_iter().flatten() {
            self.arrange_on(ws, true);
        }
    }

    pub fn go_back(&mut self) {
        self.go_to(self.wm.before);
    }

    /// To another workspace, with everything that belongs to it.
    pub fn send_to(&mut self, id: u64, ws: usize, follow: bool) {
        let last = self.wm.last_on(id);
        for one in self.wm.family(id) {
            self.send_one(one, ws, follow);
        }
        if follow {
            self.focus(last);
        }
    }

    fn send_one(&mut self, id: u64, ws: usize, follow: bool) {
        let from = self.wm.ws;
        if !follow {
            // into its new place, if that can be seen
            let chip = self.ui.parts.iter().find(|(_, part)| *part == crate::ui::BarPart::Workspace(ws)).map(|(r, _)| *r);
            self.leave(id, chip);
            if chip.is_some() {
                self.ui.landed = Some((ws, Run::new(self.time(), 700, &self.config.look)));
            }
        }
        let Some(win) = self.wm.get_mut(id).filter(|w| w.ws != ws && ws < WORKSPACES) else { return };
        let old = std::mem::replace(&mut win.ws, ws);
        let tiled = !win.floating && !win.minimized;
        self.wm.trees[old].remove(id);
        if tiled {
            self.retile(id);
        }
        if self.wm.get(id).is_some_and(|w| w.fullscreen) {
            for other in self.wm.wins.iter_mut().filter(|w| w.ws == ws && w.id != id) {
                other.fullscreen = false;
            }
        }
        if follow && old == from {
            self.go_to(ws);
            self.focus(id);
        }
        self.arrange();
        self.refocus();
    }

    pub fn set_fullscreen(&mut self, id: u64, on: bool) {
        let Some(ws) = self.wm.get(id).map(|w| w.ws) else { return };
        for win in self.wm.wins.iter_mut().filter(|w| w.ws == ws) {
            win.fullscreen = on && win.id == id;
        }
        self.arrange();
        self.refocus();
    }

    pub fn set_maximized(&mut self, id: u64, on: bool) {
        if let Some(win) = self.wm.get_mut(id) {
            win.maximized = on;
            self.arrange();
        }
    }

    /// The same, but it was the app that asked. A tile nobody has touched yet only remembers how it was the last time.
    pub fn maximize_for_app(&mut self, id: u64, on: bool) {
        if self.wm.get(id).is_some_and(|w| !on || w.floating || w.used) {
            self.set_maximized(id, on);
        }
    }

    /// Some apps only say after a window is shown that it is a dialog or can't change size.
    pub fn float_late(&mut self, id: u64) {
        self.sort_bare(id);
        let area = self.usable();
        let late = self.wm.get(id).is_some_and(|w| !w.above && self.stays_above(&w.window));
        if let Some(win) = self.wm.get_mut(id).filter(|_| late) {
            win.above = true;
            self.arrange();
        }
        let Some(win) = self.wm.get_mut(id).filter(|w| !w.floating && wants_float(&w.window)) else { return };
        win.floating = true;
        if win.window.is_x11() {
            win.drawn = fixed_size(&win.window).unwrap_or(win.drawn);
        }
        let ((w, h), middle) = (cells(win.geo, win.drawn).0, (area.x + area.w / 2, area.y + area.h / 2));
        win.fit(win.drawn, (middle.0 - w / 2, middle.1 - h / 2), area);
        let ws = win.ws;
        self.wm.trees[ws].remove(id);
        self.arrange();
    }

    pub fn toggle_float(&mut self, id: u64) {
        let area = self.usable();
        let Some(win) = self.wm.get_mut(id) else { return };
        win.maximized = false;
        win.fullscreen = false;
        win.floating = !win.floating;
        let ws = win.ws;
        if win.floating {
            // a bit smaller than the tile, so it's plain what happened
            let r = win.rect;
            let rect = win.float_rect.unwrap_or_else(|| {
                let (w, h) = ((r.w * 3 / 4).clamp(MIN_W, area.w), (r.h * 3 / 4).clamp(MIN_H, area.h));
                Rect::centred_in(w, h, area)
            });
            if win.float_rect.is_none() {
                win.slack = (0, 0);
            }
            win.float_rect = Some(rect.clamp_to(area));
            self.wm.trees[ws].remove(id);
        } else {
            // a tile lies beside the others, not over them
            win.top = false;
            self.retile(id);
        }
        self.focus(id);
        self.arrange();
    }

    /// Keeps a window over all others, or no longer. A tile comes out of the others first.
    pub fn toggle_top(&mut self, id: u64) {
        let Some(win) = self.wm.get_mut(id) else { return };
        win.top = !win.top;
        if win.top && !win.floating && !win.maximized && !win.fullscreen {
            self.toggle_float(id);
        }
        self.queue_redraw();
        self.pointer_moved();
    }

    /// Out of sight, with its dialogs: a window that waits for a hidden answer looks dead.
    pub fn minimize(&mut self, id: u64) {
        for one in self.wm.family(id) {
            self.minimize_one(one);
        }
    }

    /// Where the bar shows this window.
    fn window_button(&self, id: u64) -> Option<Px> {
        self.dock.of_window(id).or_else(|| self.ui.parts.iter().find(|(_, part)| *part == crate::ui::BarPart::Window(id)).map(|(r, _)| *r))
    }

    fn minimize_one(&mut self, id: u64) {
        self.leave(id, self.window_button(id));
        let Some(win) = self.wm.get_mut(id) else { return };
        win.minimized = true;
        win.fullscreen = false;
        let ws = win.ws;
        self.wm.trees[ws].remove(id);
        self.arrange();
        self.refocus();
    }

    /// The pocket this new window was asked for, if it was.
    fn for_pocket(&mut self, window: &Window) -> Option<String> {
        let (_, program, since) = self.pocket.as_ref()?;
        let ours = self.pid_of(window).is_some_and(|pid| {
            // SAFETY: plain calls that only look
            unsafe { libc::getpgid(pid) == *program }
        });
        // a program that was running already has opened it, and the one we started is gone
        let handed_over = || self.time().saturating_sub(*since) < Duration::from_secs(10) && unsafe { libc::kill(-*program, 0) } != 0;
        if ours || handed_over() { self.pocket.take().map(|p| p.0) } else { None }
    }

    fn pocket_place(&self) -> Rect {
        let (area, set) = (self.usable(), &self.config.pockets);
        let (w, h) = (area.w * set.wide / 100, area.h * set.high / 100);
        let (x, y) = match set.at {
            PocketAt::Middle => (area.w - w, area.h - h),
            PocketAt::Top => (area.w - w, 0),
            PocketAt::Bottom => (area.w - w, 2 * (area.h - h)),
            PocketAt::Left => (0, area.h - h),
            PocketAt::Right => (2 * (area.w - w), area.h - h),
        };
        Rect::new(area.x + x / 2, area.y + y / 2, w, h)
    }

    /// Where they come out has been changed in the settings.
    pub fn place_pockets(&mut self) {
        let place = self.pocket_place();
        let ours: Vec<u64> = self.wm.wins.iter().filter(|w| w.pocket.is_some() && fixed_size(&w.window).is_none()).map(|w| w.id).collect();
        for id in ours {
            let rule = self.wm.get(id).map(|w| self.rule_for(&w.window));
            if let Some(win) = self.wm.get_mut(id).filter(|_| rule.is_some_and(|r| r.size.is_none() && r.at.is_none())) {
                (win.float_rect, win.slack) = (Some(place), (0, 0));
            }
        }
        self.arrange();
    }

    /// A click beside a window from a pocket puts it back, if the user wants that.
    pub fn put_back_pockets(&mut self, clicked: Option<u64>) {
        if !self.config.pockets.away {
            return;
        }
        let ws = self.wm.ws;
        let out: Vec<u64> = self.wm.wins.iter().filter(|w| w.pocket.is_some() && w.ws == ws && !w.minimized).map(|w| w.id).collect();
        for id in out {
            if clicked.is_none_or(|c| !self.wm.family(id).contains(&c)) {
                self.minimize(id);
            }
        }
    }

    /// Takes a window out of its pocket, or puts it back. The first time, a command opens it.
    pub fn pocket(&mut self, name: &str, command: &str) {
        let Some(id) = self.wm.wins.iter().find(|w| w.pocket.as_deref() == Some(name)).map(|w| w.id) else {
            // one that is still starting isn't started twice
            let command = if command.is_empty() { self.config.terminal.as_str() } else { command };
            let coming = self.pocket.as_ref().is_some_and(|(n, _, since)| n == name && self.time().saturating_sub(*since) < Duration::from_secs(3));
            if !coming && let Some(program) = self.start(command, &[]) {
                self.pocket = Some((name.into(), program, self.time()));
            }
            return;
        };
        let win = self.wm.get(id).unwrap();
        let there = win.ws == self.wm.ws && !win.minimized && !self.wm.bare;
        if there && self.wm.focused().is_some_and(|f| self.wm.family(id).contains(&f)) {
            return self.minimize(id);
        }
        for one in self.wm.family(id) {
            self.send_one(one, self.wm.ws, false);
        }
        self.show(id);
    }

    /// Makes a window so many letters wider and taller.
    pub fn grow(&mut self, id: u64, dw: i32, dh: i32) {
        let (area, ws) = (self.usable(), self.wm.ws);
        let Some(win) = self.wm.get_mut(id).filter(|w| !w.fullscreen && !w.maximized) else { return };
        let r = win.rect;
        if win.floating {
            let (w, h) = ((r.w + dw).clamp(MIN_W, area.w), (r.h + dh).clamp(MIN_H, area.h));
            // the middle stays where it is
            let to = Rect::new(r.x - (w - r.w) / 2, r.y - (h - r.h) / 2, w, h).clamp_to(area);
            (win.float_rect, win.slack, win.unsnapped) = (Some(to), (0, 0), None);
        } else {
            let tree = &mut self.wm.trees[ws];
            if dw != 0 && !tree.set_edge(id, Dir::Right, r.x + r.w + dw, area) {
                tree.set_edge(id, Dir::Left, r.x - dw, area);
            }
            if dh != 0 && !tree.set_edge(id, Dir::Down, r.y + r.h + dh, area) {
                tree.set_edge(id, Dir::Up, r.y - dh, area);
            }
        }
        self.arrange();
    }

    /// Brings every minimised window back, onto this workspace. What is in a pocket stays there.
    pub fn restore_all(&mut self) {
        let ids: Vec<_> = self.wm.wins.iter().filter(|w| w.minimized && w.pocket.is_none()).map(|w| w.id).collect();
        for id in &ids {
            self.wm.get_mut(*id).unwrap().ws = self.wm.ws;
        }
        for id in ids {
            self.show(id);
        }
    }

    pub fn close(&mut self, id: u64) {
        match self.wm.get(id).map(|w| w.window.underlying_surface()) {
            Some(WindowSurface::Wayland(t)) => t.send_close(),
            Some(WindowSurface::X11(x)) => { let _ = x.close(); }
            None => {}
        }
        self.knock(id, true);
    }

    /// The program a window belongs to.
    fn pid_of(&self, window: &Window) -> Option<i32> {
        match window.underlying_surface() {
            WindowSurface::Wayland(t) => {
                t.wl_surface().client().and_then(|c| c.get_credentials(&self.dh).ok()).map(|c| c.pid)
            }
            WindowSurface::X11(x) => x.get_client_pid().ok().or(x.pid()).map(|p| p as i32),
        }
    }

    pub fn kill(&mut self, id: u64) {
        let Some(win) = self.wm.get(id) else { return };
        let pid = self.pid_of(&win.window);
        // 0 and 1 are never an app, and killing ourselves would end the session
        match pid.filter(|p| *p > 1 && *p != std::process::id() as i32) {
            Some(pid) => {
                let _ = std::process::Command::new("kill").args(["-9", &pid.to_string()]).status();
            }
            None => self.close(id),
        }
    }

    pub fn centre(&mut self, id: u64) {
        let area = self.usable();
        if let Some(win) = self.wm.get_mut(id).filter(|w| w.floating) {
            win.float_rect = Some(Rect::centred_in(win.rect.w, win.rect.h, area));
            self.arrange();
        }
    }

    fn neighbour_of(&self, id: u64, dir: Dir) -> Option<u64> {
        // tabs lie beside each other
        let tree = &self.wm.trees[self.wm.ws];
        if tree.kind() == Tiling::Tabs && tree.has(id) && matches!(dir, Dir::Left | Dir::Right) {
            let ids = tree.ids();
            let at = ids.iter().position(|i| *i == id)?;
            if let Some(next) = if dir == Dir::Left { at.checked_sub(1) } else { Some(at + 1) }.and_then(|i| ids.get(i)) {
                return Some(*next);
            }
        }
        let all: Vec<_> = self.wm.visible().iter().filter(|w| w.bare.is_none()).map(|w| (w.id, w.rect)).collect();
        let from = *all.iter().find(|(other, _)| *other == id)?;
        neighbour(from, &all, dir)
    }

    pub fn focus_towards(&mut self, dir: Dir) {
        let next = match self.wm.front() {
            Some(id) => self.neighbour_of(id, dir).or_else(|| match self.config.edge {
                Beyond::Around => self.other_end(id, dir),
                _ => None,
            }),
            None => self.wm.visible().first().map(|w| w.id),
        };
        if let Some(next) = next {
            self.pick(next);
        } else if self.config.edge == Beyond::Workspace {
            let by = match dir { Dir::Left | Dir::Up => -1, Dir::Right | Dir::Down => 1 };
            self.go_to((self.wm.ws as i32 + by).clamp(0, WORKSPACES as i32 - 1) as usize);
        }
    }

    /// The window at the far end, looking the other way.
    fn other_end(&self, id: u64, dir: Dir) -> Option<u64> {
        let back = match dir { Dir::Left => Dir::Right, Dir::Right => Dir::Left, Dir::Up => Dir::Down, Dir::Down => Dir::Up };
        // each one is further away than the one before it
        let last = (0..self.wm.wins.len()).try_fold(id, |id, _| self.neighbour_of(id, back).ok_or(id)).unwrap_or_else(|last| last);
        (last != id).then_some(last)
    }

    /// Goes to a window because a key said so; the pointer may come along.
    fn pick(&mut self, id: u64) {
        self.focus(self.wm.last_on(id));
        self.bring_mouse();
    }

    /// Puts the pointer on the active window, if the user wants that and it isn't there yet.
    pub fn bring_mouse(&mut self) {
        let Some(win) = self.wm.focused().filter(|_| self.config.mouse_along).and_then(|id| self.wm.get(id)) else { return };
        let area = win.content(self.output_size());
        if !area.to_f64().contains(self.pointer.current_location()) {
            let middle = area.loc + Point::from((area.size.w / 2, area.size.h / 2));
            self.pointer.set_location(self.clamp_to_output(middle.to_f64()));
            self.pointer_moved();
            self.queue_redraw();
        }
    }

    /// The next window of this workspace, or the one before, around and around.
    pub fn focus_step(&mut self, by: i32) {
        let ws = self.wm.ws;
        let mut ids = self.wm.trees[ws].ids();
        // the others by age, so that they keep their places
        let mut rest: Vec<u64> = self.wm.visible().iter().filter(|w| w.bare.is_none()).map(|w| w.id).filter(|id| !ids.contains(id)).collect();
        rest.sort();
        ids.extend(rest);
        let at = self.wm.front().and_then(|id| ids.iter().position(|i| *i == id));
        if let Some(next) = (!ids.is_empty()).then(|| at.map_or(0, |at| (at as i32 + by).rem_euclid(ids.len() as i32) as usize)) {
            self.pick(ids[next]);
        }
    }

    /// Swaps two tiles; a floating window moves instead.
    pub fn push_towards(&mut self, dir: Dir) {
        let Some(id) = self.wm.front() else { return };
        let area = self.usable();
        if let Some(win) = self.wm.get_mut(id).filter(|w| w.floating) {
            let r = win.rect;
            let (dx, dy) = match dir { Dir::Left => (-4, 0), Dir::Right => (4, 0), Dir::Up => (0, -2), Dir::Down => (0, 2) };
            win.float_rect = Some(Rect::new(r.x + dx, r.y + dy, r.w, r.h).clamp_to(area));
        } else if let Some(other) = self.neighbour_of(id, dir) {
            let ws = self.wm.ws;
            self.wm.trees[ws].swap(id, other);
        }
        self.arrange();
    }

    pub fn flip_split(&mut self) {
        let ws = self.wm.ws;
        match self.plan(ws).kind {
            Tiling::Halves => {
                if let Some(id) = self.wm.front() {
                    self.wm.trees[ws].flip(id);
                    self.arrange();
                }
            }
            Tiling::Columns => self.change_tiling(Ok(Tiling::Rows)),
            Tiling::Rows => self.change_tiling(Ok(Tiling::Columns)),
            _ => {}
        }
    }

    /// Where a window's or panel's pixel (0, 0) of its visible part is on screen.
    pub fn root_origin(&self, root: &WlSurface) -> Option<Point<i32, Logical>> {
        if let Some(win) = self.wm.id_of(root).and_then(|id| self.wm.get(id)) {
            return Some(win.origin(self.output_size()) + win.window.geometry().loc);
        }
        let layer = self.layer_of(root)?;
        Some(layer_map_for_output(self.output.as_ref()?).layer_geometry(&layer)?.loc)
    }

    /// Where a surface's own (0, 0) is, for a main surface.
    pub fn surface_origin(&self, surface: &WlSurface) -> Option<Point<f64, Logical>> {
        let win = self.wm.get(self.wm.id_of(surface)?)?;
        Some(win.origin(self.output_size()).to_f64())
    }

    /// Drops what died without saying so and keeps the space and popups current. Runs every loop.
    pub fn tidy(&mut self) {
        let dead: Vec<_> = self.wm.wins.iter().filter(|w| !w.window.alive()).map(|w| w.id).collect();
        for id in dead {
            self.unmap(id);
        }
        self.wm.waiting.retain(|w| w.window.alive());
        self.x11.loose.retain(|w| w.alive());
        if !self.awake.is_empty() {
            self.check_awake();
        }
        if self.dnd_icon.as_ref().is_some_and(|(icon, _)| !icon.alive()) {
            self.dnd_icon = None;
        }
        self.tidy_casts();
        self.renew_drop();
        self.watch_bar();
        self.watch_dock();
        self.ask_next();
        self.ask_stuck();
        self.space.refresh();
        self.popups.cleanup();
    }
}
