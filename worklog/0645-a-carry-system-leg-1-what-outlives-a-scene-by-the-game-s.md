---
number: 645
title: A carry system, leg 1: what outlives a scene, by the game's lifetimes, and one Carry the World owns
date: 2026-11-15
area: engine, world, save, decomp, volumes
files: crates/piney-desktop/src/save.rs, crates/piney-data/src/rand.rs, crates/piney-desktop/src/staffroll.rs, crates/piney-world/src/carry.rs, crates/piney-world/src/world.rs, crates/piney-game/src/session.rs, crates/piney-game/src/area.rs, docs/engine/field-game.md
started: 2026-11-15T09:45:45-07:00
took: 2h 7m
---

# 645. A carry system, leg 1: what outlives a scene, by the game's lifetimes, and one Carry the World owns

The clean-up's carry item ("what outlives a scene is scattered over
`SaveState` and the session") started as a survey of everything the port
keeps across a scene and where the game keeps each, on all four volumes
(the table is in the relay's handoff and docs/engine/field-game.md's new
"What outlives a scene"). The game has no carry: memory has four
lifetimes, and the design follows them.

## The game's lifetimes

- **Main's image and bss**, power-on to power-off. `_start` zeroes bss
  once; nothing loads main again. `rand()`, `ccRandS`'s `lastRnd` (INF
  main 0x00378aec, MUT 0x0038ba6c, OUT 0x00386e34, QUA 0x00279734; only
  `ccRandS` writes it, 0x001d9c34), `ccRand`'s `mt`/`mti` (INF 0x003ff400,
  0x00377fd0; MUT 0x0040f400, 0x0038af70; OUT 0x003ff400, 0x003862d8; QUA
  0x002ff400, 0x00278c58; `ccInitRand`'s one caller is ccSetupGameCtrl,
  0x00168c78), `fieldrand` (`seed`/`randcnt`), the scroll statics and
  pulses, WORLD's ambient statics, the blur statics, `StartPos`,
  `gtHackFlag` (INF 0x00378a98, MUT 0x0038ba18, OUT 0x00386dd0, QUA
  0x002796d0), `DESKTOP_FLG`, `ccSpcManager`/`ccPartyManager`,
  `partyStrategy`, the cameras.
- **Heap objects made at boot and never freed.** `ccThMother` (INF main
  0x00167940) news `game`, `saveSys`, `saveData`, `eventMng`
  (0x00167a74-0x00167ae8); `__sinit_world_man.cpp` (0x00375740) news
  `worldman`. Its soft reset (request 1 loops to 0x00167b18) deletes the
  threads and re-Inits three: `ccGame::Init` (0x00167180: +0x0-0x10,
  `setupMode` +0x50, +0x64-0x7c, then `InitScene`), `ccSaveData::Init(1)`
  and `ccEvent::Init` (0x001a6ca0: operate +0x770 0, operateSet +0x778
  -1, not +0x7b4 normalCamID). `saveSys`, `worldman` and `ccSys` go on.
- **GCMN.PRG's data**, from one load to the next ([[592]]).
- **The area's heap**: `WORLD_MAN.dungeon[]` and `eventmap` until
  `WORLD_MAN::Quit`; the resident files until a set-up's
  `ccFileExistCheck` (INF main 0x001640f0) drops what its list lacks:
  ccSetupDesktop 0x00168474, ccSetupToppage 0x001686c4, the soft reset on
  gcmn's list 0x00167bdc, ccSetupGameCtrl 0x00168f88.

## What changed

