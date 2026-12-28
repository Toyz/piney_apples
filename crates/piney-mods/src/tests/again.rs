//! Mods read again while the game runs, and what a script prints.

use std::time::{Duration, Instant};

use super::*;
use crate::again::InUse;

const NOTHING: Again = Again { read: 0, faults: 0 };
const ONE: Again = Again { read: 1, faults: 0 };
const FAULT: Again = Again { read: 0, faults: 1 };

/// The lines rule `book` has on writes as the desktop is entered.
fn notes(book: &mut Book) -> Vec<String> {
    assert_eq!(told(book, &entered()), []);
    let text = |n| match n {
        Note::Text(text) => text,
        n => panic!("{n:?}"),
    };
    book.take_notes().into_iter().map(text).collect()
}

/// A script that counts its calls and writes `word` with the count.
fn counts(ending: &str, word: &str) -> String {
    match ending {
        "lua" => {
            format!("function desktop_entered(e) this.saved = (this.saved or 0) + 1 note('{word} ' .. this.saved) end")
        }
        _ => format!(
            "fn desktop_entered(e) {{ if this.saved == () {{ this.saved = 0; }} this.saved += 1; note(`{word} ${{this.saved}}`); }}"
        ),
    }
}

/// The new script does the rule's work from the next hook on, with what the
/// rule remembered; one with a fault leaves the old in its place.
#[test]
fn a_script_is_read_again() {
    for (id, ending) in [("again_lua", "lua"), ("again_rhai", "rhai")] {
        let f = Folder::new();
        let file = format!("{id}/s.{ending}");
        f.rule(id, ending, &counts(ending, "one"));
        let mut in_use = InUse::of(&f.sound());
        let mut b = book(id, &[]);
        assert_eq!(notes(&mut b), ["one 1"], "{id}");
        assert_eq!(in_use.read(&f.0), NOTHING, "{id}: as it was");
        f.put(&file, &counts(ending, "two"));
        assert_eq!(in_use.read(&f.0), ONE, "{id}");
        assert_eq!(notes(&mut b), ["two 2"], "{id}");
        f.put(&file, "this is no script");
        assert_eq!(in_use.read(&f.0), FAULT, "{id}");
        assert_eq!(notes(&mut b), ["two 3"], "{id}: the one before");
        assert_eq!(in_use.read(&f.0), FAULT, "{id}: said again");
        f.put(&file, &counts(ending, "two"));
        assert_eq!(in_use.read(&f.0), NOTHING, "{id}: as it is in use");
    }
}

/// A mod whose script had a fault as the game began is there once it has
/// none; a rule the manifest no longer has is gone, and a new one is there.
#[test]
fn a_mods_rules_come_and_go() {
    let f = Folder::new();
    f.rule("again_late", "lua", "function desktop_entered(");
    let mods = all_of(&f.0, false);
    assert!(mods[0].fault.is_some() && piney_rules::find("again_late").is_none());
    let mut in_use = InUse::of(&mods);
    f.put("again_late/s.lua", &counts("lua", "late"));
    assert_eq!(in_use.read(&f.0), ONE);
    assert_eq!(notes(&mut book("again_late", &[])), ["late 1"]);
    let manifest = std::fs::read_to_string(f.0.join("again_late/mod.toml")).unwrap();
    f.put("again_late/mod.toml", &manifest.replace("id = \"again_late\"", "id = \"again_later\""));
    assert_eq!(in_use.read(&f.0), ONE);
    assert!(piney_rules::find("again_late").is_none() && piney_rules::find("again_later").is_some());
    // An id of another's is refused, and nothing is lost.
    f.put("again_late/mod.toml", &manifest.replace("id = \"again_late\"", "id = \"old_worlds\""));
    assert_eq!(in_use.read(&f.0), FAULT);
    assert!(piney_rules::find("again_later").is_some());
}

