//! A mod's tables in use, from its folder to the game's own reading of them:
//! a program of its own, for a table is read once in a run. An item added at
//! the end of a list goes into the bag, and the game's own are as they were.

use piney_data::edits::made_like;
use piney_data::save::{SaveData, bag, by_id, is_a_mods};
use piney_data::store::has_tables;
use piney_data::tables::battle;
use piney_data::volume::Volume;

const DRINK: &str = "[battle.item_r.24]\nlike = 0\nname = \"Cold Drink\"\nprice = \"150%\"\n";
const SPELL: &str = "[battle.skills.304]\nlike = 193\nname = \"Gan Ember\"\natk = \"+30\"\n";

#[test]
fn added_rows_are_there_and_an_item_goes_into_the_bag() {
    let dir = std::env::temp_dir().join(format!("piney-mods-longer-{}", std::process::id()));
    let own = dir.join("drinks/tables");
    std::fs::create_dir_all(&own).unwrap();
    std::fs::write(dir.join("drinks/mod.toml"), "api = 1\nname = \"Drinks\"\n").unwrap();
    std::fs::write(own.join("a.toml"), DRINK).unwrap();
    std::fs::write(own.join("b.toml"), SPELL).unwrap();
    let mods = piney_mods::load(&dir);
    std::fs::remove_dir_all(&dir).unwrap();
    assert!(mods.len() == 1 && mods[0].fault.is_none());
    piney_mods::use_tables();
    for v in Volume::PLAYED.into_iter().filter(|v| has_tables(*v)) {
        // On all of them the last skill is 303, and which one the new one is
        // like is kept.
        let skills = battle::of(v).skills;
        assert_eq!((skills.len(), skills[304].name), (305, Some("Gan Ember")), "{v}");
        assert_eq!((skills[304].atk, skills[304].kind), (skills[193].atk + 30, skills[193].kind), "{v}");
        let like = |list| made_like(v, "battle", list);
        assert!(like("skills")[..304].iter().copied().eq(0..304) && like("skills")[304] == 193, "{v}");
        assert!(like("enemies").is_empty(), "{v}: nothing said of them");

        let items = battle::of(v).item_r;
        // Japan's first volume has a drink fewer: a row after a gap is none.
        if v == Volume::InfJp {
            assert_eq!(items.len(), 23);
            continue;
        }
        let (first, added) = (&items[0], &items[24]);
        assert_eq!((items.len(), added.name, added.skill_id), (25, Some("Cold Drink"), first.skill_id), "{v}");
        assert_eq!((first.price, added.price), (100, 150), "{v}");

        // The game's last, the new one, one that is in no list, and one whose
        // mod is gone.
        assert_eq!([23, 24, 25, 0x7000].map(|id| is_a_mods(v, 10, id)), [false, true, false, true], "{v}");
        assert!(!is_a_mods(v, 11, 24) && !is_a_mods(v, 99, 24) && !is_a_mods(v, 10, -1), "{v}");

        let mut save = SaveData::new();
        for k in 0..40 {
            save.set_i16(by_id::item_list(0) + 4 * k, -1);
            save.set_u8(by_id::item_list(0) + 4 * k + 2, 0xff);
        }
        let order = bag::category_order(v);
        assert_eq!(order.iter().find(|o| o.0 == 10), Some(&(10, 25)), "{v}");
        for (id, n) in [(24, 3), (0, 2), (25, 1)] {
            bag::add_item(&mut save, &order, 0, 10, id, n);
        }
        let held = [0, 24, 25].map(|id| bag::get_item_num(&save, 0, 10, id));
        assert_eq!(held, [2, 3, 0], "{v}: a row past the list is dropped as ever");
    }
}
