//! The fights in a field and a dungeon: piney-battle's scene run in the
//! field's tasks. [`Combat`] keeps what the battle's code works on - the
//! characters ([`Scene`]), the party AI's bus ([`Crew`]), the party
//! ([`Party`]), the running skills ([`Skills`]), the entry control
//! ([`EntryCtrl`]), `ccThSpc`'s globals and both generators - and runs one
//! frame of the tasks in the game's order ([`Combat::frame`]): `ccThSpc`,
//! `ccThAISystem`, `ccThPlayer`, each `ccThFellowNN`, `ccThEntryCtrl`,
//! `ccThSkill` (docs/engine/battle.md, "How it plugs into piney-world").

pub mod boss;
pub mod breath;
pub mod cast;
pub mod chat;
/// The boss effect manager's black bars and skill name, its fight's.
#[doc(alias = "ccBossEffCinemaFade")]
pub mod cinema;
pub mod dust;
pub mod gate_out;
pub mod lights;
pub mod ride;
pub mod spc;
pub mod stage;
pub mod town;
pub mod weapon;

use std::cell::RefCell;

use piney_battle::Char as BChar;
use piney_battle::chara::CondFx;
use piney_battle::chara::{AffectFunc, Env, spc_flag};
use piney_battle::enemy::entry::{self, EntryCtrl, EntryObj, Register, SpawnTables};
use piney_battle::enemy::motion::MotionData;
use piney_battle::enemy::{
    self,
    ai::{Enemy, EntryParam},
};
use piney_battle::event::{Event, Events, Who};
use piney_battle::evparty::{self, EvParty, Roster};
use piney_battle::param::{SpcParam, cond};
use piney_battle::party::ai::SysMsg;
use piney_battle::party::fellow::{self, MotionTables};
use piney_battle::party::frame::{SpcOut, SpcThread};
use piney_battle::party::kite::{self, KiteTables, MapBounds};
use piney_battle::party::lead;
use piney_battle::party::motion::{Keep, Movement};
use piney_battle::party::{
    self,
    ai::{Ai as BAi, Crew, Parts},
};
use piney_battle::rand::{Genrand, Rand, Rng};
use piney_battle::rules::BattleCx;
use piney_battle::rules::affect::{self, AffectCtx};
use piney_battle::rules::exp::{self, Party};
use piney_battle::rules::flow::{self, Skills};
use piney_battle::rules::item::ItemCx;
use piney_battle::rules::skill::SkillCall;
use piney_battle::scene::Scene;
use piney_battle::tables::Tables;
use piney_battle::world::{AnmSlot, CharHit};
use piney_data::iso::Iso;
use piney_data::save::SaveData;
use piney_data::volume::Revision;

use crate::camera::{CamPad, Camera};
use crate::chara::body::Body;
use crate::chara::char::CharFade;
use crate::ee::{self, F, ONE, V4};
use crate::hit::Hits;

pub use cast::{Actor, Cast, Look, Looks};
pub use stage::{Show, Stage, heard};

/// What the battle's code reads from the disc: the rule tables, Kite's
/// and the members' clips, the entry control's tables, the enemies'
/// clips and sound categories.
#[derive(Clone)]
pub struct BattleData {
    /// The disc's volume, whose tables these are.
    pub volume: piney_data::volume::Volume,
    pub t: Tables,
    pub kt: KiteTables,
    pub mt: MotionTables,
    pub st: SpawnTables,
    pub md: MotionData,
}

/// Disc data: the volume's, built again from it on a load.
impl piney_data::keyed::Disc for BattleData {
    type Key = piney_data::volume::Volume;

    fn build(v: &piney_data::volume::Volume, from: &piney_data::keyed::Source<'_>) -> piney_data::Result<BattleData> {
        let _ = v;
        BattleData::read(&mut from.open_disc()?)
    }
}

impl BattleData {
    pub fn read(iso: &mut Iso) -> piney_data::Result<BattleData> {
        let volume = iso.volume()?;
        let t = Tables::read(iso)?;
        let st = SpawnTables::of(volume);
        let md = MotionData::read_iso(iso, &t)?;
        Ok(BattleData { volume, t, kt: KiteTables::of(volume), mt: MotionTables::of(volume), st, md })
    }
}

/// Kite (`plw`) as the battle holds him, in every area: his character,
/// his `ccSpcChar` record, his actor, whether he is on the command list.
#[derive(Clone, Copy)]
pub struct KiteRef<'a> {
    pub who: usize,
    pub ch: &'a BChar,
    pub spc: &'a party::ai::Spc,
    pub actor: Option<&'a Actor>,
    pub listed: bool,
}

/// What a frame of the battle's tasks reads of the field around it.
pub struct Tasks<'a> {
    pub hits: &'a mut Hits,
    pub camera: &'a mut Camera,
    pub pad: CamPad,
    pub save: &'a mut SaveData,
    /// `game.area`, `town`, `field`, `dungeon`, `floor`, `block`, `server`.
    pub scene: crate::area::Scene,
    pub wm: crate::area::WorldMan,
    /// `ccMenuCtrl::CheckMenuType()`, `forbid`.
    pub menu_type: i32,
    pub menu_forbid: bool,
    /// `eventMng->puppetShow` (+0x78c).
    pub puppet_show: bool,
    /// `cmndTarget != 0`.
    pub cmnd_target: bool,
    /// `ccSys.count`.
    pub count: u32,
    /// `WORLD_MAN::CheckEventArea()`.
    pub event_area: bool,
    /// `WORLD_MAN.dungeonPos[0]` (+0x460, `WORLD::SetDungeonEnter`): the
    /// field's entrance, z 0; zero elsewhere. Its w is never written; the
    /// port's is 1 (only x and y are read).
    pub dungeon: V4,
    /// The dungeon's floor map and the room's window.
    pub map2d: Vec<u8>,
    pub map2d_info: [i32; 3],
    /// `SetPathFindingMap()` (gcmn 0x00515aa0) is due before this frame's
    /// tasks: `ccThSpc`'s start, or the last frame's `DUNGEON::Draw` after
    /// a room change (`roomEnterFlag`), its `MakeMiniMap` done.
    pub path_map: bool,
    /// `spcConditionEffectFlag` (0x00378ce4): the condition tints pulse,
    /// off while an event's `menu_ban` holds.
    pub effect_sw: bool,
    /// `ccChar::Draw` shows the condition's tint: `effect_sw`, but on
    /// Japan's Vol. 1 while no event runs.
    pub tint: bool,
    /// The registry and the party (`ccSpcManager`, `ccPartyManager`, the
    /// game's globals): a member's remote command 5 leaves it here as in a
    /// town. None where no party is kept (the fights' harnesses).
    pub spcs: Option<&'a mut crate::chara::party::Spcs>,
    /// The boss blur callbacks' function statics (main's memory, the
    /// carry's).
    pub blur: &'a mut piney_battle::boss::blur::Statics,
    /// `ccThSpc`'s globals (main's memory, the carry's).
    pub spc: &'a mut SpcThread,
    /// The game's generators (main's memory), which the tasks draw from in
    /// place.
    pub gens: &'a mut piney_data::rand::Gens,
    /// The area's own characters, which the effects reach by
    /// [`crate::world::CharId::Npc`]'s handle (None where the area keeps
    /// none).
    pub own: Option<&'a dyn crate::world::cast::Cast>,
    /// The player's rules, asked where a wall is in Kite's way, of the
    /// experience a foe gives and of Triangle in the saddle. None where there are none (the fights'
    /// harnesses).
    pub rules: Option<&'a mut piney_rules::Book>,
}

/// What the rules have the character `e` given for a foe of `level` felled.
fn rules_experience(book: &mut piney_rules::Book, t: &Tables, save: &mut SaveData, e: &exp::Earner, level: i16) -> i32 {
    use piney_rules::hook::{EarnedBy, ExperienceGained};
    use piney_rules::{Action, Hook, HookKind};
    let mut given = e.gain.exp;
    if !book.listening(HookKind::ExperienceGained) {
        return given;
    }
    // What this would be in the party, before a member out of it has its
    // share cut: lets a rule compute its own share from the full amount,
    // rather than scale a share already cut by the game's own fixed percent.
    let full = if e.gain.in_party { given } else { exp::exp_for_kill(t, level, e.level, true) };
    let hook = Hook::ExperienceGained(ExperienceGained {
        member: e.gain.id,
        in_party: e.gain.in_party,
        level: e.level.into(),
        experience: e.exp.into(),
        gained: given,
        full,
        by: EarnedBy::Felled { level: level.into() },
    });
    for a in book.hook(t.volume, &hook, save) {
        match a {
            // The game keeps it in 16 bits, and looks for new levels only
            // after all of a frame's foes.
            Action::Experience(n) => given = n.clamp(0, i32::from(i16::MAX) - i32::from(e.exp.max(0))),
            a => tracing::warn!("{a:?} is not taken at ExperienceGained"),
        }
    }
    given
}

/// What the field's effects (`ccThEffect`, `ccThParticle`, which live
/// above this crate) read of the battle at their places in the frame.
pub struct FxWorld<'a> {
    pub t: &'a Tables,
    /// Mutable for the effects' damage calls ([`FxWorld::skill_damage`]).
    pub scene: &'a mut Scene,
    pub foes: &'a [Option<Enemy>],
    pub ctrl: &'a EntryCtrl,
    pub cast: &'a Cast,
    pub party: &'a Party,
    pub kite: Option<usize>,
    /// The party's characters: (registry id, scene index), Kite first.
    pub members: &'a [(i32, usize)],
    /// newlib's `rand()` and `genrand()`: the game's two generators,
    /// which the effects draw from too.
    pub rand: &'a mut Rand,
    pub cc: &'a mut Genrand,
    pub camera: &'a Camera,
    pub hits: &'a mut Hits,
    pub bounds: MapBounds,
    /// `game` +0x14 `area`, +0x28 `dungeon`, `WORLD_MAN::GetFieldType()`.
    pub area: (i32, i32, i32),
    /// `game` +0x24 `field`.
    pub field: i32,
    /// The frame's presentation the effects have not seen yet, in order.
    pub shows: &'a [Show],
    /// The area's own characters, by [`crate::world::CharId::Npc`]'s handle.
    pub own: Option<&'a dyn crate::world::cast::Cast>,
    /// In `ccThEffect` and `ccThSkill`'s systems: what the effects' damage
    /// calls act on (None in the passes that make none).
    pub damage: Option<FxDamage<'a>>,
}

/// What the effects' damage calls act on where the game makes them, in
/// `ccThEffect` (a spell's element) or a run's system in `ccThSkill`: the
/// runs (their `acFlag`), the frame's env and its affects.
pub struct FxDamage<'a> {
    pub skills: &'a RefCell<Skills>,
    pub env: &'a Env,
    pub ev: &'a mut Events,
}

impl FxWorld<'_> {
    /// One of the effects' damage calls, made at once as the game makes it
    /// (it draws `rand()` between the effects' own draws). The calls with an
    /// `acFlag` take their run's, and do nothing once the run is gone
    /// (`ccSkillDamage(ccChar *, ccChar *, ccSkill *)`, gcmn 0x00573d40,
    /// checks `SkillEntryTop` first).
    pub fn skill_damage(&mut self, call: SpellDamage) {
        let Some(d) = self.damage.as_mut() else { return };
        let t = self.t;
        let player = self.party.played(self.kite).map(|k| self.scene.chars[k].pos);
        let bounds = self.bounds;
        let w2p = |p: V4| player.map_or(p, |pl| kite::w2p_pos(&bounds, pl, p).0);
        let ac_of = |key: u32| d.skills.borrow().runs.iter().find(|r| r.key == key).map(|r| r.ac_flag);
        let (spell, sid) = match call {
            SpellDamage::Target { spell, sid, .. } | SpellDamage::Area { spell, sid, .. } => (Some(spell), sid),
            SpellDamage::At { sid, .. } => (None, sid),
        };
        let Some(sk) = t.skill(sid) else { return };
        let mut ac = match spell.map(ac_of) {
            Some(None) => return,
            Some(Some(ac)) => ac,
            None => 0,
        };
        use piney_battle::rules::damage::{self, Attack};
        let mut cx = BattleCx { t, scene: &mut *self.scene, rng: &mut *self.rand, env: d.env, ev: &mut *d.ev };
        match call {
            SpellDamage::Target { attacker: Some(a), target: Some(tg), .. } => {
                damage::skill_damage(&mut cx, Attack { me: a, sk, sid }, tg, &mut ac);
            }
            SpellDamage::At { attacker: Some(a), pos, ttype, .. } => {
                damage::skill_damage_at(&mut cx, Attack { me: a, sk, sid }, w2p(pos), ttype);
            }
            SpellDamage::Area { attacker: Some(a), target, pos, ttype, .. } => {
                let tg = target.unwrap_or(a);
                damage::skill_damage2(&mut cx, Attack { me: a, sk, sid }, tg, w2p(pos), ttype, &mut ac);
            }
            _ => {}
        }
        if let Some(key) = spell
            && let Some(r) = d.skills.borrow_mut().runs.iter_mut().find(|r| r.key == key)
        {
            r.ac_flag = ac;
        }
    }
}

/// The field's effect tasks, run where the game runs them: `ccThEffect`
/// (80) after the entry control and before `ccThSkill`, `ccThParticle`
/// (98) after it. Each first starts what the tasks before it asked for
/// ([`FxWorld::shows`]).
pub trait FxTasks {
    /// The starters for `w.shows`, then `ccThEffect`.
    fn effect(&mut self, _w: &mut FxWorld) {}
    /// The starters for `w.shows` (`ccThSkill`'s), then `ccThParticle`.
    fn particle(&mut self, _w: &mut FxWorld) {}
    /// `ccSkill::Main`'s call of an attack spell's element system for one
    /// run, in `ccThSkill`'s walk (the spell made at its first call, as
    /// `_ccSkillRequest` makes it): what the system did.
    fn spell(&mut self, _w: &mut FxWorld, _run: &SpellRun) -> SpellOut {
        SpellOut::default()
    }
    /// `ccThSkill` deleted the run.
    fn spell_remove(&mut self, _key: u32) {}
    /// `ccSkill::Main`'s step of a run's own animation (`ANM_<file>` of
    /// the skill's file, made at the run's first call as `_ccSkillRequest`
    /// makes it): `_AnimateForward(frameSpd)` and the notes `NoteProcess`
    /// hands on. None when there is no such animation.
    fn skill_anim(&mut self, _key: u32, _file: &str) -> Option<flow::AnimFrame> {
        None
    }
    /// Quarantine's `STFROLL_VOL4` (66), the field staff roll event 314's
    /// `ending_kanji` starts: its main, once it runs.
    fn ending(&mut self, _w: &mut FxWorld) {}
    /// `ccThBossEffect` (66), before the boss's task: the starters for
    /// `w.shows`, then `ccBossEffManager::Draw` over the boss's effects.
    fn boss_effects(&mut self, _w: &mut FxWorld) {}
    /// After the boss's task: the starters for `w.shows` - the
    /// `ccBossEff*Create`s its Main made (`Show::Boss`, `Out::Effect`).
    fn boss_shows(&mut self, _w: &mut FxWorld) {}
    /// The keys of the generators a boss's rules keep that still run
    /// (`ccCheckParticleGenerator`); None without effects.
    fn boss_gens_alive(&mut self) -> Option<std::collections::HashSet<u32>> {
        None
    }
}

/// A running attack spell as `ccSkill::Main` hands it to its system.
#[derive(Clone, Copy, Debug, serde::Serialize, serde::Deserialize)]
pub struct SpellRun {
    pub key: u32,
    pub sid: i32,
    pub stype: i8,
    /// `count` before Main's increment.
    pub count: i16,
    /// `holdFlag`: the targets held while the system runs.
    pub hold: bool,
    pub c_pos: V4,
    pub c_dirc: V4,
    pub t_pos: V4,
    pub t_type: i32,
    pub creator: Option<usize>,
    pub target: Option<usize>,
}

/// A damage call of a spell's system or element, in the game's words;
/// `spell` names the run whose `acFlag` it takes.
#[derive(Clone, Copy, Debug, serde::Serialize, serde::Deserialize)]
pub enum SpellDamage {
    /// `ccSkillDamage(attacker, target, sk, &acFlag, sid)`.
    Target { spell: u32, attacker: Option<usize>, target: Option<usize>, sid: i32 },
    /// `ccSkillDamage(attacker, pos, tType, sk, sid)`, `pos` in the world.
    At { attacker: Option<usize>, pos: V4, ttype: i32, sid: i32 },
    /// `ccSkillDamage2(attacker, target, pos, tType, sk, &acFlag, sid)`.
    Area { spell: u32, attacker: Option<usize>, target: Option<usize>, pos: V4, ttype: i32, sid: i32 },
}

/// What a spell's system left: its `endFlag`, `holdFlag` and `level`, and
/// the casters it let act again (its damage calls are made at once,
/// [`FxWorld::skill_damage`]).
#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct SpellOut {
    pub ran: bool,
    pub status: i8,
    pub hold: bool,
    pub level: i32,
    pub released: Vec<usize>,
}

