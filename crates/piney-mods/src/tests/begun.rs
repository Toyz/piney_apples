//! A mod begun for someone, and the names for their editor.

use super::*;
use crate::names;

/// Both languages' first script does what it says, and a second mod of the
/// name has a folder and a rule of its own.
#[test]
fn a_mod_is_begun() {
    let f = Folder::new();
    let begun = [Language::Lua, Language::Rhai].map(|l| begin(&f.0, " A \"first\" try! ", l).unwrap());
    let folders = begun.each_ref().map(|d| d.strip_prefix(&f.0).unwrap().to_str().unwrap());
    assert_eq!(folders, ["a-first-try", "a-first-try-2"]);
    let others = [begin(&f.0, "Old worlds", Language::Lua), begin(&f.0, "...", Language::Lua)];
    let mods = f.sound();
    assert_eq!(mods[0].name, "A \"first\" try!");
    let rules: Vec<_> = mods.iter().flat_map(|m| &m.rules).map(|r| r.id).collect();
    assert_eq!(rules, ["a_first_try", "a_first_try_2", "my_mod", "old_worlds_2"], "{others:?}");
    let at = Place::Town { server: 0, town: 0 };
    let hook = Hook::Arrived(Arrived { at, from: None, hidden: Vec::new(), bag: Vec::new() });
    for id in ["a_first_try", "a_first_try_2"] {
        let mut b = book(id, &[]);
        told(&mut b, &hook);
        told(&mut b, &hook);
        let lines = [1, 2].map(|n| Note::Text(format!("Places so far: {n}")));
        assert_eq!((b.take_notes(), saved(&b, id)), (lines.to_vec(), json!(2)), "{id}");
    }
    // The player's own settings for the editor stay; the names are new.
    let (names, settings) = (begun[0].join(".names/piney.lua"), begun[0].join(".luarc.json"));
    std::fs::write(&names, "old").unwrap();
    std::fs::write(&settings, "{}").unwrap();
    write_names(&begun[0]).unwrap();
    assert_eq!(std::fs::read_to_string(&names).unwrap(), names::lua());
    assert_eq!(std::fs::read_to_string(&settings).unwrap(), "{}");
    assert!(!begun[1].join(".names").exists(), "Rhai has none");
}

/// The names are Lua, each function takes what the port's does, and every hook
/// is there with all that its `e` has, each of it told of on the page.
#[test]
fn the_names_are_the_games() {
    let names = names::lua();
    let lua = mlua::Lua::new();
    lua.load(&names).into_function().unwrap();
    let functions = names.lines().filter_map(|l| Some(l.strip_prefix("function ")?.split_once('(')?.0));
    for name in functions.filter(|f| f.contains('.')) {
        assert!(lua.load(format!("return {name}")).eval::<mlua::Function>().is_ok(), "Luau has no {name}");
    }
    let lines: Vec<&str> = names.lines().collect();
    let has = |line: &str| assert_eq!(lines.iter().filter(|l| **l == line).count(), 1, "{line}");
    let functions = FUNCTIONS.iter().map(|f| (f.name, f.takes));
    for (name, takes) in functions.chain(QUESTIONS.iter().map(|q| (q.name, q.takes))) {
        let start = format!("function {name}(");
        let found: Vec<_> = lines.iter().filter_map(|l| l.strip_prefix(&start)?.strip_suffix(") end")).collect();
        let given = found.iter().map(|g| g.split(", ").filter(|t| !t.is_empty()).count()).collect::<Vec<_>>();
        assert_eq!(given, [takes], "{name}: {found:?}");
    }
    let page = include_str!("../../../../docs/port/mods.md");
    for hook in HookKind::ALL {
        has(&format!("---@class (exact) {hook:?}"));
        has(&format!("{} = nil", hook.name()));
        let row = page.lines().find(|l| l.starts_with(&format!("| `{}` |", hook.name()))).unwrap();
        assert!(!hook.fields().is_empty(), "{hook:?}");
        for field in hook.fields() {
            assert!(row.contains(&format!("`{field}`")), "the page has no {field} of {hook:?}");
        }
    }
    assert_eq!(HookKind::Arrived.fields(), ["at", "from", "hidden", "bag"]);
}
