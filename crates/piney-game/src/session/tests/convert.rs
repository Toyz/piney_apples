//! Issue #55: the later parts' CONVERT, the previous part's clear data
//! carried into a new game. Mutation's title reads Infection's directory on
//! the same card (`LoadInfoPrevReq`), takes only a save that cleared
//! Infection, and leaves for the desktop on it after `ccStartEventConvert`
//! and `ConvGame`.

use std::path::Path;

use piney_data::save::{EVENT_DONE, SaveData, by_id, offset};
use piney_data::volume::{Game, Volume};
use piney_desktop::card::savesys::{LOAD_PREV_QUESTION, LOAD_SELECT, SaveSys, code, load_done};
use piney_desktop::card::{FilesCard, MemoryCard, PortState};
use piney_input::Buttons;

use super::*;

/// `save` into slot `file` of `volume`'s directory on the card `dir`, as
/// that volume's save menu writes it (the directory made when missing,
/// the index record, then the slot file).
pub(super) fn save_to(dir: &Path, volume: Volume, file: i32, save: &SaveData) {
    let mut card = FilesCard::slot1(volume, dir);
    if card.check_port(0) != PortState::Ready {
        assert!(card.make_dir(0).is_ok());
    }
    let mut sys = SaveSys::new(volume);
    sys.info.copy_from_slice(&card.read_index(0, volume.number()).unwrap());
    (sys.file_num, sys.proccess, sys.result) = (file, 12, code::WORKING);
    sys.main_proccess(&mut card, &piney_desktop::SaveState::new(save.clone()));
    assert_eq!(sys.result, 0x101c, "{volume}'s save");
}

/// `volume`'s title on the card `dir` from power-on to CONVERT's list of
/// MEMORY CARD slot 1 (the menu's fourth item, OK, then slot 1), the
/// desktop's event scripts run with `scripts`. None without the disc.
pub(super) fn convert_list(dir: &Path, volume: Volume, scripts: bool) -> Option<(Session, Pad)> {
    let disc = piney_data::pack::disc_name(volume).trim_end_matches(".disc");
    let mut s = session_on(disc, scripts, Some(dir.to_path_buf()))?;
    let mut pad = Pad::default();
    to_menu(&mut s, &mut pad, drop);
    run(&mut s, &mut pad, 0..40, &[]);
    for _ in 0..4 {
        if title(&s).unwrap().demo.opening().nut_cur_no == 3 {
            break;
        }
        tap(&mut s, &mut pad, Buttons::DOWN);
        run(&mut s, &mut pad, 0..8, &[]);
    }
    assert_eq!(title(&s).unwrap().demo.opening().nut_cur_no, 3, "CONVERT is the fourth item");
    tap(&mut s, &mut pad, confirm(volume));
    until(&mut s, &mut pad, 100, |t| t.demo.opening().next_sw != 0);
    tap(&mut s, &mut pad, confirm(volume));
    until(&mut s, &mut pad, 20, |t| t.demo.save_sys().result == LOAD_SELECT);
    Some((s, pad))
}

/// From CONVERT's list with the cursor on a cleared save: OK, YES (NO is
/// chosen first), OK on "Load complete.", then out of the title. The
/// desktop's save as it starts.
pub(super) fn convert_chosen(s: &mut Session, pad: &mut Pad) -> SaveData {
    let ok = confirm(s.env.volume);
    tap(s, pad, ok);
    until(s, pad, 20, |t| t.demo.save_sys().result == LOAD_PREV_QUESTION);
    tap(s, pad, Buttons::UP);
    tap(s, pad, ok);
    until(s, pad, 20, |t| t.demo.save_sys().result == load_done(t.demo.save_sys().volume));
    tap(s, pad, ok);
    let mut n = 0;
    while title(s).is_some() {
        press(s, pad, Buttons::NONE);
        n += 1;
        assert!(n < 400, "CONVERT does not leave the title: {}", Mode::title(s));
    }
    assert!(matches!(s.stage, Stage::Desktop(_)), "not on the desktop: {}", Mode::title(s));
    s.save_mut().expect("the desktop's save").clone()
}

