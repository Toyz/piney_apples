---
number: 834
title: A mod's own version of any scene file of the disc
date: 2026-12-27
area: format, tooling, world
files: crates/piney-mods/src/disc.rs, crates/piney-mods/src/patch.rs, crates/piney-data/src/archive.rs, crates/piney-game/src/extra/files.rs, mods/backwards-gate
started: 2026-12-27T19:08:14-07:00
took: 22m
---

# 834. A mod's own version of any scene file of the disc

The last piece of step 7 of [plans/modding.md](../plans/modding.md): what no hook, table,
texture or model reaches, a movement, a map's walls, a light, an effect, is in the scene
files of `DATA/DATA.BIN`, and a mod can now have any of them in its own version, in its
folder `disc` by the file's name ([docs/port/files.md](../docs/port/files.md)).

## Where it goes in

Every read of the archive goes through [[crates/piney-data/src/archive.rs#inflate]]
(`Archive::inflate_named` finds the member and calls it), a save state's too, which gets the
session's archive. So the archive has the versions (`Versions`, a trait of one function:
the file's name and the disc's own bytes in, other bytes or nothing out), set where a disc is
opened for play and nowhere else: the exports and the codex read the disc as it is.
It belongs to the archive and is no global as the tables' changes are, for a state kept
with one archive has to load into another.

## A whole file or a patch

A changed file is the game's but for a few bytes, and nobody may hand it on. So a mod can
have the difference instead, a BPS patch (`piney_mods::patch`): it has the CRC-32 of the
file it is for, which tells a disc whose file is another from a damaged patch, and
other programs make and read it. `--export-files` writes the discs' files out where a
mod has its own, `--make-patches` makes the patches of a mod's.

The example, `mods/backwards-gate`, turns the Chaos Gates the other way: the z angles of
two rotation tracks of `ANM_xmgtcir1` in `chgate` negated. `chgate` is the same on all eight
discs (101,380 bytes), and the patch is 58 bytes, 10 of them new.

Of the American discs' files 909 are the same on all that have them and 164 are not; the
largest is `stfroll1`, 7,143,020 bytes.

## What a version must have

The engine looks its objects up by name and mostly takes for granted that they are
there; a save state keeps an object as its number in the file's name table. So a
version has to have the game's names at the game's numbers, and a chunk of the same kind
for every object the game's has one for, and every reader has to get through it. That was
the choice over letting each of the engine's look-ups fail softly: there are some 140,
and one check at the door says to the author what is missing. A chain of parents that comes
round to itself is refused too, for poses follow it to its end.

Is that more than the game's own files have? `every_file_of_the_disc_will_do` puts each
file of all eight discs (1,023, 1,031, 1,072, 1,072 and Japan's 951, 1,010, 1,022, 1,032)
through the check as a version of itself, and all pass, in about 10 s: a millisecond a
file, paid only for a file a mod has.

Held by `piney_mods::tests::disc`, `piney_mods::patch::tests`,
`extra::files::tests::a_files_patches_are_for_every_disc` and
`session::tests::own_files`: the gate's loop is the game's turned round on all eight discs,
and a state kept with the mod loads without it, and the other way about.

**Still unknown:** whether players want the cut scenes' files (STREAM/*.BIN) in a version of their own as well
