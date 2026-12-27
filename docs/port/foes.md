---
title: Foes of a mod's own
status: solid
volumes: all
covers: piney_rules::put (Monster, Traits, Powers, Tint), piney_rules::hook (Foe, FoeMet, FoeFelled, ProtectBroken, FoeDrained), the actions Make, Put and Bring, piney_rules::happened, piney_events (Raised, raise_of), piney_mods::foes, piney_battle::enemy::own (Own, Numbers, Tint, make), piney_battle::enemy::entry (Comes), World::rules_happened, mods/last-portal
worklog: 815
---

# Foes of a mod's own

Not the game's. A [mod](mods.md) can make a foe of its own out of one the game has: with
a name, a size, a colour, a level and other numbers, and with something else to drain
from it. It is told by name when that one falls, and where.

```lua
function arrived(e)
    if e.at.what == "Field" then
        put_foe({
            row = 130,
            who = "chief",
            name = "Goblin Chief",
            size = 180,
            colour = { 200, 40, 20 },
            level = 12,
            hp = 900,
            physical = { attack = 80 },
            gives = { { 10, 0 }, { 10, 5 } },
        }, { ahead = 1200 })
    end
end

function foe_felled(e)
    if e.foe.who == "chief" then
        note("The Goblins are without a chief.")
        put_chest({ item = { 10, 5 } }, e.foe.pos)
    end
end
```

## What can be its own

Wherever a mod names a foe, for `put_foe`, in the list for `bring` and in `foes` of
`put_portal` ([encounters.md](encounters.md)), it is the number of a row in
`battle.enemies` or a table with these:

| field | when left out |
| --- | --- |
| `row` | needed: the foe it is made from. How it looks and moves, its attacks and its thinking are that row's |
| `who` | none. What the mod calls it, to know it by later. Several may have the same |
| `name` | the row's. The one over it and in the window |
| `size` | `100`, percent of the row's, from 20 to 500. What it can be hit at and how near it has to come grow with it |
| `colour`, `depth` | none. A colour laid over it, `{ red, green, blue }` up to 255, and how much of it in percent, `40` when only the colour is given |
| `level` | the row's; 1 to 99. The experience goes by it |
| `hp`, `sp` | the row's; 22000 HP at most |
| `protect` | the row's. How much is needed to break its Protect |
| `physical`, `magical` | the row's. Each a table with any of `attack`, `defence`, `accuracy` and `evasion`, up to 999 |
| `elements` | the row's: six numbers, for earth, water, fire, wood, thunder and darkness |
| `mind`, `body` | the row's: what it resists conditions with |
| `gives` | the row's three. What Data Drain makes of it, one to three items from the likeliest to the rarest, each `{ cat, id }` |

The numbers of the row are there to start from:
`game_table("battle.enemies.130.param")` has `max_hp`, and its `base` the `level`.

The rows for `foes`, at `foes_chosen`, are numbers only: the game draws from them.

## A foe the game brings

`foe_met` is told of each foe as it comes, whoever has brought it. `make_foe` there makes
it another, with the same fields but for `row`:

```lua
-- One field in four has large ones.
function foe_met(e)
    if not e.foe.boss and not e.foe.who and e.at.what == "Field" and e.at.area.words[1] % 4 == 0 then
        make_foe({ who = "large", size = 150, hp = 2 * game_table("battle.enemies." .. e.foe.row .. ".param.max_hp") })
    end
end
```

A mod's own foes are told of there too, with their `who`. What `make_foe` leaves out stays
as it was. It does nothing to a boss.

## How it is told

`foe_met`, `protect_broken`, `foe_drained`, `foe_felled`, and `by` at `member_fell`, have
the foe as `{ boss, row, rule, who, pos }`:

| field | |
| --- | --- |
| `rule`, `who` | the rule that has made it and what that calls it. Nothing for the game's own |
| `pos` | where it is, `{ x, y }`, a place for `put_chest` and the others |

A target that is a foe (`operate`, `item_used`, the action button) has `rule` and `who`.
Every rule hears of every foe, so one looks whether it is its own.

A foe that is drained turns into another, as in the game. That one has the looks and the
numbers of its row, and still the `who`, so that its fall is told as the first one's. In
the movie of the drain the foe has the looks of its row.

Put there by a mod it goes when the player leaves the field or the floor, with all the
others. It is in the save states.

[mods/last-portal](../../mods/last-portal) brings one out of a field's last portal.

## For the port

`Foe::own` of the character holds what is not its row's; the numbers are written into its
own copy of the row (`ccEnemyParamData`), which is what the battle reads. The size is in
the base's height and width and in the matrix `dispEnemy` builds, so that what hangs on
the model, its weapon's trail and its breath, goes along. The colour is
`ccDrawEnv::SetFogBlend`'s, with which the game shows a poisoned or a dead one; the
game's own colour, of a blow or of a condition, goes before it.

`piney_events::raise_of` notes which foe of the scene an event is about. The journal and
the achievements are not told that.

A rule of the port's own has `Action::Make`, `What::Foe` and `Action::Bring`
([rules.md](rules.md)).
