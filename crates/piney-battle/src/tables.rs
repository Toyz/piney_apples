//! The battle tables, read at run time from the executable (`SLUS_202.67`),
//! `DATA/GCMN.PRG` (nearly all of them) and `DATA/DEMO.PRG` (`charTbl`) by the
//! addresses Infection's code uses. The overlay's static constructors touch
//! none of them, so the file bytes are the tables as the game reads them,
//! but for the middle bosses' entries, which an area's loading fills.
//! Names and descriptions are game text, read from the disc and never copied
//! into the port. Row counts are the DWARF sizes (`tools/test_battle.py`
//! checks them against the code that reads each table).

use piney_data::iso::Iso;
use piney_data::tables::types as gt;
use piney_data::tables::{battle, fieldui, newgame};
use piney_data::volume::Volume;
use piney_data::{Error, Result};

use crate::param::*;

/// Rows a table holds (the DWARF sizes).
pub const SKILLS: usize = 304;
pub const ENEMIES: usize = 303;
pub const BOSSES: usize = 49;
pub const RACES: usize = 22;
/// An area item list's codes.
pub const AREA_ITEM_LEN: usize = 130;

/// The two overlays the tables are read from.
pub const GCMN_PATH: &str = "DATA/GCMN.PRG";
pub const DEMO_PATH: &str = "DATA/DEMO.PRG";

/// A `charTbl` row: a party member's record at level 1, as `NewGame`
/// copies it (the equipment, velocity, job and friendship sit at +0x48 in
/// the row).
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct CharRow {
    pub name: Vec<u8>,
    pub param: SpcParam,
}

/// Every table the rules read.
#[derive(Clone, Debug, Default)]
pub struct Tables {
    /// The disc's volume, whose tables these are (and whose rules differ
    /// where the battle code changed after Infection).
    pub volume: Volume,
    pub skills: Vec<SkillParam>,
    /// Not the game's: which of its skills each of these is made like, where
    /// a mod has said anything of them, and the same of the enemies
    /// ([`piney_data::edits::made_like`]).
    pub skill_likes: &'static [usize],
    pub enemy_likes: &'static [usize],
    pub boss_skills: Vec<SkillParam>,
    pub enemies: Vec<EnemyTable>,
    pub bosses: Vec<FoeRow>,
    /// Categories 10-15.
    pub items: [Vec<ItemParam>; 6],
    /// Categories 6-9: head body arm leg.
    pub armor: [Vec<EquipParam>; 4],
    /// Categories 0-5, by job.
    pub weapons: [Vec<EquipParam>; 6],
    pub chars: Vec<CharRow>,
    pub level_up: Vec<LevelUp>,
    pub exp_calc: [i16; 21],
    /// `ccEntryRaceTbl[i].raceNum`.
    pub race_num: Vec<i32>,
    pub drain_erosion: [[i32; 16]; 5],
    pub erosion: [i32; 16],
    pub player_default_items: Vec<ItemList>,
    pub player_default_important: Vec<ItemList>,
    pub spc_default_items: Vec<Vec<ItemList>>,
    pub ai_params: Vec<AiParam>,
    pub debuff_priority: [[i16; 9]; 3],
    pub buff_priority: [[i16; 5]; 3],
    /// By character id (18 on Infection, 21 from Mutation on).
    pub debuff_table_index: &'static [i16],
    pub buff_table_index: &'static [i16],
    pub debuff_skill_ability: [i16; 6],
    pub debuff_skill_attribute: [i16; 6],
    pub buff_skill_ability: [i16; 6],
    pub buff_skill_attribute: [i16; 6],
    /// [`AREA_ITEM_LISTS`] in order: box, danger box, suka box, area,
    /// idol, idol sub; each a list of `int[130]` item codes.
    pub area_items: [Vec<Vec<i32>>; 6],
    /// The party's chat lines (`ccAI::ChatMessage*`'s tables).
    pub chat: crate::party::chat::ChatTexts,
}

