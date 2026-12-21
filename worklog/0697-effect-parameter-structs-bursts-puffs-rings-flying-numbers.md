---
number: 697
title: Effect parameter structs: bursts, puffs, rings, flying numbers
date: 2026-12-21
area: render, build
files: crates/piney-effect/src/effect/mod.rs, crates/piney-effect/src/effect/dust.rs, crates/piney-effect/src/effect/skillstart.rs, crates/piney-effect/src/boss/mod.rs, crates/piney-game/src/host/fx.rs
started: 2026-12-21T14:47:07-07:00
took: 1h 42m
---

# 697. Effect parameter structs: bursts, puffs, rings, flying numbers

piney-effect's 29 `#[allow(clippy::too_many_arguments)]` are gone, and the
workspace went from 65 to 36. Behaviour is unchanged.

| struct | replaces |
| --- | --- |
| `effect::Burst { p, r, v, n }` | what every spawner of thrown pieces takes: rocks, ice, dark smoke, `effSmoke*`, `effRadiateSomething`, the crushes, the upheaval's and summons' fragments |
| `dust::Puff { pos, v, s, life, t, fade }` | `effSmoke`, `effSmokeN` |
| `dust::Dust { n, s, life, t }` | `ccEnemyEffDust` and both `ccEnemyEffDustRing`s |
| `skillstart::RingDef`, `CircleDef`, `StartDef` (private) | id, life and CLUTs, which were loose constants beside each call |
| `tornado::Ring` (private) | a tornado ring's id, place and CLUT |
| `flyfont::FlyNum`, `damupr::Look` | `ccEntryFlyFontNum`, `AddStr` |
| `spell::SkillNow` | what `Spell::sync` takes each frame |
| `summoned::Growth`, `convergence::Charge`, `boss::ForceGen`, `one::Sprite` | one function each |

`Puff::dust` gives the fades 512 and 32, which all but the area's own smoke
and the airship's passed by hand. The skill start's three rings and two
circles are now one constant each, where the id, life and colour table were
separate.

`boss::Make::ForceGenerator` holds a `ForceGen` instead of eight fields.
`Make` is saved in states, and postcard writes a variant with one struct
the same as a variant with that struct's fields, in the same order.
`a_force_generator_reads_from_an_older_state` holds the bytes and reads
them back; no whole state file from an older build was loaded.

The plan's names were `Spawn`, `SmokeParams` and `RingSpec`: `Burst`, `Puff`
and `RingDef` are those.

## Checks

`cargo clippy --workspace --all-targets` is clean and piney-effect's 44
tests pass. Eleven harnesses pass on all four volumes (44 runs): effect,
particle, skill, spell, hit, misc, draw, str, boss_effect, battle_kyvia
and stfroll. The boss ones skip the bosses a volume does not have, so
battle_kyvia runs nothing on Infection, and stfroll skips one test on the
first three volumes. piney-game's boss, Kyvia, Magus, skill and condition
effect session tests pass (23; the 13 ignored ones were not run).

**Still unknown:** nothing. The 36 left, in gs, fieldui, desktop, stream,
audio, game, event, mpeg and the battle probes, are the next step on
plans/rust-cleanup.md, and then the lint can be denied.
