---
number: 660
title: Minimap size, a share of the HUD size (#85)
date: 2026-12-18
area: ui, build
files: crates/piney-game/src/settings/table.rs, crates/piney-game/src/mode.rs, crates/piney-game/src/area.rs, crates/piney-fieldui/src/lib.rs
started: 2026-12-18T23:20:02-07:00
took: 23m
---

# 660. Minimap size, a share of the HUD size (#85)

Issue #85 asked for the minimap apart from the party and side panels: at 1080p the map takes nearly a quarter of the screen while the panels sit fine. The HUD size setting (`hud_scale`) shrank both together, the map by `MapState::hud_scale` toward the top right after it is drawn ([field UI](../docs/engine/field-ui.md), "Not the game's: the HUD scale").

A new Display setting, `minimap_scale` ("Minimap size", 0.5 to 1 by 0.05, `--minimap-scale N`, live in the console), is the map's share of the HUD size: the area hands the map `hud_scale * minimap_scale`. A share rather than a size of its own, so every settings file from before keeps its layout (the default 1 is the map at the HUD's size, as it was), and the map can still never be larger than the panels. The game gets both as one `mode::Hud` (`Mode::set_hud`, which replaces `set_hud_scale`); `FieldUi::minimap_scale` carries the share beside `hud_scale`, and `area.rs` multiplies them for the map.

Checked by `settings::tests::the_minimap_takes_a_share_of_the_hud` and in pictures: Infection's story start 11 in Mac Anu after 6000 frames, left at the defaults, middle `--minimap-scale 0.5` (the map halved, Kite's panel untouched), right `--hud-scale 0.7 --minimap-scale 0.6`. The launcher's Display section shows the row under HUD size.

![Mac Anu: defaults, minimap 50%, HUD 70% with minimap 60%](0660-minimap-size-a-share-of-the-hud-size-85/minimap-size.png)

A headless run (`--shot`) reads no `settings.toml`, only its flags, as launcher.md says; the first pictures taken with a settings file showed the map unchanged for that reason, not a fault.

#86 (a Fortune Wire used by itself on trapped chests) was looked at first and set aside: in all four volumes the only trapped chest is the tutorial's (event 14's story dungeon; SetItemBox makes plain boxes and foods only, the story kind table maps to rows 0, 1, 6, 17, 19 alone, EntryBreakObject rows 7-14; each read from that volume's own executable). The reporter was asked where they met one.

**Still unknown:** nothing