/// A table of the build as the array the rules index.
fn sized<T: Copy, const N: usize>(name: &str, rows: &[T]) -> Result<[T; N]> {
    rows.try_into().map_err(|_| Error::Format(format!("battle's {name}: {} rows, not {N}", rows.len())))
}

impl piney_data::keyed::OfVolume for Tables {
    fn of_volume(v: Volume) -> Tables {
        Tables::of(v)
    }
}

impl Tables {
    /// The disc's volume's.
    pub fn read(iso: &mut Iso) -> Result<Tables> {
        Tables::try_of(iso.volume()?)
    }

    /// The volume's (`piney_data::tables::battle`, `party_chat`,
    /// `fieldui`'s item lists, `newgame`'s `charTbl`). The game's start has
    /// seen [`Tables::try_of`] do it.
    pub fn of(volume: Volume) -> Tables {
        Tables::try_of(volume).unwrap_or_else(|e| panic!("{e}"))
    }

    /// [`Tables::of`], or which of the volume's tables is not of the size the
    /// rules read.
    pub fn try_of(volume: Volume) -> Result<Tables> {
        let b = battle::of(volume);
        let f = fieldui::of(volume);
        let skills = |t: &[gt::SkillParam]| t.iter().map(SkillParam::of).collect::<Vec<_>>();
        let items = |t: &[gt::ItemParam]| t.iter().map(ItemParam::of).collect::<Vec<_>>();
        let equip = |t: &[gt::EquipmentParam]| t.iter().map(EquipParam::of).collect::<Vec<_>>();
        let lists = |t: &[gt::ItemList]| t.iter().map(ItemList::of).collect::<Vec<_>>();
        let chars = newgame::of(volume)
            .chars
            .iter()
            .map(|c| {
                // The row is ccSpcParam's first 0x48 bytes, then the
                // equipment, velocity, job and friendship; the rest is zero.
                let mut r = [0u8; SPC_PARAM_SIZE];
                c.base.write(&mut r);
                r[0x24..0x26].copy_from_slice(&c.max_hp.to_le_bytes());
                r[0x26..0x28].copy_from_slice(&c.max_sp.to_le_bytes());
                c.elm.write(&mut r[0x28..]);
                c.equipment.write(&mut r[0xc8..]);
                r[0xd4..0xd8].copy_from_slice(&c.velocity.to_le_bytes());
                r[0xd8..0xda].copy_from_slice(&c.job.to_le_bytes());
                r[0xda..0xdc].copy_from_slice(&c.friendship.to_le_bytes());
                CharRow { name: text(c.base.name), param: SpcParam::parse(&r) }
            })
            .collect();
        let level_up = b
            .level_up
            .iter()
            .map(|l| {
                let e = gt::CharParamElement {
                    battle_ability: l.battle_ability,
                    attribute: l.attribute,
                    tolerance: l.tolerance,
                };
                LevelUp { max_hp: l.max_hp, max_sp: l.max_sp, elm: elm_of(&e) }
            })
            .collect();
        let area = |l: &[&[i32]]| l.iter().map(|x| x.to_vec()).collect::<Vec<_>>();
        Ok(Tables {
            volume,
            skills: skills(b.skills),
            skill_likes: piney_data::edits::made_like(volume, "battle", "skills"),
            enemy_likes: piney_data::edits::made_like(volume, "battle", "enemies"),
            boss_skills: skills(b.boss_skills),
            enemies: with_base_forms(b.enemies.iter().map(EnemyTable::of).collect()),
            bosses: b.bosses.iter().map(FoeRow::of_boss).collect(),
            items: [
                items(b.item_r),
                items(b.item_d),
                items(b.item_u),
                items(b.item_x),
                items(b.item_t),
                items(b.item_e),
            ],
            armor: [equip(b.head), equip(b.body), equip(b.arm), equip(b.leg)],
            weapons: [
                equip(b.weapon1),
                equip(b.weapon2),
                equip(b.weapon3),
                equip(b.weapon4),
                equip(b.weapon5),
                equip(b.weapon6),
            ],
            chars,
            level_up,
            exp_calc: sized("exp_calc", b.exp_calc)?,
            race_num: b.races.iter().map(|r| r.race_num).collect(),
            drain_erosion: sized("drain_erosion", b.drain_erosion)?,
            erosion: sized("erosion", b.erosion)?,
            player_default_items: lists(b.player_default_items),
            player_default_important: lists(b.player_default_important),
            spc_default_items: b.spc_default_items.iter().map(|l| lists(l)).collect(),
            ai_params: b.ai_params.iter().map(AiParam::of).collect(),
            debuff_priority: sized("debuff_priority", b.debuff_priority)?,
            buff_priority: sized("buff_priority", b.buff_priority)?,
            debuff_table_index: b.debuff_table_index,
            buff_table_index: b.buff_table_index,
            debuff_skill_ability: sized("debuff_skill_ability", b.debuff_skill_ability)?,
            debuff_skill_attribute: sized("debuff_skill_attribute", b.debuff_skill_attribute)?,
            buff_skill_ability: sized("buff_skill_ability", b.buff_skill_ability)?,
            buff_skill_attribute: sized("buff_skill_attribute", b.buff_skill_attribute)?,
            area_items: [
                area(f.item_box_list),
                area(f.danger_item_box_list),
                area(f.suka_item_box_list),
                area(f.area_item_list),
                area(f.idol_item_list),
                area(f.idol_sub_item_list),
            ],
            chat: crate::party::chat::ChatTexts::of(volume),
        })
    }