/// A mod is read again when one it needs has changed; when that has a fault,
/// both stay as they were.
#[test]
fn what_needs_a_changed_mod_is_read_too() {
    let f = Folder::new();
    let part = |word: &str| format!("return {{ word = '{word}' }}");
    f.put("again-parts/mod.toml", "api = 1\nname = \"parts\"\n").put("again-parts/word.lua", &part("one"));
    f.rule(
        "again_user",
        "lua",
        "local part = require('@again-parts/word') function desktop_entered(e) note(part.word) end",
    );
    let manifest = std::fs::read_to_string(f.0.join("again_user/mod.toml")).unwrap();
    f.put("again_user/mod.toml", &manifest.replacen("api = 1\n", "api = 1\nneeds = [\"again-parts\"]\n", 1));
    let mut in_use = InUse::of(&f.sound());
    let mut b = book("again_user", &[]);
    assert_eq!(notes(&mut b), ["one"]);
    f.put("again-parts/word.lua", &part("two"));
    assert_eq!(in_use.read(&f.0), Again { read: 2, faults: 0 });
    assert_eq!(notes(&mut b), ["two"]);
    f.put("again-parts/mod.toml", "api = 1\nnaem = \"parts\"\n").put("again-parts/word.lua", &part("three"));
    assert_eq!(in_use.read(&f.0), FAULT);
    assert_eq!(notes(&mut b), ["two"]);
}

/// A file saved is told of once; one of the game's pictures is none of it.
#[test]
fn a_saved_file_is_seen() {
    let f = Folder::new();
    f.rule("again_seen", "lua", &counts("lua", "one"));
    let watch = Watch::of(&f.0, Duration::from_millis(10)).unwrap();
    let seen = |most: Duration| {
        let start = Instant::now();
        while start.elapsed() < most {
            if watch.changed() {
                return true;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        false
    };
    f.put("again_seen/textures/a.toml", "").put("again_seen/.a.lua", "");
    assert!(!seen(Duration::from_millis(200)), "nothing a script may use");
    f.put("again_seen/s.lua", &counts("lua", "twenty"));
    assert!(seen(Duration::from_secs(20)), "the script");
    assert!(!seen(Duration::from_millis(200)), "once");
    f.put("again_seen/lib/a.lua", "return 1");
    assert!(seen(Duration::from_secs(20)), "a new file");
}

/// A table is printed with what is in it, in one order.
#[test]
fn a_table_is_printed_whole() {
    let lua = mlua::Lua::new();
    let written = |code: &str| {
        let mut out = String::new();
        crate::lua::written(&lua.load(code).eval().unwrap(), 0, &mut out).unwrap();
        out
    };
    let as_written = [
        "{ 1, 2, 3 }",
        "{ a = 1, b = { \"x\", \"y\" }, c = true }",
        "{ 7, 8, name = \"list\" }",
        "{}",
        "{ { row = 1 }, { row = 2 } }",
        "nil",
        "\"two\\nlines\"",
        "0.5",
    ];
    for code in as_written {
        assert_eq!(written(&format!("return {code}")), code);
    }
    assert_eq!(written("return { [1.5] = 2, z = 1 }"), "{ [1.5] = 2, z = 1 }");
    let round = written("local t = { n = 1 } t.t = t return t");
    assert!(round.starts_with("{ n = 1, t = { n = 1, t = ") && round.contains("{ ... }"), "{round}");
    let long = written("local t = {} for i = 1, 100000 do t[i] = i end return t");
    assert!(long.len() < 3000, "it ends where a line does: {}", long.len());
}

/// Both languages have `print` and `warn`, for anything.
#[test]
fn anything_can_be_printed() {
    let f = Folder::new();
    f.rule(
        "again_says_lua",
        "lua",
        "function desktop_entered(e) print('a', 1, { e = e }, nil) warn({ 1 }) print() this.saved = 1 end",
    );
    f.rule(
        "again_says_rhai",
        "rhai",
        "fn desktop_entered(e) { print(#{ e: e }); warn([1]); warn(\"a\"); debug(1); this.saved = 1; }",
    );
    f.sound();
    for id in ["again_says_lua", "again_says_rhai"] {
        let mut b = book(id, &[]);
        assert_eq!(notes(&mut b), [""; 0]);
        assert_eq!(saved(&b, id), json!(1), "{id}: it went well");
    }
}
