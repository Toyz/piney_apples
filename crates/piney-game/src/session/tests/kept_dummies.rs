//! The dummy the Event NPC turns (rows 177 and 179, from Mutation on) lasts
//! as long as the town's file stays loaded: `ccFileExistCheck` (INF main
//! 0x001640f0) destroys a file's stream only when the next scene's list
//! lacks it, and `ccFileListLoad` reuses a kept one. A scene change to the
//! same town keeps the turned marker; going to another town and back reads
//! the file again, and the marker is the disc's.

use piney_data::names;
use piney_data::volume::Volume;

use super::*;

const ITEM_COMPLETE: usize = offset::EVENT_STATUS + 52;
/// Each town whose Event NPC turns a marker: the town, the row, the marker
/// and the heading written (Carmina Gadelica's 177, the fifth town's 179).
const TURNED: [(u8, i32, &str, i16); 2] =
    [(2, 177, names::DMY_MARKER_EV01, 24576), (4, 179, names::DMY_MARKER_EV02, -24576)];

/// A new game at town `town`'s gate on Mutation with ITEM COMPLETE's status
/// set.
fn in_town(town: u8) -> Option<Session> {
    let iso = crate::check_image("mutation");
    if !iso.exists() {
        eprintln!("mutation.iso not present; skipped");
        return None;
    }
    let mut d = Iso::open(&iso).unwrap();
    let archive = Arc::new(Archive::new(d.read_path("DATA/DATA.BIN").unwrap()).unwrap());
    let mut state = crate::mode::world::new_game_state(&mut d).unwrap();
    state.save.set_u8(offset::LAST_TOWN, town);
    state.save.set_u8(ITEM_COMPLETE, 1);
    let scene = piney_world::area::Scene::first_log_in(volume_of(&iso), &mut state.save);
    Some(Session::in_world(iso, archive, None, state, None, scene, None).unwrap())
}

/// Steps until the town `town` plays with its entries placed.
fn play_in(s: &mut Session, town: i32) {
    let pad = Pad::default();
    for _ in 0..3000 {
        if let Stage::Area(w) = &s.stage
            && w.in_town()
            && w.world().scene().town == town
            && matches!(w.world().phase(), piney_world::Phase::Play(n) if n >= 30)
        {
            return;
        }
        s.step(&pad);
        s.take_events();
    }
    panic!("town {town} never played: {}", Mode::title(s));
}

fn world(s: &Session) -> &piney_world::World {
    match &s.stage {
        Stage::Area(w) if w.in_town() => w.world(),
        _ => panic!("left the town: {}", Mode::title(s)),
    }
}

/// The marker's heading as an event placing someone there reads it.
fn heading(s: &Session, marker: &str) -> u32 {
    let n = piney_data::tables::world::of(Volume::Mut).markers.iter().position(|&m| m == marker).unwrap();
    world(s).marker_dummy(n as i16).unwrap().1[2]
}

/// The event scripts' `scene` to `town`: the fade out, the new scene's set-up,
/// its play.
fn to_town(s: &mut Session, town: i16) {
    s.change_request(SceneTo::Story(crate::host::field_host::SceneChange {
        scene: [0, town, -1, -1, -1, -1],
        area: None,
    }));
    let pad = Pad::default();
    for _ in 0..600 {
        s.step(&pad);
        s.take_events();
        if let Stage::Area(w) = &s.stage
            && w.in_town()
            && !matches!(w.world().phase(), piney_world::Phase::Play(_))
        {
            break;
        }
    }
    play_in(s, i32::from(town));
}

