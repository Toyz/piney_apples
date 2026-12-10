---
number: 647
title: A carry system, leg 3: the streams' rand in place, the server by executable, WORLD_MAN::Quit by area, eventMng's camera, tcam, gcmn's bss as each load leaves it
date: 2026-12-09
area: engine, world, decomp, volumes, test
files: crates/piney-world/src/carry.rs, crates/piney-world/src/world.rs, crates/piney-world/src/area/mod.rs, crates/piney-world/src/camera/mod.rs, crates/piney-world/src/chara/party.rs, crates/piney-event/src/vm/mod.rs, crates/piney-stream/src/lib.rs, crates/piney-game/src/session.rs, crates/piney-game/src/desktop.rs, tools/test_gamectrl_rs.py, tools/test_world_rs.py, tools/test_party_rs.py, docs/engine/field-game.md
resolves: 646.1, 646.2, 646.4
started: 2026-12-09T16:15:38-07:00
took: 5h 37m
---

# 647. A carry system, leg 3: the streams' rand in place, the server by executable, WORLD_MAN::Quit by area, eventMng's camera, tcam, gcmn's bss as each load leaves it

Leg 3 of the carry relay ([[645]], [[646]]). The branch was rebased onto
main e0ad20f (fast-forward, [[644]]) and leg 2's open steps taken in the
handoff's order, each decided by the code and run in the EE on all four
volumes: 3c, 3d, 8, 6, 7 and 8b. Steps 4 and 5 (the systems reaching the
carry in place, their statics typed) were not started; they are listed
at the end.

## Rebase

The rebase onto e0ad20f was clean in the code. Leg 2's 92 harness runs
were run again on the rebased tip: 92 of 92 pass (the two
test_gamectrl_rs `test_select` failures of [[646]] are gone on main's
tip). Battle pins: 291 calls over the eleven fights, none differ.

## 3c: the streams draw main's rand() in place

piney-stream's `Stream` took a copy of `rand()` at its start and handed
it back each step (`StreamPlayer::rand`, `World::set_rand`, the title's,
the desktop's and the area's hand-backs). It now takes `&mut Rand` at
`with_options`, `StreamPlayer::start` and `step`, as the game's stream
code calls main's `rand()` itself. The ending's and the selector's draws
take the session's generator. `HostWorld::state_out`, which only the
hand-back used, left the trait.

## 3d: ChangeScene's server by the executable

Infection sets `server` from @1489 for a town of 0 or more (INF main
0x001673cc-0x001673ec). Mutation, Outbreak and Quarantine set it to the
town whatever it is (MUT 0x00167560-0x0016756c, OUT 0x001667b0, QUA
0x00166640): Quarantine's town 5 is server 5, a town of -1 is server -1.
`Scene` carries the executable whose code runs it (`Scene::exe`,
`Scene::init(exe)`), `area::server_of_town` gives each rule, and
`Carry::power_on(exe)` replaces Carry's `Default`. test_gamectrl_rs's
scene case now draws towns -1 to 7: 1,500 cases, 0 differ on each volume.

## 8: WORLD_MAN::Quit by area, GO(2) by slot, a lake made anew

`KeptMaps` holds the generated field (`WORLD`, +0x434) beside
`dungeon[3]` and `eventmap`. `Carry::quit_maps` runs `KeptMaps::quit`
with the next scene's area, as `WORLD_MAN::Quit` (INF main 0x0019c740,
MUT 0x001b1080, OUT 0x001a6dd0, QUA 0x001ae5e0) runs with `game.area`
already the next one's:

- a field keeps `WORLD`, and the event map only for area 15 (0x0019ca08);
- a dungeon keeps the three dungeons but `dungeon[dungeonPrev]` when
  `CompDungeon` is 0 (0x0019cb3c-0x0019cb84);
- any other area keeps nothing.

`ccThFieldDispDelete`'s call (0x001a440c) is the set-up's first act;
the scripts' `area n` (0x001b0514) quits for n 1-13 outside a town.
GO(1) reuses a kept `WORLD` without `SetHackFlag`, `Init` or `Generate`
(0x001a0700, 0x001a07a8) and puts `fieldrand` from `fieldSeed`. GO(2)
takes `dungeon[game.dungeon]` whenever it is held (0x001a0bc8) and
writes nothing to `fieldrand` there (MUT 0x001b5cb4-0x001b5cfc). Its
lake branch runs after a new dungeon's set-up as after a kept one's,
saving fieldrand's seed round `SetRoom` (0x001b5d40, 0x001b5d9c).
`WORLD_MAN` keeps `lastRoom` (+0x100) and `entryFlag[1..4]` (+0x58)
itself.

