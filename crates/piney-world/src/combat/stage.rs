//! The field and the dungeon as the battle's code sees them: one [`Stage`]
//! borrowed for a frame's tasks implements piney-battle's world traits
//! ([`World`], [`NaviWorld`], [`FellowWorld`], [`MotionWorld`], [`KiteWorld`])
//! and the party AI's [`Runtime`] over the area's collision ([`Hits`]), the
//! camera ([`Camera`]), the actors' animation players ([`Cast`]) and the
//! running skills. Each method is the game function the trait names
//! (`ccTransPosW2P`, `ccLandHitCheck`, `_ccHitCheckLM`, `ccCheckCameraDeg`,
//! ...). What only shows or sounds goes into [`Show`]s, in order.

use std::cell::RefCell;

use piney_battle::enemy::entry;
use piney_battle::event::Event;
use piney_battle::geom::{self, F as BF, M4, MINUS_ONE};
use piney_battle::param::cond;
use piney_battle::party::collide::{self, Mover};
use piney_battle::party::fellow::{self, FellowWorld};
use piney_battle::party::kite::{self, KiteWorld, MapBounds};
use piney_battle::party::navi::{Navi, NaviWorld};
use piney_battle::party::{
    self,
    ai::{Call, Crew, Runtime},
};
use piney_battle::rand::Rng;
use piney_battle::rules::flow::Skills;
use piney_battle::rules::skill::SkillCall;
use piney_battle::scene::Scene;
use piney_battle::tables::Tables;
use piney_battle::world::{AnmSlot, CharHit, Note, World};
use piney_battle::{Char as BChar, enemy};
use piney_data::cc::FadeBox;
use piney_data::save::SaveData;
use piney_rules::hook::{Map, WallMet};
use piney_rules::{Action, Hook, HookKind};

use crate::camera::{CamPad, Camera};
use crate::chara::char::Faded;
use crate::combat::cast::Cast;
use crate::combat::spc::{self, SpcRec};
use crate::ee::{self, F, ONE, V4};
use crate::hit::{self, Hits};

/// Each show with the listener its 3D sound is panned by: the active
/// camera as the last [`Show::Ear`] (or a boss's `Out::Ear`) before it
/// left it, `start` before any.
pub fn heard(
    shows: &[Show],
    start: piney_battle::camera::Ear,
) -> impl Iterator<Item = (&Show, piney_battle::camera::Ear)> {
    shows.iter().scan(start, |ear, s| {
        if let Show::Ear(e) | Show::Boss(_, piney_battle::boss::Out::Ear(e)) = s {
            *ear = *e;
        }
        Some((s, *ear))
    })
}

/// What the battle's code handed to presentation, in order: the effects
/// (numbers, hit marks, trails, dust, the portals' particles) and the
/// sounds read these. piney-effect's hook.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Show {
    /// The active camera as the 3D sounds after it are panned by it
    /// (`calcPan` reads `activeCamPtr` at `ccSeOn3D`'s call): written as
    /// the battle's frame starts and after each camera write of its tasks
    /// (Kite's `cameraSet`, the boss's task). [`heard`] walks them.
    Ear(piney_battle::camera::Ear),
    /// Kite's outputs (`kite::Out`), with his scene index.
    Kite(usize, kite::Out),
    /// A party member's (`fellow::Out`).
    Member(usize, fellow::Out),
    /// The entry control's (sounds, the circles' draws, a corpse's box).
    Entry(entry::Out),
    /// An enemy's presentation calls (`enemy::motion::Call`: sounds, the
    /// weapon trail and dust controllers, the camera shake, a gold
    /// goblin's dust).
    Enemy(usize, enemy::motion::Call),
    /// A dust ring an enemy's `ccEnemyDustCtrl` raised this frame
    /// ([`super::dust`]): `ccEnemyEffDustRing(ch, ofs, s, r, n, life, t)`
    /// for the enemy at `pos` facing `dirc`.
    DustRing { pos: V4, dirc: V4, ofs: V4, s: u32, r: u32, n: i32, life: i32, tex: i32 },
    /// A rule's event (numbers `FlyFont`, `HitMark`, particles ...).
    Rule(Event),
    /// A party member's chat balloon: `ccAI::ChatMessageSender`'s
    /// `ccChatMsg::OpenChat(body, text)` over the member (its scene index)
    /// with the text its last line left ([`piney_battle::party::chat`]), and
    /// that line as its table has it.
    Chat { who: usize, text: Vec<u8>, row: Vec<u8> },
    /// `effSkillStart(who, sid, a, b)` as a skill request starts it.
    SkillStart { who: usize, sid: i32, a: i32, b: i32 },
    /// A member's `ccSpcChar::StartArmsEffect`:
    /// `startParticleEffect2(&weaponEffPos[a], &weaponEffPos[b], row,
    /// &armsEffectSW)` (Kite's come as `kite::Out::ArmsParticles`).
    ArmsParticles { who: usize, a: i32, b: i32, row: i32 },
    /// `ccChar::DispConditionEffect`'s or `ClearConditionEffect`'s doing to
    /// the character's condition effect: `setConditionEffect` with `num`
    /// (any old one killed first), `killConditionEffect`,
    /// `deleteConditionEffect`.
    ConditionEffect { who: usize, act: piney_battle::chara::CondFx, num: i32 },
    /// `effPhysicalSkillHitShockWave(pos, attr)`: a physical skill's 0x8002
    /// note, at its target position, `attr` its type & 0xfc.
    ShockWave { pos: V4, attr: i32 },
    /// A kill's experience, each member's share
    /// (`ccEntryFlyFontNewExp(19, exp, pos, ch)` over those in the party).
    Exp(piney_battle::rules::exp::ExpGain),
    /// `ccThSkill`'s step of a running skill (spell systems, the heal
    /// sound, shock waves, footsteps).
    Skill(piney_battle::rules::flow::Step),
    /// The sounds of that step with whom they belong to: the heal sound
    /// (`ccSeOn3D(75, target position)`) and the notes'
    /// `ccSeSetParamSPC(value, caster)`.
    SkillSounds { caster: Option<usize>, target_pos: V4, heal: bool, notes: Vec<u32> },
    /// `ccThSpc`'s shout: Kite names the party's operation.
    Shout(i8),
    /// `effHeal(who, n)` (main 0x001ccd20): an item's recovery on `who`.
    Heal { who: usize, n: i32 },
    /// What Data Drain's side effect starts (`DataDrainMenu` step 10), in
    /// the game's order: the heals, a MISS over whoever resisted,
    /// `effSkillStartEffect`, the exp lost and `effAfterDrain`.
    DrainSide(piney_battle::rules::drain::SideStart),
    /// `ccEntryFlyFontNewLevelDown(23, pos, plw)` over Kite as step 11's
    /// frame 30 takes his level.
    DrainLevelDown(usize),
    /// `ccWordsPlay(sid, who)` (main 0x0017e290), from `_ccSkillRequest`
    /// (gcmn 0x00572b98): a character's own skill or an item used through
    /// it (stype 0 or 2), id 6 or more, names the skill. The sound task
    /// plays it for Kite and the party only (`base->type & 5`) and not
    /// while an event runs (`eventMng` +0x78c).
    Words { who: usize, sid: i32 },
    /// A boss's calls (`piney_battle::boss::Out`: sounds, flashes, its
    /// effects, the menu's locks, the camera, the stage), with its scene
    /// index.
    Boss(usize, piney_battle::boss::Out),
    /// What the area's own characters started at the entry control's slot
    /// (a town's race task, the NPC list: [`crate::world::cast::Out`]), in
    /// their order; an NPC in it is named by its code.
    Cast(crate::world::cast::Out),
    /// The riding Grunty's sounds and dust (`piney_battle::party::ride::Out`'s
    /// `Sound` and `Smoke`; [`super::ride`]).
    Ride(piney_battle::party::ride::Out),
}

