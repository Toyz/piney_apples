//! The riding Grunty on the battle's tasks, in a field and (from Mutation
//! on) in a town's Flag Race: `ccPucciguso` ([`piney_battle::party::ride`]) and the
//! state around it the battle's tasks read ([`Riding`]). `ccThPucciguso`
//! (gcmn 0x00510880, priority 49, started after `ccThPlayer`) runs after
//! `kite::main` while the riders' tasks sleep; its world is
//! the frame's [`Stage`] ([`RideStage`]), with the ride's two clumps as its
//! animation players. Sounds and dust go out as [`Show::Ride`]; `pgRideFlag`
//! ([`Riding::flag`]) turns the enemies home and the party's AI off. The
//! sequence around it is piney-game's (docs/engine/grunty-ride.md).

use glam::Mat4;
use piney_battle::chara::spc_flag;
use piney_battle::enemy::entry::{self, EntryCtrl, Obj};
use piney_battle::party::ai::Crew;
use piney_battle::party::kite::{KiteWorld, Pad};
use piney_battle::party::ride::{
    self, Globals, Input, Out, RaceRide, Ride, RideAnm, RideTables, RideWorld, SeekEntry, SeekList, Sought,
};
use piney_battle::rand::Rand;
use piney_battle::scene::Scene;
use piney_battle::world::{CharHit, Note, World};
use piney_data::cc::FadeBox;
use piney_desktop::draw::layers::Layers;

use super::KiteBody;
use super::spc;
use super::stage::{Show, Stage};
use crate::chara::char::{Char, SHADED};
use crate::chara::party::SpcChars;
use crate::ee::{F, ONE, V4};
use crate::town::TownLights;

/// `ccThPucciguso`'s first loop (MUT gcmn 0x0052d5c0): 30 `Main`s, then
/// one more, before the end is first looked for.
const FIRST_MAINS: u32 = 31;

/// The ride's body's key in the collision's list (`ccCharHit` +0x170 of
/// the object; no scene character has it).
pub const BODY_WHO: usize = 0xefff;

/// `pgRideFlag`, `pgR`, `pgDIN`, the party's sleep and the object.
#[derive(Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct Riding {
    /// `pgRideFlag` (0x00378cdc): from `ccPuccigusoStart` to the end of
    /// `ccPuccigusoExit`.
    pub flag: bool,
    /// `pgR`, `pgDIN`.
    pub g: Globals,
    /// `ccSpcSleep` to `ccSpcWakeup`: Kite's and the members' tasks asleep.
    pub asleep: bool,
    /// `ccThPucciguso` calls `Main` this frame (its first 30 frames and on,
    /// and through `ccPuccigusoExit`'s fade out).
    pub main_on: bool,
    /// `pcgs` (0x00378c24).
    pub obj: Option<Box<RideObj>>,
    /// The task started and not yet run: the object is made on its first
    /// frame.
    pub pending: Option<Pending>,
    /// A town's (from Mutation on): the Flag Race's handling and whether
    /// the race is over (0x005ff760), as the race's task last left them.
    pub race: Option<(RaceRide, bool)>,
    /// The `Main`s the task has run.
    pub mains: u32,
}

/// `ccThPucciguso`'s parameter (tcb +0x14, the kind) and what the object
/// is made of: the tables and the kind's body.
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct Pending {
    pub kind: i32,
    pub tables: piney_data::keyed::Keyed<RideTables>,
    pub body: piney_data::keyed::Shared<crate::chara::body::Body>,
}

/// The object and its two clumps.
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct RideObj {
    pub ride: Ride,
    pub tables: piney_data::keyed::Keyed<RideTables>,
    /// Kite's riding clump (+0xd0/+0xd4 over `ctu1body`) and the Grunty's
    /// (+0x1c4/+0x1c8 over the kind's file), with what this frame drew.
    pub kite: Char,
    pub pg: Char,
    /// The notes the Grunty's last step passed.
    pub notes: Vec<Note>,
    /// From Mutation on, on the command list (`ccEntryCmnd` in the
    /// constructor to `ccDeleteCmnd` at the dismount): a balloon over the
    /// ride shows while it is.
    pub listed: bool,
    /// Where the bone of Kite's head was as his clump was last drawn
    /// (`OBJ_t0 head`'s world matrix, a fresh clump's at the origin):
    /// Japan's Vol. 1 hangs the eye camera there.
    #[serde(default)]
    pub head: V4,
}

