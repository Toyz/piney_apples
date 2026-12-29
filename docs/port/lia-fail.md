---
title: A town made by a mod - the city of Lia Fail
status: solid
volumes: QUA
covers: mods/lia-fail, piney_rules::Look::Model
worklog: 854, 869, 871, 872
---

# A town made by a mod - the city of Lia Fail

Not the game's. Quarantine's disc has a sixth Root Town that its story shows for one scene
([root-towns.md](../engine/root-towns.md#lia-fail-qua)). The mod **Back to Lia Fail**
([mods/lia-fail](../../mods/lia-fail)), which the port brings, has the Chaos Gates go there
once the story is over. Of the town the disc has a plaza, a hill behind it and nobody. The
mod builds a city round the plaza. This page says what is there and with which functions, for
whoever wants to make a town: there is nothing in it another mod could not do.

## What is there

| | |
| --- | --- |
| the plaza | the disc's own, with the gate and its ring of stones. Whoever comes has the Recorder's desk before them, and past the stones an Item Shop and an Elf's Haven |
| the hill | behind the plaza, two streets round it 450 and 900 up, twelve houses, a long stair in the middle and shorter ones at the sides; at 1,400 a stone gate that the moon stands in |
| the market | over the bridge to the south: a well, six stalls (weapons, items, magic, Elf's Haven) and nine houses |
| the lighthouse | on an isle in the west |
| the Grunty Ranch | in the east: a stable, two paddocks and a young Grunty to raise ([ranches.md](ranches.md)). The breeder welcomes one with the lines the disc has for a ranch in Lia Fail (`talk.records.9`), which the keeper in Net Slum says there |

Sixteen players go about in it over 115 places, leave by the gate and come back
([walkers.md](walkers.md)). There is no server after this one, so what they have to trade is
gear of level 90 and up, but for what the game has only one of.

Five people know a keyword each, and so does the keeper of the Magic Shop. Three of the
words are one address: Crownless Roaring Ring of Fal. Something stands there.

The disc has no map for the town. The city's is a plan on old paper like the other towns',
with seven signs, the last a Noble Grunty's face at the ranch ([town-maps.md](town-maps.md)).

The setting **The town** leaves it as the disc has it: the plaza and the hill, with a ground
to walk on.

## How it is made

- **Ground and houses** are seven models ([models.md](models.md)) whose materials name
  pictures of the disc's, so that all of it is of the stone, the grass and the cloth of the
  game's own towns and none of them is in the mod. They are put at `place_made`, before
  anything of the town is seen, and are `far` ([spots.md](spots.md#something-that-stands-there)).
- **What one walks on** is a model of its own that is never drawn, `lia-ways`, `solid =
  "Shape"` and `fenced`: plain floors for the steps, and a wall where a house or a lantern
  stands.
- **The disc's hill, its trees and its flat moon** are left out: `model("town06+MDL_sr6obj1",
  false)` at `draw`.
- **The lanterns** shine by `shines` of one spot, and a second one lights the whole island a
  little, as the disc's own lamp goes no farther than the plaza
  ([spots.md](spots.md#a-light)).
- **Shops** are people with a [menu](menus.md) of two rows that open the game's pages
  ([counters.md](counters.md)), what they sell being what the last server's shops do
  (`game_table("fieldui.item_shop.4.*")`).
- **The map** is a picture painted by a program from the city's own models, looked at from
  straight above, and `town_map` at `place_made`.
- **Names** come from the disc (`battle.npcs`, `fieldui.elements`), and what is said is
  there in both languages.
- **Keywords**, and the weapon at the end of them, are rows by a name
  ([tables.md](tables.md#a-row-by-a-name)), in `tables/quarantine` and `tables/quarantine-jp`, as
  no other disc has the town.

The script is in parts: `lia-fail.lua` has the hooks and the settings, `city/town.lua` what
is put where, `city/people.lua` who lives there, `city/shops.lua` the counters,
`city/words.lua` the keywords and the stone, `city/layout.lua` the places and the lanterns in
the models' own measures.

## Its license

The models and the two pictures are not under the project's MIT or Apache-2.0 license. They may
be used in piney apples, in its forks and in mods for either, with credit, and nowhere else:
[LICENSE-ART.txt](../../mods/lia-fail/LICENSE-ART.txt), which the program has in it too and shows
on its Licenses page. Each model says so in itself, in the field glTF has for it
(`asset.copyright`). The scripts and tables are free to take, so a town of your own can start
from them.

## What holds it

`session/tests/lia_fail.rs` walks it on both discs, opens every counter, has the keywords told
and goes where they lead.
