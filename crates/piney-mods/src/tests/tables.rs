//! A mod's changes to the game's tables: read from its folder, and asked
//! after by a script.

use piney_data::edits::Edit;
use piney_data::store::seen;
use piney_data::tables::NAMES;

use super::*;

const PLAIN: &str = "api = 1\nname = \"Prices\"\n";

/// The mods' changes for `v`, in the mods' order.
fn changes(mods: &[Mod], v: Volume) -> Edit {
    let mut edit = Edit::default();
    mods.iter().for_each(|m| m.tables.put(v, &m.folder, &mut edit));
    edit
}

/// A mod may be nothing but its tables; a file in a disc's folder is that
/// disc's alone, one in a region's for that region's discs.
#[test]
fn tables_alone_are_a_mod() {
    let f = Folder::new();
    f.put("prices/mod.toml", PLAIN).put("prices/tables/infection/a.toml", "[battle.item_r.0]\nprice = 1\n");
    f.put("prices/tables/japan/a.toml", "[battle.item_r.0]\nprice = 2\n");
    let mods = f.sound();
    assert_eq!(mods[0].to_string(), "mod prices: Prices, tables");
    for v in Volume::PLAYED {
        assert_eq!(changes(&mods, v).is_empty(), !v.japan() && v != Volume::Inf, "{v}");
    }
}

/// The example names every town the gate lists, on every disc: the signs stay,
/// and "Server" is on no row.
#[test]
fn the_gate_names_the_towns() {
    examples();
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mods/town-names/tables");
    let tables = Tables::read(&dir).unwrap();
    for v in Volume::PLAYED.into_iter().filter(|v| has_tables(*v)) {
        let own = piney_data::tables::fieldui::of(v);
        let mut edit = Edit::default();
        tables.put(v, "town-names", &mut edit);
        // No other test asks for the menus' words with the changes.
        piney_data::edits::use_edits(v, edit);
        let changed = seen(v, "fieldui", true).unwrap().unwrap();
        piney_data::edits::use_edits(v, Edit::default());
        for (i, (was, sign)) in own.gt_town_str.iter().zip(own.server_str).enumerate() {
            let row = changed.at("gt_town_str").and_then(|rows| rows.at(&i.to_string())).unwrap();
            let piney_data::edits::Node::Text(row) = row else { panic!("{v}: {row:?}") };
            assert!(row.contains(sign) && row != was, "{v}: {row}");
            assert!(!row.contains(v.region().pick("Server", "サーバー")), "{v}: {row}");
        }
    }
}

/// What is wrong with a file is told as the mod is loaded.
#[test]
fn a_slip_in_a_table_is_told() {
    let slips = [
        ("a.toml", "[battle.item_r.0]\nprice = \n", "tables/a.toml:2: "),
        (
            "a.toml",
            "[battles.item_r.0]\nprice = 1\n",
            "tables/a.toml: there is no table battles; there are area, battle",
        ),
        ("a.toml", "[battle]\nexp_calc = [1, 2, 2020-01-01]\n", "tables/a.toml: battle.exp_calc.2 is a date"),
        (
            "infektion/a.toml",
            "",
            "tables/infektion: a folder in tables is a region's or a disc's: america, japan, infection, mutation",
        ),
        ("infection/more/a.toml", "", "tables/infection/more: a folder in tables is a region's or a disc's"),
    ];
    for (file, text, why) in slips {
        let f = Folder::new();
        f.put("prices/mod.toml", PLAIN).put(&format!("prices/tables/{file}"), text);
        let told = f.fault();
        assert!(told.starts_with(why), "{file}: {told}");
    }
}

/// Every table a file may name is one a script can ask for, and a place that
/// is not there is nothing in both languages.
#[test]
fn a_script_asks_for_a_table() {
    let v = Volume::Qua;
    if !has_tables(v) {
        eprintln!("skipped: no tables");
        return;
    }
    assert!(NAMES.iter().all(|n| seen(v, n, true).is_some()));
    let f = Folder::new();
    f.rule(
        "table_lua",
        "lua",
        "function desktop_entered(e)
            local drink = game_table('battle.item_r.0')
            this.saved = { drink.name, drink.price, #game_table('battle.item_r'), game_table('combat.tsp'),
                game_table('battle.item_r.0.str')[1], tostring(game_table('battle.item_r.999')), tostring(game_table('nothing')) }
        end",
    )
    .rule(
        "table_rhai",
        "rhai",
        "fn desktop_entered(e) {
            let drink = game_table(\"battle.item_r.0\");
            let none = |v| if v == () { \"nil\" } else { \"something\" };
            this.saved = [drink.name, drink.price, game_table(\"battle.item_r\").len(), game_table(\"combat.tsp\"),
                game_table(\"battle.item_r.0.str\")[0], none.call(game_table(\"battle.item_r.999\")), none.call(game_table(\"nothing\"))];
        }",
    )
    .rule("table_whole", "lua", "function desktop_entered(e) this.saved = { #game_table('battle') } end")
    .sound();
    for id in ["table_lua", "table_rhai"] {
        let mut b = book(id, &[]);
        b.hook(v, &entered(), &mut SaveData::new());
        assert_eq!(saved(&b, id), json!(["Health Drink", 100, 24, 3.1, "Restore 150 HP.", "nil", "nil"]), "{id}");
    }
    let mut b = book("table_whole", &[]);
    b.hook(v, &entered(), &mut SaveData::new());
    assert_eq!(saved(&b, "table_whole"), Value::Null, "too much at once is a fault");
}

/// A `*` in a place is every row: a list of what is past it in each.
#[test]
fn a_star_is_every_row() {
    if !has_tables(Volume::Inf) {
        eprintln!("skipped: no tables");
        return;
    }
    let table = QUESTIONS.iter().find(|q| q.name == "game_table").unwrap();
    let ask = |place: &str| table.ask(Some(&known()), vec![json!(place)]).unwrap();
    let (names, help) = (ask("battle.item_r.*.name"), ask("battle.item_r.*.str.*"));
    let rows = names.as_array().unwrap().len();
    assert!(rows > 20 && help.as_array().unwrap().len() == rows);
    for i in 0..rows {
        assert_eq!(names[i], ask(&format!("battle.item_r.{i}.name")));
        assert_eq!(help[i], ask(&format!("battle.item_r.{i}.str")));
    }
    assert_eq!(ask("battle.item_r.0.name.*"), Value::Null, "a text has no rows");
}

/// The example's foes are tougher on every disc, less so on Quarantine.
#[test]
fn the_examples_foes_are_tougher() {
    examples();
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mods/tougher-foes/tables");
    let tables = Tables::read(&dir).unwrap();
    for v in Volume::PLAYED.into_iter().filter(|v| has_tables(*v)) {
        let own = piney_data::tables::battle::of(v).enemies;
        let mut edit = Edit::default();
        tables.put(v, "tougher-foes", &mut edit);
        // No other test asks for the foes with the changes.
        piney_data::edits::use_edits(v, edit);
        let changed = seen(v, "battle", true).unwrap().unwrap();
        piney_data::edits::use_edits(v, Edit::default());
        let by = if matches!(v, Volume::Qua | Volume::QuaJp) { 1.25 } else { 1.5 };
        for (i, foe) in own.iter().enumerate() {
            let hp = ["enemies", &i.to_string(), "param", "max_hp"].iter().fold(&changed, |n, k| n.at(k).unwrap());
            assert_eq!(
                *hp,
                piney_data::edits::Node::Whole(
                    ((f64::from(foe.param.max_hp) * by).round() as i64).min(i16::MAX.into())
                ),
                "{v} {i}"
            );
        }
    }
}
