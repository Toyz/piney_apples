---
number: 692
title: Battle damage and skill-flow calls take one BattleCx
date: 2026-12-21
area: battle, build
files: crates/piney-battle/src/rules/mod.rs, crates/piney-battle/src/rules/damage.rs, crates/piney-battle/src/rules/flow.rs
started: 2026-12-21T09:43:45-07:00
took: 20m
---

# 692. Battle damage and skill-flow calls take one BattleCx

The battle rules' damage and skill-flow calls take one context, `rules::BattleCx` (tables, scene, `rand()`, the frame's `Env`, the events), in place of five loose arguments. Behaviour is unchanged; the harnesses that replay the game's own calls through `battle_probe` agree as before.

What changed in `crates/piney-battle/src/rules`:

- `damage::calc_battle_damage(t, att, tgt, Swing, rng, env, ev)`: `Swing { sk, mag, roll, listed, self_hit }` carries one swing of `CalcBattleDamage` (gcmn 0x0056d910). The private `calc_battle_damage_on` merged into it: `self_hit` is a field, `Swing::new` leaves it false.
- `protect` takes the swing and a `ProtectIn` of what the hit worked out (adjusted roll, Exdefense held, `npd`, element damages, damage, attack stat, kind, attacker id).
- `calc_damage_in(cx, me, target, sk, mag, roll)`.
- `skill_damage`, `skill_damage_at`, `skill_damage2` (`ccSkillDamage` 0x00573e60, 0x005743c0, `ccSkillDamage2` 0x005746d0) take `cx` and an `Attack { me, sk, sid }`. The attribute critical, the hit with its `EntryAffect(1, dmg, sid)`, the party AI's `ChatAttack` and the x2/x0.5 magnification were closures written twice; they are `Attack`'s methods now, written once.
- `flow::SkillRun::main(cx, frame, out)`, `check_note`, `note_event_affect(cx, frame, kind)`, `Skills::frame(cx, anim, base)`, `player_attack_note(cx, me, last_dist)`, `fellow_attack_note(cx, me, arms, dist_tg)`. `flow::Frame` lost its `env` (the context has it).

Callers moved: the bosses' `hit`, the enemy motion's `hit`, Kite's and the fellows' note 0x8005, piney-world's spell damage, traps and `ccThSkill` walk, `battle_probe`, the disc tests and two piney-game tests. `#[allow(clippy::too_many_arguments)]` goes from 137 to 125 in the workspace.

Checked: clippy clean on the workspace (all targets); piney-battle and piney-world tests pass; `test_battle_rs` on all four volumes, and `test_battle_kite_rs`, `test_battle_fellow_rs`, `test_battle_enemy_motion_rs`, `test_battle_boss_rs` on Infection and Mutation, and `test_battle_chat_rs` on Infection pass.

**Still unknown:** nothing. The rest of the battle group (a `SkillCall` for `skill::request`, `Skills::request` and the item skill requests, an `ItemCx`, the modify, recovery and `entry_affect` calls) is the next piece of the clean-up list.
