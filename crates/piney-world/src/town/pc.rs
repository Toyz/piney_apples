//! The walking PCs of a Root Town: `ccRtownPC` (gcmn `rtownnpc.cpp`,
//! 0x00506640-0x0050933c, 0x2f0 bytes over `ccGimmick`), the other "players"
//! wandering Mac Anu between its landmarks. Who: [`register_random_npc`]
//! (`ccRegisterRandomNpc`, main 0x001b7660) off the game's MT19937. Where:
//! `ccSetRtownPC` from [`Tables::mark_pos`], built by [`RtownPc::place`]. Each
//! frame [`RtownPc::routine`] and [`RtownPc::main`] (acts in `normalMode`,
//! routes by [`RtownPc::route_move`]); what it asks of the game comes out as
//! [`PcEvent`]s (docs/engine/field-game.md, "The walking PCs").

use piney_data::keyed::Keyed;
use std::sync::Arc;

use piney_data::archive::Archive;
use piney_data::names;
use piney_data::tables::world;
use piney_data::volume::{Revision, Volume};
use piney_data::{Error, Result};
use piney_desktop::assets::SceneFile;

use crate::chara::body::{Body, TRALL};
use crate::chara::char::{Char, check_camera_deg, w2p};
use crate::chara::navi::{Navi, NaviMap};
use crate::chara::npc::{Acts, Core, NpcRow};
use crate::ee::{self, F, ONE, V4, add, deg2rad, dot, get_dist3d, lt, mul, rad2deg, sinf, sqrtf_on, sub};
use crate::hit::{self, Hits, WALL_MASK};
use crate::systems::npcs::{NpcCast, NpcCtx};
use crate::town::ways::Ways;
use piney_battle::geom::{get_dirc, get_dirc_chg, get_dirc0, set_dirc};
use piney_battle::rand::{Genrand, Rng as _};
use piney_event::host::NpcCommand;

/// `ccLandHitCheck`'s mask for entries: floors with bit 1 (every floor of
/// Mac Anu has it).
pub const ENTRY_LAND_MASK: u32 = 0x2000_0002;
/// The kind of a walking PC's body (`bodyHit.type`): 2 up to Japan's
/// Vol. 3 and 8 after it (MUT gcmn 0x00522150), so Kite's `HitCheck` no
/// longer counts them as kind 2.
pub fn pc_kind(volume: Volume) -> u32 {
    if volume.later() { 8 } else { 2 }
}
/// Ids of the PCs' bodies in the character list: this plus the order they
/// were placed in.
pub const BODY_ID: u32 = 0x100;

/// Distances of `normalMode` and `move`.
const SHOW: F = 0x4589_8000; // 4400
const SHOW_NEAR: F = 0x4583_4000; // 4200
const ARRIVED: F = 0x42c8_0000; // 100
const NEAR_KITE: F = 0x4396_0000; // 300, the walls-only mask
const CHAT_NEAR: F = 0x42c8_0000; // 100: says hello
const WALK_SPD: F = 0x4128_0000; // 10.5
const EV_WALK_SPD: F = 0x4060_0000; // 3.5
const EV_ARRIVED: F = 0x42a0_0000; // 80
const FADE_STEP: F = 0x3ca3_d70a; // 0.02
/// Most PCs shown at once (`eventMng+0x18`).
const MAX_SHOWN: i32 = 10;
/// The gate's landmark in Mac Anu: act 7.
const GATE_LANDMARK: i8 = 44;

/// `rtownnpc.cpp`'s tables, the volume's (`tables::world`): a state writes
/// none of it and builds it again for its volume.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tables {
    /// `rtpcCcsName`: the files by `ccsType` (49; 50 from Mutation on).
    pub ccs_names: Vec<String>,
    /// `rtpcWeaponName[98]` (rows 30-127), `tvpcWeaponName` (159 on) and,
    /// from Mutation on, the sign PCs' (180 on).
    pub weapon_names: Vec<String>,
    pub tvpc_weapon_names: Vec<String>,
    pub sign_weapon_names: Vec<String>,
    /// From Mutation on, the SEARCH PCs' `markPos` by row - 159 and stage,
    /// and the dummies they stand at from stage 5 (MUT gcmn 0x0061c890,
    /// 0x0061c8c0).
    pub search_marks: Vec<Option<Vec<[i8; 4]>>>,
    pub search_dummies: Vec<String>,
    /// From Mutation on, the rows `ccRegisterRandomNpc` draws past the
    /// fifty walking PCs (MUT main 0x0032ef10).
    pub walk_extra_rows: Vec<i16>,
    /// How many fewer PCs walk on each server.
    fewer: &'static [i32],
    /// `rtpcAnmTbl[49]`: by `ccsType`, standing, walking, running (and for
    /// `ctw2` four more).
    pub anm_tbls: Vec<Vec<String>>,
    /// `rtpcChatTbl[4]`: what a PC says passing Kite.
    pub chat: [&'static str; 4],
    /// `rtpcChatMesShop[6][4]`: leaving a shop, by shop. Japan's Vol. 1
    /// has one list of 24 for them all (`rtpcChatTbl2`).
    pub chat_shop: Vec<Vec<piney_data::keyed::Name>>,
    /// `rtpcChatMes[4][13]`: a chat group's conversations; Japan's Vol. 1
    /// has one (`rtpc1ChatTbl`).
    pub chat_mes: Vec<Vec<piney_data::keyed::Name>>,
    /// `markPosTbl[16]` -> `markerTbl[5 towns][4]`: start, first target,
    /// chat group, place in it.
    pub mark_pos: [[[i8; 4]; 5]; 16],
    /// `merchanNum[5 towns][5]`: each merchant's landmark.
    pub merchan_num: [[i8; 5]; 5],
    /// Mutation's class and on (MUT gcmn 0x00522040), not Infection's.
    pub later: bool,
    /// Japan's Vol. 1's class, the first cut of it (INFJ gcmn 0x004bc490;
    /// docs/engine/japanese-vol1.md, "The town's player characters").
    pub first: bool,
}

impl piney_data::keyed::OfVolume for Tables {
    fn of_volume(v: Volume) -> Tables {
        Tables::of(v)
    }
}

impl Tables {
    pub fn of(volume: Volume) -> Tables {
        let w = world::of(volume);
        let names = |t: &[Option<&str>]| t.iter().map(|s| s.unwrap_or_default().to_owned()).collect::<Vec<_>>();
        let text = |t: &[Option<&'static str>], k: usize| t.get(k).copied().flatten().unwrap_or_default();
        let lines = |t: &[&[Option<&'static str>]]| {
            t.iter().map(|l| l.iter().map(|s| s.unwrap_or_default()).collect()).collect()
        };
        Tables {
            ccs_names: names(w.rtpc_ccs_names),
            weapon_names: names(w.rtpc_weapon_names),
            tvpc_weapon_names: names(w.tvpc_weapon_names),
            sign_weapon_names: names(w.sign_weapon_names),
            search_marks: w.search_marks.iter().map(|r| r.map(<[[i8; 4]]>::to_vec)).collect(),
            search_dummies: names(w.search_dummies),
            walk_extra_rows: w.walk_extra_rows.iter().map(|&r| r as i16).collect(),
            anm_tbls: w.rtpc_anms.iter().map(|r| names(r)).collect(),
            chat: std::array::from_fn(|k| text(w.rtpc_chat, k)),
            chat_shop: lines(w.rtpc_chat_shop),
            chat_mes: lines(w.rtpc_chat_mes),
            mark_pos: std::array::from_fn(|m| w.mark_pos.get(m).copied().unwrap_or_default()),
            merchan_num: w.merchan_num,
            // Japan's Vol. 3 has no case for the fifth server.
            fewer: match volume.revision() {
                _ if volume.later() => &FEWER,
                Revision::OutJp => &FEWER[..4],
                _ => &[],
            },
            later: volume.after_inf(),
            first: volume.revision() == Revision::InfJp,
        }
    }

    /// What a PC leaving shop `shop` says, by the draw `rand`. Japan's
    /// Vol. 1 masks the draw with 0x13, so of its 24 lines only 0 to 3 and
    /// 16 to 19 are ever said.
    fn shop_line(&self, shop: i16, rand: u32) -> piney_data::keyed::Name {
        let (list, k) = if self.first { (Some(0), rand & 0x13) } else { (usize::try_from(shop).ok(), rand & 3) };
        list.and_then(|l| self.chat_shop.get(l)?.get(k as usize)).copied().unwrap_or_default()
    }

    /// The weapons `ccRtownPC::ccRtownPC` hangs on a PC of `npcTbl` row
    /// `id` drawn from file type `ccs_type`: (hand node, weapon file, model).
    /// From Mutation on rows 180 on read the sign PCs' table, and type 35
    /// holds its weapon in the left hand (MUT gcmn 0x005227e0, 0x0052285c).
    pub fn weapons(&self, ccs_type: i32, id: i32) -> Vec<(&'static str, String, String)> {
        const L: &str = names::OBJ_T0_L_HAND;
        const R: &str = names::OBJ_T0_R_HAND;
        let later = self.later;
        let at = |t: &[String], k: i32| usize::try_from(k).ok().and_then(|k| t.get(k)).cloned().unwrap_or_default();
        let rt = at(&self.weapon_names, id - 30);
        let tv = if id < 180 { at(&self.tvpc_weapon_names, id - 159) } else { at(&self.sign_weapon_names, id - 180) };
        let one = |hand: &'static str, w: &String| vec![(hand, w.clone(), format!("MDL_{w}"))];
        let two = |w: &String| vec![(L, w.clone(), format!("MDL_{w}l")), (R, w.clone(), format!("MDL_{w}r"))];
        match ccs_type {
            2 => one(L, &rt),
            9 | 10 => two(&rt),
            k if k < 32 => {
                if id >= 128 || rt.is_empty() {
                    Vec::new()
                } else {
                    one(R, &rt)
                }
            }
            39 | 40 => two(&tv),
            35 if later => one(L, &tv),
            k if k < 41 => one(R, &tv),
            // 49 (`ctwmk`) is one of Mutation's.
            48 | 49 => one(R, &rt),
            _ => Vec::new(),
        }
    }
}

/// What `ccRegisterRandomNpc` draws from in a town: Infection's fifty
/// walking PCs, on Japan's Vol. 3 (OUTJ main 0x001d8590) fewer of them on
/// the later servers, and from Mutation on (MUT main 0x001ccdf0) also the
/// rows past them, each open once its event is done.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Pool {
    /// The rows past the fifty, each with whether it may be drawn.
    pub extra: Vec<(i16, bool)>,
    /// How many fewer PCs the town's server has (`game.server`).
    pub fewer: i32,
}

pub use piney_data::world::EXTRA_WALKER_EVENTS as EXTRA_EVENTS;
/// How many fewer PCs each server has (MUT main 0x001cce4c).
const FEWER: [i32; 5] = [0, 2, 6, 2, 10];

impl Pool {
    /// The volume's pool on server `server` with the save's events.
    pub fn of(tables: &Tables, server: i32, save: &piney_data::save::SaveData) -> Pool {
        Pool::with(tables, server, |n| save.event_flag(n) & piney_data::save::EVENT_DONE != 0)
    }

