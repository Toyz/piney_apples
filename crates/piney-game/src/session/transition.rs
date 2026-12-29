//! `ccGame::ChangeRequest`: a change of scene inside The World and a
//! change of mode, the stage left and the next one entered.

use super::*;

/// A stage left for another mode ([`Stage::leave`]).
pub(super) struct Left {
    pub(super) state: SaveState,
    pub(super) vm: Option<Vm>,
    /// The scripts' `scene` on the desktop, which The World follows.
    pub(super) scene: Option<crate::host::field_host::SceneChange>,
    /// The title's `ccSaveSys`, for the desktop's Data screen.
    pub(super) card_position: Option<(i32, i32)>,
}

impl Stage {
    /// The stage left: the save and the event task it hands on, and what
    /// else the next mode reads of it; The World's through `area` (its
    /// scene's leaving is the session's). None for no stage.
    pub(super) fn leave(self, area: impl FnOnce(AreaMode) -> (SaveState, Option<Vm>)) -> Option<Left> {
        let left = |(state, vm)| Left { state, vm, scene: None, card_position: None };
        Some(match self {
            Stage::Title(t) => {
                let Title { demo, mut state, vm, .. } = *t;
                // The title writes into its own copy of the save: New
                // Game's, or the one Load read from the card; and the
                // rules' states with it (a load's sidecar).
                state.save = demo.save().clone();
                state.rules = demo.rules().clone();
                // One `ccSaveSys` from boot: the Data screen starts where
                // the title's Load left it.
                Left { card_position: Some(demo.card_position()), ..left((state, vm)) }
            }
            Stage::Desktop(d) => {
                let scene = d.scene_change().cloned();
                Left { scene, ..left(d.leave()) }
            }
            Stage::TopPage(t) => left(t.leave()),
            Stage::Area(a) => left(area(*a)),
            Stage::Gone => return None,
        })
    }
}

impl Session {
    /// The change of scene once its fade out is drawn: the old mode 6 left,
    /// the next set up.
    pub(super) fn change_scene(&mut self) -> Result<(), String> {
        let stage = std::mem::replace(&mut self.stage, Stage::Gone);
        // gcmn stays resident through mode 6: its menu lists go on.
        let (mut state, vm, globals) = match stage {
            Stage::Area(a) => {
                let globals = a.ui().globals();
                let (state, vm) = self.leave_area(*a);
                (state, vm, globals)
            }
            other => {
                self.stage = other;
                return Err("a change of scene outside The World".into());
            }
        };
        match self.pending.take() {
            Some(SceneTo::Words(words)) => {
                let server = self.carry.scene.server;
                match crate::mode::area::set_generate_code(&self.env.iso, words, server, &mut state) {
                    Ok((wm, go)) => {
                        self.carry.world_man = wm.keeping_own(&self.carry.world_man);
                        self.carry.scene.go(go, &mut state.save);
                    }
                    Err(e) => tracing::warn!("{e}"),
                }
            }
            Some(SceneTo::Story(c)) => self.story_scene(&c, &mut state),
            // The scene holds the change it made.
            Some(SceneTo::Made(_)) | None => {}
        }
        self.carry.rules_leave(&mut state.rules);
        self.stage = self.world_stage(state, vm, true)?;
        if let Stage::Area(a) = &mut self.stage {
            a.ui_mut().set_globals(globals);
        }
        Ok(())
    }

    /// Mode 6 left ([`AreaMode::leave`]): the carry for the next scene,
    /// the save and the event task.
    pub(super) fn leave_area(&mut self, a: AreaMode) -> (SaveState, Option<Vm>) {
        let (vm, carry) = a.leave();
        self.carry = carry;
        (self.carry.lend_state(), vm)
    }

    /// Mode 6 left for mode `num`: as [`Session::leave_area`] after
    /// `ChangeRequest(num)`'s `InitScene`
    /// ([`piney_world::area::Scene::change_request`]), so
    /// `WORLD_MAN::Quit` (INF main 0x0019c740) runs with `game.area` -1
    /// and frees every map it kept (0x0019cb90); and that mode's set-up
    /// frees the area file (`ccFileExistCheck` on its own list:
    /// ccSetupDesktop 0x00168474, ccSetupToppage 0x001686c4, the soft
    /// reset's on gcmn's 0x00167bdc).
    pub(super) fn leave_for_mode(&mut self, a: AreaMode, num: i32) -> (SaveState, Option<Vm>) {
        let mut left = self.leave_area(a);
        self.carry.scene.change_request(num);
        self.carry.quit_maps();
        self.carry.resident = Default::default();
        // The next log in is an arrival.
        (self.carry.rule_place, self.carry.rule_made) = (None, None);
        left.0.rules.nowhere();
        left
    }

