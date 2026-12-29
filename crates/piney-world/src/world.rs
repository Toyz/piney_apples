//! The World outside the towns: a field (area 1) and its dungeon (area 2), as
//! `ccSetupGameCtrl` (main 0x00168960) sets them up - the fade, the file
//! lists, the tasks, `WORLD_MAN::GO(1)`, the start positions,
//! `rebootSpcManager`, the fade in - and the field's tasks run them. Each
//! frame: `ccThGameCtrl` ([`talk::Targeting::frame`]), the event camera,
//! `cameraMain`, the battle's tasks ([`crate::combat`]) over the field's
//! collision, then the draw. The town is [`crate::World`]; each change of
//! scene ends one and makes the other (docs/engine/field-walk.md).

use std::sync::Arc;

use piney_battle::enemy::entry::EventRegistry;
use piney_battle::party::ai::SysMsg;
use piney_battle::rules::affect::Affect;
use piney_data::archive::Archive;
use piney_data::iso::Iso;
use piney_data::save::offset;
use piney_data::store::Table;
use piney_data::volume::Revision;
use piney_desktop::SaveState;
use piney_desktop::assets::SceneFile;
use piney_desktop::draw::anm::Ctx;
use piney_desktop::draw::view::View;
use piney_input::Pad;
use piney_render::Frame;

use crate::area::SceneTarget;
use crate::area::{AreaMap, Corruption, Disp, EnterCx, Exit, Scene, WorldMan, kind};
use crate::camera::{CamPad, Camera, Scheme};
use crate::carry::Carry;
use crate::chara::body::{Body, BodyLook, TRALL};
use crate::chara::kite::Kite as KiteModel;
use crate::combat::cast::load_looks;
use crate::combat::{self, Arrival, BattleData, Combat, KiteBody, Look, MemberSpawn, OutsideCx, Show};
use crate::dungeon::DungeonArea;
use crate::ee::{self, F, ONE, V4};
use crate::event::talk;
use crate::eye::Eye;
use crate::field::area::FieldArea;
use crate::field::def::FieldDef;
use crate::hit::Hits;
use crate::sprite::{EffSprite, EffState};
use crate::systems::npcs::{Npc, NpcCast, Npcs};
use crate::systems::{Carried, MapEvent, Signal};
use crate::town::AnimDraw;
use crate::{FADE_FRAMES, FRAME_RATE, HOLD_FRAMES, Phase, draw};

pub mod cast;
mod char_id;
mod deeds;
mod encounters;
mod harm;
mod healing;
mod lights;
pub mod people;
mod ranch;
mod ride;
pub mod stood;
mod walkers;

pub use char_id::CharId;
pub use deeds::Joined;
pub(crate) use encounters::units;
pub use lights::CastLights;

/// The event's `entry[16]` and `entryMc[16]` (`eventMng` +0x80, +0x100).
pub type EventEntries = ([[i16; 4]; 16], [[i16; 4]; 16]);

/// What `ccRegisterEventMng(0)` reads for its enemy rows in `scene`
/// (`piney_battle::enemy::entry::EventRegistry`): `game.field`,
/// `ccRegisterDifficultyEnemy`'s list and rank, the event's entries.
fn event_registry(
    volume: piney_data::volume::Volume,
    wm: &WorldMan,
    scene: &Scene,
    entries: Option<&EventEntries>,
    ruled: Option<Vec<i32>>,
) -> EventRegistry {
    let d = wm.difficulty_in(scene.area, scene.server, scene.field, scene.dungeon, scene.floor);
    let (en, mc) = entries.map_or_else(Default::default, |(en, mc)| (en.to_vec(), mc.to_vec()));
    EventRegistry {
        field: scene.field,
        difficulty: piney_battle::enemy::entry::difficulty(volume, &d),
        entries: en,
        entries_mc: mc,
        ruled,
    }
}

impl Carry {
    /// The scene and the words are the next place's now, some of them set only
    /// once the last World was left ([`World::leave`]): what the rules have
    /// done to that place ends if this is another.
    pub fn rules_leave(&mut self, rules: &mut piney_rules::Book) {
        if !self.rule_away && self.rule_place.is_some() && self.rule_place != place(&self.scene, &self.world_man) {
            rules.nowhere();
            self.rule_away = true;
            self.rule_made = None;
        }
    }
}

/// Where `scene` is, as the rules are told it.
fn place(s: &Scene, wm: &WorldMan) -> Option<piney_rules::hook::Place> {
    use piney_rules::hook::{AreaKey, Place};
    let area = AreaKey { server: s.server, words: wm.words, field: s.field };
    match s.area {
        kind::TOWN => Some(Place::Town { server: s.server, town: s.town }),
        kind::FIELD => Some(Place::Field { area }),
        kind::DUNGEON => Some(Place::Floor { area, dungeon: s.dungeon, floor: s.floor }),
        _ => None,
    }
}

/// `ccRegisterEventMng(0)`'s party and NPC part (INF main 0x001b6d70):
/// each party entry's registry slot and boot param (`ccSPC::EntrySpc`),
/// `regist` (`registNpcNum`) with `ccSpcManager.registryNum` added (INF
/// main 0x001b6fd4), and with a Root Town's `pool` the walking PCs
/// `ccRegisterRandomNpc(registNpcNum)` draws from `cc` (`eventMng` +0x20).
pub fn register_event_npcs(
    spcs: &mut crate::chara::party::Spcs,
    regist: &mut i32,
    entries: &[[i16; 4]; 16],
    cc: &mut piney_battle::rand::Genrand,
    pool: Option<crate::town::pc::Pool>,
) -> Option<[i16; 16]> {
    for e in entries.iter().filter(|e| entry_bit(e) & 7 != 0) {
        let i = spcs.entry_spc(i32::from(e[1]));
        if i >= 0 {
            spcs.registry[i as usize].boot_param = i32::from(e[3]);
        }
    }
    *regist += spcs.registry_num;
    pool.map(|pool| crate::town::pc::register_random_npc(cc, *regist, &pool))
}

/// An entry's `1 << type` (`sllv`), 0 for a free slot.
fn entry_bit(e: &[i16; 4]) -> u32 {
    if e[0] == -1 { 0 } else { 1u32.wrapping_shl(e[0] as u32) }
}

/// The rows `registry` registers and marks existing (`enemyTbl`'s
/// `entry.exist`, their drained forms too), whose files
/// `ccEntryCtrl::initEntryCCS` loads.
fn registered(data: &BattleData, registry: &EventRegistry) -> Vec<i32> {
    let mut reg = piney_battle::enemy::entry::Register::default();
    reg.register_event_mng(&data.t, &data.st, registry);
    reg.existing().collect()
}

/// What a frame asks of the rest of the game.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Request {
    /// What the town's set-up asks too: the sound fade, sounds off, the
    /// sequence bank, the BGM, the soft reset, the arrival's effect.
    Game(crate::Request),
    /// `ccGame::ChangeRequest(6, 7)` after a change of scene
    /// ([`World::scene`]): `ccSetupGameCtrl` again.
    ChangeScene,
    /// `ccSetupGameCtrl`'s `ccSndSQLoad` for the area (0x00168fac: 3 a
    /// field, 5 a story map's event bank, 4 a dungeon; nothing unless the
    /// scene changed or, in a dungeon, a special room), which the sound's
    /// own choice (`piney_sound::setup_context`) decides from the scene and
    /// `WORLD_MAN`.
    SqLoad,
    /// `ccSnd.gameStart = 1` (0x001694ec), before the fade in.
    GameStart,
    /// A story map's scene: the menus banned or back, or its message.
    Story(crate::story_map::StoryRequest),
}

/// What the HUD projects of a battle character ([`World::hud_geometry`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct HudGeometry {
    /// `ccCalcTagPosChar(c, p, (0, 0, z), 0)`: the target cursor's point,
    /// when it passes ([`World::cursor_height`] of the height up).
    pub tag: Option<(i32, i32)>,
    /// The life bar ([`crate::chara::char::life_bar_pos`]): 1 on screen, 2
    /// off it, 0 behind the camera; and its point.
    pub bar_res: i32,
    pub bar: (i32, i32),
    /// Japan's Vol. 1: the points 120 and 200 up on the screen, the protect
    /// break's mark's and `SetProtect`'s.
    pub marks: [Option<(i32, i32)>; 2],
    /// The off-screen arrow: `(256 - 384 sin d, 256 - 384 cos d)`, `d` the
    /// heading from Kite less the camera's.
    pub arrow: (i32, i32),
    /// `ccCheckCameraDeg(pos, 0x1400)`.
    pub in_view: bool,
    /// `cmndDist` as the last `ccSortCmnd` left it.
    pub dist: F,
}

/// The field game outside the towns.
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct World {
    /// The disc's volume: whose tables the field reads.
    pub(crate) volume: piney_data::volume::Volume,
    /// What outlives the scene ([`Carry`]): the save and main's and gcmn's
    /// memory, `ccGame`'s scene, `WORLD_MAN` with the maps it keeps, the
    /// party, `StartPos`, `gtHackFlag`, the blur statics; the area played
    /// is `area`.
    pub(crate) carry: Carry,
    pub(crate) area: crate::area::map::Area,
    pub(crate) kite: KiteModel,
    pub(crate) camera: Camera,
    pub(crate) phase: Phase,
    pub(crate) requests: Vec<Request>,
    pub(crate) targeting: talk::Targeting,
    pub(crate) talks: Vec<talk::TalkRequest>,
    pub(crate) menu_view: talk::MenuView,
    /// `CheckMenuType() != -1` once this frame's menu task has run.
    pub(crate) menu_open: bool,
    pub(crate) asleep: bool,
    /// The light group before the last awake frame's tasks ran (its
    /// party's draws, and what its other draws saw of the lights the later
    /// tasks moved); None before the first.
    pub(crate) lights_before: Option<lights::LightSources>,
    #[serde(with = "piney_data::keyed::archive")]
    pub(crate) archive: Arc<Archive>,
    /// The fights: Kite, the party members `rebootSpcManager` built, the
    /// entry control's enemies and portals (piney-battle's scene).
    pub(crate) combat: Combat,
    /// The event's entries `ccEntryEventMng` places when the entry control
    /// starts: `entry_mc`, `entry`, and the event positions.
    pub(crate) event_entries: (Vec<[i16; 4]>, Vec<[i16; 4]>, Vec<piney_battle::enemy::entry::EvPos>),
    /// `compulsionGameOver` (main 0x00378c74): a game over forced from
    /// outside the battle (a Data Drain gone wrong, a key item lost).
    pub compulsion_game_over: bool,
    /// `ccThGameCtrl`'s step of the game over this frame (taken by the
    /// runtime, which runs `ccThGameOver`).
    pub(crate) game_over_step: Option<talk::OverStep>,
    /// `ccMenuCtrl::CheckMenuType()` as the field's menus showed it.
    pub(crate) menu_type: i32,
    /// `scFadeDef`'s elements as the frame starts ([`World::set_fades`]).
    pub(crate) fades: [piney_battle::boss::FadeView; 4],
    /// `ccSys.count`.
    pub(crate) count: u32,
    /// `ccThGameCtrl` already run this frame ([`World::step_game_ctrl`]).
    pub(crate) ctrl_done: bool,
    /// The field's effects (piney-effect, installed by the runtime above).
    /// A state on disk holds them where the runtime does ([`FieldFx::as_any`]):
    /// the world reads back with none, and the runtime puts its own in.
    #[serde(skip, default = "no_fx")]
    pub(crate) fx: Box<dyn FieldFx>,
    /// The sounds and flashes a field's weather asked for since the
    /// runtime last took them ([`World::take_ambient_calls`]).
    pub(crate) ambient_calls: Vec<MapEvent>,
    /// `spcConditionEffectFlag` (main 0x00378ce4): the condition tints
    /// pulse. `ccThSpc`'s start turns it on (`ccSpcConditionEffectON`);
    /// `menu_ban`, the spring's hold and the events' `condition_fx_off`
    /// turn it off, `menu_clear`, the spring's release and
    /// `condition_fx_on` on again.
    pub(crate) condition_fx: bool,
    /// `eventMng.status`: an event's instruction list is running.
    event_running: bool,
    /// `ccThGameCtrl` set `ccMenu.plAttack` (the action button's attack)
    /// since the menus last looked.
    pub(crate) pl_attack_set: bool,
    /// `eventMng.target[]` (type, code): characters whose talk goes to the
    /// event ([`World::set_event_targets`]).
    pub(crate) event_targets: Vec<(i16, i16)>,
    /// `charTbl`'s names and files (DEMO.PRG), by row.
    pub(crate) char_names: Vec<Vec<u8>>,
    pub(crate) char_files: Vec<String>,
    /// Held on the set-up's last black frame while the event passes run.
    pub(crate) loading: bool,
    /// Whether `rebootSpcManager` has run.
    pub(crate) rebooted: bool,
    /// The event's `entry[16]` and `entryMc[16]` as `ccRegisterEventMng(0)`
    /// read them (the set-up's first pass), None with no event.
    pub(crate) registry_entries: Option<Box<EventEntries>>,
    /// Not the game's: the rows a rule has the portals here draw from.
    ruled_foes: Option<Vec<i32>>,
    /// `ccRegisterRandomNpc`'s walking PCs by slot as the last
    /// `ccRegisterEventMng(0)` in a Root Town drew them (`eventMng` +0x20),
    /// for `ccEntryEventMng` to place.
    pub(crate) random_npcs: Option<[i16; 16]>,
    /// From Mutation on, `ccSnd` +0x139: the skill words silent while a
    /// Grunty is out (set by its flute, cleared as the ride ends; a new
    /// scene's `ccFileListLoad` clears it too, which a new field world is).
    pub(crate) voices_off: bool,
    /// `SetPathFindingMap` due before the next battle frame (`ccThSpc`'s
    /// start; `DUNGEON::Draw` after a room change).
    pub(crate) path_map: bool,
    /// The story map's message closed this frame, for its scene.
    pub(crate) story_message_closed: bool,
    /// The area `WORLD_MAN::GO` built this scene for (`ccGame.area` at the
    /// set-up; a later ChangeArea writes ccGame, not what was built).
    built: i32,
    pub(crate) gate_stream: GateStream,
    /// Who stands here and how they run ([`cast::Cast`]).
    pub(crate) cast: cast::Lineup,
    /// `ccMenu.interNoiz = 2` asked by the Administrator since the last
    /// take ([`World::take_noise`]).
    pub(crate) noise: bool,
    /// `ccSys+0x358` at the set-up's `ccInitRand` ([`crate::Arrival`]).
    pub(crate) rand_count: u32,
    /// Not the game's: the eye all is seen by in the camera's place while one
    /// is open, and whether what is solid is shown ([`crate::eye`]).
    #[serde(skip)]
    eye: Option<Eye>,
    #[serde(skip)]
    solids: bool,
}

/// Kite as the world reads him ([`World::kite`]).
#[derive(Clone, Copy)]
pub enum Kite<'a> {
    /// Before `ccSPC::Reboot` builds him: where he will start.
    Starting { pos: V4, dirc: V4 },
    /// The battle's `ccPlayer`.
    Built(combat::KiteRef<'a>),
}

impl<'a> Kite<'a> {
    /// The battle's Kite once built, else where he will start.
    fn of(combat: &'a Combat, (pos, dirc): (V4, V4)) -> Self {
        match combat.kite_ref() {
            Some(k) => Kite::Built(k),
            None => Kite::Starting { pos, dirc },
        }
    }

    /// Where he stands (`plw +0x40`).
    pub fn pos(&self) -> V4 {
        match self {
            Kite::Starting { pos, .. } => *pos,
            Kite::Built(k) => k.ch.pos,
        }
    }

    /// His heading.
    pub fn dirc(&self) -> V4 {
        match self {
            Kite::Starting { dirc, .. } => *dirc,
            Kite::Built(k) => k.spc.dirc,
        }
    }

    /// The battle's character, once built.
    pub fn built(self) -> Option<combat::KiteRef<'a>> {
        match self {
            Kite::Built(k) => Some(k),
            Kite::Starting { .. } => None,
        }
    }
}

/// `ccSetupGameCtrl`'s stream 107 with `setupMode` set
/// (`ccThExecuteStream`, `ccRequestLoadStreamGateHack`): the set-up waits
/// for it before it builds the party.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) enum GateStream {
    #[default]
    Idle,
    /// Asked of the host ([`World::take_gate_stream`]).
    Asked,
    Playing,
    Done,
}

/// What the host plays for [`World::take_gate_stream`]:
/// `ccRequestLoadStreamGateHack(107, game.town, game.field)`, in the crisis
/// or not (`saveData` +0x6772).
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct GateHackStream {
    pub town: i32,
    pub field: i32,
    pub crisis: bool,
}

/// What a Root Town's set-up has made of its World.
pub(crate) struct TownParts {
    pub area: crate::area::map::Area,
    pub kite: KiteModel,
    pub camera: Camera,
    pub combat: Combat,
    pub archive: Arc<Archive>,
    pub char_names: Vec<Vec<u8>>,
    pub char_files: Vec<String>,
    pub requests: Vec<Request>,
}

impl World {
    /// The core a Root Town's set-up makes (`ccSetupGameCtrl` for area 0,
    /// `WORLD_MAN::GO(0)`): the town's world holds it while it joins this
    /// one (the one-world relay); a town has no `WORLD_MAN` words, no kept
    /// dungeons and no field effects.
    pub(crate) fn town_core(volume: piney_data::volume::Volume, mut carry: Carry, parts: TownParts) -> World {
        let TownParts { area, kite, camera, combat, archive, char_names, char_files, requests } = parts;
        // ccInitRand with no frames counted yet ([`World::init_rand`]).
        carry.state.main.gens.init_rand(0);
        let built = carry.scene.area;
        World {
            volume,
            carry,
            area,
            kite,
            camera,
            phase: Phase::FadeOut(0),
            requests,
            targeting: talk::Targeting::default(),
            talks: Vec::new(),
            menu_view: talk::MenuView::default(),
            menu_open: false,
            asleep: false,
            lights_before: None,
            archive,
            combat,
            event_entries: Default::default(),
            compulsion_game_over: false,
            game_over_step: None,
            menu_type: -1,
            fades: Default::default(),
            count: 0,
            ctrl_done: false,
            fx: Box::new(combat::NoFx),
            ambient_calls: Vec::new(),
            condition_fx: true,
            event_running: false,
            pl_attack_set: false,
            event_targets: Vec::new(),
            char_names,
            char_files,
            loading: false,
            rebooted: false,
            registry_entries: None,
            ruled_foes: None,
            random_npcs: None,
            voices_off: false,
            path_map: false,
            story_message_closed: false,
            built,
            gate_stream: GateStream::Idle,
            cast: cast::Lineup::Battle(Box::default()),
            noise: false,
            rand_count: 0,
            eye: None,
            solids: false,
        }
    }

    /// `StartPos` as this scene's set-up left it: the leader's place and
    /// his facing (z).
    pub fn start(&self) -> (V4, V4) {
        self.carry.gcmn.start_pos.lead()
    }

    /// `ccSetupGameCtrl` for the carry's scene (area 0: a Root Town; 1: a
    /// field of its `WORLD_MAN`'s words; 2: its dungeon), reading the area
    /// and Kite from the disc, the area's map with it. The World holds what
    /// the carry holds until [`World::leave`]; a set-up that fails hands the
    /// carry back (less the area `WORLD_MAN` kept). `at.faded`: the scene
    /// that asked for it has already faded out (its own tasks ran under the
    /// fade), so the set-up starts with the frames held black; `at.frames`
    /// gives `ccInitRand` its count.
    pub fn enter(
        iso: &mut Iso,
        archive: Arc<Archive>,
        mut carry: Carry,
        at: crate::Arrival,
    ) -> Result<World, (piney_data::Error, Box<Carry>)> {
        let made = World::set_up(iso, archive, &mut carry, at);
        let mut w = match made {
            Ok(w) => w,
            Err(e) => return Err((e, Box::new(carry))),
        };
        // ccFileExistCheck (INF main 0x001640f0): a file the last scene's
        // list held too stays resident, with what the game wrote into it.
        if let Some(r) = w.carry.resident.area.take()
            && w.area.core().file.stem == r.stem
        {
            w.area.core_mut().written = r.written;
        }
        Ok(w)
    }

    /// The set-up itself (see [`World::enter`]) on the carry, which the
    /// World holds once it is made: a set-up that fails leaves it, less
    /// the maps `WORLD_MAN` kept.
    fn set_up(
        iso: &mut Iso,
        archive: Arc<Archive>,
        carry: &mut Carry,
        at: crate::Arrival,
    ) -> piney_data::Result<World> {
        // ccThFieldDisp's delete as the last scene ended (INF main
        // 0x001a440c): WORLD_MAN::Quit, game.area already this scene's.
        // Then GO(0) clears every dungeon's entryFlag (0x001a03b8), GO(1)
        // too (0x001a0548).
        let scene = carry.scene;
        carry.quit_maps();
        // ccStartThEvent's ccEvent::Init: the event camera's task ended.
        carry.event_cam = carry.event_cam.next_area();
        if matches!(scene.area, kind::TOWN | kind::FIELD) {
            carry.world_man.entry_flag = [false; 3];
        }
        // WORLD_MAN::GO(0) (main 0x0019f8e0): a Root Town, its ccInitRand
        // after the fade and hold as every area's, the registry and party
        // the last area left.
        if scene.area == kind::TOWN {
            let mut w = World::town(iso, archive, carry)?;
            w.init_rand(at.rand_count());
            w.carry.gcmn.spcs.th_spc_delete();
            if at.faded {
                w.skip_fade_out();
            }
            return Ok(w);
        }
        let volume = iso.volume()?;
        let (char_names, char_files): (Vec<Vec<u8>>, Vec<String>) = crate::load_char_tbl(iso)?.into_iter().unzip();
        if carry.state.save.u8(offset::NEW_GAME_FLAG) as i8 != 1 {
            carry.state.save.set_u8(offset::NEW_GAME_FLAG, 1);
        }
        // GO(1) (MUT main 0x001b546c): eventAreaNumber = game.field and its
        // row, whose model picks the story map. A dungeon's way out
        // (ChangeArea(1, 9) from area 47) keeps the area's WORLD_MAN, so
        // the field's own number and row come in here.
        let area_tables = piney_data::area::AreaTables::of(volume);
        let flags = piney_data::area::AreaFlags::of(area_tables, &carry.state.save);
        let mut world_man = match scene.area {
            kind::FIELD => carry.world_man.with_event_number(area_tables, scene.field, flags),
            _ => carry.world_man.in_dungeon(area_tables, scene.field, flags),
        };
        // WORLD_MAN::GO's defSE by the field type (a story map's too).
        let def_se = FieldDef::of(world_man.field_type).map_or(0xc000, |d| d.def_se);
        // ccInitRand, after the set-up's fade and hold: ccRand anew from
        // the frames since power-on, and ccRandS moved on as far. A story
        // map's constructor (EVENTAREAB8's rocks) draws from it first.
        let rand_count = at.rand_count();
        carry.state.main.gens.init_rand(rand_count);
        let story = if scene.area == kind::FIELD {
            let mut env = crate::story_map::MapEnv {
                archive: &archive,
                volume,
                field: scene.field,
                area_prev: scene.area_prev,
                field_prev: scene.field_prev,
                server: scene.server,
                save: &carry.state.save,
                event_start: world_man.event_start,
                field_rand: &mut carry.state.main.field_rand,
                def_se,
                kept: &mut carry.maps.event_map,
                cc: &mut carry.state.main.gens.cc,
            };
            crate::story_map::build(&mut env, world_man.field_model)?
        } else {
            None
        };
        let mut area = match (scene.area, story) {
            (kind::FIELD, Some(s)) => crate::area::map::Area::Story(s),
            (kind::FIELD, None) => {
                // WORLD_MAN::GO(1)'s generated field (INF main 0x001a06c8):
                // fieldrand from fieldSeed, randcnt 0; the WORLD Quit kept
                // goes on as it was, with no SetHackFlag, Init or Generate
                // (0x001a0700), else a new one. The story area is game.field.
                match carry.maps.field.take() {
                    Some(field) => {
                        world_man = world_man.in_kept_field(volume, flags);
                        carry.state.main.field_rand = piney_data::dungeon::Rng::new(world_man.field_seed);
                        crate::area::map::Area::Field(field)
                    }
                    None => {
                        let mut params = world_man.field_params();
                        params.event = scene.field.max(0);
                        let field = FieldArea::with_world(
                            &archive,
                            volume,
                            params,
                            Corruption::of(volume, world_man.hack, flags),
                            scene.server,
                            None,
                            &mut carry.state.main.field_rand,
                        )?;
                        // WORLD::Init's DrawSteam(0) for field type 0
                        // (gcmn 0x005a6868-0x005a6884): a new WORLD's
                        // alone, the kept one's counters go on.
                        if field.def.ty == 0 {
                            carry.state.main.ambient.steam.draw_steam_0();
                        }
                        crate::area::map::Area::Field(Box::new(field))
                    }
                }
            }
            (kind::DUNGEON, _) => {
                // WORLD_MAN::GO(2) (MUT main 0x001b5c0c): dungeon[n] as
                // Quit kept it, fieldrand as the last scene left it
                // (0x001b5cb4: no write), else a new one from
                // dungeonSeed[n].
                let n = scene.dungeon.clamp(0, 2) as usize;
                let mut d = match carry.maps.dungeons[n].take() {
                    Some(mut d) => {
                        d.reenter(&scene)?;
                        d
                    }
                    None => Box::new(DungeonArea::new_banned(
                        &archive,
                        volume,
                        &world_man,
                        &scene,
                        crate::dungeon::bans_of(&carry.state.save),
                        flags,
                        &mut carry.state.main.field_rand,
                    )?),
                };
                // Then for either (0x001b5d00): back up from a field type 4
                // area's second dungeon, the lake made anew as Quit freed it
                // on the way down.
                if world_man.no_field()
                    && scene.dungeon_prev == 1
                    && scene.dungeon == 0
                    && scene.block == world_man.last_room
                {
                    d.come_back(world_man.last_room, &mut carry.state.main.field_rand);
                }
                d.settle(&mut carry.state.main.gens.cc);
                crate::area::map::Area::Dungeon(d)
            }
            (a, _) => return Err(piney_data::Error::NotFound(format!("area {a}: not a field or a dungeon"))),
        };
        // ccGetStartPositions: WORLD_MAN::SetCharPosition in the area.
        let (pos, rot, starts) = area.start(&scene);
        let data = piney_data::keyed::Keyed::made_by(iso.volume()?, |_| crate::combat::BattleData::read(iso))?;
        let kite = KiteModel::equipped(&archive, &data.t, &carry.state.save)?;
        let mut combat = Combat::new(data.clone());
        // The looks the entry control's enemies and portals may take: the
        // rows ccRegisterDifficultyEnemy registers (with their drained
        // forms) and the magic portal.
        let mut registry = event_registry(volume, &world_man, &scene, None, None);
        let here = (place(&scene, &world_man), world_man.area_level);
        registry.ruled = encounters::foes_chosen(&data, &registry, here, &mut carry.state);
        combat.cast.looks = load_looks(&archive, &data, &registered(&data, &registry));
        // EFF_xmagpat1's patNum, which the portal's sparks wrap at.
        combat.part_pats = combat.cast.looks.circle.as_ref().map_or(0, |c| c.pat_num);
        let dirc = [0, 0, rot, 0];
        let scheme = Scheme::new(i32::from(carry.state.save.u8(offset::CAM_TYPE) as i8));
        let mode = carry.state.save.u8(offset::CAMERA_MODE) as i8;
        let camera = Camera::set_up(volume, &carry.camera, scene.same_floor(), pos, dirc, mode, scheme);
        // ccPlayer::ccPlayer: WORLD_MAN::SetCenter at his feet; he arrives
        // (act 13) from a town, and stands (act 2) with his body on the list
        // at once coming back from the dungeon or inside one.
        area.set_center(pos[0], pos[1]);
        let mut requests = Vec::new();
        let phase = if at.faded {
            // The session drew the fade out and sent its ccSoundFadeOut.
            requests.push(Request::Game(scene.sound_off()));
            Phase::Hold(0)
        } else {
            if scene.changed() {
                requests.push(Request::Game(crate::Request::SoundFadeOut));
            }
            requests.push(Request::Game(crate::Request::EnableReset(false)));
            Phase::FadeOut(0)
        };
        // WORLD::Init's or the DUNGEON constructor's map.
        if let Err(e) = area.setup_map(&archive, volume, &scene) {
            tracing::warn!("the area's map: {e}");
        }
        // ccDeleteAllThread: the last area's ccThSpc goes, and its delete
        // hook clears the registry's bootParams before this area's passes.
        carry.gcmn.spcs.th_spc_delete();
        carry.world_man = world_man;
        carry.gcmn.start_pos = crate::carry::StartPos { lead: pos, rot, members: starts };
        Ok(World {
            volume,
            carry: std::mem::replace(carry, Carry::power_on(volume)),
            area,
            kite,
            camera,
            phase,
            requests,
            targeting: talk::Targeting::default(),
            talks: Vec::new(),
            menu_view: talk::MenuView::default(),
            menu_open: false,
            asleep: false,
            lights_before: None,
            archive,
            combat,
            event_entries: Default::default(),
            compulsion_game_over: false,
            game_over_step: None,
            menu_type: -1,
            fades: Default::default(),
            count: 0,
            ctrl_done: false,
            fx: Box::new(combat::NoFx),
            ambient_calls: Vec::new(),
            condition_fx: true,
            event_running: false,
            pl_attack_set: false,
            event_targets: Vec::new(),
            char_names,
            char_files,
            loading: false,
            rebooted: false,
            registry_entries: None,
            ruled_foes: registry.ruled,
            random_npcs: None,
            voices_off: false,
            path_map: true,
            story_message_closed: false,
            built: scene.area,
            gate_stream: GateStream::Idle,
            cast: cast::Lineup::Battle(Box::default()),
            noise: false,
            rand_count,
            eye: None,
            solids: false,
        })
    }