#[test]
fn the_event_npcs_turned_marker_lasts_while_the_towns_file_does() {
    for (town, row, marker, deg) in TURNED {
        let Some(mut s) = in_town(town) else { return };
        play_in(&mut s, i32::from(town));
        let turned = piney_world::ee::deg2rad(deg);
        assert!(
            town_cast(world(&s)).npcs().merchants().any(|m| m.core.code() == row),
            "the Event NPC {row} stands in town {town}"
        );
        assert_eq!(heading(&s, marker), turned, "row {row} turns {marker}");
        // Sent away (its status cleared), then the same town set up again:
        // the file is kept, no Event NPC writes the dummy, and it stays
        // turned.
        match &mut s.stage {
            Stage::Area(w) if w.in_town() => w.world_mut().state_mut().save.set_u8(ITEM_COMPLETE, 0),
            _ => unreachable!(),
        }
        to_town(&mut s, i16::from(town));
        assert!(
            !town_cast(world(&s)).npcs().merchants().any(|m| m.core.code() == row),
            "no Event NPC without the status"
        );
        assert_eq!(heading(&s, marker), turned, "town {town}'s file kept keeps the turned dummy");
        // Mac Anu, then back: the town's file is read again.
        to_town(&mut s, 0);
        to_town(&mut s, i16::from(town));
        assert_ne!(heading(&s, marker), turned, "town {town} read again from the disc: the dummy is the disc's");
    }
}

/// What `ccSetupGameCtrl` asks of the sound on the way to `town`: the
/// change's fade out and set-up, until it plays.
fn sound_to_town(s: &mut Session, town: i16) -> Vec<crate::mode::Event> {
    use crate::mode::Event;
    s.change_request(SceneTo::Story(crate::host::field_host::SceneChange {
        scene: [0, town, -1, -1, -1, -1],
        area: None,
    }));
    let pad = Pad::default();
    let mut out = Vec::new();
    let mut set_up = false;
    for _ in 0..3000 {
        s.step(&pad);
        out.extend(
            s.take_events().into_iter().filter(|e| {
                matches!(e, Event::SoundFadeOut | Event::AllSoundOff | Event::VoiceStop | Event::SqLoad(_))
            }),
        );
        let Stage::Area(w) = &s.stage else { continue };
        if !w.in_town() {
            continue;
        }
        set_up |= !matches!(w.world().phase(), piney_world::Phase::Play(_));
        if set_up
            && w.world().scene().town == i32::from(town)
            && matches!(w.world().phase(), piney_world::Phase::Play(n) if n >= 30)
        {
            return out;
        }
    }
    panic!("town {town} never played: {}", Mode::title(s));
}

/// `ccSetupGameCtrl` tests `CheckSceneReplace` in a town as anywhere (INF
/// main 0x00168a34, 0x00168b8c): the same town set up again fades no
/// sound, stops only the voices and loads no bank; another town does all
/// three.
#[test]
fn a_town_set_up_again_keeps_its_sound() {
    use crate::mode::Event;
    let Some(mut s) = in_town(2) else { return };
    play_in(&mut s, 2);
    let again = sound_to_town(&mut s, 2);
    assert_eq!(again, vec![Event::VoiceStop], "the same town: ccEvVoiceStop only");
    let other = sound_to_town(&mut s, 0);
    assert!(other.contains(&Event::SoundFadeOut), "another town fades the sound: {other:?}");
    assert!(other.contains(&Event::AllSoundOff), "and stops it: {other:?}");
    assert!(other.iter().any(|e| matches!(e, Event::SqLoad(_))), "and loads its bank: {other:?}");
    assert!(!other.contains(&Event::VoiceStop), "not ccEvVoiceStop: {other:?}");
}

/// What the town's characters started in a frame is the frame's: their
/// tasks call `effTransfer` and `ccSeOn3D` as they run (`ccRtownPC::
/// normalMode`, INF gcmn 0x005085ec; `ccMerchan::sysopeAct` 0x005062f0),
/// from the tasks' first frame, and that frame's `ccThEffect` starts them.
/// After every frame of a town's set-up and play none is left waiting.
#[test]
fn a_towns_characters_effects_and_sounds_are_taken_in_their_frame() {
    for town in 0..5 {
        let Some(mut s) = in_town(town) else { return };
        let pad = Pad::default();
        for _ in 0..400 {
            s.step(&pad);
            s.take_events();
            let Stage::Area(w) = &mut s.stage else { panic!("left town {town}") };
            if !w.in_town() {
                panic!("left town {town}")
            }
            let f = w.world().phase();
            let shows = &w.world().combat().shows;
            assert!(shows.is_empty(), "town {town} at {f:?}: the characters' outputs wait: {shows:?}");
        }
    }
}
