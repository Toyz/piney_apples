---
number: 694
title: Battle parameter structs, stage 2: no too_many_arguments left in piney-battle
date: 2026-12-21
area: battle, build
files: crates/piney-battle/src/rules/skill.rs, crates/piney-battle/src/rules/item.rs, crates/piney-battle/src/rules/affect.rs, crates/piney-battle/src/party/ai.rs, crates/piney-battle/src/enemy/motion.rs, crates/piney-battle/src/evparty.rs
started: 2026-12-21T11:27:31-07:00
took: 45m
---

# 694. Battle parameter structs, stage 2: no too_many_arguments left in piney-battle

The second half of piney-battle's parameter clean-up: every library function
that carried `#[allow(clippy::too_many_arguments)]` now takes a small struct
for the arguments that belong together. The library has no such allows left;
the workspace has 101, down from 125 after [[692]]. Behaviour is unchanged.
The structs only carry what the old arguments carried, and every touched
probe harness gives the same answers as before.

## The structs

| struct | replaces | used by |
| --- | --- | --- |
| `skill::SkillCall { cp, tp: Option, sid, stype: i8 }` | the `_ccSkillRequest(cp, tp, sid, stype)` arguments | `skill::request`, `Skills::request` / `add`, `item_skill_request` / `_param` / `_compel` |
| `item::ItemCx { t, scene, env, rng }` | the four resources of the item rules | `use_item_request`, `menu_use_item`, `ai_use_item`, `give_stat_items` |
| `skill::Modify { creator, sid, stype, force }` | `ccSkillModifyCondition`'s arguments but the target | `modify_one`, `skill_modify_condition`, `skill_modify_condition_at` |
| `skill::Cure { sid, count, stype, annihilated, listed }` | one frame of a cure | `recovery_system`, `cure_target` |
| `affect::Affect { by, kind, p }` | one `EntryAffect` | `entry_affect` (about 30 direct callers; the world wrappers keep their signatures) |
| `ai::SysMsg::new(name, sender, receiver).carrying(param, pointer)` | `ccAISysMsgSend`'s seven arguments | `Crew::send(msg, delay)`, 50 callers |
| `motion::Steer { md, dd, spd, reduce }` | `actMove`'s seven, as (target, rate) pairs | `act_move` |
| `evparty::HoldReach { ctrl, foes, kite, boss }` | what `ccThEvHold` reaches besides the characters | `hold_frame` |
| `entry::Circles { ofs, event_area, start }` | what `SetMagicCircle` reads of the field | `world_set_magic_circle` |
| `item::List { at, slots, storage }` (private) | where an item list sits | `add_to_list` |

`SkillCall::item(cp, tp, sid, flag)` is `ccItemSkillRequest`'s flag-to-stype
rule (flag 0 is stype 1, else 2), written once instead of in `item_skill`.
`SkillCall::own` is stype 0. `SkillCall::target()` is the caster for a null
`tp`. `Skills::request` already made that substitution before calling
`skill::request`, so moving it into the call changes nothing. `Crew::send`
copies the message's fields but not its state or delivery time. That is
what the old per-field writes did. The four places that forward a received
message now pass it whole (`..*m`).

Smaller pieces: `path_finding_cells` takes its two cells as `[x, y]` pairs,
and `magus::Needle::new` / `Needles::alone` take `[scale, speed, alpha]` and
`[t0, t1]`. Fidchell's `on_magic_camera_at` has seven arguments. That is
clippy's limit, not over it, so its allow and a dead `let _ = b;` are gone.

Left for later: the battle probes' ten `frame_json` / `chat` /
`skill_main` helpers, which are example code and mostly one shape repeated
per boss. `stype` stays an `i8` with the `flow::stype` constants rather
than an enum, because `SkillRun` and `ItemSkill` serialise it as a number.

## Checks

`cargo clippy --workspace --all-targets` is clean. piney-battle,
piney-effect and piney-world tests pass. These harnesses pass on all four
volumes: battle_rs, items, party_ai, flow, enemy_motion, navi, spawn,
event, kite, fellow, chat, boss, the boss probes (corbenik a/b/c, gorre,
macha, magus, tarvos, innis, fidchell, kyvia), boss_effect, party, drain
and enemy_ai.

**Still unknown:** nothing. The probes' ten allows and the world, effect, gs
and fieldui groups are separate items on plans/rust-cleanup.md.