/// What `_ccSkillRequest` (gcmn 0x00572860) shows of a request: its
/// `effSkillStart` calls (on the target, or the caster for an item's own
/// effect), and the caster naming it ([`Show::Words`]) when the request
/// calls `ccWordsPlay`.
pub fn skill_shows(
    shows: &mut Vec<Show>,
    who: usize,
    target: Option<usize>,
    sid: i32,
    req: Option<&piney_battle::rules::skill::Request>,
) {
    use piney_battle::event::Who;
    let Some(r) = req else { return };
    for &(on, a, b) in &r.skill_start {
        let on = match on {
            Who::Me => Some(who),
            Who::Target => target,
            Who::Char(c) => Some(c),
            Who::Nobody => None,
        };
        if let Some(on) = on {
            shows.push(Show::SkillStart { who: on, sid, a, b });
        }
    }
    if r.words {
        shows.push(Show::Words { who, sid });
    }
}

/// The field or dungeon for one frame of the battle's tasks.
pub struct Stage<'a> {
    pub t: &'a Tables,
    pub hits: &'a mut Hits,
    pub camera: &'a mut Camera,
    pub pad: CamPad,
    pub cast: &'a mut Cast,
    pub skills: &'a RefCell<Skills>,
    /// `game.area`.
    pub area: i32,
    /// `WORLD_MAN` +0x420: the map's bounds.
    pub bounds: MapBounds,
    /// Kite's position (`plw->pos`) as the frames that read it see it.
    pub player: V4,
    pub kite: Option<usize>,
    /// The dungeon's 2D map of the floor (`WORLD_MAN::Get2DMapPtr`) and the
    /// room's window (`Get2DMapInfo`).
    pub map2d: Vec<u8>,
    pub map2d_info: [i32; 3],
    /// `WORLD_MAN::CheckEventArea()`.
    pub event_area: bool,
    /// `checkPartyAnnihilation()`, as `ManualModeAI` reads it.
    pub annihilated: bool,
    pub shows: &'a mut Vec<Show>,
    /// `WORLD_MAN::Enter(pos)` was asked (a dungeon's entrance, its doors).
    pub enter: bool,
    /// Enemies a hit asked to pick their target again
    /// (`ccEnemy::selectTarget`), in order.
    pub retarget: Vec<usize>,
    /// Kite's `actNum` for `ccSkillCheck`.
    pub kite_act: i16,
    /// The boxes' traps asked this frame (`ccGimBox::invokeTrap`): (box,
    /// opener, skill, true for trap 0's hit / false for a trap's skill,
    /// both on the command lists as the call was made), carried out by the
    /// entry control's frame when its objects are done. The box leaves its
    /// list (`deleteCmnd`) right after the call in the same frame, so
    /// `CalcBattleDamage`'s `ccCheckTarget` is the call's.
    pub traps: Vec<(usize, Option<usize>, i32, bool, bool)>,
    /// A Root Town's navigation, for `ActInTown`'s walks
    /// (`ccNavi::RouteSearchByMap` and the town's dummies); None in a
    /// field.
    pub town: Option<TownNav<'a>>,
    /// The registry and the party, for the party changes the members' AI
    /// asks (`resignParty`, `disbandSpc`: remote command 5); None where
    /// they are not carried out.
    pub spcs: Option<&'a mut crate::chara::party::Spcs>,
    /// Each character's enemy skills that change conditions
    /// ([`super::chat::condition_skills`]), as `ChatMessageAttackTarget`
    /// counts them.
    pub tricks: Vec<i32>,
    /// The chat lines the enemies' hits (or Kite's) raised on the party
    /// ([`super::chat::line_of`]) and their affects' other work on it
    /// (`RuleParts`), in order, run by the frame when the pass is done.
    pub chats: Vec<Event>,
    /// The characters whose AI was in manual mode as the tasks began
    /// (`CheckControlMode`).
    pub manual: Vec<usize>,
    /// What is left of the members' item uses (`ccUseItemRequest` from
    /// their AI) for the runtime after the frame ([`super::MemberItem`]).
    pub item_uses: &'a mut Vec<super::MemberItem>,
    /// `ccPartyManager` and `saveData.parodyFlag`, as an item use reads them.
    pub party: piney_battle::rules::exp::Party,
    pub parody: bool,
    /// `ccChar::Draw` shows the condition's tint ([`super::Tasks::tint`]).
    pub tint: bool,
    /// The player's rules, asked where a wall is in Kite's way; None where
    /// he does not walk.
    pub rules: Option<&'a mut piney_rules::Book>,
}