/// What a dungeon hands the entry control's set-up: the objects kept from
/// the room before (`g_entryList`), and, the first time in the dungeon,
/// what `EntryGimmick`'s setters place (drawing from `fieldrand`).
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct DungeonEntries {
    pub kept: Option<entry::KeptEntries>,
    /// The kept objects' actors, in the kept lists' order.
    pub actors: Vec<Option<Actor>>,
    pub gims: Option<entry::DungeonGims>,
    /// The dungeon type's breakables' rows (none in the lakes) and the
    /// built room's breakables' dummies
    /// ([`crate::dungeon::DungeonArea::breakables_here`]).
    pub rows: Option<[i32; 4]>,
    pub breakables: Vec<(u8, V4)>,
    /// Not the game's: the rules' hook for this room, when one listens
    /// ([`crate::rules`]): its view, which the set-up finishes with what
    /// the setters made.
    pub hook: Option<piney_rules::hook::DungeonEntered>,
}

/// What a generated field hands the entry control's set-up for
/// `WORLD_MAN::EntryGimmick`'s field setters (`WORLD::SetFood`,
/// `SetMagicCircle`, `SetSpecialObj`, in that order, each drawing from
/// `fieldrand`): the objects and in-points
/// ([`crate::field::area::FieldArea::field_gims`]), the map `SetMagicCircle`
/// reads, `circleOfs`, `eventAreaNumber` and `fieldStartPos`.
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct FieldEntries {
    pub gims: entry::FieldGims,
    pub map: piney_data::keyed::Keyed<piney_data::field::Field>,
    pub circle_ofs: i32,
    pub event_area: i32,
    pub start: V4,
}

/// What the event manager puts on the entry control as it sets up: the
/// enemy rows it registers, its `entry_mc`s and `entry`s, and the markers
/// and characters they name.
#[derive(Clone, Copy)]
pub struct EventEntries<'a> {
    pub registry: &'a entry::EventRegistry,
    pub entries_mc: &'a [[i16; 4]],
    pub entries: &'a [[i16; 4]],
    pub markers: &'a piney_battle::marker::Markers<'a>,
    pub roster: &'a piney_battle::evparty::Roster,
}

/// What the area puts on the entry control as it sets up
/// ([`crate::area::AreaMap::entries`]).
#[derive(Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct AreaEntries {
    pub dungeon: Option<DungeonEntries>,
    pub field: Option<FieldEntries>,
}

/// A box's draw transparency.
/// `ccCoord::SetMatrix_PosRotZYXScale(pos, rot, scale)` (main
/// 0x00138120): the scale, the turns (z, y, x), the position.
/// What the battle's tasks up to `ccThEntryCtrl` (64) hand the rest of
/// the frame: Kite's index, the frame's first show, the party and the
/// wipe as the frame began, the skill checks, the enemies' command list
/// and the kills' experience.
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct EntryDone {
    kite_i: usize,
    first_show: usize,
    party: Party,
    annihilated: bool,
    checks: Vec<i32>,
    ents: Vec<usize>,
    exps: Vec<i16>,
}

/// Where entry `who` is drawn. The game brings it to its copy nearest Kite
/// as it runs, so one it has stopped is the port's to bring.
fn drawn_at(ctrl: &EntryCtrl, scene: &Scene, stage: &Stage, who: usize) -> V4 {
    let pos = scene.chars[who].pos;
    if ctrl.entry_obj(who).is_some_and(|o| o.freeze_flag) { stage.nearest(pos) } else { pos }
}

/// The palette swaps of the gimmick row `who` was made from.
fn gim_swaps(ctrl: &EntryCtrl, cast: &cast::Cast, who: usize) -> Vec<(u32, u32)> {
    let row = ctrl.entry_obj(who).map_or(-1, |e| e.gim_id);
    cast.looks.gimmick(row).map(|g| g.model.clut_swaps()).unwrap_or_default()
}

fn food_matrix(pos: V4, rot: V4, scale: V4) -> [V4; 4] {
    let m = piney_data::vu0::pos_rot_zyx(pos, [rot[0], rot[1], rot[2], 0]);
    let mut out = m;
    for (col, &s) in out.iter_mut().zip(scale.iter()).take(3) {
        for v in col.iter_mut().take(3) {
            *v = ee::mul(*v, s);
        }
    }
    out
}

/// No effects.
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct NoFx;

impl FxTasks for NoFx {}

/// An enemy's rule outputs that did not go through its frame (a
/// `selectTarget` run from outside it): its `ClearConditionEffect` ends its
/// condition effect at once (`deleteConditionEffect`, `conditionNum` -1).
fn enemy_cleared(
    fx: &mut std::collections::HashMap<usize, i32>,
    shows: &mut Vec<Show>,
    c: usize,
    out: &[enemy::ai::Out],
) {
    let cleared = out.iter().any(|o| matches!(o, enemy::ai::Out::ClearConditionEffect));
    if cleared && fx.remove(&c).is_some() {
        shows.push(Show::ConditionEffect { who: c, act: CondFx::Delete, num: -1 });
    }
}

/// The fights of one area.
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct Combat {
    pub data: piney_data::keyed::Keyed<BattleData>,
    pub scene: Scene,
    pub foes: Vec<Option<Enemy>>,
    pub crew: Crew,
    pub party: Party,
    /// Not the game's: [`Party::lead`] as the last frame had it.
    led: usize,
    pub keep: Keep,
    /// A Root Town's navigation for the members' `ActInTown` (None
    /// elsewhere).
    pub town_nav: Option<stage::TownNavData>,
    /// `ccSpcSleep(1)` to `ccSPC::Wakeup(1)`: Kite's task alone asleep
    /// while he rides a town's Grunty (the field's ride sleeps the party's
    /// tasks: `ride.asleep`).
    pub kite_asleep: bool,
    pub skills: RefCell<Skills>,
    pub ctrl: EntryCtrl,
    pub reg: Register,
    pub player: kite::Player,
    /// The globals as the world last gave them (the frame's, or a menu's
    /// at its `EntryAffect`), for a boss's `Affect` run from outside its
    /// own frame.
    pub env: Env,
    pub kite: Option<usize>,
    /// The party's characters: (registry id, scene index), Kite first.
    pub members: Vec<(i32, usize)>,
    /// Each member's record as the last frame stored it in the save, by
    /// registry id.
    stored: Vec<(i32, SpcParam)>,
    pub cast: Cast,
    pub shows: Vec<Show>,
    /// Every portal of the room opened in a frame the rules have not yet been
    /// told of ([`World::rules_cleared`]).
    pub area_cleared: bool,
    /// The chat lines rules raised outside a member's frame (a hit's, an
    /// affect's), run by [`Combat::drain_chats`] where the frame has what
    /// they need ([`chat`]).
    pub chat_queue: Vec<Event>,
    /// How many of `shows` the effects have seen.
    pub fx_seen: usize,
    /// Each enemy's `ccEnemyDustCtrl`: the last frame bucket of each of
    /// its rows (the nodes' +8), by scene index.
    pub dust: std::collections::HashMap<usize, Vec<i16>>,
    /// The dust rings the controllers have raised (for tests).
    pub dust_rings: u64,
    /// For tests and shots: the next Data Drain side effect's two draws
    /// (`rand() & 15` into the infection's row of `dataDrainErosionTbl`,
    /// then the resistance roll `rand() % 1001`) instead of `rand`'s.
    pub force_side_draws: Option<[i32; 2]>,
    /// The rest of the members' `ccUseItemRequest` calls of the frame
    /// (their AI's `UseItem`, the ocarina command), for the runtime to
    /// carry out ([`crate::world::world::World::take_member_items`]).
    pub member_items: Vec<MemberItem>,
    /// `saveData.parodyFlag` (+0x842b) as the frame began, which a
    /// member's item use reads (the epitaphs' texts).
    pub parody: bool,
    /// `ccGame`'s battle state (+0x58 `inBattle`, +0x5c `inBattleCnt`,
    /// +0x60 `inBattleDist`), which `ccThGameCtrl` keeps.
    pub battle: crate::event::talk::InBattle,
    /// `recoveryReq`: the element heals `ccThGameCtrl` hands out.
    pub recovery: crate::event::talk::RecoveryReqs<usize>,
    /// `WORLD_MAN::Enter` asked by Kite's frame.
    pub enter: bool,
    /// The entry control's set-up has run.
    pub started: bool,
    /// The magic portal's particle pattern count (`EFF_xmagpat1`).
    pub part_pats: u16,
    /// The event's `ccThEvHold` task (`eventMng.holdTscb`).
    pub ev_hold: Option<evparty::Hold>,
    /// The boxes' and idols' rays this frame (`ccPrimRadiate::disp`): each
    /// ray's four points in the world with their colours.
    pub rays: Vec<Vec<[piney_battle::gimmick::prim::PrimVert; 4]>>,
    /// The enemies' weapon controllers ([`weapon`]) and their trails this
    /// frame.
    pub weapons: weapon::Weapons,
    /// The dogs', wyrms' and dragons' breaths ([`breath`]).
    pub breaths: breath::Breaths,
    pub trails: Vec<weapon::Trail>,
    /// Each character's condition effect (`ccChar` +0x2c) as the effects
    /// hold it: its own number (+0x1c), by scene index.
    cond_fx: std::collections::HashMap<usize, i32>,
    /// `ccSpcConditionEffectSW()` and the eye view, as the frame found them
    /// (`DispConditionEffect` reads both).
    cond_fx_shown: bool,
    /// [`Tasks::tint`] as the frame found it.
    tint: bool,
    eye_view: bool,
    /// How the party comes into the area, for the characters built next.
    pub entrance: Entrance,
    /// The boss's tasks (`ccBossEntryStart`), once an event made it.
    pub boss: Option<boss::BossRun>,
    /// The word the heap leaves at the effect manager's `m_exit`, which
    /// only Gorre's constructor does not write (`boss::HEAP_EXIT`).
    pub heap_exit: u32,
    /// The keys of the generators a boss's rules keep that the particle
    /// system still runs, as the effects last answered
    /// ([`FxTasks::boss_gens_alive`]); None without effects (all run).
    pub gens_alive: Option<std::collections::HashSet<u32>>,
    /// What `ccRestoreSpcCondition` puts back into the characters built
    /// next, by `charTbl` row: the party's `storeCondition` when the scene
    /// restores it ([`crate::chara::party::restores_condition`]), else none.
    pub restore: Option<crate::chara::party::StoredConditions>,
    /// What the object menus ask of Kite from the menu task, played before
    /// his next frame (the menu task runs after the world's here).
    pub kite_menu: Vec<KiteMenuCall>,
    /// The gimmicks' lights in the group, as their last frame left them.
    pub gimmick_lights: lights::GimmickLights,
    /// What the last walk of the entry control's lists lit its draws by.
    pub walk_lights: lights::WalkLights,
    /// The symbols' fires drawn by the last frame (`ccSymFire::main`'s
    /// `ccEff::Draw`): place, pattern, scale, colour.
    pub symbol_fires: Vec<(V4, u16, [F; 2], u32)>,
    /// The riding Grunty ([`ride`]).
    pub ride: ride::Riding,
}

/// `plw`'s calls from the object menus (`ItemObjMenu`, `TrapObjMenu`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum KiteMenuCall {
    /// `ccPlayer::BreakSomething(0)`: act 25, held.
    Break,
    /// `ccPlayer::AttackCancel()`.
    AttackCancel,
}

/// How the party comes into the area, as `ccPlayer::ccPlayer`,
/// `ccFellow::Initialize` and `ccAI::ccAI` read `game` and `gtHackFlag`
/// ([`gate_out`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Entrance {
    /// `ccAI::ccAI`'s `arrivalChatCnt` (+0x80): 150 in a town or arriving
    /// in a field from one, -1 after a gate hack or otherwise.
    pub chat: i16,
    /// The gate-hacked arrival: Kite in act 24 (`ghoFlag`), the members
    /// hidden for 65 frames standing, no transfer in.
    pub hacked: bool,
    /// How Kite and the members come in.
    pub arrival: Arrival,
}

impl Default for Entrance {
    fn default() -> Self {
        Entrance { chat: -1, hacked: false, arrival: Arrival::Gate }
    }
}

/// How the party's characters come into an area.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Arrival {
    /// Through the gate: act 13 after a lag (`transferLag`: Kite's 1, a
    /// member's `(rand() % 4) * 5` frames).
    Gate,
    /// By a dungeon door's warp: act 13 with no lag, sooner drawn.
    Warp,
    /// Standing where they are put (act 2), the body on the collision list.
    Stand,
}

impl Arrival {
    /// `ccPlayer::ccPlayer`'s (gcmn 0x00597d84) and `ccFellow::Initialize`'s
    /// (0x0041ae80) choice from `game`'s area and `WORLD_MAN.warpFlag`: the
    /// gate in a town, or in a field (with no field its first dungeon) come
    /// to from a town; into a dungeon and from room to room standing, but
    /// for a warp.
    pub fn of(scene: &crate::area::Scene, no_field: bool, warp_flag: bool) -> Arrival {
        use crate::area::kind::{DUNGEON, FIELD, TOWN};
        let as_field = scene.area == FIELD || no_field && scene.dungeon == 0;
        match scene.area {
            _ if as_field && scene.area_prev == TOWN => Arrival::Gate,
            _ if as_field => Arrival::Stand,
            TOWN => Arrival::Gate,
            DUNGEON if warp_flag => Arrival::Warp,
            _ => Arrival::Stand,
        }
    }
}

/// What is left of a member's `ccUseItemRequest` (gcmn 0x0057aa80) from
/// its AI once the battle carried out the call's start ([`Stage`]'s
/// `UseItemRequest`): `user`'s steps on `target` from the first the
/// battle cannot take in its frame, for the runtime to play on.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct MemberItem {
    pub user: usize,
    pub target: usize,
    pub steps: Vec<piney_battle::rules::item::Step>,
}

/// What `ccUseItemRequest` reads of the world for `cp`'s use: the player,
/// the party, the parody flag, `cp`'s control mode and system message id,
/// and whether `cp` has a normal attack running.
pub(crate) fn item_env(
    kite: Option<usize>,
    party: Party,
    parody: bool,
    crew: &Crew,
    skills: &Skills,
    cp: usize,
) -> piney_battle::rules::item::ItemEnv {
    piney_battle::rules::item::ItemEnv {
        player: kite,
        party,
        parody,
        control_mode: i32::from(kite::check_control_mode(crew, cp)),
        sys_msg_id: crew.sys_msg_id(cp) as u16,
        running_attack: skills.attack_running(cp),
        ..Default::default()
    }
}

/// The objects' own code the entry control calls that is not an enemy's
/// or a portal's: a gimmick made with its table row's base and doing
/// nothing here. The NPC list is the world's ([`crate::systems::npcs`]),
/// which `ccEntryEventMng`'s types 3 and 4 make ([`Combat::start_entries`]).
#[derive(Clone, serde::Serialize, serde::Deserialize)]
struct Objects;

impl entry::Seam for Objects {
    fn enemy_main(&mut self, _: &mut EntryCtrl, _: &mut entry::Cx, _: usize) -> bool {
        false
    }
    fn gimmick_main(&mut self, _: &mut EntryCtrl, _: &mut entry::Cx, _: usize) -> bool {
        false
    }
    fn make_enemy(&mut self, cx: &mut entry::Cx, _race: i32, ent: &EntryParam, who: usize) -> (BChar, Enemy) {
        piney_battle::enemy::races::init_enemy(cx, ent, who)
    }
    fn make_gimmick(&mut self, cx: &mut entry::Cx, ent: &EntryParam, _who: usize) -> (BChar, EntryObj) {
        let mut ch = entry::gimmick_char(cx.st, ent.id);
        ch.pos = ent.pos;
        (ch, EntryObj { ent: *ent, dirc: ent.dirc, gim_id: ent.id, ..EntryObj::default() })
    }
}

/// What [`Combat::start_entries`] leaves to the world: a field's
/// `fieldrand` as `WORLD_MAN::EntryGimmick` left it, and the boss whose
/// tasks an `entry 7 code` started. `ccBossEntryStart` (INF gcmn
/// 0x0045b2a0, MUT 0x00470c40, OUT 0x0046c540, QUA 0x0035ee50) only starts
/// `ccThBossEffect` and `bossFunc[code]` at priority 66, below the entry
/// control's 64 (`GoThread` readies them without running them), so the boss
/// is made in its task's first pass, after the whole of `ccEntryEventMng`.
#[derive(Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct Entered {
    /// The code of the boss an `entry 7` started (one per event block).
    pub boss: Option<i32>,
}

/// `ccEntryEventMng`'s making of an event's NPC (`ccSetRtownPC`,
/// `ccSetMerchant`): onto the character list, `ccRand` at hand, the entry
/// (`type code marker param`) and its place and heading.
pub type EnterNpc<'a> = dyn FnMut(&mut crate::hit::Hits, &mut Genrand, [i16; 4], (V4, V4)) + 'a;

/// `+0xe0` bits.
mod bit {
    pub const DISP: u32 = 1 << 1;
}

/// Kite's `bodyHit` height (95), a party member's `bodyHit` kind (6).
const PLAYER_BODY_HEIGHT: F = 0x42be_0000;
const MEMBER_BODY_KIND: u32 = 6;
const WALL_MASK: u32 = 0x4000_0001;

/// What a call from outside the frame (a menu, a script, the set-up)
/// works on besides the combat: the random numbers, the collision and the
/// camera.
pub struct OutsideCx<'a> {
    pub g: &'a mut piney_data::rand::Gens,
    pub hits: &'a mut Hits,
    pub camera: &'a mut Camera,
}

/// A party character's entry: its `charTbl` row (0 Kite) and registry
/// slot, where it stands and faces, `SetBootStatus`'s bits, its row's
/// party flag, the party strategy, and the area it enters.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MemberSpawn {
    pub id: i32,
    pub list_num: i32,
    pub pos: V4,
    pub rot: F,
    pub boot: i32,
    pub party_flag: i8,
    pub party_strategy: i32,
    pub area: i32,
}

