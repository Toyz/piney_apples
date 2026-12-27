---
number: 788
title: A published PCSX2 pack, and what it showed the converter
date: 2026-12-26
area: render, tooling
files: crates/piney-game/src/extra/convert.rs, crates/piney-game/src/extra/convert/look.rs, docs/port/textures.md
supersedes: 777
resolves: 777
started: 2026-12-26T13:24:50-07:00
took: 25m
---

# 788. A published PCSX2 pack, and what it showed the converter

The pack GH 94 asks about (Krizalid's, for the four parts and Fragment: 7,230
pictures, all DXT5) was converted against a build of the four American discs.
[[777]] had only tried packs made here. It found textures for 3,830 pictures and
got three things wrong that those had not shown.

| | pictures with a texture | textures with a picture, of 6,162 |
| --- | --- | --- |
| as [[777]] had it | 3,830 | 4,179 |
| 128 or 255 as opaque, more cut off | 4,410 | 4,780 |
| within 14, the patterns agreeing | 4,556 | 4,926 |

Of the 2,674 left out 2,239 are round portraits of Fragment's characters, which
none of the four discs has.

## Opaque is not the greatest alpha

A look took the alpha as a share of the picture's greatest, to be the same
whether 128 is opaque or 255. An enlarger that sharpens goes past the mark at an
edge: the greatest alpha of these pictures is 143 to 178 where 128 is opaque, a
few specks of it, and the whole picture counted as a tenth to a third too faint.
Of 663 refused pictures that are plainly a texture of ours, 380 are within 5 of it
and 175 more within 10 once 128 is taken as opaque and what is past it cut off.

So a picture is looked at twice, with 128 and with 255 as opaque, and the nearer
one counts. That also says whether its alpha has to be doubled, which was guessed
from the mean alpha before.

## How near is near enough

Every accepted pair was measured again and the furthest looked at side by side. At
10 they are all right; the refused ones at 10 to 14 are too, but for a few. From 15
on there are other things among them: Fragment's people in clothes of the same
cut, circuit floors beside our grass.

Distance alone does not tell these apart. How far the patterns agree (the
correlation of the 32 x 32 cells, each channel about its own mean) does: of 308
refused pairs within 26, those that have nothing to do with each other are at 0.5
at most, those of the same layout at 0.7 and more, with nothing between. The
limit is now 14, and the patterns must agree by 0.6. That also threw out the only
two wrong ones among the 4,780: the lettering "Judgement" and "Data Drain", which
an empty panel had been given to.

What lies further off is not guessed at. `left-out.txt` names the nearest texture
of a picture with its pattern, so whoever wants it can name the file by hand.

## A texture that is seen nowhere

Two textures are clear all over. A look takes the colours of such a one as if they
were seen, to have something to compare, and a plain white picture went to both:
white boxes where the game shows nothing. A clear one is now like no picture that
is seen.

## Looked at

Mac Anu and Dun Loireag on Infection, a field on Mutation, a dungeon on Outbreak
and the item window on Quarantine, with the pack and without: Kite stands in the
same place at the same frame, the floors, walls, chests and icons are finer. A
thin line at the edge of the map's buttons is the pack's: where the game's texture
has alpha 0 beside the next sign, the enlarged one has 26 and 90.

The conversion takes about three minutes and writes 4.0 GB of PNG.

`a_pack_for_an_emulator_is_known_by_its_looks` now has the specks, and
`a_look_is_the_same_at_any_size` the clear texture and the patterns.

**Still unknown:** how such a pack runs on a real graphics card: textures of up to 2048 x 2048 were only drawn on the CPU's driver
