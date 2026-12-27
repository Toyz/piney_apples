---
number: 771
title: Smooth far textures, from the smaller copies the game never reads
date: 2026-12-26
area: render, format, tooling
files: crates/piney-render/src/canvas/textures.rs, crates/piney-render/src/assets.rs, crates/piney-data/src/texture.rs, crates/piney-game/src/session/tests/smooth.rs
started: 2026-12-25T23:56:20-07:00
took: 1h
---

# 771. Smooth far textures, from the smaller copies the game never reads

The game reads every texture at its full size however far off it is
([[770]]), so the far end of a floor picks a few of its texels a pixel and
shimmers as the camera moves. A new setting, `smooth_far_textures`, off by
default, lets models read smaller copies of their textures there, blended
between two sizes and up to 16 times along a slant. It is the canvas's work,
so both renderers have it. The HUD, the text, the effects and the
frame-buffer copies are read as before.

The copies are the disc's own first. Which files carry them, by the start of
their names, on Infection (Quarantine is the same but for a few):

| files | with levels | without |
| --- | --- | --- |
| `field*`, the fields | 704 | 44 |
| `sd*`, the dungeons | 932 | 110 |
| `cw*`, the weapons | 350 | 11 |
| `town*`, `bg*` | 0 | 697 |

So whoever made the textures expected the levels to be seen where the ground
runs to the horizon, and the K that `ccDrawEnv::Reset` sets keeps all of them
unread. After the file's last level come made ones, each the mean of the one
before's 2x2 texels, down to 1x1; the viewer already made them that way, and
the function is now `piney_data::texture::mip_chain`, used by both.

## Does it help

What a pixel of a far texture ought to show is the mean of all it covers. So
`smooth_far_measured` draws one frame of each of the timing test's twenty
places at 8 times the size, averages it down, and asks how far the game's
picture and the smooth one are from it, over the pixels the setting changes.
All twenty come closer, by 7 % (Mac Anu) to 28 % (Corbenik's third form).
With the discs' own levels alone, tried first, they came closer too, but by
less in every place, the towns' far floors above all, so the made ones
stayed. No halo or thinned cut-out was seen in the pictures looked at, four
of the places.

`smooth_far_textures_come_closer_to_the_averaged_picture` holds it for a
dungeon and Carmina Gadelica, and that the picture is the game's again to
the byte with the setting off.

The first run of the measure had the bosses' pictures five times farther off
with the setting than without. That was the measure: a boss's frame blends
in the picture before it, which for one of the three was still another
setting's. An empty frame before each put it right.

**Still unknown:** what reading up to 16 times along a slant costs a real graphics card; all of this was drawn on Mesa's CPU driver.
