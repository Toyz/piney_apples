---
number: 713
title: Net Slum and Lia Fail had each other's names in our code and docs
date: 2026-12-22
area: world, volumes
files: crates/piney-world/src/town/net_slum.rs, crates/piney-world/src/town/lia_fail.rs, crates/piney-data/src/world.rs, docs/engine/root-towns.md
started: 2026-12-22T22:40:01-07:00
took: 45m
---

# 713. Net Slum and Lia Fail had each other's names in our code and docs

Our code and docs had two Root Towns' names the wrong way round. The dark
blocks under the lamps, `game.town` 4 (file `town05`, `ROOTTOWN05`), are Net
Slum. Lia Fail is `game.town` 5 (`town06`, Quarantine only), a green hill with
stone ruins.

## Where the mistake came from

[[260]] named town 4 from its loading card, `townNameTbl`'s fifth row: "Relic
City", "Lia Fail". The sixth row has the same words ([[442]]), so the card
does not tell the two apart, and town 5 was called the relic city.

Event 301 on Quarantine does tell them apart. The omega gate opens on town 5.
Helba takes the party out of it to town 4, where the talk is "Welcome to
Paradise!", "Net Slum?" and "It's a mirror of [omega] Server... which is
mine." So Net Slum stands in for the server's own town, and keeps its card
and its button on the gate. [[691]] had already read it this way without
renaming anything.

## What changed

- `town/lia_fail.rs` is now `town/net_slum.rs`, and `town/relic_city.rs` is
  `town/lia_fail.rs`. `Town::LiaFail` is `Town::NetSlum`.
- The window's title says "Net Slum" and "Lia Fail" for them, and the
  console's `town N` lists 4 as Net Slum.
- The reference pages, tests and harnesses say the same.

What the game itself writes stays: the loading card, and "Lia Fail" on the
omega server's button. So does what earlier entries say: where one written
before this names Lia Fail, it means Net Slum.

Nothing the game does changed, and a build stores a town by its number, not
its name, so no rebuild is due. The crates' own tests pass (piney-data, -gen,
-codex, -viewer, -world, -sound-classic, and piney-game's town, console and
later-boss tests), and so do `tools/test_map_rs.py` (its `test_net_slum`),
`test_lights_rs.py`, `test_world_rs.py`, `test_town02_rs.py` and
`test_town03_rs.py` on all four discs.

**Still unknown:** nothing.