/// Where an event's party instructions find places: the event's
/// positions, the town's markers, and an NPC's position by code.
#[derive(Clone, Copy)]
pub struct EvPlaces<'a> {
    pub positions: &'a [entry::EvPos],
    pub town_marker: &'a dyn Fn(i16) -> Option<(V4, F)>,
    pub npc_pos: &'a dyn Fn(i32) -> Option<V4>,
}

/// Kite's model and the palette swaps on it (the bracelet's).
pub struct KiteBody {
    pub body: piney_data::keyed::Shared<Body>,
    pub swaps: Vec<(u32, u32)>,
}

impl Combat {
    /// An area's fights, before the party is built.
    pub fn new(data: piney_data::keyed::Keyed<BattleData>) -> Combat {
        let crew = Crew::of(data.t.volume);
        Combat {
            data,
            scene: Scene::default(),
            foes: Vec::new(),
            crew,
            party: Party::default(),
            led: 0,
            keep: Keep::default(),
            town_nav: None,
            kite_asleep: false,
            // `xnote` is a common file (`cmn/XNOTE.CCS`), resident in
            // every area.
            skills: RefCell::new(Skills { xnote: true, ..Skills::default() }),
            ctrl: EntryCtrl::default(),
            reg: Register::default(),
            player: kite::Player::default(),
            env: Env::default(),
            kite: None,
            members: Vec::new(),
            stored: Vec::new(),
            cast: Cast::default(),
            shows: Vec::new(),
            area_cleared: false,
            chat_queue: Vec::new(),
            fx_seen: 0,
            dust: std::collections::HashMap::new(),
            dust_rings: 0,
            force_side_draws: None,
            member_items: Vec::new(),
            parody: false,
            battle: crate::event::talk::InBattle::default(),
            recovery: crate::event::talk::RecoveryReqs::default(),
            enter: false,
            started: false,
            part_pats: 0,
            ev_hold: None,
            rays: Vec::new(),
            weapons: weapon::Weapons::default(),
            breaths: breath::Breaths::default(),
            trails: Vec::new(),
            cond_fx: std::collections::HashMap::new(),
            cond_fx_shown: true,
            tint: true,
            eye_view: false,
            entrance: Entrance::default(),
            boss: None,
            heap_exit: boss::HEAP_EXIT,
            gens_alive: None,
            restore: None,
            gimmick_lights: Default::default(),
            walk_lights: Default::default(),
            symbol_fires: Vec::new(),
            ride: ride::Riding::default(),
            kite_menu: Vec::new(),
        }
    }

    /// `ccClearConditionAllEnemy()` (gcmn 0x0042e4f0): `clearConditionEnemy`
    /// on each enemy of the list with `objFlag` set and `freezeFlag` clear,
    /// its conditions cleared and its condition effect ended
    /// (`ClearConditionEffect`), as the Grunty Flute and the fountain do.
    pub fn clear_condition_all_enemy(&mut self) {
        let who: Vec<usize> = self.ctrl.active_enemies(&self.foes).collect();
        for c in who {
            let mut out = Vec::new();
            enemy::ai::clear_condition_enemy(&mut self.scene.chars[c], &mut out);
            enemy_cleared(&mut self.cond_fx, &mut self.shows, c, &out);
        }
    }

    /// `ccEvent::MenuBan`'s condition part after its `ccStoreSpcCondition`
    /// (main 0x001b2580): each built character's conditions, buffs and
    /// debuffs cleared (`ccChar::ClearCondition(ccSpcParam *)`).
    pub fn menu_ban_conditions(&mut self) {
        for &(_, who) in &self.members {
            affect::clear_condition(&mut self.scene.chars[who]);
        }
    }

    /// The party's records as the save has them: the game's ccSpcParam is
    /// the save's own record, so what the menus (Equipment, a book read, an
    /// item given) and the scripts wrote between frames holds. A record the
    /// save kept as the last frame stored it stays as the world left it
    /// since (a boss's ccClearSpcCondition). The frame writes them back at
    /// its end ([`Combat::store_records`]).
    pub fn load_records(&mut self, save: &piney_data::save::SaveData) {
        self.parody = save.u8(piney_data::save::offset::PARODY_FLAG) != 0;
        for &(id, m) in &self.members {
            if let Some(p) = self.scene.chars.get_mut(m).and_then(|c| c.spc_mut()) {
                let saved = SpcParam::from_save(save, id as usize);
                if !self.stored.iter().any(|(i, s)| *i == id && *s == saved) {
                    *p = saved;
                }
            }
        }
    }

    /// The party's records into the save, which is where the game keeps
    /// them (`ccChar` +4 points at `saveData.spcParam[id]`): at each
    /// frame's end, and after anything that changes them between frames
    /// (`ClearCondition(ccSpcParam *)`'s stat changes cleared).
    pub fn store_records(&mut self, save: &mut piney_data::save::SaveData) {
        self.stored.clear();
        for &(id, m) in &self.members {
            if let Some(p) = self.scene.chars[m].spc() {
                p.store(save, id as usize);
                self.stored.push((id, *p));
            }
        }
    }

    /// `ccRestoreSpcCondition` alone on each built character: its stored
    /// condition back, a down one not made a ghost.
    pub fn restore_conditions(&mut self, store: &crate::chara::party::StoredConditions) {
        for &(id, who) in &self.members {
            if let Some(stored) = usize::try_from(id).ok().and_then(|i| store.get(i)) {
                stored.restore(&mut self.scene.chars[who]);
            }
        }
    }

    /// `ccEvent::MenuClr`'s condition part (main 0x001b265c): each built
    /// character's stored condition back (`ccRestoreSpcCondition`, when
    /// the scene restores: `restore`), then `ccSpcChar::ConditionAdjustment`
    /// (a down character a ghost, a revived one up), its events carried out
    /// as the battle's frame does.
    pub fn menu_clear_conditions(
        &mut self,
        x: &mut Tasks,
        restore: bool,
        store: &crate::chara::party::StoredConditions,
    ) {
        let bounds = Self::bounds(x.scene.area, x.hits);
        let mut ev = Vec::new();
        for &(id, who) in &self.members {
            let ch = &mut self.scene.chars[who];
            if restore && let Some(st) = usize::try_from(id).ok().and_then(|i| store.get(i)) {
                st.restore(ch);
            }
            affect::condition_adjustment(self.data.t.volume, ch, piney_battle::event::Who::Char(who), &mut ev);
        }
        for e in ev {
            self.consequence(x.gens, e, x.hits, bounds, x.puppet_show);
        }
    }

    /// The condition part of `TransferOut` on party character `code`
    /// ([`spc::adjust_leaving`]).
    pub fn adjust_leaving(&mut self, code: i32) {
        let volume = self.data.t.volume;
        let who = self.members.iter().find(|&&(id, _)| id == code).map(|&(_, who)| who);
        if let Some(e) = who.and_then(|who| spc::adjust_leaving(volume, &mut self.scene, who)) {
            self.shows.push(Show::Rule(e));
        }
    }

    /// `ccRestoreSpcCondition(ch)` as `ccPlayer::ccPlayer` (gcmn 0x00597a08)
    /// and `ccFellow::Initialize` (0x0041af2c) call it right after
    /// `SetBaseParam`, for a character in the party (`partyFlag` 1); then
    /// one down or with no HP stands as a ghost (SP 0, `dead` 4,
    /// `ghostFlag`, cloak 0.5) and one being revived is alive. Japan's first
    /// two look at `dead` alone, and leave one who already was a ghost
    /// (`dead` 4) to fade to it once more.
    fn restore_condition(&self, id: i32, ch: &mut BChar) {
        if ch.party_flag != 1 {
            return;
        }
        let Some(st) = self.restore.as_ref().zip(usize::try_from(id).ok()).and_then(|(r, i)| r.get(i)) else { return };
        st.restore(ch);
        let early = self.data.t.volume.early();
        if ch.hp == 0 && !early {
            ch.sp = 0;
            ch.cond.v[cond::DEAD] = 4;
        }
        match ch.cond[cond::DEAD] {
            5 => ch.cond.v[cond::DEAD] = 0,
            4 if early => {}
            2..=4 => {
                ch.cond.v[cond::DEAD] = 4;
                ch.spc_char.flags |= spc_flag::GHOST;
                ch.spc_char.cloak = 0x3f00_0000;
            }
            _ => {}
        }
    }

    /// `WORLD_MAN`'s bounds for the area (+0x420): a field's 0..48000, a
    /// dungeon's 0..60000 (`GO(2)`), a town's -24000..24000.
    pub fn bounds(area: i32, hits: &Hits) -> MapBounds {
        match (hits.bounds, area) {
            (Some([a, b, c, d]), _) => MapBounds { min: [a, b], max: [c, d] },
            (None, 2) => MapBounds { min: [0, 0], max: [0x476a_6000, 0x476a_6000] },
            _ => MapBounds { min: [0xc6bb_8000, 0xc6bb_8000], max: [0x46bb_8000, 0x46bb_8000] },
        }
    }

    /// Where the one under the pad stands ([`Party::played`]): the middle
    /// every wrapping map is laid out around.
    fn centre(&self) -> V4 {
        self.party.played(self.kite).map_or(ee::VF0, |k| self.scene.chars[k].pos)
    }

    fn w2p(&self, bounds: &MapBounds, pos: V4) -> V4 {
        let player = self.centre();
        kite::w2p_pos(bounds, player, pos).0
    }

    /// `ccPlayer::ccPlayer(0)` and `ccSPC::Reboot`'s AI for Kite: his
    /// record (`saveData.spcParam[0]`), at `pos` facing `rot`, arriving
    /// (act 13, `transferLag` 1) from a town or standing (act 2, the body
    /// in the collision) in or back from a dungeon (on Japan's Vol. 1 the
    /// body is in it from the start, of kind 4); `SetBootStatus(boot)`
    /// before the AI exists, `restraintSW` unless standing, then the AI in
    /// mode 1, manual when `boot` has bit 2. `body` is his model.
    pub fn add_kite(
        &mut self,
        g: &mut piney_data::rand::Gens,
        save: &SaveData,
        spawn: &MemberSpawn,
        kite_body: KiteBody,
        hits: &mut Hits,
    ) -> usize {
        let MemberSpawn { pos, rot, boot, party_flag, party_strategy, area, .. } = *spawn;
        let KiteBody { body, swaps } = kite_body;
        let p = SpcParam::from_save(save, 0);
        let (width, height, velocity) = (p.base.width, p.base.height, p.velocity);
        // ccSpcChar::ccSpcChar (gcmn 0x0059d230): cycle = rand() >> 3.
        let cycle = g.rand.rand() >> 3;
        let mut ch = BChar::pc(p);
        ch.affect.func = AffectFunc::Player;
        ch.has_ai = true;
        ch.party_flag = i32::from(party_flag) & 7;
        ch.pos = pos;
        ch.pos_p = [0, 0, pos[2], ONE];
        ch.spc_char.cloak = ONE;
        ch.spc_char.flags = bit::DISP | spc_flag::STOP;
        self.restore_condition(0, &mut ch);
        // A gate-hacked arrival (ccPlayer::ccPlayer with ccCheckGtHack):
        // ghoFlag, act 24, the body on the list at once.
        let arrival = self.entrance.arrival;
        let arriving = arrival != Arrival::Stand;
        let hacked = arriving && self.entrance.hacked;
        let act = if hacked {
            kite::act::HACK
        } else if arriving {
            kite::act::ARRIVE
        } else {
            kite::act::IDLE
        };
        ch.spc_char.act_num = act;
        ch.spc_char.act_num_old = if arriving { 0 } else { act };
        let listed = boot & 4 == 0;
        let who = self.scene.add(ch, if listed { 0 } else { 3 });
        let dirc = [0, 0, rot, 0];
        let first = self.data.t.volume.revision() == Revision::InfJp;
        let mut hit = CharHit {
            pos,
            radius: width,
            height: PLAYER_BODY_HEIGHT,
            kind: if first { 4 } else { 7 },
            mask2: WALL_MASK,
            ..CharHit::default()
        };
        if (!arriving || hacked || first) && self.scene.chars[who].cond[cond::DEAD] == 0 {
            let mut b = spc::to_body(who, Some(who), &hit);
            hits.hit_enable(&mut b);
            hit.sw = true;
        }
        self.cast.gate.state.flag = hacked;
        let s = self.crew.spc.entry(who).or_default();
        s.dirc = dirc;
        s.speed = velocity;
        s.speed_rate = ONE;
        s.transfer_lag = i16::from(arrival == Arrival::Gate && !hacked);
        s.transparency = ONE;
        s.set_transparency = ONE;
        s.body_hit = hit;
        s.act_num = act;
        s.stop_flag = true;
        s.cycle = cycle;
        self.kite = Some(who);
        self.player = kite::Player::default();
        // ccPlayer::ccPlayer (MUT gcmn 0x005c2d8c): on a moving floor
        // (WORLD_MAN::GetTransMode), his place from its centre.
        if let Some(c) = hits.trans {
            let mut d = piney_battle::geom::vsub(pos, c);
            d[3] = ONE;
            self.player.disk_offset = d;
        }
        // SetBootStatus before the AI exists, restraintSW unless standing.
        let mut r = spc::SpcRec::read(&self.scene, &self.crew, who, self.kite, true);
        r.spc_ref().set_boot_status(boot, hits);
        if r.act != 2 {
            r.restraint = true;
        }
        r.write(&mut self.scene, &mut self.crew);
        let chat = if area == 0 { 150 } else { self.entrance.chat };
        let mut ai = BAi::new(self.data.t.volume, who, 0, party_strategy as i16, chat, &mut g.rand);
        ai.level_old = self.scene.chars[who].level();
        self.crew.ais.insert(who, ai);
        let mut r = spc::SpcRec::read(&self.scene, &self.crew, who, self.kite, true);
        if let Some(a) = r.ai.as_mut() {
            a.change_mode(1);
            if boot & 4 != 0 {
                a.manual_mode(&dirc);
            }
        }
        r.write(&mut self.scene, &mut self.crew);
        kite::to_spc(&self.scene, &mut self.crew, who);
        let clip = self.data.kt.anim(self.scene.chars[who].spc_char.act_num).to_string();
        if let Some(mut a) = Actor::new(body, &clip, Look::Kite, pos, dirc, height, width) {
            a.swaps = swaps;
            self.cast.actors.insert(who, a);
        }
        self.members.retain(|m| m.0 != 0);
        self.members.insert(0, (0, who));
        who
    }

