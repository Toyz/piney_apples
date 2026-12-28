//! The example mods of what a portal brings out and of someone to meet.

use piney_data::area::{AreaFlags, AreaTables};
use piney_data::save::bag;
use piney_data::store::Table;
use piney_rules::area::{FieldKind, Weather};
use piney_rules::hook::{
    AreaMade, Foe, FoeFelled, FoesChosen, Holds, ItemGot, Operate, PortalOpened, Source, SpotEntered,
};
use piney_rules::put::{Errand, Met, Monster, Point, Put, Solid, Spot, Stand, Thing, What};

use super::*;

/// The example of a portal: only the field's last, and only where the story
/// has nothing in it, holds the strongest foe the setting lets it, made its
/// own; where that falls a book lies.
#[test]
fn last_portal_leaves_a_book() {
    examples();
    if !has_tables(Volume::Inf) {
        eprintln!("skipped: no tables");
        return;
    }
    let (mut b, at) = (book("last_portal", &["stronger 4".into()]), Place::Field { area: AREA });
    let set_up = Hook::FoesChosen(FoesChosen { at, level: 1, foes: vec![130] });
    assert_eq!(told(&mut b, &set_up), []);
    let pos = Point::on(400, -250);
    let opens = |left, holds| Hook::PortalOpened(PortalOpened { at: Some(at), pos, holds, left });
    assert_eq!(told(&mut b, &opens(2, Holds::Chance)), []);
    assert_eq!(told(&mut b, &opens(1, Holds::Foes { rows: vec![130] })), []);
    let brought = told(&mut b, &opens(1, Holds::Chance));
    let [Action::Bring(foes)] = &brought[..] else { panic!("nothing brought") };
    let [Monster { row, own }] = &foes[..] else { panic!("{foes:?}") };
    let table = |field: &str| {
        let table = QUESTIONS.iter().find(|q| q.name == "game_table").unwrap();
        table.ask(Some(&known()), vec![json!(format!("battle.enemies.{row}.param.{field}"))]).unwrap()
    };
    let [level, name, hp] = ["base.level", "base.name", "max_hp"].map(table);
    assert_eq!((level, own.hp.map(i64::from)), (json!(5), hp.as_i64().map(|hp| hp * 2)));
    assert_eq!((own.rule.as_str(), own.name.clone()), ("last_portal", name.as_str().map(|n| format!("Old {n}"))));
    let felled = |who: Option<&str>| {
        let rule = who.and(Some("last_portal".to_string()));
        let foe = Foe { row: *row, rule, who: who.map(Into::into), pos: Some(pos), ..Foe::default() };
        Hook::FoeFelled(FoeFelled { foe, at: Some(at) })
    };
    assert_eq!(told(&mut b, &felled(None)), []);
    assert_eq!(b.take_puts(), []);
    assert_eq!(told(&mut b, &felled(Some("last"))), []);
    let book = What::Chest { item: Some([12, 0]), trapped: false };
    assert_eq!(b.take_puts(), [("last_portal".to_string(), Put { what: book, at: Spot::At(pos) })]);
}