/// What a Root Town gives the party's navigation: its landmarks with their
/// links and main lines (`ccSetNaviMap`), and the points
/// `naviPointNameTable` names.
#[derive(Clone, Copy)]
pub struct TownNav<'a> {
    pub map: &'a crate::chara::navi::NaviMap,
    /// `naviPointNameTable` (gcmn 0x00653c80) by name: 1 `DMY_gate`, 2-7
    /// `DMY_merchant1`-`6`, the positions of the town file's dummies.
    pub points: &'a [V4],
}

/// A Root Town's navigation as the town's set-up reads it (`ccSetNaviMap`,
/// `naviPointNameTable`), held by the area's [`super::Combat`].
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct TownNavData {
    pub map: crate::chara::navi::NaviMap,
    pub points: Vec<V4>,
}

impl TownNavData {
    /// `naviPointNameTable` (INF gcmn 0x00653c80): eight names, the first none.
    const POINTS: usize = 8;

    /// Town `town`'s (0 Mac Anu), over its scene file's dummies; the
    /// landmarks also go to the battle's keep (`keep.town`).
    pub fn read(
        volume: piney_data::volume::Volume,
        town: usize,
        file: &piney_desktop::assets::SceneFile,
        keep: &mut piney_battle::party::motion::Keep,
    ) -> piney_data::Result<TownNavData> {
        let map = crate::chara::navi::NaviMap::read(volume, town, file)?;
        keep.town = piney_battle::party::navi::TownMap {
            num: map.num,
            marks: map.marks.iter().map(|m| piney_battle::party::navi::Landmark { pos: m.pos, name: m.name }).collect(),
        };
        let mut points = vec![ee::VF0; Self::POINTS];
        let names = &piney_data::tables::world::of(volume).navi_points;
        for (k, p) in points.iter_mut().enumerate().skip(1) {
            let Some(name) = names.get(k).copied().flatten() else { continue };
            if let Some(d) = file.ccs.find_object(name).and_then(|o| file.scene.dummies.get(&o)) {
                *p = [d.pos.x.to_bits(), d.pos.y.to_bits(), d.pos.z.to_bits(), ONE];
            }
        }
        Ok(TownNavData { map, points })
    }

    pub fn nav(&self) -> TownNav<'_> {
        TownNav { map: &self.map, points: &self.points }
    }
}

/// `ccUseItemRequest`'s arguments: who uses which item on whom.
#[derive(Clone, Copy)]
struct ItemUse {
    me: usize,
    target: usize,
    item: i32,
    flag: i32,
}