    /// The pool with `done` telling which events are done.
    pub fn with(tables: &Tables, server: i32, done: impl Fn(usize) -> bool) -> Pool {
        let extra = tables.walk_extra_rows.iter().zip(EXTRA_EVENTS).map(|(&r, n)| (r, done(n))).collect();
        let fewer = usize::try_from(server).ok().and_then(|k| tables.fewer.get(k)).copied().unwrap_or(0);
        Pool { extra, fewer }
    }

    /// Every row there is in it.
    pub(crate) fn rows(&self) -> impl Iterator<Item = i32> {
        let open = self.extra.iter().filter(|(_, open)| *open);
        piney_data::world::WALKING_PCS.chain(open.map(|&(row, _)| row.into()))
    }
}

/// `ccRegisterRandomNpc(reserved)` (main 0x001b7660; MUT 0x001ccdf0) in a
/// town: the rows of the walking PCs, by slot (-1 unused). The first
/// three slots draw among the fifty, the rest among the whole pool; a
/// draw taken moves on to the next free row.
pub fn register_random_npc(mt: &mut Genrand, reserved: i32, pool: &Pool) -> [i16; 16] {
    const FIFTY: usize = (piney_data::world::WALKING_PCS.end - piney_data::world::WALKING_PCS.start) as usize;
    let mut rows = [-1i16; 16];
    let n = 16 - reserved - pool.fewer;
    if n <= 0 {
        return rows;
    }
    let total = FIFTY + pool.extra.len();
    let mut used = vec![false; total];
    for (u, &(_, open)) in used[FIFTY..].iter_mut().zip(&pool.extra) {
        *u = !open;
    }
    for (k, slot) in rows.iter_mut().take(n as usize).enumerate() {
        let m = if k < 3 { FIFTY } else { total } as i32;
        let mut r = (mt.rand() % m).unsigned_abs() as usize;
        while used[r] {
            r = if r + 1 < total { r + 1 } else { 0 };
        }
        used[r] = true;
        *slot =
            if r < FIFTY { (piney_data::world::WALKING_PCS.start + r as i32) as i16 } else { pool.extra[r - FIFTY].0 };
    }
    rows
}

/// What a PC's frame asks of the rest of the game.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum PcEvent {
    /// `ccChatMsg::OpenChat(ccChat, pc, text)`: a chat bubble over it.
    Chat(#[serde(with = "piney_data::keyed::name")] piney_data::keyed::Name),
    /// `effTransfer(pc)`: the gate's transfer effect.
    Transfer,
    /// `rtpcCheckNote` (gcmn 0x00509160) on a step note (1 or 2):
    /// `ccSeSetParamPC(param, pc, ccsType)`, the step's sound where the PC
    /// stands on ground `attribute`, and `ccEffPawSmoke(pc, +0x2c0)` at its
    /// feet (none when the model has no foot nodes), heading `dirc_z`.
    Step { param: u32, ccs_type: i32, pos: V4, attribute: u32, feet: Option<[V4; 2]>, dirc_z: F, speed: F },
    /// From Mutation on, a SEARCH PC's going (`npc_act 5`): `effOpenBox`
    /// at its place, and at stage 5 `effVirusCrystal` there and
    /// `ccSeOn3DNote(167, pos, 40)` (MUT gcmn 0x00524568).
    Vanish { pos: V4, crystal: bool },
    /// Row 139's drain (`npc_act -3`, its second step; INF gcmn
    /// 0x00508d40, MUT 0x00525334): `ccSeOn(79)`, `effAfterDrain(pc, 0)`,
    /// `ccSeOn(60)`, then `effVirusCrystal` and `effRemoveTrap(pos, 103,
    /// 121)` at its place.
    Drained { pos: V4 },
}

/// The one `npcTbl` row `eventMode`'s -3 acts on (`+0x124 == 139`).
pub const DRAIN_ROW: i32 = 139;

/// The town's walking PCs' shared state: the globals of `rtownnpc.cpp` and
/// what they read of the rest of the game.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct TownPcs {
    #[serde(with = "piney_data::keyed::of_volume")]
    pub tables: Tables,
    pub map: NaviMap,
    /// `game->area` (0) and `game->town` (0 Mac Anu).
    pub area: i32,
    pub town: i32,
    /// `DMY_merchant1`-`5` in the town's file (`whatShop`).
    pub merchants: [Option<V4>; 5],
    /// `eventMng+0x18`: PCs shown.
    pub shown: i32,
    /// `eventMng+0x78c`: an event holds back the greetings.
    pub chat_hold: bool,
    /// `rtpcChatNum`, `rtpcChatCnt[3]`, `chatMesRandTbl` (which of
    /// `rtpcChatMes`), `talkFlagChatPC` (a chat group member is spoken to).
    pub chat_num: i32,
    pub chat_cnt: [i32; 3],
    pub chat_mes: usize,
    pub talk_flag: bool,
    /// PCs placed so far: each body's id in the character list is
    /// [`BODY_ID`] plus its number.
    pub placed: u32,
    /// From Mutation on, `ccSnd +0x13a`: the Flag Race is on (the world's,
    /// each frame).
    pub race_hold: bool,
    /// Not the game's: a rule's ways, for those with a marker in the place of
    /// the game's own.
    pub ways: Option<Ways>,
}

impl TownPcs {
    /// The state `ccThEntryCtrl` starts with in town `town` of the file
    /// `town_file` (its landmarks and merchants' dummies).
    pub fn new(volume: Volume, town: i32, town_file: &SceneFile) -> Result<TownPcs> {
        let dummy = |name: &str| {
            town_file
                .ccs
                .find_object(name)
                .and_then(|o| town_file.scene.dummies.get(&o))
                .map(|d| [d.pos.x.to_bits(), d.pos.y.to_bits(), d.pos.z.to_bits(), ONE])
        };
        Ok(TownPcs {
            tables: Tables::of(volume),
            map: NaviMap::read(volume, town as usize, town_file)?,
            area: 0,
            town,
            merchants: std::array::from_fn(|k| dummy(&format!("DMY_merchant{}", k + 1))),
            shown: 0,
            chat_hold: false,
            chat_num: 0,
            chat_cnt: [0; 3],
            chat_mes: 0,
            talk_flag: false,
            placed: 0,
            race_hold: false,
            ways: None,
        })
    }

    /// The same outside the towns (area 1 a field, 2 a dungeon), where
    /// only events place PCs: no landmarks, no merchants' dummies.
    pub fn outside(volume: Volume, area: i32, town: i32) -> Result<TownPcs> {
        Ok(TownPcs {
            tables: Tables::of(volume),
            map: NaviMap { volume, ..NaviMap::default() },
            area,
            town,
            merchants: [None; 5],
            shown: 0,
            chat_hold: false,
            chat_num: 0,
            chat_cnt: [0; 3],
            chat_mes: 0,
            talk_flag: false,
            placed: 0,
            race_hold: false,
            ways: None,
        })
    }

    /// A frame of chat group `group`'s talk: every 120 frames the next of
    /// its 13 lines, and after the last a pause as long before the first
    /// again. True as the pause ends. On Japan's Vol. 1 every 121 frames,
    /// round and round.
    fn talk_on(&mut self, group: usize) -> bool {
        const LINES: i32 = 13;
        let Some(cnt) = self.chat_cnt.get_mut(group) else { return false };
        *cnt += 1;
        if self.tables.first {
            if *cnt >= 121 {
                self.chat_num = (self.chat_num + 1) % LINES;
                *cnt = 0;
            }
            return false;
        }
        if *cnt >= 241 {
            *cnt = 0;
            return true;
        }
        if *cnt == 120 {
            self.chat_num = (self.chat_num + 1) % LINES;
            if self.chat_num != 0 {
                *cnt = 0;
            }
        }
        false
    }

    /// The rule's ways for the PC of `marker`: an event's or a SEARCH PC,
    /// which has none, keeps to the game's.
    fn ways_of(&self, marker: i32) -> Option<&Ways> {
        self.ways.as_ref().filter(|_| marker >= 0)
    }

    fn map_of(&self, marker: i32) -> &NaviMap {
        self.ways_of(marker).map_or(&self.map, |ways| &ways.map)
    }

    /// `markPosTbl[marker]` in this town.
    fn mark_pos(&self, marker: i32) -> [i8; 4] {
        let Ok(marker) = usize::try_from(marker) else { return [0; 4] };
        match &self.ways {
            Some(ways) => ways.slots.get(marker).copied(),
            None => self.tables.mark_pos.get(marker).and_then(|m| m.get(self.town as usize)).copied(),
        }
        .unwrap_or([0; 4])
    }

