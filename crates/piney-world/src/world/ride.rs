//! The riding Grunty's calls on the field (`pgrider.cpp`), for the sequence
//! piney-game runs (`ccPuccigusoStart`, `ccThPucciguso`, `ccPuccigusoExit`
//! with their fades, the menu and the music): the flags (`pgRideFlag`, `pgR`,
//! `camTypeLock`), the party put to sleep and woken, the object made and
//! deleted, one call per step (`ride_start` .. `ride_end`). The ride's frame
//! itself is the battle's ([`crate::combat::ride`]; docs/engine/grunty-ride.md).

use piney_battle::chara::spc_flag;
use piney_battle::event::{Event, Who};
use piney_battle::party::ai::SysMsg;
use piney_battle::party::ride::{self, RideTables};

use super::{World, tasks};
use crate::camera::CamPad;
use crate::chara::body::{Body, TRALL};
use crate::combat::Show;
use crate::combat::ride::{BODY_WHO, Pending};
use crate::combat::spc;

impl World {
    /// `pgRideFlag`: riding (from the flute's call to the end of the
    /// dismount).
    pub fn pg_ride(&self) -> bool {
        self.combat.ride.flag
    }

    /// From Mutation on, `ccSnd` +0x139: `ccWordsPlay` stays silent.
    pub fn voices_off(&self) -> bool {
        self.voices_off
    }

    /// `pgR`, `pgDIN`.
    pub fn pg_globals(&self) -> ride::Globals {
        self.combat.ride.g
    }

    /// `ccPgAdultCheck(game.server, k)` for the three pens: the kind of the
    /// grown Grunty the flute can call from each, None for none; and where a
    /// pen is empty one from a rule's ranch, which is not the game's.
    pub fn pg_adult(&self) -> [Option<i32>; 3] {
        let (server, state) = (self.carry.scene.server, &self.carry.state);
        let mut pens =
            std::array::from_fn(|k| Some(ride::adult_check(&state.save, server, k as i32)).filter(|&n| n >= 0));
        for kind in state.rules.grown_on(server) {
            if !pens.contains(&Some(kind))
                && let Some(pen) = pens.iter_mut().find(|pen| pen.is_none())
            {
                *pen = Some(kind);
            }
        }
        pens
    }

    /// `ccPuccigusoStart(kind)`'s first slice (gcmn 0x005109c0): nothing
    /// outside a field (`game.area` 1; from Mutation on a town too, MUT gcmn
    /// 0x0052d718) or while riding (`pgR`); else `pgRideFlag` 1, `pgR` 1,
    /// `pgDIN` 0 and the camera's type locked. The menu's ban and panels,
    /// `ccPgBgmInit` and the fade (a field's) are the caller's.
    pub fn ride_start(&mut self) -> bool {
        let town = self.carry.scene.area == 0 && self.volume.after_inf();
        let r = &mut self.combat.ride;
        if (self.carry.scene.area != 1 && !town) || r.g.pg_r != 0 {
            return false;
        }
        r.flag = true;
        r.g.pg_r = 1;
        r.g.pg_din = 0;
        self.camera.type_lock = true;
        true
    }

    /// `ccSpcSleep()` (gcmn 0x005a0760), then `ccPuccigusoStart`'s loop
    /// over the registry's first five: each registered character standing
    /// (`moveFlag` and `runFlag` 0, `stopFlag` 1), off its command list and
    /// asleep; each in the party (`partyFlag` 1) with its body out of the
    /// collision (`HitDisable`) and its condition effect cleared
    /// (`ClearConditionEffect`). Japan's Vol. 1 sleeps them as they are.
    pub fn ride_sleep_party(&mut self) {
        let first = self.volume.first();
        let party: Vec<i32> = self.with_party(|spcs, chars, hits| {
            let mut party = Vec::new();
            for r in spcs.registry.iter().take(ride::SLOTS) {
                if r.id == -1 {
                    continue;
                }
                let Some(c) = chars.spc(r.id) else { continue };
                if !first {
                    *c.move_flag = false;
                    *c.stop_flag = true;
                    *c.run_flag = false;
                }
                *c.listed = false;
            }
            for r in spcs.registry.iter().take(ride::SLOTS) {
                if r.id == -1 {
                    continue;
                }
                let Some(c) = chars.spc(r.id) else { continue };
                if *c.party_flag == 1 {
                    hits.hit_disable(c.hit);
                    party.push(r.id);
                }
            }
            party
        });
        for id in party {
            if let Some(w) = self.combat.who(id) {
                self.combat.shows.push(Show::Rule(Event::ClearConditionEffect(Who::Char(w))));
            }
        }
        self.combat.ride.asleep = true;
    }

