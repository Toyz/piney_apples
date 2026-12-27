//! Not the game's: the rules' `SkillsListed` hook (docs/port/rules.md) on the
//! Skills menu's pages, by the bundled rule Kite's later drains.

use piney_data::volume::Volume;

use super::area15::start;
use super::*;

/// In Infection, whose bracelet never grows that far, each of the later
/// drains runs from the menu, its infection and its drop handed out. The save
/// knows only of one drain more.
#[test]
fn each_later_drain_from_the_menu() {
    for skill in 3..=5 {
        let Some(s) = drain_by(
            skill,
            false,
            |_| Some(4),
            |s, i, _| {
                if i == 0 {
                    s.console("rule later_drains on");
                }
                // Drain Heart costs more SP than he has at level 1.
                let Stage::Area(a) = &mut s.stage else { return };
                a.world_mut().set_player_sp(99);
            },
        ) else {
            return;
        };
        let Stage::Area(a) = &s.stage else { panic!("not in The World") };
        let state = a.world().state();
        assert_eq!((state.save.drain_count(), state.save.drain_evolution()), (1, 0));
        let game = piney_fieldui::items::skill_list(&a.ui().texts().items, state, 0, 5);
        assert_eq!(game[..2], [2, -1], "the game's own page");
    }
}

/// Every disc has the four drains, at 10, 20, 30 and 40 SP.
#[test]
fn every_disc_has_the_drains() {
    for volume in Volume::PLAYED {
        let iso = crate::check_image(volume.dir());
        if !iso.exists() {
            eprintln!("{}.iso not present; skipped", volume.dir());
            continue;
        }
        let mut disc = Iso::open(&iso).unwrap();
        let archive = Arc::new(Archive::new(disc.read_path("DATA/DATA.BIN").unwrap()).unwrap());
        let s = start(&iso, &archive, None);
        let Stage::Area(a) = &s.stage else { panic!("not in The World") };
        for (skill, cost) in (2..).zip([10, 20, 30, 40]) {
            let row = a.ui().texts().items.skill(skill).unwrap();
            assert!(row.cost == cost && !row.name.is_empty(), "{volume:?}: {skill}");
        }
    }
}
