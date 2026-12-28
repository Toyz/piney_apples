//! Where The World is: `ccGame`'s scene (main 0x003789cc's object, 0x88 bytes):
//! the area (0 a Root Town, 1 a field, 2 a dungeon), town, field, dungeon, floor
//! and block, each with the one before, and the calls that change it:
//! `ChangeArea(a, n)` (0x001674a0) and `ChangeScene` (0x00167380), which set
//! `lastTown` and the server by town, clear the battle and ask
//! `ChangeRequest(6, 7)`. -2 keeps a value, -1 is none
//! (docs/engine/field-game.md).

use piney_data::keyed::Keyed;
use std::sync::Arc;

use piney_battle::enemy::entry::DifficultyIn;
use piney_data::archive::Archive;
use piney_data::area::plan::Own;
use piney_data::area::{AreaFlags, AreaTables, EventAreaInfo, WordAttrs};
use piney_data::field::Look;
use piney_data::save::{SaveData, offset};
use piney_data::volume::Volume;
use piney_data::{Error, Result};
use piney_desktop::assets::SceneFile;

use crate::ee::V4;
use crate::hit::{HitModel, Hits};
use crate::town::lia_fail::{VISIT_SERVER, off_the_story};
use crate::town::{FogParams, TownLights};

pub mod map;
pub use map::{AreaMap, Disp, EnterCx, Exit, MapFrame};

/// What every area holds, a Root Town ([`crate::town::Town`]) and each
/// story map alike: its scene file (the stream `marker_pos` reads, +0x1a4
/// on an `EVENTAREA`), its collision, its light group, and
/// `WORLD_MAN.eventStartPos` as a story map's `SetStartPos` left it (w the
/// facing; a town's stays 0). Its draws take `fieldrand` where the game
/// keeps it, in the carry ([`crate::systems::Carried`]).
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct AreaCore {
    pub file: Keyed<SceneFile>,
    pub hits: Hits,
    pub lights: TownLights,
    pub start: V4,
    /// Dummies of the file whose rotation the game wrote (from Mutation
    /// on, `setMerchant`'s Event NPC's), by name: the markers read them so
    /// for as long as the file stays loaded, across a scene change to the
    /// same area too (the session carries them).
    pub written: Vec<(String, V4)>,
}

impl AreaCore {
    /// The part of a constructor every Root Town and the story maps on its
    /// shape share: the scene file `stem`, the light animation's lights at
    /// frame 1 in the class's table's order with the fog `SetFog` gives,
    /// and the file's collision on `volume` (the disc's square root).
    pub fn read(
        archive: &Arc<Archive>,
        volume: Volume,
        stem: &str,
        light_anim: &str,
        lights: &[(i32, &str)],
        fog: FogParams,
    ) -> Result<AreaCore> {
        let file = SceneFile::read(archive, stem)?;
        let anim = file.anim(light_anim).ok_or_else(|| Error::NotFound(light_anim.into()))?;
        let lights = TownLights { fog: Some(fog), ..crate::town::read_lights(&file, anim, lights, volume)? };
        let hits = Hits::new(volume, HitModel::read(volume, &file)?);
        Ok(AreaCore { file, hits, lights, start: [0; 4], written: Vec::new() })
    }
}

/// `@1489` (INF main 0x00306dc0): each town's server, as Infection's
/// `ccGame::ChangeScene` reads it ([`server_of_town`]).
const INF_SERVER_OF_TOWN: [i32; 8] = [0, 1, 2, 3, 4, 0, 1, 2];

/// `ccGame::ChangeScene`'s server for `town` on `volume`'s executable, or
/// None where it leaves the server as it was. Infection looks a town of 0
/// or more up in `@1489` (INF main 0x001673cc-0x001673ec); Mutation on set
/// the server to the town, whatever it is (MUT 0x00167560-0x0016756c, OUT
/// 0x001667b0, QUA 0x00166640): Quarantine's town 5 is server 5, and a
/// town of -1 makes the server -1.
pub fn server_of_town(volume: Volume, town: i32) -> Option<i32> {
    if volume.later() {
        return Some(town);
    }
    usize::try_from(town).ok().map(|t| INF_SERVER_OF_TOWN[t.min(7)])
}

/// The areas.
pub mod kind {
    pub const TOWN: i32 = 0;
    pub const FIELD: i32 = 1;
    pub const DUNGEON: i32 = 2;
}

/// `ccGame::ChangeRequest`'s mode 5, `ccSetupNewGame` (log in).
pub const NEW_GAME_MODE: i32 = 5;
/// `ccGame::ChangeRequest`'s mode 6, `ccSetupGameCtrl` (The World's set-up).
pub const GAME_CTRL_MODE: i32 = 6;

