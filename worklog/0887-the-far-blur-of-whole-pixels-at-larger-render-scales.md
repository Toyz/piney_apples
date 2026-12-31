---
number: 887
title: The far blur, of whole pixels at larger render scales
date: 2026-12-30
area: render
files: crates/piney-render/src/canvas/shrink.rs, crates/piney-render/src/canvas/resolve.rs, crates/piney-render/src/canvas/mod.rs, crates/piney-render-classic/src/lib.rs
started: 2026-12-30T18:28:08-07:00
took: 2h 13m
---

# 887. The far blur, of whole pixels at larger render scales

EndtimeWarrior wrote on issue 94 that the far part of a field flickers. The game blurs what is far away
with the frame itself, shrunk to 256 x 128 and to 128 x 64 ([field.md](../docs/engine/field.md)), and each
texel of the small picture is read from the four pixels at its middle. That is what the PS2 does, and on
its own frame the four stand for 7 or for 28. Of a frame drawn four times as large they are four of 112
or of 448, and which thin edge falls on them is another with every step of the camera.

For `TexRef::ScaledFrame` a frame drawn larger is now first brought back to the game's own size, each
pixel the mean of what it was drawn as (`canvas::shrink`), and read from there as at scale 1. At scale 1
nothing changes.

It is a small gain. Over 24 pictures of a walk, how far each blurred pixel is from the middle of the
pictures before and after it (the blur's own part, as the mean of a channel's second difference):

| | a field | a field of level 3 or more |
|---|---|---|
| at the PS2's size | 1.700 | 2.217 |
| three times, before | 1.757 | 2.282 |
| three times, now | 1.648 | 2.108 |

So it was 3 % livelier than at the PS2's own size and is 3 to 5 % calmer now. The far picture with the
blur on it is about 4 % calmer than before. The rest of what moves there is the game's own.

## Checked

`a_scaled_frame_is_of_whole_pixels_of_the_games`: a frame of which every pixel of the game's is a
quarter red shrinks to a quarter red (64), where it gave 128 before. All the game's tests with the
discs, and those of the other crates.

**Still unknown:** whether this is all the reporter saw. They were asked to look again.
