//! What `ccSetupNewGame` (main 0x001687a0) does to the save as The World
//! starts, after the overlay (GCMN.PRG) is in: `ccSaveData::InitSpcParam`
//! (main 0x00175d30), `newGameFlag` (+0x6770) = 1, `SetSpcBaseMsg`
//! (0x00176200, [`crate::menus::talk::set_spc_base_msg`]). `InitSpcParam`
//! gives a new game its starting kit and does nothing once `newGameFlag`
//! is 1; `ChangeEquipment(sid, cat, -1)` changes no piece but adds the
//! skills of the one in the slot, which is where the starting skills come
//! from. The steps are in docs/engine/field-game.md.

use piney_battle::Tables;
use piney_battle::rules::item::{self as bitem, CategoryOrder};
use piney_data::save::{SaveData, offset};
use piney_data::volume::{Game, Volume};
use piney_desktop::SaveState;

use crate::menus::equip::{self, EquipRaw};

/// `ccSpcParam.equipment[6]` and `job`, from the record's start.
const SPC_EQUIPMENT: usize = 0xc8;
const SPC_JOB: usize = 0xd8;
/// `ccSpcParam.base.level` (a short here: `InitSpcParam` stores it with
/// `sh`).
const SPC_LEVEL: usize = 0x0e;
const IMPORTANT: i32 = 15;

fn spc_at(sid: usize) -> usize {
    piney_data::save::by_id::spc_param(sid)
}

/// `ccSaveData::ChangeEquipment(sid, cat, id)` (main 0x00177010):
/// `ccChangeEquipment(&spcParam[sid].equipment, skillList[sid], cat, id,
/// &spcParam[sid])` ([`equip::change_equipment`]) on the save.
pub fn change_equipment(save: &mut SaveData, raw: &EquipRaw, sid: usize, cat: i32, id: i32) {
    let at = spc_at(sid);
    let list = piney_data::save::by_id::skill_list(sid);
    let mut eq: [i16; 6] = std::array::from_fn(|k| save.i16(at + SPC_EQUIPMENT + 2 * k));
    let mut sk: [i16; 20] = std::array::from_fn(|k| save.i16(list + 2 * k));
    let job = save.i16(at + SPC_JOB);
    equip::change_equipment(raw, &mut eq, &mut sk, cat, id, job);
    for (k, v) in eq.iter().enumerate() {
        save.set_i16(at + SPC_EQUIPMENT + 2 * k, *v);
    }
    for (k, v) in sk.iter().enumerate() {
        save.set_i16(list + 2 * k, *v);
    }
}

/// Every slot of member `sid` through `ChangeEquipment(sid, cat, -1)`:
/// the job's weapon category, then 6 (head) .. 9 (leg).
fn wear_all(save: &mut SaveData, raw: &EquipRaw, sid: usize) {
    let job = save.i16(spc_at(sid) + SPC_JOB);
    change_equipment(save, raw, sid, equip::job_weapon(i32::from(job)).0, -1);
    for cat in 6..=9 {
        change_equipment(save, raw, sid, cat, -1);
    }
}

/// `ccSaveData::InitSpcParam()` (main 0x00175d30): every member's gear and
/// items (1-17, from Mutation on 1-20), then Kite's. In a Parody game Kite's
/// levels are counted up from a level the code names; on Japan's Vol. 2 from
/// his `charTbl` row's (`levelBackup`), which is the same 30.
pub fn init_spc_param(save: &mut SaveData, t: &Tables, raw: &EquipRaw, order: &CategoryOrder, volume: Volume) {
    let flag = save.u8(offset::NEW_GAME_FLAG) as i8;
    if flag == 0 || flag == 2 {
        for i in 1..volume.characters() {
            if flag != 0 && save.i32(offset::PARTY_MEMBER_FLAG) & (1 << i) != 0 {
                continue;
            }
            wear_all(save, raw, i);
            for e in t.spc_default_items.get(i).map_or(&[][..], Vec::as_slice) {
                if e.category >= 0 {
                    bitem::add_item(save, order, i as i32, i32::from(e.category), i32::from(e.id), i32::from(e.num));
                }
            }
        }
    }
    if flag != 0 {
        return;
    }
    wear_all(save, raw, 0);
    for e in t.player_default_items.iter().chain(&t.player_default_important) {
        bitem::add_item(save, order, 0, i32::from(e.category), i32::from(e.id), i32::from(e.num));
    }
    if save.u8(offset::PARODY_FLAG) == 0 {
        return;
    }
    let level = match volume.game() {
        Game::Infection => 1,
        Game::Mutation => 30,
        Game::Outbreak => 50,
        Game::Quarantine => 70,
    };
    let lvs = i32::from(piney_demo::newgame::parody_level(volume));
    save.set_i16(spc_at(0) + SPC_LEVEL, level);
    let mut p = piney_battle::param::SpcParam::from_save(save, 0);
    piney_battle::chara::set_level_param(t, &mut p, lvs);
    p.store(save, 0);
    for k in 0..12 {
        bitem::add_item(save, order, 0, IMPORTANT, k, 50);
    }
}

