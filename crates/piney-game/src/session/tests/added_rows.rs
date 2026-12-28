//! Not the game's: a foe, skills, an item and a weapon a mod has added to the
//! tables (docs/port/tables.md), at work: what the code knows a row by its
//! number for, each has from the row it is made like. A table is read once in
//! a run, so each test here is a run of this program of its own.

use std::collections::BTreeSet;
use std::process::Command;

use piney_battle::chara::Char;
use piney_battle::enemy::ai::{act, drain_id, enemy_race};
use piney_battle::param::cond;
use piney_data::save::by_id;
use piney_fieldui::items::{SKILL_SLOTS, skill_list};
use piney_fieldui::menus::equip::EquipRaw;
use piney_rules::put::Habits;

use super::foe_habits::{begin, clear, foe, put};
use super::no_cheese as nc;
use super::quick_slots::down;
use super::revive::{area, field_with_mia_and_elk, step};
use super::*;

const GOBLIN: i32 = 130;
const ELDER: i32 = 303;
/// Like Gan Don, Repth and Rip Maen.
const EMBER: i32 = 304;
const MEND: i32 = 305;
const RAISE: i32 = 306;
const GAN_DON: i32 = 193;
const REPTH: i32 = 150;

const ROWS: &str = r#"
[battle.enemies.303]
like = 130
param.base.name = "Elder Goblin"
param.max_hp = 400
skill.mag0 = 304

[battle.skills.304]
like = 193
name = "Gan Ember"
atk = 120
cost = 12
kind = 49426 # fire's
attribute = { soil = 0, fire = 10 }

[battle.skills.305]
like = 150
name = "Mend"
atk = 250
cost = 7

[battle.skills.306]
like = 180
name = "Raise"
cost = 9
"#;

/// The weapons and the drinks of the disc.
const DISCS: [(&str, [i32; 2]); 2] = [("infection", [82, 24]), ("infection-jp", [76, 23])];

/// The mod in use for every disc, before anything is read.
fn with_the_mod() {
    let dir = std::env::temp_dir().join(format!("piney-added-{}", std::process::id()));
    let tables = dir.join("elders/tables");
    for (disc, [blades, drink]) in DISCS {
        std::fs::create_dir_all(tables.join(disc)).unwrap();
        let own = format!(
            "[battle.weapon1.{blades}]\nlike = 0\nname = \"Ember Blades\"\nskill_id = [304, 305, 306]\n\
             [battle.item_r.{drink}]\nlike = 0\nname = \"Mending Drink\"\nskill_id = 305\n"
        );
        std::fs::write(tables.join(disc).join("own.toml"), own).unwrap();
    }
    std::fs::write(tables.join("rows.toml"), ROWS).unwrap();
    std::fs::write(dir.join("elders/mod.toml"), "api = 1\nname = \"Elders\"\n").unwrap();
    let mods = piney_mods::load(&dir);
    std::fs::remove_dir_all(&dir).unwrap();
    assert!(mods.len() == 1 && mods[0].fault.is_none(), "{:?}", mods[0].fault);
    piney_mods::use_tables();
}

/// The ignored test `test`, by its whole path, in a run of its own.
pub(super) fn alone(test: &str) {
    let (_, name) = test.split_once("::").unwrap();
    let mut run = Command::new(std::env::current_exe().unwrap());
    let out = run.args(["--exact", name, "--ignored", "--nocapture"]).output().unwrap();
    let said = [out.stdout, out.stderr].map(|o| String::from_utf8_lossy(&o).into_owned()).concat();
    assert!(out.status.success() && said.contains("1 passed"), "{said}");
    eprintln!("{}", said.lines().filter(|l| l.starts_with("added: ")).collect::<Vec<_>>().join("\n"));
}

fn hp(s: &Session, who: usize) -> i32 {
    nc::world(s).combat().scene.chars[who].hp.into()
}

/// One of the party with 900 HP and 99 SP at most, all of the SP there.
fn fill(ch: &mut Char) {
    let p = ch.spc_mut().expect("one of the party");
    (p.max_hp, p.max_sp) = (900, 99);
    (ch.max_hp, ch.max_sp, ch.sp) = (900, 99, 99);
    ch.no_death = true;
}