    /// Whether one who has come to `mark` goes out by a gate there. Japan's
    /// Vol. 1 does not ask for Mac Anu.
    fn leaves_at(&self, marker: i32, mark: i8) -> bool {
        match self.ways_of(marker) {
            Some(ways) => ways.gates.contains(&mark),
            None => mark == GATE_LANDMARK && (self.town == 0 || self.tables.first),
        }
    }

    /// The shop at `mark`: where it is, and which.
    fn shop_at(&self, marker: i32, mark: i8) -> Option<(V4, i16)> {
        if let Some(ways) = self.ways_of(marker) {
            return ways.shops.iter().find(|s| s.0 == mark).map(|&(_, at, shop)| (at, shop));
        }
        let row = self.tables.merchan_num.get(self.town as usize)?;
        let k = row.iter().position(|&m| m == mark)?;
        Some((self.merchants[k].unwrap_or([0, 0, 0, ONE]), k as i16))
    }

    /// Not the game's: a gate of a rule's that Kite, at `player`, has near
    /// enough for somebody to be seen at it, if fewer are than may be.
    fn gate_near(&self, marker: i32, player: V4, cc: &mut Genrand) -> Option<i8> {
        let Ways { map, gates, .. } = self.ways_of(marker)?;
        let near = |m: &i8| map.landmark_pos((*m).into()).is_some_and(|p| lt(get_dist3d(map.volume, p, player), SHOW));
        let gates: Vec<i8> = gates.iter().copied().filter(near).collect();
        if gates.is_empty() || self.shown >= MAX_SHOWN {
            return None;
        }
        Some(gates[cc.rand().unsigned_abs() as usize % gates.len()])
    }

    /// Where the PC of `marker` has landmark `num`.
    fn landmark(&self, marker: i32, num: i8, into: &mut V4) {
        if let Some(p) = self.map_of(marker).landmark_pos(i32::from(num)) {
            *into = p;
        }
    }
}

/// A walking PC: `ccRtownPC` over `ccEntryObj` over `ccChar`, its core
/// ([`Core`]: base, model, `bodyHit` +0x160, entry state, `actNum` +0x2a4,
/// `actProcess` +0x2a6, `actCnt` +0x2ac, `bodyHitFlag` +0x2b0 and
/// `bodyHitCnt` +0x2b2) and its own.
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct RtownPc {
    pub core: Core,
    /// The disc's volume (its collision's): its code's square root.
    pub volume: Volume,
    /// +0x100 `entParam.pos`.
    pub ent_pos: V4,
    /// +0x1e0 `thinkMode`: 0 its own (`normalMode`), 1 an event's.
    pub think_mode: u8,
    /// +0x1f0.
    pub navi: Navi,
    /// +0x260 `nextPos` (the landmark walked to), +0x270 `oldPos`, +0x280
    /// `evNextPos`.
    pub next_pos: V4,
    pub old_pos: V4,
    pub ev_next_pos: V4,
    /// +0x290 `chatGp`: `gpID`, `gpNum`.
    pub chat_gp: (i16, i16),
    /// +0x294 `transrate`, +0x298 `merchanDeg`.
    pub transrate: F,
    pub merchan_deg: F,
    /// +0x29c `npcNum` (the marker), +0x2a0 `ccsType`.
    pub npc_num: i32,
    pub ccs_type: i32,
    /// +0x2a8 `evActNum`, +0x2aa `evActProcess`.
    pub ev_act_num: i16,
    pub ev_act_process: i16,
    /// +0x2b4 `posCnt`, +0x2b6 `changeRouteCnt`, +0x2b8 `chatCnt`, +0x2ba
    /// `shopNum`.
    pub pos_cnt: i16,
    pub change_route_cnt: i16,
    pub chat_cnt: i16,
    pub shop_num: i16,
    /// +0x2bc `dist` (|posP| as last measured), +0x2c0 `walkSpd`.
    pub dist: F,
    pub walk_spd: F,
    /// +0x2c4 `markPos[4]`, +0x2c8 `targetNum`, `targetNumOld`,
    /// `targetNumStart`.
    pub mark_pos: [i8; 4],
    pub target_num: i8,
    pub target_num_old: i8,
    pub target_num_start: i8,
    /// +0x2cc `anmTbl`.
    pub anm_tbl: Vec<String>,
    /// +0x2d0 `thinkType` (1 in a chat group), +0x2d1 `changeRouteFlag`.
    pub think_type: u8,
    pub change_route_flag: u8,
    /// From Mutation on: +0x2d6, a SEARCH PC (its `searchMode`, MUT gcmn
    /// 0x005243f0, in place of `normalMode`); +0x2be, its stage; +0x2bc,
    /// the angle of its glimmer; +0x2d7, one of the PCs the Flag Race
    /// hides (a slot of 4 or more, even).
    pub search: bool,
    pub stage: i16,
    pub glimmer: i16,
    pub race_hide: bool,
    /// The weapons on its hands: (hand, model).
    pub weapons: Vec<(String, String)>,
    /// `changeTEX`: the texture `MAT_tex` takes (`ccClump::ChangeTex`; the
    /// draw layer has no texture swap yet, so it draws with its own).
    pub tex_swap: Option<String>,
    /// What this frame asked for.
    pub events: Vec<PcEvent>,
}

/// Where a PC comes from: a slot of the town's draw (its start and route
/// from `markPosTbl`), an event (at the origin, for `ccEntryEventMng` to
/// set at its marker), or from Mutation on a SEARCH event (`entry 3 row
/// marker -1`), at its stage's place.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Origin {
    Slot(i32),
    Event,
    Search(Search),
}

/// A SEARCH PC as its set-up (MUT gcmn 0x00521e50) makes it: its stage
/// (`eventStatus[row - 117]`), its `markPos`, and where it starts.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Search {
    pub stage: i16,
    pub mark_pos: [i8; 4],
    pub pos: V4,
    pub dirc: V4,
}

impl Search {
    /// The set-up for row `row` at stage `stage`: below stage 5 at its
    /// landmark (`markPos[0]`), from 5 at the dummy it names, facing the
    /// dummy's way for the first three; None for a row with no marks.
    pub fn set_up(town: &TownPcs, file: &SceneFile, row: i32, stage: i16) -> Option<Search> {
        let marks = town.tables.search_marks.get(usize::try_from(row - 159).ok()?)?.as_ref()?;
        let mark_pos = *marks.get(usize::try_from(stage).ok()?)?;
        let (mut pos, mut dirc) = (ee::VF0, ee::VF0);
        if stage < 5 {
            town.landmark(-1, mark_pos[0], &mut pos);
        } else {
            let name = town.tables.search_dummies.get(usize::try_from(mark_pos[0]).ok()?)?;
            let (p, r) = crate::event::dummy_in(file, name)?;
            pos = p;
            if mark_pos[0] < 3 {
                dirc = r;
            }
        }
        Some(Search { stage, mark_pos, pos, dirc })
    }
}

/// A PC's model as `ccRtownPC::ccRtownPC` builds it: the file's `CMP_trall`,
/// the weapons on its hands, the texture swap (`changeTEX`).
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct PcModel {
    pub body: piney_data::keyed::Shared<Body>,
    pub ccs_type: i32,
    pub weapons: Vec<(String, String)>,
    pub tex_swap: Option<String>,
}

/// Files read so far, by stem.
pub type Files = std::collections::HashMap<String, Keyed<SceneFile>>;

fn file(archive: &Arc<Archive>, files: &mut Files, stem: &str) -> Result<Keyed<SceneFile>> {
    if let Some(f) = files.get(stem) {
        return Ok(f.clone());
    }
    let f = SceneFile::read(archive, stem)?;
    files.insert(stem.to_string(), f.clone());
    Ok(f)
}

/// `ccRtownPC::ccRtownPC`'s model for `row`: the file, the weapons by its
/// `ccsType`, the palette swap; `files` keeps what was read.
pub fn load_model(archive: &Arc<Archive>, files: &mut Files, tables: &Tables, row: &NpcRow) -> Result<PcModel> {
    let stem = row.stem();
    let ccs_type = tables
        .ccs_names
        .iter()
        .position(|n| *n == stem)
        .ok_or_else(|| Error::NotFound(format!("{stem}: not a walking PC's file")))? as i32;
    let mut body = Body::of(file(archive, files, &stem)?, TRALL)?;
    let mut weapons = Vec::new();
    for (hand, wfile, model) in tables.weapons(ccs_type, i32::from(row.id)) {
        let Ok(w) = file(archive, files, &wfile.to_ascii_lowercase()) else { continue };
        if body.attach(hand, w, &model, None) {
            weapons.push((hand.to_string(), model));
        }
    }
    let tex_swap = (!row.clut.is_empty()).then(|| row.clut.clone());
    // changeTEX (gcmn 0x005076c0): the clump duplicated and `MAT_tex`
    // given the row's texture (`ccClump::ChangeTex`).
    if let Some(name) = &tex_swap {
        let ccs = &body.file.ccs;
        if let (Some(mat), Some(tex)) = (ccs.find_object(names::MAT_TEX), ccs.find_object(name)) {
            body.tex_swaps.push((mat, tex));
        }
    }
    Ok(PcModel { body: piney_data::keyed::Shared::new(body), ccs_type, weapons, tex_swap })
}

impl RtownPc {
    /// `ccSetRtownPC(row, marker)`, `ccEntryCtrl::entryObject`,
    /// `ccRtownPC::ccRtownPC` and `ccEntryCtrl::initObject`: the PC on its
    /// start landmark (or, with a negative marker, at the origin for an
    /// event to place), its body in the character list; Kite at `player`.
    pub fn place(
        t: &mut TownPcs,
        row: &NpcRow,
        model: &PcModel,
        marker: i32,
        player: V4,
        hits: &mut Hits,
        cc: &mut Genrand,
    ) -> Result<RtownPc> {
        let origin = if marker >= 0 { Origin::Slot(marker) } else { Origin::Event };
        RtownPc::place_as(t, row, model, origin, player, hits, cc)
    }

