---
title: Spots and things of a mod's own
status: solid
volumes: all
covers: piney_rules::put (Site, Thing, Circle), piney_rules::hook (SpotEntered, SpotLeft, the target Spot), the action Put of a spot, piney_rules::Book (draw_circle, drop_circle, tread), piney_mods::placing (site), World::put_site, piney_world::draw::alone, piney_render::ModelDraw::alone
worklog: 814, 835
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
`{ ahead, aside }`, as for a chest.

| field | when left out |
| --- | --- |
| `who` | what the mod calls it. Another of the same `who`, spot or person, takes its place |
| `radius` | `0`, none. How near is there: `spot_entered` is told once as the player comes within so much of it, `spot_left` as they go out again. Kite is 160 high and 45 wide in these units |
| `name` | none. With a name it can be examined: the name and "Investigate" come up as for a chest |
| `says` | nothing. What is to be read then: a text, or a list of them |
| `solid` | `0`: everyone goes through it. Else nobody comes nearer to it than this |
| `model`, `turn`, `size` | nothing. What stands there, [below](#something-that-stands-there) |

A spot has at least one of a radius, a name, a model and something solid.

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
it is far off.

| field | when left out |
| --- | --- |
| `turn` | to the player as it is put. Where its front looks, in degrees: 0 is down the map, along -y, 90 to the right, along x |
| `size` | `100`: as large as it was made, in per cent |

What is `solid` of a spot is round, whatever stands there: for something long
put a few more in a row, with a `who` and a `solid` and nothing else. Kite's
middle stays another 45 away from it, 72 as he runs. With a name the thing is
examined as above, from the edge of what is solid of it; without one it only
stands there. To move it, put it again under the same `who`. It goes at once
with `send_away`, and is gone when the player leaves, as every spot is: put it
at `arrived`.

Where the game already has something, a wall, a stall, a tree, it stands inside it: walk
about and look. What the game itself has standing about is changed as any model is, by
`model("town01+MDL_...", "instead")`, and its walls stay.

`mods/signposts` is the whole of an example: a signpost in every field, with its model,
turned to the dungeon by `entrance()`, which tells where that is.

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

A rule of the port's own does the same with `Action::Put` of a `What::Spot`
([rules.md](rules.md)).
