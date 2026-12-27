//! The example mods of what a portal brings out and of someone to meet.

use piney_rules::hook::{Foe, FoeFelled, FoesChosen, Holds, ItemGot, Operate, PortalOpened, Source, SpotEntered};
use piney_rules::put::{Errand, Point, Put, Spot, What};

use super::*;

/// The example of a portal: only the field's last, and only where the story
/// has nothing in it, holds the strongest foe the setting lets it; its fall
/// leaves a book where the portal was.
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
    let pos = Point { x: 400, y: -250 };
    let opens = |left, holds| Hook::PortalOpened(PortalOpened { at: Some(at), pos, holds, left });
    assert_eq!(told(&mut b, &opens(2, Holds::Chance)), []);
    assert_eq!(told(&mut b, &opens(1, Holds::Foes { rows: vec![130] })), []);
    let [Action::Bring(rows)] = &told(&mut b, &opens(1, Holds::Chance))[..] else { panic!("nothing brought") };
    let level = |row: &i32| {
        let table = QUESTIONS.iter().find(|q| q.name == "game_table").unwrap();
        table.ask(Some(&known()), vec![json!(format!("battle.enemies.{row}.param.base.level"))]).unwrap()
    };
    assert_eq!(rows.iter().map(level).collect::<Vec<_>>(), [5]);
    let felled = |row| Hook::FoeFelled(FoeFelled { foe: Foe { boss: false, row }, at: Some(at) });
    assert_eq!(told(&mut b, &felled(130)), []);
    assert_eq!(told(&mut b, &felled(rows[0])), []);
    let book = What::Chest { item: Some([12, 0]), trapped: false };
    assert_eq!(b.take_puts(), [("last_portal".to_string(), Put { what: book, at: Spot::At(pos) })]);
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
