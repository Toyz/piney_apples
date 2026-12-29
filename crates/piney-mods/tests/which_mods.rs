//! Which mods there are, as a script is told: a program of its own, for the
//! mods folder is read once in a run.

use piney_data::save::SaveData;
use piney_data::volume::Volume;
use piney_rules::hook::DesktopEntered;
use piney_rules::{Book, Config, Hook};
use serde_json::{Value, json};

const RULE: &str = "[[rule]]\nid = \"looks\"\nname = \"Looks\"\nabout = \"a test's\"\nscript = \"s.lua\"\n";

#[test]
fn a_script_is_told_which_mods_there_are() {
    let dir = std::env::temp_dir().join(format!("piney-mods-which-{}", std::process::id()));
    let put = |file: &str, text: &str| {
        let file = dir.join(file);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, text).unwrap();
    };
    put("a/mod.toml", &format!("api = 1\nid = \"looker\"\nname = \"One that looks\"\nversion = \"1.2\"\n{RULE}"));
    put("a/s.lua", "function desktop_entered(e) this.saved = mods() end");
    put("broken/mod.toml", "api = 1\nname = \"Broken\"\nneeds = [\"nothing\"]\n");
    put("broken/x.lua", "return 1");
    put("off/mod.toml", "api = 1\nname = \"Off\"\n");
    put("off/x.lua", "return 1");
    piney_mods::switch(&dir, "off", false).unwrap();
    piney_mods::load(&dir);
    piney_mods::load_shipped();

    let (mut book, mut config) = (Book::default(), Config::none_on());
    config.apply_line("rule looks on").unwrap();
    book.configure(&config);
    let mut told = || -> Value {
        let entered = Hook::DesktopEntered(DesktopEntered { first: true, areas: 0, ended: false });
        assert_eq!(book.hook(Volume::Inf, &entered, &mut SaveData::new()), []);
        book.state("looks").unwrap().saved()
    };
    let mods = told();
    let ids: std::collections::BTreeSet<_> = mods.as_object().unwrap().keys().map(String::as_str).collect();
    assert_eq!(ids, ["cheats", "cutscene-models", "lia-fail", "looker"].into(), "those in use and no other");
    assert_eq!(mods["looker"], json!({ "name": "One that looks", "version": "1.2", "rules": ["looks"] }));
    assert_eq!(mods["cheats"]["rules"], json!(["cheats"]));

    // One that is read again is told of as it is now.
    put("a/mod.toml", &format!("api = 1\nid = \"looker\"\nname = \"One that sees\"\nversion = \"1.3\"\n{RULE}"));
    put("late/mod.toml", "api = 1\nname = \"Late\"\n");
    put("late/x.lua", "return 1");
    assert_eq!(piney_mods::reload().read, 2);
    let mods = told();
    assert_eq!((&mods["looker"]["name"], &mods["looker"]["version"]), (&json!("One that sees"), &json!("1.3")));
    assert_eq!(mods["late"], json!({ "name": "Late", "version": "", "rules": [] }));
    std::fs::remove_dir_all(&dir).unwrap();
}
