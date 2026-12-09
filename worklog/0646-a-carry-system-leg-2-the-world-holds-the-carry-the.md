---
number: 646
title: A carry system, leg 2: the World holds the carry, the generators drawn in place, ccGame and WORLD_MAN across modes as the game keeps them
date: 2026-11-16
area: engine, world, save, decomp, volumes, test
files: crates/piney-world/src/carry.rs, crates/piney-world/src/world.rs, crates/piney-world/src/area/mod.rs, crates/piney-world/src/combat/mod.rs, crates/piney-data/src/rand.rs, crates/piney-data/src/area/mod.rs, crates/piney-desktop/src/save.rs, crates/piney-fieldui/src/ctrl.rs, crates/piney-fieldui/src/talk.rs, crates/piney-game/src/session.rs, tools/test_gamectrl_rs.py, tools/test_area_rs.py, docs/engine/field-game.md
started: 2026-11-15T20:57:40-07:00
took: 3h 5m
---

# 646. A carry system, leg 2: the World holds the carry, the generators drawn in place, ccGame and WORLD_MAN across modes as the game keeps them

Leg 2 of the carry relay ([[645]]). The branch was rebased onto main's
enemy-list fix ([[604]], whose number leg 1's entry also had: leg 1 is
now 645). Then the World took the carry over whole, the game's
generators stopped being copied, and two lifetimes leg 1 had left open,
ccGame's across modes and WORLD_MAN's, were read from the code and run
in the EE.

## ccGame across modes

Every `ccGame::ChangeRequest` except mode 6's calls `InitScene` (INF main
0x00167250). `InitScene` (0x00167320) sets every scene word to -1,
`area` (+0x14) included; the port's `Scene::init` had area 0.
TOPPAGE's log in (`ccThToppageCtrl::_Exit`, toppage.prg 0x00401458) is
`ChangeRequest(5, 8)` and then `ChangeArea(0, lastTown)`. So log in
arrives with `areaPrev` -1, and `ccSetupGameCtrl` runs `SetSpcItemTown`
for any `areaPrev` but 0 (0x00168d94): log in restocks the members' kit.
[[309]]'s table said log in had `areaPrev` 0; the code says -1.

- `Scene::init` is `ccGame::Init`'s scene: the clocks zeroed, then
  `init_scene`. `Scene::change_request(mode)` is `InitScene` for any
  mode but 6, then the three clocks. `change_scene` ends in
  `change_request(6)`, as `ChangeScene` (0x00167380) ends in
  `ChangeRequest(6, 7)`.
- Log in runs `Scene::log_in` on the carry's own scene. `gameCnt[3]`
  now runs on from power-on, as no request zeroes it.
- Leaving The World for any other mode (`leave_for_mode`: log out, the
  scripts' mode 3, the soft reset's `ChangeRequest(1, 7)`, the game over)
  applies the request to the carry's scene. `WORLD_MAN::Quit` then sees
  area -1 and frees every map it kept (0x0019cb90). Before, a soft reset
  from a dungeon carried the dungeons through.

The new `scene` case in test_gamectrl_rs runs `ccGame::Init`,
`ChangeRequest`, `ChangeArea` and `ChangeScene` natively, 1,500 random
runs on each volume, against the port's `Scene`. All match. The case
also found that Mutation on set `server = town` in `ChangeScene` (MUT
0x0016756c), where Infection reads @1489 by the town. The two agree for
towns 0-4. They differ for Quarantine's town 5 and for a town of -1;
that is handoff step 3d.

## WORLD_MAN: always one, Init at log in

`__sinit_world_man.cpp` (0x00375740) builds `worldman` with the
constructor (0x0019c5b0) before `main`. The carry's `world_man` is no
longer an `Option`; at power-on it holds the constructor's zeroes.
`ccSetupNewGame` calls `WORLD_MAN::Init` (0x0019ccb0), which leg 1 kept
only for `fieldrand`. Init:

- sets `hackFlag` (+0xf0) to 2, whatever the crisis;
- loops `SimGenerateCode` over random first-group words until the area
  is neither a story area nor a lake;
- sets `eventAreaNumber` (+0x120) to `game.field` when that is not 0.
  After log in's `InitScene` it is -1, and `SetABC` makes nothing below
  13.

It leaves `eventStartPos` (+0x70) alone. `world_man_init` now returns the
area too, and `WorldMan::init` applies it. test_area_rs's Init case
compares the words, the field seed, `eventAreaNumber` and `hackFlag`
over 300 counts on each volume: no mismatch.

## The World holds the carry

- `World.carry` holds what leg 1 unpacked at `enter` and packed at
  `leave`: the scene, setupMode, WORLD_MAN, the party, gtHackFlag, all
  four `StartPos` entries, and the blur statics. The boss's frame reaches
  the blur statics through `Tasks.blur`.