    /// `ccFellow::Initialize` (gcmn 0x0041ae80) and `ccSPC::Reboot`'s AI for
    /// registered character `id` (a `charTbl` row, 1-17) in registry slot
    /// `list_num`: its record, at `pos` facing `rot`, arriving (act 13) after `(rand() % 4) * 5`
    /// frames, on the command list unless `boot` has bit 2, then
    /// `SetBootStatus(boot)`, `restraintSW` unless standing, the AI (mode
    /// 1, manual with bit 2).
    pub fn add_member(
        &mut self,
        g: &mut piney_data::rand::Gens,
        save: &SaveData,
        spawn: &MemberSpawn,
        body: piney_data::keyed::Shared<Body>,
        hits: &mut Hits,
    ) -> usize {
        let MemberSpawn { id, list_num, pos, rot, boot, party_flag, party_strategy, area } = *spawn;
        let p = SpcParam::from_save(save, id as usize);
        let (width, height, velocity) = (p.base.width, p.base.height, p.velocity);
        // ccSpcChar::ccSpcChar (gcmn 0x0059d230): cycle = rand() >> 3; then
        // ccFellow::Initialize (0x0041ae80): atkDellay = (rand() >> 3) & 31
        // before the arrival's transferLag.
        let cycle = g.rand.rand() >> 3;
        let atk_dellay = (g.rand.rand() >> 3) & 31;
        let mut ch = BChar::pc(p);
        ch.affect.func = AffectFunc::Fellow;
        ch.has_ai = true;
        ch.party_flag = i32::from(party_flag) & 7;
        ch.pos = pos;
        ch.pos_p = self.w2p(&Self::bounds(area, hits), pos);
        ch.spc_char.cloak = ONE;
        ch.spc_char.flags = bit::DISP | spc_flag::STOP;
        self.restore_condition(id, &mut ch);
        // A gate-hacked arrival (ccFellow::Initialize with ccCheckGtHack):
        // hidden, dispWait 65, standing, the body on the list; no
        // transferLag draw.
        let hacked = self.entrance.hacked;
        let arrival = if hacked { Arrival::Stand } else { self.entrance.arrival };
        let transfer = arrival != Arrival::Stand;
        let act = if transfer { fellow::act::TRANSFER_IN } else { fellow::act::EASE };
        if hacked {
            ch.spc_char.flags &= !bit::DISP;
        }
        ch.spc_char.act_num = act;
        ch.spc_char.act_num_old = 0;
        // ccEntryCmnd only when shown (a hacked arrival's waits for its
        // dispWait).
        let listed = boot & 4 == 0 && !hacked;
        let who = self.scene.add(ch, if listed { 0 } else { 3 });
        let dirc = [0, 0, rot, 0];
        let lag = if arrival == Arrival::Gate { ((g.rand.rand() % 4) * 5) as i16 } else { 0 };
        let s = self.crew.spc.entry(who).or_default();
        s.dirc = dirc;
        s.speed = velocity;
        s.speed_rate = ONE;
        s.transfer_lag = lag;
        s.cycle = cycle;
        s.atk_dellay = atk_dellay;
        s.transparency = ONE;
        s.set_transparency = ONE;
        s.motion = id as i16;
        // ccFellowNN(n) (gcmn 0x0041ecc0): SpcListNum, its registry slot.
        s.spc_list_num = list_num;
        s.act_num = act;
        s.stop_flag = true;
        s.disp_wait = if hacked { 65 } else { 0 };
        // ccFellow::Initialize (MUT gcmn 0x0042ebdc): on a moving floor,
        // its place from the floor's centre.
        if let Some(c) = hits.trans {
            let mut d = piney_battle::geom::vsub(pos, c);
            d[3] = ONE;
            s.disk_offset = d;
        }
        let first = self.data.t.volume.revision() == Revision::InfJp;
        s.body_hit = CharHit {
            pos,
            radius: width,
            // Half its height; from America's Mutation on (gcmn 0x0042ec38)
            // a 1.66th.
            height: ee::div(height, if self.data.t.volume.later() { 0x3fd4_7ae1 } else { 0x4000_0000 }),
            kind: if first { 2 } else { MEMBER_BODY_KIND },
            mask2: WALL_MASK,
            ..CharHit::default()
        };
        // Standing (hacked or not): the body on the collision list at once
        // unless dead. On Japan's Vol. 1 its first HitCheck puts it there.
        if !transfer && !first && self.scene.chars[who].cond[cond::DEAD] == 0 {
            let s = self.crew.spc.entry(who).or_default();
            let mut h = s.body_hit;
            let mut b = spc::to_body(who, self.kite, &h);
            hits.hit_enable(&mut b);
            h.sw = true;
            self.crew.spc.entry(who).or_default().body_hit = h;
        }
        let mut r = spc::SpcRec::read(&self.scene, &self.crew, who, self.kite, true);
        r.spc_ref().set_boot_status(boot, hits);
        if r.act != 2 {
            r.restraint = true;
        }
        r.write(&mut self.scene, &mut self.crew);
        let chat = if area == 0 { 150 } else { self.entrance.chat };
        let mut ai = BAi::new(self.data.t.volume, who, id as usize, party_strategy as i16, chat, &mut g.rand);
        ai.level_old = self.scene.chars[who].level();
        self.crew.ais.insert(who, ai);
        let mut r = spc::SpcRec::read(&self.scene, &self.crew, who, self.kite, true);
        if let Some(a) = r.ai.as_mut() {
            a.follow_sw = true;
            a.change_mode(1);
            if boot & 4 != 0 {
                a.manual_mode(&dirc);
            }
        }
        r.write(&mut self.scene, &mut self.crew);
        fellow::sync_out(&mut self.scene, &self.crew, who);
        let clip = self.data.mt.clip(id as i16, self.scene.chars[who].spc_char.act_num).to_string();
        if let Some(a) = Actor::new(body, &clip, Look::Member(id), pos, dirc, height, width) {
            self.cast.actors.insert(who, a);
        }
        self.members.push((id, who));
        who
    }

    /// `ccPartyManager` after `SetParty`: the members by slot.
    pub fn set_party(&mut self, ids: [i32; 3]) {
        let mut p = Party { ids, ..Party::default() };
        for (k, &id) in ids.iter().enumerate() {
            if id >= 0 {
                p.members[k] = self.members.iter().find(|m| m.0 == id).map(|m| m.1);
            }
        }
        p.num = p.members.iter().filter(|m| m.is_some()).count() as i32;
        // The one who led still does while he is of the party.
        let led = self.party.ids[self.party.lead];
        p.lead = ids.iter().position(|&id| id == led && id > 0).unwrap_or(0);
        self.party = p;
    }

    /// Not the game's: Kite under the pad again where an event takes hold,
    /// he mounts a Grunty, or the member who led is down or gone; whoever is
    /// up of the party where Kite himself is down.
    fn kite_back(&mut self, event: bool) {
        let up = |w: usize| self.scene.chars[w].cond[cond::DEAD] == 0;
        if self.party.lead == 0 {
            return;
        }
        if event || self.ride.flag {
            self.party.lead = 0;
        } else if !self.party.leader().is_some_and(up) {
            self.party.lead = self.party.members.iter().position(|m| m.is_some_and(up)).unwrap_or(0);
        }
    }

    /// Not the game's: the member of `slot` under the pad
    /// ([`Party::lead`]), 0 Kite. False, and nothing changed, for a slot
    /// with no one up in it.
    pub fn set_lead(&mut self, slot: usize) -> bool {
        let up = |&w: &usize| self.scene.chars[w].cond[cond::DEAD] == 0;
        let there = slot == 0 || self.party.members.get(slot).copied().flatten().filter(up).is_some();
        if there {
            self.party.lead = slot;
        }
        there
    }

    /// The character under the pad, 0 Kite.
    pub fn led_by(&self) -> i32 {
        if self.party.lead == 0 { 0 } else { self.party.ids[self.party.lead] }
    }

    /// Not the game's: the one under the pad stands at `at` now; false while
    /// nobody is built.
    pub(crate) fn put_lead(&mut self, at: V4) -> bool {
        let Some(lead) = self.party.played(self.kite) else { return false };
        self.scene.chars[lead].pos = at;
        true
    }

    /// The scene index of registered character `id`.
    pub fn who(&self, id: i32) -> Option<usize> {
        self.members.iter().find(|m| m.0 == id).map(|m| m.1)
    }

    /// The scene index `id` names, when the scene holds it.
    pub fn scene_of(&self, id: crate::world::CharId) -> Option<usize> {
        use crate::world::CharId;
        match id {
            CharId::Member(m) => self.who(m),
            CharId::Scene(i) => (i < self.scene.chars.len()).then_some(i),
            _ => None,
        }
    }

    /// The name of the scene's character `who`: a party member by its
    /// `charTbl` row, anyone else by its index.
    pub fn char_id(&self, who: usize) -> crate::world::CharId {
        use crate::world::CharId;
        match self.scene.chars.get(who) {
            Some(ch) if ch.is_pc() => CharId::Member(i32::from(ch.id())),
            _ => CharId::Scene(who),
        }
    }

    /// `ccThEntryCtrl`'s set-up: the control for the place, the enemy rows
    /// `ccRegisterEventMng(0)` registers (`registry`), then
    /// the event's entries (`ccEntryEventMng`, main 0x001b62e0): each
    /// `entry` of type 5 or 6 its enemies, of 3 or 4 its NPC through `npc`
    /// (made on the character list with `ccRand` at hand, at its place),
    /// of 7 its boss's task started ([`Entered::boss`]), then each
    /// `entry_mc` a magic portal at its marker.
    pub fn start_entries(
        &mut self,
        x: &mut Tasks,
        event: &EventEntries,
        area: AreaEntries,
        field_rand: &mut piney_data::dungeon::Rng,
        npc: &mut EnterNpc,
        rules: &mut piney_rules::Book,
    ) -> Entered {
        let EventEntries { registry, entries_mc, entries, markers, roster } = *event;
        let AreaEntries { dungeon, field } = area;
        if self.started {
            return Entered::default();
        }
        self.started = true;
        let d = self.data.clone();
        let game = self.entry_game(&x.scene, &x.wm);
        self.ctrl = EntryCtrl::new(&game);
        self.reg.register_event_mng(&d.t, &d.st, registry);
        x.spc.start(x.save, self.battle.in_battle);
        let centre = self.centre();
        let markers = piney_battle::marker::Markers { kite: centre, ..*markers };
        let bounds = Self::bounds(x.scene.area, x.hits);
        let mut outs = Vec::new();
        let mut stage = Stage {
            t: &d.t,
            hits: x.hits,
            camera: x.camera,
            pad: x.pad,
            cast: &mut self.cast,
            skills: &self.skills,
            area: x.scene.area,
            bounds,
            player: centre,
            kite: self.kite,
            map2d: Vec::new(),
            map2d_info: [0; 3],
            event_area: x.event_area,
            annihilated: false,
            shows: &mut self.shows,
            enter: false,
            retarget: Vec::new(),
            kite_act: 0,
            traps: Vec::new(),
            town: self.town_nav.as_ref().map(stage::TownNavData::nav),
            spcs: None,
            tricks: chat::condition_skills(&self.data.t, &self.foes, self.scene.chars.len()),
            chats: Vec::new(),
            manual: self.crew.manual_chars(),
            item_uses: &mut self.member_items,
            party: self.party,
            parody: self.parody,
            tint: x.tint,
            rules: None,
        };
        // The entry control's context over the stage, made again around
        // each NPC entry, whose class takes the character list itself.
        macro_rules! entry_cx {
            () => {
                entry::Cx {
                    t: &d.t,
                    st: &d.st,
                    scene: &mut self.scene,
                    foes: &mut self.foes,
                    world: &mut stage,
                    cc: &mut x.gens.cc,
                    rnds: &mut x.gens.rand_s,
                    save: &mut *x.save,
                    game,
                    reg: &self.reg,
                    part_pats: self.part_pats,
                    out: &mut outs,
                }
            };
        }
        let mut cx = entry_cx!();
        let mut seam = Objects;
        let mut restored: Vec<(usize, Option<Actor>)> = Vec::new();
        // restoreEntry, then WORLD_MAN::EntryGimmick in a dungeon: the
        // boxes, portals and idols once per dungeon (entryFlag), the
        // breakables each time (EntryBreakObjectMain is not ported; its
        // guard leaves event 4's dungeon without them).
        if let Some(d) = dungeon {
            if let Some(kept) = d.kept {
                let made = self.ctrl.restore_kept(&mut cx, kept);
                restored = made.into_iter().zip(d.actors).collect();
            }
            let rng = &mut *field_rand;
            let mut before = Vec::new();
            if let Some(mut g) = d.gims {
                if d.hook.is_some() {
                    before = crate::rules::listed(&self.ctrl);
                }
                // What SetItemBox leaves in its entry, a story circle's w
                // from Outbreak on.
                let box_w = piney_battle::gimmick::item_box_w(&g);
                piney_battle::gimmick::set_item_box(&mut self.ctrl, &mut cx, &mut seam, &mut g, &mut |n| rng.below(n));
                if entry::dungeon_places_portals(cx.st.volume, game.field) {
                    entry::dungeon_set_magic_circle(&mut self.ctrl, &mut cx, &mut seam, &mut g, box_w);
                }
                piney_battle::gimmick::set_idol(&mut self.ctrl, &mut cx, &mut seam, &mut g);
            }
            // Not the game's: the rules' hook, after the setters (every draw
            // made as the game makes it); a rule may take away again what
            // they made and set the room's breakables.
            let mut room = Vec::new();
            if let Some(mut view) = d.hook {
                use piney_rules::{Action, Hook, hook::Placed};
                let mut made = Vec::new();
                if let Some(f) = view.fresh.as_mut() {
                    let new: Vec<usize> =
                        crate::rules::listed(&self.ctrl).into_iter().filter(|w| !before.contains(w)).collect();
                    made = crate::rules::placed(&self.ctrl, &new);
                    let handle =
                        |(i, &(_, _, thing)): (usize, &(entry::Kind, usize, _))| Placed { handle: i as u32, thing };
                    f.placed = made.iter().enumerate().map(handle).collect();
                }
                let mut removed = Vec::new();
                rules.idol = crate::rules::idol(&self.ctrl);
                for a in rules.hook(cx.st.volume, &Hook::DungeonEntered(view), &mut *cx.save) {
                    match a {
                        Action::Remove(h) => match made.get(h as usize) {
                            Some(&(kind, who, _)) if !removed.contains(&who) => {
                                removed.push(who);
                                match kind {
                                    entry::Kind::Circle => self.ctrl.delete_magic_circle(&mut cx, who),
                                    _ => self.ctrl.delete_gimmick(&mut cx, who),
                                }
                            }
                            _ => tracing::warn!("a rule's Remove({h}): no such placed object"),
                        },
                        Action::Breakables(b) => room = b,
                        a => tracing::warn!("{a:?} is not taken at a dungeon's entry"),
                    }
                }
            }
            // DUNGEON::EntryBreakObject, every time: the room's breakables,
            // gimmicks of entRoot 2 (deleted as the room is left). A rule may
            // give a dummy its row or leave it out, the draws made all the
            // same.
            if let Some(rows) = d.rows {
                for (i, (family, pos)) in d.breakables.into_iter().enumerate() {
                    let pick = rows[rng.below(4) as usize];
                    let id = match room.get(i).copied().unwrap_or(piney_rules::Breakable::Game) {
                        piney_rules::Breakable::Broken => continue,
                        piney_rules::Breakable::Stands(row) => row,
                        piney_rules::Breakable::Game if family == 2 => pick,
                        piney_rules::Breakable::Game => rows[usize::from(family - 4)],
                    };
                    let mut ep = entry::entry_param_clear();
                    ep.pos = pos;
                    ep.ty = 1;
                    ep.id = id;
                    ep.area = 2;
                    ep.area_num = game.dungeon;
                    ep.floor = game.floor;
                    ep.block = game.block;
                    ep.ent_root = 2;
                    ep.land = 0;
                    self.ctrl.entry_object(&mut cx, &mut seam, &mut ep);
                }
            }
        }
        // WORLD_MAN::EntryGimmick in a field: its foods (and a lake's
        // spring), its magic portals and enemies, the dungeon entrance's
        // swirls and the symbols, every time the field is entered.
        if let Some(f) = field {
            entry::world_set_food(&mut self.ctrl, &mut cx, &mut seam, &f.gims, field_rand);
            entry::world_set_magic_circle(
                &mut self.ctrl,
                &mut cx,
                &mut seam,
                &*f.map,
                field_rand,
                entry::Circles { ofs: f.circle_ofs, event_area: f.event_area, start: f.start },
            );
            entry::world_set_special_obj(&mut self.ctrl, &mut cx, &mut seam, &f.gims, field_rand);
        }
        // ccEntryEventMng (main 0x001b62e0): entry[] in its order
        // (0x001b6304-0x001b69a4), a party character of type 0-2 put at its
        // marker, an enemy or object of type 5 or 6 through entryObject, an
        // NPC of 3 or 4 made by its class (ccSetRtownPC, ccSetMerchant) and
        // put at its marker, the party and NPCs handing the stack's place
        // on ([`piney_battle::marker::Slot`]); then entryMc[] (0x001b69b8
        // on), each a magic portal.
        let mut boss = None;
        let mut slot = piney_battle::marker::Slot::default();
        for e in entries {
            match e[0] {
                // The party's (types 0-2): their characters at their
                // markers; the battle's own GetNpc is not read here.
                0..=2 => {
                    let mut out = Vec::new();
                    let mut party = piney_battle::evparty::EvParty {
                        scene: &mut self.scene,
                        crew: &mut self.crew,
                        roster,
                        ctrl: &self.ctrl,
                        foes: &mut self.foes,
                        world: &mut stage,
                        area: markers.area,
                        positions: markers.positions,
                        town_marker: &|_| None,
                        npc_pos: &|_| None,
                        out: &mut out,
                        volume: self.data.volume,
                    };
                    party.place_entry(e[1], e[2], e[3], &markers, &mut slot);
                }
                5 | 6 => {
                    let mut cx = entry_cx!();
                    let (mut ep, n) = entry::event_enemy(*e, &markers, &game, self.data.volume);
                    for _ in 0..n {
                        self.ctrl.entry_object_n(&mut cx, &mut seam, &mut ep, 1);
                    }
                }
                // A Root Town's NPC with no dummy (`At::Stands`) never
                // comes here: the town's cast makes those.
                3 | 4 => {
                    if let piney_battle::marker::At::Slot(at) = markers.npc(&mut slot, e[2]) {
                        npc(stage.hits, &mut x.gens.cc, *e, (at.pos, at.dirc));
                    }
                }
                7 => boss = Some(i32::from(e[1])),
                _ => {}
            }
        }
        let mut cx = entry_cx!();
        for e in entries_mc.iter().filter(|e| e[0] >= 0) {
            if let Some(mut ep) = entry::event_magic_circle(*e, &markers, &game, self.data.volume) {
                self.ctrl.entry_object(&mut cx, &mut seam, &mut ep);
            }
        }
        drop(stage);
        // The kept objects' bodies and animation players, as they left.
        for (who, a) in restored {
            if let Some(a) = a {
                self.cast.actors.insert(who, a);
            }
        }
        // The controllers the constructors made, now: the entries' shows
        // can go to presentation before the frame's passes see them.
        for o in &outs {
            match *o {
                entry::Out::Weapon { who, info, n } => self.weapon_made(who, info, n),
                entry::Out::Dust { who, n, .. } => {
                    self.dust.insert(who, vec![0; usize::try_from(n).unwrap_or(0)]);
                }
                entry::Out::Breath { who, slot, info } => self.breath_made(who, slot, info),
                _ => {}
            }
        }
        for o in outs {
            self.shows.push(Show::Entry(o));
        }
        Entered { boss }
    }

    /// `EntryObject(ep)` outside the entry control's frame, the object's
    /// own code the ported classes' ([`Objects`]): a treasure box, an idol
    /// or a portal put where no table put one (tests and tools). Its scene
    /// index.
    pub fn entry_object(&mut self, x: &mut Tasks, ep: &mut EntryParam) -> Option<usize> {
        self.with_entry_cx(x, |ctrl, cx| ctrl.entry_object(cx, &mut Objects, ep))
    }

