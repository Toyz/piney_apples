---
number: 821
title: A mod's music and air through a dungeon's doors, and nothing said without a mod
date: 2026-12-27
area: audio, world, script
files: crates/piney-game/src/mode/area.rs, crates/piney-game/src/mode/area/sounds.rs, crates/piney-game/src/session/transition.rs, crates/piney-mods/src/tests.rs, crates/piney-rules/src/book.rs, crates/piney-rules/src/sound.rs, crates/piney-sound/src/engine.rs, crates/piney-world/src/carry.rs, crates/piney-world/src/world.rs, docs/port/air.md, docs/port/music.md, docs/port/rules.md
started: 2026-12-27T09:09:31-07:00
took: 59m
---

# 821. A mod's music and air through a dungeon's doors, and nothing said without a mod

Two faults of [[817]] and [[818]], one found by a test that the whole suite alone runs and
one by asking whether the first one's explanation was true.

## An event with no mod

`mode_off_plays_as_main_did` ([[653]]'s walk, a hash of everything every hundred frames)
failed on the tree with 817 to 820 in it, in its first hundred frames. `rules_sounds` kept
what the sound had been told last, began with None, and so said "no music, no lasting sounds"
on every arrival, with no mod there. Nobody heard it, but the game raises no such event.

What was told was kept in `AreaMode`, which is made anew for every scene, so it could not
begin with "nothing": over the stairs the sound does have the last floor's, and would have
kept it on a floor whose rule asks for none. `Told` (piney_rules::sound) is now in `Carry`,
which goes from scene to scene, and is emptied where the sound forgets too: at
`Request::SqLoad`, the load of a place's music. `Engine::apply` forgets the orders at
`Command::Area`, which `ccSndSQLoad`'s port sends for a place without a bank of its own as
well (a row of -1 in `sqDataEvent`); until now only the load of a bank did it.

## A floor is one place

A door in a dungeon is a change of scene (`ChangeScene(-2, -2, -2, -2, floor, block)`), and
`World::leave` had the [book](../docs/port/rules.md) forget all that belongs to a place at
each: `Book::nowhere`. But `Arrived` comes once for a floor, not for each of its rooms. So
the music and the air a mod asked for as it is told of a floor, the example the page itself
gives, ended at the first door and did not come back. 818's test went from a field to a town
and 817's rule asked again every frame, so neither saw it.

Now `World::leave` asks whether the next scene is in the place the rules were told of. If it
is, `Book::next_room` clears what is the room's (people, spots, what was still to be put
there, a sound that comes from a point or from someone) and the music, the air and the sounds
from nowhere in particular stay. Else `Book::nowhere`, as before.

A place left for another where the player never could act, an event's, and come back to was
not an arrival, since the place was the last one told of. All that was asked for there had
gone with the leaving. It is an arrival now (`Carry::rule_away`).

The scripts at the top of both pages would not have shown it either: they asked for a place
called `"Dungeon"`, and a floor is `"Floor"`. `the_pages_scripts_work` (piney-mods) now takes
them from the pages and runs them.

## Checks

- `mode_off_plays_as_main_did` passes on all eight discs, its fixtures untouched.
- `a_floor_is_one_place`, four discs: through a door the music, the air and a hum all over
  stay, without a new order for the music, and a sound from a corner ends; down the stairs all
  of it ends. It fails with `nowhere` at every door.
- `a_place_sounds_as_a_rule_wants` goes on from the town to a field and into its dungeon
  with the same tune asked for in each and sees it ordered both times, and sees no order at
  all before its rule is on. Four discs.
- `asked_for_in_each_place` (piney-sound-classic): a place without a bank and two with one
  are silent of the last one's music and hum, and the tune asked for again begins again.

**Still unknown:** nothing
