---
title: Blows, and the harm they do
status: solid
volumes: all
covers: piney_rules::harm (Side, Share, Pace, Fighter), piney_rules::hook (BlowLanded), the actions ScaleHarm, ScalePace and Harm, piney_battle::harm (Harm, Blow, Share, Side), piney_battle::pace, piney_world::world::harm, piney_mods::harm, mods/sharp-edges
worklog: 845, 865
---

# Blows, and the harm they do

Not the game's. A [mod](mods.md) can have the harm of a fight be more or less than the game
says, by whose it is and whom it meets, and it is told of every blow that lands, so that it
can make something come of it.

## How much harm is done

```lua
function arrived()
    -- Everybody hits twice as hard, and Mia is spared half of that.
    scale_harm({ percent = 200 })
    scale_harm({ by = "Foes", on = 1, percent = 50 })
end
```

`percent` is of what the game has worked out, from 0 to 1,000. `by` and `on` can each be left
out, which is anybody:

| | |
| --- | --- |
| `"Party"` | Kite and those with him |
| `"Foes"` | enemies and bosses, a mod's own too |
| a number | one of the party by the character's number: 0 is Kite |
| `"Poison"` | for `by` only: what a poison takes. The game has it be nobody's |

What is said stands until the same mod says otherwise of the same two, or is switched off;
100 takes it back. It is not in the save: say it at `arrived`, and at `fight_began` where a
setting is meant to count at once. All that fit a blow count, one on the other: what a foe does
to Mia above is as in the game.

It is about everything that takes HP: a weapon's blow, a skill, a spell, the trap of a chest
(which is nobody's here, and goes by `on` alone), a poison. A miss stays one, what else a blow
brings with it (a poison, a sleep) stays as it is, and healing is no part of it. A blow that does
something does 1 at least, unless the percentage is 0, and 9,999 at most. The number over the
one it hits is the new one.

How strong a foe is in itself, its HP and its attack, is another thing: [foes.md](foes.md).

## How fast it is swung

```lua
-- Kite and those with him strike a quarter faster than in the game.
scale_pace({ who = "Party", percent = 125 })
```

A blow lands where its movement has it land, so one that is played faster strikes sooner, and
the next can follow sooner. `who` is as above, without the poison, and left out it is
everybody; `percent` is from 25 to 400, all the mods' together too. It stands as long as
`scale_harm` does.

It is for plain attacks: of the party's, the two swings and the 50 frames the game leaves
before Kite swings on by himself; of a foe, whatever it attacks with, a spell of its own too.
The party's arts and spells keep the game's time, since what they do is timed by itself and
not by the movement, and so do the bosses. How long a foe waits between its attacks
is its `pause` ([foes.md](foes.md)).

## A blow that has landed

```lua
-- Kite's own blows give him back a tenth of what they do.
function blow_landed(e)
    if e.by and e.by.what == "Member" and e.by.value == 0 and e.on.what == "Foe" and e.amount then
        heal(0, e.amount / 10, 0)
    end
end
```

| field | |
| --- | --- |
| `by` | whose it was, as `operate` has its target: `Member`, `Foe`, or for a trap the `Object` it was on. Nothing for a poison |
| `on` | whom it met: `Member`, `Foe`, or an `Object` that can be broken |
| `poison` | whether a poison took this |
| `amount` | the number the player sees. Nothing for a miss |
| `hp`, `max_hp` | the HP it found, and the most there can be |
| `at` | the place, as elsewhere |

They are told at the end of the frame, in the order they landed, and before what comes of them:
a `member_fell` or a `foe_felled` of the same frame is told after its blow. What is lost can be
less than `amount`. A foe under a virus, before its drain, takes a tenth of it, and nobody loses
more than they have.

`harm(whom, hp)` answers one, at `blow_landed` only: `harm("by", 20)` costs the one whose blow it
was so much HP, as by a blow of the other's, and `harm("on", 20)` the one it met. A foe it fells is
felled by the party and gives what it gives. A poison has no `"by"`, and then nothing happens.

What a mod does itself, with `harm` or `harm_foes`, is as much as it says: no percentage changes it,
and no mod is told of it, so that two of them cannot answer each other for ever.

[mods/sharp-edges](../../mods/sharp-edges) has one of each: a setting for either side's blows,
in Lua, and a party that costs a foe something to hit, in Rhai.

## On Japan's first two discs

There an enemy takes what has landed on it in its next frame, and of several blows in one frame
only the last ([japanese-vol2.md](../engine/japanese-vol2.md)). Each of them is told all the same.

## In the port

Everything that takes HP goes through the game's `EntryAffect`, kinds 1 and 3
(`piney_battle::rules::affect::entry_affect`). `Scene::harm` lies beside it: the shares that stand,
set each frame from the rules' (`World::rules_harm`), and the blows kept while a rule listens,
told once the frame is over (`World::rules_blows`). With no rule on both are empty and nothing
differs from the game.
