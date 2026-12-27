---
title: The two renderers, Classic and Modern
status: partial
volumes: all
covers: piney_render::Renderer, piney_render::ModelDraw::finest, piney_render::canvas (Canvas, Step, Draw, Shape, Call, Written, Textures, shadow), piney_render::canvas::pixel (Stage, PipeKey, Params, Carried, pixel.wgsl), piney_render::buffer::Growing, piney-render-classic (Gs, convert), piney-render-modern (Modern, Meshes, round::Sides, mesh.wgsl, prim.wgsl), piney_game::render::Kind, the renderer and rounder_characters settings rows, session::tests::two_renderers, session::tests::rounder, session::tests::frame_times
worklog: 706, 716, 717, 769, 770, 771, 775, 776, 783, 803
---

# The two renderers, Classic and Modern

The game hands a renderer one `Frame` at a time: what it asks the GS to draw,
in order ([the model draw path](../engine/render.md)). `--renderer classic` or
`modern` picks which one draws it; Classic is the default. Both give the same
picture, Classic by working every vertex out on the CPU as VU1 did, Modern by
keeping the meshes on the graphics card and running VU1's programs there; the
exceptions are Mac Anu's light copies and, when asked for, rounder characters
(both below). Nothing a renderer does goes back into the game.

| crate | what it holds |
| --- | --- |
| `piney-render` | the `Frame`, the files it names, the `Renderer` trait, the shared `Canvas` and the presenter |
| `piney-render-classic` | `Gs`: vertices on the CPU (`convert`), sent every frame |
| `piney-render-modern` | `Modern`: meshes kept (`Meshes`), vertices in `mesh.wgsl` and `prim.wgsl` |

Only `piney_game::render::Kind` names either; the rest of the port knows the
trait.

## What they share

The `Canvas` holds everything but geometry: the frame buffer and the Z
buffer, the textures, the frame-buffer copies, the shadow packets and the
GS's pixel stage (`pixel.wgsl`). A renderer draws a frame in three moves:

1. `Canvas::steps` resolves the frame's commands: for each draw its texture,
   palette, sampler, blend, depth test and pixel word, and between them the
   copies and shadow packets, in the game's order.
2. The renderer works out each draw's vertices, its own way. An `FB_ONLY`
   draw is drawn twice, its passing pixels first (`Draw::fb_only`).
3. `Canvas::draw` runs the steps in that order, calling back for each draw.

Every vertex stage ends in `pixel.wgsl`'s `VOut`, so a pixel comes out the
same whoever worked its triangle out.

The canvas's own buffers are kept from frame to frame: a copy's texture serves
the next frame when its size is the same and the copy fills it, and all of a
frame's shadow passes read one uniform buffer and one polygon buffer.

`Renderer::keep` puts the finished picture aside, a copy on the graphics card,
and frames draw it as `TexRef::Kept` until one does not. The quit prompt shows
the game's picture under its window that way, at any render scale for the price
of one sprite.

A texture may have a player's picture in its place, or itself enlarged
([textures.md](textures.md)). The draw is resolved as ever, in the texture's
own size; only the texture bound, its sampler and, for the 2D art the game reads
unfiltered, where in a pixel it is read are others.

## The picture on the window

`Presenter` puts either renderer's frame buffer on the window. How it reads
it depends on how many of the buffer's pixels a window pixel covers:

| | read as |
| --- | --- |
| one or fewer | sharp bilinear: each pixel a solid block, only the seams blended |
| more than one | the mean of all it covers, each by how much of it is covered |

So a render scale past the window's own size is the port's anti-aliasing.
At 4 in a 1024 x 896 window every window pixel is the mean of four, at 8 of
sixteen, and it smooths every edge there is: a triangle's, one the alpha test
cuts out of a texture, and a shadow's. The two rules agree at one pixel to
one, and a scale up to the window's size looks as it did.

Multisampling was weighed and left out: it smooths triangles' edges only.
What the alpha test cuts out of a texture would stay stepped, and the
frame-buffer copies and shadow packets, which read the picture and its Z
half way through a frame, would each need it resolved first.

## Smooth far textures