    /// `ccLoadFLAddOne({11, puccigusoCharTbl[kind]})` and
    /// `ccStartThread(ccThPucciguso, 49, 0x800)`: the kind's file read, the
    /// object made on the task's first frame (over Kite's own `ctu1body`),
    /// `Main` each frame from then on.
    pub fn ride_create(&mut self, kind: i32) -> piney_data::Result<()> {
        let volume = self.combat.data.volume;
        let tables = piney_data::keyed::Keyed::with(volume, RideTables::of(volume));
        let file = tables.file(kind).to_string();
        let body =
            Body::read(&self.archive, &file, TRALL).map_err(|e| piney_data::Error::Format(format!("{file}: {e}")))?;
        self.combat.ride.pending = Some(Pending { kind, tables, body: piney_data::keyed::Shared::new(body) });
        self.combat.ride.main_on = true;
        self.combat.ride.mains = 0;
        Ok(())
    }

    /// `ccPuccigusoStart(kind)` in a town (MUT gcmn 0x0052d6f0): no music
    /// and no fade; `ccSpcSleep(1)` (0x005cbb40), Kite alone standing, off
    /// the lists and asleep, his body out of the collision and his
    /// condition effect cleared (the loop over the registry's first one);
    /// the kind's file read and the task started; the camera's type free.
    /// False when refused (riding, Infection) or the file is missing.
    pub(crate) fn ride_start_town(&mut self, kind: i32) -> bool {
        if self.combat.ride.g.pg_r != 0 {
            return false;
        }
        if let Err(e) = self.ride_create(kind) {
            tracing::warn!("the Grunty {e}");
            return false;
        }
        if !self.ride_start() {
            self.combat.ride = Default::default();
            return false;
        }
        let kite = self.with_party(|_, chars, hits| {
            let c = chars.spc(0)?;
            *c.stop_flag = true;
            *c.listed = false;
            (*c.party_flag == 1).then(|| hits.hit_disable(c.hit))
        });
        self.combat.kite_asleep = true;
        if let (Some(()), Some(w)) = (kite, self.combat.who(0)) {
            self.combat.shows.push(Show::Rule(Event::ClearConditionEffect(Who::Char(w))));
        }
        self.ride_start_done();
        true
    }

    /// 0x005310b0(pos, rot): the ride set down there, when there is one.
    pub(crate) fn ride_place(&mut self, pos: crate::ee::V4, rot: crate::ee::V4) {
        if let Some(o) = self.combat.ride.obj.as_deref_mut() {
            o.ride.pos = pos;
            o.ride.rot = rot;
        }
    }

    /// `ccPuccigusoStart`'s end: the camera's type free again.
    pub fn ride_start_done(&mut self) {
        self.camera.type_lock = false;
    }

    /// `ccPuccigusoExit`'s first slice in a field (gcmn 0x00510c18): the
    /// camera's type locked, `ccDeleteCmnd(pcgs)` (on Infection on no list;
    /// from Mutation on its constructor's `ccEntryCmnd`) and the ride's body
    /// out of the collision (on Japan's first two not before it is deleted).
    /// `Main` goes on through the fade.
    pub fn ride_exit_begin(&mut self) {
        // From Mutation on ccThPucciguso lets the words be heard again.
        self.voices_off = false;
        self.camera.type_lock = true;
        if self.volume.early() {
            return;
        }
        let hits = &mut self.area.core_mut().hits;
        if let Some(o) = self.combat.ride.obj.as_deref_mut() {
            o.listed = false;
            let mut b = spc::to_body(BODY_WHO, None, &o.ride.hit);
            hits.hit_disable(&mut b);
            o.ride.hit.sw = b.sw;
        }
    }

