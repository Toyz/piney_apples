---
number: 770
title: A picture drawn larger than its window is averaged down
date: 2026-12-25
area: render, engine, format
files: crates/piney-render/src/present.rs, crates/piney-render-classic/src/lib.rs, crates/piney-game/src/settings/table.rs
started: 2026-12-25T23:17:33-07:00
took: 39m
---

# 770. A picture drawn larger than its window is averaged down

A render scale past the window's own size did not smooth a single edge. The
presenter read the frame buffer through one bilinear sample, which is four
texels whatever the buffer's size, so at 8 times the size in a 512 x 448
window 60 of the 64 pixels drawn for each of the window's were thrown away
and the edges stayed stepped. It now takes the mean of every pixel a window
pixel covers, each by how much of it is covered
(`present.rs`, `mean`). That is the port's anti-aliasing, for both renderers.

Up to one pixel to one it reads as before, sharp bilinear ([[769]]'s pictures
and every one before it are drawn that way): the mean over a window pixel's
footprint is what sharp bilinear works out when the picture is enlarged, so
the two rules meet at 1 and there is nothing to choose in the settings.
`present_averages_a_picture_larger_than_its_window` puts a white edge a
quarter into a window pixel and reads back three quarters white, at scales 4
and 8 on a 512 x 448 window and at 8 on 1024 x 896.

## Why not multisampling

It smooths the edges of triangles, and what the alpha test cuts out of a
texture is not one. The frame-buffer copies and the shadow packets read the
picture and its Z half way through a frame, so each would need the samples
resolved first. And the pixel stage writes its own depth (the GS's
rounding), one for all of a pixel's samples, so where two surfaces meet the
seam would stay stepped too. A larger picture averaged down has none of
these cases. This was weighed on paper, not built and measured.

## The smaller texture levels are never seen

The other half of the plan's line was texture levels "where the game sampled
nearest". It does not sample nearest. Of Infection's 4,306 textures 2,160
carry two or three smaller levels, and the port sends only level 0, so the
question was whether that is wrong. `ccDrawEnv::Reset` (INF
SLUS_202.67:0x001054d0) calls `SetMipmapMode(1, 5)` and `SetMipmap(0xff18,
0)`: bilinear when near, between two levels when far, with K = -14.5. The
level is `log2(w) + K`, so the first smaller one begins past w = 23,170.
Neither setter has another caller, in the main program or in any overlay, and
the other three discs' Resets pass the same numbers (MUT 0x001054e0, OUT
0x00105720, QUA 0x001054f0).

A probe put into Classic for the purpose, and taken out again, noted the
farthest w and the number of levels of every textured model over the twenty
measured scenes, 12 frames each. What lies past 23,170 is skies, the towns'
backdrops and the bosses' arenas, and every one of those textures has level 0
alone. The textures with smaller levels that are seen farthest off are the
field's ground, at 8,621. So level 0 everywhere is the game's picture. At the
longest draw distance ([[769]]) the ground ends at 22,800, just short too.

Reading the discs' own smaller levels sooner would calm the far ground's
shimmer. That would not be the game's picture, so it can only be a setting.

**Still unknown:** whether an event's scene draws a texture with smaller levels past 23,170 units, where the GS would read them and the port does not; the probe saw places one plays in, not events.