1. `SaveState` holds main's memory and gcmn's data as two groups,
   `MainMemory` (the generators, `fieldrand`, the scroll statics, the
   ambient statics from the executable's start values with no `Option`)
   and `GcmnData`; `carry_memory` keeps both whole through the soft
   reset, `load_gcmn` sets gcmn's back. The port's soft reset dropped
   `lastRnd` and `ccRand` (both main bss): it now keeps them
   (`a_game_over_ends_at_the_title` checks the title holds the field's).
2. One type per generator in `piney_data::rand` (newlib's `rand()`,
   `Genrand`, `rand_s`, `init_rand`): piney-desktop's `CRand` and
   `CcRand`, piney-stream's `Rand` and piney-world's `mt` put/take are
   gone. The staff roll (`ccThStaffRollCtrl`, desktop.prg 0x004126d0)
   srands and draws main's `rand()` and `ccRand` in place; it used to
   draw `ccRand` from a copy it never handed back.
3. `piney_world::carry::Carry`: ccGame's scene and `setupMode`,
   `WORLD_MAN` with the area it keeps, the resident area file with its
   written dummies, the party, `StartPos`, `gtHackFlag`, the blur
   statics. `World::enter` takes it (and hands it back if the set-up
   fails), `World::leave` gives it back on every way out; the session
   holds it in place of nine fields. Differences this settled:
   - Log out, the scripts' `mode 3` and the soft reset dropped the party
     and `gtHackFlag` the area left (the session kept the last scene
     change's); they are main's memory and now go on.
   - The soft reset left the scene; `Carry::soft_reset` is `ccGame::Init`.
   - The next mode's `ccFileExistCheck` frees the area file
     (`leave_for_mode`).
   - `ccGame.gameCnt` stopped on the World's scene through a change's
     fade and the session's copy was taken only from a `ChangeScene`, so
     a gate's words lost the time spent in the area; one ccGame now.
   - Log in reset `partyStrategy` (main 0x00378ce0) with the party; only
     `ccSpcSetOperation` writes it (gcmn 0x005a1974-0x005a19a0), so
     `Carry::log_in` keeps it (`log_in_keeps_the_party_strategy`).

## Checks

On e83f138 (code 4113e2d plus the clippy fix), 2026-11-15:

- Harness, four volumes each: test_town02_rs, test_town03_rs,
  test_grunty_rs, test_merchcam_rs, test_race_rs, test_field_rt,
  test_field_ambient_rs, test_map_rs, test_world_rs, test_lights_rs,
  test_dungeon_rt, test_evarea_rs, test_evchar_rs, test_area_rs,
  test_party_rs, test_gate_out_rs: 64 of 64 pass.
- Battle pins: 291 calls over eleven fights, none differ (this
  worktree's battle_probe at 4113e2d).
- piney-game 348 passed, 0 failed, 153 ignored; the crates' 39 test
  binaries pass; `gen --check` current, clippy and fmt clean.
- Golden shots against world2/shots/base (made from edb7810 on the same
  day): 4,550 files, 3 differ, all `dungeon_shots` digests
  (`mutation-d0`, `outbreak-d0`, `quarantine-d0`, frames 166-314). Every
  picture is equal; only the frames' event digests change. In those runs
  Kite walks through a door into block 1 by himself, and the harness's
  `room_select(0, 3)` then lands in that change's fade: the World's
  ccGame moves on to block 3, which the session used to ignore (it kept
  the scene of the first `ChangeScene` event). With one ccGame the
  second change stands, as `ccGame::ChangeScene` (INF main 0x00167380)
  has no guard, so the scene-sound inputs (camera, Kite) differ while the
  screen is still dark. No game path calls a scene change while the tasks
  sleep; only the harness does.


**Still unknown:**
- eventMng across scenes: the port makes `World.evcam` and
  `regist_npc_num` anew per scene while `ccEvent::Init` runs only at boot
  and a soft reset (normalCamID +0x7b4 among them): handoff step 6.
- camera.cpp's cameras across scenes (main bss; `cameraInit` at log in,
  INF main 0x0016893c): step 7.
- `WORLD_MAN::Init` at log in (INF main 0x0019ccb0 zeroes mirageFlag,
  position, hackFlag, prevFlag, eventAreaNumber, the map modes, warpFlag
  and makes a random area; the port keeps the last `WorldMan`) and what
  `WORLD_MAN::Quit` keeps through a soft reset: step 8.
- `Spcs` mixes owners (eventMng's `spcMode`, gcmn's `storeCondition` at
  INF 0x0072fb00, main's party), and ccStoreSpcCondition after the
  scripts' `mode 3`: step 8b.