/// The example of a dungeon's statue: a foe before it in its own room, whenever
/// that is come into, and the statue shut until the foe falls.
#[test]
fn a_guardian_stands_before_the_statue() {
    use piney_rules::hook::{DungeonEntered, DungeonKey, Fresh, Idol, ObjectKind, Statue};
    examples();
    if !has_tables(Volume::Inf) {
        eprintln!("skipped: no tables");
        return;
    }
    let mut b = book("guardian", &["stronger 4".into()]);
    let idol = Idol { kind: Statue::Gott, floor: 2, block: 5, at: Point::on(10_000, 20_000), turn: 90, opened: false };
    let at = Place::Floor { area: AREA, dungeon: 0, floor: 2 };
    let comes = |b: &mut Book, block, story: Option<bool>| {
        b.next_room();
        b.idol = Some(idol);
        let chosen = Hook::FoesChosen(FoesChosen { at, level: 1, foes: vec![130] });
        assert_eq!(told(b, &chosen), []);
        let fresh = story.map(|story| Fresh { story, lake: false, statue: Some(Statue::Gott), placed: Vec::new() });
        let key = DungeonKey { server: 0, words: AREA.words, dungeon: 0, seed: 7 };
        let entered = DungeonEntered { key, field: 0, floor: 2, block, fresh, breakables: 0 };
        assert_eq!(told(b, &Hook::DungeonEntered(entered)), []);
        b.take_puts().into_iter().map(|(_, put)| put).collect::<Vec<_>>()
    };
    let statue = Target::Object { kind: ObjectKind::Statue, row: 38, trap: None };
    let button = Hook::Operate(Operate { target: statue, menu: 38 });

    assert_eq!(comes(&mut b, 5, Some(true)), [], "the story's");
    assert_eq!(told(&mut b, &button), []);
    assert_eq!(comes(&mut b, 1, Some(false)), [], "another room");
    for _ in 0..2 {
        let puts = comes(&mut b, 5, None);
        let [Put { what: What::Foe(foe), at: Spot::At(Point { x: 10_900, y: 20_000, z: None }) }] = &puts[..] else {
            panic!("{puts:?}")
        };
        assert_eq!((foe.own.rule.as_str(), foe.own.who.as_str()), ("guardian", "stone"));
        assert_eq!(told(&mut b, &button), [Action::Taken]);
    }

    let foe = Foe { rule: Some("guardian".into()), who: Some("stone".into()), ..Foe::default() };
    assert_eq!(told(&mut b, &Hook::FoeFelled(FoeFelled { foe, at: Some(at) })), []);
    let chests = b.take_puts().into_iter().map(|(_, put)| put).collect::<Vec<_>>();
    let chest = |y| Put { what: What::Chest { item: None, trapped: false }, at: Spot::At(Point::on(10_000, y)) };
    assert_eq!(chests, [chest(20_500), chest(19_500)]);
    assert_eq!(told(&mut b, &button), []);
    assert_eq!(comes(&mut b, 5, None), [], "felled");
}

/// The example of a person: asks for company in Mac Anu, shows the way to a
/// chest in the next field, and is gone for good once it is open.
#[test]
fn scout_asks_for_company() {
    examples();
    let mut save = SaveData::new();
    init(&mut save);
    let mut b = book("scout", &[]);
    let mut on = |b: &mut Book, hook: Hook| {
        assert_eq!(b.hook(Volume::Inf, &hook, &mut save), [], "{:?}", hook.kind());
        let menu = b.take_menu().map(|m| m.menu);
        let puts = b.take_puts().into_iter().map(|(_, p)| p.what).collect::<Vec<_>>();
        let sent = b.take_sent().into_iter().map(|s| s.errand).collect::<Vec<_>>();
        (menu, puts, sent)
    };
    let arrives = |at| Hook::Arrived(Arrived { at, from: None, hidden: Vec::new(), bag: Vec::new() });
    let town = |town| Place::Town { server: 0, town };
    let field = Place::Field { area: AREA };
    let button = |rule: &str| {
        let target = Target::Person { rule: rule.into(), who: "scout".into() };
        Hook::Operate(Operate { target, menu: 0 })
    };
    let nothing = (None, Vec::new(), Vec::new());

    assert_eq!(on(&mut b, arrives(field)), nothing);
    assert_eq!(on(&mut b, arrives(town(1))), nothing);
    let (_, puts, _) = on(&mut b, arrives(town(0)));
    assert!(matches!(&puts[..], [What::Person(p)] if p.who == "scout" && p.name == "Fenn"));
    assert_eq!(on(&mut b, button("another")), nothing);
    let near = Hook::SpotEntered(SpotEntered { who: "scout".into(), at: Some(town(0)) });
    assert_eq!(on(&mut b, near), nothing);
    assert_eq!(b.take_notes(), [Note::Text("Someone is looking at you.".into())]);
    let (menu, ..) = on(&mut b, button("scout"));
    let menu = menu.expect("a question");
    assert_eq!((menu.name.as_str(), menu.speech.says.len(), menu.rows.len()), ("company", 2, 2));
    let answer = |v| Hook::MenuAnswered(MenuAnswered { menu: "company".into(), value: v, at: None });
    assert_eq!(on(&mut b, answer(json!("Not now"))), nothing);
    let (said, _, sent) = on(&mut b, answer(json!("Come along")));
    assert_eq!((said.expect("a word").name.as_str(), &sent[..]), ("", &[Errand::Leave][..]));

    // The field, left once with the chest unopened.
    for _ in 0..2 {
        assert_eq!(on(&mut b, arrives(field)).1.len(), 1);
        let (_, puts, sent) = on(&mut b, button("scout"));
        assert!(matches!(puts[..], [What::Chest { item: Some([10, 5]), trapped: false }]));
        assert!(matches!(sent[..], [Errand::Run(_)]));
        assert!(on(&mut b, button("scout")).0.is_some());
    }
    let item = Carried { cat: 10, id: 5, count: 1 };
    let got = |from| Hook::ItemGot(ItemGot { item, from, at: Some(field) });
    assert_eq!(on(&mut b, got(Source::Shop)), nothing);
    assert_eq!(on(&mut b, got(Source::Chest)).2, [Errand::Leave]);
    for at in [town(0), field] {
        assert_eq!(on(&mut b, arrives(at)), nothing);
    }
}

