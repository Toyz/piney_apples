---
number: 680
title: Probe commands as types: one parsed request enum per probe
date: 2026-12-20
area: tooling, test, build
files: crates/piney-probe/src/lib.rs, crates/piney-derive/src/command.rs, crates/piney-world/examples/common/pad.rs, crates/piney-world/examples/common/new_dungeon.rs, tools/test_field_ambient_rs.py
started: 2026-12-20T13:37:34-07:00
took: 2h 26m
---

# 680. Probe commands as types: one parsed request enum per probe

Every probe that reads request lines now parses each line once into a typed request, and its main loop matches on that request. There are 46 such examples, plus the two snapshot tools in piney-data. Before this, each probe split the line into words, indexed into the word list by hand (`n(7)`, `w[3]`, `hex(w[k])`) and matched on the command string. A misspelled command fell through to a silent `{}` or `null`, and a missing argument panicked inside an index. Now both fail at parse, with the request named.

## The pieces

`crates/piney-probe` is a new crate, used by the examples as a dev-dependency:

- `Words` is a cursor over one line: `word`, `peek`, `rest`, `arg::<T>(radix)`, `finish`.
- `Radix` is `Hex` or `Dec`. Hex takes an optional `0x`. Dec takes a sign, decimal or `0x`. Every number is read as i128 and cast to the field's type, which keeps the low bits exactly as the old `hex(w) as i16` casts did.
- `trait Arg` is implemented for:
  - the integers, `bool` (nonzero), `f32`, `String`, `()`;
  - arrays, `Vec` (the rest of the line), `Option` (a trailing argument), `Box`, and tuples of 2 to 5;
  - `Counted<T>` (a count, then that many items), `HexBytes` and `Rest`.
- `trait Command` covers requests: `parse(line)` reads the name, the arguments and then nothing else.
- `record::<T>(line, radix)` reads a line that has no request name (morph, shadow, shadow_volume).
- `until_end` reads a script of steps that ends at an `end` line.

`piney-derive` gains `#[derive(Command)]` and `#[derive(Arg)]` (`src/command.rs`):

- A request's name is its variant name in snake case. `verbatim` keeps it as written (the battle probes' mangled function names), and `name = ".."` overrides it.
- Arguments are read in field order. A number's radix is the field's own (`hex` or `dec`), else the variant's, else the enum's.
- A `flatten` variant answers another enum's requests. world_probe uses this for its props, merchant and walking-PC groups.
- A Command enum is also an `Arg`, so one request can take another as an argument: weapon's rows, merch's ops, evparty's ops.

## Layouts that depend on context

Some layouts depend on something the line itself does not say. Each case is read where that context exists:

- spawn reads the scene first (building it needs the tables), then its op.
- ride's later-volume fields depend on the disc, so a `OnceLock` holds the volume, set once from the ISO.
- fellow and kite read their frame tail according to the function that was named.
- dungeon's `slots` calls are `p:F:B:N` words, read by a small `SlotCall` reader.

Code shared across probes was written once. In piney-world, `common/pad.rs` holds the pad, `common/kite_run.rs` holds `Begin` (Kite's start) and `common/new_dungeon.rs` holds `NewDungeon` (`WORLD_MAN::GO(2)`'s numbers, used by map and dungeon). In piney-effect, `args/mod.rs` holds the shared arguments.

## What the harnesses caught

The battle batch caught two places where the typed probes were stricter than the old ones:

- `test_enemy_weapon_rs` (INF): a weapon row is `INFO:NAME:NAME2` with an empty middle part for a row without a name. HexBytes refused the empty word, so the `Row` reader now takes an empty part as no bytes.
- The same probe's `mat` and `chunk` requests carried `#[command(hex)]` on the variant, and the derive had silently ignored it. The matrix words were read as decimal and refused. Variant radix is now real, and `requests_read_their_arguments` holds it (`turn 10 10` reads as 10 and 16).
- `test_ride_rs` (MUT): `fn seek` is sent the search type that the game's call takes. The old probe ignored the trailing word, and the port finds the type from the ride's kind. The `Call` reader now reads it and drops it, with a comment saying why.

The world batch caught three more:

- `test_field_ambient_rs` (INF): `frame` sends the offset, sun and runners after the flags. The old probe read the offset as the centre (the two are equal in every frame the harness makes) and ignored the rest. The request now names each one and uses the real centre.
  - This also exposed a harness bug: the sun went out as five words, the probe's four-word sun (w already 1.0) plus another 1.0. The game side wrote all five, so a stray word landed at the chunk's +0x20. The harness now sends `sun[:3] + [1.0]`, and the test still passes, so the stray word had no effect.
- `test_map_rs` (MUT): an absent flag-race racer is `- - -`, one dash per word. The old probe looked only at the first dash.
- `test_gamectrl_rs` (INF): `quit` sends the Root Town type as a fifth word. Every Quit frees the town whatever its type, so the request now reads it as a named field that is never used.
- The batch script's `tail -4` had hidden the gamectrl failure behind the test's own prints. `scratch/pc_harness2.sh` greps for the result lines instead.

## Verified

- clippy is clean on every touched crate's examples and tests.
- `cargo test -p piney-probe -p piney-derive -p piney-data` passes.
- The battle batch passes. It covers:
  - battle, chat, items, enemy_ai, enemy_motion, event, party_ai, navi, fellow, kite and spawn;
  - breath, weapon, ride (INF and MUT);
  - the twelve boss runs on INF, MUT, OUT and QUA.
- The effect batch passed earlier.
- The world and data batch passes on INF:
  - area, save_init, sound3d, demo, mother_pause, toppage, chat_msg;
  - fieldui (plain, personal, shop) and desktop (plain, menu, savemenu);
  - field_ambient, cinema, town02, dust_ctrl, evcam, evchar, field_rt, foe, gamectrl;
  - evarea, map, merchcam, camera_shake, dungeon_rt, world, dungeon, field, morph, shadow.
- On MUT: bosscam, town03, grunty, race, map and evarea pass.

**Still unknown:** nothing
