---
title: Textures of your own
status: solid
volumes: all
covers: piney_render::packs (Packs, Shown, picture_name, pictures_of), piney_render::canvas pictures (Reader), piney_data::texture::crc, piney_game::extra::export (--export-textures), the mod_textures settings row, piney_mods::Mod::textures
worklog: 775
---

# Textures of your own

Not the game's. A [mod](mods.md) can bring pictures that are drawn in place of
the game's own textures: sharper ones, or others altogether. They are PNG files
of any size, and the game's files are not touched. One mod serves every volume
and both renderers.

## A first one

1. Get the game's textures as PNG files, to begin from:

   ```
   piney-apples --start 1 -- --export-textures my-textures
   ```

   writes those of every part you have built into the folder `my-textures`, and
   ends; `piney-game --iso infection.iso --export-textures my-textures` does one
   disc's. It takes some ten seconds and 130 to 150 MB a part. Files that
   are there already are left as they are, so one you have worked on is safe.
2. Make a folder in the mods folder (the launcher's **Rules** page, **Open mods
   folder**), `green-kite`, with a `mod.toml`:

   ```toml
   api = 1
   name = "Green Kite"
   version = "1.0"
   author = "you"
   ```

3. Make a folder `textures` in it. Copy `TEX_ctu1body.d21739e0.png` into it,
   which is Kite in red, and paint over it. `TEX_ctu1bodyc1.2891c629.png` is
   the outfit he begins in.
4. Start the game again.

**Settings**, **Textures of mods** switches all of them off and on, at once
while a game runs from its console (`mod_textures off`).

Give away your own work, not the game's: an exported picture is Bandai's art,
and so is the same picture enlarged.

## What a picture is called

| name | is drawn in place of |
| --- | --- |
| `TEX_eud1body.1a2b3c4d.png` | the one texture of that name whose own pixels have that checksum |
| `TEX_eud1body.png` | every texture of that name |

The export gives every picture its first form. Only the name counts: the files
may lie in folders of their own inside `textures`, and capitals do not matter.

**Why there are two.** A disc has about 2,700 names for 3,500 different
pictures: 800 names stand for more than one, in different files,
`TEX_ctu2body` for three. The checksum tells them apart. It is of the picture
alone, so it is the same on every disc that has it, America's or Japan's.

**Colour variants.** A foe of another colour is the same texture with another
palette. Its picture is called after the palette: `TEX_eud1body` in its own
colours, `TEX_eud1bodyc1`, `TEX_eud1bodyc2` the variants. The export writes each
out in full, and each can be replaced alone.

Where two mods have a picture for the same texture, the later in the order of
their folders' names wins. Within one mod the picture for the very texture goes
before the one for its name.

## What a picture may be

- **Any size** up to 8192 a side. It is laid where the texture was, whatever
  its size, so keep the shape: two or four times the width and the height.
- **The same layout.** Many textures are sheets: a face, a sleeve and a belt
  side by side, or all of a window's borders.
- **Alpha is the texture's.** Where the original is see-through the picture has
  to be. The game cuts leaves and hair out by it.
- PNG of any kind: a palette, grey, 16 bits a channel, with alpha or without.

Pictures are read smoothly, with smaller levels made as they load: a large
one does not shimmer in the distance, and a small one is blended where the
game shows its texels as squares.

What has no picture: the text, the marks on the maps and the copies the game
takes of its own frame, none of them a texture of the disc's. A surface that
repeats one part of a texture (`REGION_REPEAT`) keeps the disc's.

## When one does not show

The log (`piney-apples-data/logs`) names a picture that could not be read and
why. A name with a slip in it is not told: the game goes through too few of its
textures at a time to know. If the bare name works and the one with the checksum
does not, the checksum is of another texture of that name.

A game in a window does not wait for a picture. The game's own texture is drawn
until it is read, a few frames as a rule. Once all pictures together pass 1 GB
of the graphics card's memory, those not drawn for 600 frames are let go.

## For the port

`Assets::picture` asks `Packs::find` once for each texture and palette as it is
first drawn, with the texture's name, its palette's and the checksum:
`piney_data::texture::crc`, the CRC-32 (zlib's) of its RGBA8 pixels as the port
decodes them, the top row first, alpha 0x80 as 255. Without a mod that has
textures nothing is summed.

A texture so found holds the picture's path beside its own texels
(`GpuTex::picture`), and its size stays the disc's, so nothing the game works
out from it changes. `Textures::pictures` keeps pictures by path, one for all
the textures that name it, through scene changes and cut scenes. `Reader`'s
three threads read them; `--shot` and `--webp` wait for each
(`Packs::at_once`), so that their pictures are the same every time.

Sampling is where a picture differs from a texture:

- It is always read by one of the two smooth samplers
  ([renderers.md](renderers.md)).
- The game reads its 2D art unfiltered, each pixel's top left corner in the
  texel it shows. Read smoothly from there a picture lies half a pixel off and
  blurs, so it is read from the pixel's middle (`Params::MIDDLE`).
- Those sheets have no space between their parts, and a smooth read at the edge
  of one brings in its neighbour: a line across the town maps. So a read ends
  where the part a primitive shows does, by half of what the pixel covers
  (`Params::WITHIN`, the part in `VOut.region`).

`the_games_own_textures_brought_back_make_its_picture` holds all of it to the
game: a whole disc's textures exported and brought back make a dungeon's
picture to a mean of 1.0 in 255 a channel and a town's with its map to 2.7, the
rest being the smooth reading. Pictures all of green cover everything but the
text, the marks and what the fog colours. Without them the frame is the game's
to the byte.