    /// `entryObject(ep, n)` outside the entry control's frame (an event's
    /// `radiator`): `n` objects of `ep`, the first's scene index.
    pub fn entry_object_n(&mut self, x: &mut Tasks, ep: &mut EntryParam, n: i32) -> Option<usize> {
        self.with_entry_cx(x, |ctrl, cx| ctrl.entry_object_n(cx, &mut Objects, ep, n))
    }

    /// `EntryObject(ep)` of gimmick row `id` at `pos` facing `dirc` in the
    /// area, floor and room the entry control is in (`entRoot` -1), outside
    /// its frame (tests and tools): its scene index.
    pub fn entry_gimmick(&mut self, x: &mut Tasks, id: i32, pos: V4, dirc: V4) -> Option<usize> {
        self.with_entry_cx(x, |ctrl, cx| {
            let g = cx.game;
            let mut ep = entry::entry_param_clear();
            ep.pos = pos;
            ep.dirc = dirc;
            ep.ty = 1;
            ep.id = id;
            ep.area = g.area;
            ep.area_num = match g.area {
                0 => g.town,
                1 => g.field,
                _ => g.dungeon,
            };
            ep.floor = g.floor;
            ep.block = g.block;
            ep.ent_root = -1;
            ctrl.entry_object(cx, &mut Objects, &mut ep)
        })
    }

    /// The entry control with its context over the area, outside its
    /// frame (an event's `remove`): `f` on the control and a [`entry::Cx`]
    /// whose world is the field; its outputs shown.
    pub fn with_entry_cx<R>(&mut self, x: &mut Tasks, f: impl FnOnce(&mut EntryCtrl, &mut entry::Cx) -> R) -> R {
        let d = self.data.clone();
        let game = self.entry_game(&x.scene, &x.wm);
        let centre = self.centre();
        let bounds = Self::bounds(x.scene.area, x.hits);
        let annihilated = self.party.annihilated(&self.scene);
        let mut outs = Vec::new();
        let mut stage = Stage {
            t: &d.t,
            hits: x.hits,
            camera: x.camera,
            pad: x.pad,
            cast: &mut self.cast,
            skills: &self.skills,
            area: x.scene.area,
            bounds,
            player: centre,
            kite: self.kite,
            map2d: Vec::new(),
            map2d_info: [0; 3],
            event_area: x.event_area,
            annihilated,
            shows: &mut self.shows,
            enter: false,
            retarget: Vec::new(),
            kite_act: 0,
            traps: Vec::new(),
            town: self.town_nav.as_ref().map(stage::TownNavData::nav),
            spcs: None,
            tricks: chat::condition_skills(&self.data.t, &self.foes, self.scene.chars.len()),
            chats: Vec::new(),
            manual: self.crew.manual_chars(),
            item_uses: &mut self.member_items,
            party: self.party,
            parody: self.parody,
            tint: x.tint,
            rules: None,
        };
        let mut cx = entry::Cx {
            t: &d.t,
            st: &d.st,
            scene: &mut self.scene,
            foes: &mut self.foes,
            world: &mut stage,
            cc: &mut x.gens.cc,
            rnds: &mut x.gens.rand_s,
            save: x.save,
            game,
            reg: &self.reg,
            part_pats: self.part_pats,
            out: &mut outs,
        };
        let r = f(&mut self.ctrl, &mut cx);
        drop(stage);
        for o in outs {
            if let entry::Out::Destroyed { who, .. } = o {
                self.cast.actors.remove(&who);
            }
            self.shows.push(Show::Entry(o));
        }
        r
    }

    fn entry_game(&self, s: &crate::area::Scene, wm: &crate::area::WorldMan) -> entry::Game {
        entry::Game {
            area: s.area,
            town: s.town,
            field: s.field,
            dungeon: s.dungeon,
            floor: s.floor,
            block: s.block,
            server: s.server,
            field_type: wm.field_type as i32,
            area_code: wm.words[0] * 1_000_000 + wm.words[1] * 1000 + wm.words[2],
            area_level: wm.area_level,
            player: self.kite,
        }
    }

    /// `ccSkillCheck` of every character, as the affects of a task ask it.
    fn skill_checks(&self) -> Vec<i32> {
        let act = self.kite.map_or(0, |k| self.scene.chars[k].spc_char.act_num);
        let s = self.skills.borrow();
        (0..self.scene.chars.len()).map(|c| s.check(&self.data.t, &self.scene, c, act)).collect()
    }

    /// The queued chat lines ([`Combat::chat_queue`]) run on their members'
    /// AIs, in order. None of them asks the runtime anything (a hit's or
    /// an affect's line only picks, speaks and posts to the bus).
    pub fn drain_chats(
        &mut self,
        g: &mut piney_data::rand::Gens,
        t: &piney_battle::tables::Tables,
        save: &mut piney_data::save::SaveData,
        party: &Party,
        ents: &[usize],
    ) {
        if self.chat_queue.is_empty() {
            return;
        }
        let q = std::mem::take(&mut self.chat_queue);
        // The game keeps one record: the members' copies are first taken
        // from the characters, so an affect since their frames (a felling's
        // act 9, a revive's act 2, `targetChar`) is what the lines change
        // and not undone by the copies written back below.
        let kite = self.kite;
        let members: Vec<usize> =
            (self.members.iter().map(|m| m.1)).filter(|&w| Some(w) != kite && self.crew.spc.contains_key(&w)).collect();
        for &w in &members {
            piney_battle::party::fellow::sync_in(&self.scene, &mut self.crew, w);
        }
        let game = party::ai::Game { in_battle: self.battle.in_battle, ..party::ai::Game::default() };
        let mut rt = chat::Quiet;
        let p =
            Parts { t, scene: &mut self.scene, party, save, crew: &mut self.crew, game: &game, ents, rng: &mut g.rand };
        let mut ctx = p.ctx(&mut rt);
        for e in &q {
            chat::run(&mut ctx, e);
        }
        // What a line changed of a member's body (`ccAI::Greeting` stops it:
        // moveFlag and runFlag 0) into the character, or the member's next
        // frame reads the old flags back and it runs on while spoken to.
        for w in members {
            piney_battle::party::fellow::sync_out(&mut self.scene, &self.crew, w);
        }
    }

    /// `checkPartyAnnihilation()`.
    pub fn annihilated(&self) -> bool {
        self.party.annihilated(&self.scene)
    }

    /// One frame of the battle's tasks (see the module's table), after the
    /// camera's.
    pub fn frame(&mut self, x: &mut Tasks, fx: &mut dyn FxTasks) {
        if let Some(e) = self.frame_to_entry(x) {
            self.frame_from_entry(x, fx, e);
            self.particle_task(x, fx);
        }
    }

    /// `ccThParticle` (98), after the area's draw (96) whose smoke it
    /// moves in the same frame; nothing without Kite, as the tasks before.
    pub fn particle_task(&mut self, x: &mut Tasks, fx: &mut dyn FxTasks) {
        if self.kite.is_some() {
            let bounds = Self::bounds(x.scene.area, x.hits);
            self.fx_call(x, bounds, |fx, w| fx.particle(w), fx, None);
        }
    }

