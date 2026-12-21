---
number: 683
title: session.rs split: the tests out with one stick_toward, the production by concern, ModeEnv and Stage::leave
date: 2026-12-20
area: build, engine, test
files: crates/piney-game/src/session.rs, crates/piney-game/src/session/transition.rs, crates/piney-game/src/session/loading.rs, crates/piney-game/src/session/title.rs, crates/piney-game/src/session/console.rs, crates/piney-game/src/session/settings.rs, crates/piney-game/src/session/state.rs, crates/piney-game/src/session/tests/mod.rs, crates/piney-game/src/session/tests/area15.rs
started: 2026-12-20T18:57:08-07:00
took: 17m
---

# 683. session.rs split: the tests out with one stick_toward, the production by concern, ModeEnv and Stage::leave

`crates/piney-game/src/session.rs` was 9711 lines: about 2100 of production code, then the inline `mod tests` and `mod area15`. The test files under `session/tests/` were already hung off that inline module. It is now 785 lines, and each concern has its own file under `session/`. Nothing changed in behaviour: piney-game's 428 tests pass, and clippy on the whole workspace is clean.

| file | lines | what |
| --- | --- | --- |
| `session.rs` | 785 | `Session`, `Stage`, `ModeEnv`, `Change`, `log_in`, the events, `frame`, the `Mode` impl |
| `session/loading.rs` | 182 | power-on, the launcher's starts, `resume`, entering The World and the desktop, `ccLoadDisp` |
| `session/transition.rs` | 328 | `change_request`, the change of scene, `goes_to`, `change_mode`, `Stage::leave`, `Left` |
| `session/title.rs` | 115 | the `Title` stage, its boot and sound, `ccThMother`'s pause and its font |
| `session/console.rs` | 286 | the console's commands, `items_answer` |
| `session/settings.rs` | 59 | the options kept across the parts, the rules handed to the stage's saves |
| `session/state.rs` | 388 | `SessionState`, `SessionView`, `view`, `restore` |
| `session/tests/mod.rs` | 7015 | the shared harness and the tests that were inline |
| `session/tests/area15.rs` | 566 | area 15's runs, which other tests drive (`start`, `hold`, `disc`) |

The plan's other points:

- **One harness.** `stick_toward`, the left stick pushed so Kite walks a heading under a given camera, had six copies. Five were in `dun_loireag`, `event11`, `gate_hack`, `revive` and `skeith`, and the sixth was in the inline tests. Only the starting best value differed between them (`Raw::default()` or `still(NONE)`), and that is always beaten by the first of the 64 directions. One copy in `tests/mod.rs` now serves all of them.
- **`ChangeRequest` enum.** It already existed as `Change`, through `Session::change_request` ([[667]]).
- **`ModeEnv`.** What every mode is set up with: the disc, its archive and volume, whether the scripts run, the card's folder and the name entry. It used to be six loose `Session` fields that the four call sites spelled out again in each `DesktopMode::enter`, `TopPageMode::enter` and `AreaMode::enter`. Those calls are now `env.desktop(state, vm)`, `env.top_page(..)` and `env.area(..)`. The save state's view still reads the volume, the scripts flag and the name entry from it.
- **`Stage::leave`.** `Session::leave_stage` became a method on `Stage`. It takes The World's leaving as a closure, because leaving a scene uses the session's carry.

Moved methods are `pub(super)`, so the session and its tests still reach them. `area15`'s users now name it `crate::session::tests::area15`. The clock was started about 40 minutes into the work, so `took:` undercounts.

**Still unknown:** nothing.