    /// `WORLD_MAN::GetTownType()`: `game.town` while a Root Town is built
    /// (`WORLD_MAN` +0x430, which GO(0) sets), None otherwise.
    pub fn town_type(&self) -> Option<i32> {
        (self.built == kind::TOWN).then_some(self.carry.scene.town)
    }

    /// The gate hack as the town left it (`gtHackFlag`, `ccGame.setupMode`
    /// from `GtHackMenu`'s OK), before the set-up runs.
    pub fn set_gate_hack(&mut self, flag: bool, setup_mode: bool) {
        self.carry.gt_hack = flag;
        self.carry.setup_mode = setup_mode;
    }

    /// `gtHackFlag` now (the session carries it to the next scene).
    pub fn gt_hack(&self) -> bool {
        self.carry.gt_hack
    }

    /// `ccGame.setupMode` now: 1 until the set-up's end.
    pub fn setup_mode(&self) -> bool {
        self.carry.setup_mode
    }

    /// `ccClearGtHack` (main 0x001b77c0), from `ccStartThEvent`
    /// ([`gate_out::keeps_gt_hack`]).
    pub fn clear_gt_hack(&mut self) {
        let s = &self.carry.scene;
        let ty = self.carry.world_man.dungeon_type.get(s.dungeon.max(0) as usize).map_or(0, |&t| i32::from(t));
        if !combat::gate_out::keeps_gt_hack(s.area, s.area_prev, ty) {
            self.carry.gt_hack = false;
        }
    }

    /// `ccGame.setupMode`'s movie, once the set-up is ready for it: what
    /// to play. The host plays it and says [`World::gate_stream_done`].
    pub fn take_gate_stream(&mut self) -> Option<GateHackStream> {
        if self.gate_stream != GateStream::Asked {
            return None;
        }
        self.gate_stream = GateStream::Playing;
        Some(GateHackStream {
            town: self.carry.scene.town,
            field: self.carry.scene.field,
            crisis: self.carry.state.save.u8(offset::CRISIS) != 0,
        })
    }

    /// The movie has ended (or could not play): the set-up goes on.
    pub fn gate_stream_done(&mut self) {
        self.gate_stream = GateStream::Done;
    }

    /// Whether the set-up is held for the gate hack's movie.
    pub fn gate_streaming(&self) -> bool {
        matches!(self.gate_stream, GateStream::Asked | GateStream::Playing)
    }

    /// A party member's affect tint (`affectColorFix`, `affectColorRate`,
    /// `affectColor`; the event instruction `piros_colour` sets Piros's),
    /// on its character in the fights; false when it has none here.
    pub fn set_affect_colour(&mut self, code: i32, fix: i16, rate: i16, colour: u32) -> bool {
        let Some(w) = self.combat.who(code) else { return false };
        let Some(a) = self.combat.cast.get_mut(w) else { return false };
        let c = &mut a.ch.affect;
        c.fix = fix;
        c.rate = rate;
        c.colour = colour;
        true
    }

    /// A party member's affect tint, when it has a character here.
    pub fn affect_of(&self, code: i32) -> Option<crate::chara::char::AffectColour> {
        let w = self.combat.who(code)?;
        self.combat.cast.get(w).map(|a| a.ch.affect)
    }

    /// Whether a party member (`charTbl` row) has a character here
    /// (`ccSpcManager`'s registry, built).
    pub fn spc_loaded(&self, code: i32) -> bool {
        self.combat.who(code).is_some()
    }

    /// `ccCheckGtHackAnm()` (gcmn 0x0059cd60): `ghoFlag`, while a
    /// gate-hacked arrival's cutscene runs.
    pub fn gate_hack_anim(&self) -> bool {
        self.combat.cast.gate.flag()
    }

    /// How the party comes in, as `ccPlayer::ccPlayer`, `ccFellow::Initialize`,
    /// `ccAI::ccAI` and `ccAddRequestFileListSpc` read `game` and
    /// `gtHackFlag`; with a hacked arrival, the camera file it loads.
    fn entrance(&mut self) -> combat::Entrance {
        use crate::combat::gate_out;
        let s = &self.carry.scene;
        let no_field = self.carry.world_man.no_field();
        let chat = gate_out::arrival_chat(self.volume, s.area, s.area_prev, no_field, s.dungeon, self.carry.gt_hack);
        let id =
            gate_out::hack_out_id(self.volume, s.area, s.area_prev, no_field, s.dungeon, s.field, self.carry.gt_hack)
                .unwrap_or(-1);
        // ccPlayer::ccPlayer sets ghoFlag for an ID (Infection also asks
        // volumeNum < 4, which its 1 always is; MUT gcmn 0x005c2f94 does not).
        let mut hacked = false;
        if let Some(name) = gate_out::ccs_name(self.volume, id) {
            let a = &mut self.combat.cast.gate.anim;
            a.name = name;
            a.file = SceneFile::read(&self.archive, &format!("x{name}")).ok();
            hacked = true;
        }
        let arrival = Arrival::of(s, no_field, self.carry.world_man.warp_flag);
        combat::Entrance { chat, hacked, arrival }
    }

    /// `rebootSpcManager` (`ccSPC::Reboot`, gcmn 0x005a00d0) at the end of the
    /// set-up: Kite built at the leader's place (act 13 from a town, act 2 back
    /// from the dungeon or inside one), each registered party member at its
    /// slot's `StartPos` facing as he does, each character outside the party at
    /// the origin, then `SetParty`, all as the battle's characters; then
    /// `ccEntryEventMng` puts the event's party entries at their positions
    /// ([`piney_battle::evparty::EvParty::place_entry`]).
    pub(crate) fn reboot(&mut self) {
        if self.rebooted {
            return;
        }
        self.rebooted = true;
        let crate::carry::StartPos { lead: pos, rot, members: starts } = self.carry.gcmn.start_pos;
        // A registry word's partyFlag bits (3, signed).
        let party_flag = |w: i32| (((w & 7) << 5) as i8) >> 5;
        let boot = |spcs: &crate::chara::party::Spcs, id: i32| {
            spcs.registry.iter().position(|r| r.id == id).map(|i| (i, spcs.registry[i]))
        };
        let (_slot0, r0) = boot(&self.carry.gcmn.spcs, 0)
            .unwrap_or((0, crate::chara::party::Registry { id: 0, party_flag: 1, boot_param: 0 }));
        let area = self.carry.scene.area;
        self.combat.entrance = self.entrance();
        // For the constructors below.
        self.combat.restore = self.restores_conditions().then_some(self.carry.gcmn.spcs.store);
        let body = piney_data::keyed::Shared::new(self.kite.body.clone());
        let bracelet = self.carry.state.save.u8(offset::PLCOL) != 0;
        let swaps = self.kite.swaps(bracelet);
        let hits = &mut self.area.core_mut().hits;
        let save = &self.carry.state.save;
        let spawn = MemberSpawn {
            id: 0,
            list_num: 0,
            pos,
            rot,
            boot: r0.boot_param,
            party_flag: party_flag(r0.party_flag),
            party_strategy: self.carry.spc.party_strategy,
            area,
        };
        self.combat.add_kite(&mut self.carry.state.main.gens, save, &spawn, KiteBody { body, swaps }, hits);
        // ccPlayer::ccPlayer turns the camera behind him after a warp
        // (0x00597f58), but not on Japan's first disc.
        if self.combat.entrance.arrival == Arrival::Warp && !self.volume.first() {
            self.camera.soft_reset(rot);
        }
        for (slot, &id) in self.carry.gcmn.spcs.member_id.clone().iter().enumerate().skip(1) {
            if id <= 0 {
                continue;
            }
            let Some((list_num, r)) = boot(&self.carry.gcmn.spcs, id) else { continue };
            let Some(file) = self.char_files.get(id as usize).cloned() else { continue };
            let at = starts[slot - 1];
            match Body::read(&self.archive, &file, TRALL) {
                Ok(mut b) => {
                    b.equip(&self.archive, &self.combat.data.t, &self.carry.state.save, id);
                    let hits = &mut self.area.core_mut().hits;
                    let save = &self.carry.state.save;
                    let spawn = MemberSpawn {
                        id,
                        list_num: list_num as i32,
                        pos: at,
                        rot,
                        boot: r.boot_param,
                        party_flag: party_flag(r.party_flag),
                        party_strategy: self.carry.spc.party_strategy,
                        area,
                    };
                    let body = piney_data::keyed::Shared::new(b);
                    self.combat.add_member(&mut self.carry.state.main.gens, save, &spawn, body, hits);
                }
                Err(e) => tracing::warn!("party member {id}: {e}"),
            }
        }
        // The registered characters outside the party, at the origin (an
        // event's entry then puts them at its marker).
        let members = self.carry.gcmn.spcs.member_id;
        for (list_num, r) in self.carry.gcmn.spcs.registry.into_iter().enumerate() {
            if r.id <= 0 || members.contains(&r.id) || self.combat.who(r.id).is_some() {
                continue;
            }
            let Some(file) = self.char_files.get(r.id as usize).cloned() else { continue };
            match Body::read(&self.archive, &file, TRALL) {
                Ok(mut b) => {
                    b.equip(&self.archive, &self.combat.data.t, &self.carry.state.save, r.id);
                    let hits = &mut self.area.core_mut().hits;
                    let save = &self.carry.state.save;
                    let spawn = MemberSpawn {
                        id: r.id,
                        list_num: list_num as i32,
                        pos: [0, 0, 0, crate::ee::ONE],
                        rot: 0,
                        boot: r.boot_param,
                        party_flag: party_flag(r.party_flag),
                        party_strategy: self.carry.spc.party_strategy,
                        area,
                    };
                    let body = piney_data::keyed::Shared::new(b);
                    self.combat.add_member(&mut self.carry.state.main.gens, save, &spawn, body, hits);
                }
                Err(e) => tracing::warn!("registered character {}: {e}", r.id),
            }
        }
        // ccNavi::ccNavi in a dungeon: SetDungeonMapInfo (gcmn 0x00514890),
        // the window of the room the party arrives in (Get2DMapInfo).
        if let Some([x, y, s]) = self.area.map_2d_info(self.carry.scene.block) {
            for &(_, w) in &self.combat.members {
                if let Some(a) = self.combat.crew.ais.get_mut(&w) {
                    (a.navi.map_x, a.navi.map_y, a.navi.map_s) = (x as i16, y as i16, s as i16);
                }
            }
        }
        self.carry.gcmn.spcs.set_party();
        self.combat.set_party(self.carry.gcmn.spcs.party());
        // Not the game's: whoever led in the last room leads in this one.
        let led = self.combat.party.ids.iter().position(|&id| id > 0 && id == self.carry.lead);
        if let Some(slot) = led.filter(|_| self.lead_moves()) {
            self.combat.set_lead(slot);
        }
    }

    /// The fights.
    pub fn combat(&self) -> &Combat {
        &self.combat
    }

    pub fn combat_mut(&mut self) -> &mut Combat {
        &mut self.combat
    }

    /// What outlives the scene, as the World holds it.
    pub fn carry_mut(&mut self) -> &mut Carry {
        &mut self.carry
    }

    /// The battle with the generators its calls draw from (main's memory).
    pub fn combat_gens_mut(&mut self) -> (&mut Combat, &mut piney_data::rand::Gens) {
        (&mut self.combat, &mut self.carry.state.main.gens)
    }

    /// What the battle's tasks handed to presentation since the last call.
    pub fn take_shows(&mut self) -> Vec<Show> {
        self.combat.fx_seen = 0;
        std::mem::take(&mut self.combat.shows)
    }

    /// The field's effects, which the battle's frame runs at their places
    /// ([`combat::FxTasks`]); and draws after the characters.
    pub fn set_fx(&mut self, fx: Box<dyn FieldFx>) {
        self.fx = fx;
    }

    pub fn fx_mut(&mut self) -> &mut dyn FieldFx {
        &mut *self.fx
    }

    pub fn fx(&self) -> &dyn FieldFx {
        &*self.fx
    }

    /// The area's calls since the last take, in order: `ccSeOn` (the
    /// thunder), `ccSeOn3D` (the steam, a dungeon's doors), TOBJ's hum and
    /// the storm's `scFadeDef->EntryFlash` ([`MapEvent`]'s `Se`, `Se3d`,
    /// `SeLoopStart`, `SeLoop` and `Flash`).
    pub fn take_ambient_calls(&mut self) -> Vec<MapEvent> {
        std::mem::take(&mut self.ambient_calls)
    }

    /// The event's entries for `ccEntryEventMng` (`eventMng.entryMc[]`,
    /// `entry[]`, the `evPos`s), which the entry control places when the
    /// tasks start. The enemies their rows name are looked up for drawing.
    pub fn set_event_entries(
        &mut self,
        entries_mc: Vec<[i16; 4]>,
        entries: Vec<[i16; 4]>,
        positions: Vec<piney_battle::enemy::entry::EvPos>,
    ) {
        // The enemies' and portals' files are a field's or a dungeon's
        // list's (ccSetFileListField, ccSetFileListDungeon); a town's
        // (ccSetFileListTown, INF main 0x00169690, for game.area 0) has none.
        let s = self.carry.scene;
        if s.area != kind::TOWN {
            let rows = registered(&self.combat.data, &self.event_registry());
            self.combat.cast.looks = load_looks(&self.archive, &self.combat.data, &rows);
            self.combat.part_pats = self.combat.cast.looks.circle.as_ref().map_or(0, |c| c.pat_num);
        }
        self.event_entries = (entries_mc, entries, positions);
    }

    /// `ccRegisterEventMng` (main 0x001b6d70) as the area's files are
    /// listed: each event `entry` of a party character (types 0-2,
    /// `[type, code, marker, param]`) registered (`ccSPC::EntrySpc`) with
    /// `bootParam = param`, for `Reboot` to build and `ccEntryEventMng` to
    /// place.
    pub fn set_spc_entries(&mut self, entries: &[[i16; 4]]) {
        for e in entries {
            let i = self.carry.gcmn.spcs.entry_spc(i32::from(e[1]));
            if i >= 0 {
                self.carry.gcmn.spcs.registry[i as usize].boot_param = i32::from(e[3]);
            }
        }
    }

    /// `ccMenuCtrl::CheckMenuType()` for the battle's rules and targeting.
    /// `scFadeDef`'s four elements as the game's fader holds them.
    pub fn set_fades(&mut self, f: [piney_battle::boss::FadeView; 4]) {
        self.fades = f;
    }

    /// `ccSys.count` (+0x358) for this frame, as the game's frame loop
    /// counts it (`ccSystem::Ctrl`, main 0x0010a6bc: once a frame from
    /// power-on, in every mode).
    pub fn set_count(&mut self, frames: u32) {
        self.count = frames;
    }

    pub fn count(&self) -> u32 {
        self.count
    }

    pub fn set_menu_type(&mut self, t: i32) {
        self.menu_type = t;
    }

    /// `ccSpcManager` and `ccPartyManager`, for the next area.
    pub fn spcs(&self) -> &crate::chara::party::Spcs {
        &self.carry.gcmn.spcs
    }

    /// The registry and the party, to change before the party is built
    /// (`rebootSpcManager`).
    pub fn spcs_mut(&mut self) -> &mut crate::chara::party::Spcs {
        &mut self.carry.gcmn.spcs
    }

    /// Party members' `charTbl` rows by slot, -1 empty.
    pub fn party(&self) -> [i32; 3] {
        self.carry.gcmn.spcs.party()
    }

    /// `charTbl[id].name`.
    pub fn char_name(&self, id: i32) -> Vec<u8> {
        usize::try_from(id).ok().and_then(|i| self.char_names.get(i)).cloned().unwrap_or_default()
    }

    /// Hold the set-up on its last black frame (the event passes).
    pub fn set_loading(&mut self, on: bool) {
        self.loading = on;
    }

    /// `markerEvTbl[n]` (`ccEvMarker2Pos`, INF main 0x001b1aa4) in the
    /// area's marker file (a town's, an event map's, a dungeon's; a plain
    /// field has none): the dummy's position (w 1), its rotation's z, bits.
    pub fn marker_bits(&self, n: i16) -> Option<(V4, F)> {
        self.marker_dummy(n).map(|(pos, rot)| (pos, rot[2]))
    }

    /// [`crate::event::marker_dummy_in`] of the area's marker file, with the
    /// rotation the game wrote into the dummy this visit if it did (only a
    /// town's `setMerchant` writes one, [`crate::area::AreaCore::written`]).
    pub fn marker_dummy(&self, n: i16) -> Option<(V4, V4)> {
        marker_dummy_of(&*self.area, self.volume, n)
    }

    /// [`World::marker_bits`] as the interpreter's `Host::marker`.
    pub fn marker(&self, n: i16) -> Option<piney_event::host::Marker> {
        let (p, r) = self.marker_bits(n)?;
        Some(piney_event::host::Marker { pos: p.map(f32::from_bits), dirc: f32::from_bits(r) })
    }

    /// The event manager's 16 positions as the script has set them since
    /// the area's set-up (`set_pos`, `marker_pos`): what an NPC's put or
    /// walk to a marker reads (`evPos`, eventMng +0x1c0).
    pub fn set_event_positions(&mut self, positions: Vec<piney_battle::enemy::entry::EvPos>) {
        self.event_entries.2 = positions;
    }

    /// The place of the character an event instruction's `type code` names
    /// ([`World::find_char_pos`]): what `pc_face`, `npc_face`, the HUD and
    /// the scripts' checks read.
    pub fn char_pos(&self, ty: i16, code: i16) -> Option<V4> {
        self.find_char_pos(&*self.cast, ty, code)
    }

    /// [`Finder::find_char_pos`] with `cast` lent.
    pub(crate) fn find_char_pos(&self, cast: &dyn cast::Cast, ty: i16, code: i16) -> Option<V4> {
        Finder { combat: &self.combat, spcs: &self.carry.gcmn.spcs, cast }.find_char_pos(ty, code)
    }

    pub fn frame_rate(&self) -> u32 {
        FRAME_RATE
    }

    pub fn phase(&self) -> Phase {
        self.phase
    }

    /// `ccGame`'s scene, as the frames have left it (a change of scene
    /// raises [`Request::ChangeScene`]).
    pub fn scene(&self) -> Scene {
        self.carry.scene
    }

    /// Not the game's: the port's draw distance multiplier, written into
    /// the one camera list every frame from the settings (the session's
    /// frame). Exactly 1 is the game unchanged.
    pub fn set_draw_distance(&mut self, k: f32) {
        self.camera.list.set_reach(k);
    }

    /// `ccThGameCtrl`'s step of the game over this frame.
    pub fn take_game_over(&mut self) -> Option<talk::OverStep> {
        self.game_over_step.take()
    }

    /// `ccRand` and newlib's `rand`, for tasks the runtime runs itself.
    pub fn with_rands<R>(&mut self, f: impl FnOnce(&mut dyn FnMut() -> i32, &mut dyn FnMut() -> i32) -> R) -> R {
        use piney_battle::rand::Rng as _;
        let piney_data::rand::Gens { cc, rand, .. } = &mut self.carry.state.main.gens;
        let mut c = || cc.rand();
        let mut r = || rand.rand();
        f(&mut c, &mut r)
    }

    /// `ccAddPlayTime`'s `gameCnt` clocks on the scene this area holds.
    pub fn add_play_time(&mut self, rate: i32) {
        self.carry.scene.add_play_time(rate);
    }

    /// `WORLD_MAN` as the area leaves it: `eventStartPos` the story map's
    /// last start, for a map after it that sets none.
    pub fn world_man_out(&self) -> WorldMan {
        let mut wm = self.carry.world_man;
        if let Some(start) = self.area.event_start() {
            wm.event_start = start;
        }
        wm
    }

    pub fn world_man(&self) -> &WorldMan {
        &self.carry.world_man
    }