    /// The battle's tasks from `ccThSpc` (48) through `ccThEntryCtrl`'s
    /// walk of its lists (64) and what that walk raised; None without Kite.
    /// The area's own NPC list ([`crate::world::cast::Cast::entry_slot`])
    /// ends the slot before [`Combat::frame_from_entry`].
    pub fn frame_to_entry(&mut self, x: &mut Tasks) -> Option<EntryDone> {
        let kite_i = self.kite?;
        // The listener as the battle's tasks start (after cameraMain, 40).
        self.shows.push(Show::Ear(x.camera.list.ear()));
        self.cond_fx_shown = x.effect_sw;
        self.tint = x.tint;
        // Only Kite's DispConditionEffect reads the type (a party character
        // of base id 0: checkCameraType() at gcmn 0x0056f9f0), from his
        // CalcReal at 49, before his frame's camera writes: the active
        // camera's as the tasks start.
        self.eye_view = x.camera.list.kind() == crate::camera::kind::EYE;
        self.load_records(x.save);
        let d = self.data.clone();
        let t = &d.t;
        self.cast.new_frame();
        self.rays.clear();
        self.trails.clear();
        self.breaths.flames.clear();
        let first_show = self.shows.len();
        let area = x.scene.area;
        let in_battle = self.battle.in_battle;
        self.kite_back(x.puppet_show);
        let party = self.party;
        // The lines the menus and events raised after last frame's tasks
        // (an item's heal on a member: ChatMessageThanksHeal), before this
        // frame's first draw.
        self.drain_chats(x.gens, t, x.save, &party, &[]);
        // ccThSpc (48), ccThAISystem (48).
        if let Some(SpcOut::Shout { operation }) = x.spc.frame(t, x.save, &party, area, in_battle, x.puppet_show) {
            self.shows.push(Show::Shout(operation));
        }
        self.crew.tick();
        let env = Env {
            plcol: x.save.u8(piney_data::save::offset::PLCOL),
            menu_forbid: i16::from(x.menu_forbid),
            in_battle,
            count: x.count,
            menu_type: x.menu_type,
            sp_regene_speed: false,
            area,
            pad: x.pad,
            party_va: boss::PARTY_VA,
        };
        self.env = env;
        let annihilated = self.annihilated();
        let game = party::ai::Game {
            in_battle,
            area,
            field: x.scene.dungeon,
            field_type: x.wm.field_type as i32,
            field_attr: 0,
            menu_type: x.menu_type,
            event_lock: i32::from(x.puppet_show),
            spc_battle_condition: x.spc.battle_condition,
            party_strategy: x.spc.party_strategy,
            player: Some(kite_i),
            field_24: x.scene.field,
            pg_ride_flag: i32::from(self.ride.flag),
            area_prev: x.scene.area_prev,
            server: x.scene.server,
        };
        let mut ents = self.ctrl.list(entry::Kind::Enemy);
        // The boss is on the enemies' command list too.
        ents.extend(self.boss_char());
        let game_e = self.entry_game(&x.scene, &x.wm);
        let bounds = Self::bounds(area, x.hits);
        let registry_num = self.members.len() as i32;
        let played = party.played(self.kite).unwrap_or(kite_i);
        let centre = self.scene.chars[played].pos;
        if std::mem::replace(&mut self.led, party.lead) != party.lead {
            x.hits.centre_on(centre);
            if party.lead == 0 {
                self.scene.chars[kite_i].pos_p = [0, 0, centre[2], ONE];
            }
        }
        let mut stage = Stage {
            t,
            hits: x.hits,
            camera: x.camera,
            pad: x.pad,
            cast: &mut self.cast,
            skills: &self.skills,
            area,
            bounds,
            player: centre,
            kite: self.kite,
            map2d: std::mem::take(&mut x.map2d),
            map2d_info: x.map2d_info,
            event_area: x.event_area,
            annihilated,
            shows: &mut self.shows,
            enter: false,
            retarget: Vec::new(),
            kite_act: self.scene.chars[kite_i].spc_char.act_num,
            traps: Vec::new(),
            town: self.town_nav.as_ref().map(stage::TownNavData::nav),
            spcs: x.spcs.as_deref_mut(),
            tricks: chat::condition_skills(&self.data.t, &self.foes, self.scene.chars.len()),
            chats: Vec::new(),
            manual: self.crew.manual_chars(),
            item_uses: &mut self.member_items,
            party: self.party,
            parody: self.parody,
            tint: x.tint,
            rules: x.rules.as_deref_mut(),
        };
        // SetPathFindingMap: the room's window of the 2D map into buf.
        if x.path_map {
            self.keep.path.set_path_finding_map(area, &mut stage);
        }
        // ccThPlayer (49): ccPlayer::Main, after the menu task's calls on
        // him; asleep while the Grunty carries him.
        let asleep = self.ride.asleep;
        if !asleep && !self.kite_asleep {
            let menu_calls = std::mem::take(&mut self.kite_menu);
            let input = kite::Input {
                pad: kite::Pad { pow_l: x.pad.pow_l, dirc_l: x.pad.dirc_l },
                cmnd_target: x.cmnd_target,
                warp: x.wm.warp_flag,
                dne: false,
                bounds,
                menu: true,
            };
            let mut host = kite::Host {
                t,
                mt: &d.mt,
                party: &party,
                game: &game,
                keep: &mut self.keep,
                spc_registry_num: registry_num,
                world: &mut stage,
            };
            let mut cx = kite::Cx {
                t,
                kt: &d.kt,
                scene: &mut self.scene,
                party: &party,
                save: x.save,
                crew: &mut self.crew,
                game: &game,
                ents: &ents,
                env: &env,
                input: &input,
                p: &mut self.player,
                rng: &mut x.gens.rand,
                w: &mut host,
            };
            for call in menu_calls {
                match call {
                    // Not the game's: the one who leads does it.
                    KiteMenuCall::Break if party.lead != 0 => lead::break_something(cx.scene, cx.crew, played),
                    KiteMenuCall::AttackCancel if party.lead != 0 => lead::attack_cancel(cx.scene, cx.crew, played),
                    KiteMenuCall::Break => kite::break_something(&mut cx, kite_i, None),
                    KiteMenuCall::AttackCancel => kite::attack_cancel(cx.scene, cx.crew, kite_i),
                }
            }
            kite::main(&mut cx, kite_i);
        }
        // ccThPucciguso (49, started after ccThPlayer: ccStartThread appends
        // to tscbEnd, main 0x00159fd0): the riding Grunty, a field's or a
        // town's.
        let pad = ride::RidePad {
            pad: kite::Pad { pow_l: x.pad.pow_l, dirc_l: x.pad.dirc_l },
            push: x.pad.push,
            pow_r: x.pad.pow_r,
        };
        let search =
            stage.rules.as_deref_mut().and_then(|b| crate::rules::saddle_button(b, x.save, &self.ride, pad.push, area));
        let seek = if self.ride.looking(search) {
            ride::SeekView::of(&self.ctrl, &self.scene, x.wm.event, x.dungeon, x.save.name().to_vec())
        } else {
            ride::SeekView::default()
        };
        let dismount = ride::frame(
            &mut self.ride,
            &mut stage,
            &mut self.scene,
            &mut self.crew,
            kite_i,
            &mut x.gens.rand,
            ride::RideReads { pad, search, seek: &seek },
        );
        if dismount {
            ride::exit_town(&mut self.ride, &mut stage, &mut self.scene, &mut self.crew, &self.members, kite_i);
            self.kite_asleep = false;
        }
        self.enter |= stage.enter;
        // The lines Kite's frame raised on the party (an affect on a
        // member), and its affects' work on a member's body, as it ends.
        for e in std::mem::take(&mut stage.chats) {
            if RuleParts::takes(&e) {
                let mut r = RuleParts {
                    t,
                    scene: &mut self.scene,
                    crew: &mut self.crew,
                    skills: &self.skills,
                    hits: &mut *stage.hits,
                    kite: self.kite,
                    rand: &mut x.gens.rand,
                };
                r.apply(&e);
                continue;
            }
            let p = Parts {
                t,
                scene: &mut self.scene,
                party: &party,
                save: x.save,
                crew: &mut self.crew,
                game: &game,
                ents: &ents,
                rng: &mut x.gens.rand,
            };
            chat::run(&mut p.ctx(&mut stage), &e);
        }
        // ccThFellowNN (50): each member's ccFellow::Main.
        let members: Vec<usize> = self.members.iter().map(|m| m.1).filter(|&m| m != kite_i && !asleep).collect();
        let lean = kite::Pad { pow_l: x.pad.pow_l, dirc_l: x.pad.dirc_l };
        // On Japan's first two nobody walks in the eye view.
        let stands = t.volume.early() && kite::KiteWorld::camera_type(&mut stage) == 1;
        let stick = (party.lead != 0 && self.player.prog_ctrl_flag == 0 && !stands)
            .then(|| lead::Stick::read(&mut stage, &mut self.player, &lean, x.cmnd_target))
            .flatten();
        for m in members {
            stage.player = self.scene.chars[played].pos;
            let checks = {
                let act = self.scene.chars[kite_i].spc_char.act_num;
                let s = self.skills.borrow();
                (0..self.scene.chars.len()).map(|c| s.check(t, &self.scene, c, act)).collect::<Vec<i32>>()
            };
            let chk = |c: usize| checks.get(c).copied().unwrap_or(0);
            let field = fellow::Field { gho_flag: stage.cast.gate.flag(), warp_flag: x.wm.warp_flag };
            let out = {
                let mut movement = Movement {
                    t,
                    mt: &d.mt,
                    party: &party,
                    game: &game,
                    keep: &mut self.keep,
                    spc_registry_num: registry_num,
                    world: &mut stage,
                };
                let mut fr = fellow::Frame {
                    t,
                    mt: &d.mt,
                    scene: &mut self.scene,
                    party: &party,
                    save: x.save,
                    crew: &mut self.crew,
                    game: &game,
                    field: &field,
                    ents: &ents,
                    env: &env,
                    rng: &mut x.gens.rand,
                    world: &mut movement,
                    menu: true,
                    skill_check: &chk,
                    stick,
                    out: Vec::new(),
                };
                fr.main(m);
                fr.out
            };
            for o in out {
                match o {
                    fellow::Out::SetMatrix { pos, dirc } => {
                        if let Some(a) = stage.cast.get_mut(m) {
                            a.ch.pos = pos;
                            a.ch.dirc = dirc;
                        }
                    }
                    fellow::Out::Rule(Event::EnemyRetarget(Who::Char(c))) => stage.retarget.push(c),
                    // A line the member's own hit raised (ChatMessageAttack
                    // from its CheckNote), where its frame ends.
                    fellow::Out::Rule(e) if chat::line_of(&e).is_some() => {
                        let p = Parts {
                            t,
                            scene: &mut self.scene,
                            party: &party,
                            save: x.save,
                            crew: &mut self.crew,
                            game: &game,
                            ents: &ents,
                            rng: &mut x.gens.rand,
                        };
                        chat::run(&mut p.ctx(&mut stage), &e);
                        stage.shows.push(Show::Member(m, fellow::Out::Rule(e)));
                    }
                    fellow::Out::StartArmsEffect(sid) => {
                        let ch = &mut self.scene.chars[m];
                        for [a, b, row] in piney_battle::rules::skill::start_arms_effect(t, ch, i32::from(sid)) {
                            stage.shows.push(Show::ArmsParticles { who: m, a, b, row });
                        }
                    }
                    o => stage.shows.push(Show::Member(m, o)),
                }
            }
        }
        if party.lead != 0 {
            lead::moved(&mut stage, &bounds, &mut self.scene, &self.crew, played);
            if let Some(a) = stage.cast.get_mut(played) {
                a.ch.pos = self.scene.chars[played].pos;
            }
            self.enter |= std::mem::take(&mut stage.enter);
            let early = t.volume.early();
            lead::camera(&mut stage, &mut self.player, &party, &self.scene, &mut self.crew, played, early);
        }
        // The fellows' draws: where their frames left them.
        for &(_, m) in self.members.iter().filter(|m| m.1 != kite_i && !asleep) {
            let s = self.crew.spc.get(&m).copied().unwrap_or_default();
            let c = &self.scene.chars[m];
            if let Some(a) = stage.cast.get(m) {
                let (w, h, td) = (a.ch.width, a.ch.height, a.trans_dist);
                let disp = c.spc_char.flags & bit::DISP != 0;
                let f = stage.char_draw(c.pos, w, h, s.set_transparency, td).seen;
                if let Some(a) = stage.cast.get_mut(m) {
                    a.set_fade(CharFade { drawn: f.drawn && disp, ..f });
                }
            }
        }
        // An enemy a party member's hit reached picks its target again.
        let retarget = std::mem::take(&mut stage.retarget);
        // ccThEntryCtrl (64).
        stage.player = self.scene.chars[played].pos;
        let checks = {
            let act = self.scene.chars[kite_i].spc_char.act_num;
            let s = self.skills.borrow();
            (0..self.scene.chars.len()).map(|c| s.check(t, &self.scene, c, act)).collect::<Vec<i32>>()
        };
        let chk = |c: usize| checks.get(c).copied().unwrap_or(0);
        let aff = AffectCtx { party: &party, menu: true, skill_check: &chk, boss: None, volume: self.data.volume };
        let pframe = stage::PlayerFrame { bounds, player: self.scene.chars[played].pos };
        let mut cleared = Vec::new();
        {
            let mut ai = enemy::ai::Ai {
                t,
                scene: &mut self.scene,
                foes: &mut self.foes[..],
                world: enemy::ai::World {
                    puppet_show: x.puppet_show,
                    ride: self.ride.flag,
                    active_enemies: 0,
                    player: Some(played),
                    frame: &pframe,
                },
                rand: &mut x.gens.rand,
                cc: &mut x.gens.cc,
                out: Vec::new(),
            };
            for c in retarget {
                if ai.foes.get(c).is_some_and(Option::is_some) {
                    ai.select_target(c);
                }
                cleared.push((c, std::mem::take(&mut ai.out)));
            }
        }
        for (c, out) in cleared {
            enemy_cleared(&mut self.cond_fx, stage.shows, c, &out);
        }
        // The walk's order, which lit its draws (lights.rs).
        self.walk_lights.enemies = self.ctrl.list(entry::Kind::Enemy);
        self.walk_lights.drawn.clear();
        let mut outs = Vec::new();
        {
            let words = x.wm.words;
            let mut inner = Objects;
            let mut seam = entry::EnemySeam {
                data: &d.md,
                affect: &aff,
                env: &env,
                rand: &mut x.gens.rand,
                frame: &pframe,
                puppet_show: x.puppet_show,
                ride: self.ride.flag,
                player: Some(played),
                book_area: words,
                inner: &mut inner,
            };
            let mut cx = entry::Cx {
                t,
                st: &d.st,
                scene: &mut self.scene,
                foes: &mut self.foes,
                world: &mut stage,
                cc: &mut x.gens.cc,
                rnds: &mut x.gens.rand_s,
                save: x.save,
                game: game_e,
                reg: &self.reg,
                part_pats: self.part_pats,
                out: &mut outs,
            };
            self.ctrl.frame(&mut cx, &mut seam);
        }
        // The lines the enemies' hits raised on the party
        // (ChatMessageDamage, ResurrectPlz, AffectMessages) and the rest of
        // their Influence's work, in order (RuleParts).
        for e in std::mem::take(&mut stage.chats) {
            if RuleParts::takes(&e) {
                let mut r = RuleParts {
                    t,
                    scene: &mut self.scene,
                    crew: &mut self.crew,
                    skills: &self.skills,
                    hits: &mut *stage.hits,
                    kite: self.kite,
                    rand: &mut x.gens.rand,
                };
                r.apply(&e);
                continue;
            }
            let p = Parts {
                t,
                scene: &mut self.scene,
                party: &party,
                save: x.save,
                crew: &mut self.crew,
                game: &game,
                ents: &ents,
                rng: &mut x.gens.rand,
            };
            chat::run(&mut p.ctx(&mut stage), &e);
        }
        let traps = std::mem::take(&mut stage.traps);
        self.symbol_fires.clear();
        for o in outs {
            match o {
                entry::Out::SymbolFire { pos, pattern, scale, colour } => {
                    self.symbol_fires.push((pos, pattern, scale, colour));
                }
                // ccGimSymbol's AddGrp / DelGrp of its light.
                entry::Out::SymbolLight { who, pos, intensity } => {
                    match pos {
                        Some(p) => self.gimmick_lights.symbols.insert(who, (p, intensity)),
                        None => self.gimmick_lights.symbols.remove(&who),
                    };
                }
                // ccGimEtc's AddGrp / DelGrp of the spring's lights.
                entry::Out::EtcLights { who, lights } => {
                    match lights {
                        Some(l) => self.gimmick_lights.springs.insert(who, l),
                        None => self.gimmick_lights.springs.remove(&who),
                    };
                }
                // The spring's ccAnm::Draw at SetMatrix_PosRotZYXScale on
                // refLayer.
                entry::Out::EtcDraw { who, pos, dirc, scale } => {
                    self.walk_lights.drawn.insert(who, self.gimmick_lights.clone());
                    if let Some(a) = stage.cast.get_mut(who) {
                        a.drawn = true;
                        a.set_alpha(ONE);
                        a.matrix =
                            Some(piney_data::vu0::pos_rot_xyz_scale(pos, dirc, [scale[0], scale[1], scale[2], 0]));
                    }
                }
                entry::Out::CircleDraw { who, transparency } => {
                    let pos = drawn_at(&self.ctrl, &self.scene, &stage, who);
                    self.walk_lights.drawn.insert(who, self.gimmick_lights.clone());
                    if let Some(a) = stage.cast.get_mut(who) {
                        a.drawn = true;
                        a.set_alpha(transparency);
                        a.ch.pos = pos;
                        if let Some(obj) = self.ctrl.entry_obj(who) {
                            a.ch.dirc = obj.dirc;
                        }
                    }
                }
                entry::Out::Destroyed { who, .. } => {
                    stage.cast.actors.remove(&who);
                    self.gimmick_lights.symbols.remove(&who);
                    self.gimmick_lights.springs.remove(&who);
                    self.gimmick_lights.rays.remove(&who);
                    stage.shows.push(Show::Entry(o));
                }
                // ccGimBox::main's ccAnm::Draw at the object's place and
                // heading, at its transparency, with its row's palette.
                entry::Out::GimDraw { who, dirc, transparency, .. } if stage.cast.get(who).is_some() => {
                    let pos = drawn_at(&self.ctrl, &self.scene, &stage, who);
                    self.walk_lights.drawn.insert(who, self.gimmick_lights.clone());
                    let swaps = gim_swaps(&self.ctrl, stage.cast, who);
                    if let Some(a) = stage.cast.get_mut(who) {
                        a.drawn = true;
                        a.set_alpha(transparency);
                        a.ch.pos = pos;
                        a.ch.dirc = dirc;
                        a.swaps = swaps;
                    }
                    stage.shows.push(Show::Entry(o));
                }
                // ccGimIdol::main's and symMain's ccChar::Draw (gcmn
                // 0x00459d2c, 0x0045ae48), ccGimFood::main's after its
                // SetMatrix_PosRotZYXScale (0x00458dc4): the near fade and
                // its shadow rule as every character's, from the entry's
                // setTransparency; the draw writes back its transparency.
                entry::Out::IdolDraw { who, dirc } | entry::Out::FoodDraw { who, dirc, .. }
                    if stage.cast.get(who).is_some() =>
                {
                    self.walk_lights.drawn.insert(who, self.gimmick_lights.clone());
                    let pos = drawn_at(&self.ctrl, &self.scene, &stage, who);
                    let set_t = self.ctrl.entry_obj(who).map_or(ONE, |e| e.set_transparency);
                    let f =
                        stage.cast.get(who).map(|a| stage.char_draw(pos, a.ch.width, a.ch.height, set_t, a.trans_dist));
                    let Some(f) = f else { continue };
                    // Where only the port draws it, the game writes none back.
                    if let Some(e) = self.ctrl.entry_obj_mut(who).filter(|e| e.disp_sw) {
                        e.transparency = f.game.transparency;
                    }
                    let swaps = gim_swaps(&self.ctrl, stage.cast, who);
                    if let Some(a) = stage.cast.get_mut(who) {
                        a.set_fade(f.seen);
                        a.ch.pos = pos;
                        a.ch.dirc = dirc;
                        match o {
                            entry::Out::FoodDraw { scale, .. } => a.matrix = Some(food_matrix(pos, dirc, scale)),
                            _ => a.swaps = swaps,
                        }
                    }
                    stage.shows.push(Show::Entry(o));
                }
                entry::Out::Radiate { out: piney_battle::gimmick::prim::RadOut::Draw(ref rays), .. } => {
                    self.rays.push(rays.clone());
                }
                // ccPrimRadiate::setLight's AddGrp, delLight's DelGrp.
                entry::Out::Radiate { who, out: piney_battle::gimmick::prim::RadOut::LightOn(l) } => {
                    self.gimmick_lights.rays.insert(who, l);
                }
                entry::Out::Radiate { who, out: piney_battle::gimmick::prim::RadOut::LightOff } => {
                    self.gimmick_lights.rays.remove(&who);
                }
                // ccSpcMessageOpenTrapBox: ccAISysMsgSend(name, -1, Kite's
                // AI, 0xffff, 0, 30).
                entry::Out::SpcMessage(name) => {
                    let id = self.crew.sys_msg_id(kite_i);
                    self.crew.send(SysMsg::new(name, id as u16, 0xffff).carrying(-1, None), 30);
                }
                o => stage.shows.push(Show::Entry(o)),
            }
        }
        // A box's trap on its opener (ccGimBox::invokeTrap, inside the
        // box's frame in the game): trap 0's CalcBattleDamage(opener,
        // skill, 1.0, -1) and the opener's EntryAffect(box, 1, damage);
        // traps 1 and 2 ccItemSkillRequest(box, opener, skill, 0).
        let mut trap_events = Vec::new();
        for (who, target, sid, hit, listed) in traps {
            let Some(tg) = target else { continue };
            if hit {
                let Some(sk) = t.skill(sid).cloned() else { continue };
                let mut ev = Events::new();
                let att = self.scene.chars[who].clone();
                let sw =
                    piney_battle::rules::damage::Swing::new(&sk, ONE, piney_battle::rules::damage::Roll::Draw, listed);
                let d = piney_battle::rules::damage::calc_battle_damage(
                    t,
                    &att,
                    &mut self.scene.chars[tg],
                    sw,
                    &mut x.gens.rand,
                    &env,
                    &mut ev,
                );
                affect::entry_affect(
                    t,
                    &mut self.scene,
                    &aff,
                    tg,
                    affect::Affect { by: Some(who), kind: 1, p: [d.dmg as i16, 0, 0] },
                    &mut x.gens.rand,
                    &mut ev,
                );
                trap_events.extend(ev);
            } else {
                let (_, req) = self.skills.borrow_mut().request(
                    t,
                    &mut self.scene,
                    SkillCall::item(who, tg, sid, 0),
                    &mut x.gens.rand,
                );
                stage::skill_shows(stage.shows, who, Some(tg), sid, req.as_ref());
            }
        }
        // The kills' experience (ccExpDistributor from the enemies'
        // frames).
        let exps: Vec<i16> = stage.shows[first_show..]
            .iter()
            .filter_map(|s| match s {
                Show::Enemy(_, piney_battle::enemy::motion::Call::Rule(enemy::ai::Out::Exp { level })) => Some(*level),
                _ => None,
            })
            .collect();
        // A gold goblin shaking off a hold: game.inBattleDist, which
        // ccThGameCtrl reads on the next frame.
        let dist = stage.shows[first_show..].iter().rev().find_map(|s| match s {
            Show::Enemy(_, piney_battle::enemy::motion::Call::Rule(enemy::ai::Out::InBattleDist(d))) => Some(*d),
            _ => None,
        });
        drop(stage);
        if let Some(d) = dist {
            self.battle.dist = d;
        }
        // consequence shows what it does not consume, as for every other
        // source of events: shown here too, a trap's number or mark came
        // up twice.
        for e in trap_events {
            self.consequence(x.gens, e, x.hits, bounds, x.puppet_show);
        }
        self.drain_chats(x.gens, t, x.save, &party, &ents);
        Some(EntryDone { kite_i, first_show, party, annihilated, checks, ents, exps })
    }

