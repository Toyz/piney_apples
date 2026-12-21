---
number: 690
title: Draw parameter structs: piney-world's model, anim and body draws
date: 2026-12-21
area: render, build
files: crates/piney-effect/src/draw.rs, crates/piney-effect/src/portal.rs, crates/piney-game/src/host/fx.rs, crates/piney-game/src/session/tests/boss_fx.rs, crates/piney-world/src/chara/body.rs, crates/piney-world/src/chara/char.rs, crates/piney-world/src/chara/foe.rs, crates/piney-world/src/chara/kite.rs, crates/piney-world/src/draw.rs, crates/piney-world/src/dungeon/mod.rs, crates/piney-world/src/event/gate.rs, crates/piney-world/src/field/area.rs, crates/piney-world/src/grunty/mod.rs, crates/piney-world/src/systems/mod.rs, crates/piney-world/src/town/mod.rs, crates/piney-world/src/world.rs, plans/rust-cleanup.md
started: 2026-12-20T23:12:56-07:00
took: 1h 13m
---

# 690. Draw parameter structs: piney-world's model, anim and body draws

The first group of the draw parameter structs. piney-world's model, anim and body draws had grown by telescoping: each new piece of state the game's draw takes (a fog, a texture swap, a blend, the blades' own transparency) got a new function that passed one more argument to the next. Four structs replace those chains.

## The structs

- `draw::Target { layers, layer, to_screen }`: where a draw goes, the frame's layers, the layer (`WORLD_MAN::SetActiveLayer`) and world to screen.
- `draw::ModelOpts { edits, fog, tex_swaps, blend }` (`Default`): what a draw changes from the model's own. One `draw::model(&mut Target, &Draw, &ModelOpts)` replaces `model`, `model_edited`, `model_swapped` and `model_blended`.
- `town::AnimDraw { file, play, root, extra, alpha, rows, lights, fog, blend }` with `AnimDraw::new(file, play, root)` for the plain case. One `town::anim_draw(&mut Target, &AnimDraw)` replaces `anim_draw`, `anim_draw_on`, `anim_draw_fog` and `anim_draw_blended`. The old `anim_draw` had no caller left.
- `body::BodyLook { alpha, lights, shaded, clut_swaps, fog, arms }` with `BodyLook::new(alpha, lights)`. `arms: None` is the character's own transparency, which is what `draw_fog` passed to `draw_parts`. One `Body::draw(&mut Target, &Play, root, &BodyLook)` and one `Body::draw_char(layers, to_screen, play, pos, dirc, &BodyLook)` replace `draw`, `draw_fog`, `draw_parts`, `draw_char`, `draw_char_fog` and `draw_char_arms`.

field/area.rs's `model_fogged`, a pass-through to `model_edited`, went too. The call sites (world.rs's combat and picture draws, the systems' requests, the dungeon's rooms and block, the field's tiles and covers, foes, Kite, `Char`, the Grunty's three bodies, the chaos gate, piney-effect's draw and portal, piney-game's fx host and one test) now name what they change and take the rest from the defaults.

`#[allow(clippy::too_many_arguments)]` went from 148 to 137, and the change is 206 lines shorter.

## Checks

Every draw keeps its arguments' values and order inside the one function, so the draw lists should be identical. The golden shots hold that. scratch/world2/shots.sh was taken at a87cd268 (a worktree at HEAD) and again with the change, and all 4528 images are byte-identical:
- the towns on INF, OUT and QUA;
- the story maps, field types, dungeons, dressed rooms and the field and dungeon sweeps;
- event 11's church and warps, the breath, ocarina and gimmick fields;
- the boss stages (Skeith, Macha, Kyvia);
- the Grunty, race, ride, mirror world, staff roll, gate hack and shrine shots.

- Clippy clean on the workspace (all targets).
- Unit tests pass: world 140, effect 44, and piney-game's boss_fx tests (10).

**Still unknown:** nothing.
