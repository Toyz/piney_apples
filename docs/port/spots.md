---
title: Spots and things of a mod's own
status: solid
volumes: all
covers: piney_rules::scenery (Landmark, near), the action ClearScenery, FieldArea::scenery, FieldArea::clear, piney_rules::put (Site, Solid, Thing, Lamp, Point, Circle), piney_rules::ground, piney_world::shape, Hits::own, piney_rules::hook (SpotEntered, SpotLeft, the target Spot), the action Put of a spot, piney_rules::Book (draw_circle, drop_circle, tread), piney_mods::placing (site), World::put_site, piney_world::draw::alone, piney_render::ModelDraw::alone
worklog: 814, 835, 839, 851, 854, 858, 861, 863, 869
---

# Spots and things of a mod's own

Not the game's. A [mod](mods.md) can choose a place on the ground, in a town, a field or
a dungeon, and be told as the player comes to it; it can put something there that the
player looks at with the action button; and a thing of its own can stand there, a
signpost, a well, a statue, that nobody walks through. Chests and people have pages of
their own ([encounters.md](encounters.md), [people.md](people.md)).

## A place to come to

```lua
-- Halfway to the dungeon somebody has dropped something.
function arrived(e)
    if e.at.what == "Field" then
        put_spot({ who = "trail", radius = 250 }, { ahead = 1500 })
    end
end

function spot_entered(e)
    if e.who == "trail" then
        note("Footprints. They go on to the north.")
        send_away("trail")
    end
end
```

`put_spot(spot, place)` may be called at any hook. A place is `{ x, y }` or
`{ ahead, aside }`, as for a chest, on the ground there; or `{ x, y, z }`, held as high as it
says, over the ground or under it. The places a script is told have a `z` as well: how high
the one stands who is there.