/// What the field search reads (from Mutation on, MUT gcmn 0x0052f790):
/// `g_entCtrl`'s gimmicks and magic circles in list order,
/// `WORLD_MAN.eventAreaNumber`, `dungeonPos[0]` and Kite's name.
#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct SeekView {
    pub gimmicks: Vec<SeekEntry>,
    pub circles: Vec<SeekEntry>,
    pub event_area: i32,
    pub dungeon: V4,
    pub kite_name: Vec<u8>,
}

impl SeekView {
    /// The lists as the entry control holds them: each entry's place, its
    /// base's type flags and name, `objFlag` and `destFlag`.
    pub fn of(ctrl: &EntryCtrl, scene: &Scene, event_area: i32, dungeon: V4, kite_name: Vec<u8>) -> SeekView {
        let list = |k: entry::Kind| {
            ctrl.list(k)
                .into_iter()
                .filter_map(|i| {
                    let c = scene.chars.get(i)?;
                    let o = match ctrl.objs.get(i)? {
                        Obj::Gimmick(e) => &**e,
                        Obj::Circle(m) => &m.obj,
                        _ => return None,
                    };
                    let b = c.base();
                    Some(SeekEntry { pos: c.pos, ty: b.ty, name: b.label, active: o.obj_flag, going: o.dest_flag })
                })
                .collect()
        };
        SeekView {
            gimmicks: list(entry::Kind::Gimmick),
            circles: list(entry::Kind::Circle),
            event_area,
            dungeon,
            kite_name,
        }
    }
}

impl RideObj {
    /// `ccPucciguso::ccPucciguso(kind)` at `plw`'s place and heading: Kite's
    /// clump over `own` (his own file, his clut swaps) and the Grunty's
    /// over the pending task's body, both on act 2.
    pub fn new(
        p: Pending,
        [plw_pos, plw_rot]: [V4; 2],
        own: KiteBody,
        stage: &mut Stage,
        rand: &mut Rand,
    ) -> Option<RideObj> {
        let Pending { kind, tables, body: pg_body } = p;
        let KiteBody { body: kite_body, swaps } = own;
        let mut kite = Char::new(kite_body, tables.anim(ride::act::IDLE), plw_pos, plw_rot, ride::SIZE, ride::SIZE)?;
        kite.clut_swaps = swaps;
        let mut pg =
            Char::new(pg_body, &tables.anim_pg(ride::act::IDLE, kind), plw_pos, plw_rot, ride::SIZE, ride::SIZE)?;
        let mut notes = Vec::new();
        let (r, listed) = {
            let seek = SeekView::default();
            let mut w = RideStage {
                stage,
                kite: &mut kite,
                pg: &mut pg,
                notes: &mut notes,
                player: None,
                seek: &seek,
                listed: false,
                head: ORIGIN,
            };
            let r = Ride::new(kind, plw_pos, plw_rot, &tables, &mut w, rand);
            (r, w.listed)
        };
        Some(RideObj { ride: r, tables, kite, pg, notes, listed, head: ORIGIN })
    }
}

impl Riding {
    /// Not the game's: whether a search goes on or could start, so that the
    /// frame reads the field for it.
    pub fn looking(&self, search: Option<Sought>) -> bool {
        let going = |o: &RideObj| o.tables.volume.after_inf() || o.ride.flags & ride::flag::SEEK != 0;
        self.main_on && (search.is_some() || self.obj.as_deref().is_none_or(going))
    }

    /// The two clumps as this frame's `Main` left them: Kite's riding clump
    /// (`ccChar::Draw`) and the Grunty (`DrawPG`), each with its shadow.
    pub fn draw(&self, layers: &mut Layers, to_screen: Mat4, lights: &TownLights) {
        if let Some(o) = &self.obj {
            o.kite.draw(layers, to_screen, lights);
            o.pg.draw(layers, to_screen, lights);
        }
    }
}

