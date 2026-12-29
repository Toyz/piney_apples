//! Not the game's: the city that the mod Back to Lia Fail builds round
//! Quarantine's town 5 (mods/lia-fail, docs/engine/root-towns.md): its ground,
//! its counters, its people and the area their keywords lead to.
//! `PINEY_SHOTS=DIR` keeps pictures of it.

use piney_battle::enemy::entry::Kind as List;
use piney_data::edits;
use piney_fieldui::menus::gate::GATE_RECORD;
use piney_fieldui::menus::own::MENUS;
use piney_fieldui::menus::record::SAVE;
use piney_fieldui::menus::shop::{BUY, DEPOSIT, SELL, WITHDRAW};
use piney_input::Buttons;
use piney_rules::Point;
use piney_world::area::kind;
use piney_world::hit::LAND_MASK;

use super::added_rows::alone;
use super::no_cheese as nc;
use super::own_areas::asked;
use super::own_counters::page;
use super::own_menus::{push, shot, up};
use super::people::{meet, read, step_up};
use super::props::{read_solid, walk_to};
use super::quick_slots::{menus, until};
use super::town06::{area_mut, arrive, down, in_fort_ouph, on_a_floor};
use super::*;
use crate::extra::stage::Ask;

const LIA_FAIL: (i32, i32, i32) = (kind::TOWN, 5, 4);

/// Kite in the city, a game that is over behind him.
fn in_the_city(disc: &str) -> Option<(Session, Pad, Volume)> {
    read_solid();
    crate::test_mods::load();
    piney_mods::use_tables();
    let (mut s, mut pad, v) = in_fort_ouph(disc, true)?;
    s.console("god");
    s.console("rule lia_fail on");
    area_mut(&mut s).world_mut().change_area(kind::TOWN, 5);
    arrive(&mut s, &mut pad, LIA_FAIL);
    Some((s, pad, v))
}

/// Where someone of the city's stands.
fn someone(s: &Session, who: &str) -> Point {
    let people = &nc::world(s).state().rules.people;
    people.iter().find(|p| p.rule == "lia_fail" && p.who == who).unwrap_or_else(|| panic!("no {who}")).at
}

/// Kite set down at `to`, a little over the ground there.
fn put(s: &mut Session, pad: &mut Pad, to: [i32; 3]) {
    let [x, y, z] = [to[0], to[1], to[2] + 20].map(|n| (n / 10) as i16);
    let world = nc::world_mut(s);
    assert!(world.pc_command(piney_event::host::PcCommand::Put { pc: 0, x, y, z }));
    let at = world.player().pos();
    world.area_mut().core_mut().hits.centre_on(at);
    down(s, pad, Buttons::NONE, 20);
}

/// The ground is under every place its players walk to and along each of their
/// ways, and Kite gets by himself from the gate up to the hill's top.
#[test]
#[ignore = "a run of its own: lia_fail_is_a_city"]
fn a_city_stands_round_the_plaza() {
    for disc in ["quarantine", "quarantine-jp"] {
        let Some((mut s, mut pad, _)) = in_the_city(disc) else { continue };
        let npcs = town_cast(nc::world(&s)).npcs();
        assert_eq!(npcs.walkers().count(), 16, "{disc}");
        let map = npcs.pcs().and_then(|p| p.ways.as_ref()).expect("the ways").map.clone();
        let hits = &mut nc::world_mut(&mut s).area_mut().core_mut().hits;
        let mut off = Vec::new();
        for (a, links) in map.links.iter().enumerate() {
            for &b in links {
                let [from, to] = [a, usize::from(b)].map(|k| map.marks[k].pos.map(f32::from_bits));
                let mut z = from[2];
                for n in 0..=20 {
                    let [x, y] = [0, 1].map(|i| from[i] + (to[i] - from[i]) * n as f32 / 20.0);
                    let at = [x, y, z + 60.0, 1.0].map(f32::to_bits);
                    hits.centre_on(at);
                    let floor = f32::from_bits(hits.land(at, LAND_MASK));
                    if (floor - z).abs() > 165.0 || floor == z + 60.0 {
                        off.push((a, b, n, z, floor));
                        break;
                    }
                    z = floor;
                }
                if (z - to[2]).abs() > 5.0 {
                    off.push((a, b, 20, z, to[2]));
                }
            }
        }
        assert!(off.is_empty(), "{disc}: {off:?}");

        let kite = nc::world(&s).player().pos();
        nc::world_mut(&mut s).area_mut().core_mut().hits.centre_on(kite);
        for (y, frames) in [(1000.0, 90), (2300.0, 160), (3800.0, 190), (5000.0, 190)] {
            walk_to(&mut s, [0.0, y], frames);
        }
        let at = nc::world(&s).player().pos().map(f32::from_bits);
        assert!(at[2] == 1400.0 && at[1] > 4900.0 && on_a_floor(&mut s), "{disc}: he is at {at:?}");

        s.console("rule lia_fail off");
        until(&mut s, &mut pad, "they go with the mod", |s| nc::world(s).people().next().is_none());
    }
}

