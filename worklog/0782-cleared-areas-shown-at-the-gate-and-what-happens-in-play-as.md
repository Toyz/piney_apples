---
number: 782
title: Cleared areas shown at the gate, and what happens in play as hooks (#95)
date: 2026-12-26
area: engine, ui, world
files: crates/piney-rules/src/happened.rs, crates/piney-rules/src/hook.rs, crates/piney-rules/src/bundled/cleared_areas.rs, crates/piney-fieldui/src/names.rs, crates/piney-fieldui/src/menus/gate.rs, crates/piney-game/src/session.rs, crates/piney-world/src/world.rs, crates/piney-game/src/session/tests/cleared_areas.rs, crates/piney-game/src/session/tests/happened.rs
started: 2026-12-26T09:10:05-07:00
took: 58m
---

# 782. Cleared areas shown at the gate, and what happens in play as hooks (#95)

The new rule **Cleared areas** (off by default) writes an area's words in green
on the Chaos Gate's pages once every chest of its dungeon has been opened and
its boss, if one was met there, beaten. By its options the magic portals count
too, the field's and the dungeon's, areas with something left are orange, and a
cleared one is gold or grey instead. Issue #95 asked for a mark on the gate's
screen for exactly that.

## What the game leaves to go by

The game keeps no such record, and sets everything out again each time the
dungeon is entered from outside, so "all opened" can only be a matter of several
visits added up. That works because of what [[653]] found: the places come from
the area's seed, and only their state is new. The rule keeps, for a dungeon and
for a field, the things that stood **each** time the party left it. What was open
once drops off and does not come back; an empty list is a cleared place. It needs
no list of what there was at first.

A lake (field type 4) has no field and two dungeons, one under the other, so
there both have to be empty. `DungeonEntered` says that a dungeon is a lake's.

A boss's own scene has a field number of its own but keeps the three words of the
area it was reached from (`WORLD_MAN` A, B, C), so the rule goes by the words for
a boss and by the number for a field's portals. Otherwise a boss's empty arena
would have cleared the field.

## Hooks for what happens

The rule had to hear of a boss felled, and no hook told of one. The game's code
already raises that for the journal, with seven more things (`piney-events`,
[[628]]), so instead of one more point in the battle code
`piney_rules::happened` turns those events into hooks: `FoeMet`, `FoeFelled`,
`ProtectBroken`, `FoeDrained`, `ItemGot`, `ItemGiven`, `SkillLearned`,
`LevelGained`, each with the place. A session collects what is raised while an
observer is attached *or* a rule listens to one of them, and tells the rules at
the end of the frame. The next event the game raises becomes a hook by a line
there. A rule may answer with mail; everything else has its own hook at the point
where it still can be changed.

Two more are the area's own: `FieldLeft`, as `DungeonLeft` is for a dungeon, and
`AreaNamed`, asked each time a gate's page writes an area's words, which takes
`Colour`, the action the item lists already had.

## Checks

- `session::tests::happened`: a toy rule that writes down what it is told of
  event 3's fight and its Data Drain has what an observer hears, in order, with an
  observer attached or none; the fight is the same with the rule on and off.
- `session::tests::cleared_areas`, on all eight discs: a dungeon left with one
  chest shut, entered again (every chest is back) and left with only that one
  opened has none left, and every portal; the field's portals stand where they
  stood on the visit before.
- `the_gate_colours_the_areas_cleared` (piney-fieldui): the history, the Word List
  and the address differ from the game's in the colour of the words alone.
- `a_drained_boss_is_beaten_after_its_drain`: Tarvos beaten is the rule's boss
  felled.
- The rule's own four tests, and one that each event has its hook.

## An arrival told too early

The visits' test asked for a change of scene from outside a frame, and the field
was then never "left". `World::take_arrival` ([[772]]) had already taken the next
place for the current one: `ccGame`'s scene is the new one from the moment a
change is asked for, while the old one's tasks finish their frame. `Arrived` came
on that frame, with the new place's name and the old place's map, and Fairy's Orb
on arrival spent its orb on the floor being left. It is not told now on a frame
that asked for a change (`World::scene_change_asked`, the test the menu task has).
`session::tests::arrived` had counted the orbs but not looked at the second
floor's map; it does now, and failed on all eight discs before the fix. No
release had the hook.

**Still unknown:** nothing
