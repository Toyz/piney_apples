---
number: 766
title: The Japanese volumes start without an American disc: a disc in use is all there is
date: 2026-12-25
area: audio, build, volumes
files: crates/piney-data/src/store.rs, crates/piney-data/tests/alone.rs, crates/piney-sound/src/driver.rs, crates/piney-game/src/session/tests/survey.rs
---

# 766. The Japanese volumes start without an American disc: a disc in use is all there is

The files built for 0.1.17 were checked before publishing, as every release's are, this time with a Japanese disc too. With Kansen Kakudai's disc alone the launcher built the game, and the game ended at its start with exit status 101:

```
panicked at crates/piney-data/src/store.rs:279:44:
not found: .../work/data/infection/TABLES/voice.bin
```

## The cause

`Driver::new()` began the sound driver on `voice::of(Volume::Inf)`, and `Audio::from_snddata` replaced that table with the disc's own a line later. The first read is enough: a player of the Japanese volumes alone has no America's Infection. With an American build beside it the read succeeds and the value is thrown away.

`Driver::new(volume)` takes the volume now, through `Mixer::new` and `Engine::new`, and `set_voice` and the driver's `Default` are gone: there is no driver without a disc.

## Why nothing had shown it

A table that no registered disc has was read from the tools' copy under `work/data`, which this machine always has and a player never does. The sweep before the release (106 harnesses on eight discs, 848 runs, all green) and the whole stories read that copy. [[637]] was the same hole, in the save import.

`store::source` closes it. Once any disc is registered (`use_disc`), only registered discs have tables, for `has_tables` as for the reads; with none registered the tools' copy answers as before, which is what the harnesses use. A game started here on a build now fails where a player's would.

## What was checked

- `a_disc_in_use_ends_the_tools_copies` (piney-data, tests/alone.rs, alone in its process as the registered discs are the process's) needs no game data, so CI runs it.
- `PINEY_SURVEY_BUILD=DIR` has a whole story of session/tests/survey.rs take its tables from a build's discs alone. On a build of the four Japanese discs Vols. 1 to 3 were played so from the first mail to the staff roll, and Vol. 4 to the end of event 311 and into the fourth Cubia's fight, which the pilot does not win on either region's disc ([[758]]).
- Vol. 4's first run stood still in field 106 for 180,000 frames, a symbol's line (menu 36) open and nobody to press the button: the pilot had no answer for that menu. It presses through it now, as through a box's and an idol's.
- From the launcher, on that build: the four games to their titles, and the Database page.

Of the other places that name a volume outright, outside tests, only the viewer's scene lists (`statics::tables`, `obj_tables`, `companions`) read tables, America's Infection's. The viewer is not in the release.

**Still unknown:** nothing
