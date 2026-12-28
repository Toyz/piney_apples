//! The cheat mod the program brings (docs/port/cheats.md): every list of it on
//! every disc there is data for, and what its rows ask for.

use std::path::Path;

use piney_data::store::has_tables;
use piney_data::volume::Region;
use piney_rules::hook::MenuAnswered;
use piney_rules::menu::Row;
use piney_rules::{Deed, Way};

use super::*;
use crate::files::Files;
use crate::shipped;

/// The rows of the list `asked` as it comes up.
fn rows(b: &mut Book, v: Volume, asked: &piney_rules::menu::Asked, save: &mut SaveData) -> Vec<Row> {
    b.rows_of(v, asked, None, save)
}

#[test]
fn the_program_has_the_folders_files() {
    for (id, given) in shipped::ALL {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../mods").join(id);
        let on_disk = Files::read(&dir, [id, ""].map(String::from), Vec::new()).unwrap();
        let folder = dir.join(crate::MODELS);
        let models = if folder.is_dir() { crate::models::read(&folder).unwrap() } else { crate::Models::new() };
        assert_eq!(models, crate::models::given(given).unwrap(), "mods/{id}, its models");
        // A model is none of a script's files.
        let scripts: Vec<_> = given.iter().filter(|f| !f.0.ends_with(".toml") || !f.0.contains('/')).collect();
        let names: Vec<_> = scripts.iter().map(|f| f.0).collect();
        assert_eq!(on_disk.names().collect::<Vec<_>>(), names, "mods/{id}, by name");
        assert!(scripts.iter().all(|(name, text)| on_disk.own(name) == Some(text)));
    }
}

/// Every list opened from every row that opens one, and every other row's
/// answer taken: nothing fails, and no row is without a text.
#[test]
fn every_list_of_the_cheats_opens() {
    examples();
    for v in Volume::PLAYED.into_iter().filter(|v| has_tables(*v)) {
        let (mut b, mut save) = (book("cheats", &[]), SaveData::new());
        b.party = vec![0, 1];
        let answer = |b: &mut Book, save: &mut SaveData, menu: &str, value| {
            b.answer(v, "cheats", MenuAnswered { menu: menu.into(), value, at: None }, save);
            b.take_menu()
        };
        let first = answer(&mut b, &mut save, "Personal", Value::Null).unwrap();
        assert_eq!(first.menu.title, "CHEATS");
        let (mut lists, mut seen) = (vec![first], 0);
        while let Some(asked) = lists.pop() {
            let rows = rows(&mut b, v, &asked, &mut save);
            let name = asked.menu.name.as_str();
            assert!((1..=256).contains(&rows.len()), "{v} {name}: {} rows", rows.len());
            seen += 1;
            // Three keywords are 200 to the third lists: the first of each.
            let some = if name.contains("/by") { 1 } else { rows.len() };
            if v.region() == Region::Japan && !name.starts_with("top/rules") {
                let ours = rows.iter().flat_map(|r| [&r.text, &r.right, &r.help]);
                let word = |t: &str| t.split(|c: char| !c.is_ascii_alphabetic()).any(|w| w.len() > 2);
                let english = ours.clone().find(|t| t.is_ascii() && word(t));
                assert_eq!(english, None, "{v} {name}: not in Japanese");
            }
            for row in rows.iter().take(some).filter(|r| !r.grey) {
                assert!(!row.text.is_empty(), "{v} {name}");
                let value = row.value.get::<Value>();
                let next = answer(&mut b, &mut save, name, value.clone());
                if value.is_string() {
                    lists.push(next.unwrap_or_else(|| panic!("{v} {name}: {value} opens nothing")));
                } else {
                    // What is seen in play leaves the menus, the rest stays.
                    let leaves = name.starts_with("top/here") || name.starts_with("top/go");
                    assert_eq!(next.is_none(), leaves, "{v} {name}: {value}");
                }
            }
        }
        assert!(seen > 40, "{v}: {seen} lists");
        let deeds = b.take_deeds();
        for d in
            [Deed::Heal { member: 1, hp: 9999, sp: 9999 }, Deed::Join(2), Deed::HarmFoes(9999), Deed::BreakProtects]
        {
            assert!(deeds.contains(&d), "{v}: no {d:?}");
        }
        assert!(matches!(b.take_way(), Some(Way::Area(_) | Way::Town(_))));
        assert!(b.take_lines().iter().any(|l| l.starts_with("rule ")));
    }
}
