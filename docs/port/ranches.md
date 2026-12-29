---
title: A ranch of a mod's own
status: solid
volumes: all
covers: piney_rules::ranch (Ranch, Stall, Herd), the action Ranch, piney_rules::Book (take_ranch, herd, keep_herd, grown_on), the hook GruntyFed (RanchId), piney_mods::ranch, piney_world::grunty (Ground, Pen, set_dogs, placed, Meal), piney_world::grunty::ranch (Own, Feeding), World::rules_ranch, World::pg_adult, piney_data::save::Growth
worklog: 864
---

# A ranch of a mod's own

Not the game's. Four Root Towns have a ranch: a young Grunty walks about in each, can be
spoken to and fed, and grows up into one of three kinds by what it has eaten
([town02.md](../engine/town02.md#the-grunties)). A [mod](mods.md) can have a ranch in any
other town. The Grunties there are the game's, with their menus, voices, trades and growing
up; where they stand and what has become of them is the mod's.

## Making one

```lua
function place_made(e)
    if e.at.what == "Town" and e.at.town == 0 then
        ranch({
            like = 2,
            route = { { x = -300, y = -2200 }, { x = 200, y = -2300 }, { x = 0, y = -2600 } },
            stalls = {
                { x = -400, y = -2900, turn = 0 },
                { x = 0, y = -2900, turn = 0 },
                { x = 400, y = -2900, turn = 0 },
            },
            feeding = { x = 0, y = -2400, turn = 90 },
        })
    end
end
```

`ranch(t)` may be called at any hook, in a town that has none of the game's. The Grunties
are there on the next frame of play, until the town is left; so it is asked for each time
the town is come to, best at `place_made`. A town has one ranch: another call takes the
place of the one before, once no menu is open.

| field | when left out |
| --- | --- |
| `who` | `"ranch"`. The mod's name for it. What lives there is kept under this name, so a mod with ranches in two towns gives them two |
| `like` | `1`. Which of the game's it is like, by its town: 1 Dun Loireag, 2 Carmina Gadelica, 3 Fort Ouph, 4 Net Slum. It says which kinds grow up there, how much they eat, and of what |
| `route` | needed. From 2 to 16 places `{ x, y, z }` the young one walks to one after another, and round again |
| `stalls` | needed. Three places `{ x, y, z, turn }` for those that have grown up: first the kind of a bad diet, then that of the right one, then that of nearly the right one. `turn` is the way they look, in degrees, as of a person |
| `feeding` | needed. `{ x, y, z, turn }`: where the young one stands while its menu is open. Kite stands 212 before it and the camera some 400, as in Dun Loireag: that much room is needed |
| `runs` | 2,500 behind the feeding place. `{ x, y, z }`: where one runs that has grown into a kind the ranch has already |

`z` is needed only where one floor is over another. Nothing keeps a Grunty from walking
through a wall, the game's own either: the route goes round them.

| `like` | kinds, by `kind` | sizes at which it grows, the last time up |
| --- | --- | --- |
| 1 | 0 Noble, 1 Iron, 2 Poison | 5, 10, 20, 30 |
| 2 | 0 Noble, 3 Bony, 4 Snakey | 7, 15, 25, 40 |
| 3 | 0 Noble, 5 Aqua, 6 Milky | 7, 15, 25, 40 |
| 4 | 0 Noble, 7 Rocker, 8 Woody | 7, 15, 25, 40 |

Every disc has the models of all nine. On Japan's Vol. 1 the kinds from 5 on grow up without
a cry and always say the same line: no town of its own has them.

## What is kept

What the young one has become and which kinds have grown up there goes beside the save,
with what else the rule keeps ([rules.md](rules.md)), and never into the save's own records
of the four ranches. It is saved when the player saves. When a kind is still missing there
is another young one the next time the town is come to, as in the game.

Those that have grown up trade with Kite like the game's, and the Grunty Flute calls them
in the fields of the server the town is on, Δ's too for a ranch in Mac Anu. The flute
has room for three on a server: the game's own come first. The first one to grow up anywhere
brings Kite the flute.

While the rule is off there is no ranch and the flute calls none of it; what lives there is
kept.

## Hearing of a meal

`grunty_fed` tells of each meal, on the game's ranches too, with what the young one is by it
([mods.md](mods.md)). `e.ranch` is `{ rule, who }` on a mod's own and nothing on one of the
game's.

```lua
function grunty_fed(e)
    if e.ranch and e.ranch.rule == "my_ranch" and e.kind == 1 then
        give_item(0, 10, 18, 1)
    end
end
```

What the breeder of such a ranch says is up to a [person](people.md) of the mod's own. The
Flag Race is the four towns'.

## Checked by

`a_young_one_grows_up_on_a_rules_ranch` on all eight discs: one in Mac Anu walks, eats
three, grows, and grows up; the save's records stay as they were; when the town is come to
again the grown one has its stall and another young one walks; with the rule off there is
none. `the_flute_calls_them_too` rides one in a field of Dun Loireag's server, on Mutation.
`the_feeding_place_is_turned_as_a_whole` holds the camera's place. The Grunties of the
game's own towns are made by the same code and are compared with the game's frame by frame
([town02.md](../engine/town02.md#the-grunties)).
