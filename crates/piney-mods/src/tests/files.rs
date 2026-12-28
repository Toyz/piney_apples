//! Mods of several files: scripts in parts, data of their own, one mod on
//! another, and a mod packed in one file.

use std::io::Write;

use zip::ZipWriter;
use zip::write::SimpleFileOptions;

use super::*;

const LIBRARY: &str = "api = 1\nid = \"library\"\nname = \"A library\"\n";

fn needing(id: &str, more: &str, ending: &str) -> String {
    format!(
        "api = 1\nname = \"{id}\"\n{more}\n[[rule]]\nid = \"{id}\"\nname = \"{id}\"\nabout = \"a test's\"\non = false\nscript = \"s.{ending}\"\n"
    )
}

/// What rule `id` keeps after the desktop is entered twice.
fn kept(id: &str) -> Value {
    let mut b = book(id, &[]);
    for _ in 0..2 {
        assert_eq!(told(&mut b, &entered()), [], "{id}");
    }
    saved(&b, id)
}

/// A script's parts are run anew each call, as it is itself; data is read
/// once and cannot be changed; a library's own files are its own.
#[test]
fn a_lua_script_in_parts() {
    let f = Folder::new();
    f.put("parts/mod.toml", &needing("parts", "needs = [\"library\"]", "lua"))
        .put(
            "parts/s.lua",
            "local count = require('lib/count')
             local more = require('@library/more')
             local FOES = read('data/foes.toml')
             function desktop_entered(e)
                 local again = require('lib/count.lua')
                 local ok = pcall(function() FOES.foe[1].name = 'x' end)
                 this.saved = { count.up(), again.up(), more.name,
                     FOES.foe[1].name, FOES.most, read('list.json')[2], read('note.txt'), tostring(ok) }
             end",
        )
        .put("parts/lib/count.lua", "local n = 0\nreturn { up = function() n += 1 return n end }")
        .put("parts/data/foes.toml", "most = 3\n[[foe]]\nname = \"Goblin\"\n")
        .put("parts/list.json", "[1, 2]")
        .put("parts/note.txt", "hello")
        .put("zlib/mod.toml", LIBRARY)
        .put("zlib/more.lua", "return { name = require('deep/name') .. read('deep/end.txt') }")
        .put("zlib/deep/name.lua", "return 'Aura'")
        .put("zlib/deep/end.txt", "!");
    let mods = f.sound();
    // The library is read first, though its folder's name comes last.
    assert_eq!(mods.iter().map(|m| m.id.as_str()).collect::<Vec<_>>(), ["library", "parts"]);
    assert_eq!(kept("parts"), json!([1, 2, "Aura!", "Goblin", 3, 2, "hello", "false"]));
}