/// `ccGame`'s scene fields (+0x14..+0x48), and the executable whose
/// `ccGame` it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Scene {
    /// The volume whose code runs `ChangeScene` ([`server_of_town`]).
    pub exe: Volume,
    pub area: i32,
    pub area_prev: i32,
    pub server: i32,
    pub town: i32,
    pub field: i32,
    pub dungeon: i32,
    pub floor: i32,
    pub block: i32,
    pub server_prev: i32,
    pub town_prev: i32,
    pub field_prev: i32,
    pub dungeon_prev: i32,
    pub floor_prev: i32,
    pub block_prev: i32,
    /// `ccGame.gameCnt` (+0x64 .. +0x70): four clocks in sixtieths that
    /// `ccAddPlayTime` runs with the play time ([`Scene::add_play_time`]);
    /// every change zeroes [0], a new scene [1], and leaving a town (or
    /// nothing) [2]: [2] is the time since the Chaos Gate, the Zeit
    /// statue's.
    pub game_cnt: [i32; 4],
}

/// `ccAddPlayTime`'s limit: 0x0cdfe5c4 sixtieths, 999:59:59.
pub const PLAY_TIME_MAX: i32 = 0x0cdf_e5c4;

pub use piney_data::world::SceneTarget;

impl Scene {
    /// `ccGame::Init` (INF main 0x00167180)'s scene on `exe`'s code: the
    /// clocks zeroed, then `InitScene` ([`Scene::init_scene`]); at power-on
    /// and a soft reset.
    pub fn init(exe: Volume) -> Scene {
        Scene::scene_init(exe, [0; 4])
    }

    /// `ccGame::InitScene` (0x00167320): the area, every field and their
    /// previous values -1 (+0x14 .. +0x48); the clocks stay.
    pub fn init_scene(&mut self) {
        *self = Scene::scene_init(self.exe, self.game_cnt);
    }

    /// `InitScene`'s scene with the clocks `game_cnt`.
    fn scene_init(exe: Volume, game_cnt: [i32; 4]) -> Scene {
        Scene {
            exe,
            area: -1,
            area_prev: -1,
            server: -1,
            town: -1,
            field: -1,
            dungeon: -1,
            floor: -1,
            block: -1,
            server_prev: -1,
            town_prev: -1,
            field_prev: -1,
            dungeon_prev: -1,
            floor_prev: -1,
            block_prev: -1,
            game_cnt,
        }
    }

    /// `ccGame::ChangeRequest(mode, ..)` (INF main 0x001671e0), its part in
    /// the scene: `InitScene` for any mode but mode 6's set-up (so every
    /// way out of The World, log in's own request among them), then the
    /// clocks: `gameCnt[0]` zeroed, [1] when the scene is replaced
    /// (`CheckSceneReplace`), [2] when the area left was a town or none
    /// (`areaPrev` 0 or -1).
    pub fn change_request(&mut self, mode: i32) {
        if mode != GAME_CTRL_MODE {
            self.init_scene();
        }
        self.game_cnt[0] = 0;
        if self.changed() {
            self.game_cnt[1] = 0;
        }
        if matches!(self.area_prev, 0 | -1) {
            self.game_cnt[2] = 0;
        }
    }

    /// `ccAddPlayTime` (main 0x00167740)'s clocks: each of `gameCnt` plus
    /// `rate` (the frame rate, vertical blanks a frame), held at
    /// [`PLAY_TIME_MAX`]. Nothing while `gameCntStop` (+0x74) is set, which
    /// only a card write does, within its frame.
    pub fn add_play_time(&mut self, rate: i32) {
        for c in &mut self.game_cnt {
            *c = c.wrapping_add(rate).min(PLAY_TIME_MAX);
        }
    }

    /// TOPPAGE's Log in (`ccThToppageCtrl::_Exit`, toppage.prg
    /// 0x00401458): `ChangeRequest(5, 8)`, then
    /// `ChangeArea(0, saveData.lastTown)`.
    pub fn log_in(&mut self, save: &mut SaveData) {
        self.change_request(NEW_GAME_MODE);
        let town = i32::from(save.u8(offset::LAST_TOWN) as i8);
        self.change_area(kind::TOWN, town, save);
    }

    /// The first Log in after power-on ([`Scene::init`], [`Scene::log_in`]).
    pub fn first_log_in(exe: Volume, save: &mut SaveData) -> Scene {
        let mut s = Scene::init(exe);
        s.log_in(save);
        s
    }

    /// `ccGame::ChangeScene(a, t, fd, d, f, b)` (0x00167380): each field
    /// moved to its previous and set when the argument is -1 or more (the
    /// server by the town, [`server_of_town`]), then `ChangeRequest(6, 7)`
    /// ([`Scene::change_request`]).
    pub fn change_scene(&mut self, to: SceneTarget, save: &mut SaveData) {
        let SceneTarget { area: a, town: t, field: fd, dungeon: d, floor: f, block: b } = to;
        self.town_prev = self.town;
        if t >= -1 {
            self.town = t;
            save.set_u8(offset::LAST_TOWN, t as u8);
        }
        self.server_prev = self.server;
        if off_the_story(self.town, save) {
            self.server = VISIT_SERVER;
        } else if let Some(server) = server_of_town(self.exe, self.town) {
            self.server = server;
        }
        self.field_prev = self.field;
        if fd >= -1 {
            self.field = fd;
        }
        self.dungeon_prev = self.dungeon;
        if d >= -1 {
            self.dungeon = d;
        }
        self.floor_prev = self.floor;
        if f >= -1 {
            self.floor = f;
        }
        self.block_prev = self.block;
        if b >= -1 {
            self.block = b;
        }
        self.area_prev = self.area;
        if a >= -1 {
            self.area = a;
        }
        self.change_request(GAME_CTRL_MODE);
    }

