---
number: 674
title: One cc maths module: piney_data::cc, and the wrap order does not matter
date: 2026-12-19
area: engine, battle, build, test
files: crates/piney-data/src/cc.rs, crates/piney-battle/src/geom.rs, crates/piney-world/src/ee.rs, crates/piney-effect/src/boss/mod.rs, crates/piney-battle/src/boss/mod.rs, crates/piney-effect/src/lib.rs
started: 2026-12-19T16:26:22-07:00
took: 3h 24m
---

# 674. One cc maths module: piney_data::cc, and the wrap order does not matter

The engine's cc maths now has one home, `piney_data::cc` ([[crates/piney-data/src/cc.rs]]), and every crate reads it from there. `piney_battle::geom` is a prelude now: it re-exports `ee`, `libm` and `vu0`, plus `pub use piney_data::cc::*`. `piney_world::ee` re-exports `cc` the same way, so piney-effect's `crate::ee` (which is `piney_world::ee`) gets it as well. Across 135 files the diff is 777 lines added and 1893 removed.

## What moved in, and what it replaced

- **Constants.** `PI`, `TWO_PI`, `HALF_PI`, `NEG_HALF_PI`, `NEG_PI`, `HALF_TURN` and `MINUS_ONE` are now defined once. The PI family had been redefined 151 times across 61 files; `MINUS_PI` and `MINUS_HALF_PI` are renamed `NEG_PI` and `NEG_HALF_PI`. `ONE` and `MINUS_ONE` copies are gone from 49 files, including `F_ONE`, `F_MINUS_ONE` and `ONE_BITS` under their own names. libm's own `PI` (0x40490fda, newlib's) and dmath's internal constants stay where they are: they are different numbers, used for a different purpose.
- **Distance.** `get_dist(volume, a, b)` and `get_dist3d` replace the copies in enemy/ai, enemy/entry, effect drawelm, town pc and audio scene. `get_dist_on` is renamed `get_dist` everywhere.
- **Random.** `rand_f`, `rand_f2` and `rad_disperse` replace the copies in enemy/ai, thunder, portal and stfroll.
- **Angles.** `get_dirc`, `get_dirc_chg` and the rest of geom's former body come along unchanged.
- **Camera.** `cam_matrix(p, v)` is world camera's old `pos_target`. Its callers (sprite, area, boss_fx's test, foe_probe) are updated.
- **Wraps.** `pi_limit`, `wrap_hi`, `wrap_lo` and `rotate` (ccRotate, INF SLUS_202.67:0x00102190). `rotate` takes `wrap_lo` when `le(a, 0)` and `wrap_hi` otherwise; gimmick's `cc_rotate` and stream ending's `rotate` were copies of it.
- **`ahead(p, d, a)`.** This is `[p0 + d sin a, p1 - d cos a, p2, p3]`, the step forward along a heading. It replaces 18 inline copies: camera, party, dog, pc (four), grunty (three), evparty, follow, ride, gomora, seed and eye (three).
- **RNG adapter.** piney-effect gets one `CcRand` adapter from host to `Rng` (`Cx::cc()`, `Cx::cc_rand()`, `Cx::rand_f()`). It replaces the Gen32 and Gen adapters in kyvia, magus and fidchell and stfroll's `cc_rand`.
- **Newlib `rand`.** The plan's "five newlib copies" turned out to be three, all in tests (noiz, drain, particle). They now use `piney_data::rand::Rand::default()`.
- **`UNIT`.** leaves and dog used their own copies of the identity matrix and now use `vu0::UNIT`. No other copy of the identity matrix is left in `crates/`.
- **Generators.** One `GenRow<T>` in battle `boss/mod.rs` serves kyvia (`GenRow<Table>`) and magus (`GenRow<Name>`, its texture an `Option<i16>` with `-1` as the default). On the effect side there is one `GenSpec` (built with `new`, `dist_sw`, `g_sync`, `tex`; `of(GenRow, tables)`; `make`) and one `KeptGens<H>` (`keep`, `get_mut`, `op`, `alive`). They replace kyvia's and magus's `gen_op`, corbenik's `Spec` struct with its own `alive`, and hell's kill.

## The wrap order does not matter (disproven)

The plan said there would be four named wraps (hi-then-lo, lo-then-hi, hi only, lo only) because "the order matters". That claim is wrong. I checked it exhaustively, over all 2^32 u32 float patterns, in a temporary ignored test that was removed afterwards. Every one of these computes exactly what `pi_limit` computes, on every input:

- `if v > PI { v -= 2pi }` followed by `if v < -PI { v += 2pi }`, in either order;
- the same pair written as an else-chain;
- `wrap_lo(wrap_hi(v))`.

The exhaustive check is the proof. The reason behind it: subtracting 2pi, in EE soft-float, from any value above PI never lands below -PI, and adding 2pi to any value below -PI never lands above PI. So whichever test fires first, the second one never fires after it. That leaves one wrap with both branches, `pi_limit`, and the two one-sided wraps, `wrap_hi` and `wrap_lo`.

There is one exception. evcam writes `neg(sub(TWO_PI, a))` in place of `sub(a, TWO_PI)`. At v = 0x40c90fdb (exactly 2pi) it gives 0x80000000 (-0) where `pi_limit` gives 0. So evcam keeps its own `wrap_pi`, with that noted beside it.

About 50 inline wraps became calls to `pi_limit`, `wrap_hi` or `wrap_lo`. Some checks read `le(r, PI) && lt(r, NEG_PI)`, where the first half is implied by the second; those are now `wrap_lo` (gorre, corbenik second and first, macha, tarvos).

Some wraps were left alone on purpose, because they are not the plain wrap:

- skeith's, which tests `lt` against PI;
- fidchell 1504, which also tests `lt`;
- corbenik third ~996, which tests `d` but changes `move_dirc`;
- innis's turn, which plays a sound inside the hi branch;
- evcam's `wrap_pi` and `wrap_half_pi`.

Inline pi hex literals in code became names. Data tables and test fixtures keep their hex.

## One accuracy fix

enemy/entry's magic-circle distance went through a local `get_dist` wrapper, and that wrapper always used INF's `sqrtf`. It now calls `geom::get_dist(cx.st.volume, ...)`, which picks each volume's square root, the way the other enemy distances already did.

## Checks

`cargo check` and `cargo clippy --workspace --all-targets` are clean. The unit tests for piney-data, battle, effect, world, stream, audio, desktop, eemu, demo and event all pass, with 4 test threads under CPUQuota=400%.

The targeted harnesses ran on all four volumes, 176 runs in all, and every one passed. They are the battle bosses (innis, macha, magus, kyvia, corbenik a/b/c, fidchell, gorre, tarvos, boss), enemy_ai, enemy_motion, spawn, kite, party_ai, navi, event, drain, enemy_breath, enemy_weapon, boss_effect, stfroll, the seven effect harnesses, bosscam, evcam, merchcam, grunty, town02, town03, map, party, ride, stream, sound3d, sound, world and dungeon. Each harness counts as one run per volume; inside them, 994 Python tests ran: 269 on INF, 229 on MUT, 244 on OUT and 252 on QUA. 57 were skipped, as each harness skips the bosses its disc does not have. The whole set took 2 h 47 min on 4 cores.

test_enemy_weapon_rs.py had failed on every volume since [[670]]. It opened `crates/piney-battle/src/races.rs` through `os.path.join`, a spelling the path rewrite did not cover. It now opens `enemy/races.rs`. A scan of every `os.path.join` that names a `.rs` path under `tools/` turned up no other stale path.

**Still unknown:** nothing