Not the game's, and off unless asked (`smooth_far_textures`). The PS2 reads
every texture at its full size however far off it is
([texture filtering](../engine/render.md)), so the far end of a floor picks
a few of its texels a pixel and shimmers as the camera moves. With the
setting on a model's texture is sent with its smaller levels, and is read
between two of them, up to 16 times along a slant:

- the disc's own first: fields, dungeons and weapons carry two or three;
- then the mean of each 2x2 texels, down to 1x1
  (`piney_data::texture::mip_chain`), for towns and the rest.

What the EE draws itself (the HUD, the text, the effects) and the
frame-buffer copies are read as before. The files' textures take a third
more memory.

`smooth_far_measured` compares it with the same frame drawn at 8 times the
size and averaged down, over the 20 places of the timing test. Of the pixels
it changes, the mean of a channel's distance from that picture:

| | the game's | smooth |
| --- | --- | --- |
| a dungeon | 3.74 | 3.26 |
| a field | 3.86 | 3.54 |
| Mac Anu | 5.97 | 5.56 |
| Carmina Gadelica | 12.24 | 10.58 |
| Corbenik's third form | 5.04 | 3.65 |

All 20 come closer, by 7 to 28 %.

## What Modern keeps on the GPU

| buffer | holds | sent |
| --- | --- | --- |
| mesh corners | three vertex numbers a triangle | once, on the mesh's first draw |
| mesh vertices | 24 bytes: position, normal, colour, ST | once |
| mesh influences | 20 bytes: a skin vertex in one bone's space, its normal, node and weight | once |
| matrices | each model's: to the screen, its nodes', and when lit the nodes' into the object's space | every frame |
| objects | each model's lights and depth fog | every frame |
| mesh draws | 64 bytes a draw: where its mesh and matrices are, its pixel word, fog, alpha, UV scroll, pieces a side | every frame |
| written vertices | meshes the EE wrote over this frame | every frame |
| prim vertices, prims | the EE's own primitives as it sent them | every frame |

Each is a `Growing`: it starts at 64 KB and is made again at the next power of
two when it must hold more.

