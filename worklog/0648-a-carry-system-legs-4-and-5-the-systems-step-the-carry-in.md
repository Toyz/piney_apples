---
number: 648
title: A carry system, legs 4 and 5: the systems step the carry in place, and it clones
date: 2026-12-10
area: engine, world
files: crates/piney-world/src/carry.rs, crates/piney-world/src/systems/mod.rs, crates/piney-world/src/world.rs, crates/piney-world/tests/world.rs, crates/piney-desktop/src/statics.rs, docs/engine/field-game.md, plans/rust-cleanup.md
resolves: 645.1, 645.2, 645.3, 645.4, 646.3, 647.1, 647.2, 647.3, 647.4
started: 2026-12-09T22:06:35-07:00
took: 10h 13m
---

# 648. A carry system, legs 4 and 5: the systems step the carry in place, and it clones

The carry's last two steps: the systems reach what outlives a scene where
the carry holds it, and the carry is plain owned data. Nine commits on
`carry-system`, each with its own targeted harness on all four volumes.

## Step 4: in place

- **The save in the carry** (2666eb2). `Carry::state` holds the
  `SaveState`, so `World::enter` takes the carry alone.
- **`fieldrand` in place** (96b9eda). The one stream lives in
  `main.field_rand`, and every draw reaches it there. `AreaCore` no
  longer keeps a copy per place for `World::state_out` to put back.
- **The statics in place** (02e8edb). `systems::Carried` lends
  `fieldrand`, `ExeStatics`, `AmbientStatics` and `MoveTex`. Scrolls,
  water, lake, sky, rain, steam and TOBJ step them where the carry holds
  them, so the systems' `take`/`put` go, and so do
  `Town::take_statics`/`put_statics`, `AreaMap::put` and `state_out`.
  `ExeStatics::scroll_mut` lends a scroll's lanes, its first-use flag and
  its turns together.
  - Only a new type-0 `WORLD` runs `DrawSteam(0)`
    (gcmn 0x005a6868-0x005a6884). `GO(1)` reusing a kept one skips `Init`
    (INF main 0x001a0700).
  - world_probe now keeps one carry per Mac Anu, as the game keeps main's
    statics; its town-draw case had made them anew per command.
- **`ccThSpc`'s globals** (9c228a2). `partyStrategy` (INF main 0x00378ce0),
  `spcOpnCnt` (0x003782c0), `spcCheckInBattleOld` (0x00378cfc) and
  `spcBattleCondition` (0x00378d00) are `Carry::spc`. The battle's tasks
  borrow them, and Kite's AI reads the strategy there, so `Combat` keeps
  no copy.

## Step 5: typed, and the handover items

- **Statics typed by owner** (6f02dec). This was step 5's statics; its
  message has the detail.
- **`storeCondition`'s rows** (778a202). `ccRestoreSpcCondition`
  (gcmn 0x0056cfc0) copies the row whatever it holds once its gate passes,
  so the store is `[StoredCondition; 18]`, zeroed by a load of GCMN.PRG,
  not an `Option`. A row never stored restores to hp 0 and a ghost, as in
  the game. The session's jump-in, which never plays the scene before,
  stores the rows as built (`Spcs::store_as_built`). The end run found one
  more case, piney-game's `a_lake_entered_from_town_is_its_field`
  (29b11a6). It builds its carry with no town played, so Kite stood as a
  ghost; it now stores the rows as the town would.
- **`g_entryList`** (510d0af). What `ccThEntryCtrlDelete`
  (gcmn 0x00431d10) keeps for the next room is gcmn's data (INF
  0x005d58a0), read back by `restoreEntry` (0x00431070). It is not
  `DUNGEON`'s, so it moves from `DungeonArea` to `Carry::entry_list`, and
  `load_gcmn` makes it anew.
- **eventMng's lasting parts.** Already in the carry: `spcMode`, `cam` and
  `normalCamID`. `registNpcNum` and `operate` are made anew by
  `ccEvent::Init` at each set-up. The random NPC rows (+0x20) do outlive
  the scene, but nothing sees them: every town set-up calls
  `ccRegisterEventMng(0)` (`ccSetFileListTown`, INF main
  0x001696cc-0x001696d0), and that ends in `ccRegisterRandomNpc`
  (0x001b6ff4), which draws them again before `ccEntryRandomNpc` reads
  them. Outside a town nothing reads them. So they stay per scene.
- **Clone** (ab7f4c3). `Carry` derives `Clone`. Every kept area already
  had its parts cloneable; the scene files they share are read-only
  `Rc`s.
  - `a_cloned_carry_plays_on_the_same` leaves a random Delta area's field
    and its dungeon, with `Quit` keeping the `WORLD` and the dungeons. It
    clones the carry, plays 90 frames on from each copy, and gets the
    same frames and the same state.
  - A changed `fieldSeed` in the clone shows in the field's frame 13, so
    the check does compare.
  - A changed `fieldrand` alone does not show in the field: `GO(1)` puts
    `fieldrand` from the seed, as the game does. It shows in the
    dungeon's state left, because `GO(2)` writes nothing to `fieldrand`.

## Harness

Every commit's targeted tools pass on INF, MUT, OUT and QUA:

- 96b9eda: 11 tools.
- 6f02dec: 9 tools.
- 02e8edb: field_rt, dungeon_rt, field_ambient_rs, map_rs, evarea_rs,
  town02_rs, town03_rs, world_rs, area_rs, lights_rs.
- 9c228a2: party_rs, evchar_rs, world_rs, field_rt, dungeon_rt,
  bosscam_rs, merchcam_rs, evcam_rs, town02_rs, town03_rs.
- 778a202: party_rs, evchar_rs, world_rs, gate_out_rs, town02_rs,
  town03_rs, field_rt, dungeon_rt.
- 510d0af: dungeon_rt, area_rs, world_rs.
- ab7f4c3: field_rt, dungeon_rt, world_rs.
- 29b11a6 changes a test alone.

The battle pins replay piney-battle alone, which no commit changes.

The end check passes: `cargo test --no-fail-fast` for piney-game,
piney-world, piney-event, piney-stream, piney-data and piney-launcher
(777 passed, 157 ignored), workspace clippy and fmt.

docs/engine/field-game.md's "What outlives a scene" describes the carry as
it now stands. plans/rust-cleanup.md's carry item is ticked.

## Earlier questions

- [[645]]'s four questions were settled in code by [[647]]'s legs and by
  this entry:
  - eventMng: above.
  - The cameras: `Carry::camera`.
  - `WORLD_MAN::Init` at log in: the session's log in runs it, and the
    soft reset keeps `WORLD_MAN`.
  - `Spcs`'s owners: `spcMode` and `ccThSpc`'s globals in the carry,
    `storeCondition` in gcmn's bss.
- [[646]]'s third question and [[647]]'s first four are answered above:
  the systems in place, the statics typed, the store's rows, eventMng.
- [[647]]'s last question, the golden shots and the 412-run sweep on the
  tip, stays open: this entry ran the targeted harness per commit alone.

**Still unknown:** The heap (`_ccMalloc`'s history, the clean-up's heap item) and the gate's `inviteSpc` build are still outside the carry. Does the heap model belong in `Carry` as one more lifetime, and does porting `inviteSpc` change which rows the store holds at a gate's set-up?
