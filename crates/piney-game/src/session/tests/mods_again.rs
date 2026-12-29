//! Not the game's: the mods' scripts read again in play, by the console's
//! `mods reload` (docs/port/mods.md, "Trying one out"). In a run of its own: a
//! run has one mods folder.

use std::path::Path;

use piney_rules::Air;

use super::added_rows::alone;
use super::no_cheese as nc;
use super::quick_slots::{plays, until};
use super::ride::new_game_in_field;
use super::town06::down;
use super::*;

const MANIFEST: &str = "api = 1\nname = \"Dusk\"\n";
const RULE: &str = "[[rule]]\nid = \"dusk\"\nname = \"Dusk\"\nabout = \"a test's\"\nscript = \"dusk.lua\"\n";

fn put(dir: &Path, manifest: &str, script: &str) {
    std::fs::write(dir.join("dusk/mod.toml"), manifest).unwrap();
    std::fs::write(dir.join("dusk/dusk.lua"), script).unwrap();
}

#[test]
#[ignore = "run by `a_mod_is_read_again_in_play`"]
fn in_play() {
    let dir = std::env::temp_dir().join(format!("piney-again-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("dusk")).unwrap();
    let whole = [MANIFEST, RULE].concat();
    let dusk = |light: i32| format!("function screen_drawn(e) air({{ light = {{ {light}, 0, 0 }} }}) end");
    put(&dir, &whole, &dusk(100));
    let mods = piney_mods::load(&dir);
    assert!(mods.len() == 1 && mods[0].fault.is_none(), "{:?}", mods[0].fault);
    let Some((mut s, _)) = new_game_in_field("infection") else { return };
    let mut pad = Pad::default();
    until(&mut s, &mut pad, "not in play", plays);
    let mut after = |manifest: &str, script: &str| {
        put(&dir, manifest, script);
        let said = s.console("mods reload");
        down(&mut s, &mut pad, Buttons::NONE, 3);
        (said, nc::world(&s).state().rules.air().light)
    };
    let red = |light| Some([light, 0, 0]);
    let mut expect = |manifest: &str, script: &str, said: &str, light| {
        assert_eq!(after(manifest, script), (said.into(), light));
    };
    expect(&whole, &dusk(100), "no mod's scripts have changed", red(100));
    expect(&whole, &dusk(200), "1 mod read again", red(200));
    expect(&whole, "function screen_drawn(e", "1 mod with a fault", red(200));
    expect(&whole, &dusk(50), "1 mod read again", red(50));
    // The rule taken out of the mod: what it had asked for goes with it.
    expect(MANIFEST, &dusk(50), "1 mod read again", Air::default().light);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_mod_is_read_again_in_play() {
    alone(concat!(module_path!(), "::in_play"));
}
