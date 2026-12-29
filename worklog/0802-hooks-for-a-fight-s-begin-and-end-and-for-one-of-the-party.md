---
number: 802
title: Hooks for a fight's begin and end and for one of the party falling and getting up, and healing as an action
date: 2026-12-26
area: battle, tooling
files: crates/piney-events/src/lib.rs, crates/piney-rules/src/happened.rs, crates/piney-rules/src/hook.rs, crates/piney-battle/src/rules/affect.rs, crates/piney-world/src/event/talk.rs, crates/piney-world/src/world.rs, mods/second-wind/wind.lua, crates/piney-game/src/session/tests/fights.rs
started: 2026-12-26T20:40:40-07:00
took: 21m
---

# 802. Hooks for a fight's begin and end and for one of the party falling and getting up, and healing as an action

A mod could hear of a foe met and felled, but not of the fight itself nor of the
party in it, and it could do nothing for the party but use an item. Four events, four
hooks made of them, and two plain actions close that.

| event and hook | from |
| --- | --- |
| `FightBegan`, `FightEnded` | `InBattle::set` (`ccGame::SetInBattle`, INF main 0x001676a0), where `inBattle` goes to 1 and from 1 to 0 |
| `MemberFell { member, by }` | `affect::spc_influence`, `dead` 2: a blow's or a poison's last HP, with no level waiting |
| `MemberRevived { member }` | the same, affect 20 (`dead` 5) |

A party that leaves in the middle of a fight, by a Sprite Ocarina or an event's change
of scene, ends none: `ChangeScene` sets `inBattle` to 0 by itself, and what comes then
is `Arrived`.

The four views carry the party, and `Member` ([[801]]) now has HP and SP with the most
of each. An event itself knows no party, so `Session::tell_rules` hands it over beside
the place, and the hook is made of the three.

`Heal { member, hp, sp }` and `Revive(id)` are taken at any hook. The book keeps them
as it keeps a note, and the next frame gives them by the game's own `EntryAffect`: 7
and 8 for HP and SP, 20 for a revival, by no one. So the numbers fly, the caps hold,
and nobody thanks a healer who is not there. A town has none of it.

In a script they are `fight_began`, `fight_ended`, `member_fell`, `member_revived`,
`heal(id, hp, sp)` and `revive(id)`. The example mod `mods/second-wind` uses them in
fifteen lines: after a fight everyone who is up gets a fifth of their HP and SP back,
and by its switch the fallen get up. The launcher's Recent list says who fell to whom
and who was brought back; the fights' begins and ends are in the journal and not on
the list, where the foes are already.

## Checks

`session::tests::fights` in story area 14's field: a goblin put beside the party and
felled is told as a fight begun and ended with the three of them, and a toy rule's
healing lands on the frame after; Mia felled by a goblin is told with the goblin, and
raised. `session::tests::happened` holds a rule's diary of event 3's fight against the
journal's. `second_wind_heals_who_is_up_and_raises_if_told` runs the example.

**Still unknown:** nothing
