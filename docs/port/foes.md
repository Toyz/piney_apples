---
title: Foes of a mod's own
status: solid
volumes: all
covers: piney_rules::put (Monster, Traits, Might, Powers, Habits, Tint), piney_rules::hook (Foe, FoeMet, FoeFelled, ProtectBroken, FoeDrained), the actions Make, Scale, Put and Bring, piney_rules::happened, piney_events (Raised, raise_of), piney_mods::foes, piney_battle::enemy::own (Own, Numbers, Habits, Ways, Tint, make), piney_battle::enemy::entry (Comes), piney_battle::might, piney_battle::boss::strengthen, Scene::bosses, World::rules_happened, mods/last-portal, mods/how-hard
worklog: 815, 820, 831, 842
---

# Foes of a mod's own

Not the game's. A [mod](mods.md) can make a foe of its own out of one the game has: with
a name, a size, a colour, a level and other numbers, with another pace, other spells and
other blows, and with something else to drain from it. It is told by name when that one
falls, and where.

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
| `row` | needed: the foe it is made from. How it looks and moves is that row's |
| `who` | none. What the mod calls it, to know it by later. Several may have the same |
| `name` | the row's. The one over it and in the window |
| `size` | `100`, percent of the row's, from 20 to 500. What it can be hit at and how near it has to come grow with it |
| `model` | the row's. A shape of the mod's own by its name in the folder `models`, on the bones of the row's, for this foe alone ([people.md](people.md#a-model-of-their-own)). What a Data Drain makes of it looks as the game has it |
| `colour`, `depth` | none. A colour laid over it, `{ red, green, blue }` up to 255, and how much of it in percent, `40` when only the colour is given |
| `level` | the row's; 1 to 99. The experience goes by it |
| `hp`, `sp` | the row's; 22000 HP at most |
| `protect` | the row's. How much is needed to break its Protect |
| `physical`, `magical` | the row's. Each a table with any of `attack`, `defence`, `accuracy` and `evasion`, up to 999 |
| `elements` | the row's: six numbers, for earth, water, fire, wood, thunder and darkness |
| `mind`, `body` | the row's: what it resists conditions with |
| `gives` | the row's three. What Data Drain makes of it, one to three items from the likeliest to the rarest, each `{ cat, id }` |

How it goes about things has more of them:

| field | when left out |
| --- | --- |
| `speed` | `100`, percent of the row's, from 10 to 500 |
| `sees` | the row's, `6000` for most. From how far it goes for someone. At `0` it minds nobody, not even one who hits it |
| `roams` | the row's, `10000` for most. How far it follows someone from where it came, before it turns back |
| `stands` | the row's, `400` for most, `2000` for those who cast. The distance it attacks from: farther off it comes nearer, much closer it backs away |
| `pause` | the row's, `60` for most. The frames between its attacks, 30 to a second, and 8 more for every foe about |
| `prefers` | the row's. Whom it goes for: `"Nearest"`, `"LeastHp"` or `"LowestLevel"` |
| `spells` | the row's. Up to two, by their numbers in `battle.skills`, 150 and up; `{}` for none |
| `blows` | the row's. A table with any of `power` and `accuracy`, up to 999, and `element`: `"Earth"`, `"Water"`, `"Fire"`, `"Wood"`, `"Thunder"`, `"Darkness"` or `"Plain"` |

```lua
-- Keeps away and heals the others.
put_foe({ row = 130, who = "healer", name = "Goblin Healer", colour = { 90, 200, 120 },
          spells = { 151, 193 }, sp = 400, stands = 1500, pause = 90 }, { ahead = 1500 })
```

**Spells** go as they do for the game's own casters. A healing one (150 to 155) is cast as
soon as a foe within its range has less than half its HP, Rip Maen (180) for one that has
fallen, one that strengthens on a foe that has not got it, one that weakens on whoever of
the party is the easiest to take, and one that hurts at the one it fights, 2,000 off at
most. Each costs its SP, of which a foe gets a fiftieth back in a second: a Goblin's 15
are for one Gan Don, so give it `sp`. How much a spell hurts goes by `magical.attack`. A foe
whose row has no gesture for a spell casts it with its blow. Goblin Tag's goblins (rows 131
to 135) do nothing but run on Japan's Infection, whatever they are given.