    /// Kite (`plw`: the battle's ccPlayer, in every area), or before
    /// `ccSPC::Reboot` builds him, where he will start.
    pub fn kite(&self) -> Kite<'_> {
        Kite::of(&self.combat, self.start())
    }

    /// The one under the pad, whom the camera, the map and the ways on ask
    /// for: Kite, unless another member leads ([`World::set_lead`]).
    pub fn player(&self) -> Kite<'_> {
        let c = &self.combat;
        match c.party.leader().filter(|_| c.party.lead != 0).and_then(|w| c.member_ref(w)) {
            Some(m) => Kite::Built(m),
            None => self.kite(),
        }
    }

    /// Not the game's: the member of the party's `slot` under the pad, 0
    /// Kite (plans/party-control.md). In a field or a dungeon alone, with no
    /// event on; false where it is not to be had.
    pub fn set_lead(&mut self, slot: usize) -> bool {
        (slot == 0 || self.lead_moves()) && self.combat.set_lead(slot)
    }

    fn lead_moves(&self) -> bool {
        self.carry.scene.area != kind::TOWN && !self.camera.puppet_show
    }

    /// The party as the rules see it (`piney_rules::hook::Member`), in the
    /// order of the panels.
    pub fn party_members(&self) -> Vec<piney_rules::hook::Member> {
        let party = &self.combat.party;
        let name = |id: i32| match id {
            0 => piney_data::tables::sjis::decode(self.carry.state.save.name()),
            id => piney_data::tables::sjis::decode(&self.char_name(id)),
        };
        let of = |slot: usize| {
            let c = &self.combat.scene.chars[party.members[slot]?];
            Some(piney_rules::hook::Member {
                id: party.ids[slot],
                name: name(party.ids[slot]),
                leads: slot == party.lead,
                can_lead: self.lead_moves() && !c.dead(),
                hp: c.hp.into(),
                max_hp: c.max_hp.into(),
                sp: c.sp.into(),
                max_sp: c.max_sp.into(),
            })
        };
        (0..party.ids.len()).filter_map(of).collect()
    }

    /// Whom a rule asked to have under the pad (`piney_rules::Action::Lead`).
    pub fn rules_lead(&mut self) {
        let Some(id) = self.carry.state.rules.take_lead() else { return };
        let slot = self.combat.party.ids.iter().position(|&i| i == id);
        if !slot.is_some_and(|slot| self.set_lead(slot)) {
            tracing::debug!("character {id} cannot lead");
        }
    }

    /// Not the game's: columns the picture shows past each side of its 512
    /// ([`crate::camera::Sight::margin`]).
    pub fn set_margin(&mut self, margin: u16) {
        self.camera.margin = margin;
    }

    pub fn camera(&self) -> &Camera {
        &self.camera
    }

    /// Not the game's: all is seen by `eye` from the next frame on, or by the
    /// camera again. In a field it stays on Kite's side of the map's edge.
    pub fn see_by(&mut self, eye: Option<Eye>) {
        let lead = self.player().pos();
        self.eye = eye.map(|e| {
            let at = self.beside(crate::eye::raw(e.at), lead);
            Eye { at: crate::eye::point(at), ..e }
        });
        self.camera.list.set_aside(self.eye.map(|e| [e.at, e.at + e.ahead() * 100.0].map(crate::eye::raw)));
    }

    /// Not the game's: whether what is solid is laid over the picture.
    pub fn show_solids(&mut self, on: bool) {
        self.solids = on;
    }

    /// The eye all is seen by: the open one, else where the camera is.
    pub fn eye(&self) -> Eye {
        self.eye.unwrap_or_else(|| {
            let cam = self.camera.list.active();
            let lead = self.player().pos();
            let [at, to] = [cam.pos, cam.view].map(|p| crate::eye::point(self.beside(p, lead)));
            Eye::between(at, to)
        })
    }

    /// Not the game's: the one under the pad set down at a point, as the
    /// events' `pc_put` does, with the land round him at once.
    pub fn set_down(&mut self, at: glam::Vec3) {
        let hits = &mut self.area.core_mut().hits;
        let (at, _) = hits.w2m(crate::eye::raw(at));
        if self.combat.put_lead(at) {
            hits.centre_on(at);
        }
    }

    /// A point as a script names it: on the map, in whole units.
    pub fn on_the_map(&self, at: glam::Vec3) -> [i32; 3] {
        let ([x, y, z, _], _) = self.area.core().hits.w2m(crate::eye::raw(at));
        [x, y, z].map(|v| f32::from_bits(v).round() as i32)
    }

    /// The solid point straight ahead of [`World::eye`].
    pub fn looked_at(&self) -> Option<crate::eye::Seen> {
        let eye = self.eye();
        crate::eye::seen(&eye, &self.area.core().hits.faces(eye.at))
    }

    /// The eye before a place of the map, looking at it from the side it is on
    /// now ([`Eye::before`]).
    pub fn eye_before(&self, eye: Eye, [x, y, z]: [i32; 3]) -> Eye {
        let there = glam::Vec3::new(x as f32, y as f32, z as f32);
        eye.before(crate::eye::point(self.beside(crate::eye::raw(there), crate::eye::raw(eye.at))))
    }

    /// The area `GO` made.
    pub fn area(&self) -> &dyn AreaMap {
        &*self.area
    }

    pub fn area_mut(&mut self) -> &mut dyn AreaMap {
        &mut *self.area
    }

    /// The area, the executable's statics and gcmn's sign tables, for its
    /// minimap's frame ([`crate::area::MapFrame::statics`], `signs`).
    pub fn map_parts(&mut self) -> (&mut dyn AreaMap, &mut piney_desktop::ExeStatics, &mut piney_desktop::TownSigns) {
        (&mut *self.area, &mut self.carry.state.main.statics, &mut self.carry.state.gcmn.town_signs)
    }

    /// `WORLD_MAN.specialRoom` (+0x160): the dungeon's (0 in a story
    /// area's event room), -1 anywhere else.
    pub fn special_room(&self) -> i32 {
        self.area.special_room()
    }

    /// The disc's volume: whose tables the field reads.
    pub fn volume(&self) -> piney_data::volume::Volume {
        self.volume
    }

    pub fn archive(&self) -> &Arc<Archive> {
        &self.archive
    }

    pub fn state(&self) -> &SaveState {
        &self.carry.state
    }

    /// `ccSys+0x358` as the set-up's `ccInitRand` read it.
    pub fn rand_count(&self) -> u32 {
        self.rand_count
    }

    /// `SimGenerateCode`'s `fieldrand` (a gate menu's words): the one
    /// `fieldrand` goes on from `seed`, `randcnt` moved on by its 13 draws
    /// (INF main 0x0019e5c0).
    pub fn set_field_seed(&mut self, seed: u32) {
        let r = &mut self.carry.state.main.field_rand;
        *r = piney_data::dungeon::Rng { seed, count: r.count.wrapping_add(13) };
    }

    pub fn state_mut(&mut self) -> &mut SaveState {
        &mut self.carry.state
    }

    pub fn take_requests(&mut self) -> Vec<Request> {
        std::mem::take(&mut self.requests)
    }

    /// A change of scene asked for this frame, not yet taken
    /// (`ChangeRequest` puts every task after the asker to sleep).
    pub fn scene_change_asked(&self) -> bool {
        self.requests.contains(&Request::ChangeScene)
    }

    pub fn take_talk(&mut self) -> Vec<talk::TalkRequest> {
        std::mem::take(&mut self.talks)
    }

    pub fn set_menu_view(&mut self, view: talk::MenuView) {
        self.menu_view = view;
    }

    /// Whether a menu is open as the camera's task asks, after the menus'.
    pub fn set_menu_open(&mut self, open: bool) {
        self.menu_open = open;
    }

    pub fn targeting(&self) -> &talk::Targeting {
        &self.targeting
    }

    /// A menu asked for as PERSONAL's button asks: `ccThGameCtrl` waits for
    /// it to close.
    pub fn wait_for_menu(&mut self) {
        self.targeting.in_menu = true;
    }

    /// The field's menu closed: `ccThGameCtrl` idle, Kite free.
    pub fn close_menu(&mut self) {
        self.targeting.close_menu();
        self.set_pause(false);
    }

    pub fn set_asleep(&mut self, on: bool) {
        self.asleep = on;
    }

    /// `ccGame::ChangeArea(a, n)`: the scene changed; the runtime takes
    /// [`Request::ChangeScene`] and sets the next one up.
    pub fn change_area(&mut self, a: i32, n: i32) {
        self.carry.scene.change_area(a, n, &mut self.carry.state.save);
        self.requests.push(Request::ChangeScene);
    }

    /// `ccMenuCtrl::GateoutMenu` (gcmn 0x0053c8e0) once it is confirmed and
    /// its own 20-frame fade is over: `ccSPC::DeleteNoPartyMember`, then
    /// `ChangeArea(0, max(game.town, 0))` - back to the Root Town the party
    /// left from.
    pub fn gate_out(&mut self) {
        let town = self.carry.scene.town.max(0);
        self.change_area(kind::TOWN, town);
    }

    /// `setCameraCtrlType(t)` (0x001611a0) from OPTION's Controller page:
    /// the field camera's scheme (A-1, A-2, B-1, B-2).
    pub fn set_camera_type(&mut self, t: i32) {
        self.camera.scheme = Scheme::new(t);
    }

    /// `WORLD_MAN::RoomSelect(floor, block)` (main 0x0019dca0; the events' `room`
    /// and `room_point`): in a dungeon the room built afresh and
    /// `WORLD_MAN.position` set in it ([`DungeonArea::room_select`]), then
    /// `ChangeScene(-2, -2, -2, -2, floor, block)`, made as a door's. Its
    /// `bgColor` and GS resets are not modelled (the fade covers them); elsewhere
    /// nothing happens. True when it asked for the change.
    pub fn room_select(&mut self, floor: i32, block: i32) -> bool {
        let (Ok(f), Ok(b)) = (usize::try_from(floor), usize::try_from(block)) else { return false };
        let (ctrl, foes) = (&self.combat.ctrl, &self.combat.foes);
        let clear = |f: i32, b: i32| room_clear(ctrl, foes, f, b);
        let mut cx = EnterCx {
            player: self.player().pos(),
            scene: &self.carry.scene,
            clear: &clear,
            save: &mut self.carry.state.save,
            world_man: &mut self.carry.world_man,
            cc: &mut self.carry.state.main.gens.cc,
            field_rand: &mut self.carry.state.main.field_rand,
        };
        if !self.area.room_select(f, b, &mut cx) {
            return false;
        }
        self.carry.scene.change_scene(
            SceneTarget { area: -2, town: -2, field: -2, dungeon: -2, floor, block },
            &mut self.carry.state.save,
        );
        self.requests.push(Request::ChangeScene);
        true
    }

    /// One `WORLD_MAN::ShowMap` call ([`crate::map::show_map`]) at the
    /// player: a field's portals on its map at once, or one room of the
    /// dungeon's floor, each room's doors as `ccCheckActiveObject` finds
    /// it. True when done.
    pub fn show_map(&mut self) -> bool {
        let (ctrl, foes) = (&self.combat.ctrl, &self.combat.foes);
        let clear = |f: i32, b: i32| room_clear(ctrl, foes, f, b);
        let model = self.carry.world_man.field_model;
        let mut cx = EnterCx {
            player: self.player().pos(),
            scene: &self.carry.scene,
            clear: &clear,
            save: &mut self.carry.state.save,
            world_man: &mut self.carry.world_man,
            cc: &mut self.carry.state.main.gens.cc,
            field_rand: &mut self.carry.state.main.field_rand,
        };
        self.area.show_map(model, &mut cx)
    }

    /// `WORLD_MAN::GoField` (main 0x0019e410; `TransFieldMenu`, menu 86):
    /// from a dungeon back to its field, `ChangeArea(1, eventAreaNumber)`,
    /// where `SetCharPosition` stands the party beside the entrance. Nothing
    /// in a field. For field type 4 (no field) from the second dungeon back
    /// to the first, at the room its stairs were taken from
    /// (`ChangeScene(2, -2, -2, 0, 0, lastRoom)`), and nothing in the first.
    /// True when it changed the scene.
    pub fn go_field(&mut self) -> bool {
        let exit = self.area.go_field(&self.carry.scene, &mut self.carry.world_man);
        exit.map(|e| self.exit(e)).is_some()
    }

    /// `WORLD_MAN::Enter(pos)` (main 0x0019dda0), which the player calls on
    /// ground with attribute bit 0x80000: in a field made from words the
    /// dungeon, `WORLD_MAN.position` cleared and `ChangeArea(2, 0)`; in a
    /// dungeon, `DUNGEON::GotoNextRoom`'s way on.
    fn enter_place(&mut self) {
        let (ctrl, foes) = (&self.combat.ctrl, &self.combat.foes);
        let clear = |f: i32, b: i32| room_clear(ctrl, foes, f, b);
        let mut cx = EnterCx {
            player: self.player().pos(),
            scene: &self.carry.scene,
            clear: &clear,
            save: &mut self.carry.state.save,
            world_man: &mut self.carry.world_man,
            cc: &mut self.carry.state.main.gens.cc,
            field_rand: &mut self.carry.state.main.field_rand,
        };
        if let Some(e) = self.area.enter(&mut cx) {
            self.exit(e);
        }
    }

    /// An area's way out: `ChangeArea`, or `ChangeScene` and its request.
    fn exit(&mut self, e: Exit) {
        match e {
            Exit::Area { area, n } => self.change_area(area, n),
            Exit::Scene { area, town, field, dungeon, floor, block } => {
                self.carry
                    .scene
                    .change_scene(SceneTarget { area, town, field, dungeon, floor, block }, &mut self.carry.state.save);
                self.requests.push(Request::ChangeScene);
            }
        }
    }

    /// `ccThEntryCtrlDelete` (gcmn 0x00431d10) as a dungeon is left. For
    /// another room of the same dungeon (`CheckSceneReplace()` false) what
    /// survives it goes into `g_entryList`, which the carry holds for the
    /// next room's set-up (the magic portals, the boxes and idols of
    /// `EntryGimmick`, an event's enemies; see
    /// `piney_battle::enemy::entry::EntryCtrl::keep`). For another scene (a lake's
    /// other dungeon) every object is deleted and nothing is kept.
    fn keep_entries(&mut self) {
        if !self.area.keeps_entries() || !self.combat.started {
            return;
        }
        let keep = !self.carry.scene.changed();
        self.rules_leave(keep);
        let info = self.task_info();
        let cpad = CamPad::default();
        let kept = {
            let mut x = tasks(
                &mut *self.area,
                &mut self.camera,
                (&mut self.carry.state.save, &mut self.carry.state.main.gens),
                (&mut self.carry.blur, &mut self.carry.spc),
                cpad,
                &info,
            );
            self.combat.with_entry_cx(&mut x, |c, cx| c.keep(cx, keep))
        };
        let actors = kept.olds.iter().flatten().map(|o| self.combat.cast.actors.remove(o)).collect();
        self.carry.entry_list = crate::carry::EntryList { kept: Some(kept), actors };
    }

    /// The rules' hooks as a room of the dungeon is left, or the dungeon
    /// (`keep` false): a statue opened, the room's breakables, and leaving
    /// the dungeon what still stands. Nothing when no rule listens.
    fn rules_leave(&mut self, keep: bool) {
        use piney_rules::hook::{DungeonLeft, RoomLeft, StatueOpened};
        use piney_rules::{Hook, HookKind};
        let room = if keep { self.carry.rule_room.clone() } else { self.carry.rule_room.take() };
        let Some(room) = room else { return };
        let book = &self.carry.state.rules;
        let listening = [HookKind::StatueOpened, HookKind::RoomLeft, HookKind::DungeonLeft];
        if !listening.into_iter().any(|k| book.listening(k)) {
            return;
        }
        let ctrl = &self.combat.ctrl;
        let key = room.key;
        let mut hooks: Vec<Hook> = crate::rules::opened_statues(ctrl)
            .into_iter()
            .map(|(statue, row)| Hook::StatueOpened(StatueOpened { key, statue, row }))
            .collect();
        let breakables = crate::rules::breakables(ctrl, &room.dummies);
        hooks.push(Hook::RoomLeft(RoomLeft { key, floor: ctrl.floor, block: ctrl.block, breakables }));
        if !keep {
            hooks.push(Hook::DungeonLeft(DungeonLeft { key, standing: crate::rules::standing(ctrl) }));
        }
        let state = &mut self.carry.state;
        for h in hooks {
            state.rules.tell(self.volume, &h, &mut state.save);
        }
    }

    /// Where the scene is, as the rules are told it.
    pub fn rules_place(&self) -> Option<piney_rules::hook::Place> {
        place(&self.carry.scene, &self.carry.world_man)
    }

    /// The party is somewhere else than when the player last could act, and
    /// the player can: the place, and the one before. Kept whether or not a
    /// rule listens, so one switched on hears of the next. Not on the frame a
    /// change of scene is asked for, whose scene is the next one's already.
    pub fn take_arrival(&mut self) -> Option<(piney_rules::hook::Place, Option<piney_rules::hook::Place>)> {
        let at = self.rules_place().filter(|_| self.may_open_menu())?;
        if self.has_arrived() {
            return None;
        }
        self.carry.rule_away = false;
        Some((at, self.carry.rule_place.replace(at)))
    }

    /// The rules' hook as another place is there, before any of it is drawn;
    /// but not on a place's last frame, whose scene is the next one's already.
    fn rules_place_made(&mut self) {
        use piney_rules::Hook;
        use piney_rules::hook::PlaceMade;
        let Some(at) = self.rules_place().filter(|_| !self.scene_change_asked()) else { return };
        if self.has_arrived() || self.carry.rule_made.replace(at) == Some(at) {
            return;
        }
        let state = &mut self.carry.state;
        state.rules.tell(self.volume, &Hook::PlaceMade(PlaceMade { at }), &mut state.save);
    }

    /// Whether the rules have been told of the place the party is in
    /// ([`World::take_arrival`]).
    pub fn has_arrived(&self) -> bool {
        let at = self.carry.rule_place;
        at.is_some() && !self.carry.rule_away && at == self.rules_place()
    }

    /// What the sound has been told last of the rules' music and sounds.
    pub fn sounds_told(&mut self) -> &mut piney_rules::sound::Told {
        &mut self.carry.sounds_told
    }

    /// Not the game's: whether the player could open PERSONAL, as
    /// `ccThGameCtrl` last found it and the events hold it now.
    pub fn may_open_menu(&self) -> bool {
        const PERSONAL: i32 = 11;
        self.targeting.free && !self.scene_change_asked() && self.carry.state.may_operate(self.volume, PERSONAL)
    }

    /// Not the game's: the same for CHAT, which Kite may open while he can do
    /// nothing else.
    pub fn may_open_chat(&self) -> bool {
        const CHAT: i32 = 10;
        self.targeting.heeds && !self.scene_change_asked() && self.carry.state.may_operate(self.volume, CHAT)
    }

    /// The rules' hooks as a dungeon's room is set up: which dungeon and
    /// room for the view and for the hooks as it is left
    /// ([`crate::rules::Room`]); the view itself is finished by the entry
    /// control's set-up, once the setters have run.
    fn rules_entries(&mut self, d: &mut combat::DungeonEntries) {
        let (scene, wm) = (self.carry.scene, self.carry.world_man);
        let key = piney_rules::hook::DungeonKey {
            server: scene.server,
            words: wm.words,
            dungeon: scene.dungeon,
            seed: wm.dungeon_seed[scene.dungeon.clamp(0, 2) as usize],
        };
        let dummies = if d.rows.is_some() { d.breakables.iter().map(|&(_, pos)| pos).collect() } else { Vec::new() };
        self.carry.rule_room = Some(crate::rules::Room { key, dummies });
        if !self.carry.state.rules.listening(piney_rules::HookKind::DungeonEntered) {
            return;
        }
        use piney_rules::hook::{DungeonEntered, Fresh, Statue};
        let fresh = d.gims.as_ref().map(|g| Fresh {
            story: g.story,
            lake: g.lake,
            statue: g.slots.iter().any(|s| s.kind == 2).then_some(match (g.time_sym, g.lake) {
                (1, _) => Statue::Zeit,
                (_, true) => Statue::Spring,
                _ => Statue::Gott,
            }),
            placed: Vec::new(),
        });
        let breakables = if d.rows.is_some() { d.breakables.len() } else { 0 };
        d.hook =
            Some(DungeonEntered { key, field: scene.field, floor: scene.floor, block: scene.block, fresh, breakables });
    }

    /// A gimmick of row `id` put at `pos` facing `dirc` in the room Kite
    /// is in, as `EntryObject` makes it (tests and tools; see
    /// [`combat::Combat::entry_gimmick`]): its scene index.
    pub fn entry_gimmick(&mut self, id: i32, pos: V4, dirc: V4) -> Option<usize> {
        self.with_tasks(|c, x| c.entry_gimmick(x, id, pos, dirc))
    }

    /// `f` with the battle and the tasks' view of the world, outside the
    /// frame's own order and with no button pushed.
    fn with_tasks<R>(&mut self, f: impl FnOnce(&mut Combat, &mut combat::Tasks) -> R) -> R {
        let info = self.task_info();
        let mut x = tasks(
            &mut *self.area,
            &mut self.camera,
            (&mut self.carry.state.save, &mut self.carry.state.main.gens),
            (&mut self.carry.blur, &mut self.carry.spc),
            CamPad::default(),
            &info,
        );
        f(&mut self.combat, &mut x)
    }

    /// An enemy of `enemyTbl` row `row` put at `pos` facing `dirc` in the
    /// room Kite is in, as an event's `entry 5` makes one (`entRoot` 0),
    /// its look and its drained form's loaded when the area has none: its
    /// scene index. For tests and tools: the areas put their own.
    pub fn put_enemy(&mut self, row: i32, pos: V4, dirc: F) -> Option<usize> {
        if !self.combat.started {
            return None;
        }
        let mut files = crate::chara::foe::Files::new(self.archive.clone());
        self.combat.cast.looks.add_enemies(&mut files, &self.combat.data, &[row]);
        let s = self.carry.scene;
        let mut ep = piney_battle::enemy::entry::entry_param_clear();
        ep.pos = pos;
        ep.dirc = [0, 0, dirc, ONE];
        ep.id = row;
        ep.area = s.area;
        ep.area_num = match s.area {
            1 => s.field,
            2 => s.dungeon,
            _ => s.town,
        };
        ep.floor = s.floor;
        ep.block = s.block;
        ep.ent_root = 0;
        ep.param[2] = 0;
        self.with_tasks(|c, x| c.entry_object(x, &mut ep))
    }

    /// The World left for another set-up (`ccDeleteAllThread` in each):
    /// the field's fellow tasks deleted, `ccStoreSpcCondition` for the next
    /// scene's party, and what the scene leaves: the state for the next
    /// mode and the carry, with what `WORLD_MAN` keeps for the next scene
    /// (the dungeon, or area 15's map, which the next set-up keeps only for
    /// a field) and the area file with what was written into it.
    pub fn leave(mut self) -> Carry {
        self.delete_fellows();
        self.store_conditions();
        let core = self.area.core();
        self.carry.resident.area =
            Some(crate::carry::AreaFile { stem: core.file.stem.clone(), written: core.written.clone() });
        self.carry.world_man = self.world_man_out();
        self.carry.camera = self.camera.statics();
        self.rules_leave_field();
        self.keep_entries();
        // The scene is the next one's already.
        if self.has_arrived() {
            self.carry.state.rules.next_room();
        } else {
            self.carry.state.rules.nowhere();
            self.carry.rule_away = true;
            self.carry.rule_made = None;
        }
        let mut carry = self.carry;
        self.area.keep(&mut carry.maps);
        carry
    }

    /// The rules' hook as a field the player could act in is left for
    /// another scene: what still stands of what its setters placed.
    fn rules_leave_field(&mut self) {
        use piney_rules::hook::{FieldLeft, Place};
        use piney_rules::{Hook, HookKind};
        let s = self.carry.scene;
        let Some(Place::Field { area }) = self.carry.rule_place else { return };
        let left = (s.area_prev, s.field_prev) == (crate::area::kind::FIELD, area.field) && s.changed();
        if !left || !self.combat.started || !self.carry.state.rules.listening(HookKind::FieldLeft) {
            return;
        }
        let hook = Hook::FieldLeft(FieldLeft { area, standing: crate::rules::standing(&self.combat.ctrl) });
        let state = &mut self.carry.state;
        state.rules.tell(self.volume, &hook, &mut state.save);
    }

    /// One game frame.
    pub fn step(&mut self, pad: &Pad) -> Frame {
        let mut ctx = Ctx::new(View::default());
        self.step_into(pad, &mut ctx);
        let mut frame = ctx.finish();
        self.set_clear(&mut frame);
        frame
    }

    /// `ccSys.bgColor` (+0x18) as the area leaves it: a dungeon's fog
    /// colour (`DUNGEON::SetFog`); a field's sky covers the frame.
    pub fn set_clear(&self, frame: &mut Frame) {
        if let Some(clear) = self.area.clear() {
            let [r, g, b] = self.area.core().lights.behind(clear);
            frame.clear = piney_render::Rgba([r, g, b, 0x80]);
        }
    }

    /// [`World::step`] into a frame the caller finishes (the HUD draws
    /// on its own layers of it).
    pub fn step_into(&mut self, pad: &Pad, ctx: &mut Ctx) {
        self.step_into_with(pad, ctx, &mut crate::grunty::race::NoFades);
    }

    /// [`World::step_into`] with the menu's fader (`EntryFade` ..), which
    /// a town's Flag Race fades on.
    pub fn step_into_with(&mut self, pad: &Pad, ctx: &mut Ctx, fades: &mut dyn crate::grunty::race::RaceHost) {
        self.area.core_mut().lights.air = self.carry.state.rules.air();
        if let Some(field) = self.area.get_mut::<FieldArea>() {
            field.clear(self.carry.state.rules.cleared());
        }
        if let Some(town) = self.area.get_mut::<crate::Town>() {
            town.give_map(&self.archive, self.volume, self.carry.state.rules.town_map());
        }
        match self.phase {
            Phase::FadeOut(k) => {
                piney_desktop::draw::fade::draw_older(ctx, draw::FADE_LAYER, 0, 0x8000_0000, k, FADE_FRAMES);
                self.phase = if k + 1 < FADE_FRAMES { Phase::FadeOut(k + 1) } else { Phase::Hold(0) };
                if k + 1 == FADE_FRAMES {
                    self.requests.push(Request::Game(self.carry.scene.sound_off()));
                }
            }
            Phase::Hold(k) => {
                piney_desktop::draw::fade::draw_older(ctx, draw::FADE_LAYER, 0, 0x8000_0000, FADE_FRAMES, FADE_FRAMES);
                if self.tasks_start() {
                    // After a gate hack's stream (setupMode 0 at the
                    // set-up's end) its ccSndSQLoad came before it.
                    let streamed = self.gate_stream == GateStream::Done;
                    self.carry.setup_mode = false;
                    // GO, ccGetStartPositions, rebootSpcManager.
                    self.reboot();
                    // ccSndSQLoad for the area, enableReset, then (with the
                    // tasks and the area set up) ccSnd.gameStart.
                    if !streamed {
                        self.requests.push(Request::SqLoad);
                    }
                    self.requests.push(Request::Game(crate::Request::EnableReset(true)));
                    self.requests.push(Request::GameStart);
                    self.phase = Phase::Play(0);
                } else if k + 1 < HOLD_FRAMES {
                    self.phase = Phase::Hold(k + 1);
                } else if !self.loading && self.gate_stream == GateStream::Idle {
                    // ccSndSQLoad, then (setupMode) stream 107 through
                    // ccRequestLoadStreamGateHack while the files load; the
                    // set-up goes on when it has ended.
                    self.requests.push(Request::SqLoad);
                    self.gate_stream = GateStream::Asked;
                }
            }
            Phase::Play(f) => {
                if f >= 1 {
                    self.frame(pad, ctx, f >= 2, fades);
                } else if !self.asleep {
                    self.with_cast(|c, w| w.entry_setup(&CamPad::from_pad(pad), c));
                }
                if f < FADE_FRAMES {
                    piney_desktop::draw::fade::draw_older(ctx, draw::FADE_LAYER, 0x8000_0000, 0, f, FADE_FRAMES);
                } else if f == FADE_FRAMES {
                    self.requests.push(Request::Game(crate::Request::BgmCtrl));
                }
                self.phase = Phase::Play(f.saturating_add(1));
            }
        }
    }

    /// Whether this frame's step ends the hold: the passes made (and a gate
    /// hack's stream played), `ccSetupGameCtrl` starts the field's tasks.
    /// `ccThMenu`'s first run, its new `ccMenuCtrl`, comes before the
    /// step's `WORLD_MAN::GO` and `rebootSpcManager`.
    pub fn tasks_start(&self) -> bool {
        matches!(self.phase, Phase::Hold(k) if k + 1 >= HOLD_FRAMES)
            && !self.loading
            && (!self.carry.setup_mode || self.gate_stream == GateStream::Done)
    }

    /// `ccThGameCtrl` (33), the frame's first world task, run by itself so
    /// that the menu task (34) can follow it before the rest
    /// ([`World::step_into`], `ccThCamera` 40 on).
    pub fn step_game_ctrl(&mut self, pad: &Pad) {
        self.targeting.map_test = false;
        self.targeting.free = false;
        self.targeting.heeds = false;
        if let Phase::Play(f) = self.phase
            && f >= 1
            && !self.asleep
        {
            self.with_cast(|c, w| w.game_ctrl(pad, c));
            self.ctrl_done = true;
        }
    }

    /// This frame's `ccThGameCtrl` reached the map button's test
    /// ([`talk::Targeting::map_test`]).
    pub fn map_test(&self) -> bool {
        self.targeting.map_test
    }

    /// The map modes a scene starts with: the save's, on Japan's Vol. 1
    /// `WORLD_MAN`'s own.
    pub fn map_modes(&self) -> crate::map::MapModes {
        match offset::option(self.volume, offset::MAP_MODE) {
            Some(at) => crate::map::MapModes::from_save(&self.carry.state, at),
            None => self.carry.world_man.map_modes,
        }
    }

    /// `ccThGameCtrl`'s map button ([`crate::map::button`]), the stepped
    /// mode kept where the next scene finds it ([`World::map_modes`]).
    pub fn map_button(&mut self, modes: &mut crate::map::MapModes, push: u32) {
        let area = self.carry.scene.area;
        if !crate::map::button(self.volume, &mut self.carry.state, modes, area, push) {
            return;
        }
        match offset::option(self.volume, offset::MAP_MODE) {
            Some(at) => modes.store(area, &mut self.carry.state, at),
            None => self.carry.world_man.map_modes = *modes,
        }
    }

    /// `ccThGameCtrl` (33, gcmn 0x00517800), one task for every area: the
    /// command target over the command lists (the party, the enemies, the
    /// objects, then the cast's own: `ccSortCmnd`, `ccSelectTarget`) and
    /// the menu buttons. Everyone's posP is where they stood at the end of
    /// last frame.
    pub(crate) fn game_ctrl(&mut self, pad: &Pad, cast: &dyn cast::Cast) {
        use piney_battle::param::cond;
        use piney_input::Buttons as B;
        let c = &self.combat;
        // The one under the pad: `plw`, unless another member leads.
        let Some(k) = c.party.played(c.kite) else { return };
        let kc = &c.scene.chars[k];
        let dirc = c.member_ref(k).map_or([0; 4], |k| k.spc.dirc);
        let leader = talk::Leader { volume: self.volume, pos_p: [0, 0, kc.pos[2], ONE], dirc, width: kc.base().width };
        // The three command lists in order, Kite apart: the party's by
        // charTbl row, the enemies' and the others' by scene index.
        let cmnd = |who: CharId, i: usize| {
            let ch = &c.scene.chars[i];
            let mut m = talk::Cmnd::new(who, ch.ty() as u32, ch.base().width, ch.pos_p);
            m.id = ch.id();
            m.cond = talk::Cond::from_shorts(&ch.cond.v);
            m.act = ch.spc_char.act_num;
            m
        };
        let mut cands: Vec<talk::Cmnd> = Vec::new();
        let mut at = 0;
        for (n, &i) in c.scene.pc_list.iter().enumerate() {
            if i == k {
                at = n;
                continue;
            }
            // Kite following is no one's target.
            if Some(i) == c.kite {
                continue;
            }
            cands.push(cmnd(CharId::Member(i32::from(c.scene.chars[i].id())), i));
        }
        for &i in c.scene.ene_list.iter().chain(&c.scene.obj_list) {
            cands.push(cmnd(CharId::Scene(i), i));
        }
        cast.cmnds(kc.pos, &mut cands);
        let assigned = |at: usize, default: u16| match self.carry.state.save.i16(at) as u16 {
            0 => u32::from(default),
            b => u32::from(b),
        };
        let pushed = |at: usize, default: u16| pad.push.bits() & assigned(at, default) != 0;
        let action_held = pad.direct.bits() & assigned(offset::ASSIGN_PAD_ACTION, crate::DEFAULT_ACTION) != 0;
        let m = self.menu_view;
        let kite_cond = talk::Cond::from_shorts(&kc.cond.v);
        let input = talk::Input {
            pow_l: pad.pow_l,
            // checkCameraType(): activeCamPtr->type.
            eye: self.eye_view(),
            action: pushed(offset::ASSIGN_PAD_ACTION, crate::DEFAULT_ACTION),
            personal: pushed(offset::ASSIGN_PAD_ACTION + 2, B::TRIANGLE.bits() as u16),
            chat: pushed(offset::ASSIGN_PAD_ACTION + 4, B::SQUARE.bits() as u16),
            option: pushed(offset::ASSIGN_PAD_ACTION + 6, B::START.bits() as u16),
            menu_idle: m.idle,
            forbid: m.forbid,
            forbid_chat_except: m.forbid_chat_except,
            pl_attack: m.pl_attack,
            area: self.carry.scene.area,
            field: self.carry.scene.field,
            // `ccGame.dungeonType`: a lake's (8, 9) PERSONAL is the field's,
            // with Gate Out.
            dungeon_type: self
                .carry
                .world_man
                .dungeon_type
                .get(self.carry.scene.dungeon.max(0) as usize)
                .map_or(0, |&t| i32::from(t)),
        };
        // ccPartyManager: Kite, then the members, each found on the
        // candidates' list or off it.
        let mut party = talk::Party { slots: [None; 3], num: 0 };
        for (slot, &mc) in c.party.members.iter().enumerate() {
            let Some(mc) = mc else { continue };
            let ch = &c.scene.chars[mc];
            let who = if mc == k {
                talk::Who::Leader
            } else {
                let me = CharId::Member(i32::from(ch.id()));
                cands.iter().position(|x| x.who == me).map_or(talk::Who::Unlisted, talk::Who::Cand)
            };
            let pos_p = if mc == k { leader.pos_p } else { ch.pos_p };
            party.slots[slot] = Some(talk::Member { pos_p, dead: ch.cond[cond::DEAD], who });
        }
        party.num = c.party.num;
        let control = c.crew.ais.get(&k).is_some_and(|a| a.manual_sw);
        let battle = talk::Battle {
            kite: talk::LeaderState {
                listed: c.scene.pc_list.contains(&k),
                at,
                flags: kc.ty() as u32,
                id: kc.id(),
                cond: kite_cond,
                act: kc.spc_char.act_num,
                control,
            },
            party,
            menu: self.menu_type as i16,
            menu_closed: self.menu_type == -1,
            load_disp: false,
            gt_hack: self.combat.cast.gate.flag(),
            compulsion_game_over: self.compulsion_game_over,
        };
        let mut game = self.combat.battle;
        let hits = &mut self.area.core_mut().hits;
        let mut host = CtrlHost {
            combat: &mut self.combat,
            save: &mut self.carry.state,
            hits,
            camera: &mut self.camera,
            area: self.carry.scene.area,
            kite: k,
            volume: self.volume,
            action_held,
            npcs: cast.npcs(),
        };
        let out = self.targeting.frame(&leader, &mut cands, &input, &battle, &mut game, &mut host);
        self.combat.battle = game;
        if let Some(p) = out.pause {
            self.set_pause(p);
        }
        if m.pl_attack && !out.pl_attack {
            self.talks.push(talk::TalkRequest::ClearAttack);
        }
        match out.step {
            None | Some(talk::Ctrl::Attack { .. }) => {}
            Some(talk::Ctrl::Open(menu)) => self.talks.push(talk::TalkRequest::Open { menu }),
            Some(talk::Ctrl::Action(a)) => {
                // ccEvent::CheckOperate(9)'s test: a target's type is a bit
                // of the character's base type flags (the Chaos Gate, type
                // 13, a gimmick, can be one), its code the base id; the
                // event's then, no menu. A cast's NPC spoken to (22) says
                // its line; a shop's (24-26) opens with one.
                let id = self.base_id_in(cast, a.who);
                let event = self.event_targets.iter().any(|&(t, c)| a.flags & (1u32 << (t & 31)) != 0 && Some(c) == id);
                let npc = match a.who {
                    CharId::Npc(code) => cast.npcs().and_then(|l| l.get(code)).map(|n| (code, n)),
                    _ => None,
                };
                self.talks.push(match (event, a.menu, npc, talk::Shop::of(a.flags)) {
                    (true, ..) => talk::TalkRequest::Event { who: a.who },
                    (_, _, Some((id, Npc::Person(_))), _) => talk::TalkRequest::Person { id },
                    (_, 22, Some((code, n)), _) => {
                        let (msg, line) = match n.talk_line() {
                            Some((m, l)) => (m, Some(l)),
                            None => {
                                (crate::chara::npc::NpcRow::of(self.volume, code as usize).map_or(0, |r| r.msg), None)
                            }
                        };
                        talk::TalkRequest::Talk { npc: code, msg, line }
                    }
                    (_, 24..=26, Some((code, n)), Some(shop)) => {
                        let (msg, line) = n.talk_line().unwrap_or((0, 0));
                        talk::TalkRequest::Shop { npc: code, shop, msg, line }
                    }
                    _ => talk::TalkRequest::Menu { menu: a.menu, who: a.who },
                });
            }
            // The game over (field-walk.md): the party and the enemies
            // here, the rest the runtime's (piney-game's mode/gameover.rs).
            Some(talk::Ctrl::GameOver(step)) => {
                self.compulsion_game_over = true;
                self.game_over_step = Some(step);
                self.game_over_party(step);
            }
        }
        self.pl_attack_set |= out.pl_attack && !m.pl_attack;
    }

    /// Kite put at `pos` facing `dirc` (+0x40, +0x60) by the scene (the
    /// Flag Race's places, the riding Grunty's moves), the one Kite.
    pub(crate) fn put_kite(&mut self, pos: V4, dirc: V4) {
        let Some(k) = self.combat.kite else { return };
        self.combat.scene.chars[k].pos = pos;
        self.combat.crew.spc.entry(k).or_default().dirc = dirc;
    }

    /// Kite's `pauseSW` (+0xe0 bit 0): a menu holds him.
    pub(crate) fn set_pause(&mut self, on: bool) {
        let Some(k) = self.combat.kite else { return };
        let f = &mut self.combat.scene.chars[k].spc_char.flags;
        if on {
            *f |= piney_battle::chara::spc_flag::PAUSE;
        } else {
            *f &= !piney_battle::chara::spc_flag::PAUSE;
        }
    }

    /// The battle's scene index of `id`, when the scene holds it.
    pub fn scene_index(&self, id: CharId) -> Option<usize> {
        self.combat.scene_of(id)
    }

    /// `eventMng.target[]` as the event interpreter holds it ((type,
    /// code), -1 free): talking to those characters runs the event
    /// ([`talk::TalkRequest::Event`]) rather than a menu.
    pub fn set_event_targets(&mut self, targets: &[(i16, i16)]) {
        self.event_targets = targets.iter().copied().filter(|(t, _)| *t >= 0).collect();
    }

    /// `eventMng.status`: whether an event's instruction list is running,
    /// which hides the condition tints on Japan's Vol. 1.
    pub fn set_event_running(&mut self, on: bool) {
        self.event_running = on;
    }

    /// The command target (`cmndTarget`) as a scene index.
    pub fn command_target(&self) -> Option<usize> {
        self.scene_index(self.targeting.target?)
    }

    /// The command target (`cmndTarget`).
    pub fn command_target_id(&self) -> Option<CharId> {
        self.targeting.target
    }

    /// The event targets as [`World::set_event_targets`] left them.
    pub fn event_targets(&self) -> &[(i16, i16)] {
        &self.event_targets
    }

    /// The place's collision.
    pub fn place_hits(&self) -> &Hits {
        &self.area.core().hits
    }

    /// Whether `ccThGameCtrl` set `ccMenu.plAttack` since the last call.
    pub fn take_pl_attack(&mut self) -> bool {
        std::mem::take(&mut self.pl_attack_set)
    }

    /// `ccChangeCmndTarget` from the field's menus.
    pub fn change_command_target(&mut self, t: Option<CharId>) {
        self.targeting.set_target(t);
    }

    /// `cmndTarget = cmndTargetPrev = 0` as Data Drain writes them (not
    /// through `ccChangeCmndTarget`).
    pub fn clear_command_targets(&mut self) {
        self.targeting.target = None;
        self.targeting.prev = None;
    }

    /// `remove_trap`'s `effRemoveTrap(cmndTarget.pos, -1, -1)` (case 123):
    /// the effect started with the frame's other shows.
    pub fn remove_trap_effect(&mut self) {
        let Some(i) = self.command_target() else { return };
        let pos = self.combat.scene.chars[i].pos;
        self.combat.shows.push(combat::Show::Entry(piney_battle::enemy::entry::Out::TrapRemoved { pos }));
    }

    /// `cmndTargetFix` from the field's menus.
    pub fn set_target_fix(&mut self, on: bool) {
        self.targeting.fix = on;
    }

    /// `plw->BreakSomething(0)` or `AttackCancel()` from the object menus,
    /// played before Kite's next frame.
    pub fn kite_menu_call(&mut self, call: crate::combat::KiteMenuCall) {
        self.combat.kite_menu.push(call);
    }

    /// `ccSkillRequest(plw, target, sid)` from the menus.
    pub fn player_skill_request(&mut self, target: Option<usize>, sid: i32) {
        if let Some(k) = self.combat.party.played(self.combat.kite) {
            self.combat.skill_request(&mut self.carry.state.main.gens, k, target, sid);
        }
    }

    /// `ccChar::EntryAffect(on, plw, kind, 0, 0, 0)` from the menus and the
    /// events (13: Data Drain's hold; 5: an event's hold).
    pub fn affect_from_player(&mut self, on: usize, kind: i16) {
        let by = self.combat.kite;
        self.entry_affect(on, by, kind, [0; 3]);
    }

    /// `ccChar::EntryAffect(on, by, kind, p0, p1, p2)` with what it leads
    /// to ([`Combat::entry_affect_with`]).
    pub fn entry_affect(&mut self, on: usize, by: Option<usize>, kind: i16, p: [i16; 3]) {
        let area = self.carry.scene.area;
        let hits = &mut self.area.core_mut().hits;
        let b = Combat::bounds(area, hits);
        let ents = self.combat.ctrl.list(piney_battle::enemy::entry::Kind::Enemy);
        // The globals as the caller (a menu, a script) finds them.
        self.combat.env = piney_battle::chara::Env {
            plcol: self.carry.state.save.u8(piney_data::save::offset::PLCOL),
            menu_forbid: i16::from(self.menu_view.forbid),
            in_battle: self.combat.battle.in_battle,
            count: self.count,
            menu_type: self.menu_type,
            sp_regene_speed: false,
            area,
            pad: self.combat.env.pad,
            party_va: self.combat.env.party_va,
        };
        let mut fx = OutsideCx { g: &mut self.carry.state.main.gens, hits, camera: &mut self.camera };
        self.combat.affect_now(&mut fx, on, Affect { by, kind, p }, b, &mut self.carry.state.save, &ents);
    }

    /// Data Drain's rules on the scene ([`Combat::data_drain`]): Kite drains
    /// `target` with skill `sid`; the save's infection rises, and the drops
    /// come back.
    pub fn data_drain(&mut self, target: usize, sid: i32) -> piney_battle::rules::drain::Drain {
        let from = self.infection();
        let d = self.combat.data_drain(&mut self.carry.state.main.gens, target, sid, &mut self.carry.state.save);
        self.rules_infection(from, piney_rules::hook::InfectedBy::Drain { skill: sid });
        d
    }

    /// `saveData.erosion`: Kite's infection, 0 to 100.
    fn infection(&self) -> i16 {
        self.carry.state.save.i16(piney_battle::rules::exp::SAVE_EROSION)
    }

    /// The rules' hook as Kite's infection has moved from `from`.
    fn rules_infection(&mut self, from: i16, by: piney_rules::hook::InfectedBy) {
        use piney_rules::{Action, Hook, HookKind, hook::InfectionMoved};
        let to = self.infection().into();
        let state = &mut self.carry.state;
        if !state.rules.listening(HookKind::InfectionMoved) {
            return;
        }
        let hook = Hook::InfectionMoved(InfectionMoved { from: from.into(), to, by });
        for a in state.rules.hook(self.volume, &hook, &mut state.save) {
            match a {
                Action::Infection(n) => {
                    state.save.set_i16(piney_battle::rules::exp::SAVE_EROSION, n.clamp(0, 100) as i16);
                }
                a => tracing::warn!("{a:?} is not taken at InfectionMoved"),
            }
        }
    }

    /// `ccThDrainEnemy`'s enemy for Data Drain's movie: the look of the
    /// scene's enemy `target` (its `enemyTbl` row's).
    pub fn drain_enemy(&self, target: usize) -> Option<crate::chara::foe::DrainEnemy> {
        let c = &self.combat;
        let row = c.foes.get(target)?.as_ref()?.ent.id;
        let look = c.cast.looks.enemy(row)?.clone();
        let model = self.foe_model(target).map(str::to_string);
        Some(crate::chara::foe::DrainEnemy::new(look, model, self.volume))
    }

    /// Not the game's: the shape of a mod's that the foe `who` is drawn as.
    fn foe_model(&self, who: usize) -> Option<&str> {
        self.combat.scene.chars.get(who)?.foe_state()?.own.as_ref()?.model.as_deref()
    }

    /// `StreamMenu`'s `ccThStrParty`: the party members in the slots
    /// `flags`'s bits 0-2 name, each with its file and `charTbl` row, over
    /// stream `num`.
    pub fn str_party(&self, flags: i16, num: i32) -> crate::chara::foe::StrParty {
        let c = &self.combat;
        let mut members = Vec::new();
        for k in 0..3 {
            if flags & (1 << k) == 0 {
                continue;
            }
            let (Some(who), id) = (c.party.members[k], c.party.ids[k]) else { continue };
            if let Some(a) = c.cast.get(who) {
                members.push((a.ch.body.file.clone(), id));
            }
        }
        crate::chara::foe::StrParty::new(&members, self.volume, num)
    }

    /// Data Drain's side effect on the party ([`Combat::drain_side_effect`]).
    pub fn drain_side_effect(&mut self) -> piney_battle::rules::drain::SideEffect {
        self.combat.drain_side_effect(&mut self.carry.state.main.gens, &mut self.carry.state.save)
    }

    /// Data Drain's lost level on Kite.
    pub fn kite_level_down(&mut self) {
        self.combat.kite_level_down();
    }

    /// `ccUseItemRequest(plw, target, code, arg)` (gcmn 0x0057aa80) from the
    /// menus, the save's count already down: the item's rules on the scene
    /// now, and the whole use as steps in the game's order, which the menu
    /// plays (its windows and waits) and hands back one at a time
    /// ([`World::item_step`]). Nothing without Kite. `arg` is the flute's
    /// Grunty, where the menu chose it: Japan's Vols. 1 and 2, whose flute
    /// picks from the pens here, find it alone in them.
    pub fn use_item(&mut self, target: usize, code: i32, arg: Option<i32>) -> Vec<piney_battle::rules::item::Step> {
        let Some(k) = self.combat.kite else { return Vec::new() };
        let parody = self.carry.state.save.u8(0x842b) != 0;
        let grunties = arg.map_or_else(|| self.pg_adult(), |kind| [Some(kind), None, None]);
        let code = (code, arg.unwrap_or(0));
        self.combat.use_item(&mut self.carry.state.main.gens, (k, target), code, parody, grunties)
    }

    /// The members' item uses since the last call (their AI's
    /// `ccUseItemRequest`, the ocarina command), whose rules and starting
    /// skill the battle ran at the call: the steps left, with the user and
    /// the target, for the runtime to play as the menu plays Kite's
    /// ([`World::item_step`] for the world's).
    pub fn take_member_items(&mut self) -> Vec<(usize, usize, Vec<piney_battle::rules::item::Step>)> {
        let uses = std::mem::take(&mut self.combat.member_items);
        uses.into_iter().map(|u| (u.user, u.target, u.steps)).collect()
    }

    /// One of [`World::use_item`]'s steps on the world, as the menu
    /// reaches it (`user` used the item on `target`): the affects, the
    /// skill, the effects, the trap box's entry word, Kite's hold, the
    /// system message. False for a step the port does not carry out here
    /// (the Grunty's ride, the book, the map, the event task's stop).
    pub fn item_step(&mut self, s: &piney_battle::rules::item::Step, user: usize, target: usize) -> bool {
        use piney_battle::event::{Event, Who};
        use piney_battle::rules::item::Step;
        let who = |w: Who| match w {
            Who::Char(c) => Some(c),
            Who::Me => Some(user),
            Who::Target => Some(target),
            Who::Nobody => None,
        };
        match *s {
            Step::Affect(Event::Affect { on, by, kind, p }) => {
                let Some(on) = who(on) else { return true };
                let area = self.carry.scene.area;
                let hits = &mut self.area.core_mut().hits;
                let b = Combat::bounds(area, hits);
                let mut fx = OutsideCx { g: &mut self.carry.state.main.gens, hits, camera: &mut self.camera };
                self.combat.entry_affect_with(&mut fx, on, Affect { by: who(by), kind, p }, b);
            }
            Step::Affect(_) => {}
            Step::Skill(ref k) => self.combat.item_skill(user, target, k),
            Step::EffHeal(w) => {
                if let Some(c) = who(w) {
                    self.combat.shows.push(combat::Show::Heal { who: c, n: 1 });
                }
            }
            Step::RemoveTrap(pos) => {
                self.combat.shows.push(combat::Show::Entry(piney_battle::enemy::entry::Out::TrapRemoved { pos }));
            }
            Step::BoxEnt { on, value } => {
                if let Some(c) = who(on) {
                    self.combat.scene.chars[c].ent_root = value;
                }
            }
            Step::Pause { on, value } => {
                if who(on) == self.combat.kite {
                    self.set_pause(value);
                }
            }
            Step::PlwPause(on) => self.set_pause(on),
            Step::NoDeath { on, value } => {
                if let Some(c) = who(on) {
                    self.combat.scene.chars[c].no_death = value;
                }
            }
            // ccAISysMsgSend(kind, -1, id, 0xffff, 0, param): the last is
            // the delay.
            Step::SysMsg { kind, id, param } => {
                self.combat.crew.send(SysMsg::new(kind, id, 0xffff).carrying(-1, None), param as u16);
            }
            Step::ManualModeAI(ev) => {
                if let Some(k) = self.combat.kite {
                    self.manual_mode_ai(k, ev);
                }
            }
            Step::VoicesOff => self.voices_off = true,
            Step::WarpFlagOff => self.carry.world_man.warp_flag = false,
            _ => return false,
        }
        true
    }

    /// `ccAISysMsgSend(name, -1, Kite's AI, 0xffff, 0, 30)`: the party's
    /// line on a box or idol opened (`ccSpcMessageOpenTreasureBox`, name
    /// 0x10010, from the box menus).
    pub fn spc_message(&mut self, name: i32) {
        let Some(k) = self.combat.kite else { return };
        let id = self.combat.crew.sys_msg_id(k);
        self.combat.crew.send(SysMsg::new(name, id as u16, 0xffff).carrying(-1, None), 30);
    }

    /// The world in hand for a party-AI call from the menus.
    fn ai_call<R>(&mut self, f: impl FnOnce(&mut piney_battle::party::ai::Ctx) -> R) -> R {
        let scene = self.carry.scene;
        let in_battle = self.combat.battle.in_battle;
        let hits = &mut self.area.core_mut().hits;
        let mut fx = OutsideCx { g: &mut self.carry.state.main.gens, hits, camera: &mut self.camera };
        self.combat.with_ai(&mut fx, &scene, &mut self.carry.state.save, in_battle, &self.carry.spc, f)
    }

    /// `ccSpcChar::RequestChatCmd(member, cmd, target, skill)` (the CHAT
    /// menu's orders and strategies; `ccAI::RequestChatCmd` 0x00583440).
    pub fn chat_cmd(&mut self, member: usize, cmd: i32, target: Option<usize>, sid: i32) {
        if !self.combat.crew.ais.contains_key(&member) {
            return;
        }
        self.ai_call(|ctx| ctx.request_chat_cmd(member, cmd, target, sid));
    }

    /// `ccSpcChar::ChangeEquipReport(n)` (gcmn 0x0059f4a0), from the CHAT
    /// menu's cancel: a member other than Kite answers the settings it was
    /// left, `n` 0 `ChatMessageEquipOK`, 7 `ChatMessageEquipNOT(1)`, 1-10
    /// otherwise `ChatMessageEquipNOT(0)`, anything else nothing.
    pub fn equip_report(&mut self, member: usize, n: i16) {
        use piney_battle::party::ai::Chat;
        let id = self.combat.scene.chars.get(member).map_or(0, |c| c.id());
        if id == 0 || !(0..11).contains(&n) || !self.combat.crew.ais.contains_key(&member) {
            return;
        }
        let chat = match n {
            0 => Chat::EquipOk,
            7 => Chat::EquipNot(1),
            _ => Chat::EquipNot(0),
        };
        self.ai_call(|ctx| ctx.chat_line(member, chat));
    }

    /// `ccSPC::ChangeEquip(id, cat)` (gcmn 0x0059f9e0) after the
    /// Equipment menu wrote the save's record: a weapon (categories 0-5,
    /// the six jobs' kinds) goes through `ChangeWeapon`, which hangs the
    /// record's weapon file on the character's hands; the armour's
    /// `ChangeHelmet`, `ChangeArmor`, `ChangeGlove` and `ChangeBoots` show
    /// nothing, and only a mod may ([`Body::wears`]).
    pub fn change_equip(&mut self, id: i32, cat: i32) {
        let (t, save) = (&self.combat.data.t, &self.carry.state.save);
        let weapon = crate::chara::body::weapon_of(t, save, id).filter(|_| (0..=5).contains(&cat));
        if id == 0 {
            self.kite.body.wear(t, save, id);
            if let Some(w) = &weapon {
                self.kite.arm(&self.archive, w);
            }
        }
        let Some(who) = self.combat.who(id) else { return };
        let Some(a) = self.combat.cast.actors.get_mut(&who) else { return };
        let mut b = (*a.ch.body).clone();
        b.wear(t, save, id);
        let hung = weapon.filter(|w| b.equip_weapon(&self.archive, w));
        a.ch.body = piney_data::keyed::Shared::new(b);
        // EquipWeapon's dummies of the new file; the trails kept.
        if let Some((w, arms)) = hung.zip(a.weapon.as_mut()) {
            arms.equip(&a.ch.body, w.job);
        }
    }

    /// `member->ai->manualSW = 0`.
    pub fn manual_off(&mut self, member: usize) {
        if let Some(a) = self.combat.crew.ais.get_mut(&member) {
            a.manual_sw = false;
        }
    }

    /// `ccSpcChar::ManualModeAI(member, ev)` (gcmn 0x0059eba0).
    pub fn manual_mode_ai(&mut self, member: usize, ev: i32) {
        let annihilated = self.combat.annihilated();
        let hits = &mut self.area.core_mut().hits;
        self.combat.with_spc(member, hits, |r, hits| r.manual_mode_ai(ev, annihilated, hits));
    }

    /// `ccAI::SetRemoteCmd(member->ai, cmd)` (gcmn 0x005832e0).
    pub fn remote_cmd(&mut self, member: usize, cmd: i32) {
        let hits = &mut self.area.core_mut().hits;
        self.combat.with_spc(member, hits, |r, _| r.set_remote_cmd(cmd as i16));
    }

    /// `plw.pw->SP = sp` (Data Drain's cost).
    pub fn set_player_sp(&mut self, sp: i16) {
        if let Some(k) = self.combat.kite {
            self.combat.scene.chars[k].sp = sp;
        }
    }

    /// What the HUD projects of a battle character: the cursor's point,
    /// the life bar's answer and point, the off-screen arrow, whether it is
    /// in front of the camera, and its `cmndDist`.
    pub fn hud_geometry(&self, who: usize) -> Option<HudGeometry> {
        let c = self.combat.scene.chars.get(who)?;
        let hits = &self.area.core().hits;
        let bounds = Combat::bounds(self.carry.scene.area, hits);
        let player = self.player().pos();
        // The copy nearest the player (ccTransPosFW2LW).
        let pos = piney_battle::party::kite::fw2lw(&bounds, player, c.pos);
        let h = c.base().height;
        let sight = self.camera.sight();
        let first = self.volume.first();
        let on_screen = |z: F| {
            let t = crate::chara::char::calc_tag_pos(sight, pos, [0, 0, z, 0], 0)?;
            (t.2 != 0).then_some((t.0, t.1))
        };
        let tag = on_screen(ee::mul(h, self.cursor_height()));
        let (bar_res, bar) = crate::chara::char::life_bar_pos(sight, pos, h, first);
        // Where Japan's first two hang "broken" and the protect's word.
        let marks = match self.volume.revision() {
            Revision::InfJp => [0x42f0_0000, 0x4348_0000].map(on_screen),
            Revision::MutJp => [on_screen(ee::mul(h, 0x3f66_6666)); 2],
            _ => [None; 2],
        };
        let d = piney_battle::geom::get_dirc(player, c.pos);
        let r = ee::sub(d, self.camera.list.active().rot[2]);
        let arrow = (
            ee::to_int(ee::add(0x4380_0000, ee::mul(0xc3c0_0000, ee::sinf(r)))),
            ee::to_int(ee::add(0x4380_0000, ee::mul(0xc3c0_0000, ee::cosf(r)))),
        );
        let cam = self.camera.list.active();
        let w2p = |p: V4| piney_battle::party::kite::w2p_pos(&bounds, player, p).0;
        let (p, cp, vp) = (w2p(c.pos), w2p(cam.pos), w2p(cam.view));
        let a = ee::rad2deg(ee::atan2f(ee::sub(p[1], cp[1]), ee::sub(p[0], cp[0])));
        let b = ee::rad2deg(ee::atan2f(ee::sub(vp[1], cp[1]), ee::sub(vp[0], cp[0])));
        let dd = (0x1400i32 + (i32::from(a) - i32::from(b))) as i16;
        let in_view = dd > 0 && i32::from(dd) < 2 * 0x1400;
        let me = self.combat.char_id(who);
        let dist = self.targeting.sorted.iter().find(|t| t.0 == me).map_or(0, |t| t.1);
        Some(HudGeometry { tag, bar_res, bar, marks, arrow, in_view, dist })
    }

    /// How far up its height the target cursor points at a character: 0.45,
    /// half on Japan's Vol. 1.
    pub fn cursor_height(&self) -> F {
        if self.volume.first() { 0x3f00_0000 } else { 0x3ee6_6666 }
    }

    /// `checkCameraType()` 1: the eye view.
    pub fn eye_view(&self) -> bool {
        self.camera.list.kind() == crate::camera::kind::EYE
    }

    /// The entry control's lists as the map reads them
    /// ([`crate::map::Entries`]): the portals (`mcHead`) and gimmicks
    /// (`gimHead`), a fountain (gimmick 20) among them.
    pub fn map_entries(&self) -> crate::map::Entries {
        use piney_battle::enemy::entry::Kind;
        let c = &self.combat;
        let mut e = crate::map::Entries::default();
        self.cast.map_entries(&mut e);
        for i in c.ctrl.list(Kind::Circle) {
            let Some(o) = c.ctrl.entry_obj(i) else { continue };
            e.circles.push(crate::map::field::Circle { mx: o.ent.x, my: o.ent.y, fading: o.dest_flag, alpha: o.alpha });
            e.dungeon_circles.push(crate::map::dungeon::Ent {
                id: o.ent.id,
                floor: o.ent.floor,
                block: o.ent.block,
                pos: [o.ent.pos[0], o.ent.pos[1]],
                param2: o.ent.param[2],
            });
        }
        for i in c.ctrl.list(Kind::Gimmick) {
            let Some(o) = c.ctrl.entry_obj(i) else { continue };
            e.fountain |= o.ent.id == 20;
            e.gims.push(crate::map::dungeon::Ent {
                id: o.ent.id,
                floor: o.ent.floor,
                block: o.ent.block,
                pos: [o.ent.pos[0], o.ent.pos[1]],
                param2: o.ent.param[2],
            });
        }
        e.event_hold = self.camera.puppet_show;
        e
    }

    /// The portals' alphas as the field's map faded them (`+0xec`).
    pub fn set_map_alphas(&mut self, e: &crate::map::Entries) {
        use piney_battle::enemy::entry::Kind;
        let list = self.combat.ctrl.list(Kind::Circle);
        for (i, c) in list.into_iter().zip(&e.circles) {
            if let Some(o) = self.combat.ctrl.entry_obj_mut(i) {
                o.alpha = c.alpha;
            }
        }
    }

    /// `ccCheckTarget(c)` (gcmn 0x00519920): whether `id` is on a command
    /// list (the party's, the enemies', the others').
    pub fn listed(&self, id: CharId) -> bool {
        match id {
            CharId::Member(_) | CharId::Scene(_) => self.scene_index(id).is_some_and(|w| self.combat.scene.listed(w)),
            // On the list from its constructor to the dismount.
            CharId::Ride => self.combat.ride.obj.as_deref().is_some_and(|o| o.listed),
            CharId::Npc(_) | CharId::Object(_) => self.cast.own(self, id).is_some_and(|o| o.listed),
        }
    }

    /// Where `id` stands as its `ccChar` +0x40 is read, and its base's
    /// height: a battle character's (and the ride's) copy nearest the
    /// player, the cast's own as they keep it.
    pub fn char_place(&self, id: CharId) -> Option<(V4, F)> {
        let near = |p: V4| {
            let bounds = Combat::bounds(self.carry.scene.area, &self.area.core().hits);
            piney_battle::party::kite::fw2lw(&bounds, self.player().pos(), p)
        };
        match id {
            CharId::Member(_) | CharId::Scene(_) => {
                let c = self.combat.scene.chars.get(self.scene_index(id)?)?;
                Some((near(c.pos), c.base().height))
            }
            // pcgsTbl's height.
            CharId::Ride => {
                self.combat.ride.obj.as_deref().map(|o| (near(o.ride.pos), piney_battle::party::ride::SIZE))
            }
            CharId::Npc(_) | CharId::Object(_) => self.cast.own(self, id).map(|o| (o.pos, o.height)),
        }
    }

    /// `ccCalcTagPosChar(c, out, (0, 0, height * scale), mode)` (gcmn
    /// 0x0051a500): the screen point over `id` in the frame buffer's
    /// pixels and the call's answer (mode 0: 1 on screen, else 0; else 1
    /// inside, else 2). None when `id` is unknown or behind the camera. The
    /// target cursor's scale is 0.45, the life bar's and a balloon's 0.9.
    pub fn tag_pos(&self, id: CharId, scale: F, mode: i32) -> Option<(i32, i32, i32)> {
        let (pos, height) = self.char_place(id)?;
        let off = [0, 0, ee::mul(height, scale), 0];
        crate::chara::char::calc_tag_pos(self.camera.sight(), pos, off, mode)
    }

    /// What `ccChatMsg::Disp` asks of a speaker: `ccCheckTarget(c)`, and
    /// `ccCalcTagPosChar(c, p, (0, 0, 0.9 height), 0)`'s point when it
    /// passes.
    pub fn chat_point(&self, id: CharId) -> Option<(bool, Option<(i32, i32)>)> {
        self.char_place(id)?;
        let at = self.tag_pos(id, 0x3f66_6666, 0).filter(|t| t.2 != 0).map(|t| (t.0, t.1));
        Some((self.listed(id), at))
    }

    /// `id`'s base id (+0x0c): a party member's `charTbl` row, an NPC's
    /// `npcTbl` row as its base is now (a grown Grunty's), an object's
    /// `gimmickTbl` row.
    pub fn base_id(&self, id: CharId) -> Option<i16> {
        self.base_id_in(&*self.cast, id)
    }

    /// [`World::base_id`] with the cast `cast` (lent out of the world).
    fn base_id_in(&self, cast: &dyn cast::Cast, id: CharId) -> Option<i16> {
        match id {
            CharId::Member(_) | CharId::Scene(_) => Some(self.combat.scene.chars.get(self.scene_index(id)?)?.id()),
            CharId::Ride => None,
            CharId::Npc(id) => Some(cast.npcs()?.get(id)?.core().row.id),
            CharId::Object(row) => Some(row),
        }
    }

    /// What `id` is to a rule.
    pub fn rules_target(&self, id: CharId) -> piney_rules::hook::Target {
        let flags = self.char_info(id).map_or(0, |c| c.flags);
        crate::rules::target(&self.combat, self.cast.npcs(), id, flags)
    }

    /// What the HUD shows of `id` beside its place: its name (a party
    /// member's from `charTbl`, anyone else's from its base), its base's
    /// type flags and height, and a party member's `ccSpcParam` in the
    /// save (`saveData.spcParam[code]`: level, HP, SP...).
    pub fn char_info(&self, id: CharId) -> Option<crate::CharInfo> {
        let (_, height) = self.char_place(id)?;
        let scene = |w: usize| self.combat.scene.chars.get(w);
        let (name, flags, spc_param) = match id {
            CharId::Member(m) => {
                let ch = scene(self.scene_index(id)?)?;
                let name = self.char_names.get(usize::try_from(m).ok()?).cloned().unwrap_or_default();
                (name, ch.ty() as u32, Some(piney_data::save::by_id::spc_param(m as usize)))
            }
            CharId::Scene(w) => {
                let ch = scene(w)?;
                (ch.shown_name(), ch.ty() as u32, None)
            }
            CharId::Ride => return None,
            CharId::Npc(_) | CharId::Object(_) => {
                let o = self.cast.own(self, id)?;
                (o.name?, o.flags, None)
            }
        };
        Some(crate::CharInfo { who: id, name, flags, height, spc_param })
    }

    /// `Host::command_target`: the character the action button would act
    /// on (`cmndTarget`), its base type flags and id.
    pub fn command_target_ref(&self) -> Option<piney_event::host::CharRef> {
        let id = self.targeting.target?;
        let types = self.char_info(id)?.flags;
        Some(piney_event::host::CharRef { handle: id.handle(), types, code: self.base_id(id)? })
    }

    /// `ccCheckTarget(t)` for a character the scripts hold.
    pub fn target_alive(&self, t: &piney_event::host::CharRef) -> bool {
        CharId::from_handle(t.handle).is_some_and(|id| self.listed(id))
    }

    /// `hold type code` (Some) / `hold_end` (None): the event's
    /// `ccThEvHold` task started (unless one runs) or deleted.
    pub fn set_event_hold(&mut self, target: Option<(i16, i16)>) {
        match target {
            Some((ty, code)) => piney_battle::evparty::hold(&mut self.combat.ev_hold, ty, code),
            None => piney_battle::evparty::hold_end(&mut self.combat.ev_hold),
        }
    }

    /// `battle_ready` (`ccEvent::Execute` case 163): `game.inBattleDist =
    /// -1.0`.
    pub fn battle_ready(&mut self) {
        piney_battle::evparty::battle_ready(&mut self.combat.battle.dist);
    }

    /// `remove 5|6 code` (`ccEvent::Execute` case 13): the enemy
    /// `GetEnemy(code)` finds deleted from the entry control
    /// (`deleteEnemy`). `remove -1` (`deleteAllObject`) is not ported.
    pub fn remove_entry(&mut self, ty: i16, code: i16) -> bool {
        if !matches!(ty, 5 | 6) || !self.combat.started {
            return false;
        }
        let info = self.task_info();
        let mut x = tasks(
            &mut *self.area,
            &mut self.camera,
            (&mut self.carry.state.save, &mut self.carry.state.main.gens),
            (&mut self.carry.blur, &mut self.carry.spc),
            CamPad::default(),
            &info,
        );
        let removed = self.combat.with_entry_cx(&mut x, |ctrl, cx| piney_battle::evparty::remove_enemy(ctrl, cx, code));
        if let Some(e) = removed
            && self.command_target() == Some(e)
        {
            self.targeting.set_target(None);
        }
        removed.is_some()
    }

    /// A treasure box of gimmick row `row` (0 a box, 1 a trapped one)
    /// put in Kite's room at `pos` facing `dirc`, holding `item` (-1 a
    /// draw), its trap `trap` (`param[2]`: 0-2, else the box rolls one), as
    /// `DUNGEON::SetItemBox` puts a story row's; its scene index. For tests
    /// and tools: the areas put their own.
    pub fn put_box(&mut self, row: i32, pos: V4, dirc: F, item: i32, trap: i32) -> Option<usize> {
        if !self.combat.started {
            return None;
        }
        let mut ep = piney_battle::enemy::entry::entry_param_clear();
        ep.pos = pos;
        ep.dirc = [0, 0, dirc, 0];
        ep.ty = 1;
        ep.id = row;
        ep.area = 2;
        ep.floor = self.carry.scene.floor;
        ep.block = self.carry.scene.block;
        ep.ent_root = 0;
        ep.area_num = self.carry.scene.dungeon;
        ep.param[1] = item;
        ep.param[2] = trap;
        self.with_tasks(|c, x| c.entry_object(x, &mut ep))
    }

    /// `enemy_put enemy posnum` (case 74, main 0x001af028): the enemy
    /// `GetEnemy(enemy)` finds to the event position (its place, and its
    /// heading `(0, 0, rot, 1)`), from the positions the event set.
    pub fn enemy_put(&mut self, enemy: i16, pos: V4, dirc: Option<F>) -> bool {
        let c = &mut self.combat;
        let Some(e) = piney_battle::evparty::get_enemy(&c.ctrl, &c.scene, i32::from(enemy)) else { return false };
        c.scene.chars[e].pos = pos;
        if let (Some(d), Some(Some(f))) = (dirc, c.foes.get_mut(e)) {
            f.dirc = [0, 0, d, ONE];
        }
        true
    }

    /// The event's positions as the area's set-up took them
    /// (`eventMng.evPos`).
    pub fn event_positions(&self) -> &[piney_battle::enemy::entry::EvPos] {
        &self.event_entries.2
    }

    /// `player_skill`'s set-up (main 0x001b1f04,
    /// [`piney_battle::evparty::player_skill_begin`]): the menu's members
    /// in `menu`, `cmndTargetFix` here, the command target's box withheld.
    pub fn player_skill_begin(&mut self, menu: &mut piney_battle::evparty::SkillMenu) {
        menu.cmnd_target_fix = i32::from(self.targeting.fix);
        let t = self.command_target();
        piney_battle::evparty::player_skill_begin(menu, t, &mut self.combat.ctrl, &mut self.combat.foes);
        self.targeting.fix = menu.cmnd_target_fix != 0;
    }

    /// `player_skill`'s wait: while the command target is alive.
    pub fn player_skill_busy(&self) -> bool {
        piney_battle::evparty::player_skill_busy(&self.combat.scene, self.command_target())
    }

    /// One frame of `player_skill`: with no skill of Kite's running
    /// (`ccSkillCheck(plw)` 0), the pad's push against the save's confirm
    /// button (+0x840e) sets `plAttack` and asks `ccSkillRequest(plw,
    /// cmndTarget, 1)`. The rules are asked of that button too.
    pub fn player_skill_step(&mut self, pad: &Pad, menu: &mut piney_battle::evparty::SkillMenu) {
        let c = &self.combat;
        let Some(k) = c.kite else { return };
        let act = c.scene.chars[k].spc_char.act_num;
        let check = c.skills.borrow().check(&c.data.t, &c.scene, k, act);
        let ok = self.carry.state.save.i16(offset::ASSIGN_PAD_OK);
        let button = i32::from(ok) as u32;
        let press = crate::rules::Press {
            pushed: pad.push.bits() & button != 0,
            held: pad.direct.bits() & button != 0,
            target: self.targeting.target.and_then(|t| Some((t, c.scene.chars[c.scene_of(t)?].ty() as u32))),
            in_battle: c.battle.in_battle != 0,
        };
        let pushed = crate::rules::action_button(&self.combat, self.cast.npcs(), &mut self.carry.state, press);
        let step = piney_battle::evparty::player_skill_step(check, if pushed { button } else { 0 }, ok);
        if piney_battle::evparty::player_skill_apply(menu, step) {
            let t = self.command_target();
            self.combat.skill_request(&mut self.carry.state.main.gens, k, t, 1);
        }
    }

    /// `player_skill`'s end: the command target let go, the panels and the
    /// minimap fading out.
    pub fn player_skill_end(&mut self, menu: &mut piney_battle::evparty::SkillMenu) {
        piney_battle::evparty::player_skill_end(menu);
        self.targeting.fix = menu.cmnd_target_fix != 0;
    }

    /// `present`/`absent` of types 5 and 6 (`g_entCtrl`'s enemies) and 20
    /// (its gimmicks): one whose base type has bit `ty` and whose id is
    /// `code`.
    pub fn entry_present(&self, gimmicks: bool, ty: i16, code: i16) -> bool {
        let c = &self.combat;
        let k =
            if gimmicks { piney_battle::enemy::entry::Kind::Gimmick } else { piney_battle::enemy::entry::Kind::Enemy };
        c.ctrl.list(k).into_iter().any(|i| {
            let ch = &c.scene.chars[i];
            ch.ty() & (1 << (ty & 31)) != 0 && ch.id() == code
        })
    }

    /// `no_entries`: `g_entCtrl.enNum` and `mcNum` are 0.
    pub fn no_entries(&self) -> bool {
        let l = &self.combat.ctrl.lists;
        l[0].num == 0 && l[1].num == 0
    }

    /// The event's `no_active` (INF `CheckOpen` 0x001a8614-0x001a86d4):
    /// `ccCheckActiveObject()` (no enemy and no circle switched on), and no
    /// gimmick on `gimHead`'s list switched on (`objFlag`) whose base type
    /// has bit 20 (a Gott statue) and that is still on the command list
    /// (`cmndFlag` clear): the room's statue holds it until opened.
    pub fn no_active_object(&self) -> bool {
        no_active(&self.combat.ctrl, &self.combat.foes) && self.unopened_statue().is_none()
    }

    /// The gimmick switched on (`objFlag`) and still on the command list
    /// (`cmndFlag` clear) nearest `at` (x, y): a box not yet opened, a
    /// statue; its scene index.
    pub fn unopened_gimmick_near(&self, at: [f32; 2]) -> Option<usize> {
        let c = &self.combat;
        let dist = |i: usize| {
            let p = c.scene.chars[i].pos.map(f32::from_bits);
            (p[0] - at[0]).hypot(p[1] - at[1])
        };
        c.ctrl
            .list(piney_battle::enemy::entry::Kind::Gimmick)
            .into_iter()
            .filter(|&i| c.ctrl.entry_obj(i).is_some_and(|o| o.obj_flag && !o.cmnd_flag) && i < c.scene.chars.len())
            .min_by(|&a, &b| dist(a).total_cmp(&dist(b)))
    }

    /// A Gott statue switched on (`objFlag`) and still on the command list
    /// (`cmndFlag` clear), not yet opened: its scene index.
    pub fn unopened_statue(&self) -> Option<usize> {
        let c = &self.combat;
        c.ctrl.list(piney_battle::enemy::entry::Kind::Gimmick).into_iter().find(|&i| {
            c.ctrl.entry_obj(i).is_some_and(|o| o.obj_flag && !o.cmnd_flag)
                && c.scene.chars.get(i).is_some_and(|ch| ch.ty() & IDOL_TYPE != 0)
        })
    }

    /// `open_door` (`ccEvent::Execute` case 158, main 0x001b218c):
    /// `DUNGEON::OpenDoor(game.floor, game.block)`; nothing in a field.
    pub fn open_door(&mut self) {
        let (f, b) = (self.carry.scene.floor, self.carry.scene.block);
        if let (Ok(f), Ok(b)) = (usize::try_from(f), usize::try_from(b)) {
            self.area.open_door(f, b);
        }
    }

    /// `radiator rtype type code x y z roty rotz` (case 45, main
    /// 0x001ac7c8): the character `type code` names (`1 << type`: 4
    /// `GetSpc`, 0x18 `GetNpc`, 0x60 `GetEnemy`, else
    /// `ccCheckTargetTypeId`), then `entryObject(ep, 1)` of gimmick row 19
    /// at (10 x, 10 y, 10 z) turned (0, `DEG2RAD(roty)`, `DEG2RAD(rotz)`),
    /// `entRoot` 0, `param[2]` `rtype`, `param[3]` the character: with
    /// `rtype` 0 the rays at its right hand ([`piney_battle::gimmick::gimetc`]).
    pub fn radiator(&mut self, rtype: i16, ty: i16, code: i16, [x, y, z]: [i16; 3], [roty, rotz]: [i16; 2]) {
        use piney_battle::geom::deg2rad;
        let user = self.ev_party(|p| p.radiator_user(ty, code));
        let s = self.carry.scene;
        let mut ep = piney_battle::enemy::entry::entry_param_clear();
        let k = |v: i16| ee::mul(0x4120_0000, ee::from_int(i32::from(v)));
        (ep.pos[0], ep.pos[1], ep.pos[2]) = (k(x), k(y), k(z));
        (ep.dirc[0], ep.dirc[1], ep.dirc[2]) = (0, deg2rad(roty), deg2rad(rotz));
        (ep.ty, ep.id, ep.area) = (1, 19, s.area);
        if let Some(n) = match s.area {
            0 => Some(s.town),
            1 => Some(s.field),
            2 => Some(s.dungeon),
            _ => None,
        } {
            ep.area_num = n;
        }
        (ep.floor, ep.block, ep.ent_root) = (s.floor, s.block, 0);
        ep.param[2] = i32::from(rtype);
        ep.param[3] = piney_battle::gimmick::gimetc::rad_user_param(user);
        let info = self.task_info();
        let mut x = tasks(
            &mut *self.area,
            &mut self.camera,
            (&mut self.carry.state.save, &mut self.carry.state.main.gens),
            (&mut self.carry.blur, &mut self.carry.spc),
            CamPad::default(),
            &info,
        );
        self.combat.entry_object_n(&mut x, &mut ep, 1);
    }

    /// `close_door` (case 159, main 0x001b21cc): `DUNGEON::CloseDoor2`, the
    /// doors' closing counted down by `MoveDoor`; nothing in a field.
    pub fn close_door(&mut self) {
        self.area.close_door2();
    }

    /// An event's party instruction over the battle's characters
    /// ([`piney_battle::evparty::EvParty`]); a character taken off the
    /// command lists that was the command target lets it go
    /// (`ccChangeCmndTarget(0)`).
    fn ev_party<R>(&mut self, f: impl FnOnce(&mut piney_battle::evparty::EvParty) -> R) -> R {
        let ids = std::array::from_fn(|i| self.carry.gcmn.spcs.registry[i].id);
        let roster = self.combat.roster(ids);
        let area = self.carry.scene.area;
        let positions = self.event_entries.2.clone();
        // A Root Town's markers (`markerEvTbl`'s dummies); from Mutation on
        // ccEntryEventMng leaves a character where it stands for a marker
        // of 99 or more (MUT main 0x001cba88).
        let markers: Vec<Option<(V4, F)>> = match area {
            kind::TOWN => {
                let n = piney_data::tables::world::of(self.volume).markers.len();
                let late = self.volume.later();
                (0..n as i16).map(|m| if late && m >= 99 { None } else { self.marker_bits(m) }).collect()
            }
            _ => Vec::new(),
        };
        let town_marker = |m: i16| usize::try_from(m).ok().and_then(|i| markers.get(i).copied().flatten());
        // GetNpc on the cast's NPCs (a Root Town's are not the battle's).
        let cast = &self.cast;
        let npc_pos = |code: i32| cast.npcs()?.get_npc(code).map(|n| n.core().ch.pos);
        let hits = &mut self.area.core_mut().hits;
        let (r, out) = self.combat.with_ev_party(
            hits,
            &mut self.camera,
            area,
            &roster,
            combat::EvPlaces { positions: &positions, town_marker: &town_marker, npc_pos: &npc_pos },
            f,
        );
        for o in out {
            if let piney_battle::enemy::entry::Out::DeleteCmnd(c) = o
                && self.command_target() == Some(c)
            {
                self.targeting.set_target(None);
            }
        }
        r
    }

    /// `ccThEvHold` (priority 33), after the event and before the menus
    /// and the camera: the `hold` instruction starts it in any area (INF
    /// main 0x001b0a00, `ccEvent::Execute`, no area test).
    pub(crate) fn ev_hold_task(&mut self) {
        let area = self.carry.scene.area;
        let hits = &mut self.area.core_mut().hits;
        let bounds = Combat::bounds(area, hits);
        self.combat.ev_hold_frame(&mut self.carry.state.main.gens, hits, bounds);
    }

    /// The tasks' frame.
    fn frame(&mut self, pad: &Pad, ctx: &mut Ctx, drawn: bool, fades: &mut dyn crate::grunty::race::RaceHost) {
        let awake = !self.asleep;
        let ctrl_done = std::mem::take(&mut self.ctrl_done);
        let cpad = CamPad::from_pad(pad);
        if awake {
            if !ctrl_done {
                self.with_cast(|c, w| w.game_ctrl(pad, c));
            }
            self.with_cast(|c, w| w.event_camera_task(c, &cpad));
            self.ev_hold_task();
            // ccThCamera (40): cameraMain with Kite's heading.
            let mut mode = self.carry.state.save.u8(offset::CAMERA_MODE) as i8;
            let heading = self.player().dirc()[2];
            let wiped = self.combat.annihilated();
            let cancel = self.carry.state.save.assign_pad_cancel();
            // An open menu keeps L2 from the camera, but in the saddle from
            // America's Mutation on (`pgRideFlag`, MUT main 0x00160e38).
            let idle = !self.menu_open || self.volume.after_japan() && self.pg_ride();
            self.camera.main(&cpad, cancel, heading, idle, wiped, &mut mode);
            self.carry.state.save.set_u8(offset::CAMERA_MODE, mode as u8);
            // A leaver's task wakes to its exit (set by an earlier frame's
            // ccFellow::Main) and ends before its Main would run.
            self.fellows_gone();
            self.lights_before = Some(self.light_sources());
            // ccThSpc .. ccThParticle: the battle's tasks, the cast's at the
            // entry control's slot.
            self.with_cast(|c, w| w.combat_frame(&cpad, c, fades));
            self.carry.lead = self.combat.led_by();
            if std::mem::take(&mut self.combat.enter) {
                self.enter_place();
            }
        }
        // Not the game's: an open eye's own matrices, whoever made the last.
        if let Some(eye) = self.eye {
            self.camera.set(crate::eye::raw(eye.at));
        }
        // Optional Deck view only. Combat, collision and the listener have
        // already taken the stock camera. Restore it before particle updates.
        let base = (self.camera.world_view, self.camera.world_screen);
        let adjusted = crate::deck_probe::projection(
            &self.camera,
            self.carry.scene.area,
            awake && drawn && !self.menu_open && self.eye.is_none(),
        );
        if let Some(m) = adjusted {
            (self.camera.world_view, self.camera.world_screen) = m;
        }
        let to_screen = draw::screen(&self.camera.world_screen);
        if self.solids {
            let eye = self.eye();
            let shown = crate::eye::drawn(&self.area.core().hits.faces(eye.at), &eye, to_screen);
            ctx.layers.prepend(draw::EFF_LAYER, shown.into_iter().collect());
        }
        // WORLD_MAN::GO's shadow packets, the area's distant light their
        // direction (SetLightDirection, copied at GO), sysLayer's view.
        ctx.layers.shadows = draw::go_shadows(&self.area.core().lights, self.camera.sight());
        let lights = &self.area.core().lights;
        self.fx.set_fog(lights.aired(lights.fog));
        self.draw_cast(ctx, to_screen, awake);
        self.with_fx_view(|fx, view| fx.draw(view, ctx));
        // ccThFieldDisp (96): WORLD::Draw or DUNGEON::Draw - drawn from the
        // tasks' second frame; what they step (and the hit list a field's
        // passes leave) only while awake.
        if drawn {
            let player = self.player().pos();
            // A story map's message closed, for its scene while awake.
            let message_closed = awake && std::mem::take(&mut self.story_message_closed);
            let (ctrl, foes) = (&self.combat.ctrl, &self.combat.foes);
            let clear = |f: i32, b: i32| room_clear(ctrl, foes, f, b);
            let mut cx = Disp {
                layers: &mut ctx.layers,
                to_screen,
                player,
                odd: self.count & 1 != 0,
                awake,
                cc: &mut self.carry.state.main.gens.cc,
                carried: Carried {
                    field_rand: &mut self.carry.state.main.field_rand,
                    statics: &mut self.carry.state.main.statics,
                    ambient: &mut self.carry.state.main.ambient,
                    move_tex: &mut self.carry.state.gcmn.move_tex,
                },
                save: &self.carry.state.save,
                clear_all: no_active(ctrl, foes),
                clear: &clear,
                camera: &mut self.camera,
                server: self.carry.scene.server,
                message_closed,
                sprites: Vec::new(),
                events: Vec::new(),
                story: Vec::new(),
                path_map: false,
            };
            self.area.disp(&mut cx);
            let Disp { mut sprites, events, story: story_out, path_map, .. } = cx;
            self.path_map |= path_map;
            // The symbols' fires (ccSymFire::main's ccEff::Draw on layer 3):
            // EFF_x008 of XGSYMBOL.CCS, Init(chunk, 0); then the enemies'
            // breaths' flames, all with the area's own sprites.
            sprites.extend(self.combat.symbol_fires.iter().map(|&(pos, pattern, scale, colour)| {
                let fire = piney_battle::gimmick::SYMBOL_FIRE;
                EffSprite {
                    scale,
                    colour: Some(colour),
                    ..EffSprite::new("xgsymbol", fire, pos, pattern, crate::draw::EFF_LAYER, EffState::NO_FOG)
                }
            }));
            let (flames, mut smoke) = self.combat.breath_draws();
            sprites.extend(flames);
            self.fx.sprites(&sprites, &self.camera, ctx);
            // The area's smoke and the breaths' bursts for ccThParticle; the
            // rest of its calls (thunder, steam, TOBJ's hum, the
            // doors) for the runtime.
            if awake {
                let mut puffs: Vec<MapEvent> = events.iter().filter(|e| e.is_smoke()).copied().collect();
                puffs.extend(smoke.drain(..).map(MapEvent::Smoke));
                crate::deck_probe::observe(|p| p.smoke += puffs.len());
                self.fx.smoke(&puffs);
            }
            self.ambient_calls.extend(events.into_iter().filter(|e| !e.is_smoke()));
            for r in story_out {
                self.story_request(r);
            }
        }
        if adjusted.is_some() {
            (self.camera.world_view, self.camera.world_screen) = base;
        }
        // ccThParticle (98): the smoke just started moves this frame.
        if awake {
            self.with_cast(|c, w| w.particle_task(&cpad, c));
        }
        if let Some(m) = adjusted {
            (self.camera.world_view, self.camera.world_screen) = m;
        }
        self.with_fx_view(|fx, view| fx.draw_particles(view, ctx));
        if adjusted.is_some() {
            (self.camera.world_view, self.camera.world_screen) = base;
        }
    }

    /// The effects' view of the battle (its scene, entry control, actors,
    /// the camera and the map's bounds), lent to `f` with the effects.
    pub(crate) fn with_fx_view(&mut self, f: impl FnOnce(&mut dyn FieldFx, &FxView)) {
        let area = self.carry.scene.area;
        let bounds = Combat::bounds(area, &self.area.core().hits);
        let c = &self.combat;
        let view = FxView { scene: &c.scene, ctrl: &c.ctrl, cast: &c.cast, camera: &self.camera, bounds, kite: c.kite };
        f(&mut *self.fx, &view);
    }

    /// `ccThParticle` (98) over the battle, after the area's draw (96).
    pub(crate) fn particle_task(&mut self, cpad: &CamPad, cast: &mut dyn cast::Cast) {
        let info = self.task_info();
        let mut x = tasks(
            &mut *self.area,
            &mut self.camera,
            (&mut self.carry.state.save, &mut self.carry.state.main.gens),
            (&mut self.carry.blur, &mut self.carry.spc),
            *cpad,
            &info,
        );
        x.spcs = Some(&mut self.carry.gcmn.spcs);
        x.own = Some(&*cast);
        self.combat.particle_task(&mut x, self.fx.tasks());
    }

    /// What a story map's scene asked: `MenuBan` / `MenuClr` (the camera's
    /// and the party's part here, the menus' for the game), its message (for
    /// the game to open and check), `ChangeArea`.
    fn story_request(&mut self, r: crate::story_map::StoryRequest) {
        use crate::story_map::StoryRequest;
        match r {
            StoryRequest::MenuBan(on) => {
                self.menu_ban_camera(on);
                self.menu_ban_party(on);
                self.requests.push(Request::Story(r));
            }
            StoryRequest::Message { .. } => self.requests.push(Request::Story(r)),
            StoryRequest::ChangeArea(a, n) => self.change_area(a, n),
            StoryRequest::PanelStatus(_) => self.requests.push(Request::Story(r)),
        }
    }

    /// The story map's message (`ccMsg->Check(0)` answered): its scene
    /// goes on next time it runs.
    pub fn story_message_closed(&mut self) {
        self.story_message_closed = true;
    }

    /// The battle's tasks over the area's collision and the camera (the
    /// entry control set up first if [`World::entry_setup`] has not
    /// run), the cast's NPC list ending `ccThEntryCtrl`'s slot (64).
    pub(crate) fn combat_frame(
        &mut self,
        cpad: &CamPad,
        cast: &mut dyn cast::Cast,
        fades: &mut dyn crate::grunty::race::RaceHost,
    ) {
        self.entry_setup(cpad, cast);
        // The ride's slot (49, after Kite's) reads the cast's tasks (a
        // town's Flag Race, 63) as they left them last frame.
        self.combat.ride.race = cast.race_ride();
        let info = self.task_info();
        // Kyvia's disc as the boss reads it this frame (`IsMove`,
        // `discPrevPos`, `DMY_marker01`).
        if let (Some(r), Some(d)) = (self.combat.boss.as_mut(), self.area.report().disc) {
            r.disc = d;
        }
        // scFadeDef as the frame starts (Kyvia's fourth fight's CheckFade).
        if let Some(r) = self.combat.boss.as_mut() {
            r.disc.fades = self.fades;
        }
        let mut x = tasks(
            &mut *self.area,
            &mut self.camera,
            (&mut self.carry.state.save, &mut self.carry.state.main.gens),
            (&mut self.carry.blur, &mut self.carry.spc),
            *cpad,
            &info,
        );
        x.path_map = std::mem::take(&mut self.path_map);
        // resignParty and disbandSpc of a member leaving (remote command 5)
        // on the one registry and party, as in a town.
        let before = self.carry.gcmn.spcs.party();
        x.spcs = Some(&mut self.carry.gcmn.spcs);
        x.rules = Some(&mut self.carry.state.rules);
        let first = self.combat.shows.len();
        let done = self.combat.frame_to_entry(&mut x);
        drop(x);
        cast.entry_slot(self, fades);
        if let Some(done) = done {
            let infection = self.infection();
            let mut x = tasks(
                &mut *self.area,
                &mut self.camera,
                (&mut self.carry.state.save, &mut self.carry.state.main.gens),
                (&mut self.carry.blur, &mut self.carry.spc),
                *cpad,
                &info,
            );
            x.spcs = Some(&mut self.carry.gcmn.spcs);
            x.own = Some(&*cast);
            x.rules = Some(&mut self.carry.state.rules);
            self.combat.frame_from_entry(&mut x, self.fx.tasks(), done);
            drop(x);
            if self.infection() != infection {
                self.rules_infection(infection, piney_rules::hook::InfectedBy::Felled);
            }
        }
        // Kite's effTransfers, asked of the game too.
        let transfers = self.combat.shows[first..]
            .iter()
            .filter(|s| matches!(s, Show::Kite(_, piney_battle::party::kite::Out::Transfer)))
            .count();
        for _ in 0..transfers {
            self.requests.push(Request::Game(crate::Request::Transfer));
        }
        if self.carry.gcmn.spcs.party() != before {
            self.combat.set_party(self.carry.gcmn.spcs.party());
        }
        // What the boss asked of the map: EVENTAREAB8::Move from its
        // CheckDiscMove, field 8's last stage's clump switched by
        // Corbenik's lasers, field 12's body[n] hits from Kyvia's fourth
        // fight's gates.
        if let Some(r) = self.combat.boss.as_mut() {
            let mut signals = Vec::new();
            if std::mem::take(&mut r.disc_next) {
                signals.push(Signal::DiscMove);
            }
            signals.extend(std::mem::take(&mut r.arena_clump).into_iter().map(Signal::StageClump));
            signals.extend(std::mem::take(&mut r.body_hits).into_iter().map(|(n, on)| Signal::BodyHit(n, on)));
            signals.into_iter().for_each(|s| self.area.signal(s, &mut self.carry.state.main.field_rand));
        }
    }

    /// `ccThEntryCtrl`'s first slice (gcmn 0x00431970, before its first
    /// `Breath`): `restoreEntry`, `WORLD_MAN::EntryGimmick` and
    /// `ccEntryEventMng` (whose `DUNGEON::CloseDoor` shuts the room's doors for
    /// each event entry in a dungeon), on the frame of [`Phase::Play`] 0, before
    /// the event's first pass that plays; so event 4's trap room opens its doors
    /// then to shut them on camera a frame later.
    fn entry_setup(&mut self, cpad: &CamPad, cast: &mut dyn cast::Cast) {
        if !self.combat.started {
            let registry = self.event_registry();
            let (mc, en, pos) = self.event_entries.clone();
            // restoreEntry and WORLD_MAN::EntryGimmick (a dungeon's kept list
            // and gimmicks, a field's foods and objects).
            let mut entries = self.area.entries(&self.carry.scene, &mut self.carry.world_man);
            // restoreEntry (gcmn 0x00431070) takes g_entryList whatever the
            // area; only a dungeon's next room finds objects in it.
            let list = std::mem::take(&mut self.carry.entry_list);
            if let Some(d) = entries.dungeon.as_mut() {
                (d.kept, d.actors) = (list.kept, list.actors);
                self.rules_entries(d);
            }
            let info = self.task_info();
            let roster = self.combat.roster(std::array::from_fn(|i| self.carry.gcmn.spcs.registry[i].id));
            // A Root Town's markers (`markerEvTbl`'s dummies), for
            // `ccEntryEventMng`'s reads ([`piney_battle::marker::Markers`]).
            let town: Vec<Option<(V4, V4)>> = match self.carry.scene.area {
                kind::TOWN => (0..crate::event::MARKERS).map(|m| self.marker_dummy(m)).collect(),
                _ => Vec::new(),
            };
            // An event's NPC: its row made as its class onto the cast's
            // NPC list, with the walking PCs' state outside the towns.
            let (archive, volume, scene, player) =
                (self.archive.clone(), self.volume, self.carry.scene, self.player().pos());
            let mut files = crate::town::pc::Files::new();
            let mut npcs = cast.npcs_mut();
            let mut npc = |hits: &mut crate::hit::Hits, cc: &mut piney_battle::rand::Genrand, e: [i16; 4], at| {
                let Some(npcs) = npcs.as_deref_mut() else { return };
                let row = usize::try_from(e[1]).ok().and_then(|r| crate::chara::npc::NpcRow::of(volume, r).ok());
                let Some((row, class)) = row.and_then(|r| r.event_class(e[0], volume).map(|c| (r, c))) else { return };
                let outside = || crate::town::pc::TownPcs::outside(volume, scene.area, scene.town);
                let made = match class {
                    crate::chara::npc::EventClass::Pc => npcs.pcs_or(outside).map(|_| ()),
                    crate::chara::npc::EventClass::Merchant => Ok(()),
                }
                .and_then(|()| {
                    let mut cx = NpcCast { archive: &archive, hits, town: scene.town, player };
                    npcs.enter_event(&mut cx, &mut files, &row, class, cc, Some(at))
                });
                if let Err(err) = made {
                    tracing::warn!("the event's NPC entry {} {}: {err}", e[0], e[1]);
                }
            };
            let mut x = tasks(
                &mut *self.area,
                &mut self.camera,
                (&mut self.carry.state.save, &mut self.carry.state.main.gens),
                (&mut self.carry.blur, &mut self.carry.spc),
                *cpad,
                &info,
            );
            let markers = piney_battle::marker::Markers {
                area: scene.area,
                positions: &pos,
                kite: crate::ee::VF0,
                town: &|m| town.get(usize::try_from(m).ok()?).copied().flatten(),
                stand_from_99: volume.later(),
            };
            let entered = self.combat.start_entries(
                &mut x,
                &combat::EventEntries {
                    registry: &registry,
                    entries_mc: &mc,
                    entries: &en,
                    markers: &markers,
                    roster: &roster,
                },
                entries,
                &mut self.carry.state.main.field_rand,
                &mut npc,
                &mut self.carry.state.rules,
            );
            drop(x);
            cast.placed(self);
            // The boss's task (66) its `entry 7` started, in its first pass
            // after the entry control's slice: the boss at the arena's
            // centre (DMY_center01).
            if let Some(code) = entered.boss {
                self.start_boss(code);
            }
            let n = mc.iter().filter(|e| e[0] >= 0).count() + en.iter().filter(|e| matches!(e[0], 5 | 6)).count();
            let (f, b) = (self.carry.scene.floor, self.carry.scene.block);
            if let (Ok(f), Ok(b)) = (usize::try_from(f), usize::try_from(b)) {
                for _ in 0..n {
                    self.area.close_door(f, b);
                }
            }
        }
    }

    /// The `near_marker` condition's distance:
    /// `ccGetDist(ccTransPosW2P(pos), plw->posP)` (`ccEvent::CheckOpen`,
    /// main 0x001a7d9c), `ccPlayer::W2PPos` (gcmn 0x0059b5a0) wrapping
    /// through `WORLD_MAN`'s bounds in every area (a town's +-24000). Kite's
    /// place and `posP` are the battle's character's; `posP` is
    /// `FZeroPosition` with his ground height, or a carrier's move this
    /// frame while he rides one (worklog 328).
    pub fn player_distance(&self, pos: V4) -> F {
        let b = Combat::bounds(self.carry.scene.area, &self.area.core().hits);
        let c = &self.combat;
        let kite = c.party.played(c.kite).and_then(|k| c.scene.chars.get(k));
        let p = kite.map_or(self.player().pos(), |k| k.pos);
        let at = piney_battle::party::kite::w2p_pos(&b, p, pos).0;
        piney_data::cc::get_dist(self.volume, at, kite.map_or([0, 0, p[2], ONE], |k| k.pos_p))
    }

    /// `ccStoreSpcCondition()` as the next scene's `ccSetupGameCtrl` runs
    /// it: the party's characters (Kite and the members this area built)
    /// stored in the registry's `storeCondition` for the next area.
    pub fn store_conditions(&mut self) {
        let c = &self.combat;
        self.carry.gcmn.spcs.store_conditions(c.members.iter().map(|&(id, who)| (id, &c.scene.chars[who])));
    }

    /// `ccRestoreSpcCondition`'s test in this scene
    /// ([`crate::chara::party::restores_condition`]).
    fn restores_conditions(&self) -> bool {
        let scene = &self.carry.scene;
        let es39 = self.carry.state.save.u8(offset::EVENT_STATUS + 39) as i8;
        crate::chara::party::restores_condition(self.volume, scene.area, scene.area_prev, scene.field, es39)
    }

    /// Who stands here ([`cast::Cast`]; tests see its type through
    /// `<dyn Cast>::get`).
    pub fn cast(&self) -> &dyn cast::Cast {
        &*self.cast
    }

    /// A method of the cast with the world lent to it (the cast is out of
    /// its place meanwhile: what it calls of the world finds no cast).
    fn with_cast<R>(&mut self, f: impl FnOnce(&mut dyn cast::Cast, &mut World) -> R) -> R {
        let mut c = std::mem::replace(&mut self.cast, cast::Lineup::Lent(cast::Lent));
        let r = f(&mut *c, self);
        self.cast = c;
        r
    }

    /// Entered from a field or dungeon whose own tasks ran under
    /// `ccSetupGameCtrl`'s fade out (the session drew it over them): the
    /// set-up goes on from the frames held black, as it would after the
    /// fade. Its `ccSoundFadeOut` went with the session's fade.
    pub fn skip_fade_out(&mut self) {
        if let Phase::FadeOut(_) = self.phase {
            self.phase = Phase::Hold(0);
            self.requests.retain(|r| *r != Request::Game(crate::Request::SoundFadeOut));
            let off = self.carry.scene.sound_off();
            self.requests.push(Request::Game(off));
        }
    }

    /// `ccMenuCtrl::SetMerchantCamera()` (gcmn 0x005269d0) as a shop's
    /// menu opens on the NPC `who` (`cmndTarget`): the camera turned to
    /// it ([`crate::camera::Camera::set_merchant`]); a breeder's view is
    /// the one for `server` (`ccGame.server`). Anything but an NPC of the
    /// cast is left.
    pub fn set_merchant_camera(&mut self, who: CharId, server: i32) {
        let CharId::Npc(code) = who else { return };
        let Some(n) = self.cast.npcs().and_then(|l| l.get(code)) else { return };
        let c = n.core();
        let target = if c.row.flags & crate::chara::npc::TYPE_BREEDER != 0 {
            let Some(v) = crate::camera::breeder_view(self.volume, server) else { return };
            v
        } else {
            crate::camera::MerchantView::Char { pos: c.ch.pos, dirc: c.ch.dirc }
        };
        self.camera.set_merchant(target);
    }

    /// `ccChar::EntryAffect(who, plw, cmnd, p0, p1, 0)` from the menus: a
    /// battle character through its rules (a registered one's
    /// `ccFellow::Influence`, gcmn 0x0041bdb0: 14 and 15 greet Kite, 0
    /// ends it), else one of the cast's own.
    pub fn affect(&mut self, who: CharId, cmnd: i16, [p0, p1]: [i16; 2]) {
        match self.scene_index(who) {
            Some(i) => self.entry_affect(i, self.combat.kite, cmnd, [p0, p1, 0]),
            None => self.with_cast(|c, w| c.affect(w, who, cmnd, [p0, p1])),
        }
    }

    /// One of the menus' asks of the cast ([`cast::Ask`]).
    pub fn ask(&mut self, a: cast::Ask) -> bool {
        self.with_cast(|c, w| c.ask(w, a))
    }

    /// What the menus read of the cast's characters.
    pub fn seen(&self) -> cast::Seen {
        self.cast.seen([self.targeting.prev, self.targeting.target])
    }

    /// The set-up's `ccRegisterEventMng(0)` (between passes 0 and 2) over
    /// the event's `entry[16]` and `entryMc[16]` as pass 0 left them: kept
    /// for the enemy rows the entry control registers as its tasks start,
    /// and [`World::register_event_entries`] on `eventMng.registNpcNum`
    /// (`regist`, the event manager's: every area's file list calls it,
    /// `ccSetFileListTown`, `Field`, `Dungeon`, INF main 0x00169690 ..).
    pub fn set_registry_entries(&mut self, entries: EventEntries, regist: &mut i32) {
        self.registry_entries = Some(Box::new(entries));
        self.register_event_entries(&entries.0, regist);
    }

    /// [`register_event_npcs`] in this scene (from Mutation on not in
    /// story field 126), the walking PCs kept for `ccEntryEventMng`.
    fn register_event_entries(&mut self, entries: &[[i16; 4]; 16], regist: &mut i32) {
        if piney_battle::enemy::entry::registers_nothing(self.volume, self.carry.scene.field) {
            return;
        }
        let pool = (self.carry.scene.area == kind::TOWN).then(|| self.town_pool());
        let rows =
            register_event_npcs(&mut self.carry.gcmn.spcs, regist, entries, &mut self.carry.state.main.gens.cc, pool);
        if rows.is_some() {
            self.random_npcs = rows;
        }
    }

    /// `ccRegisterRandomNpc`'s pool in this Root Town, by `game.server`
    /// (MUT main 0x001cce50, QUA 0x001cac00).
    fn town_pool(&self) -> crate::town::pc::Pool {
        let server = self.carry.scene.server;
        crate::town::pc::Pool::of(&crate::town::pc::Tables::of(self.volume), server, &self.carry.state.save)
    }

    /// The stream instruction's file list reload in play (case 10, INF main
    /// 0x001aa0c8, MUT 0x001bf310, OUT 0x001b5600, QUA 0x001bce68: with
    /// `game.status` 5 and `area == areaPrev`): `ccRegisterEventMng(1)`
    /// before the stream, `ccRegisterEventMng(0)` after it, over the event's
    /// entries as they are then: the enemy rows anew, their looks loaded,
    /// and [`World::register_event_entries`] again on `regist`
    /// (`eventMng.registNpcNum`, which the event manager has grown by the
    /// town NPC entries).
    pub fn reload_file_list(&mut self, entries: EventEntries, regist: &mut i32) {
        self.registry_entries = Some(Box::new(entries));
        let registry = self.event_registry();
        let data = self.combat.data.clone();
        self.combat.reg.register_event_mng(&data.t, &data.st, &registry);
        if self.carry.scene.area != kind::TOWN {
            let rows = registered(&data, &registry);
            self.combat.cast.looks = load_looks(&self.archive, &data, &rows);
            self.combat.part_pats = self.combat.cast.looks.circle.as_ref().map_or(0, |c| c.pat_num);
        }
        if piney_battle::enemy::entry::registers_nothing(self.volume, self.carry.scene.field) {
            return;
        }
        self.register_event_entries(&entries.0, regist);
    }

    /// What `ccRegisterEventMng(0)` reads for its enemy rows in this scene.
    fn event_registry(&self) -> EventRegistry {
        let (scene, entries) = (&self.carry.scene, self.registry_entries.as_deref());
        event_registry(self.volume, &self.carry.world_man, scene, entries, self.ruled_foes.clone())
    }

    /// `ccEntryEventMng`'s step for an entry the cast places itself.
    pub fn event_entry(&mut self, e: [i16; 4]) -> bool {
        self.with_cast(|c, w| c.event_entry(w, e))
    }

    /// The event task idles this frame for the cast's tasks.
    pub fn holds_events(&self) -> bool {
        self.cast.holds_events()
    }

    /// `remove type code` (`ccEvent::Execute` 0x001aa290): type 2 takes a
    /// party member out of the party (`ccParty::DelMember` of its slot)
    /// and the registry (`ccSPC::DelSpc` of each slot with its id), off
    /// the area; 5 and 6 delete an enemy or object
    /// ([`World::remove_entry`]); -1 (`deleteAllObject`) is not ported.
    pub fn remove(&mut self, ty: i16, code: i16) -> bool {
        if ty != 2 {
            return self.remove_entry(ty, code);
        }
        let code = i32::from(code);
        self.with_party(|spcs, chars, _| {
            if let Some(s) = spcs.member_id.iter().position(|&m| m == code) {
                spcs.del_member(s as i32, chars);
            }
        });
        for i in 0..crate::chara::party::REGISTRY {
            if self.carry.gcmn.spcs.registry[i].id == code {
                self.carry.gcmn.spcs.del_spc(i);
            }
        }
        self.combat.drop_party_member(code, &mut self.area.core_mut().hits);
        self.combat.set_party(self.carry.gcmn.spcs.party());
        true
    }

    /// Whether the Administrator asked for `ccMenu.interNoiz = 2` since the
    /// last call.
    pub fn take_noise(&mut self) -> bool {
        std::mem::take(&mut self.noise)
    }

    /// The first pass of the tasks `ccBossEntryStart(code)` started:
    /// `ccThBossEffect`'s manager and `bossFunc[code]`'s boss (INF
    /// `ccThBoss01` gcmn 0x0047b340: new, then `Breath`), its look read.
    fn start_boss(&mut self, code: i32) {
        let look =
            match combat::boss::BossLook::load(&self.archive, code, self.combat.data.volume, self.carry.scene.field) {
                Ok(l) => piney_data::keyed::Shared::new(l),
                Err(e) => {
                    tracing::warn!("the boss's files: {e}");
                    return;
                }
            };
        let center = self.area.boss_centre().unwrap_or(self.player().pos());
        let disc = self.area.report().disc.unwrap_or_default();
        let env = piney_battle::chara::Env {
            count: self.count,
            menu_type: self.menu_type,
            area: self.carry.scene.area,
            ..piney_battle::chara::Env::default()
        };
        // ccThBoss08: Corbenik's third form once saveData +0x652f is 1.
        let third = self.carry.state.save.event_status(55) == 1;
        let arena = crate::combat::boss::BossArena { center, disc, third };
        self.combat.start_boss(&mut self.carry.state.main.gens, &look, arena, &env, &mut self.camera);
    }

    /// `worldman->eventArea->SwitchLayer()`.
    pub fn switch_layer(&mut self) {
        self.area.signal(Signal::SwitchLayer, &mut self.carry.state.main.field_rand);
    }

    /// `eventMng.bossEntry` and the boss task's parameter, for an event's
    /// `present 7` / `absent 7`: None before `entry 7`, 0 while it fights,
    /// 1 once it has exited.
    pub fn boss_task(&self) -> Option<i32> {
        self.combat.boss.as_ref().map(|b| i32::from(b.exit))
    }

    /// `eventMng.bossEntry`: the code of the boss the event entered.
    pub fn boss_entry(&self) -> Option<i32> {
        self.combat.boss.as_ref().map(|b| b.code)
    }

    /// What [`tasks`] copies of the field world.
    fn task_info(&self) -> TaskInfo {
        TaskInfo {
            scene: self.carry.scene,
            wm: self.carry.world_man,
            menu_type: self.menu_type,
            menu_forbid: self.menu_view.forbid,
            cmnd_target: self.targeting.target.is_some(),
            count: self.count,
            effect_sw: self.condition_fx,
            tint: if self.volume.revision() == Revision::InfJp { !self.event_running } else { self.condition_fx },
        }
    }

    /// The battle's characters where their frames left them: Kite and the
    /// members (`ccChar::Draw` after `SetMatrix_PosRotZYX`), the enemies at
    /// `dispEnemy`'s matrix, the magic portals; their weapon trails from
    /// their Main (none asleep, nor Kite's while his task sleeps on a
    /// town's Grunty), then the cast's. Each is lit by the group as the
    /// tasks before its draw left it ([`lights`]).
    fn draw_cast(&self, ctx: &mut Ctx, to_screen: glam::Mat4, awake: bool) {
        self.draw_rays(ctx);
        self.draw_trails(ctx);
        self.draw_boss(ctx, to_screen);
        let now = self.light_sources();
        let lit = lights::FrameLights::new(self, self.lights_before.as_ref().unwrap_or(&now));
        let held = lit.party();
        // The riding Grunty and Kite on it (ccThPucciguso's draws).
        self.combat.ride.draw(&mut ctx.layers, to_screen, &held);
        let looks = &self.combat.cast.looks;
        let party = |a: &crate::combat::Actor| matches!(a.look, Look::Kite | Look::Member(_));
        let asleep = |a: &crate::combat::Actor| a.look == Look::Kite && self.combat.kite_asleep;
        let mut drawn: Vec<_> = self.combat.cast.actors.iter().filter(|(_, a)| a.drawn && !asleep(a)).collect();
        drawn.sort_by_key(|(_, a)| !party(a));
        for (&who, a) in drawn {
            // Equal meshes can belong to different actors. Never bridge a
            // death transition or a recycled, relocated static prop.
            use piney_desktop::draw::shadow::sample::{Owner, scope};
            let _owner = scope(match a.look {
                Look::Enemy(row) => self
                    .combat
                    .scene
                    .chars
                    .get(who)
                    .map(|ch| Owner::Enemy(who, row, ch.cond[piney_battle::param::cond::DEAD] != 0)),
                Look::Gimmick(row) => Some(Owner::Object(who, row, a.ch.pos)),
                Look::Kite => Some(Owner::Party(who, -1)),
                Look::Member(row) => Some(Owner::Party(who, row)),
                _ => None,
            });
            let seen = match a.look {
                Look::Enemy(_) => Some(lit.enemy(who)),
                Look::Boss => Some(lit.boss()),
                Look::Circle | Look::Gimmick(_) | Look::Other => Some(lit.walk_object(who)),
                Look::Kite | Look::Member(_) => None,
            };
            let lights = seen.as_deref().unwrap_or(&held);
            match (a.look, &a.matrix) {
                // ccChar::Draw at dispEnemy's matrix, as it decided.
                (Look::Enemy(row), Some(m)) => {
                    if let (Some(l), Some((m2, alpha2)), Some(play2)) = (looks.enemy(row), &a.second_draw, &a.second) {
                        l.draw_second(&mut ctx.layers, to_screen, play2, m2, *alpha2, lights);
                    }
                    if let (Some(l), Some(how)) = (looks.enemy(row), &a.how) {
                        let foe = |layers: &mut _| l.draw(layers, to_screen, &a.ch.play, m, how, lights);
                        draw::shadow_env(&mut ctx.layers, how.shadow_alpha, how.shadow_length, |layers| {
                            layers.in_shape(l.stem(), self.foe_model(who), foe)
                        });
                    }
                }
                (Look::Enemy(_), None) => {}
                // The spring (ccGimEtc row 20): its water on refLayer at
                // the matrix it set, SetBlendType(4).
                (Look::Gimmick(20), Some(m)) => {
                    let mut t = draw::Target { layers: &mut ctx.layers, layer: draw::REF_LAYER, to_screen };
                    let look = BodyLook::new(1.0, lights);
                    a.ch.body.draw(&mut t, &a.ch.play, piney_data::vu0::to_mat4(m), &look);
                }
                (Look::Gimmick(20), None) => {}
                // A Grunty food: ccChar::Draw at SetMatrix_PosRotZYXScale's
                // matrix.
                (Look::Gimmick(_), Some(m)) => {
                    let shaded = a.ch.hit_attribute & crate::chara::char::SHADED != 0;
                    let look = BodyLook {
                        shaded,
                        clut_swaps: &a.swaps,
                        fog: a.ch.blend.into(),
                        ..BodyLook::new(ee::f(a.alpha), lights)
                    };
                    draw::char_shadow(&mut ctx.layers, a.shadow, a.ch.height, |layers| {
                        let mut t = draw::Target { layers, layer: draw::CHAR_LAYER, to_screen };
                        a.ch.body.draw(&mut t, &a.ch.play, piney_data::vu0::to_mat4(m), &look)
                    });
                }
                // ccMagicCircle::main's ccAnm::Draw on the effect layer
                // (the effects' when they draw the portals).
                (Look::Circle, _) => {
                    if !self.fx.draws_circles()
                        && let Some(c) = &looks.circle
                    {
                        c.draw(&mut ctx.layers, to_screen, &a.ch.play, [a.ch.pos, a.ch.dirc], a.alpha, lights);
                    }
                }
                // Kite's blades fading in after a gate hack.
                (Look::Kite, _) if a.arms.is_some() => {
                    let shaded = a.ch.hit_attribute & crate::chara::char::SHADED != 0;
                    let arms = a.arms.unwrap_or(1.0);
                    let alpha = ee::f(a.alpha);
                    let (p, d) = (a.ch.pos, a.ch.dirc);
                    draw::char_shadow(&mut ctx.layers, a.shadow, a.ch.height, |l| {
                        let look =
                            BodyLook { shaded, clut_swaps: &a.swaps, arms: Some(arms), ..BodyLook::new(alpha, lights) };
                        a.ch.body.draw_char(l, to_screen, &a.ch.play, p, d, &look)
                    });
                }
                // A boss's part at the matrix its PreDrawAnm set
                // (Corbenik's seeds, roots and eyes), in its blend.
                (Look::Boss, Some(m)) => {
                    let mut t = draw::Target { layers: &mut ctx.layers, layer: draw::CHAR_LAYER, to_screen };
                    let look = BodyLook {
                        clut_swaps: &a.swaps,
                        fog: a.ch.blend.into(),
                        ..BodyLook::new(ee::f(a.alpha), lights)
                    };
                    a.ch.body.draw(&mut t, &a.ch.play, piney_data::vu0::to_mat4(m), &look);
                }
                // ccChar::Draw with the character's blend (an affect's
                // tint: piros_colour on Piros).
                _ => {
                    let shaded = a.ch.hit_attribute & crate::chara::char::SHADED != 0;
                    let look = BodyLook {
                        shaded,
                        clut_swaps: &a.swaps,
                        fog: a.ch.blend.into(),
                        ..BodyLook::new(ee::f(a.alpha), lights)
                    };
                    let mut draw = || {
                        draw::char_shadow(&mut ctx.layers, a.shadow, a.ch.height, |layers| {
                            a.ch.body.draw_char(layers, to_screen, &a.ch.play, a.ch.pos, a.ch.dirc, &look)
                        })
                    };
                    if let Look::Gimmick(row @ (0 | 1)) = a.look {
                        piney_desktop::draw::shadow::sample::with_chest((who as u32, row, a.ch.pos), draw);
                    } else {
                        draw();
                    }
                }
            }
        }
        // ccSpcChar::ArmsEffect's Disp, from the party's Main.
        if awake {
            let trails = self.combat.cast.actors.values().filter(|a| party(a) && !asleep(a));
            for w in trails.filter_map(|a| a.weapon.as_ref()) {
                w.send(&mut ctx.layers, self.camera.sight());
            }
        }
        self.cast.draw(self, ctx, to_screen, &lit.npc_list());
    }

    /// The boss's own pictures besides its body: `DrawAfterImages` (each
    /// image the pose it was entered with in its blend, fading, on
    /// effLayer), its [`combat::boss::Picture`]s and the waves' `DrawParts`
    /// (`ANM_xx11wave`'s objects, on objLayer).
    fn draw_boss(&self, ctx: &mut Ctx, to_screen: glam::Mat4) {
        // The manager's blur: `SetReflex` and `MakePacket` on its layer, the
        // last frame's picture over the view (the task outlives the boss).
        if let Some(r) = self.combat.boss.as_ref().and_then(|r| r.reflex) {
            let s = piney_desktop::draw::noiz::Sampling::reflex(r.scale, r.turn, r.abgr);
            let view = piney_desktop::draw::noiz::EffView::sys(self.volume);
            ctx.layers.prepend(piney_battle::boss::blur::LAYER, vec![piney_render::Cmd::Prim(s.prim(&view))]);
        }
        let Some(run) = self.combat.boss.as_ref().filter(|r| !r.exit) else { return };
        let lights = &self.area.core().lights;
        // A ccAnm of the boss's file (Kyvia's arm): every object its clip
        // poses, lit, in the blend or else the draw environment's fog.
        let anm_draw = |ctx: &mut Ctx, layer, clip: &str, time, root, alpha, fog: Option<piney_render::Fog>, blend| {
            let file = &run.look.body.file;
            let Some(mut p) = crate::chara::pose::Play::new(file, clip) else { return };
            (p.time, p.posed) = (time, time);
            let lit = |world: glam::Mat4| crate::chara::kite::light_matrix(lights, world, false);
            let fog = match (fog, lights.depth_fog()) {
                (Some(f), _) => draw::Fogging::Const(f),
                (None, Some(d)) => draw::Fogging::Depth(d),
                (None, None) => draw::Fogging::None,
            };
            let fm = &**file;
            let mut t = draw::Target { layers: &mut ctx.layers, layer, to_screen };
            let a = AnimDraw { alpha, lights: Some(&lit), fog, blend, ..AnimDraw::new(fm, &p, root) };
            crate::town::anim_draw(&mut t, &a);
        };
        for a in &run.afterimages {
            // ccBossAfterImageEx::Draw's SetMatrix_PosRotZYXScale.
            let root = piney_data::vu0::to_mat4(&piney_data::vu0::pos_rot_zyx_scale(a.pos, a.dirc, a.scale));
            let fog = a.fog().fog();
            let blend = Some(a.blend);
            let alpha = f32::from_bits(a.p.transparency);
            let body = match a.image {
                combat::boss::Image::Anm => {
                    anm_draw(ctx, draw::EFF_LAYER, &a.clip, a.time, root, alpha, fog, blend);
                    continue;
                }
                combat::boss::Image::Look(k) => run.look.images.get(k),
                combat::boss::Image::Boss => Some(&run.look.body),
            };
            let Some(body) = body else { continue };
            let Some(mut p) = body.play(&a.clip) else { continue };
            (p.time, p.posed) = (a.time, a.time);
            if a.image == combat::boss::Image::Boss {
                p.hidden = combat::boss::objects_named(body, &p, &run.dropped);
            }
            let fog = fog.map_or(draw::Fogging::None, draw::Fogging::Const);
            let mut t = draw::Target { layers: &mut ctx.layers, layer: draw::EFF_LAYER, to_screen };
            body.draw(&mut t, &p, root, &BodyLook { fog, blend, ..BodyLook::new(alpha, lights) });
        }
        // The boss's pictures: the shard clumps it drew, the objects and
        // clips it asked ([`Out::Picture`]), its parts' clips drawn again.
        let rows = std::collections::HashMap::new();
        for s in &run.pictures {
            use combat::boss::Picture;
            match s {
                &Picture::Obj { eff, name, world, alpha, fog, blend } => {
                    let file = if eff { &run.look.eff } else { &run.look.body.file };
                    let Some(model) = file.ccs.find_object(name).and_then(|o| file.obj_model.get(&o)) else {
                        continue;
                    };
                    let d = draw::Draw {
                        file,
                        model: *model,
                        world,
                        alpha,
                        rows: &rows,
                        lights: None,
                        nodes: &[],
                        morph: Vec::new(),
                        clut_swaps: Vec::new(),
                    };
                    let fog = fog.map_or(draw::Fogging::None, draw::Fogging::Const);
                    let mut t = draw::Target { layers: &mut ctx.layers, layer: draw::CHAR_LAYER, to_screen };
                    draw::model(&mut t, &d, &draw::ModelOpts { fog, blend, ..Default::default() });
                }
                Picture::Anm { eff: false, layer, clip, time, root, alpha, .. } => {
                    anm_draw(ctx, *layer, clip, *time, *root, *alpha, None, None);
                }
                Picture::Anm { eff: true, layer, clip, time, root, alpha, blend } => {
                    let Some(mut p) = crate::chara::pose::Play::new(&run.look.eff, clip) else { continue };
                    (p.time, p.posed) = (*time, *time);
                    let file = &*run.look.eff;
                    let mut t = draw::Target { layers: &mut ctx.layers, layer: *layer, to_screen };
                    let a = AnimDraw { alpha: *alpha, blend: *blend, ..AnimDraw::new(file, &p, *root) };
                    crate::town::anim_draw(&mut t, &a);
                }
                Picture::Again { who, alpha } => {
                    let Some(a) = self.combat.cast.actors.get(who) else { continue };
                    let Some(m) = &a.matrix else { continue };
                    let mut t = draw::Target { layers: &mut ctx.layers, layer: draw::OBJ_LAYER, to_screen };
                    let look = BodyLook { clut_swaps: &a.swaps, ..BodyLook::new(*alpha, lights) };
                    a.ch.body.draw(&mut t, &a.ch.play, piney_data::vu0::to_mat4(m), &look);
                }
                // `SetMatrix_PosRotZYX`, the clump's models on objLayer.
                &Picture::Clump { clump, world } => {
                    let Some((file, clumps)) = run.look.shards.as_ref() else { continue };
                    for &model in clumps.get(clump).into_iter().flatten() {
                        let d = draw::Draw {
                            file,
                            model,
                            world,
                            alpha: 1.0,
                            rows: &rows,
                            lights: None,
                            nodes: &[],
                            morph: Vec::new(),
                            clut_swaps: Vec::new(),
                        };
                        let mut t = draw::Target { layers: &mut ctx.layers, layer: draw::OBJ_LAYER, to_screen };
                        draw::model(&mut t, &d, &draw::ModelOpts::default());
                    }
                }
            }
        }
        if run.reverse {
            ctx.layers.prepend(REVERSE_LAYER, vec![reverse_packet()]);
        }
        // A clip on its own layer (Fidchell's prediction): its ccAnm on
        // sysLayer's view through the animation's own camera, no depth
        // test.
        if let Some((_, layer, a)) = run.text.as_ref().filter(|_| run.text_shown) {
            let view = ctx.view.clone();
            a.draw_on(ctx, *layer, &view);
        }
        // The cinema's bars and name (ccBossEffManager::Draw's last step).
        let cinema = run.cinema.packets(&run.cinema_sent);
        if !cinema.is_empty() {
            ctx.layers.prepend(crate::combat::cinema::CINEMA_LAYER, cinema);
        }
        if let Some(cmd) = trail_packet(&run.trail.0, self.camera.sight()) {
            ctx.layers.sorted(draw::EFF_LAYER, f32::from_bits(run.trail.1), cmd);
        }
        for &(time, pos, dirc, place) in &run.waves {
            let Some(mut p) = crate::chara::pose::Play::new(&run.look.eff, combat::boss::ANM_WAVE) else { continue };
            (p.time, p.posed) = (time, time);
            let root = piney_data::vu0::to_mat4(&place.matrix(pos, dirc));
            let file = &*run.look.eff;
            let mut t = draw::Target { layers: &mut ctx.layers, layer: draw::OBJ_LAYER, to_screen };
            crate::town::anim_draw(&mut t, &AnimDraw::new(file, &p, root));
        }
    }

    /// `ccPrimRadiate::disp` of the boxes', idols' and enemy weapons' rays:
    /// each ray's four points through `sceVu0RotTransPers(world_screen)`, a
    /// gouraud strip (`cczGsPrimPoly`, PRIM 0x4c) blended `(Cs - Cd) As +
    /// Cd` (ALPHA 0x44), depth-tested GREATER with no depth write (TEST
    /// 0x73001, ZMSK), on [`World::prim_layer`]. Its two `makePacket`
    /// calls start the strip with the inner pair; the outer pair kicks the
    /// ray's two triangles only where `pair_continues` holds.
    fn draw_rays(&self, ctx: &mut Ctx) {
        use piney_desktop::draw::view::{XYOFFSET_X, XYOFFSET_Y};
        use piney_render::{
            AlphaFail, AlphaTest, Blend, Cmd, Compare, Depth, DrawState, Prim, PrimKind, Rgba, Scissor, Vertex, ZTest,
        };
        if self.combat.rays.is_empty() {
            return;
        }
        let ws = self.camera.world_screen;
        let state = DrawState {
            blend: Some(Blend::MIX),
            alpha_test: AlphaTest::On { method: Compare::Never, reference: 0, fail: AlphaFail::RgbOnly },
            depth: Depth { test: ZTest::Greater, write: false },
            texture: None,
            scissor: Scissor::FULL,
            fog: None,
        };
        let mut group = Vec::new();
        for rays in &self.combat.rays {
            for r in rays {
                let p = r.map(|v| ee::rot_trans_pers(&ws, v.pos));
                if !piney_battle::gimmick::prim::pair_continues([p[2], p[3]], true) {
                    continue;
                }
                let verts = r
                    .iter()
                    .zip(p)
                    .map(|(v, p)| Vertex {
                        x: p[0].wrapping_sub(XYOFFSET_X) as f32 / 16.0,
                        y: p[1].wrapping_sub(XYOFFSET_Y) as f32 / 16.0,
                        z: p[2] as u32,
                        u: 0.0,
                        v: 0.0,
                        rgba: Rgba(v.color.to_le_bytes()),
                    })
                    .collect();
                group.push(Cmd::Prim(Prim { kind: PrimKind::Strip, gouraud: true, state: state.clone(), verts }));
            }
        }
        ctx.layers.prepend(self.prim_layer(), group);
    }

    /// The layer prim.cpp and the weapon trails draw on: `refLayer` (6,
    /// priority 30), on Japan's Vol. 1 `effLayer` (3).
    fn prim_layer(&self) -> i16 {
        if self.volume.first() { draw::EFF_LAYER } else { draw::REF_LAYER }
    }

    /// `ccEnemyWeapon::dispCell`'s packets, each weapon's sent by
    /// `ccPrimPacket::sendPacket` (gcmn 0x00438820) on
    /// [`World::prim_layer`] (blend `(Cs - Cd) As + Cd`, depth GREATER, no
    /// depth write): the lines, then the strip
    /// through every pair. `makePacket` (0x00438580) sets ADC on a pair that
    /// starts a run, has a point behind the eye, or lies far off the screen; such
    /// a vertex draws nothing. Under two pairs nothing is sent
    /// (docs/engine/battle.md).
    fn draw_trails(&self, ctx: &mut Ctx) {
        use piney_desktop::draw::view::{XYOFFSET_X, XYOFFSET_Y};
        use piney_render::{
            AlphaFail, AlphaTest, Blend, Cmd, Compare, Depth, DrawState, Prim, PrimKind, Rgba, Scissor, Vertex, ZTest,
        };
        if self.combat.trails.is_empty() {
            return;
        }
        let ws = self.camera.world_screen;
        let state = DrawState {
            blend: Some(Blend::MIX),
            alpha_test: AlphaTest::On { method: Compare::Never, reference: 0, fail: AlphaFail::RgbOnly },
            depth: Depth { test: ZTest::Greater, write: false },
            texture: None,
            scissor: Scissor::FULL,
            fog: None,
        };
        // A pair's two vertices and whether they draw (no ADC).
        let pair = |q: &piney_battle::enemy::weapon::Pair| {
            let p = q.pos.map(|v| ee::rot_trans_pers(&ws, v));
            let draws = piney_battle::gimmick::prim::pair_continues(p, q.cont);
            let v = |k: usize| Vertex {
                x: p[k][0].wrapping_sub(XYOFFSET_X) as f32 / 16.0,
                y: p[k][1].wrapping_sub(XYOFFSET_Y) as f32 / 16.0,
                z: p[k][2] as u32,
                u: 0.0,
                v: 0.0,
                rgba: Rgba(q.color[k].to_le_bytes()),
            };
            ([v(0), v(1)], draws)
        };
        let mut group = Vec::new();
        for t in &self.combat.trails {
            if t.lines.len() >= 2 {
                let mut tris = Vec::new();
                for q in &t.lines {
                    let ([a, b], draws) = pair(q);
                    if draws {
                        // A one-pixel band across the line.
                        let (dx, dy) = (b.x - a.x, b.y - a.y);
                        let len = (dx * dx + dy * dy).sqrt().max(1e-3);
                        let (nx, ny) = (-dy / len * 0.5, dx / len * 0.5);
                        let sh = |v: Vertex, s: f32| Vertex { x: v.x + nx * s, y: v.y + ny * s, ..v };
                        tris.extend([sh(a, 1.0), sh(a, -1.0), sh(b, 1.0), sh(a, -1.0), sh(b, -1.0), sh(b, 1.0)]);
                    }
                }
                if !tris.is_empty() {
                    group.push(Cmd::Prim(Prim {
                        kind: PrimKind::Triangles,
                        gouraud: true,
                        state: state.clone(),
                        verts: tris,
                    }));
                }
            }
            if t.polys.len() >= 2 {
                let verts: Vec<(Vertex, bool)> = t
                    .polys
                    .iter()
                    .flat_map(|q| {
                        let ([a, b], draws) = pair(q);
                        [(a, draws), (b, draws)]
                    })
                    .collect();
                let mut tris = Vec::new();
                for k in 2..verts.len() {
                    if verts[k].1 {
                        tris.extend([verts[k - 2].0, verts[k - 1].0, verts[k].0]);
                    }
                }
                if !tris.is_empty() {
                    group.push(Cmd::Prim(Prim {
                        kind: PrimKind::Triangles,
                        gouraud: true,
                        state: state.clone(),
                        verts: tris,
                    }));
                }
            }
        }
        ctx.layers.prepend(self.prim_layer(), group);
    }

    // --- what the event scripts reach (the area's event host) ---------------

    /// A camera instruction (`Host::camera`): the event camera's task
    /// started, or stopped and the field camera given back.
    pub fn event_camera(&mut self, c: piney_event::host::CameraCommand) {
        self.with_cast(|cast, w| w.event_camera_with(cast, c));
    }

    /// [`World::event_camera`] with the cast lent (a cast's own code).
    pub(crate) fn event_camera_with(&mut self, cast: &dyn cast::Cast, c: piney_event::host::CameraCommand) {
        let (scene, ev, cam) = self.event_camera_parts(cast);
        ev.command(c, cam, &scene);
    }

    /// The event camera (eventMng.cam), the cameras it drives and what it
    /// looks up, lent apart.
    fn event_camera_parts<'a>(
        &'a mut self,
        cast: &'a dyn cast::Cast,
    ) -> (EvScene<'a>, &'a mut crate::camera::evcam::EventCam, &'a mut Camera) {
        let kite = Kite::of(&self.combat, self.start());
        let scene = EvScene {
            find: Finder { combat: &self.combat, spcs: &self.carry.gcmn.spcs, cast },
            area: &*self.area,
            area_kind: self.carry.scene.area,
            volume: self.volume,
            positions: &self.event_entries.2,
            kite,
        };
        (scene, &mut self.carry.event_cam, &mut self.camera)
    }

    /// `menu_ban` / `menu_clear`'s camera part.
    pub fn menu_ban_camera(&mut self, on: bool) {
        self.carry.event_cam.menu_ban(on, &mut self.camera);
    }

    /// `teach_camera1..3`'s camera part.
    pub fn teach_camera(&mut self, part: u8) {
        self.carry.event_cam.teach(part);
    }

    /// `ccThCameraExecute` (33): the event camera's frame while it runs.
    pub(crate) fn event_camera_task(&mut self, cast: &dyn cast::Cast, pad: &CamPad) {
        if !self.carry.event_cam.running() {
            return;
        }
        let button = |at: usize, default: u16| match self.carry.state.save.i16(at) as u16 {
            0 => default,
            b => b,
        };
        let input = crate::camera::evcam::Input {
            pad: *pad,
            zoom: [button(offset::ASSIGN_PAD_ACTION + 0xe, 0x8), button(offset::ASSIGN_PAD_ACTION + 0x10, 0x2)],
        };
        let (scene, ev, cam) = self.event_camera_parts(cast);
        ev.frame(cam, &scene, &input);
    }

    /// The field's fellow tasks deleted as the scene changes
    /// ([`crate::chara::party::Spcs::delete_fellows`]).
    pub fn delete_fellows(&mut self) {
        let keep_recalled = self.volume.later();
        self.with_party(|spcs, chars, _| spcs.delete_fellows(chars, keep_recalled));
    }

    /// The registry's characters (`ccSpcManager`'s `charPtr`s: Kite and
    /// the members, the battle's characters in every area) as the event
    /// instructions see them, `f` run on them with the area's collision and
    /// written back; then the battle's `ccPartyManager` brought up to date
    /// (`SetParty`: the game has one, the port two copies).
    pub(crate) fn with_party<R>(
        &mut self,
        f: impl FnOnce(&mut crate::chara::party::Spcs, &mut dyn crate::chara::party::SpcChars, &mut Hits) -> R,
    ) -> R {
        let c = &self.combat;
        let td = |who: usize| c.cast.get(who).is_none_or(|a| a.trans_dist);
        let mut chars = combat::spc::BattleChars::read(&c.scene, &c.crew, &c.members, c.kite, &td);
        let r = f(&mut self.carry.gcmn.spcs, &mut chars, &mut self.area.core_mut().hits);
        let cast = &mut self.combat.cast;
        chars.finish(&mut self.combat.scene, &mut self.combat.crew, &mut |who, t| {
            if let Some(a) = cast.get_mut(who) {
                a.trans_dist = t;
            }
        });
        for &(_, who) in &self.combat.members {
            piney_battle::party::fellow::sync_in(&self.combat.scene, &mut self.combat.crew, who);
        }
        self.combat.set_party(self.carry.gcmn.spcs.party());
        r
    }

    /// `cameraShake(power, cycle, time, dirc)` (main 0x00162cd0) from the
    /// effects: a turning shake (`dirc` 2) draws `rand()`.
    pub fn camera_shake(&mut self, s: [i32; 4]) {
        let rand = &mut self.carry.state.main.gens.rand;
        self.camera.shake.shake(s[0], s[1], s[2], s[3], &mut || rand.rand());
    }

    /// The events' `condition_fx_on` / `condition_fx_off`
    /// (`ccSpcConditionEffectON` / `OFF`, gcmn 0x005a0880, 0x005a08a0's
    /// switch): the condition tints on or off.
    pub fn condition_effect(&mut self, on: bool) {
        self.condition_fx = on;
    }

    /// `clear_conditions` (INFJ main 0x001a896c): each built character's
    /// conditions, buffs and debuffs cleared, with nothing stored first.
    pub fn clear_conditions(&mut self) {
        self.combat.menu_ban_conditions();
        self.combat.store_records(&mut self.carry.state.save);
    }

    /// `restore_conditions` (INFJ main 0x001a9a68): what `menu_ban` or the
    /// last scene stored given back to each, and the condition tints on.
    pub fn restore_conditions(&mut self) {
        if self.restores_conditions() {
            self.combat.restore_conditions(&self.carry.gcmn.spcs.store);
            self.combat.store_records(&mut self.carry.state.save);
        }
        self.condition_fx = true;
    }

    /// `ccClearSpcCondition()` (gcmn 0x0056d300), which a boss's death calls:
    /// the condition effects off, then each character built put under manual
    /// control at remote command 0 (its revival of the fallen taken back),
    /// `noDeathFlag` on, off the command lists, its conditions cleared and its
    /// record's stat changes zeroed (`ClearCondition`, `ccClearParamElement`).
    pub fn clear_spc_condition(&mut self) {
        self.condition_fx = false;
        let members = self.combat.members.clone();
        let deads: Vec<i16> =
            members.iter().map(|&(_, w)| self.combat.scene.chars[w].cond[piney_battle::param::cond::DEAD]).collect();
        let annihilated = self.combat.annihilated();
        self.with_party(|_, chars, hits| {
            for &(id, _) in &members {
                let Some(mut c) = chars.spc(id) else { continue };
                c.manual_mode_ai(1, annihilated, hits);
                c.set_remote_cmd(0);
                *c.no_death = true;
                *c.listed = false;
            }
        });
        for (&(_, w), dead) in members.iter().zip(deads) {
            let ch = &mut self.combat.scene.chars[w];
            piney_battle::rules::affect::clear_condition(ch);
            ch.cond[piney_battle::param::cond::DEAD] = dead;
        }
        self.combat.store_records(&mut self.carry.state.save);
    }

    /// A step of `ccThGameCtrl`'s game over on the characters built
    /// ([`talk::OverStep::holds`]): under manual control at remote command 0
    /// and off the command lists; with the first hold, but on Japan's Vol. 1,
    /// `ccClearConditionAllEnemy`.
    fn game_over_party(&mut self, step: talk::OverStep) {
        let volume = self.volume;
        let members = self.combat.members.clone();
        let annihilated = self.combat.annihilated();
        self.with_party(|_, chars, hits| {
            for &(id, _) in &members {
                let Some(mut c) = chars.spc(id) else { continue };
                let Some(manual) = step.holds(volume, *c.listed, *c.dead) else { continue };
                if manual {
                    c.manual_mode_ai(1, annihilated, hits);
                    c.set_remote_cmd(0);
                }
                *c.listed = false;
            }
        });
        if step == talk::OverStep::Hold {
            self.combat.clear_condition_all_enemy();
        }
    }

    /// `menu_ban` (true) / `menu_clear` (false): the party's part.
    pub fn menu_ban_party(&mut self, on: bool) {
        self.condition_fx = !on;
        if !on && self.volume.revision() != Revision::InfJp {
            // MenuClr's menuClrWait 2: ccThGameCtrl waits two frames (Japan's
            // Vol. 1 has no such wait).
            self.targeting.menu_clear();
        }
        let area = self.carry.scene.area;
        if on {
            // ccStoreSpcCondition, then each character's ClearCondition.
            self.store_conditions();
            self.combat.menu_ban_conditions();
            self.combat.store_records(&mut self.carry.state.save);
        }
        // eventMng's spcMode beside gcmn's party the closure is lent.
        let mut spc_mode = self.carry.spc_mode;
        self.with_party(|spcs, chars, hits| {
            if on {
                crate::chara::party::menu_ban(spcs, &mut spc_mode, chars, hits);
            } else {
                crate::chara::party::menu_clr(spcs, &spc_mode, chars, hits, area);
            }
        });
        self.carry.spc_mode = spc_mode;
        if !on {
            // ccRestoreSpcCondition and ConditionAdjustment on each.
            let restore = self.restores_conditions();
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
            self.combat.menu_clear_conditions(&mut x, restore, &store);
        }
    }

    /// `FountainMenu3`'s party hold (true, gcmn 0x00548d74:
    /// `ccStoreSpcCondition`, each member's `ClearCondition`, the members
    /// held and the others unseen, `ccClearConditionAllEnemy`, which
    /// Japan's first two do not call) and release
    /// (false, 0x005498bc: each member's condition back and adjusted, then
    /// the members free again) ([`crate::chara::party::fountain_party`]).
    pub fn fountain_party(&mut self, on: bool) {
        self.condition_fx = !on;
        if on {
            self.store_conditions();
            self.combat.menu_ban_conditions();
            self.combat.store_records(&mut self.carry.state.save);
            if !self.volume.early() {
                self.combat.clear_condition_all_enemy();
            }
        } else {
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
            self.combat.menu_clear_conditions(&mut x, true, &store);
        }
        self.with_party(|spcs, chars, hits| crate::chara::party::fountain_party(spcs, chars, hits, on));
    }

    /// `ccMenuCtrl::SetFountainCamera()` (gcmn 0x00526c60): the event
    /// camera on the spring (`cmndTargetPrev`) from behind Kite.
    pub fn fountain_camera(&mut self) {
        let Some(spring) = self.targeting.prev.and_then(|t| self.scene_index(t)) else { return };
        let Some(k) = self.combat.kite else { return };
        let (s, p) = (self.combat.scene.chars[spring].pos, self.combat.scene.chars[k].pos);
        self.camera.set_fountain(s, p);
    }

    /// `ending_kanji`'s start (QUA main 0x001c52e8): the player put at the
    /// origin (`plw+0x20`'s +0x40), then the staff roll's thread.
    pub fn ending_start(&mut self) {
        self.ev_party(|p| p.pc_put(0, 0, 0, 0));
        let names = self.state().names();
        self.fx_mut().ending_start(names);
    }

    /// Whether the staff roll runs.
    pub fn ending_running(&mut self) -> bool {
        self.fx_mut().ending_running()
    }

    /// The staff roll's camera (`changeCamera(3)`, its position and view).
    pub fn ending_camera(&mut self, pos: V4, view: V4) {
        self.camera.set_event(pos, view);
    }

    /// `changeCamera(n)` from the menus (the player's camera back).
    pub fn change_camera(&mut self, n: crate::camera::CamId) {
        self.camera.list.change(n);
    }

    /// `party_add pc` (`ccEvent::Execute` case 77, main 0x001af270) and
    /// the field UI's `AddMember`: `ccParty::AddMember(pc)` (gcmn
    /// 0x0059ce80): the first free slot, `inviteSpc` (the registry's and
    /// the character's `partyFlag` 1, a leaving one recalled); a character
    /// not registered is first built by the cast ([`cast::Cast::invite_new`],
    /// at a town's Chaos Gate). The slot, or -1 (no slot, or no character).
    /// The HUD's party follows (`SetParty`).
    pub fn party_add(&mut self, pc: i32) -> i32 {
        if self.carry.gcmn.spcs.member_id.contains(&-1)
            && self.carry.gcmn.spcs.find(pc).is_none()
            && !self.with_cast(|c, w| c.invite_new(w, pc))
        {
            return -1;
        }
        let volume = self.volume;
        self.with_party(|spcs, chars, _| spcs.party_add(volume, pc, chars))
    }

    /// `pc_mode pc param` (case 65): a registered character's `bootParam`,
    /// for when the area's set-up builds it (callable before and after).
    pub fn set_boot_param(&mut self, pc: i16, param: i16) {
        self.carry.gcmn.spcs.pc_mode(i32::from(pc), i32::from(param));
    }

    /// The console's `invite_party` in a field or dungeon, where the party
    /// is built only with the area: `id` registered (`EntrySpc`) with
    /// `partyFlag` 1 and given the first free slot, so that the next area's
    /// `Reboot` builds it beside Kite. The slot, or -1 (no free slot, or
    /// the registry full).
    pub fn invite_next_area(&mut self, id: i32) -> i32 {
        let Some(s) = self.carry.gcmn.spcs.member_id.iter().position(|&m| m == -1) else { return -1 };
        let Ok(i) = usize::try_from(self.carry.gcmn.spcs.entry_spc(id)) else { return -1 };
        self.carry.gcmn.spcs.registry[i].party_flag = 1;
        self.carry.gcmn.spcs.member_id[s] = id & 0xffff;
        self.carry.gcmn.spcs.member_char[s] = Some(self.carry.gcmn.spcs.registry[i].id);
        self.carry.gcmn.spcs.num += 1;
        s as i32
    }

    /// `party_remove pc` (case 78, 0x001af2c8) and the field UI's
    /// `DelMember(slot)` (as `-slot`): `ccParty::DelMember` (gcmn
    /// 0x0059cf60) of the character's slot, of slot `-pc`, or of every
    /// slot but Kite's (-3): the slot emptied and `disbandSpc` (the
    /// registry's `partyFlag` 0, the character's -1, or -2 when it had been
    /// recalled). The member's AI then keeps to itself (`partyFlag` not 1);
    /// a recalled one goes (`ccFellow::Main`'s exit, [`Self::fellows_gone`]).
    pub fn party_remove(&mut self, pc: i32) {
        self.with_party(|spcs, chars, _| spcs.party_remove(pc, chars));
    }

    /// `ccSpcChar::TransferOut` on party character `code` (0 Kite), as the
    /// Chaos Gate's leave calls it for each member (the warp out): act 12,
    /// the body off the collision, off the command list unless manual.
    /// False when there is no such character here.
    pub fn transfer_out(&mut self, code: i32) -> bool {
        self.combat.adjust_leaving(code);
        self.with_party(|_, chars, hits| match chars.spc(code) {
            Some(mut c) => {
                c.transfer_out(hits);
                true
            }
            None => false,
        })
    }

    /// A member whose `ccFellow::Main` set its exit (`partyFlag` -2 and
    /// away: a recalled member dismissed) leaves the world as the fellow
    /// task's end has it (`ccThFellowNN`, gcmn 0x0041ed60: the frame after,
    /// the task wakes to `exitFlag` and ends instead of running Main):
    /// `expulsionSpc(listNum)` (gcmn 0x005a1070: out of its slot) and the
    /// task's delete (its registry slot freed unless it is a member again:
    /// `DelSpc`), its frames and its draw stopped.
    pub(crate) fn fellows_gone(&mut self) {
        use piney_battle::party::fellow::flag::EXIT;
        let gone: Vec<(i32, usize)> = self
            .combat
            .members
            .iter()
            .copied()
            .filter(|&(id, w)| id != 0 && self.combat.scene.chars[w].spc_char.flags & EXIT != 0)
            .collect();
        for (id, w) in gone {
            let pf = (((self.combat.scene.chars[w].party_flag & 7) << 5) as i8) >> 5;
            self.with_party(|spcs, chars, _| {
                if let Some(list_num) = spcs.find(id) {
                    spcs.expulsion(list_num, pf, chars);
                }
            });
            // The task's delete: off the command lists and the character
            // list, not drawn (checked against the game in a town:
            // tools/test_evchar_rs.py).
            self.combat.drop_member(w, &mut self.area.core_mut().hits);
            self.combat.set_party(self.carry.gcmn.spcs.party());
        }
    }

    /// `Host::pc`: `pc_act`, `pc_mode`, `pc_turn` and `pc_face` of a party
    /// character (chara/party.rs) over the battle's characters. True when done;
    /// the walks, `pc_command` and the puts are the event host's.
    pub fn pc_command(&mut self, c: piney_event::host::PcCommand) -> bool {
        use piney_event::host::PcCommand;
        match c {
            PcCommand::Act { pc, act } => self.with_party(|spcs, chars, hits| {
                crate::chara::party::pc_act(spcs, chars, hits, i32::from(pc), i32::from(act))
            }),
            PcCommand::Mode { pc, param } => {
                self.set_boot_param(pc, param);
                true
            }
            PcCommand::Turn { pc, dirc, chg } => self.ev_party(|p| p.pc_turn(pc, dirc, chg)),
            PcCommand::Command { pc, on } => self.ev_party(|p| p.pc_command(pc, on)),
            PcCommand::WalkPos { pc, x, y, z, run } => self.ev_party(|p| p.pc_walk_pos(pc, x, y, z, run)),
            PcCommand::WalkDir { pc, rot, dist } => self.ev_party(|p| p.pc_walk_dir(pc, rot, dist)),
            PcCommand::WalkMarker { pc, marker } => self.ev_party(|p| p.pc_walk_marker(pc, marker)),
            PcCommand::WalkChar { pc, ty, code, rot, dist } => {
                self.ev_party(|p| p.pc_walk_char(pc, ty, code, rot, dist))
            }
            PcCommand::Put { pc, x, y, z } => self.ev_party(|p| p.pc_put(pc, x, y, z)),
            PcCommand::PartyPut { pc, x, y, z } => self.ev_party(|p| p.party_put(pc, x, y, z)),
            PcCommand::PutMarker { pc, marker } => self.ev_party(|p| p.pc_put_marker(pc, marker)),
            PcCommand::PartyPutMarker { pc, marker } => self.ev_party(|p| p.party_put_marker(pc, marker)),
            PcCommand::Face { pc, ty, code, chg } => self.ev_party(|p| p.pc_face(pc, ty, code, chg)),
            _ => false,
        }
    }

    /// An event's NPC instruction on the NPC `GetNpc` finds
    /// ([`crate::systems::npcs::Npcs::get_npc`]) in any area: the class's
    /// event mode first (`npc_act`, `npc_walk_*`, a gradual turn), else a
    /// put or an instant turn here.
    pub fn npc_command(&mut self, c: piney_event::host::NpcCommand) -> bool {
        use piney_event::host::NpcCommand;
        let code = match c {
            NpcCommand::Act { npc, .. }
            | NpcCommand::WalkPos { npc, .. }
            | NpcCommand::WalkDir { npc, .. }
            | NpcCommand::WalkMarker { npc, .. }
            | NpcCommand::WalkChar { npc, .. }
            | NpcCommand::PutMarker { npc, .. }
            | NpcCommand::Put { npc, .. }
            | NpcCommand::Turn { npc, .. }
            | NpcCommand::Face { npc, .. } => i32::from(npc),
        };
        let target = match c {
            NpcCommand::Face { ty, code, .. } => self.char_pos(ty, code),
            _ => None,
        };
        // A marker: a Root Town's markerEvTbl dummy, elsewhere the event
        // position of that number.
        let marker = match c {
            NpcCommand::PutMarker { marker, .. } | NpcCommand::WalkMarker { marker, .. } => match self.carry.scene.area
            {
                kind::TOWN => self.marker_bits(marker),
                _ => self
                    .event_entries
                    .2
                    .iter()
                    .take(16)
                    .find(|p| p.num == i32::from(marker))
                    .map(|p| ([p.pos[0], p.pos[1], p.pos[2], ONE], p.dirc)),
            },
            _ => None,
        };
        let Some(n) = self.cast.npcs_mut().and_then(|l| l.get_npc_mut(code)) else { return false };
        if n.command(&c, marker, target) {
            return true;
        }
        let ch = &mut n.core_mut().ch;
        match c {
            NpcCommand::Put { x, y, z, .. } => {
                let s = |v: i16| ee::mul(ee::from_int(i32::from(v)), 0x4120_0000);
                ch.pos = [s(x), s(y), s(z), ONE];
                true
            }
            NpcCommand::PutMarker { .. } => {
                let Some((pos, rot)) = marker else { return false };
                ch.pos = pos;
                ch.dirc[2] = ee::deg2rad(ee::rad2deg(rot));
                true
            }
            NpcCommand::Turn { dirc, chg: 0, .. } => {
                ch.dirc[2] = ee::deg2rad(dirc);
                true
            }
            NpcCommand::Face { chg: 0, .. } => {
                let Some(to) = target else { return false };
                ch.dirc[2] = ee::deg2rad(crate::event::dirc_to(ch.pos, to));
                true
            }
            _ => false,
        }
    }

    /// `trans_off` / `trans_on` (`ccEvent::Execute` cases 161 and 162, main
    /// 0x001b2248, 0x001b22f4): the character's `transDist` (+0x90),
    /// `ccChar::Draw`'s near fade, found by [`World::find_char_pos`]'s
    /// lookup: 4 `GetSpc` (Kite the cast's), 0x18 `GetNpc`, 0x60
    /// `GetEnemy`. False when there is no such character.
    pub fn set_trans(&mut self, ty: i16, code: i16, on: bool) -> bool {
        let bit = 1u32 << (ty as u32 & 31);
        let code = i32::from(code);
        if bit & 4 != 0 {
            let Some(id) = self.carry.gcmn.spcs.get_spc(code) else { return false };
            return self.with_party(|_, chars, _| match chars.spc(id) {
                Some(c) => {
                    *c.trans_dist = on;
                    true
                }
                None => false,
            });
        }
        if bit & 0x18 != 0 {
            return match self.cast.npcs_mut().and_then(|l| l.get_npc_mut(code)) {
                Some(n) => {
                    n.core_mut().ch.trans_dist = on;
                    true
                }
                None => false,
            };
        }
        if bit & 0x60 != 0 {
            let c = &mut self.combat;
            let Some(who) = piney_battle::evparty::get_enemy(&c.ctrl, &c.scene, code) else { return false };
            if let Some(a) = c.cast.get_mut(who) {
                a.trans_dist = on;
            }
            return true;
        }
        false
    }
}