So a lake's dungeon 0 is freed on its stairs down and made anew on the
way back, where the port kept it ([[191]], [[343]]):
`a_lake_is_made_anew_on_the_way_back` replaces
`a_lake_keeps_both_its_dungeons`. test_gamectrl_rs gains a quit case
running `Quit` with its destructors hooked: 2,400 cases, 0 differ on each
volume. Outbreak's and Quarantine's town destructors carry no names;
there are six (OUT 0x00431970, 0x004347f0, 0x004380d0, 0x0043a900,
0x0043d0c0, 0x005f9ee0), found from Quit's own calls. test_dungeon_rt's
lake case checks fieldrand round the way back. The lake shots are the
same before and after the step.

## 6: eventMng's camera and registNpcNum

`ccEvent` is built once at boot. `ccEvent::Init` (INF main 0x001a6ca0)
runs from the constructor, from `ccThMother`'s soft reset (0x00167c04)
and from `ccStartThEvent` in every set-up (0x001b5244). It writes
+0x770-0x78c and +0x7b8-0x7c0, ends the camera task and clears
`puppetShow`. It leaves `cam` (+0x440), `normalCamID` (+0x7b4) and
`spcMode` (+0x79c). So the World's event camera, made anew per scene,
became `Carry::event_cam`, stepped to the next area by
`EventCam::next_area` at each set-up: a `camz_move` before any
`camz_set` starts where the last area's event camera was.

`registNpcNum` is eventMng's alone. `ccRegisterEventMng` stores it plus
the registry's count (0x001b6fe4-0x001b6fe8). The World's copy goes, and
`World::set_registry_entries`, `register_event_entries` and
`reload_file_list` write through to the event manager. Its count of
town NPC entries is `1 << type & 0x18` by `sllv`, which takes the
type's low five bits. Types 35, 36, 67 and so on therefore count with
3 and 4. `EventMng::register_npcs` matched 3 and 4 alone; the World's
own count, which the step removed, had the shift right. test_world_rs's
stream reload case caught it (27 against 25). `piney_event::vm::is_town_npc`
is the one test now, and `a_town_npc_is_counted_by_the_shift` holds it.

## 7: tcam and memDircZ

`cameraInit` (INF main 0x00160a00) rewrites `tcam` (main 0x00383ce0) at
each set-up but leaves some of it:

- on the same floor of the same dungeon (area 2, dungeon = dungeonPrev,
  floor = floorPrev; the test at 0x00160a18) it keeps `deg` and `dist`;
  elsewhere they are the start's facing, 1512 and 970;
- `rot.y`, `rot.w`, `resetDirc` and `memDircZ` (0x00378970) it never
  writes;
- `rot2`, `rot3` and `resetFlag` it zeroes.

The `camDReset` flags the test also reads are written by nothing, so
they are 0. Quarantine's `cameraInit` (0x0015f920) has no such flags and
tests the floor alone. `Carry::camera` (`CameraStatics`) holds `tcam` and
`memDircZ`; `Camera::set_up` builds the field camera from them and
`Camera::statics` hands them back. test_world_rs gains a caminit case
on random statics, areas and floors: 400 cases, 127 on the same floor,
0 differ on each volume.

## 8b: gcmn's bss, spcMode, partyStrategy

GCMN.PRG's header (MWo3) gives its bss size and its constructor list.
`mwLoadOverlay` (INF main 0x001002c0) zeroes the bss as it loads the file
and runs the constructors through `__initialize_cpp_rts` (0x0010bd50).
Infection's are `__sinit_gamectrl` (the `ccDamUprStr` root list),
`__sinit_menu` (`menuList`) and `__sinit_spc`, which runs
`ccSPC::Initialise` (gcmn 0x0059f5f0). GCMN.PRG is loaded by
`ccSetupNewGame` at log in (0x001687a0) and by the scripts' `overlay 3`
(0x001b03b8) on the desktop.

So `ccSpcManager`, `ccPartyManager`, `storeCondition` and `StartPos` are
gcmn's bss, not main's as the field page had them:

| | storeCondition | ccPartyManager | ccSpcManager | StartPos |
|---|---|---|---|---|
| INF | 0x0072fb00 | 0x00730310 | 0x00730340 | 0x00730420 |
| MUT | 0x00773e00 | 0x007747f0 | 0x00774820 | 0x00774900 |
| OUT | 0x00772b10 | 0x00773500 | 0x00773530 | 0x00773610 |
| QUA | 0x0066f690 | 0x00670080 | 0x006700b0 | 0x00670190 |

