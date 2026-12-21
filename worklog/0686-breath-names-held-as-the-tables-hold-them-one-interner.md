---
number: 686
title: Breath names held as the tables hold them; one interner
date: 2026-12-20
area: battle, build
files: crates/piney-battle/src/enemy/blocks.rs, crates/piney-battle/src/enemy/breath.rs, crates/piney-data/src/keyed.rs, crates/piney-world/src/combat/breath.rs, crates/piney-world/src/systems/sparks.rs, plans/rust-cleanup.md
started: 2026-12-20T20:59:09-07:00
took: 30m
---

# 686. Breath names held as the tables hold them; one interner

The enemies' breath no longer keeps its own leaking interner. `BrInfo` copied the table row's names (`EnemyBrInfo`'s `obj_name`, `eff_name` and `clt_name`, already `&'static str` in the generated tables) into three `String`s, and `combat/breath.rs` turned them back into `&'static str` on every `BreathCtrl` through a private `thread_local!` map that leaked one box per distinct name. `BrInfo` now holds the names as they are (`keyed::Name`, and the palette as `Option<Name>` in place of "" for none), so the flames take them with no copy and no lookup. `BrInfo` became `Copy`.

The one name not in a table is the enemy's scene file stem, which `EffSprite` needs as a `&'static str`. It goes through `piney_data::keyed::intern`, the run's one interner (each distinct name kept once, as a state's names and the dungeon's palette twins are). `intern` now takes `&str` and allocates only for a name it has not kept.

The plan item also asked for `Rc<str>` sprite names and one `EffSprite` and `EffCache` for the four sprite types. The second part was already true: `crate::sprite::EffSprite` is the one sprite request (towns, story maps, fields, dungeons, symbols and breaths), and piney-game's `fx::sprites` keeps one `ccEff` per file, name and state. `Rc<str>` was not taken. `EffSprite` is `Copy` and its names are `keyed::Name`, which states read back through the same interner, so an `Rc` would add a second way to hold a name.

Checks: clippy on the workspace; unit tests for piney-data, piney-battle, piney-world and piney-game; test_enemy_breath_rs on INF and MUT, test_battle_frame_rs and test_dungeon_rt on INF.

**Still unknown:** nothing.
