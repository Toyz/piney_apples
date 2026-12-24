---
number: 749
title: Japan's Vol. 1 in the launcher, a build for each region
date: 2026-12-24
area: volumes, build, save
files: crates/piney-data/src/volume.rs, crates/piney-data/src/home.rs, crates/piney-data/src/tables/sjis.rs, crates/piney-build/src/main.rs, crates/piney-desktop/src/card/mod.rs, crates/piney-launcher/src/library.rs, crates/piney-launcher/src/app.rs, crates/piney-launcher/src/app/saves.rs, crates/piney-launcher/src/save_edit.rs, crates/piney-launcher/src/main.rs
started: 2026-12-24T07:55:46-07:00
took: 1h 10m
---

# 749. Japan's Vol. 1 in the launcher, a build for each region

Japan's Vol. 1 (INFJ `SLPS_251.21`) is in `Volume::PLAYED`: a release builds it
from the player's disc, the launcher lists it, and it plays without
`PINEY_UNFINISHED`. The other three Japanese discs are still named and refused.

## Five played discs, four American

`PLAYED` had stood for two things: the discs that can be played, and the four
that are told apart by game alone. The second is now `Volume::AMERICAN`. Tests
that state an American fact loop over it (the tables' own numbers, the carried
class names, the save's option bytes); tests of a rule loop over `PLAYED`, so
each new volume is asked at once. That found tests, not faults: they pressed
cross for OK (`session::tests::confirm` asks the volume), looked for English
lines, or counted America's words. One table was asked out of its bounds:
`GameClass::constructor` and `vtable` index four American addresses and now
answer `None` for a Japanese disc. Nothing outside the tests asked.

The walk that pins the game with every rule off
(`mode_off_plays_as_main_did`) has a fifth fixture, and the American four are
unchanged.

## A build for each region

The owner's rule: the region is read off the disc, one build holds one region,
and each region has its own. `Places::build(region)` is `game/`, as before,
and `game-japan/`. The launcher keeps a stamp, a verdict and a build job for
each, so a new Japanese disc does not make the American games stale
(`library::tests::the_regions_stand_apart`). `--start` takes 1 to 4 or a disc's
name (`infection-jp`).

A build of the retail disc through the launcher's `--build`, in an empty home:
2.0 GB read in 40 s, 1.6 GB written. With American Infection added after it,
`--status` says Ready for both.

## Saves

A Japanese save's names are Shift-JIS in full-width letters. The card pages
read them with `tables::sjis::decode`, the inverse of `encode`; a code the
table lacks is shown as U+FFFD. The save editor's name field takes what the
disc's own name entry offers, a typed `A` as `Ａ`, and refuses what the disc
refuses: a letter not on its pages, or a name it forbids (バルムンク).

A card's save folders name their disc (`BISLPS-25121...`), so an import takes a
card with both regions' saves apart. A slot file on its own does not, and
Japan's Vol. 1 has Infection's size, 0x8530: it was filed under Infection.
`slot_volume` now looks at the name's first byte, 0x80 or more on a Japanese
save and never on an American one, whose name entry has ASCII alone. The test
is `a_japanese_save_imports_as_its_own`.

## Seen in the window

In the isolated desktop, with both regions built: a PCSX2 folder card's
`BISLPS-25121DOTHACK` is found and named, カイト comes over, the editor opens
the save, the Database lists the Japanese items, Play opens the Japanese title with
its cursor on DATALOAD, and the save loads to the desktop.

It also showed the one fault no test had: a click on the second tab of the
Saves page did nothing. The tabs were told apart by the volume's number, and
both regions have a Vol. 1. They, and the import's slots, go by `Volume::id`
now, as the Library's rows did. The name field also said "up to 14 characters"
on a disc that takes 8.

**Still unknown:** nothing
