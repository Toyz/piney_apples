---
title: Fog and light as a mod wants them
status: solid
volumes: all
covers: piney_rules::Air, the action Air, Book::air, piney_mods::air, piney_world::town::TownLights (air, depth_of, aired, over_sky, behind, coloured)
worklog: 817, 821
---

# Fog and light as a mod wants them

Not the game's. A [mod](mods.md) can fill a town, a field or a dungeon with a fog of its
own, hide the sky in it, and change the light on everyone who stands there: a night too
dark to see across, a snowstorm, a red room.

```lua
function arrived(e)
    if e.at.what == "Floor" then
        air({ near = 100, far = 2500, most = 100, colour = { 0, 0, 12 }, light = { 70, 70, 100 } })
    end
end
```

`air` can be called at any hook. It holds until the place is left (a dungeon's floor is
one, with all its rooms), the rule is switched off or a rule calls it again; `air({})` is the game's own. What it was before does not
count: the table says all that is other than the game's. A save state has it.

| field | what |
| --- | --- |
| `near`, `far` | how far from the camera the fog begins to thicken, and where it is thickest. Kite stands about 1,000 from it, and is 160 high |
| `least`, `most` | how much it hides, in a hundred: of what is nearer than `near`, and of what is farther than `far` |
| `colour` | `{ r, g, b }`, each 0 to 255 |
| `sky` | how much of that colour lies over the sky, in a hundred. Without it the sky is clear behind the fog |
| `light` | what the light on people, foes and what they carry is multiplied by, `{ r, g, b }`: 128 is as it is, 0 none, 255 twice as much |

What is left out is the place's own. To compare, a usual field has `near` 500, `far` 6,800
and `most` 85 on Infection (`fog` in `field.toml` of the
[exported tables](tables.md)), a dungeon's room ends its fog at 2,000 to 7,000, and Mac Anu
has 1,000, 7,500 and 85.

**The land has its light painted on**, and `light` does not reach it. `least` does: with
`{ least = 50, colour = { 0, 0, 0 } }` all there is is half as bright.

The display, the map and what a [mod draws](screen.md) are in front of it all. The port's
draw distance moves the game's fog out with it; `near` and `far` of a mod stay where the
mod has them.

**A change that takes its time**: call it on each frame.

```lua
function screen_drawn(e)
    local t = (this.run or 0) + 1
    this.run = t
    air({ far = math.max(2000, 9000 - 50 * t), most = 95 })
end
```

## In the port

The rule's `Air` is in the [book](rules.md), and `World::step_into_with` puts it beside the
area's lights each frame (`TownLights::air`), as the draw distance is put there. The fog of
towns, fields, rooms, story maps, characters and effects all comes out of
`TownLights::depth_of` and `TownLights::aired`, which lay it over the `SetFog` of the place;
`light_matrix` ends in `TownLights::coloured`; the sky's clumps (`systems::sky`,
`systems::lake_sky`) are blended by one amount, as `ccChar::Draw` does for a character hit,
and the layers of it that add light, an aurora or lightning, go out by as much;
and what the frame is cleared to follows (`TownLights::behind`, and in a dungeon the colour
itself, since there the game clears to its fog).

Still the game's: the sun's glare, clouds and rain that are sprites, and the pieces of a
story map that hang outside its sky.

`session/tests/own_air.rs` holds it on four discs.