/// A new game's save from `ccSaveData::Init` alone ([`SaveState::fresh_with`],
/// its text from the disc) and the title's [`new_game_on`]. The boot's
/// `ccStartEvent` is not in it: piney-game's `world::new_game` makes the
/// save a player's New Game has, the boot's events brought forward.
pub fn new_game_save(disc: &mut piney_data::iso::Iso, parody: bool) -> piney_data::Result<SaveState> {
    let text = piney_desktop::InitText::from_disc(disc)?;
    let mut state = SaveState::fresh_with(&text);
    new_game_on(&mut state, disc, parody)?;
    Ok(state)
}

/// What the title does to the boot's save: `NewGame(1)` as `ccSetupDemo`
/// runs it, `parodyFlag` set when Parody was chosen (`PlayParodyGame`),
/// `NewGame(0)` as New Game runs it; the player named Kite when the name
/// is empty. What `--mode world` starts from, before
/// [`crate::FieldUi::setup_new_game`].
pub fn new_game_on(state: &mut SaveState, disc: &mut piney_data::iso::Iso, parody: bool) -> piney_data::Result<()> {
    use piney_demo::newgame::{NewGameTables, SAVE_VA, new_game};
    let volume = disc.volume()?;
    let tables = NewGameTables::of(volume);
    new_game(&mut state.save, 1, &tables, SAVE_VA);
    if parody {
        state.save.set_u8(offset::PARODY_FLAG, 1);
    }
    new_game(&mut state.save, 0, &tables, SAVE_VA);
    if state.save.name().is_empty() {
        for (i, &b) in b"Kite\0".iter().enumerate() {
            state.save.set_u8(offset::PL_NAME + i, b);
        }
    }
    Ok(())
}

/// `ccSetupNewGame`'s save as The World starts (Log in): `InitSpcParam`,
/// `newGameFlag` = 1, `SetSpcBaseMsg`, with the volume's tables.
pub fn setup_new_game_with(state: &mut SaveState, volume: Volume, t: &Tables, raw: &EquipRaw, order: &CategoryOrder) {
    init_spc_param(&mut state.save, t, raw, order, volume);
    state.save.set_u8(offset::NEW_GAME_FLAG, 1);
    crate::menus::talk::set_spc_base_msg(state, volume);
}

/// [`setup_new_game_with`] for the disc's volume.
pub fn setup_new_game(state: &mut SaveState, disc: &mut piney_data::iso::Iso) -> piney_data::Result<()> {
    let volume = disc.volume()?;
    let t = Tables::of(volume);
    let raw = EquipRaw::of(volume, &t);
    let order = piney_data::tables::fieldui::of(volume).category_order;
    let order: CategoryOrder = std::array::from_fn(|k| (order[k][0], order[k][1]));
    setup_new_game_with(state, volume, &t, &raw, &order);
    Ok(())
}

impl crate::FieldUi {
    /// [`setup_new_game_with`] with the tables the menus read.
    pub fn setup_new_game(&self, state: &mut SaveState) {
        let p = &self.texts().pers;
        setup_new_game_with(state, self.texts().volume, &p.battle, &p.equip_raw, &p.category_order);
    }
}
