---
number: 669
title: piney-effect by system: a module tree, effects by kind as rows, one dmath
date: 2026-12-19
area: engine, build, test
files: crates/piney-effect/src/effect/mod.rs, crates/piney-effect/src/dmath.rs, crates/piney-effect/src/lib.rs
started: 2026-12-19T12:58:29-07:00
took: 1h 52m
---

# 669. piney-effect by system: a module tree, effects by kind as rows, one dmath

piney-effect's `src/` root went from 50 files to 13 and six folders, one per system, and `ccEffect::Main`'s two hand-written matches over the effect id became rows that each kind module owns. This is the piney-effect part of the clean-up's module-tree item; piney-world's was [[521]].

## The tree

`git mv`, so every file keeps its history:

| folder | the game's class | what is in it |
| --- | --- | --- |
| `effect/` | `ccEffectCtrl`, `ccEffect` | `mod.rs` (was effect.rs), ability, arrival, debris, drain, dust, gimmick, heal, hit, levelup, pg, shockwave, skillstart, thunder, tornado |
| `element/` | `ccEffectElementManager` | `mod.rs`, drawelm, ring, shield |
| `spell/` | `ccSkill` | `mod.rs`, convergence, fall, upheaval, summons, summoned, pfx |
| `boss/` | `ccBossEffManager` | `mod.rs`, corbenik, fidchell, gorre, innis, kyvia, macha, magus, tarvos |
| `flyfont/` | `flyFontCtrl` | `mod.rs`, damupr |
| `particle/` | (already a folder) | unchanged but for dmath, below |

Each folder's `mod.rs` carries `#[doc(alias = ...)]` for its class. The shared core stays at the root: `ee`, `files`, `eff`, `sprite`, `nodes`, `draw`, `space`, `dmath`, `lib`. Callers name the new paths (`piney_effect::effect::hit`, `piney_effect::boss::kyvia`): piney-game's `fx.rs` (15 lines), the three probes under examples/, and lib.rs itself through private `use`s for the modules its `Cx` and host types reach. The paths in docs/engine/effects.md, the five boss pages and UNKNOWNS.md follow.

## Effects by kind

`effect/mod.rs` has a `KindDef { ids: fn(i16) -> bool, run: Run }`, with `Run::Pre(PreFn)` for the first switch (before the motion, which returns `Next`) and `Run::Post(PostFn)` for the second chain. Each kind module exports `pub const KINDS: &[KindDef]`, such as `KindDef::pre(|id| id == LEVEL_UP, pre)`. There are 58 rows (30 pre, 28 post) across levelup, arrival, drain, hit, tornado, thunder, fall, convergence, upheaval, summons, shockwave, skillstart, heal, pg, gimmick, ability and debris, kept in the old matches' order with debris last. `const KINDS: &[&[KindDef]]` lists the modules, and a `LazyLock` turns them once into two arrays over ids -32..192 (`FIRST_ID`, `TABLE` = 224). The first row that claims an id wins, as the match arm did, and ids outside the array fall back to a scan of the rows. Ids -11..-8 have no row, as in the game: the switch's "cannot happen" at `INF SLUS_202.67:0x001c9b34`. A new kind is now one module and its rows, with no edit to `main_one`.

A one-off test kept the old two matches as functions returning `Option<fn>` and compared them with the table for every i16 id using `std::ptr::fn_addr_eq`, pre and post. It passed (1 passed), and was then deleted along with the old matches.

## One dmath

There were two copies of fdlibm's `sin`/`cos` (`INF SLUS_202.67:0x001274c8`, `0x00126ee0`) with `__ieee754_rem_pio2` (0x00123260) and the kernels (0x001259b0, 0x00124b88). The root one served drain's `acosf` and `sin_fd`/`cos_fd`; `particle/dmath.rs` served force field 16's `ccSetQuaternion`/`ccQuaternionToMatrix` (0x001c2c30, 0x001c2cf0). A third copy of `ccQuaternionToMatrix` was `drain::quat_matrix`, the compiler's inline of it in the orb's case (main 0x001c66a8-0x001c67c0), and the orb built its quaternions with `set_quaternion`'s three steps written out. Now there is one root `dmath`. It keeps particle's guards: NaN or infinity gives NaN, where the root copy would have indexed `NPIO2_HW[-1]` and panicked. It also keeps `to_d`, fp-bit's `fptodp`, which reads an exponent-0 pattern as zero. Drain now calls `set_quaternion` and `quaternion_to_matrix`, and `sin_fd`/`cos_fd` are private to dmath.

A temporary oracle test compiled the old copies beside the merged one and compared bits. It covered every 97th f32 through `sin_fd`/`cos_fd`/`acosf` against the root copy, and 2,000,000 hashed doubles of either sign through `sin`/`cos` against both copies. It also covered every 65,537th angle through `set_quaternion` and every 65,537th and 65,521st quaternion through `quaternion_to_matrix`, the latter against `quat_matrix`. Everything matched with two exceptions:

- Denormal inputs to `sin_fd`/`cos_fd`, 172,961 in that sample: the merged one flushes them, as `fptodp` does. Drain's two half-angles both come out of `ee::mul`, which never returns a denormal, so drain's results are unchanged.
- Values past 2^19 pi/2 (823,549.6), where the root copy ran the medium reduction out of range and the merged one uses the host's reduction. Neither is fdlibm's large path (`__kernel_rem_pio2`). The callers stay far below it: drain's half-angles are under pi, and particle's `deg2rad(i16) / 2` is under 286.

The oracle was deleted after it passed.

## Checks

- `cargo clippy --workspace --all-targets` is clean, after two redundant closures in debris's rows became `has_motion` and `has_bounce`.
- `cargo doc -p piney-effect` has no broken path links. Two older ones were fixed too: `Spell::aim` from convergence and upheaval, and `GenParam::read`, which is `tables::GenParam::other`.
- `cargo test -p piney-effect`: 43 + 1 pass.
- On all four volumes: tools/test_effect_rs.py, test_effect_draw_rs, test_effect_hit_rs, test_effect_misc_rs, test_effect_particle_rs, test_effect_skill_rs, test_effect_spell_rs, test_effect_str_rs and test_battle_drain_rs. All 36 runs OK. test_effect_misc_rs covers the drain's orbs, with the quaternion turn forced through its 180-degree case, and test_effect_particle_rs covers force field 16.

**Still unknown:** nothing