impl Stage<'_> {
    /// A member's `ccUseItemRequest(me, target, item, flag)` (gcmn
    /// 0x0057aa80) from its AI (`ccAI::UseItem`, gcmn 0x005895a0), made at
    /// the call as the game makes it: the rules, then the steps that start
    /// a skill (`ccItemSkillRequest`'s `effSkillStart`) or `effHeal`, so
    /// this frame's effect task (80) takes their effects and sounds. The
    /// steps from the first other one (an affect, a wait, the menu's) go to
    /// the runtime after the frame, in order.
    fn use_item(&mut self, scene: &mut Scene, crew: &mut Crew, rng: &mut dyn Rng, used: ItemUse) {
        let ItemUse { me, target, item, flag } = used;
        use piney_battle::event::Who;
        use piney_battle::rules::item::Step;
        let mut env = super::item_env(self.kite, self.party, self.parody, crew, &self.skills.borrow(), me);
        let mut cx = piney_battle::rules::item::ItemCx { t: self.t, scene, env: &mut env, rng };
        let mut now = piney_battle::rules::item::use_item_request(&mut cx, me, target, item, flag);
        let who = |w: Who| match w {
            Who::Char(c) => Some(c),
            Who::Me => Some(me),
            Who::Target => Some(target),
            Who::Nobody => None,
        };
        let at_call = now.iter().take_while(|s| matches!(s, Step::Skill(_) | Step::EffHeal(_))).count();
        let steps = now.split_off(at_call);
        for step in now {
            match step {
                Step::Skill(k) => {
                    if self.skills.borrow_mut().add_item(self.t, scene, me, target, &k).is_some() {
                        skill_shows(self.shows, me, Some(target), k.sid, k.request.as_ref());
                    }
                }
                Step::EffHeal(w) => {
                    if let Some(c) = who(w) {
                        self.shows.push(Show::Heal { who: c, n: 1 });
                    }
                }
                _ => {}
            }
        }
        if !steps.is_empty() {
            self.item_uses.push(super::MemberItem { user: me, target, steps });
        }
    }

    fn w2p_of(&self, pos: V4) -> V4 {
        kite::w2p_pos(&self.bounds, self.player, pos).0
    }

    fn p2w_of(&self, pos: V4) -> V4 {
        kite::p2w_pos(&self.bounds, self.player, pos).0
    }

    /// The copy of `pos` nearest Kite, where the map wraps.
    pub(super) fn nearest(&self, pos: V4) -> V4 {
        self.p2w_of(self.w2p_of(pos))
    }

    /// `ccCheckCameraDeg(pos, deg)` (main 0x001da710): `pos` within `deg`
    /// either side of the line from the active camera's eye to its target,
    /// on the ground, all three through `W2PPos`.
    pub fn check_camera_deg(&self, pos: V4, deg: i16) -> bool {
        let cam = self.camera.list.active();
        geom::camera_deg(self.w2p_of(pos), self.w2p_of(cam.pos), self.w2p_of(cam.view), deg)
    }

    /// `ccGetCameraTransparency(pos, width, height, far, len, &hide)`
    /// (main 0x001da8b0) with the active camera, both points through
    /// `ccTransPosW2P`.
    pub fn transparency(&self, pos: V4, b: FadeBox, hide: &mut bool) -> F {
        let cam = self.camera.list.active();
        let (p, c) = (self.w2p_of(pos), self.w2p_of(cam.pos));
        geom::camera_transparency(self.camera.list.volume(), p, c, cam.deg[1], b, hide)
    }

    /// What `ccChar::Draw`'s fade reads of the camera now: the active one's
    /// eye, pitch and type (`activeCamPtr`, `checkCameraType()` at gcmn
    /// 0x0056b448), Kite's place, the map's bounds and `game.area`.
    fn foe_camera(&self) -> crate::chara::foe::Camera {
        let a = self.camera.list.active();
        let b = self.bounds;
        crate::chara::foe::Camera {
            player: self.player,
            cam: a.pos,
            deg1: a.deg[1],
            eye: a.kind == crate::camera::kind::EYE,
            bounds: [b.min[0], b.min[1], b.max[0], b.max[1]],
            town: self.area == 0,
            reach: self.camera.list.reach(),
            volume: self.camera.list.volume(),
        }
    }

    /// `ccChar::Draw()`'s test for a party character, a statue or a food at
    /// `pos` (the area's fade: 7000 over 600 outside a town): its transparency and whether it
    /// is drawn (under 0.05 not, unless the camera's nearness faded it).
    pub fn char_draw(&self, pos: V4, width: F, height: F, set_transparency: F, trans_dist: bool) -> Faded {
        let whole = !trans_dist || self.camera.list.active().kind == crate::camera::kind::EYE;
        let (far, fade) = if self.area == 0 { (0x457a_0000, 0x43c8_0000) } else { (0x45da_c000, 0x4416_0000) };
        let (b, cams) = (FadeBox { width, height, far, fade }, &self.camera.list);
        Faded::by_camera(cams.volume(), set_transparency, whole, [b, b.scaled(cams.reach())], |b, hide| {
            self.transparency(pos, b, hide)
        })
    }

    fn body(&self, who: usize, h: &CharHit) -> hit::Body {
        spc::to_body(who, self.kite, h)
    }

    /// A party character's record through `f`, written back.
    fn with_rec(&mut self, scene: &mut Scene, crew: &mut Crew, who: usize, f: impl FnOnce(&mut SpcRec, &mut Hits)) {
        let td = self.cast.get(who).is_none_or(|a| a.trans_dist);
        let mut r = SpcRec::read(scene, crew, who, self.kite, td);
        f(&mut r, self.hits);
        let t = r.write(scene, crew);
        if let Some(a) = self.cast.get_mut(who) {
            a.trans_dist = t;
        }
    }
}

