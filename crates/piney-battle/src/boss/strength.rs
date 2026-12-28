//! Not the game's: how strong a rule has a boss be ([`Might`]).
//!
//! The rule is told of a boss as it is met, by when its constructor has read
//! the rows of the boss and its parts. What is read later goes through
//! [`Cx::boss_row`](super::Cx), [`Cx::boss_max_pp`](super::Cx) and
//! [`Cx::boss_hp`](super::Cx).

use super::kyvia;
use crate::might::Might;
use crate::scene::Scene;

/// The boss `me`, just met, with its parts and in the rows it is yet to take,
/// is as strong as `by` has it.
pub fn strengthen(scene: &mut Scene, me: usize, by: Might) {
    *scene.bosses = scene.bosses.and(by);
    scene.chars.iter_mut().filter(|c| c.is_boss()).for_each(|c| by.lay_on(c));
    let Some(mut boss) = scene.chars[me].foe_state_mut().and_then(|f| f.boss.take()) else { return };
    // One has copied its core's HP already.
    kyvia::strengthened(&mut boss, scene);
    if let Some(f) = scene.chars[me].foe_state_mut() {
        f.boss = Some(boss);
    }
}

#[cfg(test)]
mod tests {
    use piney_data::volume::Volume;

    use super::*;
    use crate::boss::defs::{self, BOSSES, BossDef, Spawn};
    use crate::boss::kyvia::tests::Bout;
    use crate::param::elm;
    use crate::tables::Tables;

    fn fight(t: Tables, volume: Volume, def: &BossDef) -> Bout {
        let spawn = Spawn {
            kite_pos: [0, 0, 0, 0x3f80_0000],
            kite_dirc: [0; 4],
            center: [0, 0, 0, 0x3f80_0000],
            third: false,
            dummy: [0; 4],
        };
        Bout::of(t, volume, def.code.expect("a code's") as usize, |cx| (def.make)(cx, &spawn))
    }

    /// Every boss made and then strengthened is the one its constructor makes
    /// where the rows are that strong, with all its parts.
    #[test]
    fn a_stronger_boss_is_one_of_stronger_rows() {
        let mut by = Might { level: 50, hp: 60, sp: 50, protect: 80, ..Might::default() };
        by.elm[elm::P_ATK] = 130;
        let mut seen = 0;
        for volume in Volume::PLAYED {
            if !piney_data::store::work_tables(volume).join("combat.bin").is_file() {
                continue;
            }
            let t = Tables::of(volume);
            let mut stronger = t.clone();
            for row in &mut stronger.bosses {
                *row = by.of_row(std::mem::take(row));
            }
            for def in BOSSES {
                let mut told = fight(t.clone(), volume, def);
                strengthen(&mut told.scene, told.me, by);
                let made = fight(stronger.clone(), volume, def);
                for (k, (a, b)) in told.scene.chars.iter().zip(&made.scene.chars).enumerate() {
                    assert!(a == b, "{volume:?} {:?}: character {k} of {}", def.code, told.scene.chars.len());
                }
                assert_eq!(told.scene.chars.len(), made.scene.chars.len(), "{volume:?} {:?}", def.code);
                seen += 1;
            }
        }
        eprintln!("{seen} bosses");
    }

    /// The HP a Phase has once it is drained is its class's to say, or a tenth
    /// of what it had: as much of either is left.
    #[test]
    fn a_stronger_boss_is_that_once_drained_too() {
        const DRAIN: i16 = 13;
        const DRAINED: i16 = 21;
        let by = Might { hp: 60, ..Might::default() };
        let mut seen = std::collections::BTreeSet::new();
        for volume in Volume::PLAYED {
            if !piney_data::store::work_tables(volume).join("combat.bin").is_file() {
                continue;
            }
            let t = Tables::of(volume);
            for def in BOSSES {
                let after = |by: Option<Might>| {
                    let mut f = fight(t.clone(), volume, def);
                    if let Some(by) = by {
                        strengthen(&mut f.scene, f.me, by);
                    }
                    f.frame();
                    // Gorre is drained by a brother.
                    let on = if def.code == defs::GORRE.code { f.scene.chars.len() - 1 } else { f.me };
                    for kind in [DRAIN, DRAINED] {
                        f.affect(on, kind, [0; 3]);
                        f.frame();
                    }
                    f.scene.chars[on].max_hp
                };
                let (own, scaled) = (after(None), after(Some(by)));
                assert_eq!(scaled, by.of_hp(own), "{volume:?} {:?}", def.code);
                seen.insert((def.code, own));
            }
        }
        eprintln!("drained to {seen:?}");
    }
}