/// Kite uses `sid` on `on`: how that one's HP change, what it costs him and
/// its effects, in the camera's sight or not.
fn cast(s: &mut Session, pad: &mut Pad, on: usize, sid: i32) -> (i32, i32, BTreeSet<i16>) {
    let (c, g) = nc::world_mut(s).combat_gens_mut();
    let kite = c.who(0).expect("Kite");
    fill(&mut c.scene.chars[kite]);
    let before = i32::from(c.scene.chars[on].hp);
    c.skill_request(g, kite, Some(on), sid);
    let (mut seen, mut least) = (BTreeSet::new(), 99);
    for f in 0..900 {
        down(s, pad, Buttons::NONE, 1);
        let w = nc::world(s);
        let census = w.fx().census();
        // Which of the three rocks fly is chance.
        seen.extend(census.effects.iter().map(|id| if matches!(id, 9..=11) { 9 } else { *id }));
        least = least.min(w.combat().scene.chars[kite].sp.into());
        let running = w.combat().skills.borrow().runs.iter().any(|r| r.id == sid);
        if f > 30 && !running && census.effects.is_empty() {
            break;
        }
    }
    (hp(s, on) - before, 99 - least, seen)
}

/// The elder is a goblin in all but what the mod says, and casts the mod's
/// spell; Kite's own do what they say and look as those they are like; and
/// the weapon brings them all.
#[test]
#[ignore = "a run of its own: a_mods_rows_are_like_the_games"]
fn in_a_field() {
    with_the_mod();
    for (disc, [blades, drink]) in DISCS {
        let Some((mut s, mut pad)) = begin(disc) else { continue };
        let (s, pad) = (&mut s, &mut pad);
        let blind = Habits { sees: Some(0), ..Habits::default() };
        put(s, pad, &[(ELDER, Habits::default(), [1200, 0])]);
        let t = &nc::world(s).combat().data.t;
        assert_eq!((enemy_race(t, ELDER), drain_id(t, ELDER)), (enemy_race(t, GOBLIN), drain_id(t, GOBLIN)), "{disc}");
        let (_, ch, e) = foe(s, 0).unwrap();
        assert_eq!((ch.shown_name(), e.ene_id, e.like), (b"Elder Goblin".to_vec(), ELDER, GOBLIN), "{disc}");
        let casts = (0..900).any(|_| {
            down(s, pad, Buttons::NONE, 1);
            let (_, ch, e) = foe(s, 0).unwrap();
            e.act_num == act::ATTACK && e.skill_id == EMBER && ch.sp == 200 - 12
        });
        assert!(casts, "{disc}: the elder does not cast");

        // Its blows would break his own off.
        clear(s, pad, 1);
        put(s, pad, &[(GOBLIN, blind, [500, -300])]);
        // Out of it, the rule fills him up no more.
        s.console("rule drill off");
        let target = foe(s, 0).unwrap().0;
        let kite = nc::world(s).combat().who(0).expect("Kite");
        let [don, ember] = [GAN_DON, EMBER].map(|sid| {
            nc::world_mut(s).combat_mut().scene.chars[target].hp = 2000;
            // Not every one hits.
            (0..8).map(|_| cast(s, pad, target, sid)).find(|c| c.0 != 0).expect("a hit")
        });
        let [repth, mend] = [REPTH, MEND].map(|sid| {
            nc::world_mut(s).combat_mut().scene.chars[kite].hp = 100;
            cast(s, pad, kite, sid)
        });
        eprintln!("added: {disc}: {don:?} {ember:?} {repth:?} {mend:?}");
        assert!(don.0 < 0 && 2 * ember.0 < 3 * don.0, "{disc}: {} {}", don.0, ember.0);
        assert_eq!((repth.0, mend.0), (150, 250), "{disc}");
        assert_eq!([don.1, ember.1, repth.1, mend.1], [10, 12, 10, 7], "{disc}");
        assert!(!don.2.is_empty() && !repth.2.is_empty(), "{disc}: no effects");
        assert_eq!((&ember.2, &mend.2), (&don.2, &repth.2), "{disc}: the effects");

        // A drink of the mod's, and its blades in his hands.
        nc::world_mut(s).combat_mut().scene.chars[kite].hp = 100;
        let w = nc::world_mut(s);
        for step in w.use_item(kite, 10 << 16 | drink, None) {
            w.item_step(&step, kite, kite);
        }
        down(s, pad, Buttons::NONE, 120);
        assert_eq!(hp(s, kite), 350, "{disc}: the drink");
        let raw = EquipRaw::of(nc::world(s).volume(), &nc::world(s).combat().data.t);
        let w = nc::world_mut(s);
        piney_fieldui::newgame::change_equipment(&mut w.state_mut().save, &raw, 0, 0, blades);
        w.change_equip(0, 0);
        down(s, pad, Buttons::NONE, 10);
        let Stage::Area(a) = &s.stage else { panic!("{disc}: left the field") };
        let listed = |page: i32, sid: i32| {
            skill_list(&a.ui().texts().items, a.world().state(), 0, page).iter().any(|&n| i32::from(n) == sid)
        };
        assert!(listed(1, EMBER) && listed(2, MEND) && listed(2, RAISE), "{disc}: his skills");
        clear(s, pad, 1);
    }
}

