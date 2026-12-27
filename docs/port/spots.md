---
title: Spots of a mod's own
status: solid
volumes: all
covers: piney_rules::put (Site, Circle), piney_rules::hook (SpotEntered, SpotLeft, the target Spot), the action Put of a spot, piney_rules::Book (draw_circle, drop_circle, tread), piney_mods::placing (site), World::put_site
worklog: 814
---

# Spots of a mod's own

Not the game's. A [mod](mods.md) can choose a place on the ground, in a town, a field or
a dungeon, and be told as the player comes to it; and it can put something there that the
player looks at with the action button. Nothing of it is to be seen but its name: for
something to stand there, put a chest or a person as well
([encounters.md](encounters.md), [people.md](people.md)).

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

## For the port

The circles are the book's own (`piney_rules::put::Circle`), looked at each frame of play
after the people have moved (`World::rules_encounters`, `Book::tread`), and are in the save
states. The height counts for nothing.

What is to be examined is on the place's list of NPCs, as a person is, in the act an event
hides one with (`evActNum` 6): it is not drawn, is in nobody's way and has a treasure
box's type flag (0x4000), by which the game writes "Investigate" and points its cursor.

A rule of the port's own does the same with `Action::Put` of a `What::Spot`
([rules.md](rules.md)).
