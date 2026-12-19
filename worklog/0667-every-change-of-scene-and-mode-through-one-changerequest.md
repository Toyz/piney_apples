---
number: 667
title: Every change of scene and mode through one ChangeRequest path; the gate's warp puts the town to sleep
date: 2026-12-19
area: engine, world, decomp
files: crates/piney-game/src/session.rs, crates/piney-game/src/area.rs, crates/piney-game/src/mode.rs, crates/piney-game/src/world.rs, docs/engine/field-walk.md, plans/rust-cleanup.md
started: 2026-12-19T12:09:14-07:00
took: 16m
---

# 667. Every change of scene and mode through one ChangeRequest path; the gate's warp puts the town to sleep

This is the clean-up's scene-transitions item. In the game every change goes through `ccGame::ChangeRequest(num, sf)` (INF SLUS_202.67:0x001671e0). Its callers in INF are `ChangeScene` (0x00167484), `ccThMother`, `ccDtMenu::ResetMenu`, the scripts' `mode` and `scene` (`ccEvent::Execute` +0x7534, +0x7570), gcmn's `LogoutMenu`, `ResetMenu` and `ccOpenGameOverMenu`, the desktop's `ChooseMode`, the top page's `_Exit` and the demo's `ccThDemo`. The function does the same for every caller:

| step | what |
| --- | --- |
| queue | `num` into the first empty `game.request[4]` slot |
| `InitScene` | unless `num` is 6 |
| `ccSound::gameInterrupt` | always |
| clocks | `gameCnt[0]` 0; `[1]` when `CheckSceneReplace`; `[2]` when `areaPrev` is 0 or -1 |
| `ccDisableThEvent` | always |
| sf 7 only | `fontOffFlip`, `ccLayer::OffFlipExcept`, the `ccSys` count down, `ccSleepNoSleepThread(1, 1)` |

The gate's `WORLD_MAN::SetGenerateCode` (0x0019eea0) calls `SimGenerateCode`, then `ChangeArea` or `ChangeScene`. So it reaches `ChangeRequest(6, 7)` like Gate Out, a door or the stairs.

The port handled the request in five places, each differently:
- **The world's `Request::ChangeScene`** (a menu's or a door's `ChangeArea`): set `leaving`, deleted the ride, disabled the event task and put the tasks to sleep.
- **The gate's `GoToArea`:** only disabled the event task. The town's tasks walked and drew under the warp's fade.
- **The scripts' `scene`:** disabled the task and put the world to sleep, but left `leaving` unset and the ride standing.
- **The session's `leave` and `go`:** started the fade.
- **The mode change:** pushed `gameInterrupt` on its own.

`Session::change` held seven arms, each leaving its stage its own way.

Now there is one path on each side.
- **`AreaMode::change_request(SceneTo)`** is the request's part in the area. It disables the event task (`Setup::Left`), puts every task to sleep, deletes the ride (`ccThPuccigusoDelete`, the task's delete function) and raises `Event::ChangeScene(SceneTo)`. It runs once: a later request is dropped.
  - `SceneTo` has three cases: `Made(Scene)` (the world's `ChangeArea` / `ChangeScene`), `Words([i32; 3])` (`SetGenerateCode`) and `Story(SceneChange)` (the scripts' `scene` after `area`).
  - `Event::GoToArea` and the session's per-frame read of `scene_change()` are gone.
- **`Session::change_request(Change)`** takes `Change::Mode(num)` or `Change::Scene(SceneTo)`. It pushes `gameInterrupt`, then either sets the mode up (after `LOAD_FRAMES` from the title) or starts the fade.
  - A scene change also gets `ccSoundFadeOut` when replaced: `Made` by `Scene::changed`, `Words` always, `Story` by `replaced_by`, with a Root Town the port lacks refused.
  - `Session::go`, `Session::leave` and the `Pending` enum are gone. `SessionState.pending` holds a `SceneTo`, and its `Words` and `Story` serialise as before.
- **`change_mode`** first asks `goes_to(num)` (the table of ported pairs). It then leaves the stage once with `leave_stage`, which gives a `Left { state, vm, scene, card_position }`: the title's save, rules and card place, the desktop's story `scene`, and The World through `leave_for_mode`. Finally it enters the next mode. The DesktopEntered rule hook is unchanged.

Behaviour changes, all from the table above:
- The gate's warp puts the town to sleep for its fade.
- A story `scene` deletes a ride and sets `leaving`. The console's `town` during a story scene's fade is now dropped.
- A story `scene`'s `gameInterrupt` now comes with the area's events in frame order, not after them. The game puts every other task to sleep after the event task's request, so nothing in that frame comes after it.

The event order otherwise holds:
- The world's `Made` keeps its place among the world's requests.
- `Words` is pushed where `GoToArea` was.

Checks: piney-game's tests on scene, gate, town, warp, door, stair, log, reset, title, desktop, story, mirror, shrine, kept, music, change, leave, area, ride and grunty: 162 passed, 0 failed, 45 ignored. The run used four threads at 400% CPU (6 min 7 s). The 45 ignored are the long playthroughs, not run. clippy and fmt are clean. field-walk.md describes the path.

**Still unknown:** whether a mode request arriving during a scene's fade out (game.request[4] holds both) should wait for the fade; the port sets the mode up at once, as before
