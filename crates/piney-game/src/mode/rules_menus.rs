//! Not the game's: the rules' menus, rows and lines on the desktop and The
//! World's title page (docs/port/menus.md), whose START button's menu is the one
//! `ccDtMenu`. The field's menu code (`piney_fieldui::desk`) runs beside it from
//! the first time there is something to show.

use piney_desktop::SaveState;
use piney_desktop::event::dtmenu::DtMenu;
use piney_fieldui::Request;
use piney_fieldui::desk::Desk;
use piney_input::Pad;
use piney_render::Frame;
use piney_rules::menu::Asked;

use crate::mode::Event;
use crate::mode::desktop::HostState;
use crate::mode::heard::{self, How};

/// What a stage has of it.
#[derive(Clone, Default, serde::Serialize, serde::Deserialize)]
pub(crate) struct RulesMenus {
    desk: Option<Box<Desk>>,
    /// Its disc could not be read: said once.
    failed: bool,
    /// A menu that has come up while the last one's window is still going.
    asked: Option<(Asked, bool)>,
}

#[cfg(test)]
impl RulesMenus {
    pub(crate) fn desk(&self) -> Option<&Desk> {
        self.desk.as_deref()
    }
}

impl HostState {
    /// What the rules have beside the menu `menu` this frame, over `frame`. In
    /// an `event`, as under a menu of the game's, their lines wait.
    pub(crate) fn rules_menus(
        &mut self,
        (menu, state): (&mut DtMenu, &mut SaveState),
        pad: &Pad,
        (rate, event): (u32, bool),
        frame: &mut Frame,
    ) {
        let hold = event || menu.is_open();
        if let Some(asked) = menu.take_own() {
            self.own.asked = Some(asked);
        }
        let new = self.own.asked.is_some() || menu.listed().is_some() || (state.rules.has_notes() && !hold);
        if !new && self.own.desk.as_ref().is_none_or(|d| !d.shows()) {
            return;
        }
        if self.own.desk.is_none() && !self.own.failed {
            match self.desk() {
                Ok(d) => self.own.desk = Some(Box::new(d)),
                Err(e) => {
                    tracing::warn!("the rules' menus: {e}");
                    self.own.failed = true;
                }
            }
        }
        let Some(desk) = &mut self.own.desk else {
            if self.own.asked.take().is_some() {
                menu.own_left(true);
            }
            return;
        };
        if !desk.is_open()
            && let Some((asked, from_list)) = self.own.asked.take()
        {
            desk.open(asked, from_list);
        }
        desk.hold_lines(hold);
        desk.step(pad, state, menu.listed(), rate, frame);
        if let Some(back) = desk.left() {
            menu.own_left(back);
        }
        for r in desk.take_requests() {
            self.events.push(match r {
                Request::VoiceStop => Event::VoiceStop,
                Request::SeNote { n, note } => Event::SeNote { n: n.max(0) as usize, note: note as i8 },
                Request::Se(n) => Event::Se(n),
                _ => continue,
            });
        }
        let volume = self.announcements.as_ref().map(|a| a.volume);
        if let (Some(said), Some(volume)) = (desk.take_said(), volume) {
            let sums = heard::told(state, volume, &said, How { voiced: false, balloon: false });
            self.events.push(heard::in_the_window(sums));
        }
    }

    fn desk(&self) -> Result<Desk, String> {
        let archive = self.archive.as_ref().ok_or("no archive")?;
        let mut iso = crate::open_disc(&self.iso).map_err(|e| e.to_string())?;
        Desk::new(&mut iso, archive).map_err(|e| e.to_string())
    }
}
