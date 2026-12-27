---
number: 772
title: Fairy's Orb on arrival: a rule on the Arrived hook
date: 2026-12-26
area: ui, world, test
files: crates/piney-rules/src/bundled/orb_on_arrival.rs, crates/piney-rules/src/hook.rs, crates/piney-world/src/world.rs, crates/piney-game/src/mode/area.rs, crates/piney-fieldui/src/menus/item.rs, crates/piney-game/src/session/tests/arrived.rs
started: 2026-12-26T01:15:17-07:00
took: 56m
---

# 772. Fairy's Orb on arrival: a rule on the Arrived hook

Not the game's. Issue #106 asks for a Fairy's Orb to be used by itself on
entering an area and each floor of a dungeon. It is a bundled rule, off by
default (`piney_rules::bundled::orb_on_arrival`), on a new general hook,
`Arrived`; the engine knows nothing of orbs.

## The moment

`Arrived` is told once when the party has come to another place: a town, a
field, or a dungeon's floor. The frame is the first on which the player could
open PERSONAL, so a rule can do there what the player could: `ccThGameCtrl`
has come past the test of PERSONAL's button (no game over, `ghoFlag` or
`menuClrWait`, no menu up, no manual control, the menus not banned, Kite not
held or down) and asked for nothing (`Targeting::free`), and operation 11 is
open. That last is asked without noting it: `ccEvent::CheckOperate` writes
what was tried into `operateSet`, which a script can wait on, and the player
tried nothing.

The place last told is kept in `Carry`, not with the area's mode: each room of
a dungeon is a scene of its own and makes the mode anew. It is kept with no
rule listening too, so a rule switched on half way through a floor hears of
the next floor and not of this one, and it is forgotten on leaving The World,
so a log in is an arrival.

The view has the place, the one before, the marks the place's map leaves out
(as `MapDrawn` has them, [[765]]) and what Kite carries.

## The effect

`UseItem`, until now taken at `Operate` alone, is taken at `Arrived` too: the
item used at once on Kite, as Items uses a book or a tool. Items is opened by
`OpenMenuNWD`, without its window or sound, and gives way on its first frame to
the bag's `del_item` and `ccUseItemRequest`, so the window, the sound, the map
built a room a frame and the close are the game's own. What Items would not use
so is left undone with no menu opened: an item that wants a target, a key item,
anything but a book in a town. The Sprite Ocarina is left out as well, for
Items asks a question before it.

## The rule

An orb goes where the map leaves something out, on arriving in a field or on a
floor; its options say where, and how many orbs to keep. Two places get none
though the player arrives there. A map with nothing left out: a floor lit
before, whose dungeon the game keeps while the party is in it, or a story map
of its own. And the field come back to out of its own dungeon: the game frees
the field's map while the party is below (`WORLD_MAN::Quit` by area 2), so its
portals are off the map again and an orb would go each time, on the way out.

## Checked

`session::tests::arrived`, two tests on each of the eight discs: one orb in a
field out of the gate, its portals on the map, the bag down by one and Kite
free; and down a random dungeon, one arrival and one orb a floor, none for
another room, a floor lit before or the field outside. On Infection: with the
menus banned, and with operation 11 shut, nothing is told until both are
free; a rule switched on there waits for the next place; and with no orb in
the bag the frames, the save, the generators and the sound over 700 frames are
those with the rule off.
Drawn on the CPU driver from the orb's use on, the window "Fairies are
investigating the map." comes and goes, the portals come onto the map, and no
menu shows before it.

What the hook sits beside is unchanged: `test_gamectrl_rs`,
`test_fieldui_rs` with its personal, talk, shop, trade and option parts,
`test_map_rs` and `test_battle_items_rs` pass on all eight discs, 72 runs.

**Still unknown:** nothing