/// Who an event instruction's `type code` names: the battle's characters,
/// the registry and the cast's NPC list (lent while a cast's own frame runs).
#[derive(Clone)]
pub(crate) struct Finder<'a> {
    combat: &'a Combat,
    spcs: &'a crate::chara::party::Spcs,
    cast: &'a dyn cast::Cast,
}

impl Finder<'_> {
    /// `ccEvent::Execute`'s lookup by `1 << type` (`sllv`, the low five
    /// bits; cases 59, 64, 72, 161, 162): 4 `GetSpc(code)` (main
    /// 0x001b2bb0), 0x18 `GetNpc(code)` (0x001b2cc0), 0x60 `GetEnemy(code)`
    /// (0x001b2d50), anything else no one. The character's place (+0x40).
    fn find_char_pos(&self, ty: i16, code: i16) -> Option<V4> {
        let bit = 1u32 << (ty as u32 & 31);
        let code = i32::from(code);
        if bit & 4 != 0 {
            self.spc_pos(code)
        } else if bit & 0x18 != 0 {
            self.cast.npcs()?.get_npc(code).map(|n| n.core().ch.pos)
        } else if bit & 0x60 != 0 {
            let who = piney_battle::evparty::get_enemy(&self.combat.ctrl, &self.combat.scene, code)?;
            self.scene_pos(who)
        } else {
            None
        }
    }

    /// The event camera's lookup (`ccEvent::CamCtrl` 0x001b3704, the
    /// camera instructions 23, 24, 27, 30): [`Finder::find_char_pos`], and
    /// for any other type `ccCheckTargetTypeId(1 << type, code)` (gcmn
    /// 0x005199e0) on the command lists - types 0 and 1 the listed party
    /// members whose base type has that bit (Kite's 7, the others' 6).
    fn camera_char_pos(&self, ty: i16, code: i16) -> Option<V4> {
        let bit = 1u32 << (ty as u32 & 31);
        if bit & 0x7c != 0 {
            return self.find_char_pos(ty, code);
        }
        let who = piney_battle::evparty::check_target_type_id(&self.combat.scene, bit as i32, i32::from(code))?;
        self.scene_pos(who)
    }

    /// `GetSpc(code)`'s character's place: the registry's (a negative code
    /// a party slot, [`crate::chara::party::Spcs::get_spc`]).
    fn spc_pos(&self, code: i32) -> Option<V4> {
        let id = self.spcs.get_spc(code)?;
        self.combat.who(id).map(|w| self.combat.scene.chars[w].pos)
    }

    /// A battle character's place.
    fn scene_pos(&self, who: usize) -> Option<V4> {
        self.combat.scene.chars.get(who).map(|c| c.pos)
    }
}