**Blows** are the foe's own attacks, all of them. `power` and `accuracy` are added to what
`physical` has, as a skill's are: a Goblin's blows have 10 and 150.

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

## How strong it is

`scale_foe`, at `foe_met` too, takes per cent of what the foe has, from 1 to 1,000. It works
on every foe, a mod's own as well, and on a boss:

```lua
-- Bosses take twice as long, and hit half as hard again.
function foe_met(e)
    if e.foe.boss then
        scale_foe({ hp = 200, protect = 200, physical = { attack = 150 }, magical = { attack = 150 } })
    end
end
```

It has `level`, `hp`, `sp`, `protect`, `physical`, `magical`, `mind` and `body` as `make_foe`
has them; what is left out stays. What two rules say of one foe is both: 200 and 50 per cent
are its own again.

A boss has more numbers than one row. It takes others as it changes, some of them written in
its code, and its parts have their own. All those are scaled for as long as it is there: a
Phase before its drain and after it, Magus's leaves, Cubia with its cores and Gomoras through
every turn. A form the game tells of with a `foe_met` of its own, as Corbenik's second and
third, begins with the game's numbers again, and the script is asked again.

| | the most it comes to |
| --- | --- |
| `hp` | 22,000, or what it has in the game where that is more |
| `protect` | 25,000 |
| `level` | 99, which every boss has |
| the powers, `mind`, `body` | 9,990 |

The first form of a Phase has 30,000 HP in the game, and is not meant to lose them: its
`protect` is what makes it last, and after the drain its `hp`. What a blow does goes by the
square of the foe's `attack` and the blow's own strength together
([battle.md](../engine/battle.md)). A foe that is drained has the numbers of the one it turns
into, as they are.

[mods/how-hard](../../mods/how-hard) has a setting for each.

## How it is told

`foe_met`, `protect_broken`, `foe_drained`, `foe_felled`, and `by` at `member_fell`, have
the foe as `{ boss, row, rule, who, pos }`:

| field | |
| --- | --- |
| `rule`, `who` | the rule that has made it and what that calls it. Nothing for the game's own |
| `pos` | where it is, `{ x, y, z }`, a place for `put_chest` and the others |

A target that is a foe (`operate`, `item_used`, the action button) has `rule` and `who`.
Every rule hears of every foe, so one looks whether it is its own.

A foe that is drained turns into another, as in the game. That one has the looks and the
numbers of its row, and still the `who`, so that its fall is told as the first one's. In
the movie of the drain the foe has the looks of its row.

Put there by a mod it goes when the player leaves the field or the floor, with all the
others. It is in the save states.

[mods/last-portal](../../mods/last-portal) brings one out of a field's last portal.

## For the port

`Scale` writes into the foe's copy of its row, and a boss's part of it is kept in
`Scene::bosses`: `SetBaseParam`, `GetMaxPP` and the numbers in a boss's code (4,500 HP for a
drained Skeith) go through that. The rule is told once the boss's constructor is through, so
`boss::strengthen` also puts right what Cubia has counted of its core's HP by then; that every
boss of every disc is then as if its rows had been so is a test's
(`a_stronger_boss_is_one_of_stronger_rows`).

`Foe::own` of the character holds what is not its row's; the numbers are written into its
own copy of the row (`ccEnemyParamData`), which is what the battle reads. The size is in
the base's height and width and in the matrix `dispEnemy` builds, so that what hangs on
the model, its weapon's trail and its breath, goes along. The colour is
`ccDrawEnv::SetFogBlend`'s, with which the game shows a poisoned or a dead one; the
game's own colour, of a blow or of a condition, goes before it.

`piney_events::raise_of` notes which foe of the scene an event is about. The journal and
the achievements are not told that.

What a foe goes by is its row's (`ccEnemyThinkParam`, `mag0` and `mag1`, `atc0` to `ski1`),
read in `piney_battle::enemy::ai`. With any of it changed the enemy has `Ways` of its own,
the whole of it with the changes in, and `think`, the skill list and `SkillRef::get` read
that instead. `speed` is in the pace of its steps too, so that its feet do not slide. For a
row with no clip in the places of the two spells the clip is that of `atc0`, and the spell
starts where that has the blow land (its note 0x8005).

A rule of the port's own has `Action::Make`, `Action::Scale`, `What::Foe` and `Action::Bring`
([rules.md](rules.md)).
