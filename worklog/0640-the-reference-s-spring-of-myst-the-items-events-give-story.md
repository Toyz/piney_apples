---
number: 640
title: The reference's Spring of Myst, the items events give, story PCs where they stand, Data Drain as a table of the enemies met, and the servers by their towns
date: 2026-12-06
area: ui, content, volumes
files: crates/piney-battle/src/spring.rs, crates/piney-codex/src/story.rs, crates/piney-codex/src/spring.rs, crates/piney-codex/src/sources.rs, crates/piney-codex/src/describe.rs, crates/piney-launcher/src/app/database.rs
resolves: 624.1, 624.2, 626.1, 626.2
started: 2026-12-06T10:01:48-07:00
took: 53m
---

# 640. The reference's Spring of Myst, the items events give, story PCs where they stand, Data Drain as a table of the enemies met, and the servers by their towns

The Database page gains the Spring of Myst, the items the story events give, the story PCs where they stand, and a reworked Data Drain; the server row is named by root town and lists only what the volume's gate reaches. All of it is read from the volume's own tables and event scripts, so it holds on all four volumes.

## The Spring of Myst

`FountainMenu3` (gcmn 0x00548a00) moved out of piney-fieldui into `piney_battle::spring`, which the menu and the codex now share: `limit_slot` (server, + 10 from area level 4, + 5 for category 2; `restock`'s town pick reads it too), `known` (the first `f_limitTbl` rows of `feTbl[category]`), `step` (weapons + 2 at lake 0 or 3, + 1 at 1 or 2, - 1 else; armour the other way round) and `answer` (moved and held to 0 .. the limit, or both axes, Heavy Axe 60 and 61). An item's page lists, per open server and level band, what each lake kind gives back; a Keywords area with a lake says its kind (`GetBG`, bgnum 0-3; field type 4). Story lakes are areas 33, 48, 70, 72 and 103 on every volume, plus 89 and 111 on Infection, all bgnum 0.

![a story lake](0640-the-reference-s-spring-of-myst-the-items-events-give-story/spring-lake-area-33.png)

## Events, the Book, story PCs

`piney_event::official::read_events` reads the volume's scripts; `piney-codex/src/story.rs` walks the volume's own event range and the mail events (400 up): `AddItem` gives (where and by which event), entry type 3 stands a PC, 5/6 place enemies, 7 a boss, and `TownMove` opens a town. Examples: Infection event 10 gives The Twilight (15 59) on the desktop, Edajima stands in Mac Anu (event 13); Mutation event 101 gives an item in Dun Loireag, event 112 stands PCs in the dungeon of Λ Dazzling Sage's Arctic; Outbreak event 256 stands Tsutomu in the dungeon of Σ Spun Bloody Tragedy; Quarantine event 310 places a PC in Lia Fail. Story PCs are on the Characters tab (`Row::Pc`) and linked from Trades. The Book of 1000 gives no bag item on any volume (read in the code), so it adds no source.

![Infection's story PCs](0640-the-reference-s-spring-of-myst-the-items-events-give-story/story-pcs-infection.png)
![Outbreak's Tsutomu](0640-the-reference-s-spring-of-myst-the-items-events-give-story/story-pcs-outbreak.png)

[[627]] closed the walking and trading PCs' towns; this closes the story PCs and the events' items, so 624's first two and 626's two questions are answered.

## Data Drain

The drain list was a wall of links, most of them enemies the game never places. A drain source now has to be met: an enemy is placed by a story area, an open server's area lists, an event entry, a boss fight's rows (`piney_battle::boss::fight_rows`, from `ccGetBossParam`'s constants, the same on all volumes; Kyvia/Cubia's cores and gomoras by level) or a drained form, and it must `can_drain` (a protect gauge, not itself a drained form). Unplaced enemies: Infection 189, Mutation 146, Outbreak 75, Quarantine 60; their pages say "Not placed in this volume's game" and they are no source. Placed but not drainable: 26, 36, 36, 52 (Quarantine's seed and Seeker rows 44-48 fight with Corbenik but have no gauge).

An item's Data Drain section is a table in the Keywords tab's component: enemy (repeats merged, levels gathered), Rare/Uncommon/Common, and where it is met (`met_short`), rare first. The default drain (0 0, [[626]]) is one line with its count. Virus Core A has the longest table, 39 rows.

![before](0640-the-reference-s-spring-of-myst-the-items-events-give-story/drains-before.png)
![after](0640-the-reference-s-spring-of-myst-the-items-events-give-story/drains-after.png)

Other long link lists (Given by, Cast by, Offers in trade, Offered in trade by) become a table past 8 links, deduplicated. "Cast by" lists placed enemies only.

## Names and the comma

"Maga*umk\ro" is not an undecoded escape: `EUCX1` and `EUCX2`'s names are those bytes, and the font draws `*` and `\` as glyphs. `names_have_no_escapes_left` checks every volume's enemy, item and skill names for control characters, private-use glyphs and `#`/`%` leftovers; none. The gap before a comma ("event 10 , on") came from `db_line` spacing every element; text with no leading space is now glued to a link that ended without one.

![before](0640-the-reference-s-spring-of-myst-the-items-events-give-story/comma-before.png)
![after](0640-the-reference-s-spring-of-myst-the-items-events-give-story/comma-after.png)

## Servers

The server buttons read "Δ Mac Anu" .. "Ω Lia Fail" (`server_label`: the symbol and the game's own town name), `server_name` is "Δ Mac Anu server", and the console note names the town. Only the servers the volume's gate reaches are shown: the towns `TownMove` opens in events up to the volume, plus Mac Anu (Infection Δ Θ, Mutation + Λ, Outbreak + Σ, Quarantine + Ω). Shops and area lists of a closed server are no source, and a closed server picked on another volume falls back to the first open one.

![before](0640-the-reference-s-spring-of-myst-the-items-events-give-story/servers-before.png)
![after, all four volumes](0640-the-reference-s-spring-of-myst-the-items-events-give-story/servers-after.png)

## Checks

Tests (every volume with tables): piney-battle `spring::tests::{steps_by_lake, answers_on_every_volume}`, `boss::fight_rows_tests::rows_of_each_fight`; piney-codex `servers_the_gate_opens`, `drains_only_from_enemies_met`, `names_have_no_escapes_left`, `story::tests::{events_give_items_and_stand_pcs, spots_of_scenes}`, `spring::tests::{lakes_and_their_kinds, items_at_the_spring}`, `every_volume_reads`; piney-launcher `story_pcs_events_and_the_spring`, `keywords_make_areas`. 416 tests pass in the touched crates; clippy is clean. The fieldui spring harness (`test_spring_leave`, `test_spring_list`, `test_spring_throw`) passes on all four volumes.

Memory (VmRSS / anonymous, 1400x1000, isolated nested KWin): Items on Infection 466.1 / 119.3 MB, Characters 428.7 / 105.2, a lake area 433.2 / 108.7, the drain table 422.2 / 104.5; four volumes opened 463.4 / 138.9 before the drains and servers work and 446.7 / 128.8 after.

**Still unknown:**
- why the corrupted rows are named as they are (`EUCX1`/`EUCX2`'s "Maga*umk\ro"): the bytes are the table's own and the font draws them, so the page shows them as the game would
- what the Book of 1000 unlocks beyond bag items: it gives none on any volume, so the page lists nothing for it
