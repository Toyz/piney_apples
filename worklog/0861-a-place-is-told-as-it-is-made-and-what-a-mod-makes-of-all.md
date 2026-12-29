---
number: 861
title: A place is told as it is made, and what a mod makes of all of it is seen from everywhere
date: 2026-12-28
area: world, render, script
files: crates/piney-world/src/world.rs, crates/piney-game/src/session/settings.rs, crates/piney-game/src/figures.rs, crates/piney-rules/src/hook.rs, crates/piney-rules/src/put.rs, crates/piney-mods/src/placing.rs, docs/port/spots.md
---

# 861. A place is told as it is made, and what a mod makes of all of it is seen from everywhere

What a mod makes of a whole place is there before the player sees it, is seen from anywhere in it, and can
take the place of what the disc has there. Lia Fail as a town had all three wrong: on the walk through it with
pictures the disc's own hill stood inside the new one, and from the far streets and the islands the new
one was gone and the ground with it.

## Asked too early, and told nothing

A script hides the disc's hill with `model("town06+MDL_sr6obj1", "nothing")` on the `draw` hook. That
hook was asked once, at the first frame of The World, and again when a switch changed. It did not say
where the party is, and a rule that kept the place from `arrived` was not asked again once it had
([[crates/piney-game/src/session/settings.rs#Asked]]). Now it has `at`, is asked in each new place, and
again when `this.saved` or `this.run` of a rule that has the hook is not what it was after it
answered. So Kite can be drawn otherwise in one town only, or from the moment a quest is done.

It is not asked while a place fades out: the scene is the next one's from the frame that asks for it, and
the picture still the last one's.

## Before anyone looks

`arrived` comes when the player can act, some seconds after the picture has faded in, and what a rule
put there came into sight all at once. `place_made` is told on the first frame of a place, before any of
it is drawn and before what the rules ask for is put. On a place's last frame the scene is the next
one's here too, and it was told twice until the test below counted. `arrived` stays what it is: a rule that gives,
says or asks something wants a player who can answer.

## Seen from everywhere

What stands at a spot fades as a person does, 4,000 units from the camera and gone at 4,400, by the
place it was put at. For a well or a statue that is right. A street 9,000 long that is put at
the middle of the town was gone for one who stood at its end. `far = true` has a thing drawn as the
game draws a town's houses: always, and with what one stands on, before who stands on it. What is
solid by its shape was so already ([[851]]).

`each_floor_once` in `session::tests::arrived` goes down a dungeon and out on all eight discs: each place is
made once before it is come to, and how it is drawn is asked as it is made and again as the rule's
memory changes.

**Still unknown:** nothing.
