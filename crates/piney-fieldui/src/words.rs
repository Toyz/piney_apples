//! The Chaos Gate's keywords as the gate menus read them
//! (`docs/engine/area-words.md`): the twelve `WORDPARAM` tables, the story
//! areas (`eventAreaInfo`), and the parts of `WORLD_MAN` the menus call -
//! `GetWordParamPtr` / `Part` / `ID`, `SimGenerateCode` - with `ccAnalyzeEnemyList` and `ccEvent::CheckAreaCode`.
//!
//! The tables are the volume's generated ones (`piney_data::area`,
//! `piney_data::tables::battle`'s enemy lists).

use piney_data::area::{AreaCode, AreaTables, WordAttrs, sim_generate_code};
use piney_data::store::Table;
use piney_data::tables::sjis::encode;
use piney_data::volume::Volume;

/// "Unset" in a word's fields (`dungeonSize` uses 0).
pub const UNSET: i32 = 255;

/// A `WORDPARAM`.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Word {
    pub text: Vec<u8>,
    /// Which part of an address: 0 A, 1 B, 2 C.
    pub slot: i32,
    pub id: i32,
    pub pri: i32,
    /// +0x0c `fieldType`, `dungeonSize`, `weather`, `ground`, `object`,
    /// `areaLevel`, `enemyOfs`, `itemOfs`, `circleOfs` (+0x2c).
    pub fields: [i32; 9],
}

/// An `EVENTAREA_INFO`.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct EventArea {
    pub code: i32,
    /// The address, `None` for records without one.
    pub words: Option<[Vec<u8>; 3]>,
    pub server: i32,
    pub circle: i32,
    pub enemy: i32,
    pub item: i32,
    pub model: i32,
    pub flag: i32,
    pub kind: i32,
    pub bgnum: i32,
    pub dungeon_num: i32,
    pub protect: [i32; 8],
}

/// What `SimGenerateCode` leaves in `WORLD_MAN`.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Generated {
    /// The three word IDs.
    pub ids: [i32; 3],
    /// The merged `WORDPARAM` (+0x158): the attributes of the area.
    pub attrs: WordAttrs,
    /// +0x120 `eventAreaNumber`: the story area the words name, 0 none.
    pub event: i32,
    /// `fieldrand`'s `seed` afterwards: the code moved on by 13 draws.
    pub seed: u32,
}

impl Generated {
    /// Of words no address has: the game reads its tables through NULL there.
    pub fn nowhere(ids: [i32; 3]) -> Generated {
        Generated { ids, ..Generated::default() }
    }
}

impl From<&AreaCode> for Generated {
    fn from(code: &AreaCode) -> Generated {
        Generated { ids: [code.a, code.b, code.c], attrs: code.attrs, event: code.event, seed: code.seed }
    }
}

#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct Words {
    /// The disc.
    pub volume: Volume,
    pub words: Vec<Word>,
    pub events: Vec<EventArea>,
    pub dungeon: Vec<(i32, i32)>,
    /// `ccEnemyListInfo`'s lists where the game keeps them.
    #[serde(with = "piney_data::keyed::of_volume")]
    pub enemy_lists: piney_battle::enemy::entry::EnemyLists,
    /// `enemyTbl`'s levels, by row.
    pub enemy_levels: Vec<i32>,
}

impl Words {
    /// The volume's keywords (`word_a1` .. `word_c4` in that order, the slot
    /// the table's place mod 3), story areas and dungeon sizes
    /// (`piney_data::area`), and the enemies' levels by the spawn lists.
    pub fn of(volume: piney_data::volume::Volume, battle: &piney_battle::Tables) -> Words {
        let area = piney_data::area::AreaTables::of(volume);
        let mut rows: Vec<_> = area.words.iter().collect();
        rows.sort_by_key(|w| (w.group, w.slot));
        let words = rows
            .iter()
            .map(|w| {
                let a = &w.attrs;
                Word {
                    text: encode(w.text),
                    slot: w.slot as i32,
                    id: w.id,
                    pri: w.pri,
                    fields: [
                        a.field_type,
                        a.dungeon_size,
                        a.weather,
                        a.ground,
                        a.object,
                        a.area_level,
                        a.enemy_ofs,
                        a.item_ofs,
                        a.circle_ofs,
                    ],
                }
            })
            .collect();
        let events = area
            .events
            .iter()
            .map(|e| EventArea {
                code: e.code,
                words: e.words[0].map(|_| e.words.map(|w| w.map_or_else(Vec::new, encode))),
                server: e.server,
                circle: e.circle,
                enemy: e.enemy,
                item: e.item,
                model: e.model,
                flag: e.flag,
                kind: e.field_type,
                bgnum: e.bgnum,
                dungeon_num: e.dungeon_num,
                protect: e.protect,
            })
            .collect();
        let dungeon = area.dungeon_data.iter().map(|d| (d.level_max, d.room_max)).collect();
        let enemy_levels = battle.enemies.iter().map(|r| i32::from(r.param.base.level)).collect();
        let enemy_lists = piney_battle::enemy::entry::EnemyLists::of(volume);
        Words { volume, words, events, dungeon, enemy_lists, enemy_levels }
    }

