---
title: The map of a town, as a mod wants it
status: solid
volumes: all
covers: piney_rules::town_map (TownMap, Sign, Shows, Known, Side), the action TownMap, Book::town_map, piney_mods::town_map, piney_world::map::given, Town::give_map, piney_render::Given
worklog: 871
---

# The map of a town, as a mod wants it

Not the game's. The Root Towns have a map at the top right of the screen
([map.md](../engine/map.md)): a plan on old paper that goes up and down under a red arrow,
with balloons at the gate, the shops and the Recorder. A [mod](mods.md) can give a town one
of its own: Lia Fail, for which the disc has none, or any other in the place of its own map,
if the mod has changed the town.

```lua
function place_made(e)
    if e.at.what == "Town" and e.at.town == 5 then
        town_map({
            picture = "my_plan",
            scale = 1.12,
            middle = { 61, 125 },
            signs = {
                { x = 0, y = 0, shows = "Gate" },
                { x = 918, y = -5768, shows = "Weapons", below = true },
                { x = 4650, y = -5300, picture = "my_grunty" },
            },
        })
    end
end
```

| field | what |
| --- | --- |
| `picture` | a picture of the mod's own, a PNG in its `textures` folder, by its name without the ending ([textures.md](textures.md)) |
| `height` | how many rows it is counted as, 256 without it, from 160 to 1024. It is always 140 across |
| `scale` | how many of those columns or rows a hundred units of the town are. Kite is 45 units wide and 160 high; the towns of the disc have 0.8 to 1.6 |
| `middle` | the column and the row at which the town's middle lies, `x = 0, y = 0` |
| `signs` | at most 16, below |

`town_map` can be called at any hook. The map stays until the town is left, the rule is
switched off or a rule calls it again; `town_map({})` is the town's own. A save state has it.
In a field or a dungeon nothing comes of it, as those draw their maps themselves.

## The picture

North, a larger `y`, is up, and a larger `x` is to the right. The game shows 140 by 160 of it
at a time. A picture with more pixels than it is counted as is drawn finer: 280 x 512 is two to
each column. What is clear in it stays clear, so that paper can have a torn edge.

To find a place on it: the column is `middle[1] + x * scale / 100`, the row
`middle[2] - y * scale / 100`. Where something stands in the town, the
[flying eye](eye.md) says.

## Signs

| field | what |
| --- | --- |
| `x`, `y` | the place, in the town's measures. A `z` is let stand and does not matter, so a point the script has for something else will do |
| `shows` | what is in the balloon, of the game's own: `"Weapons"`, `"Haven"` (Elf's Haven), `"Items"`, `"Magic"`, `"Recorder"` or `"Gate"` |
| `picture` | or a picture of the mod's own, drawn 25 by 24 |
| `side` | `"Left"` or `"Right"`; without it to the left in the left half of the map, as the game has it |
| `below` | `true` for a balloon that hangs under the place, its tail up |

A balloon is 54 by 59, so two places near each other want one of theirs `below`, or to
different sides. A sign is there while its place is on the piece of the map that is seen, and
fades in and out; one that hangs below waits until most of it is over the map. It is half as
strong while the arrow is under it. Dots at the places are not drawn: they belong in the
picture, as in the game's.

The map button hides the map and a rule's `move_piece`, `size_piece` and `hide_piece` move it
as they do the game's ([screen.md](screen.md#the-games-own-parts)). While a Flag Race runs in
the town, its riders are on the map instead of the signs.

**Settings**, **Textures of mods** switched off leaves the picture away, and the arrow and
the signs with nothing under them.

## The example

[mods/lia-fail](../../mods/lia-fail) has a map for its city: seven signs, one of them its
ranch. Its picture was painted by a program from the city's own models, looked at from
straight above, so that every house on it is one that stands there. Balloons, arrow and the
shades at the two ends are the disc's; nothing in the picture is.

## In the port

`Action::TownMap` is kept by the book beside the place's air, and
`Town::give_map` compares it each frame with the map the town has. `map::given` draws it with
the towns' own sprites ([map.md](../engine/map.md), "The sprites") from Mac Anu's sheet
`TEX_sr1map1`, which every volume has; the ported `DrawMap` of the game is not touched. The
pictures of a mod the program brings (`Mod::pictures`, `piney_render::Given`) are read out of
the program, found by their names alone, and never stand for a texture of the game's.