| field | when left out |
| --- | --- |
| `who` | what the mod calls it. Another of the same `who`, spot or person, takes its place |
| `radius` | `0`, none. How near is there: `spot_entered` is told once as the player comes within so much of it, `spot_left` as they go out again. Kite is 160 high and 45 wide in these units |
| `name` | none. With a name it can be examined: the name and "Investigate" come up as for a chest |
| `says` | nothing. What is to be read then: a text, or a list of them |
| `solid` | `0`: everyone goes through it. Else nobody comes nearer to it than this; or `"Shape"`, [below](#solid-by-its-shape) |
| `model`, `turn`, `size`, `unseen` | nothing. What stands there, [below](#something-that-stands-there) |
| `shines` | nothing. What light it throws, [below](#a-light) |

A spot has at least one of a radius, a name, a model, a light and something solid.

The two hooks are told **to the mod whose spot it is** and to no other: `who`, and `at`,
the place. Where the player is in it already as it is put there, that counts as coming
in. The one under the pad is who counts, not the others of the party.

**Round a person.** `put_person` takes a `radius` too, and the circle goes where they go:
someone who calls out as Kite walks by, or who is caught up with.

## Something to examine

```lua
function arrived(e)
    if e.at.what == "Town" and e.at.town == 1 then
        put_spot({ who = "stone", name = "Old stone", says = "It is cold." }, { x = 1200, y = 300 })
    end
end
```

With nothing else in the mod, what is in `says` is read in the game's window, a window
after the other. For more, `operate` is told of the button on it: `e.target` is
`{ what = "Spot", rule, who }`, and what the script asks for there comes in the place of
`says`: `say("", "Something moved.")`, or a `menu{ }` to choose from
([menus.md](menus.md)).

`send_away(who)` takes a spot away. They are all gone when the player leaves the town,
the field or the dungeon's room, and when their rule is switched off; `spot_left` does not
tell of that.

To find a place's numbers, stand there and have a script print them, at a `chord` say:
`local p = position(0) print(p.x .. ", " .. p.y)`. They are in the log then
(`piney-apples-data/logs`).

## Something that stands there

```lua
-- In Mac Anu somebody has set up a statue.
function arrived(e)
    if e.at.what == "Town" and e.at.town == 0 then
        put_spot({
            who = "statue",
            name = "Statue",
            says = "Nobody remembers who it is of.",
            model = "statue",
            turn = 90,
            size = 150,
            solid = 60,
        }, { x = 900, y = -1400 })
    end
end
```

`model` is the name of a shape in the mod's folder `models`, made in Blender or one of
the game's own ([models.md](models.md#a-thing-that-stands-somewhere)). It is lit and in
the fog as a person there is, and goes pale as one does where the camera comes close or
is more than some 4,000 units from the place it was put at.

| field | when left out |
| --- | --- |
| `turn` | to the player as it is put. Where its front looks, in degrees: 0 is down the map, along -y, 90 to the right, along x |
| `size` | `100`: as large as it was made, in per cent |
| `unseen` | `false`. It is not drawn, and only `solid` |
| `far` | `false`. It is seen from everywhere and never pale, as the houses of a town are; what is `solid = "Shape"` is so by itself |

A number for `solid` is a ring round the middle, whatever stands there. Kite's
middle stays another 45 away from it, 72 as he runs. With a name the thing is
examined as above, from the edge of what is solid of it; without one it only
stands there. To move it, put it again under the same `who`. It goes at once
with `send_away`, and is gone when the player leaves, as every spot is: put it
at `arrived`.

Where the game already has something, a wall, a stall, a tree, it stands inside it: walk
about and look.

`mods/signposts` is the whole of an example: a signpost in every field, with its model,
turned to the dungeon by `entrance()`, which tells where that is.

## A light

```lua
put_spot({ who = "lantern", model = "lantern",
           shines = { colour = { 120, 220, 255 }, reach = 800, up = 170 } }, { x = 900, y = -1400 })
put_spot({ who = "moon", shines = { colour = { 150, 160, 200 } } }, { x = 0, y = 9600, z = 3600 })
```

What `shines` lights everyone near, people, foes and Kite, and the mod's own things but
for what is `Unlit` ([models.md](models.md)): from its side, and less the farther they are
from it. With a model or without; whoever wants a flicker puts it again on each frame.
A list of them is a whole street's.

| of `shines` | |
| --- | --- |
| `colour` | `{ r, g, b }`, each 0 to 255: how bright it is at the lamp. A town's own daylight is white, 255 of each |
| `reach` | how far it goes, as `radius` counts. Left out, it goes everywhere in the place and is as bright all over: a sun or a moon, which shines from where it is put |
| `x`, `y`, `up` | how far from the place the lamp is, and how high over it; 0 left out. With a `model` they are counted as in it, 100 to a metre of Blender's, its front to -y, and turn and grow with it |

**No more than three lights fall on anyone**, as on a PlayStation 2: the game's own first, then
a mod's in the order they were put, and those for everywhere last. The land has its light
painted on it, and so have the houses, and this does not reach them; nor is there a shadow of
it. The light a place has already can be dimmed or coloured with [`air`](air.md).

## Solid by its shape

```lua
function arrived(e)
    if e.at.what == "Field" then
        put_spot({ who = "lookout", model = "lookout", solid = "Shape" }, { ahead = 1200 })
    end
end
```

With `solid = "Shape"` a thing is for everyone what its model is: they walk on its floors,
go up its stairs and ramps, walk against its walls and in under its roof. The camera stays
on their side of its walls. So a mod can have a house to go into, a bridge, a terrace over a
town.

| of the model | |
| --- | --- |
| a floor | whatever is no steeper than some 50 degrees and faces up. One stands on the highest that is no more than 105 above one's feet; from an edge one is on the next floor below at once |
| a step | up to 50 high: what is lower than that is in nobody's way. A stair can be made as it looks |
| a wall | all that is steeper, from the side it faces. Kite's middle stays 45 from it |
| a passage | wider than 90, or nobody fits; 140 of height is what the walls are felt in |

Faces count from their front alone, as Blender shows it with Face Orientation: a sheet with
no back holds nobody who comes from behind. A floor has to be whole, since who stands over
a gap falls through it. A thousandth of a metre between two boards is one.

The words in a material's name say what a floor is, for the sound of the steps and the dust:

| word | |
| --- | --- |
| `Stone`, `Grass`, `Earth`, `Sand`, `Snow`, `Wood` | as the game's own of that kind; `Stone` when nothing is said |
| `Shade` | who stands there is in the shade |
| `Rail` | the camera looks past it, as past the towns' railings |
| `Nothing` | it is seen and not solid: leaves, a flag, a curtain |

`Dark wood Rail.001` says two of them. A recipe ([models.md](models.md)) says the same under
`[ground]`, by the names of the materials, which for a model of the game's are its pictures':

```toml
# models/plaza.toml: a part of a town of Quarantine's, for one to walk on
file = "town06"
models = ["MDL_sr6flo1"]

[ground]
"TEX_sr6flo_1" = "Grass"
```

A place of its own, a terrace in the sky or a whole town, ends somewhere, and who goes on
from there walks on air. With `fenced = true` in its recipe nobody does: where a floor ends
and there is no other within 105 above and 1,000 below, a wall stands that nobody sees and
the camera looks past, 300 high, or as high as the next floor over it: who goes over a bridge
does not feel the fence of the bank under it. Leave it out for a thing that stands on a town's
ground or a field's, whose stairs end there too. Where another thing's floor begins at the edge,
the fence has gaps: `gaps = [{ x = 0, y = -1200, within = 220 }]`, from where the thing is put.

Up to 8,192 triangles can be solid; a mod that shows more has a plainer shape for that,
`unseen`, in the same place. No more than 32 of them are felt at once, so a rock of a
thousand tiny faces is a worse wall than one of twenty. One that has to be exactly somewhere,
a terrace on a town's hill, is put at `{ x, y, z }`.

In a field the higher of the two holds, the thing's floor or the ground: let a stair's foot
and a house's corners go into it, as a field is nowhere quite level. What is solid stays so
over the field's edges, in a save state and until the thing goes; who stands on it then is on
the ground below.

`mods/lookout` is the example, a wooden lookout in every field with a stair to go up and a
chest on its deck: `position("lookout")` says how high the ground is it stands on.
`mods/lia-fail` walks on a town the disc has only drawn, or on a city of its own
([lia-fail.md](lia-fail.md)).

## What the game has standing in a field

A field has about a hundred trees, rocks, huts and larger things on its ground. `scenery`
tells of them, and `clear_scenery` takes them away, with their walls:

```lua
function arrived(e)
    local kite = position(0)
    if e.at.what ~= "Field" or not kite then return end
    local trees = {}
    for _, it in scenery(kite, 2500) do
        if it.kind == "Tree" then table.insert(trees, it.id) end
    end
    clear_scenery(trees, true)
end
```

`scenery(at, within)` is a list, the nearest first, of all whose middle is no further than
`within` from `at`; a field goes round, and that is counted over its edges too. `within =
35000` is the whole field.

| of each | |
| --- | --- |
| `id` | its number, for `clear_scenery`: the same whenever this area is made |
| `kind` | one of the game's own four: `"Tree"`, which one walks through; `"Base"`, what grows or stands in the smallest places; `"Sub"`, huts and rocks; `"Key"`, the largest |
| `at`, `away` | where its middle is, and how far that is. At the wall of a hut or a larger thing Kite is up to 600 from its middle |
| `model` | what it is drawn with, as `model("...", "instead")` takes it ([models.md](models.md)): to have another in its place, its walls the old one's |

What is cleared is gone from the map in the corner as well, and the ground is whole where
it was. It stays away until the field is left, also on the way through a save state; so ask
at `arrived`. `clear_scenery(ids, false)` brings it back, as switching the rule off does.
The way into the dungeon and a lake are not in the list and do not go. What the game has
laid at such a thing stays without it: food for a Grunty, one of the stones that are
touched, a fire.

A town's or a dungeon's walls are few and large models, the ground in one with them, and
are not to be cleared; a model of a mod's own can stand for one ([models.md](models.md)).

`mods/woodcutter` is an example in Rhai: L2 and the square button beside a tree or a hut
bring it down, and it is still gone when Kite comes back to the field.

## For the port

The circles are the book's own (`piney_rules::put::Circle`), looked at each frame of play
after the people have moved (`World::rules_encounters`, `Book::tread`), and are in the save
states. The height counts for nothing.

What is to be examined is on the place's list of NPCs, as a person is, in the act an event
hides one with (`evActNum` 6): it is not drawn, is in nobody's way and has a treasure
box's type flag (0x4000), by which the game writes "Investigate" and points its cursor.

A thing is drawn in the place of that hidden one, by a model draw with no file of the
disc's in it (`piney_render::ModelDraw::alone`): the world knows nothing of a mod's models,
and the canvas puts the figure there once it is made, or nothing. What is solid of it is
the hidden one's own body on the list of characters (`ccCharHit`), as wide as it says, so
that whatever is pushed off a person is pushed off it: Kite, the party, foes, a Grunty
that is ridden and the people of a town.

What shines is an omni light more in the group the characters are lit by
(`LightSources`), of the game's own kind (`ccOmniLight`) and its arithmetic: priority 0 as
the towns' lamps have, or -2 without a reach, under a distant light's -1.

What is solid by its shape is a `HitModel` more, made as the game makes one of a town's Hit
chunk (`ccSetHitData`), on a list of its own (`Hits::own`), since a field makes the game's
list anew each frame. Every query goes over both. The world asks for a model's triangles by
its name (`piney_world::shape::read_by`) and keeps only that name and the size in a save
state; where the mod is gone when the state is loaded, nothing is solid there and the log
says so. It is drawn whole at any distance and before who stands on it, on the layer of a
town's own objects.

A rule of the port's own does the same with `Action::Put` of a `What::Spot`
([rules.md](rules.md)).
