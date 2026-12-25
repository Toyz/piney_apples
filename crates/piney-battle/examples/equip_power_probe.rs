//! Dumps every weapon and armor row with its price and battle stats, to
//! see where the price ordering and the stat ordering disagree (rares).

use piney_battle::Tables;
use piney_battle::param::elm;
use piney_data::volume::Volume;
use std::path::PathBuf;

fn name(b: &[u8]) -> String {
    String::from_utf8_lossy(b).trim_end_matches('\0').to_string()
}

fn main() {
    let disc = std::env::args().nth(1).unwrap_or_else(|| {
        panic!("usage: equip_power_probe PATH-TO-infection.disc - a built disc, piney-apples-data/game's");
    });
    piney_data::store::use_disc(Volume::Inf, PathBuf::from(disc)).expect("the disc registers");
    let t = Tables::of(Volume::Inf);
    let cats =
        ["weapon0 (blade)", "weapon1 (heavy)", "weapon2 (long)", "weapon3 (twin)", "weapon4 (staff)", "weapon5 (wave)"];
    for (c, rows) in t.weapons.iter().enumerate() {
        println!("== {} ==", cats[c]);
        println!("idx  price   pAtk pDef mAtk mDef hit eva  skills     name");
        for (i, r) in rows.iter().enumerate() {
            println!(
                "{:3} {:7} {:4} {:4} {:4} {:4} {:4} {:4}  {:?} {}",
                i,
                r.price,
                r.elm[elm::P_ATK],
                r.elm[elm::P_DEF],
                r.elm[elm::M_ATK],
                r.elm[elm::M_DEF],
                r.elm[elm::P_HIT],
                r.elm[elm::P_EVA],
                r.skill_id,
                name(&r.name)
            );
        }
    }
    let acats = ["head", "body", "arm", "leg"];
    for (c, rows) in t.armor.iter().enumerate() {
        println!("== {} ==", acats[c]);
        println!("idx  cls price   pAtk pDef mAtk mDef hit eva  skills     name");
        for (i, r) in rows.iter().enumerate() {
            println!(
                "{:3} {:3} {:6} {:4} {:4} {:4} {:4} {:4} {:4}  {:?} {}",
                i,
                r.level,
                r.price,
                r.elm[elm::P_ATK],
                r.elm[elm::P_DEF],
                r.elm[elm::M_ATK],
                r.elm[elm::M_DEF],
                r.elm[elm::P_HIT],
                r.elm[elm::P_EVA],
                r.skill_id,
                name(&r.name)
            );
        }
    }
}
