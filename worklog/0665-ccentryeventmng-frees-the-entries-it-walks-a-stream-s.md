---
number: 665
title: ccEntryEventMng frees the entries it walks: a stream's reload counts only what was entered since
date: 2026-12-19
area: script, world, decomp
files: crates/piney-event/src/vm/mod.rs, crates/piney-game/src/area.rs
started: 2026-12-19T10:36:15-07:00
took: 15m
---

# 665. ccEntryEventMng frees the entries it walks: a stream's reload counts only what was entered since

Found while reading `ccEntryEventMng` for the clean-up's placement item. The function (INF SLUS_202.67:0x001b62e0) runs once, when `ccThEntryCtrl` starts (gcmn 0x00431b00, after `restoreEntry`, `initEntryCCS` and `WORLD_MAN::EntryGimmick`). It walks `eventMng.entry[16]` and then `entry_mc[16]`, and it frees what it walks:

- every `entry[]` slot that is not free gets type -1 at 0x001b6980, whatever its type made (party, NPC, object, boss, or nothing);
- an `entry_mc` slot gets -1 at 0x001b6c04 only when its type is 0 or 1, the portals it makes. Other types are skipped and kept.

The port never freed them. `ccRegisterEventMng(0)` after a stream played in play (case 10, `game.status` 5, `area == areaPrev`) reads the list as it then is. So on such a reload the port ran `ccSPC::EntrySpc` again for the party entries, added the town NPC entries to `registNpcNum` again (`EventMng::register_npcs`), drew the walking PCs from `ccRand` on the grown count, and registered the entered enemies' rows again. The game sees none of those entries. The other volumes' `ccSetRtownPC` callers are the same two (`ccEntryEventMng`, `ccEntryRandomNpc`; MUT 0x001cbefc, OUT 0x001c25cc, QUA 0x001c9c4c), so nothing else enters a town NPC later.

`EventMng::entered` frees the lists as the game does. The area's set-up calls it where it hands the entries out (party, the cast's NPCs, the combat's enemies and portals). Dropping enemy rows on a later reload loses nothing already on the field: an entered enemy keeps its actor, and the looks are read only when a character is made. `entered_entries_are_free_for_the_reload` holds the rule. The town, stream, entry, NPC, reload, event, walking and registry session tests pass (115).

A test through event 13 was tried and dropped. Its block 2 `scene -2` makes a new area, whose `ccEvent::Init` clears the lists anyway, so it passes with or without the fix.

**Still unknown:** which event, if any, plays a stream in play in the same area after set-up entries, where the port's old reload re-registered the party entries and recounted the town NPCs (none found among Infection's town-NPC events: 13 changes scene first, 207's streams are set-up blocks)