    /// `ccGame::ChangeArea(a, n)`.
    pub fn change_area(&mut self, a: i32, n: i32, save: &mut SaveData) {
        let [a, t, fd, d, f, b] = Self::area_scene(a, n);
        self.change_scene(SceneTarget { area: a, town: t, field: fd, dungeon: d, floor: f, block: b }, save);
    }

    /// The `ChangeScene` arguments `ChangeArea(a, n)` passes.
    fn area_scene(a: i32, n: i32) -> [i32; 6] {
        match a {
            kind::TOWN => [0, n, -1, -1, -1, -1],
            kind::FIELD => [1, -2, n, -1, -1, -1],
            kind::DUNGEON => [2, -2, -2, n, 0, 0],
            _ => [0, 0, -1, -1, -1, -1],
        }
    }

    /// Whether `go` replaces the scene: [`Scene::changed`] once it is
    /// made, which `ccSetupGameCtrl` reads before its fade out (its
    /// `ccSoundFadeOut`).
    pub fn replaced_by(&self, go: piney_data::area::Go) -> bool {
        let [a, t, fd, d, ..] = match go {
            piney_data::area::Go::ChangeArea(a, n) => Self::area_scene(a, n),
            piney_data::area::Go::ChangeScene(s) => s,
        };
        let now = [self.area, self.town, self.field, self.dungeon];
        let next = [a, t, fd, d].into_iter().zip(now).map(|(v, old)| if v >= -1 { v } else { old });
        next.ne(now)
    }

    /// A `ChangeArea` or `ChangeScene` asked by someone who does not hold
    /// the scene (a menu, an event instruction).
    pub fn go(&mut self, go: piney_data::area::Go, save: &mut SaveData) {
        match go {
            piney_data::area::Go::ChangeArea(a, n) => self.change_area(a, n, save),
            piney_data::area::Go::ChangeScene([a, t, fd, d, f, b]) => {
                self.change_scene(SceneTarget { area: a, town: t, field: fd, dungeon: d, floor: f, block: b }, save)
            }
        }
    }

    /// `ccSetupGameCtrl`'s test (0x00168974): the area, the town, the field or
    /// the dungeon differs from the one before - a new scene, not a room or
    /// a floor of the same dungeon. A change fades the sound out and loads
    /// the area's sequence bank.
    /// What `ccSetupGameCtrl` calls once its fade out is over (INF main
    /// 0x00168b8c, MUT 0x00168d04), in every area: `ccAllSoundOff` for a
    /// replaced scene, which stops the last one's music before the event's
    /// phase-2 streams; else `ccEvVoiceStop`.
    pub fn sound_off(&self) -> crate::Request {
        if self.changed() { crate::Request::AllSoundOff } else { crate::Request::EvVoiceStop }
    }

    /// `cameraInit`'s test (INF main 0x00160a18): a dungeon's set-up on the
    /// floor of the same dungeon as before, where the field camera keeps
    /// its heading, pitch and distance.
    pub fn same_floor(&self) -> bool {
        self.area == kind::DUNGEON && self.dungeon == self.dungeon_prev && self.floor == self.floor_prev
    }

    pub fn changed(&self) -> bool {
        self.area != self.area_prev
            || self.town != self.town_prev
            || self.field != self.field_prev
            || self.dungeon != self.dungeon_prev
    }

    /// What `ccSetupGameCtrl` restocks for this scene (INF main
    /// 0x00168cb0-0x00168f74, the same in MUT and OUT): only a new scene;
    /// a town its trade lists, and the members' kit when the area left was
    /// not a town; a field or dungeon the trade lists when a town was left.
    /// Japan's Vols. 1 and 2 (INFJ main 0x00166c5c, MUTJ 0x00168a2c) do both
    /// each time, Vol. 1 not on the way into a dungeon.
    pub fn restock(&self, volume: Volume) -> Restock {
        match self.area {
            _ if !self.changed() => Restock::Nothing,
            kind::TOWN if volume.early() => Restock::KitAndTrades,
            kind::DUNGEON if volume.first() => Restock::Nothing,
            kind::FIELD | kind::DUNGEON if volume.early() && self.area_prev == kind::TOWN => Restock::KitAndTrades,
            kind::TOWN if self.area_prev != kind::TOWN => Restock::KitAndTrades,
            kind::TOWN => Restock::Trades,
            kind::FIELD | kind::DUNGEON if self.area_prev == kind::TOWN => Restock::Trades,
            _ => Restock::Nothing,
        }
    }
}

/// A scene set-up's restock ([`Scene::restock`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Restock {
    Nothing,
    /// `SetTradeItemTown`.
    Trades,
    /// `SetSpcItemTown`, then `SetTradeItemTown`.
    KitAndTrades,
}