    /// [`RtownPc::place`] from any [`Origin`]: a SEARCH PC is made at its
    /// stage's place and set to walk its route (`markPos`) or stand (stage
    /// 5 on), off the character list, glimmering (MUT gcmn 0x00523058).
    pub fn place_as(
        t: &mut TownPcs,
        row: &NpcRow,
        model: &PcModel,
        origin: Origin,
        player: V4,
        hits: &mut Hits,
        cc: &mut Genrand,
    ) -> Result<RtownPc> {
        let marker = match origin {
            Origin::Slot(m) => m,
            Origin::Event | Origin::Search(_) => -1,
        };
        // ccEntryParamClear: pos and dirc (0, 0, 0, 1).
        let mut pos = ee::VF0;
        let mark_pos = t.mark_pos(marker);
        if marker >= 0 {
            t.landmark(marker, mark_pos[0], &mut pos);
        }
        let mut dirc = ee::VF0;
        if let Origin::Search(s) = origin {
            (pos, dirc) = (s.pos, s.dirc);
        }
        // entryObject, one object, entParam+0x44 -1: on the ground.
        pos[2] = hits.land(pos, ENTRY_LAND_MASK);
        let anm_tbl = t.tables.anm_tbls.get(model.ccs_type as usize).cloned().unwrap_or_default();
        let height = row.height;
        let width = row.width;
        let first = anm_tbl.get(2).cloned().unwrap_or_default();
        let mut ch = Char::new(model.body.clone(), &first, pos, ee::VF0, height, width)
            .or_else(|| {
                let anim = model.body.file.anims.first()?.object;
                let name = model.body.file.ccs.object_name(anim)?.to_string();
                Char::new(model.body.clone(), &name, pos, ee::VF0, height, width)
            })
            .ok_or_else(|| Error::Format(format!("{}: a walking PC with no animation", model.body.file.stem)))?;
        ch.dirc = dirc;
        ch.hit = hit::Body {
            pos,
            radius: 0x420c_0000, // 35
            height: 0x42f0_0000, // 120
            // On Japan's Vol. 1 every polygon, and it stays so.
            mask2: if t.tables.first { u32::MAX } else { WALL_MASK },
            kind: pc_kind(hits.volume),
            id: BODY_ID + t.placed,
            ..hit::Body::default()
        };
        t.placed += 1;
        let mut core = Core::new(row.clone(), ch);
        core.acts.num = 3;
        let mut pc = RtownPc {
            core,
            volume: hits.volume,
            ent_pos: pos,
            think_mode: 0,
            navi: Navi::default(),
            next_pos: [0; 4],
            old_pos: pos,
            ev_next_pos: [0; 4],
            chat_gp: (0, 0),
            transrate: ONE,
            merchan_deg: 0,
            npc_num: marker,
            ccs_type: model.ccs_type,
            ev_act_num: 0,
            ev_act_process: 0,
            pos_cnt: 0,
            change_route_cnt: 0,
            chat_cnt: 0,
            shop_num: -1,
            dist: 0,
            walk_spd: WALK_SPD,
            mark_pos,
            target_num: 0,
            target_num_old: 0,
            target_num_start: 0,
            anm_tbl,
            think_type: 0,
            change_route_flag: 0,
            search: false,
            stage: 0,
            glimmer: 0,
            race_hide: false,
            weapons: model.weapons.clone(),
            tex_swap: model.tex_swap.clone(),
            events: Vec::new(),
        };
        // From Mutation on a SEARCH TV PC (types 32-40) glimmers at 0.3
        // and walks at 3.5 (MUT gcmn 0x00522dbc).
        if let Origin::Search(s) = origin {
            pc.search = true;
            pc.stage = s.stage;
            if (32..41).contains(&pc.ccs_type) {
                pc.transrate = 0x3e99_999a;
                pc.walk_spd = EV_WALK_SPD;
            }
        }
        if marker >= 0 {
            pc.target_num = mark_pos[1];
            pc.target_num_old = pc.target_num;
            pc.target_num_start = mark_pos[0];
            pc.think_type = 0;
            if pc.target_num != -1 {
                pc.core.acts.num = 6;
            } else {
                pc.core.acts.num = 5;
                let a = deg2rad(((marker << 14) & 0xffff) as u16 as i16);
                let p = &mut pc.core.ch.pos;
                *p = ee::ahead(*p, 0x4348_0000, a);
                t.landmark(marker, mark_pos[0], &mut pc.next_pos);
                pc.think_type = 1;
                pc.chat_gp = (i16::from(mark_pos[2]), i16::from(mark_pos[3]));
                if let Some(c) = t.chat_cnt.get_mut(pc.chat_gp.0 as usize) {
                    *c = 0;
                }
                if pc.chat_gp.1 == 0 && !t.tables.first {
                    t.chat_mes = (cc.rand() & 3) as usize;
                    t.talk_flag = false;
                }
            }
            pc.think_mode = 0;
            pc.core.ch.dirc[2] = get_dirc(pc.core.ch.pos, pc.next_pos);
            // From Mutation on the slots of 4 and up, even, leave the town
            // while the Flag Race runs (MUT gcmn 0x00523010).
            pc.race_hide = t.tables.later && marker >= 3 && marker % 2 == 0;
        } else if let Origin::Search(s) = origin {
            // Below stage 5 it walks its route from its landmark (act 6),
            // from 5 it stands (act 8); off the character list either way.
            pc.think_mode = 0;
            pc.think_type = 0;
            pc.ev_act_num = -1;
            if s.stage < 5 {
                pc.mark_pos = s.mark_pos;
                pc.target_num = s.mark_pos[1];
                pc.target_num_old = pc.target_num;
                pc.target_num_start = s.mark_pos[0];
                pc.core.acts.num = 6;
            } else {
                pc.core.acts.num = 8;
            }
            hits.set_hit_sw(&mut pc.core.ch.hit, false);
        } else {
            pc.think_mode = 1;
            pc.ev_act_num = 2;
        }
        // deleteCmnd(1): off the list, and the entry control leaves it off.
        pc.core.entry.cmnd_flag = true;
        pc.core.entry.listed = false;
        pc.ent_pos = pc.core.ch.pos;
        // initObject: in its area; the body in the list; on the ground.
        pc.core.entry.obj_flag = true;
        hits.set_hit_sw(&mut pc.core.ch.hit, true);
        let mut p = pc.core.ch.pos;
        p[2] = hits.land(p, ENTRY_LAND_MASK);
        pc.ent_pos = p;
        pc.core.ch.pos = p;
        pc.core.ch.pos_p = w2p(p, player);
        Ok(pc)
    }

    fn set_anm(&mut self, k: usize) {
        if let Some(name) = self.anm_tbl.get(k).cloned() {
            self.core.ch.set_anim(&name);
        }
    }

    /// `ccRtownPC::main` (gcmn 0x00507c20; MUT 0x00523760): from Mutation
    /// on a SEARCH PC runs its `searchMode`, meets no one, makes no steps'
    /// sounds, and while it goes keeps the fade `routine` runs.
    pub fn main(&mut self, ctx: &mut NpcCtx, t: &mut TownPcs) {
        self.core.ch.pos_p = w2p(self.core.ch.pos, ctx.player);
        let hidden = match (self.think_mode, self.search) {
            (0, false) => self.normal_mode(ctx, t),
            (0, true) => self.search_mode(ctx, t),
            _ => self.event_mode(ctx, t),
        };
        if hidden {
            self.core.ch.drawn = false;
            return;
        }
        if !self.search {
            self.collide(ctx, t.tables.first);
        }
        if check_camera_deg(self.core.ch.pos, 12288, ctx.cams.active(), ctx.player) {
            // _AnimateForward, then NoteProcess through rtpcCheckNote.
            let (_, notes) = self.core.ch.play.forward_notes(&self.core.ch.body.file);
            for (event, param) in notes {
                if matches!(event, 1 | 2) && !self.search {
                    self.step_note(param);
                }
            }
            if !(self.search && self.ev_act_num == 5) {
                self.core.ch.transparency = self.transrate;
                self.core.ch.set_transparency = self.transrate;
            }
            self.core.ch.fade(ctx.cams, ctx.player);
        } else {
            self.core.ch.drawn = false;
        }
    }

    /// `main`'s `CollisionDetection` (its walls only near Kite, but on
    /// Japan's Vol. 1), and in its own mode the push.
    fn collide(&mut self, ctx: &mut NpcCtx, first: bool) {
        if !first {
            self.core.ch.hit.mask2 = if lt(self.core.entry.pl_dist, NEAR_KITE) { WALL_MASK } else { 1 };
        }
        self.core.touch.collide(&mut self.core.ch, ctx.hits, self.think_mode == 0);
    }

    /// `rtpcCheckNote` on a step note: its sound and dust.
    fn step_note(&mut self, param: u32) {
        let c = &self.core.ch;
        let feet = c.body.feet_at(&c.play, c.root());
        self.events.push(PcEvent::Step {
            param,
            ccs_type: self.ccs_type,
            pos: c.pos,
            attribute: c.hit_attribute,
            feet,
            dirc_z: c.dirc[2],
            speed: self.walk_spd,
        });
    }

    /// |posP|: the distance to Kite in the plane and the PC's own height.
    fn pos_p_len(&self) -> F {
        sqrtf_on(self.volume, dot(self.core.ch.pos_p, self.core.ch.pos_p))
    }

