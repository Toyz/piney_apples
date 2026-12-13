---
number: 661
title: The minimap's own scale, separate from the HUD
date: 2026-12-11
area: ui, save, test
files: README.md, Cargo.lock, crates/piney-game/src/area.rs, crates/piney-game/src/console.rs, crates/piney-game/src/lib.rs, crates/piney-game/src/mode.rs, crates/piney-game/src/session.rs, crates/piney-game/src/settings/mod.rs, crates/piney-game/src/settings/table.rs, crates/piney-game/src/settings/tests.rs, crates/piney-world/Cargo.toml, crates/piney-world/src/map/mod.rs, docs/engine/field-ui.md, docs/engine/map.md, docs/port/launcher.md, docs/port/save-states.md
started: 2026-12-11T23:27:04+13:00
took: 21m
---

# 664. The minimap's own scale, separate from the HUD

The HUD size setting also scaled the minimap, because the map's draw used
the same shrink as the field interface. This separates them: Display now
has a `minimap_scale` row of its own, 0.5 to 1 by 0.05 with 1 the default,
while `hud_scale` continues to cover the panels, gauges, battle band and
announcement. The HUD row's text now says panels and gauges rather than
panels and maps.

Because the row is in [[621]]'s typed settings table, every front end knows
it without extra launcher code: Settings -> Display -> Minimap size, the
file's `minimap_scale`, the console's `minimap_scale N`, and the run-only
flag `--minimap-scale N`. 
## The change

`settings::Display` reads the new row, and `Mode` has a default no-op
`set_minimap_scale` beside `set_hud_scale`. `Session` keeps the value as
a runtime setting and hands it to an `AreaMode` every frame, next to the
HUD scale. Boot, headless shots and the live-settings path all set both.

`AreaMode` keeps its own runtime `minimap_scale` and copies it into
`MapState.scale` before the map frame. `piney_world::map::area_frame` then
shrinks what the town, field or dungeon map drew toward the screen's top
right: every vertex and scissor, with the far edges of side-by-side terrain
tiles first extended by the 1/16 pixel they stop short of the next tile.
That keeps adjacent scaled tiles from opening a gap across a pixel centre.
At 1 nothing is touched.

The new `the_minimap_scale_shrinks_the_town_map` draws Mac Anu at 1 and
0.5 and proves the half-size frame is exactly the full-size frame with
that transform applied. This is a transform of the drawn minimap, not a
change to the map's own drawing or its modes, alpha, signs, portals or
arrow.

## Kept out of save states

The minimap size is the player's port setting, not world state. The
session's `SessionView` leaves it out, as it already did the HUD size;
`AreaMode.minimap_scale` and `MapState.scale` are both serde-skipped with
a full-size default. Thus the save-state format does not grow a visual
preference, states written before the row existed still read, and the
current run's setting is handed down again on the next frame after any
restore. The picture stored with a state can still be the picture as it
was saved for that first restore draw; the next game frame uses the
current setting.

`the_minimap_scale_is_not_saved` serialises a `MapState` at scale 0.5 in
the states' postcard format and reads it back at 1. `piney-world` takes
postcard as a dev-dependency for that proof; the dependency was already
in the workspace lockfile for the states themselves.

## Verification

The settings suite passes 18/18, including the row's default, file and
flag overrides, clamping, step display, console help and console command.
The two minimap tests pass. The workspace check, formatter, reference-page
check and `cairns check` pass. The full `piney-game` library suite's
state-restore tests all pass; on this Windows/Dropbox tree its one failure
was the pre-existing padlog test whose fixed `target/padlog-live-test-*`
path was momentarily locked by another process, and that test passes when
run by itself. The docs pages for the launcher, the field UI, the minimap
and save states now state the split and the save-state rule.

**Still unknown:** nothing