/// Elk, who has none but the mod's, heals Mia with the one and raises her
/// with the other.
#[test]
#[ignore = "a run of its own: a_mods_rows_are_like_the_games"]
fn in_a_members_hands() {
    const MIA: i32 = 1;
    const ELK: i32 = 10;
    /// The order to heal, by whatever a member has.
    const HEAL: i32 = 16;
    with_the_mod();
    let Some(mut s) = field_with_mia_and_elk() else { return };
    let w = area(&mut s).world_mut();
    let list = by_id::skill_list(ELK as usize);
    for k in 0..SKILL_SLOTS {
        let own = [MEND, RAISE].get(k).map_or(-1, |&n| n as i16);
        w.state_mut().save.set_i16(list + 2 * k, own);
    }
    let c = w.combat_mut();
    let [mia, elk] = [MIA, ELK].map(|id| c.who(id).expect("a member"));
    [mia, elk].into_iter().for_each(|who| fill(&mut c.scene.chars[who]));
    // Nothing of theirs but what they know.
    let items = [0, MIA, ELK].map(|id| by_id::item_list(id as usize));
    for slot in items.into_iter().flat_map(|at| (0..40).map(move |k| at + 4 * k)) {
        w.state_mut().save.set_i16(slot, -1);
        w.state_mut().save.set_u8(slot + 2, 0xff);
    }
    for (sid, hurt) in [(MEND, true), (RAISE, false)] {
        let ch = &mut area(&mut s).world_mut().combat_mut().scene.chars[mia];
        (ch.hp, ch.no_death) = (if hurt { 60 } else { 1 }, hurt);
        if !hurt {
            area(&mut s).world_mut().entry_affect(mia, Some(elk), 1, [99, 0, 0]);
        }
        let by_elk = (0..2400).any(|n| {
            if n == 200 {
                area(&mut s).world_mut().chat_cmd(elk, HEAL, None, 0);
            }
            step(&mut s, 1);
            let c = area(&mut s).world().combat();
            let runs = &c.skills.borrow().runs;
            runs.iter().any(|r| r.id == sid)
        });
        assert!(by_elk, "Elk does not use {sid}");
        step(&mut s, 300);
        let ch = &area(&mut s).world().combat().scene.chars[mia];
        eprintln!("added: {sid}: {} of {}, {:?}", ch.hp, ch.max_hp, ch.cond[cond::DEAD]);
        assert!(ch.hp >= if hurt { 310 } else { 1 } && ch.cond[cond::DEAD] == 0);
    }
}

#[test]
fn a_mods_rows_are_like_the_games() {
    alone(concat!(module_path!(), "::in_a_field"));
    alone(concat!(module_path!(), "::in_a_members_hands"));
}