/// The example of someone with a model of their own: in one field of four,
/// paying once for each riddle, and gone at a wrong answer.
#[test]
fn scarecrow_pays_for_an_answer() {
    examples();
    let mut save = SaveData::new();
    init(&mut save);
    let mut b = book("scarecrow", &[]);
    let mut on = |b: &mut Book, hook: Hook| {
        assert_eq!(b.hook(Volume::Inf, &hook, &mut save), [], "{:?}", hook.kind());
        let sent = b.take_sent().into_iter().map(|s| s.errand).collect::<Vec<_>>();
        (b.take_menu().map(|m| m.menu), sent, b.take_notes())
    };
    let arrives = |words| {
        let at = Place::Field { area: AreaKey { words, ..AREA } };
        Hook::Arrived(Arrived { at, from: None, hidden: Vec::new(), bag: Vec::new() })
    };
    on(&mut b, arrives([3, 5, 9]));
    assert_eq!(b.take_puts(), []);
    on(&mut b, arrives([3, 5, 8]));
    let puts = b.take_puts();
    let [(_, Put { what: What::Person(p), .. })] = &puts[..] else { panic!("{puts:?}") };
    assert_eq!((p.name.as_str(), p.model.as_deref()), ("Old Straw", Some("scarecrow")));
    if !has_tables(Volume::Inf) {
        eprintln!("skipped from here on: no tables");
        return;
    }
    // As docs/port/people.md has it.
    let file = vec![json!("battle.npcs.35.entry.file_list.name")];
    let table = QUESTIONS.iter().find(|q| q.name == "game_table").unwrap();
    assert_eq!((p.look, table.ask(Some(&known()), file)), (35.into(), Ok(json!("CTWIT.CCS"))));

    let button = || {
        let target = Target::Person { rule: "scarecrow".into(), who: "straw".into() };
        Hook::Operate(Operate { target, menu: 0 })
    };
    let answer = |v| Hook::MenuAnswered(MenuAnswered { menu: "riddle".into(), value: v, at: None });
    let gifts = [("The Chaos Gate", [10, 0, 3]), ("A Magic Portal", [10, 5, 1]), ("A Grunty", [13, 2, 2])];
    for (right, [cat, id, count]) in gifts {
        let menu = on(&mut b, button()).0.expect("a riddle");
        let rows: Vec<&str> = menu.rows.iter().map(|r| r.text.as_str()).collect();
        assert!(menu.speech.speaker == "Old Straw" && rows.contains(&right), "{rows:?}");
        let wrong = rows.iter().find(|r| **r != right).unwrap();
        let (said, sent, notes) = on(&mut b, answer(json!(wrong)));
        assert_eq!((said.is_some(), &sent[..], notes), (true, &[Errand::Leave][..], Vec::new()));
        assert_eq!(on(&mut b, answer(Value::Null)), (None, Vec::new(), Vec::new()));
        // Noted, and in the bag.
        let (_, sent, notes) = on(&mut b, answer(json!(right)));
        assert_eq!((sent, notes), (Vec::new(), vec![Note::Item(Carried { cat, id, count })]));
    }
    assert!(on(&mut b, button()).0.is_some_and(|m| m.rows.is_empty()), "a word, and no riddle");
    for (_, [cat, id, count]) in gifts {
        assert_eq!(bag::get_item_num(&save, 0, cat, id), count);
    }
}

