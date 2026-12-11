---
number: 655
title: A member's Antidote or Restorative was silent: its item use ran after the effect task, which dropped its skill start
date: 2026-12-11
area: audio, battle, volumes
files: crates/piney-world/src/combat/stage.rs, crates/piney-world/src/combat/mod.rs, crates/piney-world/src/world.rs, crates/piney-game/src/area.rs, crates/piney-game/src/session/tests/cure_sound.rs
supersedes: 551
resolves: 551
started: 2026-12-11T13:26:34-07:00
took: 36m
---

# 655. A member's Antidote or Restorative was silent: its item use ran after the effect task, which dropped its skill start

Issue #76: "There is no sound played when Antidotes/Restoratives are
invoked." [[551]] found that Kite's own use from PERSONAL sounds the
game's one sound, the skill start's SE 104, and called the port right.
It is, for Kite. A party member's use was silent: no sound, no sparks, no
rings. That is the reporter's case whenever a member cures, by its own AI
or by CHAT's Designate Skill (Rip Teyn is the Antidote's skill, 178; Rip
Synk the Restorative's, 179: `itemTblR` rows 3 and 4).

## The game

A member uses an item from its AI: `ccAI::UseItem` (INF gcmn 0x00589410)
calls `ccUseItemRequest(me, target, code, 0)` at 0x005895a0, inside the
thread that decided it (`ccFellow::Attack` 0x0041e8b4, `ReadSysMsg`
0x0058bbe8/0x0058bc74, `ChatCommandExecute` 0x0058d3ec, all at
priority 48-50). For a skill item that is `ccItemSkillRequest` and
`_ccSkillRequest(cp, tp, sid, 1)` (0x00572860), whose stype-1 branch calls
`effSkillStart(cp, sid, 1, 0)` at 0x00572b58 at once; that ends in
`ccSeOn3D(104, pos)` for a party character (main 0x001d3968-0x001d3970,
type & 0x0700000f). The effects it made run their first `Main` in
`ccThEffect` (80) and the new `ccSkill` in `ccThSkill` (82), the same
frame. The chain is the same on the other three:

| | `ccAI::UseItem` call | stype-1 `effSkillStart` | `ccSeOn3D(104)` |
| --- | --- | --- | --- |
| MUT | gcmn 0x005b0ce0 | 0x00598308 | main 0x001e9220 |
| OUT | gcmn 0x005ada40 | 0x00594878 | main 0x001e078c |
| QUA | gcmn 0x004a03b0 | 0x004871b8 | main 0x001e7e0c |

## The port

`Stage`'s runtime queued the call (`Combat::member_items`) and
`AreaMode::member_item_steps` ran it after the world's frame: the rules,
then the steps, `Step::Skill` pushing `Show::SkillStart`. The effect task
had already taken the frame's shows (`fx_call` from `fx_seen`), and
`World::take_shows` reset `fx_seen` and handed the new show only to the
sounds, which leave `SkillStart` to the effects. So `effSkillStart` never
ran for a member's item: SE 104 and the start's sparks were lost, and the
item's skill first ran a frame late. An Antidote's or Restorative's only
sound is that 104, so a member's cure made none. A probe in event 3's
field: Orca's Antidote on Kite asked for no sound at all, his Health
Drink only the skill's two 75s, against 75, 104, 75 from Kite's menu.

The fix makes the use where the game makes it. `Stage::use_item` runs
`use_item_request` at the AI's `UseItemRequest` (its `ItemEnv` from
`combat::item_env`, shared with `Combat::use_item`; `Stage` now carries
the party and `Combat::parody`, read with the records each frame), then
takes the leading `Skill` and `EffHeal` steps there: the run is added and
its shows pushed before the effect task. What follows the first other
step (an affect, a wait, the menu's) is left in `MemberItem::steps` for
the runtime, which now plays it before the next frame's menu task, as
the menu's own uses are played, so its shows reach the effect task too.
That second move matters for the souls (ids 18-20: affect, then
`effHeal`), whose heal ring and 75 were dropped the same way.

## Tests

- `a_members_cure_sounds_the_skill_start`: on Infection (event 25),
  Mutation (105), Outbreak (205) and Quarantine (305), Orca holding an
  Antidote (Kite poisoned) or a Restorative (Kite asleep) is told by CHAT
  to cast 178 or 179; every event is routed to a headless engine from the
  session's first frame. Kite is cured, 104 is asked for at Orca's place,
  and the render is louder than with 104 held back. Before the fix: no
  sound at all on the first case.
- `a_members_soul_sounds_its_heal`: Orca told by a kind-7 system message
  to use a Mage's Soul on Kite; Kite's SP comes back and 75 sounds at
  Kite. Before the move: no sound.
- `a_member_uses_an_item` now goes through CHAT and the AI, and checks
  the heal landed (the run starts and ends inside one frame now, so it is
  never seen between frames).

Kite's own uses were checked again on all four volumes from PERSONAL in a
field (104 asked for and heard each time); in a town the item menu
refuses every recovery item (`game.area` 0, `refuse(m, 1)`), as the game's
ItemMenu does, so there is no town route.

**Still unknown:** nothing. A member's soul or wine (ids 18-22, an affect first) still has its affect and its effHeal made at the start of the next frame, not at the AI's call; the effHeal's sound is in the same frame as the game's call only for the leading skill or effHeal steps