    /// The battle's tasks after `ccThEntryCtrl` (64): `STFROLL_VOL4` and the
    /// boss (66), `ccThEffect` (80), `ccThSkill` (82), `ccThParticle` (98).
    pub fn frame_from_entry(&mut self, x: &mut Tasks, fx: &mut dyn FxTasks, e: EntryDone) {
        let EntryDone { kite_i, first_show, party, annihilated, checks, ents, exps } = e;
        let played = party.played(self.kite).unwrap_or(kite_i);
        let d = self.data.clone();
        let t = &d.t;
        let env = self.env;
        let bounds = Self::bounds(x.scene.area, x.hits);
        let pframe = stage::PlayerFrame { bounds, player: self.scene.chars[played].pos };
        let chk = |c: usize| checks.get(c).copied().unwrap_or(0);
        // STFROLL_VOL4 (66): the ending's staff roll, while it runs (no
        // boss is in its field). It reads no shows: they stay for the
        // effects' pass.
        let seen = self.shows.len();
        self.fx_run(x, bounds, seen, |fx, w| fx.ending(w), fx, None);
        // ccThBossEffect (66): the boss effect manager's pass (on past the
        // boss's exit, as its task is); ccThBoss01 (66): the boss, then the
        // effects its Main made.
        if self.boss.is_some() {
            self.fx_call(x, bounds, |fx, w| fx.boss_effects(w), fx, None);
            self.gens_alive = fx.boss_gens_alive();
            let world = enemy::ai::World {
                puppet_show: x.puppet_show,
                ride: self.ride.flag,
                active_enemies: 0,
                player: Some(played),
                frame: &pframe,
            };
            // The events of the boss's hits (ccBossSkillDamage's EntryAffect
            // on a member): consequence shows them, once.
            let mut bfx = OutsideCx { g: &mut *x.gens, hits: &mut *x.hits, camera: &mut *x.camera };
            for e in self.boss_frame(&mut bfx, &env, world, &chk, x.blur) {
                self.consequence(x.gens, e, x.hits, bounds, x.puppet_show);
            }
            // The camera as the boss's task (its CamMain) left it, for the
            // sounds of the tasks after it.
            self.shows.push(Show::Ear(x.camera.list.ear()));
            self.drain_chats(x.gens, t, x.save, &party, &ents);
            self.fx_call(x, bounds, |fx, w| fx.boss_shows(w), fx, None);
        }
        // The enemies' ccChar::Draw ran in dispEnemy, at the entry walk.
        for (&who, a) in self.cast.actors.iter_mut() {
            // ccBoss::Draw (gcmn 0x0045d4b0): ccChar::Draw's blend (a hit's
            // flash, the conditions' colours), but none while the boss is
            // off the command lists (m_bEraseTarget, its `dead` 1).
            if a.look == Look::Boss {
                let ch = &mut self.scene.chars[who];
                let erased = ch.foe_state().and_then(|f| f.boss.as_ref()).is_some_and(|b| b.base.erase_target != 0);
                let dead = ch.cond[cond::DEAD];
                let mut blend = if dead == 1 && erased {
                    crate::chara::foe::FogBlend::default()
                } else {
                    crate::chara::foe::char_blend(dead, ch.condition_num, x.tint, &mut ch.affect)
                };
                if blend.rate == 0
                    && let Some(f) = self.boss.as_ref().filter(|r| r.me == who).and_then(|r| r.fog)
                {
                    blend = f;
                }
                a.ch.blend = blend.fog();
            }
        }
        for level in exps {
            let rules = &mut x.rules;
            let mut given = |save: &mut SaveData, e: &exp::Earner| match rules {
                Some(book) => rules_experience(book, t, save, e, level),
                None => e.gain.exp,
            };
            for g in exp::exp_distributor(t, &mut self.scene, &party, x.save, level, x.count, &mut given) {
                self.shows.push(Show::Exp(g));
            }
        }
        // Every portal of the current room opened (`entry::Out::AreaCleared`,
        // pushed into `self.shows` by `frame_to_entry` earlier this same
        // frame): the same moment the "all portals open" banner uses. The
        // rules are told of it by the world, which knows the place.
        if self.shows.iter().any(|s| matches!(s, Show::Entry(entry::Out::AreaCleared))) {
            self.area_cleared = true;
        }
        // The party's weapon trails as their frames drew them.
        self.arms_shown(first_show);
        // What the characters' frames asked of their condition effects.
        self.disp_conditions_shown(first_show);
        // ccThEffect (80): a spell's element makes its damage calls here.
        let mut ev = Events::new();
        self.fx_call(x, bounds, |fx, w| fx.effect(w), fx, Some((&env, &mut ev)));
        // ccThSkill (82).
        let player = self.scene.chars[played].pos;
        let w2p = move |p: V4| kite::w2p_pos(&bounds, player, p).0;
        let base = flow::Frame { w2p: &w2p, anim_done: false, notes: &[], annihilated };
        // Skills::frame's walk, with an attack spell's element system run
        // where ccSkill::Main runs it (the effects').
        let mut i = 0;
        loop {
            // A run's own animation, stepped where `Main` steps it; with
            // no animation to be had, it ends at once rather than hold the
            // caster (the game's would never end).
            let anim = {
                let sk = self.skills.borrow();
                let Some(run) = sk.runs.get(i) else { break };
                if run.has_anm && run.status == 0 {
                    let file = t.skill(run.id).map(|p| String::from_utf8_lossy(&p.filename).into_owned());
                    let key = run.key;
                    drop(sk);
                    Some(file.and_then(|f| fx.skill_anim(key, &f)).unwrap_or((true, Vec::new())))
                } else {
                    None
                }
            };
            let (key, mut st, out, caster, target_pos, (sid, stype, ty)) = {
                let mut sk = self.skills.borrow_mut();
                let Some(run) = sk.runs.get_mut(i) else { break };
                let mut out = flow::MainOut::default();
                let mut cx = BattleCx { t, scene: &mut self.scene, rng: &mut x.gens.rand, env: &env, ev: &mut ev };
                let st = match &anim {
                    Some((done, notes)) => {
                        let f = flow::Frame { anim_done: *done, notes, ..base };
                        run.main(&mut cx, &f, &mut out)
                    }
                    None => run.main(&mut cx, &base, &mut out),
                };
                (run.key, st, out, run.creator, run.target_pos, (run.id, run.stype, run.ty))
            };
            // ccSkillModifyCondition's effSkillStart(ch, sid, stype == 2, 1)
            // on each it took, the "miss" font (ccEntryFlyFontNew(2, -1))
            // over each that resisted; ccSkillCheckNote's shock waves.
            for &c in &out.modify.started {
                let a = i32::from(i32::from(stype) == 2);
                self.shows.push(Show::SkillStart { who: c, sid, a, b: 1 });
            }
            for &c in &out.modify.resisted {
                self.shows.push(Show::Rule(Event::FlyFont { on: Who::Char(c), kind: 2, value: -1 }));
            }
            for _ in 0..out.shock_waves {
                self.shows.push(Show::ShockWave { pos: target_pos, attr: ty & 0xfc });
            }
            if out.heal_sound || !out.sounds.is_empty() {
                self.shows.push(Show::SkillSounds {
                    caster,
                    target_pos,
                    heal: out.heal_sound,
                    notes: out.sounds.clone(),
                });
            }
            if out.spell.is_some() && st == 0 {
                st = self.spell_system(x, bounds, &env, i, &mut ev, fx);
            }
            if st != 0 {
                self.skills.borrow_mut().runs.remove(i);
                fx.spell_remove(key);
            } else {
                i += 1;
            }
            self.shows.push(Show::Skill(flow::Step { key, out, over: st != 0 }));
        }
        let checks = self.skill_checks();
        let chk = |c: usize| checks.get(c).copied().unwrap_or(0);
        let aff = AffectCtx { party: &party, menu: true, skill_check: &chk, boss: None, volume: self.data.volume };
        let ev = affect::apply(t, &mut self.scene, &aff, ev, &mut x.gens.rand);
        for e in ev {
            self.consequence(x.gens, e, x.hits, bounds, x.puppet_show);
        }
        self.drain_chats(x.gens, t, x.save, &party, &ents);
        // The party's records back into the save (experience, levels).
        self.store_records(x.save);
        // ccThFieldDisp (96) draws the party: the hands the next frame's
        // tasks read.
        for &(_, c) in &self.members {
            if let Some(a) = self.cast.get_mut(c) {
                a.keep_hand();
            }
        }
    }

    /// Run `i`'s spell system through the effects, its damage calls made
    /// on the battle as it makes them ([`FxWorld::skill_damage`]); the
    /// run's status after it.
    fn spell_system(
        &mut self,
        x: &mut Tasks,
        bounds: MapBounds,
        env: &Env,
        i: usize,
        ev: &mut Events,
        fx: &mut dyn FxTasks,
    ) -> i8 {
        let run = {
            let sk = self.skills.borrow();
            let r = &sk.runs[i];
            SpellRun {
                key: r.key,
                sid: r.id,
                stype: r.stype,
                count: r.count.wrapping_sub(1),
                hold: r.hold,
                c_pos: r.pos,
                c_dirc: r.dirc,
                t_pos: r.target_pos,
                t_type: r.target_type,
                creator: r.creator,
                target: r.target,
            }
        };
        let mut out = SpellOut::default();
        self.fx_call(x, bounds, |f, w| out = f.spell(w, &run), fx, Some((env, ev)));
        if !out.ran {
            return self.skills.borrow().runs[i].status;
        }
        for c in out.released {
            if let Some(ch) = self.scene.chars.get_mut(c) {
                ch.skill_id = 0;
                ch.skill_status = 0;
            }
        }
        let mut sk = self.skills.borrow_mut();
        let r = &mut sk.runs[i];
        r.status = out.status;
        r.hold = out.hold;
        r.level = out.level;
        r.status
    }

    /// One of the effect tasks over the battle as it stands, with the
    /// shows it has not seen.
    fn fx_call(
        &mut self,
        x: &mut Tasks,
        bounds: MapBounds,
        run: impl FnOnce(&mut dyn FxTasks, &mut FxWorld),
        fx: &mut dyn FxTasks,
        damage: Option<(&Env, &mut Events)>,
    ) {
        let from = self.fx_seen.min(self.shows.len());
        self.dust_pass(from);
        if let Some(k) = self.kite {
            let frame = stage::PlayerFrame { bounds, player: self.scene.chars[k].pos };
            self.weapon_pass(from, x.camera, &frame);
            let frame = stage::PlayerFrame { bounds, player: self.scene.chars[k].pos };
            self.breath_pass(x.gens, from, x.hits, &frame);
        }
        self.fx_run(x, bounds, from, run, fx, damage);
        self.fx_seen = self.shows.len();
    }

    /// An effect task over the battle as it stands, with the shows from
    /// `from` on; none marked seen.
    fn fx_run(
        &mut self,
        x: &mut Tasks,
        bounds: MapBounds,
        from: usize,
        run: impl FnOnce(&mut dyn FxTasks, &mut FxWorld),
        fx: &mut dyn FxTasks,
        damage: Option<(&Env, &mut Events)>,
    ) {
        let d = self.data.clone();
        let mut w = FxWorld {
            t: &d.t,
            scene: &mut self.scene,
            foes: &self.foes,
            ctrl: &self.ctrl,
            cast: &self.cast,
            party: &self.party,
            kite: self.kite,
            members: &self.members,
            rand: &mut x.gens.rand,
            cc: &mut x.gens.cc,
            camera: x.camera,
            hits: x.hits,
            bounds,
            area: (x.scene.area, x.scene.dungeon, x.wm.field_type as i32),
            field: x.scene.field,
            shows: &self.shows[from..],
            own: x.own,
            damage: damage.map(|(env, ev)| FxDamage { skills: &self.skills, env, ev }),
        };
        run(fx, &mut w);
    }

    /// What an event of the rules leads to, outside the affects already
    /// applied: the calls with state made (a normal attack called off, a
    /// body switched, the AI bus's "down" and "up", a talk ended, an enemy
    /// retargeting); the rest shown.
    fn consequence(
        &mut self,
        g: &mut piney_data::rand::Gens,
        e: Event,
        hits: &mut Hits,
        bounds: MapBounds,
        puppet_show: bool,
    ) {
        if chat::line_of(&e).is_some() {
            self.chat_queue.push(e);
            self.shows.push(Show::Rule(e));
            return;
        }
        let d = self.data.clone();
        let mut parts = RuleParts {
            t: &d.t,
            scene: &mut self.scene,
            crew: &mut self.crew,
            skills: &self.skills,
            hits,
            kite: self.kite,
            rand: &mut g.rand,
        };
        if parts.apply(&e) {
            return;
        }
        match e {
            Event::Affect { .. } => {}
            Event::RecoveryReq { on: Who::Char(c), amount } => self.recovery.entry(c, amount),
            Event::EnemyRetarget(Who::Char(c)) => {
                let Some(k) = self.kite else { return };
                let pframe = stage::PlayerFrame { bounds, player: self.scene.chars[k].pos };
                let mut ai = enemy::ai::Ai {
                    t: &self.data.t,
                    scene: &mut self.scene,
                    foes: &mut self.foes[..],
                    world: enemy::ai::World {
                        puppet_show,
                        ride: self.ride.flag,
                        active_enemies: 0,
                        player: Some(k),
                        frame: &pframe,
                    },
                    rand: &mut g.rand,
                    cc: &mut g.cc,
                    out: Vec::new(),
                };
                if ai.foes.get(c).is_some_and(Option::is_some) {
                    ai.select_target(c);
                }
                let out = std::mem::take(&mut ai.out);
                enemy_cleared(&mut self.cond_fx, &mut self.shows, c, &out);
            }
            Event::DispCondition(Who::Char(c)) => self.disp_condition(c),
            // ccChar::ClearConditionEffect: deleteConditionEffect, num -1
            // (the rule set the number already).
            Event::ClearConditionEffect(Who::Char(c)) => {
                if self.cond_fx.remove(&c).is_some() {
                    self.shows.push(Show::ConditionEffect { who: c, act: CondFx::Delete, num: -1 });
                }
            }
            e => self.shows.push(Show::Rule(e)),
        }
    }

    /// `ccChar::DispConditionEffect()` on character `c`: the condition it
    /// shows, and its effect kept, remade or ended
    /// ([`piney_battle::chara::disp_condition_effect`]).
    fn disp_condition(&mut self, c: usize) {
        if c >= self.scene.chars.len() {
            return;
        }
        let ep = self.cond_fx.get(&c).copied();
        let (shown, eye, volume) = (self.cond_fx_shown, self.eye_view, self.data.volume);
        // Through the character's `param` (a sharer's lent its owner's).
        let act = self.scene.lend(c, |ch| piney_battle::chara::disp_condition_effect(ch, ep, shown, eye, volume));
        let num = self.scene.chars[c].condition_num;
        match act {
            CondFx::Keep => return,
            CondFx::Kill | CondFx::Delete => {
                self.cond_fx.remove(&c);
            }
            CondFx::Set | CondFx::Replace => {
                self.cond_fx.insert(c, num);
            }
        }
        self.shows.push(Show::ConditionEffect { who: c, act, num });
    }

    /// The `DispConditionEffect` calls the characters' own frames made
    /// (Kite's, the members', the enemies' condition counts), and the
    /// `ClearConditionEffect`s of the frames (an enemy's
    /// `clearConditionEnemy` as it dies, a felled party character's
    /// `Influence`), shows from `from` on, in order.
    fn disp_conditions_shown(&mut self, from: usize) {
        use piney_battle::{enemy, party::fellow, party::kite};
        let who = |me: usize, w: Who| match w {
            Who::Me => Some(me),
            Who::Char(c) => Some(c),
            Who::Target | Who::Nobody => None,
        };
        #[derive(Clone, serde::Serialize, serde::Deserialize)]
        enum Call {
            /// `DispConditionEffect`; `party` for Kite's and a member's,
            /// which their frames make only while they stand.
            Disp {
                party: bool,
            },
            Clear,
        }
        let calls: Vec<(usize, Call)> = self.shows[from.min(self.shows.len())..]
            .iter()
            .filter_map(|s| match s {
                Show::Kite(k, kite::Out::Rule(Event::DispCondition(w)))
                | Show::Member(k, fellow::Out::Rule(Event::DispCondition(w))) => {
                    who(*k, *w).map(|c| (c, Call::Disp { party: true }))
                }
                Show::Enemy(k, enemy::motion::Call::Rule(enemy::ai::Out::Rule(Event::DispCondition(w)))) => {
                    who(*k, *w).map(|c| (c, Call::Disp { party: false }))
                }
                Show::Enemy(k, enemy::motion::Call::Rule(enemy::ai::Out::ClearConditionEffect)) => {
                    Some((*k, Call::Clear))
                }
                // Influence's ClearConditionEffect from an affect in a
                // frame (Kite or a member felled by a blow there, by poison).
                Show::Kite(k, kite::Out::Rule(Event::ClearConditionEffect(w)))
                | Show::Member(k, fellow::Out::Rule(Event::ClearConditionEffect(w)))
                | Show::Enemy(k, enemy::motion::Call::Rule(enemy::ai::Out::Rule(Event::ClearConditionEffect(w)))) => {
                    who(*k, *w).map(|c| (c, Call::Clear))
                }
                _ => None,
            })
            .collect();
        for (c, call) in calls {
            match call {
                // Shown standing, felled since: the fall's clear ends the
                // effect at once, as in the game, not this late look's fade.
                Call::Disp { party: true } if self.scene.chars[c].cond[cond::DEAD] != 0 => {}
                Call::Disp { .. } => self.disp_condition(c),
                Call::Clear => {
                    if self.cond_fx.remove(&c).is_some() {
                        // deleteConditionEffect, conditionNum -1 (set by the rule).
                        self.shows.push(Show::ConditionEffect { who: c, act: CondFx::Delete, num: -1 });
                    }
                }
            }
        }
    }

    /// `ccSpcChar::ArmsEffect`, `ClearArmsEffect` and `SetArmsEffectColor`
    /// as Kite's and the members' frames called them (shows from `from`
    /// on), in order: each character's weapon trails and points
    /// ([`crate::chara::arms::Arms`]) from its hands as its actor stands posed
    /// now. A character none called draws no trail this frame.
    fn arms_shown(&mut self, from: usize) {
        #[derive(Clone, serde::Serialize, serde::Deserialize)]
        enum Call {
            Effect,
            Clear,
            Colour(i32),
        }
        let t = &self.data.t;
        for a in self.cast.actors.values_mut() {
            if let Some(w) = a.weapon.as_mut() {
                w.strips.clear();
            }
        }
        let calls: Vec<(usize, Call)> = self.shows[from.min(self.shows.len())..]
            .iter()
            .filter_map(|s| match s {
                Show::Kite(k, kite::Out::ArmsEffect) | Show::Member(k, fellow::Out::ArmsEffect) => {
                    Some((*k, Call::Effect))
                }
                Show::Kite(k, kite::Out::ClearArmsEffect) | Show::Member(k, fellow::Out::ClearArmsEffect) => {
                    Some((*k, Call::Clear))
                }
                Show::Kite(k, kite::Out::ArmsEffectColor { sid }) => Some((*k, Call::Colour(*sid))),
                Show::Member(k, fellow::Out::ArmsEffectColor(sid)) => Some((*k, Call::Colour(i32::from(*sid)))),
                _ => None,
            })
            .collect();
        for (who, call) in calls {
            let Some(ch) = self.scene.chars.get(who) else { continue };
            let (job, weapon) = ch.spc().map_or((-1, -1), |p| (p.job, p.equipment[4]));
            let trajectory = ch.spc_char.flags & spc_flag::TRAJECTORY != 0;
            let skill_id = ch.skill_id;
            let Some(a) = self.cast.get_mut(who) else { continue };
            let body = a.ch.body.clone();
            let w = a.weapon.get_or_insert_with(|| {
                let mut w = crate::chara::arms::Arms::default();
                w.equip(&body, job);
                Box::new(w)
            });
            match call {
                Call::Effect => {
                    let root = a.ch.root();
                    let (r, l) = crate::chara::arms::Arms::hands(&body, &a.ch.play, root);
                    let aura = t.equip(i32::from(job), i32::from(weapon)).map_or(-1, |e| e.aura_sw);
                    w.effect(r, l, aura, trajectory, skill_id);
                }
                Call::Clear => w.clear(),
                Call::Colour(sid) => {
                    let stype = t.skill(sid).map_or(0, |s| s.ty);
                    w.set_color(piney_battle::rules::skill::check_type_attribute(stype));
                }
            }
        }
    }