    /// `ccRtownPC::normalMode` (0x00507de0): true when the PC is hidden this
    /// frame (nothing collides or draws).
    fn normal_mode(&mut self, ctx: &mut NpcCtx, t: &mut TownPcs) -> bool {
        match self.core.acts.num {
            0 => {
                if let Some(gate) = t.gate_near(self.npc_num, ctx.player, ctx.cc) {
                    self.come_by(gate, ctx, t);
                } else if t.shown < MAX_SHOWN {
                    let d = self.pos_p_len();
                    self.dist = d;
                    if lt(d, SHOW) {
                        self.core.acts.num = 1;
                        t.landmark(self.npc_num, self.mark_pos[0], &mut self.core.ch.pos);
                        self.change_route(t, false, ctx.hits, ctx.cc);
                    }
                }
                true
            }
            1 => {
                let shown = t.shown;
                if shown < MAX_SHOWN {
                    let d = self.pos_p_len();
                    if lt(d, SHOW) && !ee::le(d, SHOW_NEAR) {
                        if lt(self.dist, d) {
                            self.dist = d;
                            return true;
                        }
                        self.core.acts.num = 3;
                        self.core.acts.process = 0;
                        ctx.hits.hit_enable(&mut self.core.ch.hit);
                        t.shown += 1;
                        self.core.entry.entry_cmnd();
                        self.transrate = ONE;
                        return false;
                    }
                }
                self.core.acts.num = 0;
                true
            }
            6 => {
                let mut goal = [0; 4];
                t.landmark(self.npc_num, self.target_num, &mut goal);
                self.route_search(t, goal, ctx.hits);
                self.navi.landmark += 1;
                self.destination(t);
                self.core.acts.num = 3;
                self.core.entry.entry_cmnd();
                ctx.hits.hit_enable(&mut self.core.ch.hit);
                t.shown += 1;
                false
            }
            2 => {
                if self.core.acts.process == 0 {
                    self.set_anm(0);
                    self.core.acts.process += 1;
                }
                self.core.ch.dirc[2] = set_dirc(self.core.ch.dirc[2], self.core.entry.pl_dirc, 64);
                false
            }
            3 => {
                match self.core.acts.process {
                    0 => {
                        self.set_anm(2);
                        self.core.acts.process += 1;
                    }
                    1 => {
                        let d = self.pos_p_len();
                        self.dist = d;
                        if !ee::le(d, SHOW) {
                            self.core.acts.num = 0;
                            self.core.acts.process = 0;
                            ctx.hits.hit_disable(&mut self.core.ch.hit);
                            t.shown -= 1;
                            self.core.entry.delete_cmnd_list();
                            return true;
                        }
                    }
                    _ => {}
                }
                self.route_move(ctx, t);
                // From Mutation on, after its move, one the Flag Race hides
                // leaves while it runs (MUT gcmn 0x00523cac).
                if self.race_hide && t.race_hold {
                    self.core.acts.num = 9;
                    self.core.acts.process = 0;
                }
                false
            }
            4 => self.shop_visit(ctx, t),
            5 => {
                if t.talk_flag {
                    return false;
                }
                match self.core.acts.process {
                    0 => {
                        ctx.hits.hit_enable(&mut self.core.ch.hit);
                        t.shown += 1;
                        self.core.entry.entry_cmnd();
                        self.set_anm(0);
                        self.core.acts.process += 1;
                        self.core.acts.cnt = 0;
                        t.chat_num = 0;
                        false
                    }
                    1 => {
                        if lt(self.core.entry.pl_dist, SHOW) {
                            if !t.tables.first {
                                let to = get_dirc0(self.core.ch.pos, self.next_pos);
                                self.core.ch.dirc[2] = set_dirc(self.core.ch.dirc[2], to, 64);
                            }
                            let (id, num) = self.chat_gp;
                            if num == 0 && t.talk_on(id as usize) {
                                self.core.acts.cnt = 0;
                            }
                            if t.chat_num % 3 == i32::from(num) {
                                if self.core.acts.cnt == 0 {
                                    let text = t.tables.chat_mes[t.chat_mes][t.chat_num as usize];
                                    self.events.push(PcEvent::Chat(text));
                                    self.core.acts.cnt = 1;
                                }
                            } else {
                                self.core.acts.cnt = 0;
                            }
                        }
                        false
                    }
                    2 => {
                        let shown = t.shown;
                        if shown < MAX_SHOWN {
                            let d = self.pos_p_len();
                            if lt(d, SHOW) && !ee::le(d, SHOW_NEAR) {
                                if lt(self.dist, d) {
                                    self.dist = d;
                                    return true;
                                }
                                self.core.acts.process = 0;
                            }
                        }
                        false
                    }
                    _ => false,
                }
            }
            7 => self.gate_visit(ctx, t, true),
            // From Mutation on (MUT gcmn 0x00524320): out of the town while
            // the Flag Race runs, back to walking after it.
            9 => match self.core.acts.process {
                0 => {
                    ctx.hits.hit_disable(&mut self.core.ch.hit);
                    t.shown -= 1;
                    self.core.entry.delete_cmnd_list();
                    self.core.acts.process += 1;
                    false
                }
                1 => {
                    if !t.race_hold {
                        self.core.acts.num = 3;
                        self.core.acts.process = 0;
                        self.core.entry.entry_cmnd();
                        ctx.hits.hit_enable(&mut self.core.ch.hit);
                        t.shown += 1;
                    }
                    true
                }
                _ => false,
            },
            _ => false,
        }
    }

    /// From Mutation on, `searchMode` (MUT gcmn 0x005243f0): a SEARCH PC's
    /// acts. It glimmers (0.3 sin of a turning angle, at least 0.1) unless
    /// spoken to; an event's `npc_act` 2 turns it to Kite, 5 makes it go
    /// (`effOpenBox`, the crystal at its last stage), 6 hides it. Its walk
    /// is `normalMode`'s, slower, off the character list. True when hidden.
    fn search_mode(&mut self, ctx: &mut NpcCtx, t: &mut TownPcs) -> bool {
        const GLIMMER: F = 0x3e99_999a; // 0.3
        const FAINTEST: F = 0x3dcc_cccd; // 0.1
        const BRIGHTEST: F = 0x3f4c_cccd; // 0.8
        if self.ev_act_num != 5 && self.core.acts.num != 2 {
            let tr = mul(GLIMMER, sinf(deg2rad(self.glimmer)));
            self.transrate = if lt(tr, FAINTEST) { FAINTEST } else { tr };
            self.glimmer = self.glimmer.wrapping_add(256) & 0x7fff;
        }
        match self.ev_act_num {
            6 => {
                self.transrate = 0;
                return true;
            }
            5 => match self.ev_act_process {
                0 => {
                    self.transrate = 0;
                    ctx.hits.hit_disable(&mut self.core.ch.hit);
                    t.shown -= 1;
                    self.core.entry.delete_cmnd_list();
                    self.ev_act_process += 1;
                    self.core.acts.cnt = 0;
                    self.core.acts.num = -1;
                    self.core.entry.fade_flag = 2;
                    self.core.entry.fade_cnt = 30;
                    // saveData.eventStatus[row - 117] (+0x6483 + row).
                    let status = usize::try_from(self.core.row.id - 117).ok().map(|k| ctx.save.event_status(k));
                    self.events.push(PcEvent::Vanish { pos: self.core.ch.pos, crystal: status == Some(5) });
                }
                1 | 2 => {
                    let c = self.core.acts.cnt;
                    self.core.acts.cnt += 1;
                    if c >= if self.ev_act_process == 1 { 6 } else { 26 } {
                        self.ev_act_process += 1;
                    }
                }
                3 => return true,
                _ => {}
            },
            2 => {
                self.core.acts.num = 2;
                self.core.acts.process = 0;
                self.ev_act_num = -1;
            }
            _ => {}
        }
        match self.core.acts.num {
            0 => {
                if t.shown < MAX_SHOWN {
                    let d = self.pos_p_len();
                    self.dist = d;
                    if lt(d, SHOW) {
                        self.core.acts.num = 1;
                        t.landmark(self.npc_num, self.mark_pos[0], &mut self.core.ch.pos);
                        self.change_route(t, false, ctx.hits, ctx.cc);
                    }
                }
                true
            }
            1 => {
                if t.shown < MAX_SHOWN {
                    let d = self.pos_p_len();
                    if lt(d, SHOW) && !ee::le(d, SHOW_NEAR) {
                        if lt(self.dist, d) {
                            self.dist = d;
                            return true;
                        }
                        self.core.acts.num = 3;
                        self.core.acts.process = 0;
                        t.shown += 1;
                        self.core.entry.entry_cmnd();
                        self.transrate = GLIMMER;
                        return false;
                    }
                }
                self.core.acts.num = 0;
                true
            }
            2 => {
                if self.core.acts.process == 0 {
                    self.set_anm(0);
                    self.core.acts.process += 1;
                }
                let tr = add(self.transrate, FADE_STEP);
                self.transrate = if ee::le(tr, BRIGHTEST) { tr } else { BRIGHTEST };
                self.core.ch.dirc[2] = set_dirc(self.core.ch.dirc[2], self.core.entry.pl_dirc, 64);
                false
            }
            3 => {
                if self.core.acts.process == 0 {
                    self.set_anm(1);
                    self.core.acts.process += 1;
                }
                self.route_move(ctx, t);
                false
            }
            4 => self.shop_visit(ctx, t),
            6 => {
                let mut goal = [0; 4];
                t.landmark(self.npc_num, self.target_num, &mut goal);
                self.route_search(t, goal, ctx.hits);
                self.navi.landmark += 1;
                self.destination(t);
                self.core.acts.num = 3;
                self.core.entry.entry_cmnd();
                ctx.hits.hit_disable(&mut self.core.ch.hit);
                t.shown += 1;
                false
            }
            7 => self.gate_visit(ctx, t, false),
            8 => {
                if self.core.acts.process == 0 {
                    self.core.entry.entry_cmnd();
                    ctx.hits.hit_disable(&mut self.core.ch.hit);
                    t.shown += 1;
                    self.set_anm(0);
                    self.core.acts.process += 1;
                }
                false
            }
            _ => false,
        }
    }