fn is_a_keeper(who: &str) -> bool {
    who == "recorder" || who.starts_with("stall-")
}

/// Whoever comes by the gate has the Recorder before them, nothing solid between
/// the camera and his face.
#[test]
#[ignore = "a run of its own: lia_fail_is_a_city"]
fn its_recorder_is_in_sight() {
    use glam::Vec3;
    use piney_world::eye::{Eye, seen};
    let Some((mut s, mut pad, _)) = in_the_city("quarantine") else { return };
    down(&mut s, &mut pad, Buttons::NONE, 100);
    let at = someone(&s, "recorder");
    let face = Vec3::new(at.x as f32, at.y as f32, at.z.unwrap_or(0) as f32 + 165.0);
    let world = nc::world(&s);
    let from = world.eye();
    let way = Eye::between(from.at, face);
    let before = seen(&way, &world.area().core().hits.faces(from.at)).map(|f| f.at.distance(from.at));
    assert!(before.is_none_or(|d| d > face.distance(from.at)), "something is {before:?} before {from:?}");
    // Well inside a picture that is 64 degrees wide.
    assert!((way.turn - from.turn).abs() < 0.4, "{} off the middle", way.turn - from.turn);
}

/// The toolset is told whose everything is: its people by what the mod calls
/// them, and of what is solid by its shape which piece it is.
#[test]
#[ignore = "a run of its own: lia_fail_is_a_city"]
fn its_pieces_are_known_by_name() {
    use piney_rules::hook::Target;
    let Some((mut s, mut pad, _)) = in_the_city("quarantine") else { return };
    down(&mut s, &mut pad, Buttons::NONE, 100);
    let here = fly::asked(&mut s, &Ask { here: true, ..Ask::default() }).here.unwrap();
    let is = |what: &Target, name: &str| match what {
        Target::Person { rule, who } | Target::Spot { rule, who } => rule == "lia_fail" && who == name,
        _ => false,
    };
    let find = |name: &str| here.iter().find(|h| is(&h.what, name)).unwrap_or_else(|| panic!("no {name}: {here:?}"));
    let mut under = |look: [i32; 3]| {
        let ask = Ask { look: Some(look), point: Some([0.5, 0.5]), ..Ask::default() };
        fly::asked(&mut s, &ask).under.unwrap()
    };
    let veteran = find("veteran");
    let seen = under(veteran.at);
    assert_eq!((&seen.what[..], seen.whom.as_ref()), ("", Some(veteran)));
    assert!(!veteran.name.is_empty());
    // What is solid of the plaza is the ground's.
    let seen = under([600, -300, -80]);
    assert!(seen.what.ends_with(" of a mod"), "{seen:?}");
    assert!(seen.whom.is_some_and(|w| is(&w.what, "ground")));
}

