---
number: 755
title: The crisis, the world after the ending, and what else America's discs did that the port did not
date: 2026-12-25
area: world, volumes, script
files: crates/piney-world/src/area/mod.rs, crates/piney-data/src/field/render.rs, crates/piney-fieldui/src/menus/stream.rs, crates/piney-stream/src/event.rs
---

# 755. The crisis, the world after the ending, and what else America's discs did that the port did not

Four things American discs do that the port did not came out of reading Japan's
Vol. 3: the crisis since Mutation, the world after Quarantine's ending, what some
fight scenes draw, and the ground just past a field's edge. The first is the one a
player sees: the port had all of Outbreak look hacked. All four are in the port
now, on every disc that has them.

## The crisis

`saveData.crisis` (+0x6772) is set by the last event of Mutation (116) and again
by Outbreak's (219), and cleared by Quarantine's 313, 314 and 315. A new game of
the third or fourth volume starts with it (`ccStartEvent`). So it holds through
all of Outbreak and nearly all of Quarantine.

The port turned it into hack flag 3 everywhere, which is what `GO` does up to
America's Infection, a disc on which it is never set. On Outbreak and Quarantine
that meant noise in the menu in every place, towns included, hacked files for
every field and the hacked types of dungeon. None of it is the game's. Japan's
Vol. 1 has no such line in `GO`: its areas do not know the crisis at all.

From Japan's Vol. 3 on `GO` leaves the flag at 2 and each area reads the byte
itself. A field then has the hacked background and its light, `DrawBG`'s hacked
drawing and no lens flare, but its own file, the plain dungeon types and a quiet
menu. Its fog is a third table's: `BGTBL3`, right after the other two, which the
generator had not taken. A hacked field keeps `BGTBL2`'s.

A field also makes its five `FIREFLY`s in the crisis by day. Nothing moves or
draws them there. The port keeps them and does not show them either.

`GO` sets the flag back to 2 before anything else, and takes a row's own only
where the area is made anew. So a hacked field come back to from its dungeon has
no noise in its menu. The port kept the noise.

## After the ending

Event 314 is the last of Quarantine's, and its flag is bit 62 of
`saveData+0x5ec8`. `GO` on MUT, OUT and QUA asks for it and then holds the hack
flag at 2 for every area, the story's included, and hides the `FIREFLY`s: after
the ending no area is hacked any more. Mutation and Outbreak have the test and
never play the event.

`AreaFlags` holds the three (`crisis`, `healed`, `flag71`), read from the save
once as the area is made.

## The scenes inside a fight

`StreamMenu` plays a scene over a fight. From OUTJ on its fade stays for two
frames more, and two streams have a case of their own in it: 71 (Gorre's), where
the member goes at frame 450, and 106 (Corbenik's), with a white flash at 390.
From MUT on there are more: in 103 (Tarvos's) the member is drawn out along z,
and 85, 88 and 94 show lines of `evStrMsgTbl`, spoken by BlackRose, Helba, Lios
and Balmung. Those lines are on Quarantine's disc and were never shown by the
port.

## The ground past a field's edge

`WORLD::GetHeight` wraps the cell at a field's edge and not the chip within it.
Something near the edge is drawn at the copy nearest the player, so it can ask
for a point past it, and the game then reads the grid that lies beside `check3`
in memory: `check2` before it, `mnt` after it. An object there stands at another
height. `Chips::hidden` does the same with the three grids. It showed as a height
that was off in one case of six discs, and was no matter of the crisis.

## What holds it

`test_field_ambient_rs` runs each field with the crisis off and on and in the
healed world, `test_dungeon_rt` a lake at night with both, `test_fieldui_rs` the
streams with a case of their own (`test_stream_menu`), each beside the game's
code on every disc. In the port alone: `go_sets_the_hack_flag_by_the_row` and
`the_crisis_shows_by_the_flag_or_beside_it` (piney-world),
`chips_past_the_edge_read_the_next_grid` (piney-data).

`--mode field:N/TYPE,ROW,HACK,SEED` of the port's program lost its HACK: the flag
is the row's.

**Still unknown:** nothing.