/// The example of an address: a mail tells of it, it is an area of the mod's,
/// and what waits there is as strong as Kite.
#[test]
fn white_devil_has_a_place_of_its_own() {
    examples();
    if !has_tables(Volume::Inf) {
        eprintln!("skipped: no tables");
        return;
    }
    let mut save = SaveData::new();
    init(&mut save);
    save.set_i16(by_id::spc_param(0) + offset::SPC_LEVEL, 21);
    let mut b = book("white_devil", &[]);
    let there = AreaKey { server: 0, words: [10, 24, 31], field: 0 };
    let made = |area| {
        let code = piney_data::area::sim_generate_code(AreaTables::of(Volume::Inf), 10, 24, 31, 0, false).unwrap();
        let plan = code.plan(AreaTables::of(Volume::Inf), AreaFlags::default()).unwrap();
        Hook::AreaMade(AreaMade { area, plan })
    };
    let asked = b.hook(Volume::Inf, &made(there), &mut save);
    let [Action::MakeArea(wish)] = &asked[..] else { panic!("{asked:?}") };
    assert_eq!((wish.field, wish.weather, wish.level), (Some(FieldKind::Ice), Some(Weather::HeavySnow), Some(2)));
    assert_eq!(b.hook(Volume::Inf, &made(AreaKey { server: 1, ..there }), &mut save), []);

    let arrives = |at| Hook::Arrived(Arrived { at, from: None, hidden: Vec::new(), bag: Vec::new() });
    let field = arrives(Place::Field { area: there });
    assert_eq!(b.hook(Volume::Inf, &field, &mut save), []);
    assert_eq!(b.take_puts(), [], "nobody has told him yet");
    assert_eq!(b.hook(Volume::Inf, &arrives(Place::Town { server: 0, town: 0 }), &mut save), []);
    assert!(there.words.iter().all(|&n| save.word(n as usize)));
    b.hook(Volume::Inf, &field, &mut save);
    let puts = b.take_puts();
    let [(_, Put { what: What::Foe(foe), .. })] = &puts[..] else { panic!("{puts:?}") };
    assert_eq!((foe.row, foe.own.level, foe.own.who.as_str()), (24, Some(23), "devil"));
    let foe = Foe { row: 24, rule: Some("white_devil".into()), who: Some("devil".into()), ..Foe::default() };
    let pos = Some(Point::on(1, 2));
    b.hook(Volume::Inf, &Hook::FoeFelled(FoeFelled { foe: Foe { pos, ..foe }, at: None }), &mut save);
    assert_eq!(b.take_puts().len(), 1, "what it leaves");
    b.hook(Volume::Inf, &field, &mut save);
    assert_eq!(b.take_puts(), [], "once");
}

/// The example of a thing that stands somewhere: turned along the shorter way
/// round the field to its dungeon, and not there where that is near.
#[test]
fn signposts_point_to_the_dungeon() {
    examples();
    let mut b = book("signposts", &[]);
    let arrived = |at| Hook::Arrived(Arrived { at, from: None, hidden: Vec::new(), bag: Vec::new() });
    let mut post = |kite: [i32; 2], dungeon: Option<[i32; 2]>| {
        let point = |[x, y]: [i32; 2]| Point::on(x, y);
        b.stands = vec![Stand { member: 0, at: point(kite) }];
        b.entrance = dungeon.map(point);
        assert_eq!(told(&mut b, &arrived(Place::Field { area: AREA })), []);
        let puts = b.take_puts().into_iter().map(|(_, put)| put);
        puts.map(|put| match put {
            Put { what: What::Spot(s), at: Spot::Ahead { by: 350, aside: 130 } } => {
                (s.thing.unwrap(), s.solid == Some(Solid::Round(20)), s.says.concat())
            }
            put => panic!("{put:?}"),
        })
        .next()
    };
    let thing = |turn| Thing { model: "signpost".into(), turn: Some(turn), ..Thing::default() };
    let says = |paces: i32| format!("To the dungeon: {paces} paces.");
    assert_eq!(post([0, 0], Some([7000, 0])), Some((thing(90), true, says(100))));
    assert_eq!(post([500, 100], Some([500, -13900])), Some((thing(0), true, says(200))));
    // Over the edge of the field, as that is nearer.
    assert_eq!(post([20000, 0], Some([-21000, 0])), Some((thing(90), true, says(100))));
    assert_eq!(post([0, 0], Some([1000, 1000])), None);
    assert_eq!(post([0, 0], None), None);
}

/// The example `mods/lookout`: its chest comes once a field, on its deck.
#[test]
fn a_lookout_has_one_chest() {
    use piney_rules::hook::SpotEntered;
    let mut b = book("lookout", &[]);
    let at = Place::Field { area: AREA };
    let arrived = Hook::Arrived(Arrived { at, from: None, hidden: Vec::new(), bag: Vec::new() });
    assert_eq!(told(&mut b, &arrived), []);
    let [(_, Put { what: What::Spot(s), at: Spot::Ahead { .. } })] = &b.take_puts()[..] else { panic!("no lookout") };
    assert_eq!((s.solid, &s.thing.as_ref().unwrap().model[..]), (Some(Solid::Shaped), "lookout"));
    let foot = Point { z: Some(-30), ..Point::on(1000, 2000) };
    b.people = vec![Met { rule: "lookout".into(), who: "lookout".into(), at: foot }];
    let come = Hook::SpotEntered(SpotEntered { who: "lookout".into(), at: Some(at) });
    assert_eq!(told(&mut b, &come), []);
    let chest = Put { what: What::Chest { item: None, trapped: false }, at: Spot::At(Point { z: Some(210), ..foot }) };
    assert_eq!(b.take_puts(), [("lookout".to_string(), chest)]);
    assert_eq!((told(&mut b, &come), b.take_puts()), (vec![], vec![]));
}

