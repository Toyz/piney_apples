---
number: 888
title: Uneven pictures while the display slides past the game's clock
date: 2026-12-30
area: engine
files: crates/piney-game/src/extra/fast.rs, crates/piney-game/src/extra/fast/tests.rs, docs/port/launcher.md, docs/port/controls.md
started: 2026-12-30T20:26:48-07:00
took: 2h 15m
---

# 888. Uneven pictures while the display slides past the game's clock

ProprietaryWeakness (issue 111) and EndtimeWarrior (issue 94) wrote that the game does not feel smooth at
60 or 120 pictures a second. Two things are behind it.

The first is known: The World makes 30 pictures a second, camera and all, as on the PS2, and a higher rate
only shows each more often. That needs pictures in between (issue 109).

The second was ours. A redraw runs the frame that is due by the clock (`fast::Pace`), a frame every 33.37
ms in The World, and two refreshes of a 60 Hz display are 33.33 ms. The two slide past each other, and
every 17 seconds a frame falls due at the very moment of a redraw. A redraw a little early then finds it
not due and the next finds it late: frames stay up for one refresh and for three, in turn, until the two
have slid apart. With redraws up to 1 ms late that is 2 seconds in every 17, at 120 Hz 3 in every 8.

A frame now comes on the redraw the last one came on, until that is a quarter of a redraw out
(`Pace::slack`). One frame then stays up one refresh longer and the next stretch begins. No time is
dropped or added, so the game's speed is its own, and at a refresh that is no multiple of 30 (75, 144,
165 Hz) frames take turns as before, as they must.

## Checked

`a_frame_stays_up_as_long_as_the_last`: ten minutes of redraws up to 1 ms late at 60, 59.94, 90, 120,
119.88 and 240 Hz, for The World's pace and the desktop's. The only odd frames are those of a whole
refresh gained on the game: 36 in ten minutes at 60 Hz, where there were 362. The number of frames is
the game's within two.

The program in a 60 Hz window for 40 seconds, the computer busy with other work, the same redraws put
through both rules:

| uneven pictures | before | now |
|---|---|---|
| The World's pace | 39 of 1,188 | 11 of 1,188 |
| the desktop's | 65 of 2,336 | 19 of 2,366 |

What is left are redraws that came a whole refresh late. All the game's tests with the discs, and those
of the other crates.

**Still unknown:** how it feels on the reporters' machines. They were asked to look again.