/// [`crate::event::marker_dummy_in`] of the area's marker file, with the
/// rotation the game wrote into the dummy this visit if it did (only a
/// town's `setMerchant` writes one, [`crate::area::AreaCore::written`]).
fn marker_dummy_of(area: &dyn AreaMap, volume: piney_data::volume::Volume, n: i16) -> Option<(V4, V4)> {
    let (pos, rot) = crate::event::marker_dummy_in(area.marker_file()?, volume, n)?;
    let name = piney_data::tables::world::of(volume).markers.get(n as usize).copied();
    let written = area.core().written.iter().find(|(d, _)| Some(d.as_str()) == name).map(|&(_, r)| r);
    Some((pos, written.unwrap_or(rot)))
}

/// What the event camera looks up, borrowed apart from the cameras it
/// drives: who a `type code` names, the area's markers and event
/// positions, and Kite.
#[derive(Clone)]
pub(crate) struct EvScene<'a> {
    find: Finder<'a>,
    area: &'a dyn AreaMap,
    /// `game.area`.
    area_kind: i32,
    volume: piney_data::volume::Volume,
    /// eventMng's `evPos`s (+0x1c0).
    positions: &'a [piney_battle::enemy::entry::EvPos],
    kite: Kite<'a>,
}

impl crate::camera::evcam::Scene for EvScene<'_> {
    fn char_pos(&self, ty: i32, code: i32) -> Option<V4> {
        self.find.camera_char_pos(ty as i16, code as i16)
    }
    fn leader_pos(&self) -> V4 {
        self.kite.pos()
    }
    /// `cam_look_marker` and `cam_pan_marker` (main 0x001aaec0) by
    /// `game.area`: a town's `markerEvTbl[marker]` dummy (+0x10), a
    /// field's or dungeon's `evPos` of that number (eventMng +0x1c0, 16 of
    /// 0x20 bytes: number +0x04, position +0x10), anything else nothing.
    fn marker_pos(&self, marker: i16) -> Option<V4> {
        let town = |m: i16| marker_dummy_of(self.area, self.volume, m);
        let markers = piney_battle::marker::Markers {
            area: self.area_kind,
            positions: self.positions,
            kite: self.kite.pos(),
            town: &town,
            stand_from_99: false,
        };
        markers.look(marker)
    }
    fn player_dirc(&self) -> V4 {
        self.kite.dirc()
    }
}