    /// `normalMode`'s and `searchMode`'s act 4: at a shop's landmark, a
    /// look at the shop for 61 frames, then on with a line.
    fn shop_visit(&mut self, ctx: &mut NpcCtx, t: &mut TownPcs) -> bool {
        match self.core.acts.process {
            0 => {
                if self.what_shop(t) {
                    self.set_anm(0);
                    self.core.acts.process += 1;
                    self.core.acts.cnt = 0;
                } else {
                    self.core.acts.process = 1;
                    self.core.acts.num = 3;
                    self.core.acts.cnt = 0;
                    self.change_route(t, true, ctx.hits, ctx.cc);
                }
            }
            1 => {
                self.core.ch.dirc[2] = set_dirc(self.core.ch.dirc[2], self.merchan_deg, 64);
                let c = self.core.acts.cnt;
                self.core.acts.cnt += 1;
                if c >= 61 {
                    self.core.acts.cnt = 0;
                    self.change_route(t, true, ctx.hits, ctx.cc);
                    self.core.acts.process += 1;
                }
            }
            2 => {
                let c = self.core.acts.cnt;
                self.core.acts.cnt += 1;
                if c >= 31 {
                    self.core.acts.process = 0;
                    self.core.acts.num = 3;
                    let text = t.tables.shop_line(self.shop_num, ctx.cc.rand() as u32);
                    self.events.push(PcEvent::Chat(text));
                }
            }
            _ => {}
        }
        false
    }

    /// Act 7: at Mac Anu's gate, out through it, a breath, and back in;
    /// in `normalMode` back onto the character list (`hit`), a SEARCH PC
    /// not.
    fn gate_visit(&mut self, ctx: &mut NpcCtx, t: &mut TownPcs, hit: bool) -> bool {
        match self.core.acts.process {
            0 => {
                self.set_anm(0);
                self.core.acts.process += 1;
            }
            1 => {
                ctx.hits.hit_disable(&mut self.core.ch.hit);
                t.shown -= 1;
                self.core.entry.delete_cmnd_list();
                self.events.push(PcEvent::Transfer);
                self.core.acts.process += 1;
            }
            2 => {
                let tr = sub(self.transrate, FADE_STEP);
                self.transrate = tr;
                if lt(tr, 0) {
                    self.transrate = 0;
                    self.core.acts.process += 1;
                    self.core.acts.cnt = 0;
                    self.change_route(t, true, ctx.hits, ctx.cc);
                }
            }
            3 => {
                let c = self.core.acts.cnt;
                self.core.acts.cnt += 1;
                if c >= 91 {
                    self.core.acts.process += 1;
                    self.events.push(PcEvent::Transfer);
                }
                let to = get_dirc0(self.core.ch.pos, self.next_pos);
                self.core.ch.dirc[2] = set_dirc(self.core.ch.dirc[2], to, 64);
            }
            4 => {
                let tr = add(self.transrate, FADE_STEP);
                self.transrate = tr;
                if !ee::le(tr, ONE) {
                    self.transrate = ONE;
                    self.core.acts.process += 1;
                    self.core.acts.cnt = 0;
                }
            }
            5 => {
                self.core.acts.num = 3;
                self.core.acts.process = 0;
                self.core.entry.entry_cmnd();
                if hit {
                    ctx.hits.hit_enable(&mut self.core.ch.hit);
                }
                t.shown += 1;
            }
            _ => {}
        }
        false
    }

    /// Not the game's: one who was out of sight comes into the town by `gate`,
    /// after a while, as one who has gone out comes back.
    fn come_by(&mut self, gate: i8, ctx: &mut NpcCtx, t: &TownPcs) {
        const LATE: i32 = 0x1ff;
        t.landmark(self.npc_num, gate, &mut self.core.ch.pos);
        (self.target_num, self.target_num_old) = (gate, gate);
        self.change_route(t, true, ctx.hits, ctx.cc);
        self.transrate = 0;
        self.core.acts = Acts { num: 7, process: 3, cnt: -(ctx.cc.rand() & LATE) };
    }

    fn route_search(&mut self, t: &TownPcs, goal: V4, hits: &mut Hits) {
        self.navi.route_search(t.map_of(self.npc_num), self.core.ch.pos, goal, hits);
    }

    fn destination(&mut self, t: &TownPcs) {
        self.navi.destination(t.map_of(self.npc_num), &mut self.next_pos);
    }

    /// `ccRtownPC::move` (0x005077f0).
    pub fn route_move(&mut self, ctx: &mut NpcCtx, t: &mut TownPcs) {
        let d = get_dist3d(self.volume, self.core.ch.pos, self.next_pos);
        let mut a = get_dirc(self.core.ch.pos, self.next_pos);
        let mut s1 = rad2deg(self.core.ch.dirc[2]) as u16 as i32;
        let s2 = rad2deg(a) as u16 as i32;
        let chg = get_dirc_chg(s1 as u16 as i16, s2 as u16 as i16, 64);
        s1 = (s1 + (chg & 0xffff)) & 0xffff;
        self.core.ch.dirc[2] = deg2rad(s1 as u16 as i16);
        let step = |pc: &mut RtownPc, a: F| {
            let p = &mut pc.core.ch.pos;
            *p = ee::ahead(*p, pc.walk_spd, a);
        };
        if (s2 - s1 + 4096) & 0xffff < 8192 {
            if !ee::le(d, ARRIVED) && self.pos_cnt < 61 {
                if self.change_route_flag == 0 {
                    a = self.core.touch.avoid(a);
                }
                step(self, a);
                if self.chat_cnt == 0 {
                    // From Mutation on a SEARCH PC greets no one (MUT gcmn
                    // 0x005234fc).
                    if lt(self.core.entry.pl_dist, CHAT_NEAR) && !self.search {
                        let r = (ctx.cc.rand() & 3) as usize;
                        if !t.chat_hold {
                            let text = t.tables.chat[r];
                            self.events.push(PcEvent::Chat(text));
                        }
                        self.chat_cnt = 1;
                    }
                } else {
                    self.chat_cnt += 1;
                    if self.chat_cnt >= 61 {
                        self.chat_cnt = 0;
                    }
                }
            } else if self.pos_cnt >= 61 {
                self.change_route(t, false, ctx.hits, ctx.cc);
                self.pos_cnt = 0;
            } else {
                self.navi.landmark += 1;
                if self.navi.landmark < self.navi.step {
                    self.destination(t);
                    self.pos_cnt = 0;
                    step(self, a);
                } else {
                    self.core.acts.num = 4;
                    self.core.acts.process = 0;
                    self.pos_cnt = 0;
                    if t.leaves_at(self.npc_num, self.target_num) {
                        self.core.acts.num = 7;
                    }
                }
            }
        }
        // ccTransPosW2M (no wrap in a town) and the ground.
        let mut p = self.core.ch.pos;
        p[3] = ONE;
        self.core.ch.pos[2] = ctx.hits.land(p, ENTRY_LAND_MASK);
        self.core.ch.hit_attribute = ctx.hits.attribute();
        if self.pos_cnt == 60 {
            if ee::le(get_dist3d(self.volume, self.core.ch.pos, self.old_pos), ARRIVED) {
                self.return_route(t, ctx.hits);
                self.pos_cnt = 0;
                self.change_route_flag = 1;
                // On Japan's Vol. 1 one turned back four times over gives
                // up: gone where it stands, still counted as shown. A rule's
                // turns back as on the later discs, or in time nobody would
                // be let in.
                if t.tables.first && t.ways_of(self.npc_num).is_none() {
                    if self.change_route_cnt >= 4 {
                        self.core.entry.delete_cmnd_list();
                        self.core.acts.num = 1;
                    }
                    self.change_route_cnt += 1;
                }
            } else {
                self.pos_cnt = 0;
                self.change_route_cnt = 0;
                self.change_route_flag = 0;
            }
        }
        if self.pos_cnt == 0 {
            self.old_pos = self.core.ch.pos;
        }
        self.pos_cnt += 1;
    }

    /// `ccRtownPC::whatShop` (0x00508e50): at a merchant's landmark, the
    /// heading to its dummy and the shop (which Japan's Vol. 1 does not
    /// note).
    fn what_shop(&mut self, t: &TownPcs) -> bool {
        self.shop_num = -1;
        let Some((dummy, shop)) = t.shop_at(self.npc_num, self.target_num) else { return false };
        self.merchan_deg = get_dirc0(self.core.ch.pos, dummy);
        if !t.tables.first {
            self.shop_num = shop;
        }
        true
    }

    /// `ccRtownPC::changeRoute(changetype)` (0x00509000): a new target among
    /// the four landmarks, never the last one, and the route there;
    /// `changetype` skips its first landmark.
    fn change_route(&mut self, t: &TownPcs, skip_first: bool, hits: &mut Hits, cc: &mut Genrand) {
        self.navi.finish = 1;
        loop {
            let r = (cc.rand() & 3) as usize;
            self.target_num = self.mark_pos[r];
            if self.target_num != self.target_num_old {
                break;
            }
        }
        self.target_num_start = self.target_num_old;
        self.target_num_old = self.target_num;
        let mut goal = [0; 4];
        t.landmark(self.npc_num, self.target_num, &mut goal);
        self.route_search(t, goal, hits);
        if skip_first {
            self.navi.landmark += 1;
        }
        self.destination(t);
    }

    /// `ccRtownPC::returnRoute` (0x005090c0): back toward where it came
    /// from, by way of the nearest landmark only on Japan's Vol. 1.
    fn return_route(&mut self, t: &TownPcs, hits: &mut Hits) {
        self.navi.finish = 1;
        let mut goal = [0; 4];
        t.landmark(self.npc_num, self.target_num_start, &mut goal);
        self.target_num = self.target_num_start;
        self.target_num_start = self.target_num_old;
        self.target_num_old = self.target_num;
        self.core.ch.pos[3] = ONE;
        self.route_search(t, goal, hits);
        if !t.tables.first {
            self.navi.landmark += 1;
        }
        self.destination(t);
    }

