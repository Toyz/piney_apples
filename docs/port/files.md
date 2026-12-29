---
title: Any file of the disc in a version of your own
status: solid
volumes: all
covers: piney_mods::disc (Disc, Own, with_versions), piney_mods::patch, piney_mods::Mod::disc, piney_data::archive (Versions, Archive::with_versions), piney_game::extra::files (--export-files, --make-patches), mods/backwards-gate
worklog: 834
---

# Any file of the disc in a version of your own

Not the game's. What the game shows is in some thousand **scene files** on its disc, in
`DATA/DATA.BIN`: a character with every movement it makes, a town, a kind of field, a
dungeon's rooms, a page of the desktop. A [mod](mods.md) can have its own version of any
of them, and everything that reads the file reads the mod's: how someone moves, where
a wall stands, how a light falls. The disc is not touched, and with the mod off the
game is the game.

Most wishes have an easier way, which also goes on working beside other mods:

| to change | use |
| --- | --- |
| a picture | [textures](textures.md) |
| a model, or add one | [models](models.md) |
| what is in the game's lists | [tables](tables.md) |
| who and what stands somewhere | a rule: [people](people.md), [foes](foes.md), [spots](spots.md) |
| a movement, a map, a light, an effect | a file of the disc: this page |

## A first one

The Chaos Gates turn; this makes them turn the other way. It is the example mod
[mods/backwards-gate](../../mods/backwards-gate).

1. Get the game's files:

   ```
   piney-apples --start 1 -- --export-files my-files
   ```

   writes those of every part you have built, and ends (`piney-game --iso infection.iso
   --export-files my-files` does one disc's). A file that is the same on all of them is in
   `my-files`, one that is not is there once for each disc, in a folder with its name
   (`infection`, `mutation`, `outbreak`, `quarantine`, and `infection-jp` and so on for
   Japan's). Of the four American discs 909 are the same and 164 are not: 562 MB in all.
2. Make a mod, `backwards-gate`, with a `mod.toml`:

   ```toml
   api = 1
   name = "Backwards gate"
   version = "1.0"
   author = "you"
   ```

3. Make a folder `disc` in it, and put your version of the file there **at the same place
   and by the same name** as in `my-files`: `disc/chgate.ccs`, or for one that is a disc's own
   `disc/infection/town05.ccs`. What a file is made of is in
   [the CCSF scene file](../formats/ccs.md) and [its models](../formats/ccs-model.md);
   there is no editor for it, so a change is made with a script or a hex editor. This
   one is in Python, and turns the gate's angles round:

   ```python
   import struct

   file = bytearray(open("my-files/chgate.ccs", "rb").read())
   for keys in (0xADC, 0xDB0):  # where the turns of the wave and the flare begin
       count = struct.unpack_from("<I", file, keys)[0]
       for i in range(count):  # each a frame, then degrees about x, y and z
           z = keys + 4 + 16 * i + 12
           struct.pack_into("<f", file, z, -struct.unpack_from("<f", file, z)[0])
   open("backwards-gate/disc/chgate.ccs", "wb").write(file)
   ```

4. Start the game again. The log says `files of the disc in a mod's version: 1`.
5. To hand it on, make a **patch** of it:

   ```
   piney-apples --start 1 -- --make-patches backwards-gate
   ```

   writes `disc/chgate.bps` beside it, 58 bytes that say what differs. For a file that is
   in `disc` itself but not the same on all your discs, those that need another patch get
   one in their folder. **Take the `.ccs` files out of what you hand on**: they are the
   game's but for what you changed, and not yours to give. The patch holds nothing but
   the difference, and gives the file to whoever has the disc.

## What is read

- `disc/NAME.ccs` is the whole file, as it is or gzipped; `disc/NAME.bps` a patch in the
  BPS format, which other programs make too. Of both, the whole one is read: the
  patch beside it may be of an earlier one.
- One in a folder with a disc's name is for that disc and goes before one for all.
- Where two mods have the same file, the later one's is read, by the
  [mods' order](mods.md#order-and-what-cannot-be-loaded), all of it: two versions are not put together.
- Large or small letters in the name are the same. Other files in `disc` are left alone.
- A mod is told of on the Mods page and in the log as with everything else; there is no
  setting for it but the mod's own switch.

## What a version has to have

Each is looked over as it is read, against the disc's own, and where it will not do the
game's is read (or an earlier mod's), and the log says why:

- It is a sound scene file: its chunks, models, textures and movements can all be read.
- Its table of names begins with the game's, each at its number. More can follow. The
  game looks things up by these names, and a save state keeps the numbers, so that one
  made with the mod on loads with it off.
- It has a chunk for each thing the game's has one for: what it does not want to be seen
  it makes empty and does not leave out.
- No part of it hangs on itself.
- A patch was made from the very file the disc has. A patch for one disc's is told so on
  another whose file differs.
- It has at most 128 MB. The game's largest has 7.

## What it does not reach

- The cut scenes' files (`STREAM/*.BIN`).
- What is worked out when a build is made and not from the files as they are read: which
  objects the engine puts where (`PINEY/TABLES`, [tables](tables.md)).

A file you change while the game runs is read anew the next time the game reads it, for
most as a place is entered. One that would not do once is not tried again until the game
is started anew.