A mesh is known by the file read, the model and the mesh's number. One the EE
wrote over (`VertexEdits`: water, a field's ground) is sent with the frame the
first time; if the same edits are drawn in another frame its vertices are kept
until 120 frames after the last draw. Morphed meshes always go with the frame.
When more than 65,536 kept vertices are no longer drawn, everything is let go
and sent again as it is needed.

`mesh.wgsl` does what `convert::mmat` does on the CPU: the bone and skin
programs' blend, the lights, the fog by depth, and the triangles VU1 drops or
cuts at the near plane ([culling and clipping](../engine/render.md)). To know
whether its triangle is dropped a vertex works out all three corners.

## What Modern draws finer

`ROOTTOWN01::DrawObj` ([what the town draws](../engine/field-game.md)) swaps
two of Mac Anu's districts for light copies when the camera is well north of
them, the gate one arrives at included:

| row | light copy | triangles | stands for | triangles |
| --- | --- | --- | --- | --- |
| 29 | `MDL_obj_02lod` | 3,879 | row 11, `MDL_obj_02` | 6,777 |
| 30 | `MDL_obj_05lod` | 1,062 | row 8, `MDL_obj_05` | 3,676 |

A copy has its full model's place, pass, blend and materials, mesh for mesh, on
all four discs and in crisis. So its draw names the full model
(`ModelDraw::finer`, from `ModelsDef::light`), Classic draws the copy as the
game did, and Modern takes the full model's meshes under the same draw
(`ModelDraw::finest`). There is no other lighter copy of anything on the discs.
It hardly shows: walking south from the gate, the two renderers' pictures are
as close as anywhere else.

## Rounder characters

Not the game's, and off unless asked (`rounder_characters`); Classic draws the
same with it on. The discs have one model a character, for the fields and the
cut scenes alike, so there is no finer one to draw. Modern makes the ones there
are rounder: every triangle of a lit body (a bone's or a skin's mesh) becomes a
cubic patch, its sides bent to stand square to the normals stored at its
corners (Vlachos and others, "Curved PN Triangles", 2001). `mesh.wgsl` does it
in the vertex stage, after the bones: the patch is drawn as n x n triangles,
their STs shared out evenly and their light worked out at every new corner.

- A side bends only where the triangles on both sides of it have the same
  normals at its ends, or opposite ones (a cloak drawn once for each face). A
  hard edge, a hem and the seam to another model stay straight, so no gap
  opens between two triangles (`piney_render_modern::round`, worked out on a
  mesh's first draw, a bit a corner in the mesh corners). Vertices are at one
  place when they follow the same nodes by the same weights. On each of the
  eight discs 91 or 92 % of the bodies' sides bend (`sides_that_bend`).
- It leaves its chord at a slope of no more than a half at either end.
- A new corner moves on the picture only: its depth is that of its place on
  the flat triangle, so what lies over what is as in the game, and an arm that
  swells does not come through the plate on it.
- n is 1 to 5, the square root of a fifth of the pixels a middling side of the
  model covers, by its distance and the render scale: a body far off costs
  what it did.
- A triangle partly outside the view is dropped or cut as before, by its flat
  corners.

At twice the PS2's size the bodies of the timing test's 20 places take two to
four times the vertices, 112,000 at the most, and cover 0.5 to 3 % more pixels
(`rounder_measured`). `rounder_characters_have_no_gaps` draws a town's and a
field's alone: no more of what is behind shows through than before, and with
the setting off again the picture is the game's to the byte.

## How close the pictures are

`two_renderers` draws the same frames with both and counts the pixels a
channel of which is more than 2 off. Twenty places on the four discs, 20
pictures each over 200 frames, 512 x 448, Mesa's CPU driver, the light copies
drawn by both:

| | pixels off, of 229,376 |
| --- | --- |
| median of a scene | 0 to 18 |
| most in any picture | 253 (0.11%, Mac Anu) |

Two things differ, and both renderers are as right as each other in them:

- an edge that falls on a pixel's centre, which rounds one way on the CPU and
  the other on the GPU (a dungeon floor's seam along a row of pixels);
- two surfaces at one depth, such as the ornaments on the towns' gates, which
  speckle in both, each in its own pattern.

Mesa's CPU driver (lavapipe) adds one of its own. It interpolates `fog_f`,
which is `@interpolate(linear)`, wrongly on some triangles the screen's edge
cuts, and paints them black, not the same ones for both renderers. The table
was made with `perspective` in its place. The shader keeps `linear`: that is
how the GS interpolates F.

## What a frame costs the CPU

The draw's encode on the game's thread, `session::tests::frame_times` over the
same 20 places, 300 frames each, the median of each:

| | Classic | Modern |
| --- | --- | --- |
| lightest scene (Lia Fail) | 0.63 ms | 0.15 ms |
| Mac Anu | 3.11 ms | 0.53 ms |
| a field | 2.32 ms | 0.53 ms |
| heaviest for Classic (Net Slum) | 5.01 ms | 0.33 ms |

Modern takes between a third and a fifteenth of Classic's time. A scene's first
frame is its slowest, 15 to 66 ms on the CPU driver against 8 to 46: that is
when the meshes are sent and the pipelines made.

By draw distance, the harder of the two fields, the median of 120 frames
(`PINEY_REACH=N`; the step is the same game's, and draws more):

| | draws | step | Classic's encode | Modern's encode |
| --- | --- | --- | --- | --- |
| 100 % | 451 | 1.5 ms | 1.9 ms | 0.6 ms |
| 150 % | 728 | 2.0 ms | 3.5 ms | 1.0 ms |
| 200 % | 1,103 | 2.4 ms | 5.9 ms | 1.3 ms |
| 300 % | 2,166 | 3.2 ms | 8.0 ms | 2.3 ms |

## The checks

`tests/same_picture.rs` in `piney-render-modern` compares the primitives, at
one, two and three times the size, and needs no disc.
`two_renderers::a_town_is_the_same_picture` compares Mac Anu, and
`modern_draws_the_full_models` counts the triangles of its light copies. Any of the
game's own picture tests runs on Modern with `PINEY_RENDERER=modern`.

## Unknown

- What a frame costs the graphics card itself, on a real one: the times here
  are the CPU's.
- Whether the gates' speckle is in the PS2's picture: it depends on which of
  two surfaces the GS's Z puts in front.