/// What `ccThGameCtrl` calls outside the command lists, over the battle:
/// `CheckOperate`, Kite's `ccSkillCheck` and `ccSkillRequest`, and
/// `ccCtrlRecoveryReq`'s heals.
struct CtrlHost<'a> {
    combat: &'a mut Combat,
    save: &'a mut SaveState,
    hits: &'a mut crate::hit::Hits,
    camera: &'a mut crate::camera::Camera,
    area: i32,
    kite: usize,
    volume: piney_data::volume::Volume,
    /// The action button is down.
    action_held: bool,
    /// The area's own characters, for what a rule is told of the target.
    npcs: Option<&'a Npcs>,
}

impl talk::Host for CtrlHost<'_> {
    fn check_operate(&mut self, n: i32) -> bool {
        self.save.check_operate(self.volume, n)
    }
    fn skill_check(&mut self) -> i32 {
        let c = &self.combat;
        let act = c.scene.chars[self.kite].spc_char.act_num;
        c.skills.borrow().check(&c.data.t, &c.scene, self.kite, act)
    }
    fn skill_request(&mut self, who: CharId) {
        let t = self.combat.scene_of(who);
        self.combat.skill_request(&mut self.save.main.gens, self.kite, t, 1);
    }
    fn action_button(&mut self, pushed: bool, target: Option<(CharId, u32)>, in_battle: bool) -> bool {
        if !self.save.may_operate(self.volume, 9) {
            return pushed;
        }
        let press = crate::rules::Press { pushed, held: self.action_held, target, in_battle };
        crate::rules::action_button(self.combat, self.npcs, self.save, press)
    }
    fn recovery(&mut self) {
        let mut reqs = std::mem::take(&mut self.combat.recovery);
        let mut heals = Vec::new();
        {
            let c = &self.combat;
            reqs.ctrl(
                |ch| c.scene.listed(ch) && c.scene.chars[ch].cond[piney_battle::param::cond::DEAD] == 0,
                |ch, n| heals.push((ch, n)),
            );
        }
        self.combat.recovery = reqs;
        let bounds = Combat::bounds(self.area, self.hits);
        for (ch, n) in heals {
            let mut fx = OutsideCx { g: &mut self.save.main.gens, hits: &mut *self.hits, camera: &mut *self.camera };
            self.combat.entry_affect_with(&mut fx, ch, Affect { by: Some(ch), kind: 7, p: [n, 0, 0] }, bounds);
        }
    }
}

