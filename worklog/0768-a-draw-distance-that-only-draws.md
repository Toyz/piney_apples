---
number: 768
title: a draw distance that only draws
date: 2026-12-25
area: render, engine, world
files: crates/piney-battle/src/world.rs, crates/piney-battle/src/enemy/entry.rs, crates/piney-battle/src/gimmick/mod.rs, crates/piney-data/src/cc.rs, crates/piney-world/src/chara/char.rs, crates/piney-world/src/combat/stage.rs, crates/piney-world/src/field/area.rs, crates/piney-game/src/session/tests/far.rs
supersedes: 767
started: 2026-12-25T20:20:03-07:00
took: 44m
---

# 768. a draw distance that only draws

[[767]]'s draw distance was meant to change the picture alone. The same input at 100 % and at 150 % was two games all the same: hunting through an ordinary field, the generators differed from frame 667 on, the characters' places from 701 and the events from 729 of 976. A dungeon, a harder field and Mac Anu came out alike, for want of anything standing between the two distances at the wrong moment.

Two of the game's drawing values are more than that, and the setting had moved both.

## The switch within 7,000

`dispSW` is on within 7,000 units of the player, and what it lets run rolls `ccRand`: an enemy's breath, a fire's sparks, the clips of a box, an idol and a food. One roll more is another game from there on.

It is the game's 7,000 again, for the enemies' `routine` and for `ccEntryObj`'s. Past it the battle's `World::drawn_afar(dist)` answers whether the port still draws, and each caller draws without running anything: an enemy (`draw_enemy`, which `disp_enemy` calls too), a portal's circle and its live sparks, a box, an idol, a food, a gimmick. The clip they show stands where it stopped.

## The fade

With the switch put back, sixteen of the seventeen other measured scenes were the same, and Dun Loireag was not: a passer-by's step at frame 137 was missing. `ccDog::effect` (0x0050a2e0) raises a running dog's dust only while its transparency is over 0.05, and rolls `ccRand` for it; `ccPGuso::effect` (0x005102a0) does so for a grown Grunty, and the bosses' acts begin their own fades from the last one. `ccChar::Draw` writes that transparency from the camera's distance, so a longer fade was more dust, and other numbers for everyone who rolled after it.

`Faded` holds the fade twice: `game`, which a character's state keeps and everything asks, and `seen`, what the port draws. At 100 % the second is the first and is not worked out again. The bosses keep the game's alone: no arena is long enough to matter.

## The rest

- Nothing is drawn past 10,000. There the game freezes an enemy, and at 150 % the fade ran to 11,400: one could be seen standing still before it woke. `FadeBox::scaled` ends the fade by then.
- A field's `FOBJECT2`s (entrance, key, lake) keep their hits as the game has them, off a bare clump past 9,600.
- `WORLD::Draw` walks 12 x 12 chips round the centre, so the land and its covers ended in a hard line inside the longer fade. The window drawn grows with the setting, up to the field's 40 x 40; the objects in its outer ring are placed, faded and drawn, and have no hit.
- An enemy's own fade had stayed at the game's distance, so past 7,600 from the camera none was drawn. It moves out with the rest.
- The multiplier is no longer written into save states, where the settings write it anew each frame anyway.

## What holds it

`session/tests/far.rs` plays the same input at 100 % and at 150 % and compares every frame: the events, the generators, everyone's place and HP and the hit list. Two fields, a dungeon and Dun Loireag run with the suite; `every_scene_is_the_same_game_at_a_longer_draw_distance` runs all twenty of the timing test's scenes, towns and bosses included, 900 frames each. All twenty were the same game. What was drawn was not: the ordinary field gave 629,727 commands for 389,243, the harder one 673,679 for 405,539, Mac Anu 82,091 for 78,488, Dun Loireag 120,524 for 118,073. The dungeons and boss arenas draw the same at both, being shorter than either distance.

**Still unknown:** nothing