/// Its map is its mod's: the picture under the arrow, the right way up in the
/// very pixels, and the signs of the places round him.
#[test]
#[ignore = "a run of its own: lia_fail_is_a_city"]
fn its_map_is_drawn() {
    use super::town_maps::{TALL, balloons, cell, over, own, paper, pixels};
    for disc in ["quarantine", "quarantine-jp"] {
        let Some((mut s, mut pad, _)) = in_the_city(disc) else { continue };
        for (name, to, top, signs) in
            [("gate", [0, 300, 0], 41, 5), ("market", [0, -4700, -60], 96, 7), ("hill", [0, 5400, 1400], 0, 2)]
        {
            put(&mut s, &mut pad, to);
            // The signs that are left behind take 32 frames to go.
            down(&mut s, &mut pad, Buttons::NONE, 40);
            let f = s.step(&pad);
            let map = cell(&f).unwrap_or_else(|| panic!("{disc}: no map by the {name}"));
            assert_eq!(own(map), Some("lia-map"), "{disc}");
            assert_eq!(map.verts[0].v.round(), (256 - top) as f32, "{disc}: by the {name}");
            assert_eq!(balloons(&f).len(), signs, "{disc}: by the {name}");
            pixels(&s, &f, &format!("{disc}-map-{name}"), |rgba, w, scale| {
                // Where nothing lies over it: the margin, the deep, the land and the streets.
                let (paper, wide) = paper(include_bytes!("../../../../../mods/lia-fail/textures/lia-map.png"));
                let (mut far, mut looked) = (Vec::new(), 0);
                for (x, y) in (0..28).flat_map(|i| (0..32).map(move |j| (2 + 5 * i, 2 + 5 * j))) {
                    // The middle of the texel, on the frame's lines.
                    let [across, down] = [340.5 + x as f32, (36.5 + y as f32) * TALL];
                    let near = |r: &[f32; 4]| (r[0]..=r[2]).contains(&across) && (r[1]..=r[3]).contains(&down);
                    if over(&f).iter().any(near) {
                        continue;
                    }
                    looked += 1;
                    let want = paper(x, top + y);
                    let [across, down] = [across, down].map(|n| (n * scale as f32) as i32);
                    let at = (down * w + across) as usize * 4;
                    let off = (0..3).map(|c| i32::from(rgba[at + c]).abs_diff(want[c])).max().unwrap();
                    far.extend((want[3] == 255 && off > 40).then_some((x, y, off)));
                }
                assert!(looked > 80 && wide > 0, "{disc}: by the {name}: only {looked}");
                assert!(far.len() * 40 < looked, "{disc}: by the {name}, of {looked}: {far:?}");
            });
        }

        // The map button, and the rule.
        push(&mut s, &mut pad, Buttons::SELECT);
        assert!(cell(&s.step(&pad)).is_none(), "{disc}: switched off");
        push(&mut s, &mut pad, Buttons::SELECT);
        assert!(cell(&s.step(&pad)).is_some(), "{disc}: and on again");
        s.console("rule lia_fail off");
        down(&mut s, &mut pad, Buttons::NONE, 2);
        assert!(cell(&s.step(&pad)).is_none(), "{disc}: the disc has none");
    }
}

/// Every keeper opens what they keep by the action button, across the counter.
#[test]
#[ignore = "a run of its own: lia_fail_is_a_city"]
fn its_counters_are_open() {
    for disc in ["quarantine", "quarantine-jp"] {
        let Some((mut s, mut pad, v)) = in_the_city(disc) else { continue };
        let keepers: Vec<_> = nc::world(&s).state().rules.people.clone();
        let keepers: Vec<_> = keepers.into_iter().filter(|p| is_a_keeper(&p.who)).collect();
        assert_eq!(keepers.len(), 9, "{disc}");
        let mut opened = std::collections::BTreeSet::new();
        for k in keepers {
            // From the front, which looks at the middle of the plaza or of the market; the
            // Recorder's at who comes by the gate.
            let middle = match k.who.as_str() {
                "recorder" => [0, 300],
                _ if k.at.y > -2000 => [0, 0],
                _ => [0, -5300],
            };
            let [dx, dy] = [middle[0] - k.at.x, middle[1] - k.at.y].map(|d| d as f32);
            let far = 260.0 / dx.hypot(dy);
            let front = [k.at.x + (dx * far) as i32, k.at.y + (dy * far) as i32, k.at.z.unwrap_or(0)];
            put(&mut s, &mut pad, front);
            walk_to(&mut s, [k.at.x as f32, k.at.y as f32], 10);
            meet(&mut s, &mut pad, disc);
            // What they say read, up to the list or the page that is up then.
            const LISTS: i16 = 2;
            let counter = |s: &Session| MENUS.iter().any(|&m| up(s, m)) && menus(s).proccess == LISTS;
            for _ in 0..60 {
                if !counter(&s) && !up(&s, SAVE) {
                    push(&mut s, &mut pad, confirm(v));
                    down(&mut s, &mut pad, Buttons::NONE, 15);
                }
            }
            if up(&s, SAVE) {
                opened.insert(SAVE);
                until(&mut s, &mut pad, disc, |s| menus(s).proccess == 2);
                shot(&mut s, &format!("{disc}-{}", k.who));
                push(&mut s, &mut pad, cancel(v));
                until(&mut s, &mut pad, disc, |s| menus(s).menu == -1);
                continue;
            }
            // The first of the two, left again, and the second.
            for row in 0..2 {
                until(&mut s, &mut pad, disc, counter);
                down(&mut s, &mut pad, Buttons::NONE, 12);
                (0..row).for_each(|_| push(&mut s, &mut pad, Buttons::DOWN));
                push(&mut s, &mut pad, confirm(v));
                until(&mut s, &mut pad, disc, |s| [BUY, SELL, DEPOSIT, WITHDRAW].iter().any(|&m| up(s, m)));
                let at = menus(&s).menu;
                opened.insert(at);
                page(&mut s, &mut pad, disc, at, 1);
                shot(&mut s, &format!("{disc}-{}-{row}", k.who));
                push(&mut s, &mut pad, cancel(v));
            }
            until(&mut s, &mut pad, disc, counter);
            down(&mut s, &mut pad, Buttons::NONE, 12);
            push(&mut s, &mut pad, cancel(v));
            until(&mut s, &mut pad, disc, |s| menus(s).menu == -1);
        }
        assert_eq!(opened, [BUY, SELL, DEPOSIT, WITHDRAW, SAVE].into(), "{disc}");
    }
}

