---
number: 860
title: The fog on a mod's own models is worked out in each pixel
date: 2026-12-28
area: render
files: crates/piney-render/src/canvas/resolve.rs, crates/piney-render/src/canvas/pixel.wgsl, crates/piney-render-classic/src/convert.rs, crates/piney-render-modern/src/mesh.wgsl, crates/piney-game/src/session/tests/props.rs
---

# 860. The fog on a mod's own models is worked out in each pixel

A mod's own ground lay in the fog as a sheet of plain fog colour, or with wide bands of it, where the
game's beside it was clear. The try-out of Lia Fail as a town showed it: a paddock drawn as one square
was the blue of the sky under Kite's feet.

VU1 works the fog out at the corners of a triangle, `trunc(clamp(b + a * w))`, and the GS spreads that
number over it in a straight line on the screen, with no thought for depth. The port does the same: it sends the number times
w, and the pixel divides it again. For the game's triangles, a step or two wide, that is right and
nobody sees that it is not the fog of that depth. A square of 40 m that passes under the camera has a
corner behind it and one far off. The first has no place on the screen for the line to begin at, and what is in between is
fogged by it.

A model of a mod's own now has its fog worked out in each pixel
([[crates/piney-render/src/canvas/resolve.rs]], `EVEN_FOG` in `pixel.wgsl`), between the same two
ends and in the same steps of one. Both renderers do it. The game's own models are drawn as they were,
bit for bit: theirs is the PS2's fog, faults and all. A mod's author could have cut the floor into small
squares, as the game's had to, but nothing told them so, and it costs what the game's had to pay.

`a_floor_of_two_triangles_lies_in_the_fog` draws one floor of 80 m, once as a single square and once
as 160 by 160, in both renderers: the shades of the two are within 5 of 255 of one another over 35,469
pixels. With the fog as it was, the test fails.

**Still unknown:** nothing.