    /// `ccGetSkillParam(id)`.
    pub fn skill(&self, id: i32) -> Option<&SkillParam> {
        usize::try_from(id).ok().and_then(|i| self.skills.get(i))
    }

    /// Not the game's: the skill of the game's that `sid` is made like, which
    /// is what the code goes by that tells skills apart by their number.
    pub fn skill_like(&self, sid: i32) -> i32 {
        like(self.skill_likes, sid)
    }

    /// The same of an enemy's row.
    pub fn enemy_like(&self, id: i32) -> i32 {
        like(self.enemy_likes, id)
    }

    /// The HP healing skill `sid` gives by its `atk`, which none of the
    /// game's has; those give what their number says.
    pub fn heals(&self, sid: i32) -> Option<i16> {
        self.skill(sid).map(|s| s.atk).filter(|&n| n > 0)
    }

    /// The skill an `EntryAffect` names to its target (`param[1]`): `sid`,
    /// and none (0) in Japan's Vol. 1.
    pub fn told(&self, sid: i32) -> i16 {
        if self.volume.first() { 0 } else { sid as i16 }
    }

    /// `ccGetJobWeaponParam(job, i)`: the weapon of a job's table; none for
    /// a job outside 0-5 (the game returns a null pointer).
    pub fn job_weapon(&self, job: i32, i: i32) -> Option<&EquipParam> {
        let t = self.weapons.get(usize::try_from(job).ok()?)?;
        t.get(usize::try_from(i).ok()?)
    }

    /// `ccGetEquipParam(category, i)`: categories 0-5 the weapons, 6-9 head
    /// body arm leg.
    pub fn equip(&self, category: i32, i: i32) -> Option<&EquipParam> {
        let i = usize::try_from(i).ok()?;
        match category {
            0..=5 => self.weapons[category as usize].get(i),
            6..=9 => self.armor[category as usize - 6].get(i),
            _ => None,
        }
    }

    /// `ccGetItemParam(code)`: categories 10-15.
    pub fn item(&self, code: i32) -> Option<&ItemParam> {
        let cat = code >> 16;
        let i = (code & 0xffff) as usize;
        if (10..16).contains(&cat) { self.items[cat as usize - 10].get(i) } else { None }
    }

    /// An item code's name, whatever its category.
    pub fn item_name(&self, code: i32) -> Option<&[u8]> {
        let cat = code >> 16;
        let i = code & 0xffff;
        if (0..10).contains(&cat) {
            self.equip(cat, i).map(|e| &e.name[..])
        } else {
            self.item(code).map(|p| &p.name[..])
        }
    }