impl World for Stage<'_> {
    fn w2p(&mut self, pos: V4) -> V4 {
        self.w2p_of(pos)
    }
    fn p2w(&mut self, pos: V4) -> V4 {
        self.p2w_of(pos)
    }
    fn land(&mut self, pos: V4, mask: u32) -> BF {
        self.hits.land(pos, mask)
    }
    fn hit_attribute(&mut self) -> u32 {
        self.hits.attribute()
    }
    fn line(&mut self, from: V4, to: V4, mask: u32, kind: i32) -> BF {
        match self.hits.line(from, to, mask, kind) {
            Some((_, d)) => d,
            None => MINUS_ONE,
        }
    }
    fn collide(&mut self, who: usize, hit: &mut CharHit) -> i32 {
        let mut b = self.body(who, hit);
        let r = self.hits.collision_detection(&mut b);
        hit.offset = b.offset;
        hit.attribute = b.attribute;
        r
    }
    fn hit_char_type(&mut self) -> u32 {
        self.hits.char_type
    }
    fn hit_switch(&mut self, who: usize, hit: &mut CharHit, on: bool) {
        let mut b = self.body(who, hit);
        self.hits.set_hit_sw(&mut b, on);
        hit.sw = b.sw;
    }
    fn hit_sync(&mut self, who: usize, hit: &CharHit) {
        let b = self.body(who, hit);
        self.hits.sync(&b);
    }
    fn camera_deg(&mut self, pos: V4, deg: i16) -> bool {
        self.check_camera_deg(pos, deg)
    }
    fn camera_transparency(&mut self, pos: V4, width: BF, height: BF, far: BF, len: BF) -> BF {
        // Not the game's: its callers draw with it and no more, so the port's
        // draw distance moves the far end out.
        let b = FadeBox { width, height, far, fade: len }.scaled(self.camera.list.reach());
        self.transparency(pos, b, &mut false)
    }
    fn drawn_afar(&mut self, dist: BF) -> bool {
        let dist = f32::from_bits(dist);
        dist > 7000.0 && dist <= 7000.0 * self.camera.list.reach()
    }
    fn enemy_ccs(&mut self, who: usize, row: i32) {
        self.cast.enemy_ccs(who, row);
    }
    fn anim_set(&mut self, who: usize, slot: AnmSlot, name: &str) {
        self.cast.set(who, slot, name);
    }
    fn anim_frame(&mut self, who: usize, slot: AnmSlot) -> u16 {
        self.cast.get(who).map_or(0, |a| a.frame(slot))
    }
    fn anim_forward(&mut self, who: usize, slot: AnmSlot, step: u16) -> i16 {
        self.cast.get_mut(who).map_or(0, |a| a.forward(slot, step))
    }
    fn anim_notes(&mut self, who: usize, slot: AnmSlot) -> Vec<Note> {
        self.cast.get(who).map_or_else(Vec::new, |a| a.notes(slot))
    }
    fn eff_pat_num(&mut self, who: usize, name: &str) -> Option<u16> {
        let crate::combat::cast::Look::Gimmick(row) = self.cast.get(who)?.look else { return None };
        let g = self.cast.looks.gimmick(row)?;
        crate::chara::foe::eff_pat_num(&g.model.body.file, name).ok()
    }
    /// The hand the last draw left ([`super::cast::Actor::keep_hand`]), or
    /// before any, the pose the actor stands in.
    fn hand_r(&mut self, who: usize) -> Option<M4> {
        let a = self.cast.get(who)?;
        a.hand_r.or_else(|| a.hand_now())
    }
    fn control_mode(&mut self, who: usize) -> bool {
        self.manual.contains(&who)
    }
}

impl NaviWorld for Stage<'_> {
    fn map_2d_info(&mut self) -> [i32; 3] {
        self.map2d_info
    }
    fn map_2d(&mut self) -> &[u8] {
        &self.map2d
    }
    /// `ccNavi::RouteSearchByMap` in a Root Town (piney-world's
    /// [`crate::chara::navi::Navi::route_search`]); nothing outside one.
    fn route_search_by_map(&mut self, navi: &mut Navi, finish: &mut i16, start: V4, goal: V4) -> i32 {
        let Some(t) = self.town else { return 0 };
        let mut n = crate::chara::navi::Navi::default();
        let r = n.route_search(t.map, start, goal, self.hits);
        navi.goal_pos = n.goal_pos;
        navi.name = n.name;
        navi.step = n.step;
        navi.landmark = n.landmark;
        navi.dist = n.dist;
        navi.dirc = n.dirc;
        navi.route = n.route;
        *finish = n.finish;
        i32::from(r)
    }
    fn navi_point(&mut self, name: i16) -> V4 {
        let t = self.town.and_then(|t| usize::try_from(name).ok().and_then(|i| t.points.get(i)).copied());
        t.unwrap_or(ee::VF0)
    }
    fn marker(&mut self, k: i32) -> V4 {
        self.town.map_or(ee::VF0, |t| t.map.mark(k).pos)
    }
}

impl FellowWorld for Stage<'_> {
    fn trans_mode(&mut self) -> bool {
        self.hits.trans.is_some()
    }
    fn trans_center(&mut self) -> V4 {
        self.hits.trans.unwrap_or(ee::VF0)
    }
    fn event_area(&mut self) -> bool {
        self.event_area
    }
    /// `ccChar::Draw()` on the member: whether it is drawn where its last
    /// frame left it (the arms effect runs only then; the draw itself
    /// happens with the field's).
    fn draw(&mut self, who: usize) -> bool {
        let Some(a) = self.cast.get(who) else { return false };
        let drawn = self.char_draw(a.ch.pos, a.ch.width, a.ch.height, ONE, a.trans_dist).game.drawn;
        // ccChar::Draw's blend: the affect's tint (a flash counts down).
        if let Some(a) = self.cast.get_mut(who) {
            a.ch.blend = a.ch.affect.blend();
        }
        drawn
    }
}

