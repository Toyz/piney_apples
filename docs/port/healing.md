---
title: Healing, and the skills used
status: solid
volumes: all
covers: piney_rules::healing (Origin, Pool, Share), piney_rules::hook (SkillUsed, Healed), the action ScaleHealing, piney_battle::heal (Care, Healing, Share, Origin, Pool), piney_battle::rules::skill (SkillUse, is_own), piney_world::world::healing, piney_mods::healing, mods/weary-healing
worklog: 852
---

# Healing, and the skills used

Not the game's. A [mod](mods.md) can have healing give more or less than the game says, by whose
it is and where it comes from. It is told of every healing, and of every skill somebody in a fight
uses. The harm of a fight has the same: [blows.md](blows.md).

## How much is healed

```lua
function arrived()
    -- The party's healing spells give half of what they do; items are as ever.
    scale_healing({ by = "Party", from = "Spell", percent = 50 })
    -- Nobody's SP comes back by itself.
    scale_healing({ from = "Time", percent = 0 })
end
```

`percent` is of what the game has worked out, from 0 to 1,000. All else can be left out, which is
any of it:

| | |
| --- | --- |
| `by` | whose doing it is: `"Party"`, `"Foes"`, or one of the party by the character's number, 0 for Kite |
| `on` | who gets it, likewise |
| `from` | `"Spell"`, somebody's own skill; `"Item"`; `"Regeneration"`, what a spell or an item gives for a while; `"Time"`, the SP that comes back to everyone by itself, every second; `"Drain"`, what a blow takes from the one it hits; `"Element"`, a blow's element that the one it hits takes in |
| `pool` | `"Hp"` or `"Sp"` |

What is said stands until the same mod says otherwise of the same healing, or is switched off; 100
takes it back. It is not in the save: say it at `arrived`. All that fit count, one on the other. A
healing that gives something gives 1 at least, unless the percentage is 0, and 9,999 at most. (Who
can have few SP gets one a second by `"Time"`, and so no less but by a 0.) The number over the one
who is healed is the new one.

A healing that brings somebody back to all their HP, a Healing Elixir's say, is that many HP: at 50
per cent it gives half of the most they can have. Getting up again after a fall is no healing. Nor
is a level, or a spring. The party choose their spells and items by what the game says they give.

## A skill that is used

```lua
function skill_used(e)
    if e.by.what == "Foe" and e.page == "Magic" then
        note("Look out!")
    end
end
```

| field | |
| --- | --- |
| `by` | whose it is, as `operate` has its target: `Member` or `Foe` |
| `on` | whom it is aimed at. Nothing where it is at nobody |
| `skill` | its number in the game's table: `game_table("battle.skills." .. e.skill .. ".name")` |
| `page` | the page of the Skills menu it is on: `"Attack"`, `"Magic"`, `"Recovery"`, `"Strengthen"` or `"Weaken"` |
| `heals` | whether it gives HP back |
| `cost` | the SP it takes |
| `at` | the place, as elsewhere |

It is told as the skill begins. An art hits, and a spell takes effect, some time after: a healing
75 frames, two and a half seconds. The one who is casting can fall before that. A plain blow is no
skill, and an item's is told by `item_used`. A Data Drain is told by `foe_drained`.

## Somebody has been healed

```lua
function healed(e)
    if e.from == "Item" and e.had == e.most then
        note("That was wasted.")
    end
end
```

| field | |
| --- | --- |
| `by` | whose doing it was: they themselves for a `"Regeneration"`, and the one they hit for a `"Drain"`. Nothing for nobody's |
| `on` | who got it |
| `from`, `pool` | as above. Never `"Time"`: that is every second and everyone's, and nobody is told of it |
| `skill` | the skill it was by, an item's too: a Health Drink heals as the skill Repth does. Else nothing |
| `amount` | the number the player sees |
| `had`, `most` | the HP or the SP it found, and the most they can have |
| `at` | the place |

A spell for all is told once for each it reaches. They are told at the end of the frame: first the
skills begun, then the blows, then the healings, each in their order. What was gained is less than
`amount` where `had` and it are over `most`.

What a mod gives itself, with `heal`, is as much as it says: no percentage changes it, and no mod is
told of it.

[mods/weary-healing](../../mods/weary-healing) has one of each: healing spells of which each leaves
the next one weaker, until the party comes to another field, in Lua, and what a healing gives over
one's HP going to the others, in Rhai.

## In the port

HP and SP come back by the game's `EntryAffect`, kinds 7 and 8 for a healing and 9 and 10 for what
is given for a while or by a drain (`piney_battle::rules::affect::entry_affect`). `Scene::care` lies
beside it, as `Scene::harm` does. The game does not say there whether a healing is a spell's or an
item's. Its second and third parameter are 0 for these kinds and nothing reads them, so where a rule
asks, they carry it from the skill or the item (`piney_battle::heal::mark`) up to the affect, which
takes them out again. With no rule on nothing is marked, and nothing differs from the game.

Japan's Vol. 1 has the two SP affects of an enemy the wrong way round: one gains what a curse
takes and loses what a regeneration gives. What is told, and what a percentage counts for, is what it
gains.

The SP of `"Time"` is no affect: the game adds it to the SP right where it counts the conditions down
(`ccChar::ConditionTimeCount`), 1/20 to 1/100 of the most by whether there is a fight and whether one
is still, an enemy's always 1/50. A percentage is put on there (`piney_battle::heal::rested`). A
boss casts without SP, and its own is left out.