/// The field world's values a frame of the battle's tasks reads.
#[derive(Clone, serde::Serialize, serde::Deserialize)]
struct TaskInfo {
    scene: Scene,
    wm: WorldMan,
    menu_type: i32,
    menu_forbid: bool,
    cmnd_target: bool,
    count: u32,
    effect_sw: bool,
    tint: bool,
}

/// What a frame of the battle's tasks reads of the area: its collision,
/// the camera, the save, the scene, the menus; in a dungeon the floor's 2D
/// map (`WORLD_MAN::Get2DMapPtr`) and the room's window (`Get2DMapInfo`
/// for `game.block`).
fn tasks<'a>(
    area: &'a mut dyn AreaMap,
    camera: &'a mut Camera,
    (save, gens): (&'a mut piney_data::save::SaveData, &'a mut piney_data::rand::Gens),
    (blur, spc): (&'a mut piney_battle::boss::blur::Statics, &'a mut piney_battle::party::frame::SpcThread),
    pad: CamPad,
    i: &TaskInfo,
) -> combat::Tasks<'a> {
    let dungeon = area.dungeon_pos().unwrap_or([0; 4]);
    let (map2d, map2d_info) = (area.map_2d(), area.map_2d_info(i.scene.block).unwrap_or([0; 3]));
    let hits = &mut area.core_mut().hits;
    let event_area = hits.event_area;
    let puppet_show = camera.puppet_show;
    combat::Tasks {
        hits,
        camera,
        pad,
        save,
        scene: i.scene,
        wm: i.wm,
        menu_type: i.menu_type,
        menu_forbid: i.menu_forbid,
        puppet_show,
        cmnd_target: i.cmnd_target,
        count: i.count,
        event_area,
        dungeon,
        map2d,
        map2d_info,
        path_map: false,
        effect_sw: i.effect_sw,
        tint: i.tint,
        spcs: None,
        blur,
        spc,
        gens,
        own: None,
        rules: None,
    }
}

