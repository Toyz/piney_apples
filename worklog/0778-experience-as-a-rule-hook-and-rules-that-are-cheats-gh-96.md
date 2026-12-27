---
number: 778
title: Experience as a rule hook, and rules that are cheats (GH 96)
date: 2026-12-26
area: battle, ui, tooling
files: crates/piney-rules/src/bundled/experience.rs, crates/piney-rules/src/hook.rs, crates/piney-battle/src/rules/exp.rs, crates/piney-world/src/combat/mod.rs, crates/piney-launcher/src/app/rules_page.rs, crates/piney-game/src/session/tests/experience.rs
started: 2026-12-26T06:42:10-07:00
took: 36m
---

# 778. Experience as a rule hook, and rules that are cheats (GH 96)

Issue #96 asks for more or less experience, as a cheat. It is a hook and a rule
on it, and the first rule that says of itself that it is a cheat.

## The hook

A foe's experience is given out by `ccExpDistributor` (INF gcmn.prg:0x00571290),
91 frames into its fall, once for each foe: the 18 characters in order, the
party's own share by the difference of the levels, 60 % of it for a member out
of the party who has both of the save's flags. `ExperienceGained` is told there
of each of them with what the game is about to give, and `Experience(n)` gives
`n` instead. Nothing before or after it changes: the game's own check a frame
later turns each 1000 into a level, as many as there are, so a rule needs no
hand in levels. What is given is kept in what the record's 16 bits hold with
what the member has.

The amounts come from a table of 21 by the levels' difference
(`expCalcTbl`), 1 to 520, and never 0 in the party; 60 % of 1 is 0 for one out
of it. The number over a member is drawn for each share, so the port leaves it
out for a share of 0, which only a rule can make.

`exp_distributor` in piney-battle knows nothing of rules. It takes a function
that has the last word on each share, and piney-world's asks the player's
book; the harness that holds it to the game's code passes the game's own.

## The rule and the cheats

**Experience** gives a percentage of the game's, 200 at first, 0 to 1000 in
steps of 50. The issue's steps (0, half, 1, 2, 3 and 4 times) are all among
them. A share rounds to the nearest and is 1 at least, so a foe far below the
party still gives something at 50 %.

`Manifest::cheat` is a fact about a rule and changes nothing in how the port
treats it. The Rules page has the bundled cheats under a heading of their own,
**Cheats**, between the other rules and the mods; a mod's says "A cheat." in its
line and stays with its mod (`cheat = true` in `mod.toml`); the console's `rules`
marks both. When achievements come (#89) this is what they will ask.

## Checked

`session::tests::experience`: the first field's goblins felled at once, Kite and
Orca halfway to a level. Each is told of once for each goblin, and the sum of
what the hook told is what they gained. At 1000 % both gain ten times that and
Kite a level; at 0 % nobody gains and the hook is told the same.
`tools/test_battle_rs.py` holds the distributor to the game's code on the four
American discs.

**Still unknown:** nothing