/// The stone of the rule's, where it stands: its place in the scene.
fn stone(s: &Session) -> Option<(usize, String)> {
    let c = nc::world(s).combat();
    c.ctrl.list(List::Enemy).into_iter().find_map(|i| {
        let own = c.scene.chars[i].foe_state()?.own.as_deref()?;
        (own.rule == "lia_fail" && own.who == "stone").then(|| (i, own.name.clone().unwrap_or_default()))
    })
}

/// Each of its people tells of a keyword; three of them are the address of the
/// field where the stone stands. It leaves a pair of blades, and does not
/// come again.
#[test]
#[ignore = "a run of its own: lia_fail_is_a_city"]
fn its_people_tell_of_keywords() {
    for disc in ["quarantine", "quarantine-jp"] {
        let Some((mut s, mut pad, v)) = in_the_city(disc) else { continue };
        let row = |name: &str| edits::names(v)[name];
        let word = |name: &str| row(&format!("area.words.lia-{name}"));
        let who = [
            ("admin", "crownless"),
            ("veteran", "roaring"),
            ("keeper", "moonstruck"),
            ("breeder", "standing-stone"),
            ("watcher", "ring"),
        ];
        for (who, told) in who {
            let at = someone(&s, who);
            put(&mut s, &mut pad, [at.x, at.y - 200, at.z.unwrap_or(0)]);
            step_up(&mut s, &mut pad, at);
            meet(&mut s, &mut pad, disc);
            read(&mut s, &mut pad, disc);
            assert!(nc::world(&s).state().save.word(word(told)), "{disc}: {who} has not told of {told}");
        }

        let [a, b, c] = ["crownless", "roaring", "ring"].map(|w| word(w) as i32);
        let newest = GATE_RECORD + 80 * LIA_FAIL.2 as usize;
        nc::world_mut(&mut s).state_mut().save.set_i32(newest, a * 1_000_000 + b * 1000 + c);
        for felled in [false, true] {
            asked(&mut s, &mut pad, disc);
            down(&mut s, &mut pad, confirm(v), 1);
            arrive(&mut s, &mut pad, (kind::FIELD, LIA_FAIL.1, LIA_FAIL.2));
            down(&mut s, &mut pad, Buttons::NONE, 60);
            if felled {
                assert!(stone(&s).is_none(), "{disc}: it is there again");
                break;
            }
            let (_, name) = stone(&s).expect("the stone");
            assert_eq!(name, v.region().pick("Stone of Fal", "ファルの石"), "{disc}");
            shot(&mut s, &format!("{disc}-stone"));
            let kite = nc::world(&s).combat().who(0).expect("Kite");
            for _ in 0..600 {
                let Some((i, _)) = stone(&s) else { break };
                nc::world_mut(&mut s).entry_affect(i, Some(kite), 1, [9999, 0, 0]);
                down(&mut s, &mut pad, Buttons::NONE, 1);
            }
            let blades = row("battle.weapon1.lia-cry") as i32;
            until(&mut s, &mut pad, "its blades", |s| {
                let ctrl = &nc::world(s).combat().ctrl;
                let holds = |i: usize| ctrl.entry_obj(i).is_some_and(|o| o.ent.param[1] == blades);
                ctrl.list(List::Gimmick).into_iter().any(holds)
            });
            area_mut(&mut s).world_mut().change_area(kind::TOWN, 5);
            arrive(&mut s, &mut pad, LIA_FAIL);
        }
    }
}

/// Each in a run of its own, since the city's keywords are rows of tables that
/// another test may have read without them.
#[test]
fn lia_fail_is_a_city() {
    for part in [
        "a_city_stands_round_the_plaza",
        "its_recorder_is_in_sight",
        "its_map_is_drawn",
        "its_counters_are_open",
        "its_people_tell_of_keywords",
        "its_pieces_are_known_by_name",
    ] {
        alone(&format!("{}::{part}", module_path!()));
    }
}
