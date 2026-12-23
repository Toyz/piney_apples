---
number: 717
title: Modern draws Mac Anu's full districts where the game drew light copies
date: 2026-12-23
area: render, world
files: crates/piney-world/src/town/mac_anu.rs, crates/piney-world/src/systems/statics.rs, crates/piney-render/src/frame.rs, crates/piney-render-modern/src/meshes.rs, docs/port/renderers.md
took: 35m
---

# 717. Modern draws Mac Anu's full districts where the game drew light copies

Two of Mac Anu's districts are drawn as light copies from where one arrives,
and Modern now draws the full ones there. Classic draws what the game did.

[[716]] counted every model on the discs and found these to be the only lighter
copies of anything: `MDL_obj_02lod` for `MDL_obj_02` (3,879 triangles for
6,777) and `MDL_obj_05lod` for `MDL_obj_05` (1,062 for 3,676).
`ROOTTOWN01::DrawObj` (INF gcmn 0x004224c0) swaps them in when the camera's y is
past 1600 to 2400, which the gate plaza's 4900 to 6900 is, so it is the first
view of the town that has them.

Which model to draw had to stay the renderer's choice: the list of what the
game drew is what its own code is checked against. The first plan was to put
the full model's whole draw beside the copy's. The discs made that
unnecessary. A copy has the same six meshes in the same order as its full
model, with the same materials, blend, scale and place, in `town01` and
`town01d` on all four discs. So the draw only carries the full model's number
(`ModelDraw::finer`), and Modern takes that model's meshes under the state
resolved for the copy.

`town::mac_anu`'s `light_copies_stand_for_full_models` holds the pairing on
every disc, and `two_renderers::modern_draws_the_full_models` that Modern draws
5,512 more triangles from the gate and Classic none.

To look at, it changes next to nothing. Kite walked south from the gate for
1,100 frames in both renderers at twice the size, with the CPU driver's fog
fault of [[716]] set aside: of 917,504 pixels at most 1,011 differ by more than
8, and that picture's are the gate's ornament speckling, not a district. The
game makes its swap where it does not show. What this buys is that nothing
Modern draws is a copy made to save a PS2's triangles, whatever camera comes
later.

**Still unknown:** nothing. Finer characters than the discs hold are not a
question but a choice, listed as extras in plans/modern.md.