    /// `ccCheckDrainEnemy(eid)` (gcmn 0x0042e330): whether `enemyTbl` row
    /// `eid` is the first of its race's group, the form an enemy takes
    /// after a Data Drain.
    pub fn check_drain_enemy(&self, eid: i32) -> bool {
        check_drain_enemy(&self.race_num, eid)
    }
}

fn like(likes: &[usize], row: i32) -> i32 {
    usize::try_from(row).ok().and_then(|i| likes.get(i)).map_or(row, |&k| k as i32)
}

/// `ccCheckDrainEnemy(eid)` on `ccRaceTable`'s counts (`raceNum`): row
/// `eid` is the first of its race's group (row 0 also past the groups).
pub fn check_drain_enemy(race_num: &[i32], eid: i32) -> bool {
    let mut total = 0;
    let mut e = eid;
    for &n in race_num {
        let first = total;
        total += n;
        if eid < total {
            e = eid - first;
            break;
        }
    }
    e == 0
}

/// `enemyTbl` as `ccAddRequestFileListEntry` (gcmn 0x0042f5a0) leaves it
/// when an area loads: a middle boss's row (type 0x40, the Data Bugs), which
/// has no animation names of its own, takes its base form's (`gold`) names,
/// CLUT and file. It is made with the base's model and clips, and the file
/// with its fourth letter 'X' as its second model.
fn with_base_forms(mut enemies: Vec<EnemyTable>) -> Vec<EnemyTable> {
    let bases: Vec<(usize, usize)> = enemies
        .iter()
        .enumerate()
        .filter(|(_, row)| row.param.base.ty == ty::MIDDLE_BOSS)
        .filter_map(|(i, row)| Some((i, usize::try_from(row.param.base.gold).ok()?)))
        .filter(|&(_, g)| g < enemies.len())
        .collect();
    for (i, g) in bases {
        let (anm, clut, file) = (enemies[g].anm, enemies[g].clut, enemies[g].file);
        let row = &mut enemies[i];
        (row.anm, row.clut, row.file) = (anm, clut, file);
    }
    enemies
}

#[cfg(test)]
mod tests {
    use super::*;
    use piney_data::names;

    /// A Data Bug's row (Infection's 115, base form 113) as the area loads
    /// it: the base's clips, CLUT and file; the base itself as it was.
    #[test]
    fn middle_bosses_take_their_base_forms_entry() {
        if !piney_data::store::has_tables(Volume::Inf) {
            eprintln!("skipped: no tables");
            return;
        }
        let t = Tables::of(Volume::Inf);
        let (bug, base) = (&t.enemies[115], &t.enemies[113]);
        assert_eq!(bug.param.base.ty, ty::MIDDLE_BOSS);
        assert_eq!(bug.param.base.gold, 113);
        assert!(bug.anm.is_some_and(|n| n.get(6) == Some(&names::ANM_EET1NUT0)));
        assert_eq!((bug.anm, bug.clut, bug.file), (base.anm, base.clut, base.file));
        assert_eq!(base.file, "EET1");
        let raw = battle::of(Volume::Inf);
        assert!(raw.enemies[115].entry.anm.is_none());
    }

    #[test]
    fn every_volume_loads() {
        if !Volume::AMERICAN.into_iter().all(piney_data::store::has_tables) {
            eprintln!("skipped: no tables");
            return;
        }
        for v in Volume::PLAYED {
            let t = Tables::of(v);
            assert_eq!(t.debuff_table_index.len(), t.chars.len());
            assert_eq!(t.buff_table_index.len(), t.chars.len());
        }
    }

    #[test]
    fn drain_forms_are_group_starts() {
        let t = Tables { race_num: vec![3, 2, 4], ..Tables::default() };
        let firsts: Vec<i32> = (0..10).filter(|&e| t.check_drain_enemy(e)).collect();
        // Past the last group the id is compared as it is.
        assert_eq!(firsts, [0, 3, 5]);
    }
}
