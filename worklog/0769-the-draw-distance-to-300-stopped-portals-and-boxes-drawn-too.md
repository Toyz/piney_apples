---
number: 769
title: the draw distance to 300 %, stopped portals and boxes drawn too
date: 2026-12-25
area: render, engine, world
files: crates/piney-battle/src/enemy/entry.rs, crates/piney-battle/src/gimmick/mod.rs, crates/piney-data/src/cc.rs, crates/piney-world/src/combat/mod.rs, crates/piney-world/src/field/area.rs, crates/piney-game/src/settings/table.rs, crates/piney-game/src/session/tests/far.rs, crates/piney-game/src/session/tests/frame_times.rs
supersedes: 768
started: 2026-12-25T21:05:05-07:00
took: 31m
---

# 769. the draw distance to 300 %, stopped portals and boxes drawn too

[[768]] ended every fade at the 10,000 units where the game stops an enemy, which 150 % hardly passed. The setting now goes to 300 %, 22,800 units of a field's 48,000, in both renderers.

## Who ends at 10,000 and who does not

Past 10,000 `ccEntryObj::routine` freezes an entry and takes it off the command list, so its `main` returns before the draw. For an enemy or a passer-by the fade is still over by there (`FadeBox::over_by`): one drawn further off would be seen standing still until it woke. The party is not an entry, never freezes, and fades with the setting alone.

A closed portal, a box, a statue, a food or a spring's spirit stands still anyway. `EntryCtrl::draw_frozen` draws those after the frozen `main` has returned, and runs nothing of them. Two things the running object does for itself had to be done for the picture. The game brings an entry to its copy nearest Kite as it runs, so a stopped one can stand a whole field away from where it is seen: it is drawn at that copy, and its own place is left alone. And a portal's particles are freed when it stops, so it is drawn without them.

Statues and foods fade by the code the characters do (`Stage::char_draw`), so the end at 10,000 is the callers' to ask for and not that code's: `Faded::by_camera` is handed both boxes. A statue's or food's draw also writes its transparency back. Where only the port draws one, that no longer happens; the game would not have written it.

## The edge of the field

The field goes round, so nothing is ever more than 24,000 off along an axis: there the copy behind becomes the nearer one. The land, its covers and the chips' objects are gone by 21,600 at 300 %. The entrance, key and lake objects would have run to 28,800 and jumped from one side to the other, so their multiplier stops at 2.5.

The covers looked their chip up in a list of the window's, which at 38 by 38 chips was a search through 1,444 for each; it is a set now.

## What it costs

`frame_times` takes `PINEY_REACH`. In the harder field, a release build, the median of 120 frames: 451 draws at 100 % and 2,166 at 300 %; the step 1.5 and 3.2 ms, Classic's encode 1.9 and 8.0 ms, Modern's 0.6 and 2.3 ms. The plan was 150 % for Classic and 300 % for Modern only. A frame of the game is 33 ms and Classic takes 11 of them at the longest, so one range serves both and the setting asks nothing about the renderer.

## What holds it

`session/tests/far.rs` compares 100 % with 300 % now. All twenty scenes are the same game for 900 frames each: 389,243 commands against 1,956,444 in the ordinary field, 405,539 against 1,977,791 in the harder one. `what_the_game_has_stopped_is_drawn_at_the_longest_distance` finds none drawn at 100 % and, at 300 %, the portals and the Grunty foods of two fields, each at its nearest copy. No box, statue or spirit stood that far off in either.

**Still unknown:** what 300 % costs a real graphics card, and Classic on a slow machine such as a Steam Deck
