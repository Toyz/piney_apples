---
title: Areas as a mod wants them
status: solid
volumes: all
covers: piney_data::area::plan (Plan, Wish, Own, FieldKind, Weather, Time), piney_rules::hook (AreaMade), the action MakeArea, Book::area_made, piney_mods::areas, WorldMan::own, mods/white-devil
worklog: 816
---

# Areas as a mod wants them

Not the game's. Three keywords make an area ([area-words.md](../engine/area-words.md)):
its kind of field, its sky, its level and its dungeon. A [mod](mods.md) hears what
they make and can have it be something else, for one address or for all of them. With
foes, chests and people put there, that is a place of the mod's own.

```lua
-- Lonely, Distant, White Devil on the first server.
local function here(area)
    return area.server == 0 and table.concat(area.words, " ") == "10 24 31"
end

function area_made(e)
    if here(e.area) then
        make_area({ field = "Ice", weather = "HeavySnow", time = "Night", floors = 1, seed = 31 })
    end
end
```

## When it is told

`area_made` is told as the Chaos Gate shows an address, and again as the party goes
there; and as the story names an area of its own by its words. So it may be told of an
area no one goes to, and of one twice. What a mod makes should come out the same each
time: let it go by `e`, the settings and what the player has done, not by how often it
was called. The gate then shows the area's own level and element.

`e.area` is `{ server, words, field }`, as elsewhere. `e.plan` is what the words make:
the table below with a value for each but `seed`.

## What can be made

`make_area` takes a table with any of these; what is left out stays as the words have it.

| field | what |
| --- | --- |
| `field` | the kind of field: `"Lava"`, `"Battlefield"`, `"Cactus"`, `"Desert"`, `"Lake"` (no field: the gate leads to a lake in the woods), `"Snow"`, `"Ice"`, `"Ruins"`, `"Badlands"`, `"Autumn"`, `"Meadow"` |
| `weather`, `time` | the sky, below |
| `level` | `1` to `5`: how far along the lists of foes and treasures the area begins, 25 rows for each |
| `foes`, `items` | `-9` to `10`: so many rows further, for each of the two |
| `hills` | `0`, `1` or `2`: three, five or eight small hills beside the large one |
| `scenery` | `0`, `1` or `2`: four fifths, nine tenths or all of the trees, rocks and the like |
| `circles` | `0`, `1` or `2`: four, eight or twelve of a field's sixteen places have a magic portal |
| `floors` | of the dungeon, `1` to `5` |
| `rooms` | `3` to `11`: the fewest on a floor. There are up to four more by chance |
| `dungeon` | its look, `0` to `3`; `4` to `7` are the same four corrupted |
| `corrupted` | `true` for the sky, the light and the ground of an infected area, with the corrupted look of its dungeon |
| `seed` | a number: another lie of the land and another dungeon than the words roll. The same number is always the same area |

A number past what a field takes is the nearest it does.

The looks of a dungeon, by the fields that have them in the game: `0` ruins and meadow,
`1` battlefield, snow and ice, `2` lava and autumn, `3` cactus, desert and badlands. Under
a lake it is `2`. Any look goes with any field.

No kind of field has every sky. Where it has not the two asked for it has the weather at
another time, and where it has not the weather either, the time:

| field | has |
| --- | --- |
| lava, battlefield, cactus, desert, lake | `"Fine"` by `"Day"`, `"Evening"` and `"Night"`; `"Cloudy"` by day |
| snow, ice | `"LightSnow"` by day, evening and night; `"HeavySnow"` by day and night |
| ruins, badlands, autumn, meadow | what lava has; `"Rain"` and `"Storm"`, each by day and night |

The field and the weather decide the element, and so the foes of the portals; choose
those yourself with `foes_chosen` ([encounters.md](encounters.md)). They decide the
music too: `music_chosen` changes it.

**The story's areas** keep their field, their level and their dungeon, on which their
events count. Only `weather` and `time` are taken there, and nothing where the area has a
map of its own.

"Chronicling" as the first word makes four floors whatever `floors` says, with the
Zeit statue at the end.

## The example

`mods/white-devil`: a mail with an address and its three keywords; at that address a
corrupted ice field in the snow, at night, of a level that goes with Kite's; a fog that
hides all but what is near ([air.md](air.md)); a foe of the mod's own there
([foes.md](foes.md)), whose howling one can go after ([music.md](music.md#sounds)), and a
book where it falls.

## In the port

`SimGenerateCode`'s result (`AreaCode`) goes through `Book::area_made` in the three
places that make one in play: the gate's menus (`menus::gate::generate`), the change of
scene to three words (`mode::area::set_generate_code`) and the scripts' `area n`
(`mode::area::ev_area`). `AreaCode::wish` writes the answer into the same numbers
`WORLD_MAN` keeps, so that everything after reads it as the words' own. `fieldrand` goes on
from where the words left it.

Two things the game works out anew from its tables each time it needs them, and those go
along in `WorldMan::own`: the dungeon's look (`SetDungeonTypeFromField`, and the
constructor of `DUNGEON`) and the hack flag (`GO`). It is in the save states with the rest,
and gone with the area.

`dungeon::tests::a_rule_may_have_any_look_under_any_field` builds every room of each
look with each of a disc's colours on all eight discs;
`session/tests/own_areas.rs` goes there by the gate.