impl Restock {
    /// Into the save; `server` is the scene's. The members' kit goes as far as
    /// the port's rules let them carry it.
    pub fn apply(self, state: &mut piney_desktop::SaveState, volume: Volume, server: i32) {
        use piney_battle::rules::restock::{set_spc_item_town, set_trade_item_town};
        let piney_desktop::SaveState { save, rules, main, .. } = state;
        let rand = &mut main.gens.rand;
        if self == Restock::KitAndTrades {
            let room = |save: &SaveData, member, (cat, id)| rules.room_for(save, member, cat, id).left;
            set_spc_item_town(save, volume, room);
        }
        if self != Restock::Nothing {
            set_trade_item_town(save, volume, server, &mut || rand.rand());
        }
    }
}

/// What `WORLD_MAN` holds of the area three words make
/// (`WORLD_MAN::SimGenerateCode` main 0x0019e5c0, `docs/engine/area-words.md`)
/// and `GO` reads: the field's and dungeons' seeds and attributes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct WorldMan {
    /// +0x44 `fieldSeed`, +0x48 `dungeonSeed[3]`.
    pub field_seed: u32,
    pub dungeon_seed: [u32; 3],
    /// +0x10 `fieldtype` (0-10), +0x0c `bgnum` (the weather).
    pub field_type: u32,
    pub weather: u32,
    /// The merged word parameters' `ground` and `object` (0-2).
    pub ground: u32,
    pub object: u32,
    /// The story area the words make (0 none): `GO` sets
    /// `eventAreaNumber` from `game.field` itself.
    pub event: i32,
    /// `IsProtectArea()`: the story area's `protect[1]`.
    pub protect: bool,
    /// +0x138 `dungeonLevelNum`, +0x13c `dungeonRoomNum`.
    pub level_max: u32,
    pub room_max: u32,
    /// The story area's `EVENTAREA_INFO.flag` (+0x24): `GO(1)`'s
    /// `SetHackFlag` (`hackFlag`, +0xf0); 2 for a random area, 3 in the
    /// crisis.
    pub hack: u32,
    /// The story area's `EVENTAREA_INFO.model` (+0x20): 1 for a story map
    /// of its own (an `EVENTAREA`), which also takes the event sound bank.
    pub field_model: i32,
    /// `dungeonType[]` (+0x34) as `SetDungeonTypeFromField` sets it.
    pub dungeon_type: [u8; 3],
    /// +0x14c .. +0x154 `A`, `B`, `C`: the three word IDs (the first, 131,
    /// makes a random dungeon four floors deep; Area Information shows
    /// them).
    pub words: [i32; 3],
    /// The merged `WORDPARAM` (`WORLD_MAN` +0x158): `areaLevel` (+0x20),
    /// `enemyOfs` (+0x24), `circleOfs`, `itemOfs`.
    pub area_level: i32,
    pub enemy_ofs: i32,
    pub circle_ofs: i32,
    pub item_ofs: i32,
    /// The story area's `EVENTAREA_INFO.enemy` (+0x18), 255 when it sets
    /// none (`ccRegisterDifficultyEnemy` then ranks by the level); 255
    /// outside a story area.
    pub ev_enemy: i32,
    /// +0x70 `eventStartPos`: where the last story map's `SetStartPos`
    /// stood the party (w its facing). Nothing else writes it, so it
    /// outlives the map: a map that sets none (Quarantine's field 126)
    /// stands the party where the last one did.
    pub event_start: [u32; 4],
    /// +0x100 `lastRoom`: the lake's room whose stairs led down to the
    /// second dungeon (`Enter`, main 0x0019e238), where `GO(2)` brings the
    /// party back up.
    pub last_room: i32,
    /// +0x58 `entryFlag[1..4]`, one a dungeon: `EntryGimmick` (main
    /// 0x001a1fe0) placed its boxes, portals and idols. A lake's stairs and
    /// `GoField` clear the one left (0x0019e104, 0x0019e240, 0x0019e45c);
    /// `GO(0)` and `GO(1)` clear all three (0x001a03b8, 0x001a0548).
    pub entry_flag: [bool; 3],
    /// +0x168 `warpFlag`: the last door gone through was a warp
    /// (`DUNGEON::GotoNextRoom`), so the party comes in by act 13. Only the
    /// next ordinary door clears it, `Init`, and from Mutation on the Sprite
    /// Ocarina: stairs leave it, so an arrival after them is quick too.
    pub warp_flag: bool,
    /// +0x128 `townMapMode`, `fieldMapMode`, `dungeonMapMode` on Japan's
    /// Vol. 1, whose save does not hold them: `Init` alone clears them.
    /// The others' `ccThGameCtrl` reads the save's each scene.
    #[serde(default)]
    pub map_modes: crate::map::MapModes,
    /// The port's: what a rule had the area made with (piney-rules'
    /// `AreaMade`). None of a story area's.
    #[serde(default)]
    pub own: Own,
}

/// Whether the crisis (`saveData.crisis`) hacks every field and dungeon of
/// `volume`: `GO` then sets `hackFlag` 3 whatever the area. Japan's Vol. 1
/// reads the byte for its towns alone, and from Japan's Vol. 3 on the areas
/// read it themselves ([`Corruption::crisis`]).
pub fn crisis_hacks(volume: Volume, crisis: bool) -> bool {
    crisis && !volume.first() && !volume.after_inf()
}

