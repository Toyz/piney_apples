---
number: 858
title: Where a mod's ground may be left, and a bridge over the end of a floor
date: 2026-12-28
area: world, script
files: crates/piney-world/src/shape.rs, crates/piney-rules/src/ground.rs, crates/piney-mods/src/models.rs, docs/port/spots.md
---

# 858. Where a mod's ground may be left, and a bridge over the end of a floor

Where a mod's ground is fenced ([[854]]), its recipe can name places at which it is not:
`gaps = [{ x = 0, y = -1200, within = 220 }]`, from where the thing is put and growing with its
size. No wall is made there ([[crates/piney-world/src/shape.rs#fence]]), and one may go over
the edge.

The fence looks for another floor of the same thing beyond an edge, and leaves the edge open
where there is one. A bridge that is a thing of its own, or the ground of the disc's that goes on
where the mod's ends, is none of the thing's, so the two were walled off from one another. Feeling
for the floor of everything in the place while the fence is made would see them, but the fence is
made once for a model, by its name and size, before it is known what will stand beside it, and a
thing put there later would leave its neighbour's fence as it was. So the author says it.

A recipe that has gaps and no fence is refused with a line in the log, as its author must have
meant something else.

The walls are in pieces of 25, and one whose middle is within the gap is left out, so a gap is as
wide as it says to within that. `a_fence_is_where_a_floor_ends_over_nothing` has a gap at a corner, and the
wall that ends short of it.

A bridge that crosses the end of a floor of its own thing met the fence too: 300 high, it stood
up through the bridge's planks, 144 over the bank in the town that showed it, and Kite was held in the middle
of it by nothing one could see. A piece of the fence is now no higher than the next floor over it that is
no step up from there, more than 105 (`a_fence_ends_under_a_bridge`).

**Still unknown:** nothing.
