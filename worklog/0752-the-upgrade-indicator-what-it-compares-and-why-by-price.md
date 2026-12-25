---
number: 752
title: The upgrade indicator - what it compares, and why by price
date: 2026-12-25
area: ui
files: crates/piney-fieldui/src/menus/equip.rs, crates/piney-fieldui/src/menus/status.rs, crates/piney-fieldui/src/menus/item.rs
started: 2026-12-24T17:07:18+13:00
took: 1h 31m
---

# 752. The upgrade indicator - what it compares, and why by price

The indicator marks equipment that is a step up from what a party member wears: the equipment page's candidates in the parameters' own comparison colours (20 above the worn piece, 23 below), the status page's slots in 23 when the bag holds better for them and 20 when the worn piece is the best owned, and the bag's rows in 20 when the piece is a step up for anyone in the party. Off by default, live, in the game's own colours. What it compares is the part that took finding out, because the data has no item level.

## There is no item level

The guides' "level 23 bracelet, level 28 bracelet" numbers are not in the game. The equipment rows are fully decoded through the DWARF, and the one field that might have been the level (+0x38) is 0 on every weapon row and 1, 2 or 3 on every armour row: it is the weight class, the game's own test of what a job may wear (light, medium, heavy), with the weapon categories the jobs' own. The probe that extracted every row from the built disc is in crates/piney-battle/examples/equip_power_probe.rs.

## Price is the game's own power ordering

Within each table the prices step up row by row with the stats, so much so that the rare pieces price as normal gear of equivalent strength - the Moon Knives at 9100 beside the 190-attack blades at 9000, the Vampire Blades at 10800 beside the 220-attack ones at 10800 to 11400. The game itself reads gear worth this way: the party AI calls a weapon better when it is dearer. So the comparison is the price first. But the prices quantize - six blades cost the one 12900 while their attack runs 240 to 270 - and the rows rise inside a price band wherever it was checked, so a tie breaks for the later row.

The pieces it misjudges are the trade-offs - Kokoro and Gemini Soul price their skills into the tag, the Time pieces and stat-zero utility gear are sidegrades by nature - and no single number orders those rightly, since they are not meant to be better or worse. The colour is a hint; the exact stat difference is the preview below the list, one glance away.

## The colours

The equipment page's candidates take 20 and 23, the same pair ccGetParamColor draws the stat preview's rises and falls in right below them, so the names and the numbers speak the one colour language on one screen. The status page reads the same way round: 23 on the slot the bag holds better for - there is better, the worn piece the worse of the comparison - and 20 when the worn piece is the best owned. A slot empty and without a carried upgrade keeps the plain colour, there being nothing worn to be the best of anything.

**Still unknown:** how the ordering reads in play on the rare trade-off pieces; whether the upper brackets' wider colouring (the tie-break's doing) helps or only noise
