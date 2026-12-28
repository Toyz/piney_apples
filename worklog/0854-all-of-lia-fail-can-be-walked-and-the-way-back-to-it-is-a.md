---
number: 854
title: All of Lia Fail can be walked, and the way back to it is a mod
date: 2026-12-28
area: world, script, content
files: mods/lia-fail/lia-fail.lua, mods/lia-fail/models/lia-fail.toml, crates/piney-world/src/shape.rs, crates/piney-game/src/figures.rs, crates/piney-fieldui/src/menus/gate.rs, crates/piney-mods/src/view.rs, docs/port/models.md
---

# 854. All of Lia Fail can be walked, and the way back to it is a mod

All of Lia Fail can be walked: from the gate up the long stair between the lantern statues to
the ring of stones on the hill, 1,216 up, and not off it. ThreePendant was right in issue
#103 that the disc's town has no collision to speak of: `HIT_sr6hit` is a flat square of two
triangles, 1,000 to each side of the gate, and has no wall. All that is drawn is there
([[851]] counted it), so the mod's ground is the town's own plaza and hill, read from the
player's disc.

## It was tested and it was not there

The model's walls, floors and fence passed their tests, and the first pictures had Kite walk
through the hill at height 0. One of the disc's models that a mod puts somewhere stands with its
middle over the spot and its lowest point on the ground ([[835]]), which is right for a chair
out of a cut scene and wrong for a hill whose map has it 2,500 behind the gate: all that is solid
sat round the gate. A recipe can say `in_place = true` now, and then the model is where its own
map has it. `the_ground_of_lia_fail_is_where_it_is_drawn` measures it on the disc's own file, and
`all_of_lia_fail_can_be_walked` asks how high Kite is and not only whether he is on a floor.

What had been said about it went nowhere: the game's tests showed no warning. They do now, those
of a script's mistake and of a thing that cannot be put where it was asked for. The first thing
they showed was a false one of our own: a rule that keeps nothing yet and asks for a list was
told that its state is not what it reads, on every call.

## A mod, no longer a rule in Rust

**Back to Lia Fail** ([[799]]) was a bundled rule. What makes a town of it is made of things
any mod has, a thing put at a place and a recipe for its model, so it is a mod that the
program brings, as Cheats and Cut scene models are: `mods/lia-fail`, with the same id, the
same settings and the same hooks, in Lua. What is still the port's is only what the game
leaves unset where the story does not come: where Kite stands, and the server's number
([[crates/piney-world/src/town/lia_fail.rs#off_the_story]]).

The recipe names `MDL_sr6flo1` and `MDL_sr6obj1` of `town06` and leaves the leaves out
(`TEX_sr6obj_7`, 2,176 triangles of crossed cards). It is not put in the story's own scene,
event 301, which is on a server number of its own, 5.

## A fence that makes itself

One who goes over the edge of the hill walks on air: where nothing is to be landed on the game
keeps the height one has. The first plan was a rim modelled by hand. But what has to have one
can be told from the model: an edge of a floor that no other floor carries on, and beyond which
there is none from 105 above to 1,000 below, which is as far as one lands. So a recipe says
`fenced = true` and the port puts a wall there, 300 high, seen by nobody and passed by the
camera ([[crates/piney-world/src/shape.rs#fence]]). An edge is looked over every 25 to 50
units, since a part of it may have a floor below and the rest none. For Lia Fail that is 180
walls at 625 open edges. A thing that stands on a field's ground does not want it: its stair's
foot ends over nothing of its own.

## CC Corporation writes

Once the story is over the desktop has a mail of theirs: the Ω server is stable, its Root Town
is back, and the Chaos Gates go there ([[mods/lia-fail/letter.lua]], in the disc's language).
The mod delivers it at `desktop_entered`, which did not say whether the story is over; it has
`ended` now, as `towns_listed` had. The Japanese is the port's own and has been read by no
native reader.

## Its row has a sign

The gate's page has five rows of the disc's, "Δ Server" to "Ω Server", and the sixth town had
the name on its loading card and no sign. It is "Ω Lia Fail" now: the sign of its server, and
its name, since "Ω Server" is Net Slum's row on this disc
([[crates/piney-fieldui/src/menus/gate.rs#town_row]]).

What the mod gives back at `music_chosen` showed a mistake in [mods.md](../docs/port/mods.md):
the page had `e.music` as `{ Town = { .. } }`, and a script has always been told
`{ what = "Town", .. }`, as of every other thing of several kinds. A script written by the page
never found its town. The page is right now, and `music` takes both, so that what is told can be
given back ([[crates/piney-mods/src/view.rs#variant]]).

## What it holds for

`all_of_lia_fail_can_be_walked` plays Quarantine and Japan's: up the stair to over 1,000 and
from there eight ways outwards, and Kite is always on a floor.
`a_fence_is_where_a_floor_ends_over_nothing` has the fence, `it_has_a_ground`,
`a_mail_says_that_it_is_open`, `it_borrows_a_towns_music` and
`the_gates_go_there_once_the_story_is_over` what the mod does, and
`a_rule_goes_back_to_lia_fail` the way there through a gate, as before.

**Still unknown:**
- whether a tree's trunk should be in the way: it shares a picture with the leaves, and one walks
  through both
- how the mail reads to a Japanese player