/// The base type's bit the event's `no_active` looks for in a gimmick
/// (`lui 0x10`, INF main 0x001a8680): a Gott statue's (`ItemIdolMenu`).
const IDOL_TYPE: i32 = 1 << 20;

/// `ccCheckActiveObject()` (gcmn 0x0042df70): no enemy and no magic
/// circle of the entry control's switched on (`objFlag`).
fn no_active(ctrl: &piney_battle::enemy::entry::EntryCtrl, foes: &[Option<piney_battle::enemy::ai::Enemy>]) -> bool {
    let on = |i: usize| match ctrl.objs.get(i) {
        Some(piney_battle::enemy::entry::Obj::Enemy) => {
            foes.get(i).and_then(Option::as_ref).is_some_and(|e| e.obj_flag)
        }
        _ => ctrl.entry_obj(i).is_some_and(|o| o.obj_flag),
    };
    !ctrl.list(piney_battle::enemy::entry::Kind::Enemy).into_iter().any(on)
        && !ctrl.list(piney_battle::enemy::entry::Kind::Circle).into_iter().any(on)
}

/// `ccCheckActiveObject(floor, block)` (gcmn 0x0042e010): no enemy and no
/// magic circle of the entry control's lists belongs to that floor and
/// block, switched on or not (`DUNGEON::SetDoor` opens a room's doors
/// then).
fn room_clear(
    ctrl: &piney_battle::enemy::entry::EntryCtrl,
    foes: &[Option<piney_battle::enemy::ai::Enemy>],
    floor: i32,
    block: i32,
) -> bool {
    let here = |i: usize| {
        let ent = match ctrl.objs.get(i) {
            Some(piney_battle::enemy::entry::Obj::Enemy) => foes.get(i).and_then(Option::as_ref).map(|e| e.ent),
            _ => ctrl.entry_obj(i).map(|o| o.ent),
        };
        ent.is_some_and(|e| e.floor == floor && e.block == block)
    };
    !ctrl.list(piney_battle::enemy::entry::Kind::Enemy).into_iter().any(here)
        && !ctrl.list(piney_battle::enemy::entry::Kind::Circle).into_iter().any(here)
}

/// A symbol's light at `p` (`ccGimSymbol`'s constructor): `ccLight(4, 1)`,
/// an omni light of priority 1, before the group's others; `farDownStart`
/// (+0xc4) 0, `farDownEnd` (+0xc8) 1000 and its square (+0xcc) 1000000, so
/// it fades from the flame to nothing 1000 away; `ccSetColor(color,
/// 0x7fff, 1.0)`, a fire's orange (each byte over 255, red the low one).
/// `symMain` sets the intensity each frame.
fn symbol_light(p: V4, intensity: F) -> piney_data::light::Light {
    let far = piney_data::light::Falloff { start: 0, end: 0x447a_0000, end2: 0x4974_2400 };
    let colour = piney_data::light::colour_of(0x7fff, ONE);
    piney_data::light::Light {
        priority: 1,
        ..piney_data::light::Light::omni([p[0], p[1], p[2], ONE], colour, intensity, far)
    }
}

/// A spring's or the rays' `ccOmniLight` (`ccLight(4, 1)`) as its frame
/// left it: at its matrix's place, `ccSetColor`'s RGB (red the low byte,
/// each over 255), its intensity and fall-off.
fn omni_light(o: &piney_battle::gimmick::prim::OmniLight) -> piney_data::light::Light {
    let far = piney_data::light::Falloff { start: o.far_start, end: o.far_end, end2: o.far_end2 };
    let colour = piney_data::light::colour_of(o.rgb, ONE);
    piney_data::light::Light { priority: 1, ..piney_data::light::Light::omni(o.matrix[3], colour, o.intensity, far) }
}

/// The boss's own layer (`OnMagicAtk`'s `new ccLayer`, `Init(1,
/// sysLayer's view)`): priority 1, over the map and under the characters.
const REVERSE_LAYER: i16 = 1;

/// `ccBufferReverce::MakePacket` (main 0x00106890): a sprite over the whole
/// view (`SetFrame(0, 0, 512, 384, ..)`), white (0x80ffffff), blended
/// `(Cs - Cd) FIX + 0` with FIX 128 (ALPHA 0x80_000000a4): 255 less what
/// is there, the picture inverted; the alpha test failing into the frame
/// buffer only (TEST 0x1001), no depth test and no depth write (ZBUF's
/// ZMSK).
fn reverse_packet() -> piney_render::Cmd {
    use piney_render::{
        AlphaFail, AlphaTest, Blend, BlendAlpha, BlendColour, Cmd, Compare, Depth, DrawState, Prim, PrimKind, Rgba,
        Scissor, Vertex, ZTest,
    };
    let state = DrawState {
        blend: Some(Blend {
            a: BlendColour::Source,
            b: BlendColour::Dest,
            c: BlendAlpha::Fix,
            d: BlendColour::Zero,
            fix: 128,
        }),
        alpha_test: AlphaTest::On { method: Compare::Never, reference: 0, fail: AlphaFail::FbOnly },
        depth: Depth { test: ZTest::Always, write: false },
        texture: None,
        scissor: Scissor::FULL,
        fog: None,
    };
    let v = |x: f32, y: f32| Vertex { x, y, z: 0, u: 0.0, v: 0.0, rgba: Rgba([0xff, 0xff, 0xff, 0x80]) };
    Cmd::Prim(Prim { kind: PrimKind::Sprite, gouraud: false, state, verts: vec![v(0.0, 0.0), v(512.0, 384.0)] })
}

/// `ccLattice::SendPacket` (gcmn 0x0057a0e0) of a trail (the cross's, a
/// weapon's): each vertex through the view's `RotTransPers`,
/// gouraud-shaded and blended `(Cs - Cd) As + Cd` (ALPHA 0x44),
/// depth-tested GREATER with no depth write (TEST 0x73001, as the rays').
/// A vertex with ADC set draws no triangle: each strip's first pair, and
/// (`MakePacket`) one behind the eye or more than 640 x 576 pixels off the
/// display's corner; so the strip goes as the triangles it draws.
pub(crate) fn trail_packet(
    strip: &[crate::sky::lattice::StripVertex],
    sight: crate::camera::Sight,
) -> Option<piney_render::Cmd> {
    use piney_desktop::draw::view::{XYOFFSET_X, XYOFFSET_Y};
    use piney_render::{
        AlphaFail, AlphaTest, Blend, Cmd, Compare, Depth, DrawState, Prim, PrimKind, Rgba, Scissor, Vertex, ZTest,
    };
    if strip.len() < 3 {
        return None;
    }
    let state = DrawState {
        blend: Some(Blend::MIX),
        alpha_test: AlphaTest::On { method: Compare::Never, reference: 0, fail: AlphaFail::RgbOnly },
        depth: Depth { test: ZTest::Greater, write: false },
        texture: None,
        scissor: Scissor::FULL,
        fog: None,
    };
    let verts: Vec<(Vertex, bool)> = strip
        .iter()
        .map(|v| {
            let p = ee::rot_trans_pers(sight.world_screen, v.pos);
            let (dx, dy) = (p[0].wrapping_sub(XYOFFSET_X), p[1].wrapping_sub(XYOFFSET_Y));
            // MakePacket's own clip: z negative, or more than 640 x 576
            // pixels off the offset (XYOFFSET, the display's corner).
            let off = p[2] < 0 || dx.abs() > 10240 + 16 * i32::from(sight.margin) || dy.abs() > 9216;
            let vx =
                Vertex { x: dx as f32 / 16.0, y: dy as f32 / 16.0, z: p[2] as u32, u: 0.0, v: 0.0, rgba: Rgba(v.rgba) };
            (vx, v.restart || off)
        })
        .collect();
    let mut tris = Vec::new();
    for k in 2..verts.len() {
        if !verts[k].1 {
            tris.extend([verts[k - 2].0, verts[k - 1].0, verts[k].0]);
        }
    }
    (!tris.is_empty()).then_some(Cmd::Prim(Prim { kind: PrimKind::Triangles, gouraud: true, state, verts: tris }))
}

/// What the effects draw from after the frame.
#[derive(Clone)]
pub struct FxView<'a> {
    pub scene: &'a piney_battle::scene::Scene,
    pub ctrl: &'a piney_battle::enemy::entry::EntryCtrl,
    pub cast: &'a combat::Cast,
    pub camera: &'a Camera,
    pub bounds: piney_battle::party::kite::MapBounds,
    pub kite: Option<usize>,
}

/// What the field staff roll (`STFROLL_VOL4`) asks of the game.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum EndingAsk {
    /// `changeCamera(3)`, `cameraSetPos(pos, 3)`, `cameraSetView(view, 3)`.
    Camera { pos: V4, view: V4 },
    /// `ccBgmPlay(n)`: `BGM.BIN` track `n`.
    Bgm(i32),
    /// `ccBgmStop()`.
    BgmStop,
}

/// The field's effects as the world holds them: the tasks the battle's
/// frame runs ([`combat::FxTasks`]) and their draw, after the characters.
/// The runtime above installs its own ([`World::set_fx`]); any that is
/// `Clone` clones with the world ([`CloneFx`]).
pub trait FieldFx: CloneFx {
    fn tasks(&mut self) -> &mut dyn combat::FxTasks;
    /// The runtime's own effects as themselves, for its save state.
    fn as_any(&self) -> &dyn std::any::Any;
    /// `cc3d`'s fog as the place's `SetFog` left it, before the frame's
    /// draws: what the effects' sprites and fogged models read.
    fn set_fog(&mut self, _fog: Option<crate::town::FogParams>) {}
    fn draw(&mut self, _view: &FxView, _ctx: &mut Ctx) {}
    /// `ccThParticle`'s draws, after the area's draw (96).
    fn draw_particles(&mut self, _view: &FxView, _ctx: &mut Ctx) {}
    /// Whether it draws the magic portals (then the world does not).
    fn draws_circles(&self) -> bool {
        false
    }
    /// The sounds the effects asked for since the last call, in order:
    /// `ccSeOn3D(se, pos)`, `ccSeOn3DNote(se, pos, note)` and
    /// `ccSeOnNote(se, note)` (no place).
    fn take_sounds(&mut self) -> Vec<(i32, Option<V4>, Option<i8>)> {
        Vec::new()
    }
    /// The screen flashes the effects asked for since the last call
    /// (`scFadeDef->EntryFlash(time, colour, 0, 0, 512, 384)`).
    fn take_flashes(&mut self) -> Vec<(i32, u32)> {
        Vec::new()
    }
    /// The screen shakes the effects asked for since the last call
    /// (`cameraShake(power, cycle, time, dirc)`).
    fn take_shakes(&mut self) -> Vec<[i32; 4]> {
        Vec::new()
    }
    /// The screen noise the effects asked for since the last call
    /// (`ccMenu->noiz->SetNoizBs(bs)`: the spells' blasts).
    fn take_noises(&mut self) -> Vec<i32> {
        Vec::new()
    }
    /// Quarantine's `ending_kanji`: the field staff roll started, its
    /// lines' `#0` and `#1` the save's names.
    fn ending_start(&mut self, _names: piney_desktop::draw::kanji::Names) {}
    /// Whether the staff roll still runs (its tscb's +0x14 not yet set).
    fn ending_running(&self) -> bool {
        false
    }
    /// What the staff roll asked of the game since the last call.
    fn take_ending_asks(&mut self) -> Vec<EndingAsk> {
        Vec::new()
    }
    /// The `ccEff` sprites a map's draw asked for (area 15's lens flare,
    /// an arena's fireflies, a field's weather, a dungeon's glows), after
    /// its draw.
    fn sprites(&mut self, _sprites: &[EffSprite], _camera: &Camera, _ctx: &mut Ctx) {}
    /// The smoke puffs a frame the tasks ran started (`effSmoke`: a
    /// field's steam and fires, the enemies' breaths; `effSmokeN`: a town's
    /// airship), for this frame's `ccThParticle`.
    fn smoke(&mut self, _smoke: &[MapEvent]) {}
    /// The lights the effects have put in the light group (the boss's
    /// `ccBossEffLight`), which the characters are lit by with the map's.
    fn lights(&self) -> Vec<piney_data::light::Light> {
        Vec::new()
    }
    /// What the effects hold now (for tests).
    fn census(&self) -> FxCensus {
        FxCensus::default()
    }
}

/// What the effects hold at a moment ([`FieldFx::census`]).
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct FxCensus {
    /// The ids of the live `ccEffect` slots.
    pub effects: Vec<i16>,
    /// Those not yet through a pass (made after `ccThEffect` this frame)
    /// or whose last pass left `dispSW` off: out of the camera's cone
    /// (`ccCheckCameraDeg`) or past its distance.
    pub effects_unseen: Vec<i16>,
    /// The live particles.
    pub particles: usize,
    /// The particles' draws of the last step.
    pub particle_draws: usize,
    /// The live generators a party character's `armsEffectSW` holds
    /// (`StartArmsEffect`'s, along a weapon).
    pub weapon_generators: usize,
    /// The scene index each live generator not being ended (`killFlag`
    /// 0 or 1) follows the place of (a condition effect's, a spell's...).
    pub char_generators: Vec<u32>,
    /// The live generators an idol's or a `ccGimEtc`'s `effsw` switches
    /// (`effStatueOfGod`'s glow, `effBossRoomEntrance`'s), not being ended.
    pub effsw_generators: usize,
    /// `ccDamUprStr`'s lines still showing (the characters' numbers and
    /// words), in `flyFont`'s codes.
    pub fly_fonts: Vec<Vec<u8>>,
    /// The lines `AddStr` put up this frame (alphaCnt 23: one `CtrlAll`
    /// since), with the scene index of the character they are over.
    pub new_fly_fonts: Vec<(u32, Vec<u8>)>,
    /// The boss effects' draws of the frame, by the object each drew.
    pub boss_draws: Vec<String>,
    /// The effects' and particles' draws of the last step, by the object
    /// each drew (`eff N` for a sprite of chunk N).
    pub effect_draws: Vec<String>,
    /// The live generators following a boss effect (an anchor: a photon,
    /// a missile), not being ended.
    pub anchored_generators: usize,
    /// The live `ccEffect` slots' ids with the character each follows
    /// (`target`), by scene index.
    pub effect_targets: Vec<(i16, Option<u32>)>,
    /// The resistant shields' elements: the character each is on, its
    /// scale and its offset from it.
    pub shields: Vec<(u32, V4, V4)>,
}

/// A boxed [`FieldFx`] copied as it stands.
pub trait CloneFx {
    fn clone_fx(&self) -> Box<dyn FieldFx>;
}

impl<T: FieldFx + Clone + 'static> CloneFx for T {
    fn clone_fx(&self) -> Box<dyn FieldFx> {
        Box::new(self.clone())
    }
}

impl Clone for Box<dyn FieldFx> {
    fn clone(&self) -> Self {
        self.clone_fx()
    }
}

impl FieldFx for combat::NoFx {
    fn tasks(&mut self) -> &mut dyn combat::FxTasks {
        self
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

fn no_fx() -> Box<dyn FieldFx> {
    Box::new(combat::NoFx)
}

/// What every area's world has that the town's façade had first: the
/// rand count, sleep, the sorted command list, the area's fog and clear,
/// Kite, the event camera, the spcs, the party's present and the
/// transfers asked.
impl World {
    /// The set-up's `ccInitRand` with `ccSys+0x358` at `count`
    /// ([`Arrival::rand_count`]): the one `ccRand` anew (the walking PCs
    /// draw from it), and `ccRandS` moved on by it. 0 unless set before the tasks start.
    pub fn init_rand(&mut self, count: u32) {
        self.rand_count = count;
        self.carry.state.main.gens.init_rand(count);
    }

    pub fn asleep(&self) -> bool {
        self.asleep
    }

    /// `cmndSortRoot`'s chain after the last frame's `ccSortCmnd`: (who,
    /// `cmndDist`, `cmndDirc` in radians), nearest first; the target is
    /// [`World::command_target`], the one before it `targeting().prev`.
    pub fn command_sorted(&self) -> &[(CharId, F, F)] {
        &self.targeting.sorted
    }

    /// `cc3d`'s fog as the town's constructor set it (`SetFog`).
    pub fn fog(&self) -> Option<crate::town::FogParams> {
        self.area.core().lights.fog
    }

    /// Kite's model files, his blades on his hands.
    pub fn kite_model(&self) -> &KiteModel {
        &self.kite
    }

    /// The event camera's state (`eventMng.cam`, the task, `normalCamID`;
    /// `puppetShow` is [`Camera::puppet_show`]).
    pub fn event_cam(&self) -> &crate::camera::evcam::EventCam {
        &self.carry.event_cam
    }

    /// The registry and the party the last area left (`ccSpcManager` and
    /// `ccPartyManager` are the game's globals): taken before the town's
    /// set-up builds them (`rebootSpcManager`), with every `bootParam` 0 as
    /// the old area's `ccThSpcDelete` left them.
    pub fn set_spcs(&mut self, mut spcs: crate::chara::party::Spcs) {
        spcs.th_spc_delete();
        self.carry.gcmn.spcs = spcs;
    }

    /// `ccSpcMessagePresentOtherFellow(ch)` (gcmn 0x005a1a70) after party
    /// member `code` was given a present: with three in the party, the
    /// other member (not Kite, not `code`) is sent message 0x10011
    /// (`ccAISysMsgSendP(0x10011, -1, id, id, 0, 30, -1, ch)`, its own
    /// sys-msg id), which its AI answers with
    /// `ChatMessagePresentOtherFellow(ch)`.
    pub fn present_other(&mut self, code: i32) {
        let ids = self.carry.gcmn.spcs.party();
        if self.carry.gcmn.spcs.num < 3 {
            return;
        }
        let Some(me) = ids.iter().position(|&i| i == code) else { return };
        let Some(ch) = self.combat.who(code) else { return };
        for (slot, &id) in ids.iter().enumerate() {
            if slot == 0 || slot == me {
                continue;
            }
            let Some(m) = self.combat.who(id) else { continue };
            let c = &mut self.combat;
            let sid = c.crew.sys_msg_id(m) as u16;
            c.crew.send(SysMsg::new(0x10011, sid, sid).carrying(-1, Some(ch)), 30);
        }
    }

    /// A party member's affect tint, when it is in the town.
    pub fn fellow_affect(&self, code: i32) -> Option<crate::chara::char::AffectColour> {
        self.combat.member_actor(code).map(|f| f.ch.affect)
    }
}

#[cfg(test)]
mod symbol_light_tests {
    use super::*;
    use crate::chara::kite::light_matrix;
    use crate::town::TownLights;

    /// The symbol's light at 1.0: half its orange (doubled, as VU1 does)
    /// on a model 500 below it, none 1000 or more away. It once reached
    /// the whole field, flickering with `symMain`'s random intensity.
    #[test]
    fn a_symbol_lights_only_near_it() {
        let at = |d: f32| {
            let town = TownLights { lights: vec![symbol_light([0, 0, ee::k(d), ONE], ONE)], ..TownLights::default() };
            light_matrix(&town, glam::Mat4::IDENTITY, false).colours[2]
        };
        let near = at(500.0);
        assert!((near[0] - 1.0).abs() < 1e-5 && (near[1] - 127.0 / 255.0).abs() < 2e-7 && near[2] == 0.0, "{near:?}");
        assert_eq!(at(1000.0), [0.0; 3]);
        assert_eq!(at(2500.0), [0.0; 3]);
    }
}
