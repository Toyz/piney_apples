---
number: 688
title: The kept loop keyed by its keeper; BossEnv.cc required
date: 2026-12-20
area: audio, battle
files: crates/piney-audio/src/lib.rs, crates/piney-battle/examples/battle_probe/boss.rs, crates/piney-battle/examples/battle_probe/corbenik.rs, crates/piney-battle/examples/battle_probe/corbenik_b.rs, crates/piney-battle/examples/battle_probe/corbenik_c.rs, crates/piney-battle/examples/battle_probe/fidchell.rs, crates/piney-battle/examples/battle_probe/gorre.rs, crates/piney-battle/examples/battle_probe/innis.rs, crates/piney-battle/examples/battle_probe/kyvia.rs, crates/piney-battle/examples/battle_probe/macha.rs, crates/piney-battle/examples/battle_probe/magus.rs, crates/piney-battle/examples/battle_probe/tarvos.rs, crates/piney-battle/src/boss/corbenik/tests.rs, crates/piney-battle/src/boss/fidchell/tests.rs, crates/piney-battle/src/boss/gorre/tests.rs, crates/piney-battle/src/boss/innis.rs, crates/piney-battle/src/boss/kyvia/tests.rs, crates/piney-battle/src/boss/macha/tests.rs, crates/piney-battle/src/boss/magus.rs, crates/piney-battle/src/boss/magus/tests.rs, crates/piney-battle/src/boss/mod.rs, crates/piney-battle/src/boss/tarvos/tests.rs, crates/piney-game/src/lib.rs, crates/piney-game/src/mode/area.rs, crates/piney-game/src/mode/mod.rs, crates/piney-world/src/combat/boss.rs, crates/piney-world/src/combat/mod.rs
started: 2026-12-20T21:55:27-07:00
took: 23m
---

# 688. The kept loop keyed by its keeper; BossEnv.cc required

Two items from the clean-up's third section. piney-audio no longer knows about Magus, and a boss's Affect can no longer draw `ccRand` from a throwaway generator.

## The kept loop

`Audio` had one `kept_loop: AtomicI32`: the id from Magus's grow (`ccSeOn3DLoop(230, pos)`, kept at `ccBoss03` +0x5271c in MUT). The id is the sound driver's first free slot of `loopID[8]`, picked when the host routes the event after the game's frame. So the game side cannot hold the number itself unless it duplicates the driver's slot table. It is now a table, `kept_loops: Mutex<BTreeMap<usize, i32>>`, keyed by the keeper's character:
- `Out::SeLoop` and the two events `Event::SeLoopOn` / `SeLoopOff` carry `keeper`;
- `boss::Cx::se_loop(se, op)` fills it from `cx.me`;
- `kept_loop_on` / `kept_loop_off` take it, and an absent key reads as -1;
- `forget` removes the key, so the drain's 13 still keeps the id for a later grow's end, as before;
- `AudioState` saves the table (a state's layout is tied to its build anyway).

piney-audio's `lock` became generic, so the one poison-tolerant lock serves both mutexes.

## BossEnv.cc required

`BossEnv.cc` was `Option<&RefCell<Genrand>>`, and None drew from a fresh `Rand` that was then thrown away. Production passed None in three places:
- the spawn;
- the boss task's own context;
- the parts' queued affects. The `Some` copy was scoped to the boss's own `apply_queued`, and the parts' loop that follows got the None copy.

It is now `&RefCell<Genrand>`. combat/boss.rs takes `g.cc` into one cell for the spawn and for the whole boss frame:
- the boss's queued affects, then its parts', draw from it;
- the task's `Cx` borrows the same cell (`held`) for its frame;
- it goes back to `g.cc` on both exits.

A nested Affect inside the task would now panic on the double borrow instead of silently drawing elsewhere. None does today: the boss code reads `actx` only for the cameras and the volume. The eight boss test fixtures and the twelve battle_probe boss probes hold their `cc` in a cell the same way. The probes' "hits" copy (`cell` + `BossEnv { cc: Some(&cell), ..benv }`) goes, because the one cell already is the fight's.

No part's affect draws `ccRand` in the tested paths. Every boss harness matches the captures as before, so the parts' earlier None was latent rather than visible.

## Checks

- Clippy clean on audio, battle, world and game (all targets).
- Unit tests pass: audio; battle 163; world 140; piney-game's magus tests (4, including `magus_flashes_and_its_grows_loop`).
- Harnesses pass:
  - test_battle_magus_rs, test_battle_innis_rs and test_battle_kyvia_rs on MUT;
  - test_battle_fidchell_rs, test_battle_gorre_rs and test_battle_boss_rs on OUT;
  - test_battle_tarvos_rs, test_battle_macha_rs, test_battle_corbenik_rs, test_battle_corbenik_b_rs and test_battle_corbenik_c_rs on QUA.

The item's third part, the `RefCell<&mut W>` in party motion and kite, is the next entry.

**Still unknown:** nothing.