/// The example `mods/woodcutter`: what is nearest goes and is remembered with
/// its field, and the buttons are the game's with none near.
#[test]
fn the_woodcutter_cuts_for_good() {
    use piney_rules::hook::{Button, Chord};
    use piney_rules::scenery::{Kind, Landmark};
    let mut b = book("woodcutter", &[]);
    let landmark =
        |id: usize| Landmark { id, kind: Kind::Tree, at: Point::on(2000 * id as i32, 0), model: String::new() };
    let come = |b: &mut Book, at| {
        b.nowhere();
        b.scenery = (0..6).map(landmark).collect();
        b.place = Some(at);
        told(b, &Hook::Arrived(Arrived { at, from: None, hidden: Vec::new(), bag: Vec::new() }));
    };
    let cut = |b: &mut Book, x| {
        b.stands = vec![Stand { member: 0, at: Point::on(x, 150) }];
        let press = Button::Square;
        told(b, &Hook::Chord(Chord { hold: Button::L2, press, on: None, party: Vec::new() }))
    };
    let field = Place::Field { area: AREA };
    come(&mut b, field);
    assert_eq!(cut(&mut b, 4100), [Action::Taken]);
    assert_eq!(cut(&mut b, 5000), [], "nothing is by");
    assert_eq!(cut(&mut b, 8000), [Action::Taken]);
    assert_eq!(b.cleared().collect::<Vec<_>>(), [2, 4]);

    come(&mut b, Place::Town { server: 0, town: 1 });
    assert_eq!(b.cleared().count(), 0);
    come(&mut b, field);
    assert_eq!(b.cleared().collect::<Vec<_>>(), [2, 4]);
    let mut off = Config::none_on();
    for l in ["rule woodcutter on", "rule woodcutter for_good off"] {
        off.apply_line(l).unwrap();
    }
    b.configure(&off);
    come(&mut b, field);
    assert_eq!(b.cleared().count(), 0, "it has grown back");
}

/// `scenery` answers in both languages, the nearest first, and only what is
/// asked for goes; another rule's clearing stays when one takes its own back.
#[test]
fn scenery_is_asked_for() {
    use piney_rules::scenery::{Kind, Landmark};
    let f = Folder::new();
    f.rule(
        "axe",
        "lua",
        "function desktop_entered(e)
            local near = scenery({ x = 47990, y = 0 }, 200)
            this.saved = near
            clear_scenery(near[1].id, true)
            clear_scenery({}, true)
        end",
    )
    .rule(
        "axe_too",
        "rhai",
        "fn desktop_entered(e) { this.saved = scenery(#{ x: 0, y: 0 }, 50); clear_scenery([5, 6], e.first); }",
    );
    f.sound();
    let mut b = book("axe", &[]);
    let mut on = Config::none_on();
    for l in ["rule axe on", "rule axe_too on"] {
        on.apply_line(l).unwrap();
    }
    b.configure(&on);
    let landmark = |id, kind, x| Landmark { id, kind, at: Point::on(x, 0), model: "fld+MDL_tree".into() };
    b.scenery = [landmark(3, Kind::Tree, 100), landmark(4, Kind::Sub, 47_980), landmark(5, Kind::Key, 900)].into();
    assert_eq!(told(&mut b, &entered()), []);
    let near = json!([
        { "id": 4, "kind": "Sub", "model": "fld+MDL_tree", "at": { "x": 47_980, "y": 0 }, "away": 10 },
        { "id": 3, "kind": "Tree", "model": "fld+MDL_tree", "at": { "x": 100, "y": 0 }, "away": 110 },
    ]);
    assert_eq!(saved(&b, "axe"), near);
    let mut from_0 = near[0].clone();
    from_0["away"] = json!(20.0);
    assert_eq!(saved(&b, "axe_too"), json!([from_0]));
    assert_eq!(b.cleared().collect::<Vec<_>>(), [4, 5, 6]);
    told(&mut b, &Hook::DesktopEntered(DesktopEntered { first: false, areas: 0, ended: false }));
    assert_eq!(b.cleared().collect::<Vec<_>>(), [4]);
}
