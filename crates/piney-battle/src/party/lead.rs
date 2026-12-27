//! Not the game's: another member of the party under the pad
//! ([`Party::lead`], plans/party-control.md). The game drives Kite with the
//! stick and everyone else with `ccAI`; both ways are here already, and this
//! only says who gets which. Kite, not leading, runs `Brains` as he does
//! when charmed; a member who leads keeps his own frame, and the stick
//! leaves the orders ([`Stick`]) his `Brains` would have.

use crate::camera::CamId;
use crate::chara::spc_flag;
use crate::geom::{self, F, ONE, add, div, eq, le};
use crate::param::cond;
use crate::party::ai::{Crew, Spc};
use crate::party::fellow::{self, act, flag};
use crate::party::kite::{self, KiteWorld, MapBounds, Out, Pad, Player};
use crate::rules::exp::Party;
use crate::scene::Scene;

/// Where the left stick sends whoever it drives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stick {
    /// The heading in the world, radians.
    pub heading: F,
    /// Of the running or the walking speed.
    pub rate: F,
    pub run: bool,
}

impl Stick {
    /// The lean of this frame as `ccPlayer::ControlMove` reads it (its
    /// `ctrlType` 0): the same dead zone, the same line between a walk and
    /// a run, the same turn against the camera. None while it stands.
    pub fn read(w: &mut dyn KiteWorld, p: &mut Player, pad: &Pad, cmnd_target: bool) -> Option<Stick> {
        let power = geom::from_int(i32::from(pad.pow_l));
        let power = kite::pad_lever_power(p, power, cmnd_target);
        if eq(power, 0) {
            return None;
        }
        let run = !le(power, kite::RUN_POWER);
        let rate = if run { div(power, kite::K255) } else { kite::walk_rate(power) };
        Some(Stick { heading: geom::deg2rad(kite::stick_heading(w, pad.dirc_l)), rate, run })
    }
}

/// Whether the pad drives `who`, a member other than Kite: he leads, and
/// nothing else has a hold of him (an event's remote control, a charm, a
/// confusion: then his `Brains` act as they always do).
pub fn by_pad(party: &Party, scene: &Scene, crew: &Crew, who: usize) -> bool {
    let c = &scene.chars[who].cond;
    party.led(who)
        && c[cond::DEAD] == 0
        && c[cond::CHARM] == 0
        && c[cond::CONFUSION] == 0
        && !kite::check_control_mode(crew, who)
}

/// The stick's orders on `who`: the heading, the walk or the run and its
/// rate, which `ccFellow::Move` makes a step of. In the middle of a skill,
/// of a swing or of standing up he does not move, as Kite does not.
pub fn steer(stick: Option<Stick>, scene: &Scene, crew: &mut Crew, who: usize) {
    let c = &scene.chars[who];
    let busy = match c.skill_id {
        0 => c.spc_char.flags & (spc_flag::PAUSE | spc_flag::RESTRAINT) != 0,
        1 => c.spc_char.attack == 1,
        _ => true,
    };
    let s: &mut Spc = crew.spc.entry(who).or_default();
    match stick.filter(|_| !busy) {
        Some(stick) => {
            s.dirc[2] = stick.heading;
            (s.move_flag, s.run_flag, s.speed_rate) = (true, stick.run, stick.rate);
        }
        None => (s.move_flag, s.run_flag) = (false, false),
    }
}

/// `ccPlayer::BreakSomething` for the member who leads, when he opens a box
/// or a trap: his first swing at nobody, held, as he has no clip of Kite's.
pub fn break_something(scene: &mut Scene, crew: &mut Crew, who: usize) {
    let c = &mut scene.chars[who];
    c.anm_flag = 0;
    c.target_char = None;
    let c = &mut c.spc_char;
    (c.act_num, c.act_num_old) = (act::ATTACK, -1);
    c.arms_effect_sw = 0;
    c.flags = c.flags & !(spc_flag::MOVE | flag::RUN) | spc_flag::RESTRAINT | spc_flag::TRAJECTORY;
    fellow::sync_in(scene, crew, who);
}

/// `ccPlayer::AttackCancel` for him: the swing stops and he stands, free.
pub fn attack_cancel(scene: &mut Scene, crew: &mut Crew, who: usize) {
    let c = &mut scene.chars[who].spc_char;
    if !matches!(c.act_num, act::ATTACK | act::ATTACK2) {
        return;
    }
    (c.act_num, c.act_num_old) = (act::STAND, -1);
    c.arms_effect_sw = 0;
    c.flags &= !(spc_flag::RESTRAINT | spc_flag::TRAJECTORY | spc_flag::MOVE | flag::RUN);
    fellow::sync_in(scene, crew, who);
}

/// What the ground does for the one under the pad, after the frame of the
/// member who leads: the field's streaming goes with him
/// (`WORLD_MAN::AddCenter`), past the map's edge he comes in at the other,
/// and ground with the attribute bit 0x80000 is a way on, as
/// `ccPlayer::MapLoopAdjustPos` and `CollisionTest` have it.
pub fn moved(w: &mut dyn KiteWorld, bounds: &MapBounds, scene: &mut Scene, crew: &Crew, who: usize) {
    let Some(s) = crew.spc.get(&who) else { return };
    w.out(Out::AddCenter { x: s.move_pos[0], y: s.move_pos[1] });
    let c = &mut scene.chars[who];
    (c.pos, _) = kite::w2m_pos(bounds, c.pos);
    if s.hit_attribute & 0x80000 != 0 {
        w.out(Out::Enter { pos: c.pos });
    }
}

/// The camera on the member who leads, after his frame, as
/// `ccPlayer::CameraPosCalc` and `CameraPosSet` put it on Kite: the target
/// and the eyes 140 above his feet, on Japan's first two (`early`) the eyes
/// 5 above the bone of his head. In the eye view his heading follows its
/// turn, not on those two, and he is not drawn.
pub fn camera(
    w: &mut dyn KiteWorld,
    p: &mut Player,
    party: &Party,
    scene: &Scene,
    crew: &mut Crew,
    who: usize,
    early: bool,
) {
    let pos = scene.chars[who].pos;
    if !p.camera_flag {
        let head = [pos[0], pos[1], add(pos[2], kite::K140), ONE];
        let bone = if early { w.head(who) } else { None };
        (p.pos_view, p.pos_eye) = (head, bone.map_or(head, |b| [b[0], b[1], add(b[2], kite::K5), ONE]));
        let s = crew.spc.entry(who).or_default();
        p.angle[2] = s.dirc[2];
        if w.camera_type() == 1 {
            w.camera_set_eye_level(p.pos_eye, &mut p.angle);
            if early {
                s.set_transparency = 0;
            } else if w.camera_id() == CamId::Field {
                s.set_transparency = 0;
                s.dirc[2] = p.angle[2];
            }
        } else {
            w.camera_set_manual(head, party.annihilated(scene));
        }
    }
    w.camera_set(pos);
}
