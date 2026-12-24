---
number: 744
title: The Grunties of Japan's Vol. 1, in town and ridden
date: 2026-12-24
area: world, volumes, test
files: crates/piney-world/src/grunty/mod.rs, crates/piney-battle/src/party/ride.rs, crates/piney-world/src/world/ride.rs, crates/piney-game/src/mode/area/ride.rs, tools/test_grunty_rs.py, tools/test_ride_rs.py
started: 2026-12-24T05:27:56-07:00
took: 39m
---

# 744. The Grunties of Japan's Vol. 1, in town and ridden

The town's Grunties and the ride are the last of what moves in Japan's Vol. 1.
Ten of the thirty functions of `pgbreed.cpp` have other code there and seven of
`pgrider.cpp`; most of it comes to a few rules.

## The ride

Its task has one loop. America's runs `Main` thirty times before it looks at the
pad, so Kite can get off on the first frame there and on the 32nd here. The
button is Cross (`0x40`, written in the code), not `saveData.assignPadCancel`,
and only the camera that follows him lets him off. Cross is also what leaves the
eye view, which would explain the test.

In the eye view `ccPucciguso::Main` (0x004c6640) does not call `ControlMove`: the
Grunty stands. `CameraPosCalc` (0x004c7620) takes the eye from the bone of
Kite's head plus 5, without `_SetLWMatrix`. `CameraPosSet` keeps him undrawn all
the while, so the bone stays where the last drawn frame left it. The port holds
that place (`RideObj::head`).

`ccPuccigusoExit` (0x004c5d60) has neither `ccDeleteCmnd` nor `HitDisable`, so the
Grunty's body blocks until it is deleted. `ccSPC::Wakeup` (0x00543cb0) ends the
skill and restarts the weapon's trails and leaves everything else alone.

## The trails, on every disc

`Wakeup` also sets the rows of each weapon's trail to none (`ccLattice` +0x728,
+0x72a). The port never did, in the fields or after the Flag Race. It does now
(`Arms::restart`).

## The town

Five of the nine grown kinds have lines and cries, and a grown Grunty stands
without a turn: `setDog` (0x004c42c0) copies the entry's empty heading where
America copies the dummy's. The steps of one that runs off lack sound 53.

The smoke's texture numbers (106 and 101 for 114 and 109, 125 for 133) are not a
difference: that disc's table lacks 59 to 66 ([[728]]). The port keeps America's
number and the harness turns the game's.

## Checks

`tools/test_ride_rs.py` (15 tests, 3 of them for later volumes) and
`tools/test_grunty_rs.py` pass on Japan's Vol. 1 and on the four American discs.
The Grunty harness gave the notes to the dogs' `inuCheckNote`, the only one with
a name; the Grunties' is the function after `dogActionAdult`, as from Mutation
on. `japans_first_grunty_stands_in_the_eye_view` plays a ride through.

**Still unknown:** nothing.
