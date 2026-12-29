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

/// Every file in `dir` and the folders under it, by its name from the first on.
fn below(dir: &Path, under: &str, all: &mut Vec<(String, Vec<u8>)>) {
    for e in std::fs::read_dir(dir).unwrap().map(Result::unwrap) {
        let name = format!("{under}{}", e.file_name().into_string().unwrap());
        if e.path().is_dir() {
            below(&e.path(), &format!("{name}/"), all);
        } else {
            all.push((name, std::fs::read(e.path()).unwrap()));
        }
    }
}

#[test]
fn the_program_has_the_folders_files() {
    for (id, given) in shipped::ALL {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../mods").join(id);
        let mut on_disk = Vec::new();
        below(&dir, "", &mut on_disk);
        on_disk.sort();
        let names: Vec<_> = on_disk.iter().map(|f| f.0.as_str()).collect();
        assert_eq!(names, given.iter().map(|f| f.0).collect::<Vec<_>>(), "mods/{id}");
        assert!(on_disk.iter().zip(given).all(|(file, given)| file.1 == given.1), "mods/{id}");
        // It is read as the folder is, and has nothing only a folder can.
        let ids = || [id, ""].map(String::from);
        let scripts = Files::given(given, ids());
        assert!(Files::read(&dir, ids(), Vec::new()).unwrap().same(&scripts), "mods/{id}, its scripts");
        let (models, own) = (crate::models::read(&dir.join(MODELS)).unwrap(), crate::models::given(given).unwrap());
        assert!(models.keys().eq(own.keys()), "mods/{id}, its models");
        let (tables, own) = (Tables::read(&dir.join(TABLES)).unwrap(), Tables::given(given).unwrap());
        assert_eq!(format!("{tables:?}"), format!("{own:?}"), "mods/{id}, its tables");
        let not = [crate::SOUNDS, crate::TEXT, crate::DISC, crate::ICON];
        let top = |name: &'static str| name.split('/').next().unwrap();
        assert!(!given.iter().any(|f| not.contains(&top(f.0))), "mods/{id}");
        // Its pictures are drawn by their names and take no texture's place.
        let pictures = shipped::pictures(given);
        assert_eq!(pictures.len(), given.iter().filter(|f| top(f.0) == crate::TEXTURES).count(), "mods/{id}");
        assert!(pictures.iter().all(|f| f.0.matches('/').count() == 1 && !f.0.contains("TEX_")), "mods/{id}");
    }
}

/// The rows the program brings are all its own, by a name: with none of its
/// rules on no row of the game's is another.
#[test]
fn the_programs_tables_change_nothing_of_the_games() {
    let files = shipped::ALL.into_iter().flat_map(|(_, given)| given).filter(|f| f.0.starts_with(TABLES));
    let mut rows = 0;
    for (file, bytes) in files {
        let said: toml::Table = toml::from_str(shipped::text(bytes)).unwrap();
        for list in said.values().flat_map(|group| group.as_table().unwrap().values()) {
            for name in list.as_table().unwrap().keys() {
                assert!(name.parse::<i64>().is_err(), "{file}: {name}");
                rows += 1;
            }
        }
    }
    assert_eq!(rows, 2 * 7);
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
