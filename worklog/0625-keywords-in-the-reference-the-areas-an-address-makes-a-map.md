---
number: 625
title: Keywords in the reference: the areas an address makes, a map of the field, and the console's gate
date: 2026-12-01
area: world, ui, tooling
files: crates/piney-codex/src/keywords.rs, crates/piney-codex/src/enemies.rs, crates/piney-launcher/src/app/database.rs, crates/piney-launcher/src/app/database/view.rs, crates/piney-data/src/area/mod.rs, crates/piney-data/src/field/mod.rs, crates/piney-game/src/session.rs
started: 2026-12-01T16:06:46-07:00
took: 20m
---

# 625. Keywords in the reference: the areas an address makes, a map of the field, and the console's gate

The reference of [[624]] now has the Chaos Gate's keywords. `piney-codex`'s
`Keywords` holds every word (305 on Infection: 100 A, 103 B, 102 C) with its
slot, group, priority and pins, and the story areas the lookups search (126
on Infection, 112 of them with an address), and `Keywords::area(server,
[a, b, c])` makes an address's area through the port's own code, so it is
the game's: `piney_data::area::sim_generate_code` (checked against the game
in eemu, docs/engine/area-words.md), then the gate screen's battle level
(`ccAnalyzeEnemyList` at the story area's rank or by the words),
`ccRegisterDifficultyEnemy` and `ccRegisterEnemyList` for the field and each
dungeon floor (`piney_battle::entry::difficulty`, `list_rows`), `AreaItem`'s
positions in the six area lists for each place, and `GetWeather` and
`GetTime`. Nothing of it is a second copy: `GetFieldAttrb` was written twice
(piney-fieldui's `words::field_attr` and piney-world's
`WorldMan::field_attr`) and is now `piney_data::area::field_attr`, both
calling it; the two differed only past field type 10, where the world's
gave 0 and the field UI's (and its test) 2, an input the game never makes;
`GetWeather`/`GetTime`'s table moved from piney-world's `FieldDef` into
`piney_data::field::skies`, which `FieldDef::skies_of` now returns.

The page's Keywords tab is an address builder, as a Chaos Gate is: the
address in one large line, the server's symbol and three slots; choosing a
slot opens that position's words under it, and moving through them changes
the area at once; Random draws an address, Story areas lists the server's
story areas and takes one's address. The area is the detail under it:
what it is, its map, its words and what each sets, the enemies as one table
(a row per enemy, a column per place: the field and each floor) and the
treasure as a table per kind of box or statue (a row per item, a mark
where it can be), every item and enemy a chip that opens it. An item's
detail now also lists the story areas whose lists can give it
(`Source::StoryArea`, a link to the address), one line per area with its
floors as ranges. The console line is `gate A B C` with Copy, said with the
town of the server where it is typed.

The page went through three rounds of the maintainer's review in this
entry. The first had five stacked rows of outlined buttons, a list of
"Word B" rows with "group 1" beside them, a search ("14aqua") that found
nothing yet left the old area in the detail, the treasure as a wall of
underlined links repeated floor by floor (names broken across lines), and
a story area labelled with the wrong server; the redesign took Settings
as its model: the tabs under the title, the volume and server as Settings'
segmented control on one line, the address as the hero, the detail as page
blocks under Settings' headings, chips for links, tables for what repeats,
and a search of terms (`text::terms`: "14aqua" is "14" and "aqua") matched
against what a row shows only, the list saying `No rows match "..."` and
the detail clearing. The shared controls are `app/widgets.rs` (heading,
segmented, tabs, chip); Settings' choices use the segmented control now.
The words were gone over for jargon: no table names, row numbers or
offsets ("Field type 10", "enemyTbl row", "positions 6-22 of 130", "PC 80"
are gone; a word's pins read "the area level (2)", "the enemies' strength
(-6)").

## The preview

The preview is the field itself: `piney_data::field::generate` (bit-exact
heights and objects against the game, docs/engine/field.md) run on the
area's `fieldSeed`, type, sky, ground, objects, story area and
`IsProtectArea`, drawn on the CPU (`keywords::field_map`) as its 80 x 80
height cells in five bands of height, the scenery's chips, and the
dungeon's entrance and the start as rimmed marks (cut at the map's edge,
not wrapped round), scaled three times by whole pixels to 240 x 240 and
handed to GPUI as a BMP, with a legend beside it. The first version shaded
the heights smoothly, which read as blurred. It takes 0.3 ms to make; the page makes it once per address and keeps
only the one shown. The 3D renderer is not in the launcher's process. Field
type 4 has no field, so no picture; and a story area whose
`EVENTAREA_INFO.model` is set has a map of its own (`WORLD_MAN.eventmap`,
piney-world's story maps, area 15's Holy Ground among them), not a
generated field, so it gets no picture either and says so: drawing the
generator's field for it would have been wrong, as the first version of the
page did for every story area before `model` was read.

Memory, in the isolated nested KWin against the four-disc build of [[624]]
(VmRSS, RssAnon), with the final page: 317.3 MB (80.6 MB) idle on the
Library; 332.0 MB (90.0) with the Items tab open on Infection; 337.0 MB
(94.6) on the Keywords tab with an area and its map; 342.0 MB (99.6) after
picking words through the list and scrolling the whole detail (each word
a new area and map, only the one shown kept).

## The console's gate

The game's console had no warp by keywords. The session already has the
gate's own path: the Chaos Gate's Warp asks for `GameRequest::GoToArea`,
which the session turns into `Pending::Words` and `WORLD_MAN::SetGenerateCode`
at the change of scene. `gate A B C` now calls that same `go(Pending::Words)`
with the address `Keywords::parse_address` reads, on the server the party
is on, so the area is the gate's to the bit. What it leaves out is what the
gate's menu checks before that: that the player holds the words, and
`ccEvent::CheckAreaCode`. Two things in the tables shaped the parsing:
keywords may be two words (56 of Infection's, some ending in a space), so
every split of the typed words into A, B, C is tried; and a few slots hold
one text twice under two ids, which make different areas because the code
is made of ids, so the page writes those addresses' console lines with ids,
which `gate` takes too. A third: a few story areas share their address and
server with an earlier row, and `ccCheckEventAreaNum` returns the first, so
on Infection story area 67's address makes story area 66.

Tests: `keywords_make_their_areas` (every volume: each addressed story
area makes the first story area with its address, its console line reads
back, field maps are made, story maps have none, every word is found by its
text in any case, ids are taken), the launcher's `keywords_make_areas` and
`a_bmp_of_a_square`, `session::area15::the_console_gate_warps_as_the_gate_does`
(area 15's words typed from Mac Anu reach field 15, as
`the_gate_takes_its_words_to_the_holy_ground` does through the gate's
path), and piney-data's area and field, piney-fieldui's words and gate and
piney-world's field, area and ambient tests after the moves.

The clock's 20 minutes ran to the first write-up of this entry; the three review rounds after it are not in it.

**Still unknown:**
- what a story map looks like from above: the story maps are piney-world's scenes, drawn only by the 3D renderer, so the page shows no picture for them rather than a wrong one
- the dungeons' maps: `piney_data::dungeon` generates them, and a floor plan per floor is the next picture to add
