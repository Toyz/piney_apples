---
number: 742
title: The game over holds the party, and a member called by address greets Kite
date: 2026-12-24
area: battle, ui, world, volumes, test
files: crates/piney-world/src/event/talk.rs, crates/piney-world/src/world.rs, crates/piney-world/src/chara/party.rs, crates/piney-game/src/mode/area.rs, crates/piney-game/src/mode/gameover.rs, tools/test_gamectrl_rs.py
took: 10m
---

# 742. The game over holds the party, and a member called by address greets Kite

Two things were left out of the port on every disc, and showed when
`ccThGameCtrl` was held against Japan's Vol. 1.

## The game over

The port paused the game, closed the menu and started `ccThGameOver` a frame
later. The game's task (INF gcmn 0x0051791c) takes three frames, for `CloseMenu`
breathes:

1. `compulsionGameOver`, the pause, the menus forbidden, their panels and the map
   sent away, and `CloseMenu`.
2. `ccMessage::Close`. The five characters of the registry are put under manual
   control, if they stand or are getting up, and all are taken off the command
   lists. `ccClearConditionAllEnemy`.
3. `CloseChat`, no target, `ccSndGameOver`, `ccThGameOver`.

Then each frame anyone who is back on a list is taken off again. The port does
all of it now, so the party stops where it is, the foes lose their conditions,
the panels leave, and the music starts to fade a frame later than it did.

Japan's Vol. 1 takes two frames. It does not pause, closes neither menu nor
message, holds everyone in the first frame, the fallen too, and does not look
again. No foe loses a condition.

## A member called by address

`inviteSpc` (INF gcmn 0x005a08e0) gives the character it builds at the Chaos Gate
an AI with `inviteFlag` 1, act 95 and `arrivalChatCnt` -1: he walks up to Kite and
greets him. The port built the AI as at the start of an area, so he said the line
for arriving in a town and stayed there. In
`a_member_called_walks_up_and_greets_kite` he greets after 94 frames.

## Japan's Vol. 1

What else its `ccThGameCtrl` and its party do otherwise is in
[Japan's Vol. 1](../docs/engine/japanese-vol1.md#the-fields-control). The map
button's choice is not in its save: `ccSaveData` has no `mapMode`, and
`WORLD_MAN` keeps it until the game is left.

## Checked

`tools/test_gamectrl_rs.py` compares six frames of 1,500 game overs now, where it
compared two: what is forbidden, whom each step holds and takes off the lists,
and the enemies' conditions. All five discs agree on every frame of its 2,600
runs. `tools/test_party_rs.py` covers `recallFlag`, which Japan's Vol. 1 leaves
set. `a_game_over_ends_at_the_title` plays one from a fight to the title.

Most of the time this took is on [[741]]'s clock.

The port's settings can write four bytes of the save that Japan's Vol. 1 does not
have: the voices, the movie text, the field camera and the town map. The
settings are for all four games at once, so this waits for step 5 of
[the plan](../plans/japanese.md), which now says so.

**Still unknown:** nothing.