    /// `ccRtownPC::eventMode` (0x00508760): the PC under an event's
    /// `evActNum` (+0x2a8), always drawn.
    fn event_mode(&mut self, ctx: &mut NpcCtx, t: &mut TownPcs) -> bool {
        let s0 = rad2deg(self.core.ch.dirc[2]) as u16 as i32;
        match self.ev_act_num {
            -2 | -1 => match self.ev_act_process {
                0 => {
                    if self.ev_act_num == -2 {
                        self.set_anm(1);
                        self.ev_act_process = 1;
                        self.walk_spd = EV_WALK_SPD;
                    } else {
                        self.set_anm(2);
                        self.walk_spd = WALK_SPD;
                        self.ev_act_process = 1;
                    }
                }
                1 => {
                    let d = get_dist3d(self.volume, self.core.ch.pos, self.ev_next_pos);
                    let a = get_dirc(self.core.ch.pos, self.ev_next_pos);
                    let s2 = rad2deg(a);
                    let chg = get_dirc_chg(s0 as u16 as i16, s2, 64);
                    let s = (s0 + (chg & 0xffff)) & 0xffff;
                    self.core.ch.dirc[2] = deg2rad(s as u16 as i16);
                    let p = &mut self.core.ch.pos;
                    *p = ee::ahead(*p, self.walk_spd, a);
                    if ee::le(d, EV_ARRIVED) {
                        self.set_anm(0);
                        self.ev_act_process = 2;
                    }
                }
                _ => {}
            },
            3 => match self.ev_act_process {
                0 => {
                    self.transrate = 0;
                    self.set_anm(0);
                    self.ev_act_process += 1;
                    // From Mutation on it comes in through the gate's
                    // effect (MUT gcmn 0x0052515c).
                    if t.tables.later {
                        self.events.push(PcEvent::Transfer);
                    }
                }
                1 => {
                    let tr = add(self.transrate, FADE_STEP);
                    self.transrate = tr;
                    if !ee::le(tr, ONE) {
                        self.transrate = ONE;
                        self.ev_act_process += 1;
                        self.core.acts.cnt = 0;
                    }
                }
                2 => {
                    self.core.entry.entry_cmnd();
                    ctx.hits.hit_enable(&mut self.core.ch.hit);
                    t.shown += 1;
                }
                _ => {}
            },
            4 | 5 => match self.ev_act_process {
                0 => {
                    self.transrate = ONE;
                    ctx.hits.hit_disable(&mut self.core.ch.hit);
                    t.shown -= 1;
                    self.core.entry.delete_cmnd_list();
                    self.events.push(PcEvent::Transfer);
                    self.ev_act_process += 1;
                    self.core.acts.cnt = 0;
                }
                1 => {
                    let tr = sub(self.transrate, FADE_STEP);
                    self.transrate = tr;
                    if lt(tr, 0) {
                        self.transrate = 0;
                    }
                    let c = self.core.acts.cnt;
                    self.core.acts.cnt += 1;
                    if c >= 141 {
                        if self.ev_act_num == 5 {
                            return true;
                        }
                        self.ev_act_process += 1;
                    }
                }
                _ => {}
            },
            // Hidden and shown: on Japan's Vol. 1 its body stays where it
            // is, seen or not.
            6 => {
                if self.ev_act_process == 0 {
                    if !t.tables.first {
                        ctx.hits.hit_disable(&mut self.core.ch.hit);
                        self.set_anm(0);
                    }
                    self.transrate = 0;
                }
            }
            7 => {
                self.transrate = ONE;
                self.ev_act_num = 2;
                if !t.tables.first {
                    ctx.hits.hit_enable(&mut self.core.ch.hit);
                }
            }
            // -3, row 139's drain (MUT gcmn 0x00525264): shown whole on
            // anmTbl[5], then anmTbl[6] with the drain's sounds and
            // effects, then a fade by 0.02 a frame; no other row moves.
            -3 if self.core.id() == DRAIN_ROW => match self.ev_act_process {
                0 => {
                    self.transrate = ONE;
                    self.set_anm(5);
                    self.ev_act_process = 1;
                }
                1 | 2 => {
                    if self.ev_act_process == 1 {
                        self.set_anm(6);
                    }
                    self.events.push(PcEvent::Drained { pos: self.core.ch.pos });
                    self.ev_act_process = 3;
                }
                3 => {
                    let tr = sub(self.transrate, FADE_STEP);
                    self.transrate = tr;
                    if lt(tr, 0) {
                        self.transrate = 0;
                        self.ev_act_process = 4;
                        self.core.acts.cnt = 0;
                    }
                }
                _ => {}
            },
            -3 => {}
            _ => {
                if self.ev_act_process == 0 {
                    self.set_anm(0);
                    self.ev_act_process = 1;
                    ctx.hits.hit_enable(&mut self.core.ch.hit);
                    t.shown += 1;
                    self.core.entry.entry_cmnd();
                }
            }
        }
        let mut p = self.core.ch.pos;
        p[3] = ONE;
        self.core.ch.pos[2] = ctx.hits.land(p, ENTRY_LAND_MASK);
        self.core.ch.hit_attribute = ctx.hits.attribute();
        false
    }

    /// `rTownNPCInfluence(pc)` (0x005091c0), the PC's `affectFunc`, for the
    /// menu's command: 14 (`PcMenu` opening) and 15 (`TalkMenu`) turn it to
    /// face Kite (act 2; 14 also holds a chat group's talk), 0 (the menu
    /// closing) sends it back to walking or to its group. On Japan's Vol. 1
    /// the others of a group talk on.
    pub fn influence(&mut self, cmd: i16, t: &mut TownPcs) {
        let first = t.tables.first;
        match cmd {
            0 => {
                if self.think_type == 0 {
                    self.core.acts.num = 3;
                    self.core.acts.process = 0;
                } else {
                    self.core.acts.num = 5;
                    self.core.acts.process = 1;
                    if first {
                        self.core.acts.cnt = 0;
                    } else {
                        t.talk_flag = false;
                    }
                }
            }
            14 => {
                self.core.acts.num = 2;
                self.core.acts.process = 0;
                if self.think_type != 0 && !first {
                    t.talk_flag = true;
                }
            }
            15 => {
                self.core.acts.num = 2;
                self.core.acts.process = 0;
            }
            _ => {}
        }
    }

    /// `ccEntryObj::routine`, then `ccRtownPC::main`, with the town's
    /// walking PCs' state `t`.
    pub fn step(&mut self, ctx: &mut NpcCtx, t: &mut TownPcs) {
        self.events.clear();
        self.core.entry.routine(self.volume, &mut self.core.ch, ctx.player);
        self.main(ctx, t);
    }

    /// `ccMenuCtrl::PcMenu` (gcmn 0x00541e90) for rows 30-79: the first
    /// entry of the row's message table (`base->msg[0]`).
    pub fn talk_line(&self) -> Option<(u32, i32)> {
        (self.core.row.msg != 0).then_some((self.core.row.msg, 0))
    }

    /// `ccEvent::Execute`'s NPC instructions on a walking PC (main
    /// 0x001acbe0-0x001ae7c0): `npc_act` sets `evActNum` (0-2 stand, 3 fade in, 4
    /// / 5 transfer out, 5 then for good, 6 hidden, 7 shown); the walks set
    /// `evActNum` -1 toward `evNextPos` (a point, a distance along a heading, or
    /// the marker); a gradual `npc_turn` / `npc_face` sets `grotDeg` and
    /// `grotSpd` for `routine`. Only a PC an event placed runs its event mode.
    /// False for what the world does itself (puts, instant turns).
    pub fn command(&mut self, c: &NpcCommand, marker: Option<(V4, F)>, target: Option<V4>) -> bool {
        const TEN: F = 0x4120_0000;
        let spd = |chg: i16| if chg == 1 { 64 } else { chg };
        let along = |from: V4, rot: i16, dist: i16| {
            let a = deg2rad(rot);
            let d = mul(TEN, ee::from_int(i32::from(dist)));
            let mut p = from;
            p = ee::ahead(p, d, a);
            p
        };
        match *c {
            NpcCommand::Act { param, .. } => {
                self.ev_act_num = param;
                self.ev_act_process = 0;
            }
            NpcCommand::WalkPos { x, y, z, .. } => {
                self.ev_act_num = -1;
                self.ev_act_process = 0;
                let t = |v: i16| mul(TEN, ee::from_int(i32::from(v)));
                self.ev_next_pos = [t(x), t(y), t(z), ONE];
            }
            NpcCommand::WalkDir { rot, dist, .. } => {
                self.ev_act_num = -1;
                self.ev_act_process = 0;
                self.ev_next_pos = along(self.core.ch.pos, rot, dist);
            }
            NpcCommand::WalkMarker { .. } => {
                let Some((p, _)) = marker else { return false };
                self.ev_act_num = -1;
                self.ev_act_process = 0;
                self.ev_next_pos = [p[0], p[1], p[2], ONE];
            }
            NpcCommand::WalkChar { rot, dist, .. } => {
                let Some(t) = target else { return false };
                self.ev_act_num = -1;
                self.ev_act_process = 0;
                self.ev_next_pos = along(t, rot, dist);
            }
            NpcCommand::Turn { dirc, chg, .. } if chg != 0 => {
                self.core.entry.grot_deg = dirc;
                self.core.entry.grot_spd = spd(chg);
            }
            NpcCommand::Face { chg, .. } if chg != 0 => {
                let Some(t) = target else { return false };
                self.core.entry.grot_deg = rad2deg(get_dirc(self.core.ch.pos, t));
                self.core.entry.grot_spd = spd(chg);
            }
            _ => return false,
        }
        true
    }
}

