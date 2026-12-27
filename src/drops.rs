//! What is in the small menus of the bar, and what happens when something in them is chosen.

use crate::{
    menu::{Form, Item, Kind},
    share::What,
    state::Rune,
    ui::BarPart,
};

#[derive(Clone, PartialEq, Debug)]
pub enum Act {
    Nothing,
    /// one of the apps that see something, or all of them
    StopSharing(Option<u64>),
}

impl Act {
    /// The same for something that was pulled to `to` percent.
    pub fn at(&self, _to: i32) -> Self {
        self.clone()
    }

    /// What the icon in front of something to pull does.
    pub fn other(&self) -> Option<Self> {
        None
    }
}

impl Rune {
    pub fn drop_items(&self, part: BarPart) -> (String, Vec<Item>) {
        match part {
            BarPart::Sharing => ("Who can see your screen".into(), self.sharing_items()),
            _ => Default::default(),
        }
    }

    fn sharing_items(&self) -> Vec<Item> {
        let all = self.shared();
        let mut out = Vec::new();
        for (app, what, _) in &all {
            let what = match what {
                What::Screen => "the whole screen".into(),
                What::Window(id) => self.wm.get(*id).map_or("a window".into(), |w| w.title()),
            };
            out.push(Item::text('\u{f0118}', app.clone(), what));
        }
        for (app, _, id) in &all {
            out.push(Item::act(Form::Line, '\u{f04db}', if all.len() == 1 { "Stop sharing".into() } else { format!("Stop {app}") }, "", Act::StopSharing(Some(*id))));
        }
        if all.len() > 1 {
            out.push(Item::act(Form::Line, '\u{f04db}', "Stop all of them", "", Act::StopSharing(None)));
        }
        out
    }

    /// Keeps the open menu of the bar as things are. Runs every loop.
    pub fn renew_drop(&mut self) {
        let Some(Kind::Drop(part)) = self.ui.menu.as_ref().map(|m| m.kind) else { return };
        let new = self.drop_items(part);
        if new.1.is_empty() {
            return self.close_menu();
        }
        let room = self.menu_room();
        if let Some(menu) = &mut self.ui.menu {
            menu.renew(new, room);
        }
    }

    pub fn act(&mut self, act: Act) {
        match act {
            Act::Nothing => {}
            Act::StopSharing(which) => self.stop_sharing(which),
        }
        self.queue_redraw();
    }
}
