---
number: 816
title: Areas as a mod wants them: a hook as an address is made into an area
date: 2026-12-27
area: world, script, ui
files: crates/piney-data/src/area/plan.rs, crates/piney-rules/src/areas.rs, crates/piney-mods/src/areas.rs, crates/piney-fieldui/src/words.rs, crates/piney-fieldui/src/notes.rs, crates/piney-world/src/area/mod.rs, crates/piney-game/src/mode/area.rs, crates/piney-game/src/session/tests/own_areas.rs, docs/port/areas.md, mods/white-devil/devil.lua
started: 2026-12-27T04:56:37-07:00
took: 54m
---

# 816. Areas as a mod wants them: a hook as an address is made into an area

Three keywords make an area, and a mod can now have them make another
([areas.md](../docs/port/areas.md)): a kind of field, its weather and time, how far along the
lists of foes and treasures it begins, its hills, scenery and portals, the floors, rooms and
look of its dungeon, and whether it is infected. `area_made` tells what the words make,
`make_area` answers with what should be other. With [[810]] and [[815]] that is a place of the
mod's own: foes, chests and people there, and an address to give out by mail.

**The answer goes into the generator's own result.** `AreaCode::wish` writes the numbers
`SimGenerateCode` would have, so the field, the dungeon, the encounters, the gate's level and
element and the music read them as the words' own. Two things are not in that result: the
game asks its tables for them again whenever it needs them, by the field's type. They are the
dungeon's look (`SetDungeonTypeFromField`, the constructor of `DUNGEON`) and the hack flag
(`GO`). Those are in `WorldMan::own`, and in the save states.

**It is told where an area is made**, which is three places: the gate's menus, as they show an
address; the change of scene to three words; a script's `area n`. So one address is told of
twice on the way there, and the page says that a mod should answer the same both times.

**The story's areas** give only their sky. Their events go by the field, the level and the
floors, and a story map has no other look.

**One generator, not two.** The gate's menus had a `SimGenerateCode` of their own, written
before piney-data's (`words.rs`, some 140 lines, with its own `merge` and weather clamp).
Both agreed, but a rule would have had to be asked in each. The menus now take piney-data's
result and keep what they show of it.

**Skies.** The background rows are four for lava, battlefield, cactus, desert and lake, six
for snow and ice, eight for the other four. A wish for a sky the field has not got takes the
weather at another time, then the time in other weather.

**Notes go on in the next line.** The example's "There is something in the snow." lost its
end on a Japanese disc, whose letters are wide. A note too long for its line was cut
(`notes::written`). It is now broken at a space into as many as five lines.

mods/white-devil is the example: Lonely Distant White Devil on Delta, a corrupted ice field
in the snow at night, with a foe that goes by Kite's level.

## Checks

- `session/tests/own_areas.rs`: on both Infections, Japan's Outbreak and Quarantine, an
  address asked for at the gate without the rule and with it, then the field, Area
  Information's numbers, a state file, the dungeon (its look, floors and rooms) and back up.
  The example is played on both Infections: the mail and the words, the gate, the devil, the
  book it leaves. Pictures were looked at.
- `dungeon::tests::a_rule_may_have_any_look_under_any_field`: all eight looks with each of a
  disc's colours, on all eight discs. No room of any lacks a part.
- `area::plan::tests` holds the skies and the limits; `notes::tests` the broken lines.
- The harnesses of the generator and the menus against the discs' code (`test_area_rs`,
  `test_fieldui_rs`, `test_fieldui_personal_rs`) pass with the one generator.

Two of the menus' scenarios asked for addresses no gate gives: 208 is a first word, asked for
as a third, and 120 a first word asked for as a second. `GetWordParamPtr(part, slot, id)`
finds none there and the game reads its row through NULL. The menus' own generator looked a
word up in any slot, and came out right because the other two words had settled what the page
shows; piney-data's gives no area. The scenarios have real addresses now.

**Still unknown:** nothing