- WORLD_MAN's maps are `KeptMaps { dungeons, event_map }`, as the game
  holds `dungeon[3]` and `eventmap`. They replace the either-or `Kept`.
- `rand()`, `lastRnd` and `ccRand` are one `piney_data::rand::Gens` in
  `MainMemory`. The battle's tasks draw from it through `Tasks.gens`, and
  Combat's calls from outside the frame take it. Combat's copies are
  gone, and so are `with_live_state` and `state_out`'s generator copies.
- The menus' `rand()` and `ccRand` draw from main's at the call.
  `MenuRand::load`/`state` and `TalkState::load_cc`/`store_cc` are gone.
- `carry::Resident` is one resident record: the files the last set-up
  read (loadCheck's set and the `--dvd` timing) and the area file with
  its written dummies. The session's own set is gone.

## Checks

On the code tip f5f5a4f (docs 96bfc16), 2026-11-15:

- Harness, four volumes each: leg 1's sixteen (test_town02_rs,
  test_town03_rs, test_grunty_rs, test_merchcam_rs, test_race_rs,
  test_field_rt, test_field_ambient_rs, test_map_rs, test_world_rs,
  test_lights_rs, test_dungeon_rt, test_evarea_rs, test_evchar_rs,
  test_area_rs, test_party_rs, test_gate_out_rs). Also the ones whose
  probes the diff touches: test_gamectrl_rs, test_foe_rs,
  test_bosscam_rs, test_evcam_rs, test_cinema_rs, test_camera_shake_rs
  and test_dust_ctrl_rs. 90 of 92 runs pass. The two that fail are
  test_gamectrl_rs's `test_select` on Outbreak and Quarantine: 2,689 of
  3,000 cases, with `ccSortCmnd`'s distances 1 ULP off. Main e58ca34
  fails it the same way (a temporary worktree), so it is not this
  branch's. The new `scene` case passes on all four.
- Battle pins: 291 calls over eleven fights, none differ. Probe line:
  "probe: /mnt/data/claude/targets/wt-carry/release/examples/battle_probe
  (2026-11-15 21:29:54), tree: /mnt/data/claude/wt-carry at 96bfc16".
- piney-game 348 passed, 0 failed, 153 ignored. The crates' 39 test
  binaries pass. `gen --check` is current; clippy, fmt, cairns and
  docs are clean.
- Golden shots against world2/shots/base (e58ca34's, the same day):
  4,550 files, 22 differ. A shot of each set at each commit puts every
  difference in 9b786ac. Turning off one change at a time in a
  throwaway worktree found each cause:
  - `dungeon_shots` {mutation,outbreak,quarantine}-d0 digests: the same
    3 as leg 1 (the harness's room change inside Kite's own fade).
  - `mac_anu_chat_shots` chat-3000 and 3020, and `event_11_warp_shots`
    0075-0110: log in now arrives with `areaPrev` -1. The stream
    instruction then makes no file-list reload after Mac Anu's opening
    stream: `ccEvent::Execute` reloads only with status 5 and area
    equal to `areaPrev` (INF main 0x001aa0c8, 0x001aa170). So the
    walking PCs keep their log-in registration. With the reload test
    widened to -1, both sets equal base.
  - `staff_roll_shots` (9 of 12): event 314 begins on the desktop with
    the scene as power-on's `InitScene` leaves it, area -1 (it was 0).
    Its `scene 1 0 126` therefore has `areaPrev` -1. The field case of
    `ccSetupGameCtrl` runs `SetTradeItemTown` only for `areaPrev` 0
    (0x00168e7c), so its NPC draws of `rand()` no longer come before
    the ending's stream, which takes `rand()` from there. With
    `scene_init`'s area 0, the set equals base.
- Ignored playthroughs: infection, mutation and outbreak_whole_story
  pass. quarantine_whole_story stalls after event 311 at frame 656,400
  (field 12, Kite at -646, -4155). Main e58ca34 stalls at the same frame
  in the same place ([[597]]'s known stall at event 312).

**Still unknown:**
- `WORLD_MAN::Quit` by area at each set-up, and `GO(2)`'s reuse by slot.
  The code is read: Quit at area 2 frees `dungeon[dungeonPrev]` when the
  dungeon number changes (0x0019cb3c-0x0019cb84), and GO(2) takes any
  non-null slot (0x001a0bc8). So the game makes a lake anew on the way
  back up, where the port keeps it ([[191]], [[343]]). Not yet built
  or run in the EE: handoff step 8.
- ccGame::ChangeScene's server rule per volume (Quarantine's town 5,
  town -1): handoff step 3d.
- The streams' `rand()` copy (`World::set_rand` and the modes'
  hand-backs), the design's `Carry.state`, and `state_out`'s statics
  put: handoff step 3c. `AreaCore.field_rand`: step 4.
- eventMng, the cameras and `Spcs` across scenes: handoff steps 6, 7
  and 8b.
