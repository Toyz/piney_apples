---
title: Foes, chests and portals of a mod's own
status: solid
volumes: all
covers: piney_rules::put (Put, What, Monster, Spot, Point, Stand), piney_rules::hook (FoesChosen, PortalOpened, AreaCleared, Holds), the actions Put, Bring, Foes and Instead, piney_rules::Book (take_puts, stands, nowhere), piney_mods::placing (foe, chest, portal), piney_battle::enemy::entry (EventRegistry drawn_from, Ruled, entry_rows), piney_world::world::encounters, World::rules_encounters, piney_rules::hook::Idol, piney_world::rules::idol, mods/last-portal, mods/guardian, mods/randomizer
worklog: 810, 843, 883
---

# Foes, chests and portals of a mod's own

Not the game's. A [mod](mods.md) can choose the foes of an area, say what a portal
brings out as it opens, put a foe, a chest or a portal in the world itself, and give
another item than the one a chest had.

## The foes of an area

```lua
-- Goblins, and nothing else, in every area below level 10.
function foes_chosen(e)
    if e.level < 10 then
        foes({ 130 })
    end
end
```

An area draws its foes from a few rows of the game's table, three as a rule, chosen by
its level and its element. `foes_chosen` is told as a field or a floor is set up: `at`, the
place; `level`, the area's; `foes`, the rows. `foes(rows)` has it draw from these
instead. A row given twice comes up twice as often. The portals and the foes that stand
about a field with no portal are both drawn from them.

**A foe is a row of `battle.enemies`** ([tables.md](tables.md)): `game_table("battle.enemies.130.param.base")`
has its `name`, its `level` and more. The rows are not the same on every disc. One the
disc does not have is left out, and with none left the area keeps its own.

The foes of the story are not drawn from these and are not told. An area that has only
those does not ask.

## What a portal brings out

`portal_opened` is told once for each portal, as the player comes near and it begins to
open:

| field | |
| --- | --- |
| `at` | the place |
| `pos` | where it stands, `{ x, y, z }`: `z` is how high |
| `holds` | `"Chance"`: drawn as it opens, foes of the area's or one time in eight a chest. `{ what = "Foes", rows }` and `{ what = "Thing", row }`: the story's, or a mod's |
| `left` | how many portals there still are in the field, or in the dungeon with all its floors, this one with them. 1 is the last |

`bring(foes)` has it bring out these foes, eight at most, and `bring({})` none. Each is a
row, or a table with one and what is its own: a name, a size, more HP ([foes.md](foes.md)).
They come some two seconds later, as the game's do.

`area_cleared` is told once, with `at`, as the last of them has opened and the game says so
across the screen. What came out of it is still to be fought: a mod that rewards all of it
waits for `fight_ended`, or where it was a chest for `field_left` or `dungeon_left`.

## Putting something there

| function | |
| --- | --- |
| `put_foe(foe, place)` | a foe: a row, or a table with what is its own ([foes.md](foes.md)) |
| `put_chest({ item, trapped }, place)` | a treasure box. `item`, `{ cat, id }`: what is in it, drawn as the game does when left out. `trapped = true` for the trapped kind |
| `put_portal({ foes }, place)` | a closed portal, which opens as the player comes near. `foes`: what it holds, as for `bring`, drawn as the game does when left out |

People are put there the same way, and spots: [people.md](people.md), [spots.md](spots.md).

They can be called at any hook. What is asked for appears on the next frame of play, in
the field or the room the player is in by then, facing the player. There is nothing to put
in a town, and the log says so. It is gone when the player leaves the field or the
room; `dungeon_entered` is told of each room come into, to put it there again.

**A place** is one of two:

- `{ x = 400, y = -250 }`, on the map. `position(member)` answers with where one of the
  party stands, 0 for Kite, and nothing for one who is not there. A portal's `pos` is a
  place too.
- `{ ahead = 500, aside = 200 }`, before the one under the pad and to their right; numbers
  below 0 are behind and to the left. Where a wall is in between it comes nearer, to this
  side of it.

Kite is 160 high and 45 wide in these units. The ground there is found. A field is round:
who walks 48,000 over its edge is where they were, and a place past the edge is the one at
the other side. A person, a spot and a sound are as far off as the shorter way.

## What waits at the statue

A dungeon may have a statue: a Gott statue, a Zeit statue or a lake's Spring of Myst. `statue()`
answers, in whichever room the player is, with

| field | |
| --- | --- |
| `kind` | `"Gott"`, `"Zeit"` or `"Spring"` |
| `floor`, `block` | the room it is in, as `dungeon_entered` counts them. A Gott and a Zeit statue are on the last floor |
| `at` | its place, `{ x, y, z }` |
| `turn` | the way it looks, in degrees, 0 along -y and 90 along x: as `put_spot` has it |
| `opened` | whether it has been opened since the dungeon was entered |

and with nothing in a dungeon without one, or anywhere else. It can be asked at
`dungeon_entered` already. One dungeon of the story's has two, that of area 69 on Japan's
Infection: there it is the one in the player's room, or else the first.

```lua
-- A Goblin stands at every statue that is still shut.
function dungeon_entered(e)
    local it = statue()
    if it and it.floor == e.floor and it.block == e.block and not it.opened then
        put_foe(130, it.at)
    end
end
```

With that a mod can have the end of a dungeon its own way:

- **A guardian.** `put_foe` with a foe of the mod's own, a large one, before it.
- **Shut until then.** `taken()` at `operate`, with `e.target.kind == "Statue"`: its menu does
  not open.
- **Another prize.** `instead(cat, id)` at `item_shown`, whose `from` is `"Idol"`.
- **More beside it.** `put_chest`, once the guardian has fallen (`foe_felled`).

[mods/guardian](../../mods/guardian) does the first two and the last.

## Another item in a chest

```lua
-- Every drink from a chest is a Resurrect.
function item_shown(e)
    if e.from == "Chest" and e.item.cat == 10 then
        instead(10, 5)
    end
end
```

`item_shown` is told of an item the player is about to be shown
([mods.md](mods.md#the-hooks)); `instead(cat, id)` gives another. The window
shows that one. One the disc does not have changes nothing.

[mods/randomizer](../../mods/randomizer) changes the foes of every area and what every
chest holds, by a seed ([mods.md](mods.md#chance)).
[mods/last-portal](../../mods/last-portal) has a stronger foe come out of a field's last
portal, and leaves a book where that falls.

## For the port

The rows are those `ccRegisterDifficultyEnemy` registers. `EventRegistry::ruled` has a
rule's in their place, so that what is drawn from, what is loaded and what the save state
holds agree, and the game's own draws from `rand()` stay as they are. `World` asks when it
is made, before the looks of the foes are read.

A portal is asked about in the frame its act leaves 0 (`Ruled::told`), and gives what the
rule says at the end of act 2, in the place of `entryCircleObject`. What a rule puts
there has `entRoot` 2, which goes with the room, so that nothing of it is in the
standing of a dungeon or on a card.

A rule of the port's own does the same with `Action::Foes`, `Action::Bring`,
`Action::Put` and `Action::Instead` ([rules.md](rules.md)).