/// `WORLD_MAN.hackFlag` as `GO` (QUA main 0x001b1f80) leaves it: 2, or the
/// flag of the story area's `row` where it makes the area; 3 for any in
/// Infection's crisis, 2 for any once the world is healed.
fn hack_flag(volume: Volume, flags: AreaFlags, row: Option<&EventAreaInfo>) -> u32 {
    if crisis_hacks(volume, flags.crisis) {
        3
    } else if flags.healed {
        2
    } else {
        row.map_or(2, |i| i.flag as u32)
    }
}

/// What corrupts an area.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Corruption {
    /// `WORLD_MAN.hackFlag`: 3 in a hacked area, else 2.
    pub flag: u32,
    /// The crisis where the areas read it themselves, from Japan's Vol. 3
    /// on (`WORLD::Init` OUTJ gcmn 0x005cd9b0): it gives any area a hacked
    /// one's sky, light and fireflies, in a fog of its own, while the flag
    /// (so the field's file, the dungeon types and the menu's noise) stays.
    pub crisis: bool,
    /// [`AreaFlags::healed`]: the fireflies are made but neither move nor
    /// show, and no story dungeon has the E types.
    pub healed: bool,
}

impl Corruption {
    pub const NONE: Corruption = Corruption { flag: 2, crisis: false, healed: false };

    /// The save's `flags` as `volume`'s areas see them beside `flag`.
    pub fn of(volume: Volume, flag: u32, flags: AreaFlags) -> Corruption {
        Corruption { flag, crisis: flags.crisis && volume.after_inf(), healed: flags.healed }
    }

    pub fn hacked(self) -> bool {
        self.flag == 3
    }

    /// Hacked, or in the crisis.
    pub fn shows(self) -> bool {
        self.hacked() || self.crisis
    }

    pub fn look(self) -> Look {
        match self {
            Corruption { flag: 3, .. } => Look::Hacked,
            Corruption { crisis: true, .. } => Look::Crisis,
            _ => Look::Plain,
        }
    }
}

impl WorldMan {
    /// `WORLD_MAN` as `SimGenerateCode` leaves it for `code`
    /// (`piney_data::area`), and what `GO` reads of the story area it makes.
    pub fn from_code(code: &piney_data::area::AreaCode, tables: &AreaTables, flags: AreaFlags) -> WorldMan {
        let info = tables.event_area_info(code.event, code.flag71).filter(|_| code.event != 0);
        let dt = code.dungeon_type(tables, flags);
        WorldMan {
            field_seed: code.field_seed,
            dungeon_seed: code.dungeon_seed,
            field_type: code.attrs.field_type as u32,
            weather: code.attrs.weather as u32,
            ground: code.attrs.ground as u32,
            object: code.attrs.object as u32,
            event: code.event,
            protect: tables.is_protect_area(code.event, code.flag71),
            level_max: code.level_max as u32,
            room_max: code.room_max as u32,
            hack: code.own.hack(hack_flag(tables.volume, flags, info)),
            field_model: info.map_or(0, |i| i.model),
            dungeon_type: [dt[0], dt[1], 0],
            words: [code.a, code.b, code.c],
            area_level: code.attrs.area_level,
            enemy_ofs: code.attrs.enemy_ofs,
            circle_ofs: code.attrs.circle_ofs,
            item_ofs: code.attrs.item_ofs,
            ev_enemy: info.map_or(255, |i| i.enemy),
            // SimGenerateCode leaves these; the caller carries them over.
            event_start: [0; 4],
            last_room: 0,
            entry_flag: [false; 3],
            warp_flag: false,
            map_modes: Default::default(),
            own: code.own,
        }
    }

    /// `self` with what `before` held that the words do not write
    /// (`eventStartPos`, `lastRoom`, `entryFlag`, `warpFlag`, the map
    /// modes): a new area's words rewrite the code, not the rest of
    /// `WORLD_MAN`.
    pub fn keeping_own(self, before: &WorldMan) -> WorldMan {
        WorldMan {
            event_start: before.event_start,
            last_room: before.last_room,
            entry_flag: before.entry_flag,
            warp_flag: before.warp_flag,
            map_modes: before.map_modes,
            ..self
        }
    }

    /// `WORLD_MAN::Init` (INF main 0x0019ccb0, MUT 0x001b1720), log in's,
    /// on `self`: `warpFlag` and the map modes 0, `hackFlag` (+0xf0) 2 whatever the crisis, then the
    /// random area `code` ([`piney_data::area::world_man_init`]) by
    /// `SimGenerateCode` and `SetDungeonTypeFromField`; then
    /// `eventAreaNumber` = `game.field` (0x0019ce68), -1 as log in's
    /// `ChangeRequest` (`InitScene`) left it, for which `SetABC` makes
    /// nothing. `eventStartPos` (+0x70) it does not touch.
    pub fn init(self, code: &piney_data::area::AreaCode, tables: &AreaTables, flags: AreaFlags) -> WorldMan {
        let made = WorldMan::from_code(code, tables, flags);
        let map_modes = Default::default();
        WorldMan { hack: 2, event: -1, warp_flag: false, map_modes, ..made.keeping_own(&self) }
    }