impl enemy::motion::MotionWorld for Stage<'_> {
    /// `checkCameraShakeRange(pos)` (main 0x00162f10): `pos` in the
    /// active camera's view (`ccCheckCameraDeg(pos, 12288)`) and nearer
    /// its eye than 2000.
    fn shake_range(&mut self, pos: V4) -> bool {
        if !self.check_camera_deg(pos, 12288) {
            return false;
        }
        let d = ee::vsub(pos, self.camera.list.active().pos);
        ee::lt(ee::sqrtf_on(self.camera.list.volume(), ee::dot(d, d)), 0x44fa_0000)
    }

    fn call(&mut self, who: usize, c: enemy::motion::Call, at: &mut enemy::motion::At) {
        use enemy::motion::Call as C;
        match c {
            C::SkillRequest { target, sid } => {
                let (_, req) =
                    self.skills.borrow_mut().request(at.t, at.scene, SkillCall::own(who, target, sid), at.rand);
                skill_shows(self.shows, who, target, sid, req.as_ref());
            }
            // dispEnemy's ccChar::Draw (gcmn 0x0056b1c0) at ccThEntryCtrl's
            // walk (64), before the NPC list's and the boss's camera writes:
            // the fog blend and the active camera's fade as they stand now.
            C::Draw { matrix, set_transparency } => {
                let fcam = self.foe_camera();
                if let Some(a) = self.cast.get_mut(who) {
                    a.matrix = Some(matrix);
                    a.drawn = true;
                    let ch = &mut at.scene.chars[who];
                    a.ch.pos = ch.pos;
                    if matches!(a.look, super::cast::Look::Enemy(_)) {
                        let f = crate::chara::foe::char_draw(ch, set_transparency, true, self.tint, 0, &fcam);
                        a.how = Some(f);
                    }
                }
            }
            // dispEnemy's second model (a middle boss), drawn before the
            // body (ccChar::Draw).
            C::DrawSecond { matrix, alpha } => {
                if let Some(a) = self.cast.get_mut(who) {
                    a.second_draw = Some((matrix, alpha));
                    a.drawn = true;
                }
            }
            // ccEnemyCheckNote's cameraShake(kind, 2, 20, 2): a turning
            // shake, its turn from rand().
            C::CameraShake { kind } => self.camera.shake.shake(kind, 2, 20, 2, &mut || at.rand.rand()),
            C::TrapDamage { target, sid } => {
                let listed = at.scene.listed(who) && target.is_some_and(|t| at.scene.listed(t));
                self.traps.push((who, target, sid, true, listed));
            }
            C::TrapSkill { target, sid } => self.traps.push((who, target, sid, false, false)),
            C::Rule(piney_battle::enemy::ai::Out::Rule(e))
                if super::chat::line_of(&e).is_some() || super::RuleParts::takes(&e) =>
            {
                // HitDisable's list at once, as Influence calls it: the
                // enemies after this one no longer meet the body.
                if let Event::HitDisable(piney_battle::Who::Char(c)) = e {
                    let id = super::spc::body_id(c, self.kite);
                    if let Some(k) = self.hits.chars.iter().position(|b| b.id == id) {
                        self.hits.chars.remove(k);
                    }
                }
                self.chats.push(e);
                self.shows.push(Show::Enemy(who, C::Rule(piney_battle::enemy::ai::Out::Rule(e))));
            }
            c => self.shows.push(Show::Enemy(who, c)),
        }
    }
}