    /// The scripts' `area n` and `scene` (`c`) applied to the session's
    /// `WORLD_MAN` and scene.
    pub(super) fn story_scene(&mut self, c: &crate::host::field_host::SceneChange, state: &mut SaveState) {
        // Instruction 118 `area n` (ccEvAreaCodeAdd): a story area past 13
        // is SimGenerateCode of its words on this server. Its `scene`
        // follows in the same frame and puts every task to sleep, so no
        // draw comes between.
        if let Some((n, _)) = c.area {
            let server = self.carry.scene.server;
            match crate::mode::area::ev_area(&self.env.iso, i32::from(n), server, state) {
                // SimGenerateCode frees nothing: the scene's set-up runs
                // Quit.
                Ok(Some(wm)) => self.carry.world_man = wm.keeping_own(&self.carry.world_man),
                // 1-13 (and Quarantine's 126): no words; the same
                // WORLD_MAN takes the number (its fixed story map, model
                // and flags). For 1-13 WORLD_MAN::Quit runs first on the
                // scene as it is, unless in a town (INF main 0x001b0500).
                Ok(None) => {
                    match crate::mode::area::ev_area_number(
                        &self.env.iso,
                        i32::from(n),
                        &self.carry.world_man,
                        &state.save,
                    ) {
                        Ok(wm) => {
                            if (1..=13).contains(&n) && self.carry.scene.area != piney_world::area::kind::TOWN {
                                self.carry.quit_maps();
                            }
                            self.carry.world_man = wm;
                        }
                        Err(e) => tracing::warn!("{e}"),
                    }
                }
                Err(e) => tracing::warn!("{e}"),
            }
        }
        let go = piney_data::area::Go::ChangeScene(c.scene.map(i32::from));
        self.carry.scene.go(go, &mut state.save);
    }

    /// Whether the port has the scene `go` leads to: Mac Anu and Dun
    /// Loireag of the Root Towns, and the fields and dungeons.
    pub(super) fn ported(go: piney_data::area::Go) -> bool {
        use piney_data::area::Go;
        match go {
            Go::ChangeArea(a, n) => a != piney_world::area::kind::TOWN || piney_world::town_ported(n),
            Go::ChangeScene([a, t, ..]) => a != piney_world::area::kind::TOWN || piney_world::town_ported(t),
        }
    }

    /// `ccGame::ChangeArea(area, n)` in the scene playing, as a menu
    /// makes it (for tests).
    #[cfg(test)]
    pub(super) fn change_area_now(&mut self, area: i32, n: i32) {
        if let Stage::Area(a) = &mut self.stage {
            a.change_area(area, n);
        }
    }

    /// `ccGame::ChangeRequest` as the session takes it, the one way every
    /// change goes: its `gameInterrupt`; then another mode set up
    /// ([`Session::change_mode`]), or `ccSetupGameCtrl`'s fade out drawn
    /// over the scene (a replaced one's `ccSoundFadeOut`, MUT main
    /// 0x00168bb4) before the next is set up ([`Session::change_scene`]).
    /// A change of scene asked during one is dropped, as is a story scene
    /// in a Root Town the port does not have.
    pub(super) fn change_request(&mut self, c: impl Into<Change>) {
        let to = match c.into() {
            Change::Mode(num) => {
                self.events.push(Event::GameInterrupt { replaced: self.scene().changed() });
                if matches!(self.stage, Stage::Title(_)) && num == request::DESKTOP {
                    self.loading = Some((num, LOAD_FRAMES));
                } else if let Err(e) = self.change_mode(num) {
                    tracing::warn!("{e}");
                }
                return;
            }
            Change::Scene(to) => to,
        };
        if self.leaving.is_some() {
            return;
        }
        let replaced = match &to {
            SceneTo::Made(scene) => scene.changed(),
            // A gate's words always take a town's party out to a new area.
            SceneTo::Words(_) => true,
            SceneTo::Story(c) => {
                let go = piney_data::area::Go::ChangeScene(c.scene.map(i32::from));
                if !Self::ported(go) {
                    if self.refused != Some(go) {
                        tracing::warn!("{go:?}: not a Root Town the port has");
                        self.refused = Some(go);
                    }
                    return;
                }
                self.scene().replaced_by(go)
            }
        };
        self.pending = Some(to);
        self.leaving = Some(0);
        self.events.push(Event::GameInterrupt { replaced });
        if replaced {
            self.events.push(Event::SoundFadeOut);
        }
    }

    /// What The World's modes ask of the session: a change of scene, the
    /// mode a menu asks for; the rest goes on.
    pub(super) fn world_events(&mut self, events: Vec<Event>) -> Option<i32> {
        let mut change = None;
        for e in events {
            if matches!(e, Event::GameStart) {
                self.load_started = true;
            }
            match e {
                Event::ChangeScene(to) => self.change_request(to),
                // The scripts' `scene` asks ChangeRequest(6, 7) as well: the
                // area's ChangeScene above.
                Event::ChangeMode { num: 6, .. } => {}
                // Log Out (4) and OPTION's Title Screen (1).
                Event::ChangeMode { num, .. } => change = Some(num),
                e => self.events.push(e),
            }
        }
        change
    }

