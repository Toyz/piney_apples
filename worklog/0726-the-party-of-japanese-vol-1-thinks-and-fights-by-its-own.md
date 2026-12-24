---
number: 726
title: The party of Japanese Vol. 1 thinks and fights by its own rules
date: 2026-12-23
area: battle, volumes, test
files: crates/piney-battle/examples/battle_probe/evparty.rs, crates/piney-battle/examples/battle_probe/fellow.rs, crates/piney-battle/examples/battle_probe/kite.rs, crates/piney-battle/examples/battle_probe/main.rs, crates/piney-battle/examples/battle_probe/navi.rs, crates/piney-battle/examples/battle_probe/party_ai.rs, crates/piney-battle/src/chara.rs, crates/piney-battle/src/enemy/motion.rs, crates/piney-battle/src/party/ai.rs, crates/piney-battle/src/party/ai/first.rs, crates/piney-battle/src/party/ai_move.rs, crates/piney-battle/src/party/chat.rs, crates/piney-battle/src/party/fellow.rs, crates/piney-battle/src/party/follow.rs, crates/piney-battle/src/party/kite.rs, crates/piney-battle/src/party/motion.rs, crates/piney-battle/src/party/navi.rs, crates/piney-battle/src/rules/affect.rs, crates/piney-battle/src/rules/damage.rs, crates/piney-battle/src/rules/exp.rs, crates/piney-battle/src/rules/flow.rs, crates/piney-battle/src/rules/skill.rs, crates/piney-battle/src/tables.rs, crates/piney-data/src/volume.rs, crates/piney-world/examples/world_probe.rs, crates/piney-world/src/combat/gate_out.rs, crates/piney-world/src/combat/mod.rs, crates/piney-world/src/world.rs, plans/japanese.md, tools/battle.py, tools/dungeon.py, tools/test_battle.py, tools/test_battle_chat_rs.py, tools/test_battle_fellow_rs.py, tools/test_battle_flow_rs.py, tools/test_battle_kite_rs.py, tools/test_battle_navi_rs.py, tools/test_battle_party_ai_rs.py, tools/test_battle_rs.py, tools/volume.py
started: 2026-12-23T18:03:54-07:00
took: 2h
---

# 726. The party of Japanese Vol. 1 thinks and fights by its own rules

The party of Vol. 1 of Japan thinks and fights by that disc's own rules: `ccAI`
and `ccAISystem` (personal.cpp), the members' and Kite's frames, their routes,
and the rules of a hit, a skill and a condition. Vol. 1 has the first AI of the
eight programs, and it is a simpler one. The rules are in
[the page of Vol. 1](../docs/engine/japanese-vol1.md), "The party's AI" and "A
fight"; this is how they were found.

## The shape of the difference

Some 80 functions of the AI act differently from Infection's, and some 50 of
Infection's do not exist. Nearly all of the missing ones are one idea that came
later: members that plan. America's keep a schedule of what each is about to do,
choose among four candidates for an attack, and split healing into twelve
functions. INFJ has one healing
routine, `ccAI::ChatCommandHealPlz` (gcmn 0x0052fa50), one candidate
(`SelectAttackSkill`, 0x0053add0), and no schedule, so two members may heal the
same wound.

So the port does not switch each of the 80 where it stands. The ones that
differ by a rule or a number ask `Ctx::first()`; the ones of another shape are
in `party/ai/first.rs`, and Vol. 2 of Japan on goes the usual way.

The fight is the reverse: the functions are the same and the numbers and orders
inside them moved. There are no elemental criticals and no immunities, a
condition lasts as long on the party as on a foe, and a roll of 0 misses where
America's always hits.

## What was easy to get wrong

- **A need nobody sees to.** The message bus holds 50 waiting and 50 delivered,
  and a place counts as free while its name is -1. The need of a character
  without an AI is sent with the name -1 too. It finds a free place, so the
  sender takes it as seen to, and nobody heals that character. It reads like an
  error of the port and is the game's.
- **Who is ill.** Asking a third member for a cure names the member who asks,
  not the one who is ill.
- **A goal cell nothing leads into.** `PathFindingInDungeon` (0x004c9b20)
  answers 0 where America's answers -1. Any answer but 0 sends the member
  straight after Kite, so Vol. 1's stands still.
- **The skill's id in an affect** is always 0: `ccSkillDamage` (0x00521bb0) does
  not pass it on.

## The harnesses

They named America's symbols and structures. `tools/volume.py` now gives the
places inside `ccAI` and `ccSkill` by disc (`ai_at`, `skill_at`), from each
disc's own debug symbols, and `battle.OLDER_NAMES` the signatures INFJ still
has. A check of a function INFJ lacks is skipped there by name.

## Checks

On `infection-jp`, against the running program: `test_battle_party_ai_rs.py`,
`test_battle_chat_rs.py`, `test_battle_navi_rs.py`, `test_battle_rs.py`,
`test_battle_flow_rs.py`, `test_battle_fellow_rs.py`,
`test_battle_kite_rs.py`. On the four American discs, the 40 harnesses of the
battle, the world and the dungeons, 160 runs.

**Still unknown:**
- the enemies of Vol. 1: a hit there only marks a foe (`ccEnemyInfluence`), and
  `affectEnemy` runs in the foe's own frame, so the harnesses give foes no
  affect of their own yet.