    /// `ccPuccigusoExit` after its fade out (gcmn 0x00510ca8): each party member
    /// not down back in the collision, each but Kite put 150 out from him at
    /// `puccigusoAngleTbl`'s angle ([`ride::exit_place`]); then `ccSpcWakeup`
    /// (gcmn 0x005a02e0): each with no skill, act 0, standing and free, its
    /// condition adjusted, its weapon's trails begun again, on its command
    /// list and awake; and the party's AI told
    /// (`ChatMessageQuitPucciguso`). `Main` stops. Japan's Vol. 1 (gcmn
    /// 0x00543cb0) ends the skill and the trails alone, and tells no one;
    /// its Vol. 2 (0x00570c20) adjusts no condition.
    pub fn ride_exit_wake(&mut self) {
        let first = self.volume.first();
        let Some(k) = self.combat.kite else { return };
        let Some(tables) = self.combat.ride.obj.as_ref().map(|o| o.tables.clone()) else { return };
        let pos = self.combat.scene.chars[k].pos;
        let rot = self.combat.crew.spc.get(&k).map_or([0; 4], |s| s.dirc);
        let woken: Vec<i32> = self.with_party(|spcs, chars, hits| {
            for (i, r) in spcs.registry.iter().enumerate().take(ride::SLOTS) {
                if r.id == -1 {
                    continue;
                }
                let Some(c) = chars.spc(r.id) else { continue };
                if *c.party_flag != 1 {
                    continue;
                }
                if *c.dead == 0 {
                    hits.hit_enable(c.hit);
                }
                if r.id != 0 {
                    *c.dirc = rot;
                    *c.pos = ride::exit_place(&tables, pos, rot, i);
                }
            }
            let mut woken = Vec::new();
            for r in spcs.registry.iter().take(ride::SLOTS) {
                if r.id == -1 {
                    continue;
                }
                let Some(c) = chars.spc(r.id) else { continue };
                if *c.party_flag != 1 {
                    continue;
                }
                *c.skill_id = 0;
                *c.skill_status = 0;
                if !first {
                    *c.act = 0;
                    *c.act_old = -1;
                    *c.restraint = false;
                    *c.move_flag = false;
                    *c.stop_flag = true;
                    *c.run_flag = false;
                }
                *c.listed = true;
                woken.push(r.id);
            }
            woken
        });
        for id in woken {
            let Some(w) = self.combat.who(id) else { continue };
            if !first {
                let ch = &mut self.combat.scene.chars[w];
                ch.spc_char.arms_effect_sw = 0;
                ch.spc_char.flags &= !(spc_flag::TRAJECTORY | spc_flag::PAUSE);
            }
            if let Some(arms) = self.combat.cast.get_mut(w).and_then(|a| a.weapon.as_deref_mut()) {
                arms.restart();
            }
        }
        let r = &mut self.combat.ride;
        r.asleep = false;
        r.main_on = false;
        if first {
            return;
        }
        if !self.volume.early() {
            // ConditionAdjustment on each, its events carried out.
            let store = self.carry.gcmn.spcs.store;
            let info = self.task_info();
            let mut x = tasks(
                &mut *self.area,
                &mut self.camera,
                (&mut self.carry.state.save, &mut self.carry.state.main.gens),
                (&mut self.carry.blur, &mut self.carry.spc),
                CamPad::default(),
                &info,
            );
            self.combat.menu_clear_conditions(&mut x, false, &store);
        }
        let id = self.combat.crew.sys_msg_id(k);
        self.combat.crew.send(SysMsg::new(0x1000e, id as u16, 0xffff).carrying(-1, None), 15);
    }

    /// `ccPuccigusoExit`'s end: the object deleted (`~ccPucciguso`,
    /// `ccFileListDeleteOne`), `pgRideFlag` and `pgR` 0 and the camera's
    /// type free. Its body leaves the collision if it is still in it (a
    /// dungeon entered: the scene goes with it).
    pub fn ride_end(&mut self) {
        let hits = &mut self.area.core_mut().hits;
        let r = &mut self.combat.ride;
        if let Some(o) = r.obj.take() {
            let mut b = spc::to_body(BODY_WHO, None, &o.ride.hit);
            hits.hit_disable(&mut b);
        }
        r.pending = None;
        r.flag = false;
        r.g.pg_r = 0;
        r.main_on = false;
        self.camera.type_lock = false;
    }
}
