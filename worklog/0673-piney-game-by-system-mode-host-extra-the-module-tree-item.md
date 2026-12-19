---
number: 673
title: piney-game by system: mode, host, extra; the module-tree item closed
date: 2026-12-19
area: engine, build, test
files: crates/piney-game/src/lib.rs, crates/piney-game/src/mode/mod.rs, crates/piney-game/src/host/mod.rs, crates/piney-game/src/extra/mod.rs
started: 2026-12-19T16:17:08-07:00
took: 8m
---

# 673. piney-game by system: mode, host, extra; the module-tree item closed

piney-game's root went from 30 modules (six with folders of their own) to five: `session`, `settings` and three folders. That closes the clean-up's module-tree item, after [[669]], [[670]], [[671]] and [[672]].

## The tree

`git mv`, so every file keeps its history:

| folder | what | modules |
| --- | --- | --- |
| `mode/` | what `ccThMother` runs, one at a time | `mod.rs` (was mode.rs: `Mode`, `Event`, `SceneTo`), `desktop` (with its openings), `toppage`, `world` (mode 5 and what every scene shares), `area` (mode 6, with its ride), `gameover`; the port's `launcher`, `loose` and `start` |
| `host/` | what the ported crates ask of the run-time | `ev_host`, `field_host`, `story`, `piros` (its fixture moved beside it, for `include_str!`), `fx` (with ambient and sprites), `stream`, `movie`, `loaddisp` |
| `extra/` | not the game's: what the port adds | `console`, `padlog`, `states` (with file and tests), `rewind`, `fast`, `catch_up`, `dvd`, `fullscreen`, `quit`, `logging`, `webp` |

`session` stays at the root, beside the `pub` `settings`, the only module other crates use. The modules are private to the crate, so only its own `crate::` paths, brace groups included, were rewritten (86 files with the docs' paths). lib.rs, the crate root, had named its children bare. It now imports `crate::mode::{area, desktop, launcher, loose, start, world}` and the eleven `extra` modules by name, and keeps the short paths it had. That includes a struct update's `..rewind::Config::of(&run)`, which a path rewrite skipping `.`-preceded names had missed. The nested folders' `super::` paths (area/ride.rs, desktop/openings.rs, fx/ambient.rs, states/file.rs) still point at their own parents. `env!("CARGO_MANIFEST_DIR")` paths are the crate's, not the file's, so they still hold.

## The modes

The modes were already a `Mode` trait, each with its own impl: `DesktopMode`, `TopPageMode`, `AreaMode`, `LauncherMode`, `LooseMode`, `TestCard`, and `Session` over them. What still dispatches by hand is the session's `Stage` enum (Title, Desktop, TopPage, Area, Gone; 279 `Stage::` mentions in session.rs). That is the clean-up's `session.rs` item (`Stage::leave`, a `ModeEnv`; its `ChangeRequest` path landed in [[667]]), not this one, and stays there.

## Checks

- `cargo clippy --workspace --all-targets` is clean.
- `cargo doc -p piney-game --document-private-items` has no broken link to a moved path. The four it lists were there before.
- `cargo test -p piney-game --lib` over the moved modules (`extra::`, `host::`, `mode::`): 80 pass, 10 ignored as before. One failed first: `extra::console::tests::tab_completes_the_arguments` completes a disk path to its own file (`src/conso` to `src/console.rs`, cargo running tests in the crate's folder). It now asks for `src/extra/conso`. The session's own tests were not run: session.rs moved nothing but its `crate::` paths, which the build checks.

**Still unknown:** nothing