impl Runtime for Stage<'_> {
    fn call(&mut self, call: Call, scene: &mut Scene, crew: &mut Crew, rng: &mut dyn Rng) -> i32 {
        match call {
            Call::SkillRequest { me, target, sid } => {
                let (_, req) = self.skills.borrow_mut().request(self.t, scene, SkillCall::own(me, target, sid), rng);
                skill_shows(self.shows, me, target, sid, req.as_ref());
                0
            }
            Call::ManualModeAi { ch, ev } => {
                let annihilated = self.annihilated;
                self.with_rec(scene, crew, ch, |r, hits| r.spc_ref().manual_mode_ai(ev, annihilated, hits));
                0
            }
            Call::FaceTalk { me, g_deg } => {
                let s = crew.spc.entry(me).or_default();
                s.dirc[2] = geom::set_dirc(s.dirc[2], geom::deg2rad(g_deg as i16), 64);
                0
            }
            Call::TransferOut { ch } => {
                if let Some(e) = spc::adjust_leaving(self.t.volume, scene, ch) {
                    self.shows.push(Show::Rule(e));
                }
                self.with_rec(scene, crew, ch, |r, hits| r.spc_ref().transfer_out(hits));
                0
            }
            Call::TransferIn { ch } => {
                self.with_rec(scene, crew, ch, |r, _| r.spc_ref().transfer_in());
                0
            }
            Call::HitCheckLm { from, to, mask } => self.line(from, to, mask, 0) as i32,
            Call::HitEnable { ch } => {
                let s = crew.spc.entry(ch).or_default();
                let mut h = s.body_hit;
                self.hit_switch(ch, &mut h, true);
                crew.spc.entry(ch).or_default().body_hit = h;
                0
            }
            // Remote command 5 leaving the party: resignParty (a member)
            // or disbandSpc, where the registry is at hand (a town, a
            // field or a dungeon; not the fights' harnesses).
            Call::ResignParty { id } | Call::DisbandSpc { id } if self.spcs.is_some() => {
                let how = if matches!(call, Call::ResignParty { .. }) {
                    crate::chara::ai::PartyLeave::Resign
                } else {
                    crate::chara::ai::PartyLeave::Disband
                };
                let ids: Vec<(i32, usize)> = (0..scene.chars.len())
                    .filter(|&w| scene.chars[w].is_pc() && Some(w) != self.kite)
                    .map(|w| (i32::from(scene.chars[w].id()), w))
                    .collect();
                let cast = &*self.cast;
                let td = |w: usize| cast.get(w).is_none_or(|a| a.trans_dist);
                let mut chars = spc::BattleChars::read(scene, crew, &ids, self.kite, &td);
                if let Some(spcs) = self.spcs.as_deref_mut() {
                    spcs.leave(id, how, &mut chars);
                }
                let cast = &mut *self.cast;
                chars.finish(scene, crew, &mut |w, t| {
                    if let Some(a) = cast.get_mut(w) {
                        a.trans_dist = t;
                    }
                });
                0
            }
            Call::UseItemRequest { me, target, item, flag } => {
                self.use_item(scene, crew, rng, ItemUse { me, target, item, flag });
                0
            }
            // The chat window's queue and the party's changes are the
            // field's, not reached in the opening's fights.
            _ => 0,
        }
    }

    /// A chat line (`ccAI::ChatMessage*`) and the chat's sender
    /// (`ccAI::ChatMessageSender`: the balloon it opens goes to the shows)
    /// run with the decision's whole context; the rest as [`Stage::call`].
    fn call_ctx(&mut self, call: Call, p: party::ai::Parts<'_>) -> i32 {
        match call {
            Call::Chat { me, msg } => p.ctx(self).chat_line(me, msg),
            Call::ChatMessageSender { me } => {
                let ai = p.crew.ais.get(&me);
                let (who, row) = ai.map_or((me, Vec::new()), |a| (a.body, a.chat_row.clone()));
                if let Some(text) = p.ctx(self).chat_sender(me) {
                    self.shows.push(Show::Chat { who, text, row });
                }
                0
            }
            _ => self.call(call, p.scene, p.crew, p.rng),
        }
    }

    fn foe_condition_skills(&mut self, ch: usize) -> i32 {
        self.tricks.get(ch).copied().unwrap_or(0)
    }

    fn w2p(&mut self, pos: V4) -> V4 {
        self.w2p_of(pos)
    }
}

/// Kite as `HitCheck` reads him.
fn mover(me: usize, ch: &BChar, now_speed: BF, manual: bool) -> Mover {
    Mover {
        who: me,
        pos: ch.pos,
        width: ch.base().width,
        now_speed,
        run: ch.spc_char.flags & spc::flag::RUN != 0,
        away: ch.spc_char.act_num == kite::act::HELD,
        dead: ch.cond[cond::DEAD],
        manual,
    }
}

/// Not the game's: the ground and the bodies without the walls, for a step a
/// rule lets through them.
struct NoWalls<'a, W>(&'a mut W);

impl<W: collide::Bodies> collide::Bodies for NoWalls<'_, W> {
    fn land(&mut self, pos: V4, mask: u32) -> F {
        self.0.land(pos, mask)
    }
    /// The check asks for walls alone.
    fn line(&mut self, _: V4, _: V4, _: u32, _: i32) -> F {
        MINUS_ONE
    }
    fn collide(&mut self, who: usize, hit: &mut CharHit) -> i32 {
        let walls = std::mem::take(&mut hit.mask2);
        let r = self.0.collide(who, hit);
        hit.mask2 = walls;
        r
    }
    fn hit_char_type(&mut self) -> u32 {
        self.0.hit_char_type()
    }
    fn hit_switch(&mut self, who: usize, hit: &mut CharHit, on: bool) {
        self.0.hit_switch(who, hit, on);
    }
}

