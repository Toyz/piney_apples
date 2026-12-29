---
number: 803
title: The quit prompt copied and summed the whole picture every frame: the renderer keeps it now (#110)
date: 2026-12-26
area: ui, render
files: crates/piney-game/src/extra/quit.rs, crates/piney-render/src/canvas/mod.rs, crates/piney-render/src/canvas/textures.rs, crates/piney-render/src/canvas/resolve.rs, crates/piney-game/src/session/tests/quit_picture.rs, crates/piney-render-modern/tests/same_picture.rs
started: 2026-12-26T21:18:30-07:00
took: 15m
---

# 803. The quit prompt copied and summed the whole picture every frame: the renderer keeps it now (#110)

Issue #110: with Escape's quit prompt open everything crawls, wherever it is opened.

The prompt shows the game's last picture under its window. It read that picture back
from the graphics card once, at the render scale's size, and gave it to the renderer
as one of the frame's uploads, on every frame. The renderer knows an upload by the sum
of its bytes, so that one like it is not sent twice. Nothing was sent twice, but each
frame of the prompt copied the whole picture and then summed it to find that out. Both
grow with the square of the render scale. The two steps alone, on this machine:

| render scale | picture | a frame |
| --- | --- | --- |
| 1 | 0.9 MB | 0.2 ms |
| 4 | 14.7 MB | 3.6 ms |
| 8 | 58.7 MB | 29 ms |
| 8, wide | 78.2 MB | 45 ms |

The desktop has 16.7 ms for a frame. One that comes late owes two at the next redraw,
which costs twice as much, so past that line it only gets worse. At scale 1, where the
prompt was made ([[620]]), none of it shows.

Now the renderer keeps the picture itself: `Renderer::keep` copies the frame buffer
into a texture on the card, and `TexRef::Kept` draws it, until a frame comes that does
not. The prompt's frame is one sprite and the window's few lines of text at any scale,
and opening it no longer waits for a read-back. The sprite reads the middle of each
pixel at the scale it was kept at, unfiltered, so the picture is the game's to the byte
at 1, 2 and 3 (`a_kept_picture_comes_back`, on both renderers); the same texture
through the linear filter, which the prompt used, comes up to 4 of 255 off. `the_quit_prompts_frames_are_as_cheap_at_any_scale`
holds the prompt itself to under 100 kB of uploads a frame at 1 and at 4, to the game's
picture around the window, and to the game's picture again once it is closed.

Issue #111, from the same player, asks why a cap of 60 or 120 leaves the game at 30.
It is no fault: a cap takes pictures away and adds none, and The World runs at 30 as on
the PS2. The setting said so in words that could be read the other way; now it gives
the two numbers.

**Still unknown:** which render scale the player of #110 has, and whether the prompt is smooth for them now
