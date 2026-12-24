---
number: 743
title: A soft reset keeps the options
date: 2026-12-24
area: save, engine, volumes, test
files: crates/piney-data/src/save/init.rs, crates/piney-game/src/session/title.rs, tools/test_mother_pause_rs.py
took: 10m
---

# 743. A soft reset keeps the options

OPTION's Title Screen and a game over end in `ccThMother`'s soft reset. It runs
`ccSaveData::Init(1)` (INF main 0x00167bf8) on the save as the player left it,
and 1 leaves the options alone: the sound levels, the picture's place, the
vibration, the camera's buttons, the voices and the movie text stay until the
power is off. The port built a save from nothing there. With the launcher's
settings file nobody saw it, since that puts the player's options back. Without
one they were lost.

`SaveData::soft_reset` runs `Init(1)` on the held save now.
`title_screen_resets` moves the picture before it resets and finds it moved.

Japan's Vol. 1 has one `Init` without an argument, so a reset writes the options
anew. The sound levels are the exception: `Init` reads them from the sound task,
which holds the last ones set. Its mother task also puts the picture back in the
middle (`SetDisplayOffset(0, 0)`, 0x00165de4).

## No pause

`ccThMother` of Japan's Vol. 1 has 280 instructions, America's 444: the pause for
an unplugged controller is what is missing. The port had that right.
`tools/test_mother_pause_rs.py` did not: it looked for the pause's registers and
for `game.pauseFlag`, whose place holds the fade's pointer there. It runs that
disc's loop now, over 389 frames with the controller out and in, and nothing
stops.

`tools/test_cinema_rs.py` is skipped on that disc, which has no cinema.

**Still unknown:** nothing.