    /// `ccThEvHold` (main 0x001b5040, priority 33), once a frame while an
    /// event's `hold type code` task runs ([`evparty::hold_frame`]: from
    /// the frame after `hold`, the enemies of that type and id held, the
    /// goblins turned to Kite). The event's boss (`bossEntry`, `bossTscb`)
    /// is not kept, so type 7 holds nothing.
    pub fn ev_hold_frame(&mut self, g: &mut piney_data::rand::Gens, hits: &mut Hits, bounds: MapBounds) {
        if self.ev_hold.is_none() {
            return;
        }
        let d = self.data.clone();
        let party = self.party;
        let checks = self.skill_checks();
        let chk = |c: usize| checks.get(c).copied().unwrap_or(0);
        let aff = AffectCtx { party: &party, menu: true, skill_check: &chk, boss: None, volume: self.data.volume };
        let mut ev = Events::new();
        let Some(task) = self.ev_hold.as_mut() else { return };
        let reach = evparty::HoldReach {
            ctrl: &self.ctrl,
            foes: &mut self.foes,
            kite: self.kite,
            boss: evparty::Boss::default(),
        };
        evparty::hold_frame(task, &d.t, &mut self.scene, reach, &aff, &mut g.rand, &mut ev);
        for e in ev {
            self.consequence(g, e, hits, bounds, false);
        }
    }

    /// The registry as the events' party instructions read it: each slot's
    /// `charTbl` row (`ids`, -1 free) and the scene index of the character
    /// built for it, with the party.
    pub fn roster(&self, ids: [i32; 5]) -> Roster {
        let mut r = Roster { ids, party: self.party, ..Roster::default() };
        for (slot, &id) in ids.iter().enumerate() {
            if id >= 0 {
                r.chars[slot] = self.who(id);
            }
        }
        r
    }

    /// An event's party instruction ([`EvParty`]) over the battle's
    /// characters, the area's collision and the player's frame; with the
    /// characters it took off the command lists (`ccDeleteCmnd`).
    pub fn with_ev_party<R>(
        &mut self,
        hits: &mut Hits,
        camera: &mut Camera,
        area: i32,
        roster: &Roster,
        places: EvPlaces,
        f: impl FnOnce(&mut EvParty) -> R,
    ) -> (R, Vec<entry::Out>) {
        let d = self.data.clone();
        let bounds = Self::bounds(area, hits);
        let player = self.centre();
        let annihilated = self.party.annihilated(&self.scene);
        let mut stage = Stage {
            t: &d.t,
            hits,
            camera,
            pad: CamPad::default(),
            cast: &mut self.cast,
            skills: &self.skills,
            area,
            bounds,
            player,
            kite: self.kite,
            map2d: Vec::new(),
            map2d_info: [0; 3],
            event_area: false,
            annihilated,
            shows: &mut self.shows,
            enter: false,
            retarget: Vec::new(),
            kite_act: 0,
            traps: Vec::new(),
            town: self.town_nav.as_ref().map(stage::TownNavData::nav),
            spcs: None,
            tricks: chat::condition_skills(&self.data.t, &self.foes, self.scene.chars.len()),
            chats: Vec::new(),
            manual: self.crew.manual_chars(),
            item_uses: &mut self.member_items,
            party: self.party,
            parody: self.parody,
            tint: self.tint,
            rules: None,
        };
        let EvPlaces { positions, town_marker, npc_pos } = places;
        let mut out = Vec::new();
        let mut p = EvParty {
            scene: &mut self.scene,
            crew: &mut self.crew,
            roster,
            ctrl: &self.ctrl,
            foes: &mut self.foes,
            world: &mut stage,
            area,
            positions,
            town_marker,
            npc_pos,
            out: &mut out,
            volume: self.data.volume,
        };
        let r = f(&mut p);
        (r, out)
    }

    /// A decision of the party AI made outside the frames (the CHAT
    /// menu's orders): `f` on a [`party::ai::Ctx`] whose runtime is the
    /// field.
    pub fn with_ai<R>(
        &mut self,
        fx: &mut OutsideCx,
        scene: &crate::area::Scene,
        save: &mut SaveData,
        in_battle: i32,
        spc: &SpcThread,
        f: impl FnOnce(&mut party::ai::Ctx) -> R,
    ) -> R {
        let (g, hits, camera) = (&mut *fx.g, &mut *fx.hits, &mut *fx.camera);
        let d = self.data.clone();
        let t = &d.t;
        let area = scene.area;
        let bounds = Self::bounds(area, hits);
        let player = self.centre();
        let game = party::ai::Game {
            in_battle,
            area,
            field: scene.dungeon,
            menu_type: -1,
            spc_battle_condition: spc.battle_condition,
            party_strategy: spc.party_strategy,
            player: self.kite,
            field_24: scene.field,
            ..party::ai::Game::default()
        };
        let ents = self.ctrl.list(entry::Kind::Enemy);
        let annihilated = self.party.annihilated(&self.scene);
        let mut stage = Stage {
            t,
            hits,
            camera,
            pad: CamPad::default(),
            cast: &mut self.cast,
            skills: &self.skills,
            area,
            bounds,
            player,
            kite: self.kite,
            map2d: Vec::new(),
            map2d_info: [0; 3],
            event_area: false,
            annihilated,
            shows: &mut self.shows,
            enter: false,
            retarget: Vec::new(),
            kite_act: 0,
            traps: Vec::new(),
            town: self.town_nav.as_ref().map(stage::TownNavData::nav),
            spcs: None,
            tricks: chat::condition_skills(&self.data.t, &self.foes, self.scene.chars.len()),
            chats: Vec::new(),
            manual: self.crew.manual_chars(),
            item_uses: &mut self.member_items,
            party: self.party,
            parody: self.parody,
            tint: self.tint,
            rules: None,
        };
        let mut ctx = party::ai::Ctx {
            t,
            scene: &mut self.scene,
            party: &self.party,
            save,
            crew: &mut self.crew,
            game: &game,
            ents: &ents,
            rng: &mut g.rand,
            rt: &mut stage,
        };
        f(&mut ctx)
    }

    /// A party character's `ccSpcChar` members through `f` (piney-world's
    /// [`crate::chara::ai::SpcRef`]: `ManualModeAI`, `SetRemoteCmd` ...), written
    /// back.
    pub fn with_spc<R>(
        &mut self,
        who: usize,
        hits: &mut Hits,
        f: impl FnOnce(&mut crate::chara::ai::SpcRef, &mut Hits) -> R,
    ) -> R {
        let td = self.cast.get(who).is_none_or(|a| a.trans_dist);
        let mut r = spc::SpcRec::read(&self.scene, &self.crew, who, self.kite, td);
        let out = f(&mut r.spc_ref(), hits);
        let t = r.write(&mut self.scene, &mut self.crew);
        if let Some(a) = self.cast.get_mut(who) {
            a.trans_dist = t;
        }
        if who != self.kite.unwrap_or(usize::MAX) {
            fellow::sync_in(&self.scene, &mut self.crew, who);
        }
        out
    }

    /// Kite's `ccUseItemRequest(cp, tp, code, arg)` by its rules
    /// (`piney_battle::rules::item`): the steps of the use, the scene already
    /// changed by it. `grunties` are the grown ones in the server's pens.
    pub fn use_item(
        &mut self,
        g: &mut piney_data::rand::Gens,
        (cp, tp): (usize, usize),
        (code, arg): (i32, i32),
        parody: bool,
        grunties: [Option<i32>; 3],
    ) -> Vec<piney_battle::rules::item::Step> {
        let t = &self.data.t;
        let env = item_env(self.kite, self.party, parody, &self.crew, &self.skills.borrow(), cp);
        let mut env = piney_battle::rules::item::ItemEnv { grunties, ..env };
        let mut cx = ItemCx { t, scene: &mut self.scene, env: &mut env, rng: &mut g.rand };
        piney_battle::rules::item::use_item_request(&mut cx, cp, tp, code, arg)
    }

    /// An item's skill (`ccItemSkillRequest` and its variants, as
    /// `ccUseItemRequest` made it) started: the caster's normal attack
    /// ended, the run added with the item's amount, `effSkillStart`.
    pub fn item_skill(&mut self, cp: usize, tp: usize, k: &piney_battle::rules::item::ItemSkill) {
        let t = &self.data.t;
        if self.skills.borrow_mut().add_item(t, &self.scene, cp, tp, k).is_some() {
            stage::skill_shows(&mut self.shows, cp, Some(tp), k.sid, k.request.as_ref());
        }
    }

    /// `ccSkillRequest(plw, target, sid)` from the menus and the action
    /// button (stype 0).
    pub fn skill_request(&mut self, g: &mut piney_data::rand::Gens, me: usize, target: Option<usize>, sid: i32) {
        let t = &self.data.t;
        let (_, req) =
            self.skills.borrow_mut().request(t, &mut self.scene, SkillCall::own(me, target, sid), &mut g.rand);
        stage::skill_shows(&mut self.shows, me, target, sid, req.as_ref());
    }

    /// `EntryAffect` from outside the frame (the menus, the scripts), with
    /// the lines it raised run on the members at once: the game's runs
    /// `Influence`, and so `ccAI::Greeting`, inside the call. Left queued
    /// while a menu slept the tasks, a member's greeting (14) landed after
    /// the menu's talk-off (0), and its `talkFlag` stayed set: the member
    /// stood, silent, deaf to orders, for good.
    pub fn affect_now(
        &mut self,
        fx: &mut OutsideCx,
        on: usize,
        a: affect::Affect,
        bounds: MapBounds,
        save: &mut piney_data::save::SaveData,
        ents: &[usize],
    ) {
        self.entry_affect_with(fx, on, a, bounds);
        let d = self.data.clone();
        let party = self.party;
        self.drain_chats(fx.g, &d.t, save, &party, ents);
    }

    /// `EntryAffect(on, by, kind, p0, p1, p2)`, with what it leads to; a
    /// boss's `Affect` reaches camera.cpp (`camera`).
    pub fn entry_affect_with(&mut self, fx: &mut OutsideCx, on: usize, a: affect::Affect, bounds: MapBounds) {
        let (g, hits, camera) = (&mut *fx.g, &mut *fx.hits, &mut *fx.camera);
        let d = self.data.clone();
        let party = self.party;
        let checks = self.skill_checks();
        let chk = |c: usize| checks.get(c).copied().unwrap_or(0);
        // bossAffectFunc runs the fight's boss's Affect inside EntryAffect
        // (QUA gcmn 0x0047f2e0), with the fight's ccRand.
        let clips = self.boss.as_ref().filter(|r| !r.exit).map(|r| r.clips.clone());
        let clip = |name: &str| clips.as_ref().and_then(|c| c.get(name).copied());
        let cc = RefCell::new(std::mem::take(&mut g.cc));
        let cams = boss::take_cams(camera);
        let benv = clips.is_some().then(|| piney_battle::boss::BossEnv {
            t: &d.t,
            clips: &clip,
            env: &self.env,
            game_over: false,
            cc: &cc,
            cams: &cams,
        });
        let aff = AffectCtx { party: &party, menu: true, skill_check: &chk, boss: benv.as_ref(), volume: d.volume };
        let mut ev = Events::new();
        affect::entry_affect(&d.t, &mut self.scene, &aff, on, a, &mut g.rand, &mut ev);
        boss::put_cams(camera, cams);
        g.cc = cc.into_inner();
        for e in ev {
            self.consequence(g, e, hits, bounds, false);
        }
    }

    /// `DataDrainMenu`'s rules after its movie (gcmn 0x00533010-0x00533470)
    /// on Kite's target `tp` with skill `sid`: the infection into `save`,
    /// the drops, and `ccDeleteCmnd` on a target that is not a boss
    /// ([`piney_battle::rules::drain::drain`]). A boss's `EntryAffect(21)` is the
    /// menu's own request, before the movie.
    pub fn data_drain(
        &mut self,
        g: &mut piney_data::rand::Gens,
        tp: usize,
        sid: i32,
        save: &mut piney_data::save::SaveData,
    ) -> piney_battle::rules::drain::Drain {
        let Some(k) = self.kite else { return piney_battle::rules::drain::Drain::default() };
        let d = piney_battle::rules::drain::drain(&self.data.t, &self.scene, save, k, tp, sid, &mut g.rand);
        if d.remove_target {
            fellow::delete_cmnd(&mut self.scene, tp);
        }
        d
    }

    /// Data Drain's side effect on the party (step 10,
    /// [`piney_battle::rules::drain::side_effect`]), and what it starts
    /// ([`Show::DrainSide`], in the game's order).
    pub fn drain_side_effect(
        &mut self,
        g: &mut piney_data::rand::Gens,
        save: &mut piney_data::save::SaveData,
    ) -> piney_battle::rules::drain::SideEffect {
        let Some(k) = self.kite else { return piney_battle::rules::drain::SideEffect::default() };
        let party = self.party;
        let s = match self.force_side_draws.take() {
            Some(first) => {
                let mut rng = Primed { first: first.into_iter(), rest: &mut g.rand };
                piney_battle::rules::drain::side_effect(&self.data.t, &mut self.scene, &party, k, save, &mut rng)
            }
            None => {
                piney_battle::rules::drain::side_effect(&self.data.t, &mut self.scene, &party, k, save, &mut g.rand)
            }
        };
        self.shows.extend(s.starts.iter().map(|&st| Show::DrainSide(st)));
        s
    }

    /// `ccChar::LevelDown(plw)` (gcmn 0x0056d640): Data Drain's lost level,
    /// then its LEVEL DOWN over Kite ([`Show::DrainLevelDown`]).
    pub fn kite_level_down(&mut self) {
        if let Some(k) = self.kite {
            piney_battle::chara::level_down(&self.data.t, &mut self.scene.chars[k]);
            self.shows.push(Show::DrainLevelDown(k));
        }
    }

    /// Kite once `ccSPC::Reboot` built him.
    pub fn kite_ref(&self) -> Option<KiteRef<'_>> {
        self.member_ref(self.kite?)
    }

    /// The same of any of the party's.
    pub fn member_ref(&self, who: usize) -> Option<KiteRef<'_>> {
        Some(KiteRef {
            who,
            ch: self.scene.chars.get(who)?,
            spc: self.crew.spc.get(&who)?,
            actor: self.cast.get(who),
            listed: self.scene.listed(who),
        })
    }

    /// The characters on the command lists that are the enemies of the
    /// entry control (for the HUD and the targeting): scene indices.
    pub fn enemies(&self) -> Vec<usize> {
        let mut v = self.ctrl.list(entry::Kind::Enemy);
        v.extend(self.boss_char().filter(|&b| self.scene.listed(b)));
        v
    }

    /// Whether `who` is dead (`condition.dead`).
    pub fn dead(&self, who: usize) -> bool {
        self.scene.chars.get(who).is_some_and(|c| c.cond[cond::DEAD] != 0)
    }

    /// The number of `who`'s live condition effect (`ccChar` +0x2c), if any.
    pub fn condition_effect(&self, who: usize) -> Option<i32> {
        self.cond_fx.get(&who).copied()
    }

    /// The animation slot helper for the draw.
    pub fn slot() -> AnmSlot {
        AnmSlot::Main
    }
}

/// What an affect on Kite or a member does beyond its record, where the
/// game does it inside `Influence` / `ccFellow::Influence` (gcmn 0x0059ac50,
/// 0x0041bdb0): `ccSkillRequest(ch, 0, 0)`, the body in or out of the
/// collision, the bus's "down" (`ccAISysMsgSendP(0x1000c, ...)`) and "up"
/// (`ccAISysMsgDeleteDelay(0x1000d, id, id)`), the talk ended.
struct RuleParts<'a> {
    t: &'a Tables,
    scene: &'a mut Scene,
    crew: &'a mut Crew,
    skills: &'a RefCell<Skills>,
    hits: &'a mut Hits,
    kite: Option<usize>,
    rand: &'a mut Rand,
}

impl RuleParts<'_> {
    /// Whether `e` is one of these ([`RuleParts::apply`]).
    fn takes(e: &Event) -> bool {
        matches!(
            e,
            Event::CancelAttack(Who::Char(_))
                | Event::HitEnable(Who::Char(_))
                | Event::HitDisable(Who::Char(_))
                | Event::SysMsgDown { on: Who::Char(_), .. }
                | Event::SysMsgUp { .. }
                | Event::TalkOff(Who::Char(_))
        )
    }

    /// `e` carried out; false when it is not one of these.
    fn apply(&mut self, e: &Event) -> bool {
        match *e {
            Event::CancelAttack(Who::Char(c)) => {
                self.skills.borrow_mut().request(self.t, self.scene, SkillCall::own(c, None, 0), self.rand);
            }
            Event::HitEnable(Who::Char(c)) | Event::HitDisable(Who::Char(c)) => {
                let on = matches!(e, Event::HitEnable(_));
                let s = self.crew.spc.entry(c).or_default();
                let mut b = spc::to_body(c, self.kite, &s.body_hit);
                self.hits.set_hit_sw(&mut b, on);
                s.body_hit.sw = b.sw;
            }
            Event::SysMsgDown { on: Who::Char(c), id } => {
                self.crew.send(SysMsg::new(0x1000c, id as u16, 0xffff).carrying(-1, Some(c)), 30);
            }
            Event::SysMsgUp { id, .. } => {
                self.crew.sys.delete_delay(0x1000d, id as u16, id as u16);
            }
            Event::TalkOff(Who::Char(c)) => {
                if let Some(a) = self.crew.ais.get_mut(&c) {
                    a.talk_flag = false;
                }
            }
            _ => return false,
        }
        true
    }
}

/// Given draws first, then the generator's ([`Combat::force_side_draws`]).
struct Primed<'a> {
    first: std::array::IntoIter<i32, 2>,
    rest: &'a mut Rand,
}

impl Rng for Primed<'_> {
    fn rand(&mut self) -> i32 {
        self.first.next().unwrap_or_else(|| self.rest.rand())
    }
}