    /// `GetWordParamPtr(id)`: the word with this ID.
    pub fn word(&self, id: i32) -> Option<&Word> {
        self.words.iter().find(|w| w.id == id)
    }

    /// `GetWordParamPart(id)`: its slot, -1 for none.
    pub fn part(&self, id: i32) -> i32 {
        self.word(id).map_or(-1, |w| w.slot)
    }

    /// `GetWordParamID(text)`: the first word with this text, -1 none.
    pub fn id_of(&self, text: &[u8]) -> i32 {
        self.words.iter().find(|w| w.text == text).map_or(-1, |w| w.id)
    }

    /// `ccGetEventAreaInfo(code)`.
    pub fn event(&self, code: i32) -> Option<&EventArea> {
        self.events.iter().find(|e| e.code == code)
    }

    /// `GetWordParamFromEvCode(code, slot)`'s ID: the story area's word in
    /// that slot, -1 none.
    pub fn event_word_id(&self, code: i32, slot: i32) -> i32 {
        let Some(e) = self.event(code) else { return -1 };
        let Some(ws) = &e.words else { return -1 };
        let text = &ws[slot.clamp(0, 2) as usize];
        self.words.iter().find(|w| w.slot == slot && &w.text == text).map_or(-1, |w| w.id)
    }

    /// `ccCheckEventAreaNum(a, b, c)`: the story area on `server` whose
    /// address is these words (compared as text), 0 none.
    pub fn event_number(&self, ids: [i32; 3], server: i32) -> i32 {
        let ws: Vec<Option<&Word>> = ids.iter().map(|&i| self.word(i)).collect();
        for e in &self.events {
            let Some(t) = &e.words else { continue };
            if e.server != server {
                continue;
            }
            if (0..3).all(|k| ws[k].is_some_and(|w| w.text == t[k])) {
                return e.code;
            }
        }
        0
    }

    /// `WORLD_MAN::SimGenerateCode(a, b, c)` (main 0x0019e5c0), `flag71`
    /// `saveData + 0x5bc0` bit 62. None for words the gate has not.
    pub fn generate(&self, ids: [i32; 3], server: i32, flag71: bool) -> Option<AreaCode> {
        let [a, b, c] = ids;
        sim_generate_code(AreaTables::of(self.volume), a, b, c, server, flag71)
    }

    /// `ccAnalyzeEnemyList(server, type, rank)` (INF gcmn 0x0042f290;
    /// `piney_battle::enemy::entry::analyze_levels`).
    pub fn analyze_enemies(&self, server: i32, kind: i32, rank: i32) -> i32 {
        let level = |id: i32| usize::try_from(id).ok().and_then(|i| self.enemy_levels.get(i)).copied();
        piney_battle::enemy::entry::analyze_levels(
            self.volume,
            &self.enemy_lists,
            server,
            kind,
            rank,
            piney_battle::enemy::entry::REGISTER_RANGE,
            level,
        )
    }

    /// `ccEvent::CheckAreaCode(a, b, c)` (main 0x001b3100): 1 if the events
    /// let these words through. `area_codes` is `ccEvent +0x180`'s sixteen
    /// (story area, mode): mode 0 bars that area's address, mode 1 bars
    /// every other.
    pub fn check_area_code(&self, ids: [i32; 3], server: i32, area_codes: &[(i16, i16); 16]) -> bool {
        let mut ok = true;
        for &(code, mode) in area_codes {
            let (mut wa, mut wb, mut wc, mut sv) = (-1, -1, -1, -1);
            if code >= 0 {
                let c = i32::from(code);
                sv = self.event(c).map_or(-1, |e| e.server);
                wa = self.event_word_id(c, 0);
                wb = self.event_word_id(c, 1);
                wc = self.event_word_id(c, 2);
            }
            let same = wa == ids[0] && wb == ids[1] && wc == ids[2] && sv == server;
            match mode {
                0 if same => ok = false,
                1 if !same => ok = false,
                _ => {}
            }
        }
        ok
    }
}
