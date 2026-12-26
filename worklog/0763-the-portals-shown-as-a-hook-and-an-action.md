---
number: 763
title: the portals shown as a hook and an action
date: 2026-12-26
area: ui
files: crates/piney-rules/src/hook.rs, crates/piney-rules/src/action.rs, crates/piney-rules/src/bundled/portals_shown.rs, crates/piney-game/src/mode/area.rs
took: 1h 35m
---

# 763. the portals shown as a hook and an action

The Portals shown rule, rewritten the way the port's rules are meant to work: not a switch the game code reads by name, but a hook the game fires and an action any rule may answer with. The reviewer's words shaped it: the game says what is happening, any rule may answer, and the game carries out the answer without knowing which rule gave it.

## What was wrong with the first shape

The 0.1.14 line's version (and its port onto 0.1.16) was the rules system's first passive rule: no hooks, no state, and `World::map_entries` read the switch out of the config by the rule's own id each frame. It worked, but it could only ever work for this one rule - the decision point knew what it was asking. No other rule could answer the map's question, and a rule with its own idea of when portals should show (one volume's, one server's, a thief character's) had no way in.

## The shape it has now

`MapDrawn` is the hook: the field's map drawn out of battle, each frame, its view the magic portals it leaves out without a Fairy's Orb spent on the area and where each stands - the one kind of map content the game gates (`WORLD::ShowMap`'s `mapFlag`). `Reveal` is the action: what the map leaves out drawn anyway, as if the orb had been spent. The rule itself is a dozen lines: it listens to MapDrawn and answers Reveal, nothing more - and the same answer now serves any rule that ever wants it.

The firing point follows the port's own precedent exactly. `Book::hook` wants `&mut` on the book and the save, so hooks fire where the session state is mutable - piney-game's mode layer, never piney-world's draw code: `Operate` fires from `Area::rules_operate`, `Draw` from `Session::ask_looks`, `ItemNamed` from the menus' `Names`. `Area::rules_map_drawn` sits beside the first of those, fired in the frame right after the entries are gathered, only in a field (`scene.field != 0`, so towns and dungeons never hear it), only when portals stand, and gated on `listening` so an off rule costs nothing - `reached` filters by the switch, the machinery upstream built in the meantime making the off case free rather than merely cheap. The answer travels in `Entries.reveal` to the draw gate, which is the same one line it always was: `map_flag || reveal`, bit for bit the game's own when no rule answers.

One design point chewed over and settled: the view cannot say whether the orb was actually spent - `mapFlag` is the field map's own, behind the area trait, and reaching it would mean plumbing uglier than the truth is worth. It does not need saying: the action is idempotent against the orb, drawn-or-not the reveal is the same reveal, and the gate already handles the spent case. What the view says - the portals, where they stand - is true in either case, and it is what a selective rule would need.

## Verified

The rule's own tests follow `upgrade_hints`' pattern (the book configured, the hook fired, the answer asserted): on answers one Reveal, off answers nothing and reaches no rule. piney-rules 30 passing, the workspace's checks clean including the examples (the map probe's Input gains the field, as it did on the old line), fmt clean. The glue itself carries no session test - nor do upstream's own firing points, checked before deciding.

**Still unknown:** the reviewer's read of the hook's name and the view's shape; the playtest on the fork's develop (the passive version plays there today, the hook version when it is cherry-picked over); the draw distance, the one feature still to rework