impl KiteWorld for Stage<'_> {
    fn out(&mut self, o: kite::Out) {
        let me = self.kite.unwrap_or(0);
        match o {
            kite::Out::AddCenter { x, y } => self.hits.add_center(x, y),
            kite::Out::Enter { .. } => self.enter = true,
            kite::Out::Matrix { pos, dirc } => {
                if let Some(a) = self.cast.get_mut(me) {
                    a.ch.pos = pos;
                    a.ch.dirc = dirc;
                }
            }
            kite::Out::Rule(Event::EnemyRetarget(piney_battle::Who::Char(c))) => self.retarget.push(c),
            kite::Out::Rule(e) if super::chat::line_of(&e).is_some() || super::RuleParts::takes(&e) => {
                self.chats.push(e);
                self.shows.push(Show::Kite(me, o));
            }
            // Acts 23 and 24: the blades take ghoCamArmsT (hidden while
            // GateHackingOut has their dispSW 0).
            kite::Out::GateArms => {
                let t = self.cast.gate.arms_alpha();
                if let Some(a) = self.cast.get_mut(me) {
                    a.arms = Some(t);
                }
            }
            o => self.shows.push(Show::Kite(me, o)),
        }
    }
    fn camera_type(&mut self) -> i32 {
        self.camera.list.active().kind
    }
    fn camera_id(&mut self) -> crate::camera::CamId {
        self.camera.list.id()
    }
    fn camera_rot(&mut self) -> V4 {
        self.camera.list.rot()
    }
    fn camera_reset(&mut self) -> Option<BF> {
        let a = self.camera.list.active();
        a.reset_flag.then_some(a.reset_dirc)
    }
    fn clear_camera_reset(&mut self) {
        self.camera.list.active_mut().reset_flag = false;
    }
    fn camera_set_eye_level(&mut self, pos_eye: V4, angle: &mut V4) {
        let pad = self.pad;
        self.camera.eye_level(pos_eye, angle, &pad);
    }
    fn camera_set_manual(&mut self, pos_view: V4, wiped: bool) {
        let pad = self.pad;
        let area = self.area;
        self.camera.set_manual(pos_view, &pad, area, wiped, self.hits);
    }
    fn head(&mut self, me: usize) -> Option<V4> {
        self.cast.get(me)?.head_now()
    }
    fn camera_set(&mut self, pos: V4) {
        match self.hits.bounds {
            Some(b) => self.camera.set_wrapped(pos, b),
            None => self.camera.set(pos),
        }
        // ccPlayer::CameraPosSet's end: Kite's notes after it hear this.
        self.shows.push(Show::Ear(self.camera.list.ear()));
    }
    fn hit_check(
        &mut self,
        me: usize,
        ch: &BChar,
        hit: &mut CharHit,
        now_speed: BF,
        manual: bool,
        move_pos: &mut V4,
    ) -> i32 {
        mover(me, ch, now_speed, manual).check(self, self.t.volume, hit, move_pos)
    }
    fn through_walls(
        &mut self,
        save: &mut SaveData,
        me: usize,
        ch: &BChar,
        hit: &mut CharHit,
        walk: kite::Walk,
        move_pos: &mut V4,
    ) -> Option<i32> {
        if !self.rules.as_ref()?.listening(HookKind::WallMet) {
            return None;
        }
        let (volume, area) = (self.t.volume, self.area);
        // What the game's own check found, put back unless he passes.
        let found = (self.hits.results.clone(), self.hits.num, self.hits.nearest, self.hits.char_type);
        let (mut body, mut free) = (*hit, walk.move_pos);
        let touched =
            mover(me, ch, walk.now_speed, walk.manual).check(&mut NoWalls(self), volume, &mut body, &mut free);
        let end = |mv: V4| [0, 1].map(|k| ee::f(ee::add(ch.pos[k], mv[k])) as i32);
        let met = WallMet {
            on: match area {
                0 => Map::Town,
                2 => Map::Dungeon,
                _ => Map::Field,
            },
            from: end(ee::VF0),
            to: end(free),
            instead: end(*move_pos),
            in_battle: walk.in_battle,
        };
        let mut passes = false;
        if free[..2] != move_pos[..2] {
            for a in self.rules.as_deref_mut()?.hook(volume, &Hook::WallMet(met), save) {
                match a {
                    Action::Pass => passes = true,
                    a => tracing::warn!("{a:?} is not taken at WallMet"),
                }
            }
        }
        if !passes {
            (self.hits.results, self.hits.num, self.hits.nearest, self.hits.char_type) = found;
            return None;
        }
        (*hit, *move_pos) = (body, free);
        Some(touched)
    }
    fn hit_result(&mut self) -> Option<u32> {
        (self.hits.num != 0).then_some(self.hits.nearest.att)
    }
    fn trans_mode(&mut self) -> bool {
        self.hits.trans.is_some()
    }
    fn trans_center(&mut self) -> V4 {
        self.hits.trans.unwrap_or(ee::VF0)
    }
    fn draw(&mut self, me: usize, pos: V4, set_transparency: BF, transparency: &mut BF) -> bool {
        // ccGetCameraTransparency's ccTransPosW2P measures from where he
        // stands now (plw's position), past this frame's move.
        self.player = pos;
        let Some(a) = self.cast.get(me) else { return false };
        let (w, h, td) = (a.ch.width, a.ch.height, a.trans_dist);
        let f = self.char_draw(pos, w, h, set_transparency, td);
        *transparency = f.game.transparency;
        if let Some(a) = self.cast.get_mut(me) {
            a.ch.pos = pos;
            a.set_fade(f.seen);
            a.ch.blend = a.ch.affect.blend();
        }
        f.game.drawn
    }
    fn skill_check(&mut self, scene: &Scene, ch: usize) -> i32 {
        self.skills.borrow().check(self.t, scene, ch, self.kite_act)
    }
    fn gate_hacking_out(
        &mut self,
        _me: usize,
        ch: &mut BChar,
        p: &mut kite::Player,
        spc: &mut piney_battle::party::ai::Spc,
    ) {
        let k = super::gate_out::Kite {
            pos: &mut ch.pos,
            flags: &mut ch.spc_char.flags,
            act: &mut ch.spc_char.act_num,
            speed_rate: &mut spc.speed_rate,
            prog: &mut p.prog_ctrl_flag,
            camera_flag: &mut p.camera_flag,
            pos_cam: &mut p.pos_cam,
            pos_view: &mut p.pos_view,
        };
        self.cast.gate.run(self.camera, k);
    }
}

/// `ccTransPosW2P` / `P2W` for the enemies' rules (`enemy::ai::Frame`):
/// Kite's position and the bounds, fixed for the entry control's task.
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct PlayerFrame {
    pub bounds: MapBounds,
    pub player: V4,
}

impl piney_battle::enemy::ai::Frame for PlayerFrame {
    fn w2p(&self, v: V4) -> V4 {
        kite::w2p_pos(&self.bounds, self.player, v).0
    }
    fn p2w(&self, v: V4) -> V4 {
        kite::p2w_pos(&self.bounds, self.player, v).0
    }
}