    /// Instruction 118 `area n` for `n` 1-13 (`ccEvAreaCodeAdd`):
    /// `WORLD_MAN::Quit()` (which frees the map, not these fields) and
    /// `eventAreaNumber = n`; what `GO(1)` reads of the story area follows
    /// the new number's row (`GetEventAreaInfo()`), but for the hack flag of
    /// one with a map of its own, which `GO` leaves unread.
    pub fn with_event_number(&self, tables: &AreaTables, n: i32, flags: AreaFlags) -> WorldMan {
        let info = tables.event_area_info(n, flags.flag71).filter(|_| n != 0);
        let own = self.own_in(n);
        WorldMan {
            event: n,
            protect: tables.is_protect_area(n, flags.flag71),
            hack: own.hack(hack_flag(tables.volume, flags, info.filter(|i| i.model == 0))),
            own,
            field_model: info.map_or(0, |i| i.model),
            ev_enemy: info.map_or(255, |i| i.enemy),
            ..*self
        }
    }

    /// The hack flag as `GO(2)` leaves it (QUA main 0x001b1f80): the story
    /// area's, whatever map its field has.
    pub fn in_dungeon(self, tables: &AreaTables, n: i32, flags: AreaFlags) -> WorldMan {
        let info = tables.event_area_info(n, flags.flag71).filter(|_| n != 0);
        let own = self.own_in(n);
        WorldMan { hack: own.hack(hack_flag(tables.volume, flags, info)), own, ..self }
    }

    /// The hack flag as `GO(1)` leaves it where `Quit` kept the field: no
    /// row read, though the field it takes up again keeps its own.
    pub fn in_kept_field(self, volume: Volume, flags: AreaFlags) -> WorldMan {
        WorldMan { hack: self.own.hack(hack_flag(volume, flags, None)), ..self }
    }

    /// What a rule had made of it, as the story area `n` stands there: of one
    /// (`n` not 0) nothing.
    fn own_in(&self, n: i32) -> Own {
        if n == 0 { self.own } else { Own::default() }
    }

    /// The merged `WORDPARAM` (+0x158) again, but for `dungeonSize`, which
    /// went into the floors and the rooms.
    pub fn attrs(&self) -> WordAttrs {
        WordAttrs {
            field_type: self.field_type.cast_signed(),
            dungeon_size: 0,
            weather: self.weather.cast_signed(),
            ground: self.ground.cast_signed(),
            object: self.object.cast_signed(),
            area_level: self.area_level,
            enemy_ofs: self.enemy_ofs,
            item_ofs: self.item_ofs,
            circle_ofs: self.circle_ofs,
        }
    }