/// A new `ccCoord`'s place.
const ORIGIN: V4 = [0, 0, 0, ONE];

/// Where the bone `name` of `ch` is as it stands posed.
fn bone(ch: &Char, name: &str) -> V4 {
    ch.body.node(name).and_then(|n| ch.body.under(&ch.play, ch.root()).place(n)).unwrap_or(ORIGIN)
}

/// The frame's world as the ride sees it.
pub struct RideStage<'s, 'a, 'b> {
    pub stage: &'s mut Stage<'a>,
    pub kite: &'b mut Char,
    pub pg: &'b mut Char,
    pub notes: &'b mut Vec<Note>,
    /// `plw`'s place, heading and pause as `Main` wrote them.
    pub player: Option<(V4, V4, bool)>,
    /// What the search reads, and whether the ride went on the command
    /// list (`ccEntryCmnd`).
    pub seek: &'b SeekView,
    pub listed: bool,
    /// [`RideObj::head`].
    pub head: V4,
}

impl RideStage<'_, '_, '_> {
    fn ch(&mut self, a: RideAnm) -> &mut Char {
        match a {
            RideAnm::Kite => self.kite,
            RideAnm::Pg => self.pg,
        }
    }
}

impl RideWorld for RideStage<'_, '_, '_> {
    fn land(&mut self, pos: V4, mask: u32) -> F {
        World::land(self.stage, pos, mask)
    }
    fn hit_attribute(&mut self) -> u32 {
        World::hit_attribute(self.stage)
    }
    fn hit_result(&mut self) -> Option<u32> {
        KiteWorld::hit_result(self.stage)
    }
    fn line(&mut self, from: V4, to: V4, mask: u32) -> F {
        World::line(self.stage, from, to, mask, 1)
    }
    fn collide(&mut self, hit: &mut CharHit) -> i32 {
        let mut b = spc::to_body(BODY_WHO, None, hit);
        let r = self.stage.hits.collision_detection(&mut b);
        hit.offset = b.offset;
        hit.attribute = b.attribute;
        r
    }
    fn hit_switch(&mut self, hit: &mut CharHit, on: bool) {
        let mut b = spc::to_body(BODY_WHO, None, hit);
        self.stage.hits.set_hit_sw(&mut b, on);
        hit.sw = b.sw;
    }
    fn camera_type(&mut self) -> i32 {
        KiteWorld::camera_type(self.stage)
    }
    fn camera_id(&mut self) -> crate::camera::CamId {
        KiteWorld::camera_id(self.stage)
    }
    fn camera_rot(&mut self) -> V4 {
        KiteWorld::camera_rot(self.stage)
    }
    fn camera_reset(&mut self) -> Option<F> {
        KiteWorld::camera_reset(self.stage)
    }
    fn clear_camera_reset(&mut self) {
        KiteWorld::clear_camera_reset(self.stage)
    }
    fn camera_set_eye_level(&mut self, pos_eye: V4, angle: &mut V4) {
        KiteWorld::camera_set_eye_level(self.stage, pos_eye, angle)
    }
    fn camera_set_manual(&mut self, pos_view: V4) {
        let wiped = self.stage.annihilated;
        KiteWorld::camera_set_manual(self.stage, pos_view, wiped)
    }
    fn camera_set(&mut self, pos: V4) {
        KiteWorld::camera_set(self.stage, pos)
    }
    fn camera_transparency(&mut self, pos: V4, width: F, height: F, far: F, len: F) -> (F, bool) {
        let mut hide = false;
        let f = self.stage.transparency(pos, FadeBox { width, height, far, fade: len }, &mut hide);
        (f, hide)
    }
    fn anim_set(&mut self, a: RideAnm, name: &str) {
        self.ch(a).set_anim(name);
    }
    fn anim_forward(&mut self, a: RideAnm, step: u16) -> i16 {
        let ch = self.ch(a);
        ch.play.frame_spd = u32::from(step);
        let file = ch.body.file.clone();
        let (ended, notes) = ch.play.forward_notes(&file);
        if a == RideAnm::Pg {
            *self.notes = notes.into_iter().map(|(event, param)| Note { event, param }).collect();
        }
        i16::from(ended)
    }
    fn anim_notes(&mut self, _a: RideAnm) -> Vec<Note> {
        self.notes.clone()
    }
    fn leg(&mut self, name: &str) -> V4 {
        bone(self.pg, name)
    }
    fn head(&mut self) -> V4 {
        self.head
    }
    fn draw(&mut self, pos: V4, set_transparency: F) -> F {
        let f = self.stage.char_draw(pos, ride::SIZE, ride::SIZE, set_transparency, true);
        let k = &mut *self.kite;
        k.pos = pos;
        k.transparency = f.game.transparency;
        k.set_seen(f.seen);
        f.game.transparency
    }
    fn seek_list(&mut self, list: SeekList) -> Vec<SeekEntry> {
        match list {
            SeekList::Gimmicks => self.seek.gimmicks.clone(),
            SeekList::Circles => self.seek.circles.clone(),
        }
    }
    fn dungeon(&mut self) -> (i32, V4) {
        (self.seek.event_area, self.seek.dungeon)
    }
    fn w2p(&mut self, pos: V4) -> V4 {
        World::w2p(self.stage, pos)
    }
    fn kite_name(&mut self) -> Vec<u8> {
        self.seek.kite_name.clone()
    }
    fn out(&mut self, o: Out) {
        match o {
            Out::EntryCmnd => self.listed = true,
            Out::AddCenter { x, y } => self.stage.hits.add_center(x, y),
            Out::Enter { .. } => self.stage.enter = true,
            Out::Matrix { anm, pos, rot } => {
                let ch = self.ch(anm);
                ch.pos = pos;
                ch.dirc = rot;
            }
            // plw written: the fades after it in this Main see him there
            // (ccTransPosW2P through ccPlayer::W2PPos).
            Out::Player { pos, rot, pause } => {
                self.stage.player = pos;
                self.player = Some((pos, rot, pause));
            }
            Out::DrawPg { transparency, shadow, shaded, .. } => {
                let pg = &mut *self.pg;
                (pg.transparency, pg.alpha) = (transparency, transparency);
                pg.shadow_t = shadow;
                pg.hit_attribute = if shaded { SHADED } else { 0 };
                pg.drawn = true;
            }
            o => self.stage.shows.push(Show::Ride(o)),
        }
    }
}