/// Mac Anu's walking PCs as `ccSetupGameCtrl` and `ccThEntryCtrl`'s set-up
/// make them: `ccRand` seeded with `count` (`ccSys+0x358`), `reserved`
/// rows kept back (`eventMng+0x1c`), drawn from `pool`, each chosen row's
/// model loaded and the PC placed, Kite at `player`.
pub fn enter(
    cx: &mut NpcCast,
    volume: Volume,
    town_file: &SceneFile,
    cc: &mut Genrand,
    reserved: i32,
    pool: &Pool,
) -> Result<(TownPcs, Vec<RtownPc>)> {
    let NpcCast { archive, ref mut hits, town: town_no, player } = *cx;
    let rows = register_random_npc(cc, reserved, pool);
    let mut town = TownPcs::new(volume, town_no, town_file)?;
    let mut pcs = Vec::new();
    let mut files = Files::new();
    for (slot, &r) in rows.iter().enumerate() {
        if r < 0 {
            continue;
        }
        let row = NpcRow::of(volume, r as usize)?;
        let model = load_model(archive, &mut files, &town.tables, &row)?;
        pcs.push(RtownPc::place(&mut town, &row, &model, slot as i32, player, hits, cc)?);
    }
    Ok((town, pcs))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn turning_a_quarter_of_the_way() {
        assert_eq!(get_dirc_chg(0, 4000, 64), 1000);
        assert_eq!(get_dirc_chg(0, -4000, 64), -1000);
        assert_eq!(get_dirc_chg(30000, -30000, 64), 1384);
        assert_eq!(get_dirc_chg(5, 6, 64), 1);
        assert_eq!(get_dirc_chg(7, 7, 64), 0);
    }

    #[test]
    fn fifteen_distinct_rows() {
        let mut mt = piney_battle::rand::init_rand(1234, &mut 0);
        let rows = register_random_npc(&mut mt, 1, &Pool::default());
        let chosen: Vec<i16> = rows.iter().copied().filter(|&r| r >= 0).collect();
        assert_eq!(chosen.len(), 15);
        assert!(chosen.iter().all(|&r| (30..80).contains(&r)));
        let mut s = chosen;
        s.sort_unstable();
        s.dedup();
        assert_eq!(s.len(), 15);
        assert_eq!(rows[15], -1);
    }

    /// From Mutation on: fewer PCs by server, and the six rows past the
    /// fifty only once their events are done.
    #[test]
    fn mutations_pool() {
        if !Volume::AMERICAN.into_iter().all(piney_data::store::has_tables) {
            eprintln!("skipped: no tables");
            return;
        }
        let t = Tables::of(Volume::Mut);
        assert_eq!(t.walk_extra_rows, [180, 181, 183, 182, 120, 121]);
        let none = Pool::with(&t, 4, |_| false);
        assert_eq!(none.fewer, 10);
        let mut mt = piney_battle::rand::init_rand(99, &mut 0);
        let rows = register_random_npc(&mut mt, 1, &none);
        let chosen: Vec<i16> = rows.iter().copied().filter(|&r| r >= 0).collect();
        assert_eq!(chosen.len(), 5);
        assert!(chosen.iter().all(|&r| (30..80).contains(&r)));
        let all = Pool::with(&t, 0, |_| true);
        let mut seen = std::collections::BTreeSet::new();
        for count in 0..200 {
            let mut mt = piney_battle::rand::init_rand(count, &mut 0);
            seen.extend(register_random_npc(&mut mt, 1, &all).into_iter().filter(|&r| r >= 80));
        }
        assert_eq!(seen.into_iter().collect::<Vec<_>>(), [120, 121, 180, 181, 182, 183]);
        assert_eq!(Pool::with(&Tables::of(Volume::Inf), 4, |_| true), Pool::default());
    }

    /// From Mutation on, the SEARCH PCs' marks: BT (165) walks from
    /// landmark 9 at stage 0, and row 162 stands at `DMY_marker29` from
    /// stage 5.
    #[test]
    fn search_marks() {
        if !Volume::AMERICAN.into_iter().all(piney_data::store::has_tables) {
            eprintln!("skipped: no tables");
            return;
        }
        let t = Tables::of(Volume::Mut);
        assert_eq!(t.search_marks.len(), 12);
        assert_eq!(t.search_marks[165 - 159].as_ref().map(|m| m[0]), Some([9, 8, 9, 8]));
        assert_eq!(t.search_marks[162 - 159].as_ref().map(|m| m[5]), Some([4, -1, -1, -1]));
        assert_eq!(t.search_dummies[4], names::DMY_MARKER29);
        assert!(Tables::of(Volume::Inf).search_marks.is_empty());
    }

    const ISO: &str = "../../work/infection/infection.iso";

    #[derive(Clone)]
    struct Mac {
        archive: Arc<Archive>,
        town: piney_data::keyed::Keyed<SceneFile>,
        hits: Hits,
    }

    fn mac_anu() -> Option<Mac> {
        if !std::path::Path::new(ISO).exists() {
            eprintln!("skipped: no {ISO}");
            return None;
        }
        let mut iso = piney_data::iso::Iso::open(ISO).unwrap();
        let archive = Arc::new(Archive::new(iso.read_path("DATA/DATA.BIN").unwrap()).unwrap());
        let town = SceneFile::read(&archive, "town01").unwrap();
        let hits = Hits::new(Volume::Inf, crate::hit::HitModel::read(Volume::Inf, &town).unwrap());
        Some(Mac { archive, town, hits })
    }

    #[test]
    fn routes_between_landmarks() {
        // Checked against ccNavi::RouteSearchByMap in eemu.
        let Some(mut m) = mac_anu() else { return };
        let map = NaviMap::read(piney_data::volume::Volume::Inf, 0, &m.town).unwrap();
        assert_eq!(map.num, 72);
        let mut navi = Navi::default();
        navi.route_search(&map, crate::START_POS, [0xc500_0000, 0xc500_0000, 0, ONE], &mut m.hits);
        assert_eq!(navi.route[..13], [254, 44, 43, 12, 14, 53, 54, 15, 16, 17, 24, 51, 255]);
        assert_eq!((navi.step, navi.landmark, navi.name), (12, 1, 0));
        let from = [ee::k(-700.0), ee::k(-5700.0), ee::k(300.0), ONE];
        navi.route_search(&map, from, [ee::k(2450.0), ee::k(-2250.0), 0, ONE], &mut m.hits);
        assert_eq!(navi.route[..9], [254, 38, 36, 17, 16, 19, 22, 48, 255]);
        let mut dest = [0; 4];
        assert_eq!(navi.destination(&map, &mut dest), 1);
        assert_eq!(dest, [ee::k(-700.0), ee::k(-5900.0), ee::k(300.0), ONE]);
    }

    #[test]
    fn mac_anu_walking_pcs() {
        let Some(mut m) = mac_anu() else { return };
        // ccSys+0x358 0, Kite alone: the rows the game picks (eemu).
        let mut cc = piney_battle::rand::init_rand(0, &mut 0);
        let (mut town, mut pcs) = {
            let mut cx = NpcCast { archive: &m.archive, hits: &mut m.hits, town: 0, player: crate::START_POS };
            enter(&mut cx, Volume::Inf, &m.town, &mut cc, 1, &Pool::default())
        }
        .unwrap();
        let rows: Vec<i16> = pcs.iter().map(|p| p.core.row.id).collect();
        assert_eq!(rows, [37, 39, 49, 57, 44, 45, 47, 38, 79, 56, 62, 58, 61, 50, 63]);
        // Markers 0-2: Mac Anu's chat group round landmark 38; the rest walk.
        let acts: Vec<i32> = pcs.iter().map(|p| p.core.acts.num).collect();
        assert_eq!(acts[..4], [5, 5, 5, 6]);
        assert!(acts[3..].iter().all(|&a| a == 6));
        assert!(
            pcs.iter().all(|p| p.core.ch.hit.sw && p.core.ch.hit.kind == pc_kind(Volume::Inf) && !p.core.entry.listed)
        );
        assert_eq!(m.hits.chars.len(), 15);
        // Weapons on their hands: row 57 (Koji, ctwm3, a staff) in the right.
        let koji = &pcs[3];
        assert_eq!(koji.weapons, [(names::OBJ_T0_R_HAND.to_string(), "MDL_cw1hst04".to_string())]);
        assert_eq!(koji.tex_swap.as_deref(), Some(names::TEX_CWM3BOD1V3));
        let file = &koji.core.ch.body.file;
        let swaps: Vec<_> = koji
            .core
            .ch
            .body
            .tex_swaps
            .iter()
            .map(|&(m, t)| (file.ccs.object_name(m), file.ccs.object_name(t)))
            .collect();
        assert_eq!(swaps, [(Some(names::MAT_TEX), Some(names::TEX_CWM3BOD1V3))], "changeTEX");
        // Kite standing at the gate: the two walkers from the plaza head
        // south down the stairs, shown and on the command list.
        let cam = crate::camera::Camera::new(
            piney_data::volume::Volume::Inf,
            crate::START_POS,
            crate::START_DIRC,
            3,
            crate::camera::Scheme::new(0),
        );
        let mut rand = crate::Rand(1);
        let mut save = piney_data::save::SaveData::default();
        let mut cams = cam.list;
        for _ in 0..120 {
            for pc in pcs.iter_mut() {
                let mut ctx = NpcCtx {
                    player: crate::START_POS,
                    player_dirc: crate::START_DIRC,
                    cams: &mut cams,
                    hits: &mut m.hits,
                    rand: &mut rand,
                    cc: &mut cc,
                    save: &mut save,
                    race: None,
                };
                pc.step(&mut ctx, &mut town);
            }
        }
        for k in [3, 10] {
            let p = &pcs[k];
            assert_eq!((p.core.acts.num, p.target_num), (3, 48));
            assert!(ee::f(p.core.ch.pos[1]) < 3500.0 && p.core.entry.listed && p.core.ch.drawn, "{k}");
        }
        assert!(town.shown >= 2);
        // Spoken to: facing Kite; let go: walking on.
        pcs[3].influence(14, &mut town);
        assert_eq!(pcs[3].core.acts.num, 2);
        pcs[3].influence(0, &mut town);
        assert_eq!((pcs[3].core.acts.num, pcs[3].core.acts.process), (3, 0));
    }
}