    /// `WORLD_MAN::GetFieldType()`'s def, None past the table.
    pub fn field(&self) -> Option<&'static crate::field::def::FieldDef> {
        crate::field::def::FieldDef::of(self.field_type)
    }

    /// The area has no field (field type 4): its first dungeon, a lake's,
    /// stands for the field.
    pub fn no_field(&self) -> bool {
        self.field().is_some_and(|d| !d.field)
    }

    /// `WORLD_MAN.timeSym` (+0x134, `SimGenerateCode`): the first word is
    /// "Chronicling" (131), whose dungeon ends at the Zeit statue.
    pub fn time_sym(&self) -> bool {
        self.words[0] == piney_data::area::TIME_SYM_WORD
    }

    /// `WORLD_MAN::GetFieldAttrb()`: the area's element (0-5) by field type
    /// and weather, as `docs/engine/area-words.md`'s `FIELD_ATTRIB` gives it
    /// (the function run over every input).
    pub fn field_attr(&self) -> i32 {
        piney_data::area::field_attr(self.field_type as i32, self.weather as i32)
    }

    /// What `ccRegisterDifficultyEnemy()` (main 0x001b7020) reads in the
    /// scene (`game.area`, `server`, `field`, `dungeon`, `floor`) of
    /// `WORLD_MAN`: `dungeonType[game.dungeon]`, the merged words' level
    /// and offset, the story area's `enemy` and `GetFieldAttrb()`
    /// ([`piney_battle::enemy::entry::difficulty`]).
    pub fn difficulty_in(&self, area: i32, server: i32, field: i32, dungeon: i32, floor: i32) -> DifficultyIn {
        let dungeon_type = usize::try_from(dungeon).ok().and_then(|d| self.dungeon_type.get(d));
        DifficultyIn {
            area,
            server,
            field,
            floor,
            dungeon_type: dungeon_type.map_or(0, |&t| i32::from(t)),
            area_level: self.area_level,
            enemy_ofs: self.enemy_ofs,
            ev_enemy: self.ev_enemy,
            field_attr: self.field_attr(),
        }
    }

    /// `WORLD_MAN::SetGenerateCode(a, b, c)` (main 0x0019eea0) on `server`
    /// (`ccGame.server`) with `save`'s flags: the area the three word IDs
    /// make, and the change of scene to it (its field, or its dungeon where
    /// there is no field). `None` for a word ID not in its slot's table.
    pub fn set_generate_code(
        tables: &AreaTables,
        words: [i32; 3],
        server: i32,
        save: &SaveData,
    ) -> Option<(WorldMan, piney_data::area::Go)> {
        let [a, b, c] = words;
        let code = piney_data::area::sim_generate_code(tables, a, b, c, server, piney_data::area::flag71(save))?;
        Some((WorldMan::from_code(&code, tables, AreaFlags::of(tables, save)), code.go()))
    }

    /// `WORLD::Generate`'s inputs (`piney_data::field::Params`).
    pub fn field_params(&self) -> piney_data::field::Params {
        piney_data::field::Params {
            seed: self.field_seed,
            field_type: self.field_type,
            weather: self.weather,
            ground: self.ground,
            object: self.object,
            event: self.event,
            protect: self.protect,
            skip_init: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Log in's `WORLD_MAN::Init` makes a random area with `hackFlag` 2
    /// and `eventAreaNumber` -1 (`game.field`), even in the crisis, and
    /// keeps the last story map's `eventStartPos`.
    #[test]
    fn init_keeps_the_start_and_sets_the_hack_flag() {
        use piney_data::store::Table;
        if !piney_data::store::has_tables(piney_data::volume::Volume::Inf) {
            eprintln!("skipped: no tables");
            return;
        }
        let t = piney_data::area::AreaTables::of(piney_data::volume::Volume::Inf);
        let (code, _) = piney_data::area::world_man_init(t, 1000, 0, false);
        let code = code.expect("an area");
        let before = WorldMan { event_start: [1, 2, 3, 4], hack: 3, event: 7, ..WorldMan::default() };
        let wm = before.init(&code, t, AreaFlags::in_crisis(true));
        assert_eq!((wm.hack, wm.event, wm.event_start), (2, -1, [1, 2, 3, 4]));
        assert_eq!(wm.words, [code.a, code.b, code.c]);
    }

    /// `GO`'s `hackFlag` for a hacked story area: its row's in the field and
    /// below it, 2 back in the field `Quit` kept, 2 throughout once event
    /// 314 has healed the world, and the crisis's 3 on Infection alone.
    #[test]
    fn go_sets_the_hack_flag_by_the_row() {
        use piney_data::store::Table;
        for volume in [Volume::Inf, Volume::Mut, Volume::Qua] {
            if !piney_data::store::has_tables(volume) {
                eprintln!("skipped {volume:?}: no tables");
                continue;
            }
            let t = AreaTables::of(volume);
            let plain = AreaFlags::default();
            let n = (14..200)
                .find(|&n| t.event_area_info(n, false).is_some_and(|i| i.flag == 3 && i.model == 0))
                .expect("a hacked story area");
            let hacks = |flags| {
                let field = WorldMan::default().with_event_number(t, n, flags);
                [field, field.in_dungeon(t, n, flags), field.in_kept_field(volume, flags)].map(|w| w.hack)
            };
            assert_eq!(hacks(plain), [3, 3, 2], "{volume:?}");
            assert_eq!(hacks(AreaFlags { healed: true, ..plain }), [2, 2, 2], "{volume:?}");
            let crisis = if volume == Volume::Inf { [3; 3] } else { [3, 3, 2] };
            assert_eq!(hacks(AreaFlags::in_crisis(true)), crisis, "{volume:?}");
        }
    }

    /// The crisis is the flag's up to America's Infection (Japan's Vol. 1
    /// has none), the areas' own from Japan's Vol. 3 on.
    #[test]
    fn the_crisis_shows_by_the_flag_or_beside_it() {
        for volume in Volume::ALL {
            let flags = AreaFlags::in_crisis(true);
            let c = Corruption::of(volume, hack_flag(volume, flags, None), flags);
            let look = match volume {
                Volume::InfJp => Look::Plain,
                Volume::MutJp | Volume::Inf => Look::Hacked,
                _ => Look::Crisis,
            };
            assert_eq!((c.look(), c.shows()), (look, look != Look::Plain), "{volume:?}");
        }
    }

    /// `ccSetupGameCtrl`'s restocks: each way out of a town the trade
    /// lists, a town from a field or dungeon or from Log in (`areaPrev`
    /// -1 after its `InitScene`) the kit too, nothing between a field and
    /// its dungeon or from a floor to the next.
    #[test]
    fn restocks_by_the_scene_left() {
        let mut save = SaveData::default();
        let mut s = Scene::first_log_in(Volume::Inf, &mut save);
        assert_eq!((s.area, s.area_prev), (kind::TOWN, -1));
        assert_eq!(s.restock(Volume::Inf), Restock::KitAndTrades);
        s.change_area(kind::FIELD, 14, &mut save);
        assert_eq!(s.restock(Volume::Inf), Restock::Trades);
        s.change_area(kind::DUNGEON, 14, &mut save);
        assert_eq!(s.restock(Volume::Inf), Restock::Nothing);
        s.change_scene(SceneTarget { area: 2, town: -2, field: -2, dungeon: -2, floor: 1, block: 0 }, &mut save);
        assert_eq!(s.restock(Volume::Inf), Restock::Nothing);
        s.change_area(kind::TOWN, 0, &mut save);
        assert_eq!(s.restock(Volume::Inf), Restock::KitAndTrades);
        s.change_area(kind::TOWN, 1, &mut save);
        assert_eq!(s.restock(Volume::Inf), Restock::Trades);
        s.change_area(kind::DUNGEON, 3, &mut save);
        assert_eq!(s.restock(Volume::Inf), Restock::Trades);
        // Log out (ChangeRequest(4)) and in again from the dungeon.
        s.game_cnt = [5, 6, 7, 8];
        s.change_request(4);
        s.log_in(&mut save);
        assert_eq!((s.area_prev, s.restock(Volume::Inf)), (-1, Restock::KitAndTrades));
        assert_eq!(s.game_cnt, [0, 0, 0, 8], "InitScene keeps the clocks; [3] runs on");
    }

    /// Japan's Vols. 1 and 2 restock the kit with the trade lists on every
    /// way in and out of a town; Vol. 1 nothing on the way into a dungeon.
    #[test]
    fn japan_restocks_both() {
        for v in [Volume::InfJp, Volume::MutJp] {
            let mut save = SaveData::default();
            let mut s = Scene::first_log_in(v, &mut save);
            assert_eq!(s.restock(v), Restock::KitAndTrades);
            s.change_area(kind::TOWN, 1, &mut save);
            assert_eq!(s.restock(v), Restock::KitAndTrades);
            s.change_area(kind::FIELD, 14, &mut save);
            assert_eq!(s.restock(v), Restock::KitAndTrades);
            s.change_area(kind::DUNGEON, 14, &mut save);
            assert_eq!(s.restock(v), Restock::Nothing);
            s.change_area(kind::TOWN, 0, &mut save);
            s.change_area(kind::DUNGEON, 3, &mut save);
            let kit = if v.first() { Restock::Nothing } else { Restock::KitAndTrades };
            assert_eq!(s.restock(v), kit);
        }
    }

    /// `gameCnt`: [2] runs from the town's gate through the field and
    /// the dungeon's floors (the Zeit statue's time); [1] restarts with
    /// each new scene, [0] at every change.
    #[test]
    fn the_clocks_run_from_the_gate() {
        let mut save = SaveData::default();
        let mut s = Scene::first_log_in(Volume::Inf, &mut save);
        for _ in 0..10 {
            s.add_play_time(1);
        }
        assert_eq!(s.game_cnt, [10, 10, 10, 10]);
        s.change_scene(SceneTarget::field(-2, 14), &mut save);
        assert_eq!(s.game_cnt, [0, 0, 0, 10]);
        s.add_play_time(2);
        s.change_area(kind::DUNGEON, 14, &mut save);
        assert_eq!(s.game_cnt, [0, 0, 2, 12]);
        s.add_play_time(3);
        // The next floor of the same dungeon: not a new scene.
        s.change_scene(SceneTarget { area: 2, town: -2, field: -2, dungeon: -2, floor: 1, block: 0 }, &mut save);
        assert_eq!(s.game_cnt, [0, 3, 5, 15]);
        s.game_cnt = [PLAY_TIME_MAX; 4];
        s.add_play_time(2);
        assert_eq!(s.game_cnt, [PLAY_TIME_MAX; 4]);
    }

    #[test]
    fn to_the_field_and_back() {
        let mut save = SaveData::default();
        let mut s = Scene::first_log_in(Volume::Inf, &mut save);
        assert_eq!((s.area, s.town, s.server, s.field), (0, 0, 0, -1));
        // Event 2's `scene area=1 town=0 field=14`.
        s.change_scene(SceneTarget::field(0, 14), &mut save);
        assert_eq!((s.area, s.area_prev, s.town, s.field, s.dungeon), (1, 0, 0, 14, -1));
        assert!(s.changed());
        // WORLD_MAN::Enter at the entrance: ChangeArea(2, 0).
        s.change_area(2, 0, &mut save);
        assert_eq!((s.area, s.area_prev, s.town, s.field, s.dungeon, s.floor, s.block), (2, 1, 0, 14, 0, 0, 0));
        // A door: ChangeScene(-2, ..., room 3) - the same scene.
        s.change_scene(SceneTarget { area: -2, town: -2, field: -2, dungeon: -2, floor: -2, block: 3 }, &mut save);
        assert_eq!((s.area, s.area_prev, s.block, s.block_prev), (2, 2, 3, 0));
        assert!(!s.changed());
        // Gate Out: ChangeArea(0, town).
        s.change_area(0, s.town.max(0), &mut save);
        assert_eq!((s.area, s.area_prev, s.town, s.field, s.dungeon), (0, 2, 0, -1, -1));
        assert_eq!(save.u8(offset::LAST_TOWN), 0);
    }

    #[test]
    fn the_gates_calls() {
        use piney_data::area::Go;
        let mut save = SaveData::default();
        let mut s = Scene::first_log_in(Volume::Inf, &mut save);
        // A story area's field from the Chaos Gate.
        s.go(Go::ChangeArea(1, 14), &mut save);
        assert_eq!((s.area, s.town, s.field, s.dungeon), (1, 0, 14, -1));
        // Field type 4: a story area's first dungeon at once.
        let mut s = Scene::first_log_in(Volume::Inf, &mut save);
        s.go(Go::ChangeScene([2, -2, 31, 0, 0, 0]), &mut save);
        assert_eq!((s.area, s.area_prev, s.town, s.field, s.dungeon, s.floor, s.block), (2, 0, 0, 31, 0, 0, 0));
        assert!(s.changed());
    }
}
