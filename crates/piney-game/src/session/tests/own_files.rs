//! Not the game's: a file of the disc in a mod's version (docs/port/files.md),
//! by the example mod whose Chaos Gates turn the other way.

use std::path::Path;

use piney_data::anim::Animation;
use piney_data::volume::Volume;
use piney_desktop::assets::SceneFile;
use piney_mods::Mod;
use piney_mods::disc::Disc;
use piney_world::event::gate::{self, Gate};
use piney_world::town::cast::TownCast;

use super::area15::hold_frame;
use super::no_cheese as nc;
use super::party_call::mac_anu_with;
use super::*;
use crate::extra::states::tests as st;

/// The archive of `iso` with the mod's file in it.
fn with_the_mod(iso: &Path, v: Volume) -> Archive {
    let dir = Path::new(crate::test_mods::EXAMPLES).join("backwards-gate/disc");
    let mut gate = Mod::default();
    (gate.folder, gate.disc) = ("backwards-gate".into(), Disc::read(&dir).unwrap());
    let mods = [gate];
    piney_mods::with_versions((*st::archive_of(iso)).clone(), &mods, v)
}

/// The gate of the town `s` is in.
fn gate_of(s: &Session) -> &Gate {
    let Stage::Area(w) = &s.stage else { panic!("not in a town: {}", Mode::title(s)) };
    w.world().cast().get::<TownCast>().expect("a town").gate()
}

/// How the gate's loop has its wave turned at its 22nd frame, about the axis
/// it stands on: past zero for the one way, short of it for the other.
fn turn(file: &SceneFile) -> f32 {
    let loops: &Animation = &file.anims[file.anim(gate::BODY_ANIM).unwrap()];
    let wave = file.ccs.find_object("OBJ_xmgtwave").unwrap();
    let at = loops.tracks.iter().position(|t| t.object == wave).unwrap();
    let across = loops.poses_at(22 << 8)[at].rot.x_axis;
    across.y.atan2(across.x).to_degrees()
}

/// On every disc the gate's loop turns as far as the game's the other way, and
/// nothing else of its file is another.
#[test]
fn the_gates_turn_the_other_way() {
    for v in Volume::PLAYED {
        let Some(iso) = crate::testing::check_disc(v) else { continue };
        let game = SceneFile::read(&st::archive_of(&iso), gate::FILE).unwrap();
        let own = SceneFile::read(&with_the_mod(&iso, v), gate::FILE).unwrap();
        let [was, is] = [turn(&game), turn(&own)];
        assert!((was.abs() - 86.48).abs() < 0.1 && (was + is).abs() < 0.001, "{v}: {was}, {is}");
        let other = game.ccs.data.iter().zip(&own.ccs.data).filter(|(a, b)| a != b).count();
        assert_eq!((game.ccs.data.len(), other), (own.ccs.data.len(), 10), "{v}");
    }
}

/// A state kept with the mod on loads with it off, and the gate is the game's
/// again; and the other way round.
#[test]
fn a_state_takes_the_file_there_is() {
    let Some(mut s) = mac_anu_with("infection", &[]) else { return };
    let iso = crate::check_image("infection");
    let was = turn(&gate_of(&s).file);
    let versions = Arc::new(with_the_mod(&iso, Volume::Inf));
    let plain = s.env.archive.clone();
    for (archive, way) in [(versions, -1.0), (plain, 1.0)] {
        s = nc::through_a_state_into(&iso, s, "own_files", archive);
        assert!((turn(&gate_of(&s).file) - way * was).abs() < 0.001);
        hold_frame(&mut s, 128, 128, 30);
    }
}
