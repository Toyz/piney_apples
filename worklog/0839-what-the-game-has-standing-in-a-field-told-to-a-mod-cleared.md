---
number: 839
title: What the game has standing in a field: told to a mod, cleared away with its walls
date: 2026-12-28
area: world, script
files: crates/piney-rules/src/scenery.rs, crates/piney-world/src/field/area.rs, crates/piney-world/src/map/field.rs, crates/piney-data/src/field/render.rs, crates/piney-world/src/hit.rs, crates/piney-game/src/session/transition.rs, crates/piney-game/src/session/tests/scenery.rs, mods/woodcutter/axe.rhai
started: 2026-12-27T23:30:54-07:00
took: 1h 24m
---

# 839. What the game has standing in a field: told to a mod, cleared away with its walls

A script now knows what the game has standing in a field, and can take it away:

```lua
for _, it in scenery(position(0), 2500) do
    if it.kind == "Tree" then clear_scenery(it.id, true) end
end
```

`scenery(at, within)` lists the field's own objects, nearest first and round the
field's edge, with the game's kind for each (`Tree`, `Base`, `Sub`, `Key`), its middle,
its distance and its model's name. The number of each is its place in the order
`WORLD::Generate` made them in, so it is the same whenever the area is made.
`clear_scenery(ids, gone)` holds as the air and the music of a place do: until the field
is left or the rule is off, through a save state too.

Only fields. A town's `StaticModels` are whole quarters with their floor in them, and a
dungeon's rooms likewise; taking one away leaves nothing to stand on. The entrance and a
lake are not told either: the one is the way on, the other is the ground it lies in.

## What goes with a thing

A field has about 106 objects, each with one `ccModelHit`. Cleared, an object is skipped
where the area draws and enables them ([[crates/piney-world/src/field/area.rs#clear]]),
its hit leaves the collision world's list, and its sign leaves the map in the corner.

**The ground was a hole.** The game draws no tile on a chip under a levelled object
(`FIELD::Hide`, `check3`), as the object has a floor of its own, and `WORLD::GetHeight`
answers -500 there. The first pictures showed black where a castle had stood. The
heights and colours of those chips are made all the same, flat at 0, so the port draws
them and answers their height once the thing is cleared
([[crates/piney-data/src/field/render.rs#height_laid]]).

## An effect that went along to the next field

What a rule does to a place (its air, music, what it has cleared) ended in `World::leave`,
if the scene was another by then. By the console's gate and in a story's change of area
the words or the scene are set only after that, so the old field was still "here", and its
effects went on in the new one. `Carry::rules_leave` asks again once the next place is
known. It has been so since the air of a place ([[817]]), which no release has yet.

## Where the party is

`place()` answers what `arrived` tells as `at`: a town, a field or a floor. A button's
hook does not say it, and the example wants to know which field a tree was cut down in.

The example is [woodcutter](../mods/woodcutter), in Rhai: L2 and square beside a tree, a
rock or a hut bring it down, for good if the setting says so, and every third has a Health
Drink in it. The first example was a road cleared from the way in to the dungeon; in the
field tried nothing had stood there in the first place (the nearest thing to the start was
5,366 off, the dungeon 4,200), so it showed nothing and was dropped.

## Checked

- `session::tests::scenery`: on all eight discs the first large thing of a field stops
  Kite; cleared it is not drawn, the map has one sign less, the ground is at 0 and not at
  -500, and after a save state he walks to 13 or less from where its middle was; with the
  rule off it is back, its floor too. Compared in pictures as well.
- How near he comes to each kind on Infection, walking at its middle: 468 and 474 for the
  two `Key` models, 49 to 605 for the seven `Sub`, and through all three trees (13).
- `a_woodcutter_brings_a_hut_down` plays the example, into another field and back.
- `piney-mods`: `the_woodcutter_cuts_for_good`, `scenery_is_asked_for`; `piney-rules`:
  `a_field_goes_round`.

A test that puts Kite somewhere has to move the drawn window with him
(`Hits::centre_on`): the game moves it by his steps, so after a jump the
ground round him was not drawn, which looked like a fault of the clearing. An event's
`Turn` also keeps the pad from him.

**Still unknown:** whether players want a town's or a dungeon's walls cleared too, for which each would need a floor of its own
