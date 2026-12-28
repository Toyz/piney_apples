---
title: Textures of your own, and sharper ones
status: solid
volumes: all
covers: piney_render::packs (Pictures, Packs, Shown, picture_name, pictures_of), piney_render::enlarged, piney_render::Paint (a rule's recolouring), piney_render::canvas pictures (Makers), piney_data::texture::crc, piney_game::extra::export (--export-textures), piney_game::extra::convert (--convert-textures), the mod_textures and enlarge_textures settings rows, piney_mods::Mod::textures, piney-texpack
worklog: 775, 776, 777, 781, 788
---

# Textures of your own, and sharper ones

Not the game's. A [mod](mods.md) can bring pictures that are drawn in place of
the game's own textures: sharper ones, or others altogether. They are PNG files
of any size, and the game's files are not touched. One mod serves every volume
and both renderers. Without a mod the port can draw the game's own at two or
four times their size ([below](#sharper-without-a-mod)).

## A first one

1. Get the game's textures as PNG files, to begin from:

   ```
   piney-apples --start 1 -- --export-textures my-textures
   ```

   writes those of every part you have built into the folder `my-textures`, and
   ends; `piney-game --iso infection.iso --export-textures my-textures` does one
   disc's. It takes some ten seconds and 130 to 150 MB a part. Files that
   are there already are left as they are, so one you have worked on is safe.
2. Make a folder in the mods folder (the launcher's **Mods** page, **Open mods
   folder**), `green-kite`, with a `mod.toml`:

   ```toml
   api = 1
   name = "Green Kite"
   version = "1.0"
   author = "you"
   ```

3. Make a folder `textures` in it. Copy `TEX_ctu1body.d21739e0.png` into it,
   which is Kite in red, and paint over it. `TEX_ctu1bodyc1.2891c629.png` is
   the outfit he begins in. (For another colour alone no picture is needed:
   the rule [Kite's outfit](rules.md), or `picture` in a
   [script](mods.md).)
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

A picture whose name is no texture's is not drawn by itself: a script of the mod can
draw it on the screen ([screen.md](screen.md#a-picture)) or have it as an icon, beside an
item, a row or a mail ([icons.md](icons.md)).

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

## A pack made for PCSX2

A texture pack made for the emulator PCSX2 can be turned into a mod: on the
launcher's **Mods** page press **Add PCSX2 texture pack**, or drop the pack's
folder there. An archive has to be unpacked first. It takes some minutes for a
large pack. Then start the game. Or on the command line:

```
piney-apples --start 1 -- --convert-textures "HD pack"
```

Either way the folder `HD pack` and the folders in it are read, PNG and DDS files
alike, and the mod `HD pack` is made in the mods folder. The textures are those
of the parts you have built, so build all four first for a pack for all four;
once more with another part built adds what that part has. The pack itself is
only read, and has to lie outside the mods folder.

**Its files' names are of no use here.** They are sums over the memory of the
emulated console, which the port has not got. So each picture is known by its
looks: it goes to the texture it is most like. That works because a pack's
picture is a texture made larger, with its colours nearly as they were.

- A picture that is like no texture is left out, and `left-out.txt` in the
  mod's folder names it, with the nearest texture where one is near. One painted
  anew in other colours is among them: call it after its texture yourself, as
  [above](#what-a-picture-is-called).
- Pictures for a game you have not built are left out too. A published pack
  for the four parts and Fragment has 7,230 pictures. With all four built 4,556
  of them find a texture, and 4,926 of the parts' 6,162 textures get one. Most
  of the rest are the portraits of Fragment's characters.
- A picture also goes to the texture's twins, those the eye cannot tell from it.
- Where the pack has a texture in several sizes, the largest is taken.
- Which way up a pack is, and whether 128 or 255 is opaque in it, is worked out.
- What a pack changes that is no texture of the disc's, as the font, stays the
  game's.
- Thin lines beside a button or a sign are in the pack: enlarging a texture with
  several signs on it can smear one over the edge of the next.

Ask its maker before you give a converted pack away.

## Sharper by an AI upscale

Real-ESRGAN, run over the game's own textures, invents plausible extra detail a
plain enlarge cannot — faces, lettering and fine patterns come out sharper, not
just smoother. Unlike [above](#sharper-without-a-mod) it does make something up,
so some textures (small UI art, mostly) are better left at their own size, and
every one is worth a look once it is done.

1. Export the game's textures, same as for a mod of your own
   ([above](#a-first-one)):

   ```
   piney-apples --start 1 -- --export-textures my-textures
   ```

2. Get `realesrgan-ncnn-vulkan` ([Real-ESRGAN's
   releases](https://github.com/xinntao/Real-ESRGAN/releases)), then either run
   it yourself over every PNG in `my-textures` in place, or let `piney-texpack`
   drive it and lay the result out as a mod in one step:

   ```
   piney-texpack my-textures /path/to/realesrgan-ncnn-vulkan realesrgan-x4plus 2 sharper-textures
   ```

   `piney-texpack` leaves out textures under 32 pixels a side and the desktop,
   window, controller-settings and font art, the same ones `--export-textures`
   wrote but Real-ESRGAN (a photo/anime model, and blind to the pixel-cell
   offsets the game's own code reads some of that art by) would only make
   worse. `sharper-textures` comes out as a complete mod, `mod.toml` and all:
   copy it into the mods folder and start the game again.
3. By hand, or to upscale with something other than `realesrgan-ncnn-vulkan`,
   skip `piney-texpack` and make the mod yourself, as [above](#a-first-one):
   upscale `my-textures`' PNGs in place with whatever you like, then copy the
   folder into a mod's own as its `textures`.

Credit: [Real-ESRGAN](https://github.com/xinntao/Real-ESRGAN) (BSD-3-Clause)
and its ncnn-Vulkan build.

## When one does not show

The log (`piney-apples-data/logs`) names a picture that could not be read and
why. A name with a slip in it is not told: the game goes through too few of its
textures at a time to know. If the bare name works and the one with the checksum
does not, the checksum is of another texture of that name.

A game in a window does not wait for a picture. The game's own texture is drawn
until it is read, a few frames as a rule. Once all pictures together pass 1 GB
of the graphics card's memory, those not drawn for 600 frames are let go.

## Sharper without a mod

**Settings**, **Sharper textures** (`enlarge_textures`, off unless asked) draws
the game's own textures at two or four times their size, all those no mod has a
picture for. A texture drawn larger than it is comes out soft, or in squares
where the game reads it so; enlarged first, its outlines are thin and smooth. It
shows most on faces, the HUD and the maps, with a render scale of 2 or more.

Nothing is made up. Every texel's four parts together keep its colour, and none
has a colour that is not between those of the texels round it. So nothing gets
detail that was not there, and from afar all looks as it did.

They are made as they are first drawn, on three threads beside the game, which
draws its own until then: on a desktop computer about a second for a new place
at 2x, and three or four at 4x.
Each is made once, and kept for as long as pictures are. The textures of
Carmina Gadelica's square take 22 MB of the graphics card's memory, 64 MB at 2x
and 192 MB at 4x.

The text is not a texture of the disc's, and stays as it is.

## For the port

`Assets::stand` asks `Packs::find` once for each texture and palette as it is
first drawn, with the texture's name, its palette's and the checksum:
`piney_data::texture::crc`, the CRC-32 (zlib's) of its RGBA8 pixels as the port
decodes them, the top row first, alpha 0x80 as 255. Without a mod that has
textures nothing is summed.

What stands for a texture is a `Stand`: a picture by its path, or the texture
larger, by the hash of its texels. The texture holds it beside its own texels
(`GpuTex::stand`), and its size stays the disc's, so nothing the game works
out from it changes. `Textures::pictures` keeps what was made by its `Stand`,
one for all the textures it serves, through scene changes and cut scenes.
`Makers`' three threads make them; `--shot` and `--webp` wait for each
(`Pictures::waits`), so that their pictures are the same every time.

Sampling is where a picture differs from a texture:

- It is always read by one of the two smooth samplers
  ([renderers.md](renderers.md)).
- The game reads its 2D art unfiltered, each pixel's top left corner in the
  texel it shows. Read smoothly from there a picture lies half a pixel off and
  blurs, so it is read from the pixel's middle (`Params::MIDDLE`).
- Those sheets have no space between their parts, and a smooth read at the edge
  of one brings in its neighbour: a line across the town maps. So a read ends
  where the part a primitive shows does, by half of what the pixel covers or half
  a texel, whichever is more (`Params::WITHIN`, the part in `VOut.region`). In an
  enlarged sheet the last texel's parts have some of the neighbour too, and only
  together its colour, so there it is half a texel of the game's
  (`Params::DOUBLED`).

`the_games_own_textures_brought_back_make_its_picture` holds all of it to the
game: a whole disc's textures exported and brought back make a dungeon's
picture to a mean of 1.0 in 255 a channel and a town's with its map to 2.7, the
rest being the smooth reading. Pictures all of green cover everything but the
text, the marks and what the fog colours. Without them the frame is the game's
to the byte.

**Converting a pack** (`extra::convert`): every picture and every texture is made
32 x 32 cells small, each cell its mean colour, weighed by the alpha, and its
alpha as a share of the picture's greatest (`Look`). The distance of two is the
root of their mean square, of 255. A picture goes to the nearest texture of its
proportions, at most 10 from it, and to those within 1 of that; a texture takes
the nearest picture. All of a pack is one way up, decided by the most of it.
Measured with 16 cells on Infection's 4,899 different pictures, 400 of them made
larger were 0.3 from their own as a rule and never past 5.5, and the nearest other
was at 20 as a rule. `a_pack_for_an_emulator_is_known_by_its_looks` remakes 330 of
the disc's textures as such a pack has them and gets 329 back under their own
names, the last under a twin's.

**Enlarging** (`piney_render::enlarged`), a doubling at a time:

1. Catmull and Rom's cubic between the texels.
2. Twice: where the light changes, and which way, from the slopes round each
   texel (their structure tensor); smoothed along that edge, and drawn together
   across it, each side to its own. The alpha counts as light, so a leaf's
   outline is an edge as well.
3. After each step what the four parts' mean is off by is given back to them, and
   each channel is held between the least and the most of the 3 x 3 texels round.

A texture whose last line is as like its first as lines side by side are goes on
there, and is worked out as it is tiled.

`an_enlarged_texture_is_close_to_the_real_one` measures it: 53 of the disc's
textures at half their size and enlarged again are 30.9 dB from what they were,
29.0 dB as the graphics card reads between texels. The other ways that were
tried are in the worklog.