/// The player's case, in both regions: Infection's saves on the card (one
/// cleared, one not) with or without a Mutation save there too. CONVERT lists
/// Infection's (not "There is no .hack//MUTATION saved data."), refuses
/// the save that has not cleared Infection ("No Data Flag"), and carries
/// the cleared one: the name, Kite's level, a party member's own level,
/// the clear flag and play time kept; a character not in the party back
/// to Mutation's `charTbl` with empty lists; event 100 done and
/// `newGameFlag` 2. Its extension is the title's new game's.
#[test]
fn convert_carries_infection_s_clear_data_into_mutation() {
    // "Haru" as each region's name entry spells it.
    let cases = [(Volume::Inf, Volume::Mut, &b"Haru"[..]), (Volume::InfJp, Volume::MutJp, b"\x83\x6e\x83\x8b")];
    for ((prev, volume, name), with_mutation_save) in cases.into_iter().flat_map(|c| [(c, false), (c, true)]) {
        if ![prev, volume].into_iter().all(piney_data::store::has_tables) {
            eprintln!("skipped: no tables of {volume}");
            continue;
        }
        let dir = empty_card();
        let mut cleared = SaveState::fresh().save;
        cleared.bytes_mut()[..5].copy_from_slice(&[name, b"\0"].concat());
        cleared.set_u8(offset::CLEAR_FLAG, 1);
        cleared.set_i32(offset::PLAY_TIME, 4_000_000);
        cleared.set_i16(by_id::spc_param(0) + offset::SPC_LEVEL, 42);
        cleared.set_i32(offset::PARTY_MEMBER_FLAG, 1 << 1);
        cleared.set_i16(by_id::spc_param(1) + offset::SPC_LEVEL, 33);
        cleared.set_i16(by_id::spc_param(2) + offset::SPC_LEVEL, 77);
        cleared.set_i16(by_id::item_list(2), 5);
        let mut playing = cleared.clone();
        playing.set_u8(offset::CLEAR_FLAG, 0);
        save_to(&dir, prev, 0, &cleared);
        save_to(&dir, prev, 1, &playing);
        if with_mutation_save {
            let mut own = SaveData::new();
            own.bytes_mut()[..5].copy_from_slice(b"Mute\0");
            save_to(&dir, volume, 0, &own);
        }
        let Some((mut s, mut pad)) = convert_list(&dir, volume, false) else { continue };
        let sys = title(&s).unwrap().demo.save_sys();
        let (first, second) = (sys.record_prev(0), sys.record_prev(1));
        assert_eq!((first.status, first.clear_flag, first.name()), (1, 1, name));
        assert_eq!((second.status, second.clear_flag), (1, 0));
        // The second save: OK does nothing; back up to the first.
        tap(&mut s, &mut pad, Buttons::DOWN);
        tap(&mut s, &mut pad, confirm(volume));
        run(&mut s, &mut pad, 0..10, &[]);
        assert_eq!(title(&s).unwrap().demo.save_sys().result, LOAD_SELECT, "a save that has not cleared Infection");
        tap(&mut s, &mut pad, Buttons::UP);
        let save = convert_chosen(&mut s, &mut pad);

        assert_eq!(save.cstr(offset::PL_NAME, 24), name);
        assert_eq!(save.clear_flag(), 1);
        assert!((4_000_000..4_000_000 + 120).contains(&save.play_time()), "{}", save.play_time());
        assert_eq!(save.event_flag(100) & EVENT_DONE, EVENT_DONE, "ccStartEventConvert");
        assert_eq!(save.u8(offset::NEW_GAME_FLAG), 2, "ConvGame");
        assert_eq!(save.i16(by_id::spc_param(0) + offset::SPC_LEVEL), 42, "Kite carried");
        assert_eq!(save.i16(by_id::spc_param(1) + offset::SPC_LEVEL), 33, "a party member carried");
        let row = &piney_data::tables::newgame::of(volume).chars[2];
        assert_eq!(save.i16(by_id::spc_param(2) + offset::SPC_LEVEL), row.base.level, "back to charTbl");
        assert_eq!(save.i16(by_id::item_list(2)), -1, "its items emptied");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

/// A carried save goes on into the later game's first event, which opens as
/// event 100 (200) is done and begins before the player can save: from then
/// on the save tells its own game ([`SaveData::story`]).
#[test]
fn a_carried_save_goes_on_into_the_later_games_story() {
    use Volume::{Inf, InfJp, Mut, MutJp, Out, OutJp, QuaJp};
    for (prev, volume) in [(Inf, Mut), (InfJp, MutJp), (Mut, Out), (MutJp, OutJp), (OutJp, QuaJp)] {
        if ![prev, volume].into_iter().all(piney_data::store::has_tables) {
            eprintln!("skipped: no tables of {volume}");
            continue;
        }
        let dir = empty_card();
        let mut cleared = SaveState::fresh().save;
        cleared.set_u8(offset::CLEAR_FLAG, prev.number() as u8);
        save_to(&dir, prev, 0, &cleared);
        let Some((mut s, mut pad)) = convert_list(&dir, volume, true) else { continue };
        let save = convert_chosen(&mut s, &mut pad);
        assert_eq!(save.story(), Game::Infection, "{volume}: before its first event");
        let first = 100 * (volume.number() as usize - 1) + 1;
        let begun = |s: &mut Session| s.save_mut().is_some_and(|save| save.event_flag(first) != 0);
        let frames = (0..20_000).take_while(|_| {
            press(&mut s, &mut pad, Buttons::NONE);
            !begun(&mut s)
        });
        assert!(frames.count() < 20_000, "{volume}: event {first} does not begin: {}", Mode::title(&s));
        assert_eq!(s.save_mut().unwrap().story(), volume.game(), "{volume}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

/// Outbreak's CONVERT carries Mutation's clear data and Quarantine's
/// Outbreak's, by the same code: the save that cleared the volume before
/// (clear flag 2, then 3) is taken, and event 200, then 300, is done.
#[test]
fn outbreak_and_quarantine_convert_the_part_before() {
    // "Haru" as each region's name entry spells it.
    let (haru, wide) = (&b"Haru"[..], &b"\x83\x6e\x83\x8b"[..]);
    let cases = [
        (Volume::Out, Volume::Mut, haru),
        (Volume::Qua, Volume::Out, haru),
        (Volume::OutJp, Volume::MutJp, wide),
        (Volume::QuaJp, Volume::OutJp, wide),
    ];
    for (volume, prev, name) in cases {
        if ![prev, volume].into_iter().all(piney_data::store::has_tables) {
            eprintln!("skipped: no tables of {volume}");
            continue;
        }
        let dir = empty_card();
        let mut cleared = SaveState::fresh().save;
        cleared.bytes_mut()[..5].copy_from_slice(&[name, b"\0"].concat());
        cleared.set_u8(offset::CLEAR_FLAG, prev.number() as u8);
        save_to(&dir, prev, 3, &cleared);
        let Some((mut s, mut pad)) = convert_list(&dir, volume, false) else { continue };
        let rec = title(&s).unwrap().demo.save_sys().record_prev(3);
        assert_eq!((rec.status, rec.clear_flag), (1, prev.number() as i8), "{volume}");
        for _ in 0..3 {
            tap(&mut s, &mut pad, Buttons::DOWN);
        }
        let save = convert_chosen(&mut s, &mut pad);
        assert_eq!(save.cstr(offset::PL_NAME, 24), name, "{volume}");
        let event = 100 * (volume.number() as usize - 1);
        assert_eq!(save.event_flag(event) & EVENT_DONE, EVENT_DONE, "{volume}: event {event}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