/// The pad as the ride reads it: the left stick, and the push bits and
/// right stick the search reads.
#[derive(Clone, Copy, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct RidePad {
    pub pad: Pad,
    pub push: u32,
    pub pow_r: u8,
}

/// What the ride's frame reads: the pad, what a rule has it look for as
/// Triangle is pushed, and what its search sees.
#[derive(Clone, Copy)]
pub struct RideReads<'a> {
    pub pad: RidePad,
    pub search: Option<Sought>,
    pub seek: &'a SeekView,
}

/// `ccThPucciguso`'s slot (after `ccThPlayer`; MUT gcmn 0x0052d540):
/// `ccPucciguso::Main` while [`Riding::main_on`], with Kite's pause in and
/// his place, heading and pause out (`plw`). In a town (tcb +0x18) the
/// object starts paused, and from the 32nd frame on the race's end ends
/// the ride before `Main`: true, `ccPuccigusoExit` is the caller's
/// ([`exit_town`]). Nothing is drawn of the ride on a frame it does not run.
pub fn frame(
    r: &mut Riding,
    stage: &mut Stage,
    scene: &mut Scene,
    crew: &mut Crew,
    kite: usize,
    rand: &mut Rand,
    reads: RideReads,
) -> bool {
    let RideReads { pad, search, seek } = reads;
    let area = stage.area;
    let Riding { obj, g, main_on, pending, flag, race, mains, .. } = r;
    let town = area == 0;
    if town && *mains >= FIRST_MAINS && *flag && race.is_some_and(|(_, end)| end) {
        return true;
    }
    // ccThPucciguso's first frame: new ccPucciguso(kind) where plw stands,
    // Kite's riding clump over his own file.
    if let Some(p) = pending.take() {
        let pos = scene.chars[kite].pos;
        let rot = crew.spc.get(&kite).map_or([0; 4], |s| s.dirc);
        let own = stage.cast.get(kite).map(|a| KiteBody { body: a.ch.body.clone(), swaps: a.swaps.clone() });
        if let Some(own) = own {
            *obj = RideObj::new(p, [pos, rot], own, stage, rand).map(Box::new);
            if let Some(o) = obj.as_deref_mut().filter(|_| town) {
                o.ride.flags |= ride::flag::PAUSE;
            }
        }
    }
    let Some(o) = obj.as_deref_mut() else { return false };
    o.kite.drawn = false;
    o.pg.drawn = false;
    if !*main_on {
        return false;
    }
    let input = Input {
        pad: pad.pad,
        pause: scene.chars[kite].spc_char.flags & spc_flag::PAUSE != 0,
        dne: false,
        bounds: stage.bounds,
        area,
        race: race.map(|(r, _)| r),
        push: pad.push,
        pow_r: pad.pow_r,
        search,
    };
    let RideObj { ride: rd, tables, kite: kc, pg, notes, listed, head } = o;
    let mut w = RideStage { stage, kite: kc, pg, notes, player: None, seek, listed: *listed, head: *head };
    ride::main(rd, &mut w, &input, g, tables, rand);
    *mains += 1;
    *listed = w.listed;
    let player = w.player;
    if kc.drawn {
        *head = bone(kc, piney_data::names::OBJ_T0_HEAD);
    }
    if let Some((pos, rot, pause)) = player {
        let ch = &mut scene.chars[kite];
        ch.pos = pos;
        if pause {
            ch.spc_char.flags |= spc_flag::PAUSE;
        } else {
            ch.spc_char.flags &= !spc_flag::PAUSE;
        }
        crew.spc.entry(kite).or_default().dirc = rot;
    }
    false
}