Each load leaves Kite registered alone (`registryNum` 1), the party
zeroed (every `memberID` 0, `num` 0, no `memberChar`), nothing stored
and `StartPos` 0. Log in then runs `Initialise` and `InitParty`
(0x0059ce00) again. `Carry::gcmn` (`GcmnBss`: `spcs`, `start_pos`) holds
them; `Carry::load_gcmn` resets it. The desktop's and the top page's
`load_overlay` raise `Mode::take_gcmn_load` and the session runs it at
the next step. Log in runs it before `Carry::log_in`.

eventMng's `spcMode` is written only by `MenuBan` (0x001b24f4).
`partyStrategy` (main 0x00378ce0) is written only by `ccSpcSetOperation`
(gcmn 0x005a1974-0x005a19a0). Both outlive the loads: they moved out of
`Spcs` into `Carry::spc_mode` and `Carry::party_strategy`.

Event 314's `overlay 3` comes before field 126. So BlackRose and the
stored conditions are gone there, and field 126 is built with Kite
registered alone and the party zeroed. ending.rs's
`event_314_plays_through_field_126` now holds that. test_party_rs gains
a gcmn load case: it fills the bss with random bytes, runs the load's
memset and constructors in the EE, optionally `Initialise` and
`InitParty` after, and compares both with world_probe's `gcmnload`. They
are the same on each volume. `a_gcmn_load_resets_its_bss_alone` holds the
split.

## Checks

Per commit, the touched areas on all four volumes:

- 3c: piney-stream's tests and examples; piney-game's stream, selector,
  title and ending tests.
- 3d: test_gamectrl_rs (scene), test_area_rs, test_town02_rs.
- 8: test_gamectrl_rs (quit), test_dungeon_rt, test_area_rs,
  test_evarea_rs, test_field_rt, test_map_rs; piney-world's 115 tests.
- 6: test_evcam_rs, test_evchar_rs, test_town03_rs, test_world_rs;
  piney-game's shutdown, npc and event camera tests.
- 7: test_world_rs, test_camera_shake_rs, test_bosscam_rs,
  test_merchcam_rs; piney-world's 116 tests.
- 8b: test_party_rs, test_evchar_rs, test_town02_rs, test_town03_rs,
  test_world_rs; piney-world's tests, piney-game's ending, shutdown and
  party tests (33 passed).

clippy and fmt are clean on every commit. The 412-run sweep and the
golden shots on the branch tip were not run.

## What still lives outside the Carry

- The systems still copy their part out and back: `take`/`put` round
  each system, `AreaCore.field_rand` (about 75 sites), `state_out`'s
  put, `Combat`'s copy of `partyStrategy` into `spc`. That is handoff
  step 4.
- Their statics are not yet typed fields of the carry (step 5). The
  kept maps share statics as the game's do.
- `g_entryList`'s kept entries live on `DungeonArea`.
- eventMng lives in the session's VM, not the carry: `registNpcNum`,
  `operate`, and the +0x20 random NPC rows. `ccEvent::Init` resets
  `operate` per set-up on the VM.
- gcmn's other constructors' objects (`plw`, `menuList`,
  `ccDamUprStr`'s list) are not modelled as the carry's.
- The heap is not modelled (plans/rust-cleanup.md's heap item).

**Still unknown:**
- Can every system read and write its part of the carry in place, with
  no `take`/`put` round it, `AreaCore.field_rand`'s copies (about 75
  sites) and `state_out`'s put gone, and `Combat` reading
  `Carry::party_strategy` where it copies it into `spc`, with
  test_field_rt, test_dungeon_rt and the battle pins unchanged? Handoff
  step 4; [[646]]'s third question (the streams' part of it is done
  here).
- Which statics each system keeps as typed fields of the carry (handoff
  step 5), and do the kept maps then share them as the game's code
  shares them?
- `ccRestoreSpcCondition` (0x0056cfc0) copies the stored rows whatever
  they hold, gated by area, `areaPrev` and field 13. The port keeps the
  store as an `Option`, because the gate's `inviteSpc` build is not
  ported. Does a zeroed row restored by the game ever differ from the
  port's `None` once `inviteSpc` is ported?
- Should eventMng (`registNpcNum`, `operate`, the +0x20 random NPC rows)
  move from the session's VM into the carry, so a save state is the
  carry and the save alone?
- Do the golden shots and the 412-run sweep on the branch tip match
  main's, as each commit's targeted harness does?