    /// Whether the port goes from the stage to mode `num`.
    pub(super) fn goes_to(&self, num: i32) -> bool {
        use request::*;
        match (num, &self.stage) {
            (RESET | TITLE, _) => true,
            (DESKTOP, Stage::Title(_) | Stage::Desktop(_) | Stage::TopPage(_) | Stage::Area(_)) => true,
            (TOPPAGE, Stage::Desktop(_) | Stage::Area(_)) => true,
            (NEW_GAME | GAME_CTRL, Stage::TopPage(_)) => true,
            // The scripts' `scene` from the desktop.
            (NEW_GAME | GAME_CTRL, Stage::Desktop(d)) => d.scene_change().is_some(),
            _ => false,
        }
    }

    /// Mode `num` set up, as `ChangeRequest(num)` asked: the stage left
    /// ([`Stage::leave`]), the next one entered on what it handed
    /// on.
    pub(super) fn change_mode(&mut self, num: i32) -> Result<(), String> {
        use request::*;
        if !self.goes_to(num) {
            tracing::warn!("mode {num} is not ported");
            return Ok(());
        }
        // `ccSystem`'s frame rate, which the next setup starts with.
        let rate = Mode::frame_rate(self);
        // The mode's own set-up loads its lists: none of The World's stays.
        self.carry.resident.files.clear();
        let stage = std::mem::replace(&mut self.stage, Stage::Gone);
        let from_title = matches!(stage, Stage::Title(_));
        let left = stage.leave(|a| self.leave_for_mode(a, num));
        self.stage = match (num, left) {
            (RESET | TITLE, held) => {
                // ccGame::Init (main 0x00167180) clears pauseFlag.
                self.pause_flag = false;
                // The soft reset is the mother task's (no new boot): the
                // C library's rand() runs on, and what else memory holds.
                self.carry.soft_reset();
                let mut stage = self.boot_title(held.as_ref().map(|h| &h.state))?;
                self.title_sound();
                if let Stage::Title(t) = &mut stage {
                    if let Some(h) = &held {
                        t.state.carry_memory(&h.state);
                    }
                    self.events.push(crate::mode::display_offset(&t.state.save));
                }
                stage
            }
            (_, None) => return Err(format!("mode {num} from no stage")),
            // Log Out: The World's ChangeRequest(4, 7), back to its top
            // page; the field or dungeon is left behind.
            (TOPPAGE, Some(Left { state, vm, .. })) => Stage::TopPage(Box::new(self.env.top_page(state, vm)?)),
            (DESKTOP, Some(Left { state, vm, card_position: Some(position), .. })) => {
                let mut d = self.env.desktop(state, vm)?;
                self.card_position = position;
                d.set_card_position(position);
                self.desktop_run = true;
                Stage::Desktop(Box::new(d))
            }
            // From the board; the event scripts' `mode 3` from The World
            // (event 4 +0x02a2, from the dungeon) and from the desktop's
            // own setup (+0x02d8, which sets the desktop up again on the
            // same event task).
            (DESKTOP, Some(Left { state, vm, .. })) => self.enter_desktop(state, vm, rate)?,
            // The scripts' `scene` from the desktop (event 314's field 126
            // after its `mode 5`): ccSetupGameCtrl for that scene, on the
            // WORLD_MAN and party the last area left.
            (NEW_GAME | GAME_CTRL, Some(Left { mut state, vm, scene: Some(c), .. })) => {
                self.story_scene(&c, &mut state);
                self.area = Some((self.carry.scene.area, self.carry.scene.town));
                self.world_stage(state, vm, false)?
            }
            // Log in: `ccSetupNewGame` (GCMN.PRG), then `ccSetupGameCtrl`
            // in the area `ChangeArea` left (area 0, a Root Town).
            (NEW_GAME | GAME_CTRL, Some(Left { state, vm, .. })) => {
                self.carry.state = state;
                log_in(&self.env.iso, &mut self.carry, self.sys_frames);
                let state = self.carry.lend_state();
                match self.enter_world(state.clone(), vm, false) {
                    Ok(stage) => stage,
                    Err(e) => {
                        tracing::warn!("{e} (area {:?}); back to the desktop", self.area);
                        let d = self.env.desktop(state, None)?;
                        Stage::Desktop(Box::new(d))
                    }
                }
            }
            (_, Some(_)) => return Err(format!("mode {num} is not ported")),
        };
        // Not the game's: the rules hear of the desktop set up.
        if let (DESKTOP, Stage::Desktop(d)) = (num, &mut self.stage) {
            let areas = d.save().map_or(0, |s| s.area_count().into());
            let ended = d.save().is_some_and(|s| i32::from(s.clear_flag()) >= self.env.volume.number());
            let entered = piney_rules::hook::DesktopEntered { first: from_title, areas, ended };
            d.tell_rules(self.env.volume, &piney_rules::Hook::DesktopEntered(entered));
        }
        Ok(())
    }
}
