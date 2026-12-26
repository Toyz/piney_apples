---
number: 763
title: the draw distance passed in, not a static
date: 2026-12-26
area: render, engine
files: crates/piney-battle/src/camera.rs, crates/piney-data/src/cc.rs, crates/piney-world/src/field/area.rs, crates/piney-world/src/town/mod.rs, crates/piney-game/src/settings/table.rs
took: 2h 20m
---

# 763. the draw distance passed in, not a static

The draw distance is the port's own setting, and on main it is passed in,
not a static. Tests run side by side in one process, so a global in the
geometry lets one test see another's value; instead the multiplier lives
in the one camera list every area shares (`CamList::reach`), written each
frame from the settings, and each reach is scaled where it is built.

## Where it is scaled

`camera_transparency` takes its reach as a `FadeBox` on main, so whoever
builds the box scales it there: the world's characters in `Char::fade`,
the combat funnel in `Stage::transparency` (every enemy, the party, the
ride), the boss at its own build, the Chaos Gate and the race's flags
where their frames make the box. The visibility switch upstream asked
for - `disp_sw` in `entry_obj.rs`, and the enemy `routine`'s own within
7000 - moves out with the same multiplier, threaded down the entry
control's list from the camera list the NPC context already carries.
Combat reads it through a `reach` on the battle `World` trait, the stage
answering from its camera list.

The fog, the field and the softening cannot see a camera. Each area's
lights already hold the draw environment's fog as a `TownLights` in the
area core, one a scene, so the multiplier is written there once a frame
at the head of the area's `disp` - the same write for the field, the
towns, the dungeons and the story maps - and everything the frame draws
reads it back: the fog's near and far in `FogParams::depth`, the
characters' own fog through `TownLights::depth_fog` with no threading
down the draw chain, the objects' fades, the tiles' and covers' culls,
the depth softening and the clouds' reach. The write is not the save's
to keep: the state may hold it, but the next frame writes it again from
the settings, exactly as the camera list's own.

At exactly 1 every distance is the game's own, bit for bit: the scaling
keeps the game's numbers untouched (a test in `piney-data` pins it), so
the default leaves the game as it was. The AI freeze past 10,000 units
is gameplay and stays: an enemy visible past the game's own reach can be
seen standing still before it wakes.

**Still unknown:** nothing