/// `ccPuccigusoExit` in a town (MUT gcmn 0x0052d960), from the ride's slot:
/// the ride's body out of the collision, Kite's back in unless he is down,
/// `ccSPC::Wakeup(1)` on him alone (act 2, standing, free, on the lists, his
/// pause off), the object gone and `pgRideFlag`, `pgR` 0; the camera's type
/// locked through it. Waking his task is the caller's.
pub fn exit_town(
    r: &mut Riding,
    stage: &mut Stage,
    scene: &mut Scene,
    crew: &mut Crew,
    members: &[(i32, usize)],
    kite: usize,
) {
    stage.camera.type_lock = true;
    if let Some(o) = r.obj.take() {
        let mut b = spc::to_body(BODY_WHO, None, &o.ride.hit);
        stage.hits.hit_disable(&mut b);
    }
    let mut chars = {
        let cast = &*stage.cast;
        spc::BattleChars::read(scene, crew, members, Some(kite), &|w| cast.get(w).is_none_or(|a| a.trans_dist))
    };
    if let Some(c) = chars.spc(0) {
        if *c.dead == 0 {
            stage.hits.hit_enable(c.hit);
        }
        *c.skill_status = 0;
        *c.act = crate::chara::motion::act::IDLE;
        *c.act_old = -1;
        *c.restraint = false;
        *c.stop_flag = true;
        *c.listed = true;
    }
    let cast = &mut *stage.cast;
    chars.finish(scene, crew, &mut |w, t| {
        if let Some(a) = cast.get_mut(w) {
            a.trans_dist = t;
        }
    });
    for &(_, w) in members {
        piney_battle::party::fellow::sync_in(scene, crew, w);
    }
    scene.chars[kite].spc_char.flags &= !spc_flag::PAUSE;
    if let Some(arms) = stage.cast.get_mut(kite).and_then(|a| a.weapon.as_deref_mut()) {
        arms.restart();
    }
    *r = Riding::default();
    stage.camera.type_lock = false;
}
