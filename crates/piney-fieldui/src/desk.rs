//! Not the game's: the rules' menus, rows and lines where there is no field
//! (docs/port/menus.md): on the desktop and The World's title page, which have
//! `ccDtMenu` and not `ccMenuCtrl`. The field's menu code runs on a world with
//! nobody in it, and what it draws goes over the stage's picture.

use std::sync::Arc;

use piney_data::archive::Archive;
use piney_data::iso::Iso;
use piney_desktop::SaveState;
use piney_desktop::draw::anm::Ctx as Paint;
use piney_desktop::draw::view::View;
use piney_desktop::event::dtmenu::Listed;
use piney_desktop::event::message::Said;
use piney_input::Pad;
use piney_render::Frame;
use piney_rules::menu::Asked;

use crate::ctrl::{Boot, Ctx, Draw, SE_OPEN};
use crate::menus::own;
use crate::{FRAME_RATE, FieldUi, Request, World, render};

/// The field's menu code beside a stage's.
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct Desk {
    ui: FieldUi,
    /// The frames it has made, two of the stage's to one at 60 a second, and
    /// the pad of a first one, until the second.
    frames: u32,
    kept: Option<Pad>,
    /// A menu is up; it is from the stage's list, and goes back there.
    up: bool,
    from_list: bool,
    /// The rules' row in that list the cursor was on.
    on: Option<usize>,
}

impl Desk {
    pub fn new(iso: &mut Iso, archive: &Arc<Archive>) -> piney_data::Result<Desk> {
        let mut ui = FieldUi::new(iso, archive)?;
        // It waits for no party, and has nothing of the field's display to show.
        ui.ctrl.boot = Boot::Running;
        ui.ctrl.forbid = 1;
        Ok(Desk { ui, frames: 0, kept: None, up: false, from_list: false, on: None })
    }

    /// Whether a menu is up, or its window is still going.
    pub fn is_open(&self) -> bool {
        let c = &self.ui.ctrl;
        c.open_req >= 0 || c.check_menu_type() != -1 || c.alpha != 0
    }

    /// The menu's task, for inspection.
    pub fn ctrl(&self) -> &crate::ctrl::MenuCtrl {
        &self.ui.ctrl
    }

    /// Whether there is anything of it to be seen.
    pub fn shows(&self) -> bool {
        self.is_open() || self.ui.ctrl.msg.window_status != 0 || !self.ui.ctrl.notes.is_empty()
    }

    /// `asked` comes up. From the stage's list it does so without a sound, as
    /// one from PERSONAL does.
    pub fn open(&mut self, asked: Asked, from_list: bool) {
        self.ui.open_own(asked);
        (self.up, self.from_list) = (true, from_list);
    }

    /// Whether the player went back, once the menu that was up has closed: from
    /// the moment it begins to, or, where the list comes again, when it has gone.
    pub fn left(&mut self) -> Option<bool> {
        let back = self.ui.ctrl.own_left().filter(|_| self.up)?;
        if back && self.from_list && self.is_open() {
            return None;
        }
        self.up = false;
        Some(back)
    }

    /// The lines wait, as they do in The World while it stands still: the stage
    /// has a menu up, or an event.
    pub fn hold_lines(&mut self, hold: bool) {
        if !self.is_open() {
            self.ui.ctrl.still = hold.into();
        }
    }

    /// A frame of the stage's, `rate` vertical blanks long, over `frame`: the
    /// rules' rows in the list that is up, and what else there is.
    pub fn step(&mut self, pad: &Pad, save: &mut SaveState, listed: Option<Listed>, rate: u32, frame: &mut Frame) {
        let whole = rate >= FRAME_RATE || self.kept.is_some();
        let mut now = *pad;
        if let Some(was) = self.kept.take() {
            now.push = was.push | now.push;
            now.repeat = was.repeat | now.repeat;
        }
        if whole {
            // The stage has the buttons while its list is up.
            let pad = if self.up { now } else { Pad::default() };
            let on = listed.as_ref().and_then(|l| l.on);
            let moved = std::mem::replace(&mut self.on, on) != on;
            if let Some(l) = &listed {
                self.with(&pad, save, |ui, x| own::listed_help(ui, x, l, moved));
            }
            let opens = self.ui.ctrl.open_req >= 0 && self.from_list;
            self.ui.run(&pad, &World::default(), save, self.frames);
            self.frames = self.frames.wrapping_add(1);
            if opens {
                self.ui.requests.retain(|r| *r != Request::Se(SE_OPEN));
            }
        } else {
            self.kept = Some(*pad);
        }
        let rows = listed.map(|l| {
            self.with(pad, save, |ui, x| own::listed(ui, x, &l));
            std::mem::take(&mut self.ui.ctrl.draws)
        });
        let mut ctx = Paint::new(View::default());
        // Its texts are numbered after those there are.
        ctx.uploads = std::mem::take(&mut frame.uploads);
        let draws: Vec<&[Draw]> = rows.as_deref().into_iter().chain([&self.ui.draws[..]]).collect();
        for draws in draws {
            let ui = &self.ui;
            render::draw(draws, &ui.textures, &ui.fonts, &save.names(), &ui.ctrl.face_tex, &mut ctx, ui.fit());
        }
        let own = ctx.finish();
        frame.uploads = own.uploads;
        frame.cmds.extend(own.cmds);
    }

    /// `f` on the menu's code, as a frame of it has them.
    fn with(&mut self, pad: &Pad, save: &mut SaveState, f: impl FnOnce(&mut crate::ctrl::MenuCtrl, &mut Ctx)) {
        let ui = &mut self.ui;
        let mut x = Ctx {
            pad,
            world: World::default(),
            save,
            texts: &ui.texts,
            fonts: &ui.fonts,
            req: &mut ui.requests,
            count: self.frames,
            frame_rate: FRAME_RATE,
            target: None,
            target_prev: None,
        };
        f(&mut ui.ctrl, &mut x);
    }

    /// The sounds and the voice's end, since the last call.
    pub fn take_requests(&mut self) -> Vec<Request> {
        let mut all = self.ui.take_requests();
        all.retain(|r| matches!(r, Request::Se(_) | Request::SeNote { .. } | Request::VoiceStop));
        all
    }

    /// What is said in the window from this frame on.
    pub fn take_said(&mut self) -> Option<Said> {
        self.ui.take_said()
    }
}
