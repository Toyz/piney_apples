//! The example mod of what a portal brings out.

use piney_rules::hook::{Foe, FoeFelled, FoesChosen, Holds, PortalOpened};
use piney_rules::put::{Point, Put, Spot, What};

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
    assert_eq!(b.take_puts(), [Put { what: book, at: Spot::At(pos) }]);
}