#[test]
fn a_rhai_script_in_parts() {
    let f = Folder::new();
    f.put("rparts/mod.toml", &needing("rparts", "needs = [\"rlibrary\"]", "rhai"))
        .put(
            "rparts/s.rhai",
            "import \"lib/words\" as words;
             import \"@rlibrary/more\" as more;
             fn desktop_entered(e) {
                 let foes = read(\"data/foes.toml\");
                 foes.most += 1;
                 this.saved = [words::twice(4), words::MOST, more::name(), foes.foe[0].name, foes.most,
                     read(\"list.json\")[1]];
             }",
        )
        .put("rparts/lib/words.rhai", "export const MOST = 9;\nfn twice(n) { n * 2 }")
        .put("rparts/data/foes.toml", "most = 3\n[[foe]]\nname = \"Goblin\"\n")
        .put("rparts/list.json", "[1, 2]")
        .put("zrlib/mod.toml", &LIBRARY.replace("library", "rlibrary"))
        .put("zrlib/more.rhai", "import \"deep/name\" as deep;\nfn name() { deep::name() + read(\"deep/end.txt\") }")
        .put("zrlib/deep/name.rhai", "fn name() { \"Aura\" }")
        .put("zrlib/deep/end.txt", "!");
    f.sound();
    assert_eq!(kept("rparts"), json!([8, 9, "Aura!", "Goblin", 4, 2]));
}

/// What is wrong with a part is told with its own name and line, and the mod
/// is not loaded.
#[test]
fn a_part_with_a_slip_is_placed() {
    let said = |ending: &str, script: &str, part: &str| {
        let f = Folder::new();
        f.rule("slips", ending, script)
            .put(&format!("slips/part.{ending}"), part)
            .put("slips/bad.toml", "a = 1\nb =\n");
        f.fault()
    };
    let lua = |top: &str, part: &str| said("lua", &format!("{top}\nfunction desktop_entered(e) end"), part);
    assert!(lua("require('part')", "local x = 1\nx = = 2").contains("part.lua:2: "));
    assert!(lua("require('part')", "require('part')\nreturn 1").contains("part.lua requires itself"));
    assert!(lua("require('part')", "local x = 1").contains("part.lua gives nothing back"));
    assert!(lua("require('../part')", "").contains("the mod has no ../part"));
    assert!(lua("require('@other/part')", "").contains("other is not among what this mod needs"));
    assert!(lua("read('bad.toml')", "").contains("bad.toml:2: "));
}

/// The fault of each mod by its id, none for a sound one.
fn faults(f: &Folder) -> Vec<(String, Option<String>)> {
    all_of(&f.0, false).into_iter().map(|m| (m.id, m.fault.map(|e| e.to_string()))).collect()
}

#[test]
fn mods_come_after_what_they_need() {
    let f = Folder::new();
    let script = "function desktop_entered(e) end";
    let put = |id: &str, more: &str| {
        f.put(&format!("{id}/mod.toml"), &needing(id, more, "lua")).put(&format!("{id}/s.lua"), script);
    };
    put("ord_a", "after = [\"ord_c\", \"not_there\"]");
    put("ord_b", "needs = [\"not_there\"]");
    put("ord_c", "");
    put("ord_d", "after = [\"ord_e\"]");
    put("ord_e", "needs = [\"ord_d\"]");
    put("ord_f", "id = \"ord_c\"");
    let told = faults(&f);
    let ids: Vec<&str> = told.iter().map(|t| t.0.as_str()).collect();
    assert_eq!(ids, ["ord_b", "ord_c", "ord_c", "ord_a", "ord_d", "ord_e"]);
    let why = |i: usize| told[i].1.as_deref().unwrap_or("sound");
    assert_eq!(why(0), "it needs the mod not_there, which is not there or not loaded");
    assert_eq!((why(1), why(2), why(3)), ("sound", "another mod is called ord_c already", "sound"));
    assert!(why(4).contains("each want to come after the other") && why(5) == why(4));
}

/// A mod switched off is known by its name and nothing more, and one that
/// needs it says so.
#[test]
fn a_mod_is_switched_off() {
    let f = Folder::new();
    f.rule("off_one", "lua", "function desktop_entered(e) end")
        .put("off_two/mod.toml", &needing("off_two", "needs = [\"off_one\"]", "lua"))
        .put("off_two/s.lua", "function desktop_entered(e) end");
    switch(&f.0, "off_one", false).unwrap();
    let mods = all_of(&f.0, false);
    assert!(mods[0].off && mods[0].rules.is_empty() && mods[0].fault.is_none(), "{:?}", mods[0]);
    assert_eq!(mods[0].to_string(), "mod off_one is switched off");
    assert!(mods[1].fault.as_ref().unwrap().to_string().contains("off_one"));
    switch(&f.0, "off_one", true).unwrap();
    assert!(f.sound().iter().all(|m| m.rules.len() == 1));
}

/// A program that shows the mods has the rules of one that is off, after all
/// the others' and without its script; an id another has is that one's.
#[test]
fn a_mod_that_is_off_is_shown() {
    let f = Folder::new();
    let script = "function desktop_entered(e) end";
    f.rule("shown_a", "lua", "not a script").rule("shown_b", "lua", script).rule("shown_c", "lua", "");
    f.put("shown_c/mod.toml", &needing("shown_b", "id = \"shown_c\"", "lua"));
    for id in ["shown_a", "shown_c"] {
        switch(&f.0, id, false).unwrap();
    }
    let mods = all_of(&f.0, true);
    let rules = |at: usize| mods[at].rules.iter().map(|r| r.id).collect::<Vec<_>>();
    assert_eq!([rules(0), rules(1), rules(2)], [vec!["shown_a"], vec!["shown_b"], vec![]]);
    assert!(mods.iter().all(|m| m.fault.is_none()) && mods[0].off && mods[0].rules[0].hooks.is_empty());
}

/// A mod put into the folder is on, unless it says that it is not.
#[test]
fn a_mod_of_the_folder_is_on() {
    let f = Folder::new();
    f.rule("on_off", "lua", "function desktop_entered(e) end");
    let off = std::fs::read_to_string(f.0.join("on_off/mod.toml")).unwrap();
    let unsaid = off.replace("on_off", "on_unsaid").replace("on = false\n", "");
    // On in the books of the tests beside this one too, so it waits for what
    // none of them has happen.
    f.put("on_unsaid/mod.toml", &unsaid).put("on_unsaid/s.lua", "function story_ended(e) end");
    let on: Vec<_> = f.sound().iter().map(|m| (m.rules[0].id, m.rules[0].on_by_default)).collect();
    assert_eq!(on, [("on_off", false), ("on_unsaid", true)]);
}

fn pack(f: &Folder, name: &str, files: &[(&str, &str)]) {
    let mut zip = ZipWriter::new(std::fs::File::create(f.0.join(name)).unwrap());
    for (file, text) in files {
        zip.start_file(*file, SimpleFileOptions::default()).unwrap();
        zip.write_all(text.as_bytes()).unwrap();
    }
    zip.finish().unwrap();
}

/// A zip of a mod's folder is that mod. Nothing of it lands outside, another
/// zip by its name takes its place, and with the zip its files go.
#[test]
fn a_mod_in_one_file() {
    let f = Folder::new();
    let script = "function desktop_entered(e) this.saved = read('n.toml').n end";
    let manifest = needing("packed_one", "", "lua");
    let with = |n: &str| {
        let files = [
            ("packed-one-main/mod.toml", manifest.as_str()),
            ("packed-one-main/s.lua", script),
            ("packed-one-main/n.toml", n),
            ("packed-one-main/textures/readme.txt", "none"),
            ("readme.md", "not the mod's"),
            ("packed-one-main/../../outside.txt", "no"),
        ];
        pack(&f, "packed.zip", &files);
    };
    with("n = 1");
    let mods = f.sound();
    let own = f.0.join(".unpacked/packed");
    assert_eq!((mods[0].folder.as_str(), mods[0].textures.as_ref()), ("packed", Some(&own.join("textures"))));
    assert_eq!(kept("packed_one"), json!(1));
    assert!(!f.0.join("outside.txt").exists() && !f.0.join(".unpacked/outside.txt").exists());
    // As it was: left alone. A file of the player's own would stay.
    std::fs::write(own.join("mark"), "").unwrap();
    assert!(packed::unpacked(&f.0, &["packed.zip".into()])[0].1.is_ok() && own.join("mark").exists());
    with("n = 22");
    assert!(packed::unpacked(&f.0, &["packed.zip".into()])[0].1.is_ok() && !own.join("mark").exists());
    assert_eq!(std::fs::read_to_string(own.join("n.toml")).unwrap(), "n = 22");
    std::fs::remove_file(f.0.join("packed.zip")).unwrap();
    assert!(all_of(&f.0, false).is_empty() && !own.exists());
    std::fs::write(f.0.join("broken.zip"), "not a zip").unwrap();
    assert!(f.fault().starts_with("it cannot be unpacked: "));
}
