---
number: 780
title: Walls as a rule hook: walking through them (#96)
date: 2026-12-26
area: world, battle, engine
files: crates/piney-rules/src/hook.rs, crates/piney-rules/src/bundled/through_walls.rs, crates/piney-battle/src/party/kite.rs, crates/piney-world/src/combat/stage.rs, crates/piney-game/src/session/tests/through_walls.rs
started: 2026-12-26T07:53:38-07:00
took: 18m
---

# 780. Walls as a rule hook: walking through them (#96)

Issue #96 asks to walk through walls, keeping the ground's height. It is a
hook about the wall and a rule with one line in it.

## Where a wall stops him

`ccPlayer`'s motion hands its step to `HitCheck` (`party/collide.rs`), which
knows walls in two ways: the push of his body out of the polygons round it
(`ccCharHit`'s `mask2`), and a line at his height from where he is to where the
step ends, which makes the step nothing when a wall crosses it. The ground, and
the bodies of people, foes and boxes, are asked apart from both.

So the check is run a second time with the ground and the bodies but no walls
(`NoWalls`: `mask2` 0, and the line never crossed). If both steps end in the same
place no wall was in his way. If not, `WallMet` tells the rules the map, where he
is, and where the step ends without and with the wall. `Pass` takes the free one.
The second check runs only while a rule listens, and unless he passes, what the
first one found (`hitResult`, `hitResultCharType`) is put back, since his
footsteps and the battle read it later in the frame.

The height needs nothing: where no floor polygon is under a point,
`ccLandHitCheck` answers the point's own height, so he walks on level where a
town's floor ends. A field and a dungeon have their height map everywhere, and
every map begins anew past its edge.

Turned off while he stands outside, the rule leaves him a way back. Both the line
and the push pass over a polygon seen from behind (`collisionLM` INF main
0x00153f60, `collisionQM` 0x001545e0: a start under its plane is no hit), so a wall
stops from its front alone.

A Grunty has no part in it. Its `mask2` is left at -1, which no polygon matches,
so the game's own walls never stop one.

## Two faults on the way

The rules' book was handed to the second half of the battle frame only, where a
foe's fall gives experience. Kite walks in the first half
(`Combat::frame_to_entry`), so the rule was on and never asked. Both halves have
it now.

The test first pushed the stick with `stick_toward`, whose lean the dead zone
leaves under 231: he walks at 4 units a frame. `survey::run_toward` pushes to the
rim, 27 a frame, which is what gets him past the maps' edges.

## Checked

`session::tests::through_walls`: from Mac Anu's gate with BlackRose invited, to a
field by the gate and into its dungeon. In each, Kite runs to the nearest wall
and stops; with the rule on he is more than 200 units past it 12 frames later;
with it off again he walks back in; and with it on he goes on for 1,200 frames
(2,400 in the dungeon), about 32,000 units and 65,000, round the map's edge. In
the town he keeps the height he had. BlackRose is left behind and follows.

**Still unknown:** nothing.
