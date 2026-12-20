---
number: 679
title: battle_probe: one BossProbe trait and an owned Probe for the nine boss probes
date: 2026-12-20
area: test, battle, tooling
files: crates/piney-battle/examples/battle_probe/probe.rs, crates/piney-battle/examples/battle_probe/main.rs, crates/piney-battle/examples/battle_probe/kyvia.rs, crates/piney-battle/examples/battle_probe/magus.rs
started: 2026-12-20T13:25:17-07:00
took: 12m
---

# 679. battle_probe: one BossProbe trait and an owned Probe for the nine boss probes

The nine boss modules of `battle_probe` (boss, innis, kyvia, magus, fidchell,
macha, gorre, tarvos, corbenik) each carried the same four pieces: a
`thread_local!` DATA cell caching what was read from the disc, a `load`
that opened the ISO and read clip lengths from a list of CCS files, a
`handle(cmd, t, tables, iso)` matching `NAMEclips` and `NAME`, and a private
`v4` and `Clips` alias. Each run also repeated the same 20-line match over
`MenuForbid`, `CursorOff` and `StreamMenu` to keep the battle menu's words.

`battle_probe/probe.rs` now holds them once:

- `Probe` owns the ISO path and each boss's data by name, with the key it was
  read for, as `Box<dyn Any>`; `main` makes one and passes it down.
- `BossProbe` is what a boss module implements as its `Cases`: `NAME`,
  `RUNS` (the suffixes that run a case: boss's `blur`, Corbenik's `b`, `c`
  and `dummy`), `Data`, an optional `key` read before the arguments (Kyvia's
  fight), `load`, `clips` and `run`.
- `answer::<P>` strips the name, answers `clips` or one of the runs, and
  reads the data again only when the key changes, as the old per-module
  caches did.
- `load_clips(iso, stems, each)` reads the clips; `each` sees every file, which
  is how Corbenik's case reads `DMY_dummy1` without a second pass.
- `Menu<N>` (6 words, 7 for Corbenik's panel status and Kyvia's dummy target)
  takes an `Out` and says whether it was one of its own; a run with more to
  record matches only the rest.

Kyvia and Magus also kept per-run state in thread-locals (Kyvia's roles,
held and paused generators; Magus's leaves and held generators with their
pause flags). Each is now a `Kept` struct the run owns and passes to the
functions that print against it; `out` is a method on it. Nothing else
changed in what the probe prints.

Verified: `cargo clippy -p piney-battle --examples` clean, and the boss
harnesses pass against a fresh build: test_battle_boss_rs (INF),
test_battle_innis_rs, test_battle_magus_rs, test_battle_kyvia_rs (MUT),
test_battle_kyvia_rs, test_battle_fidchell_rs, test_battle_gorre_rs (OUT),
test_battle_macha_rs, test_battle_tarvos_rs, test_battle_corbenik_rs,
test_battle_corbenik_b_rs, test_battle_corbenik_c_rs (QUA). The examples
drop 985 lines for 512.

**Still unknown:** nothing
