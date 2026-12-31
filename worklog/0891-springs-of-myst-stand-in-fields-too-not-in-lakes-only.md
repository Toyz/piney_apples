---
number: 891
title: Springs of Myst stand in fields too, not in lakes only
date: 2026-12-31
area: ui, world
files: crates/piney-codex/src/keywords.rs, crates/piney-codex/src/spring.rs, crates/piney-codex/src/sources.rs, crates/piney-battle/src/rules/spring.rs, crates/piney-launcher/src/app/database/view.rs
supersedes: 640
started: 2026-12-31T12:35:22-07:00
took: 36m
---

# 891. Springs of Myst stand in fields too, not in lakes only

The Database page told of the Spring of Myst in areas of field type 4 alone, where a lake stands in the
place of the field. The game has one in the fields of types 2, 3, 8, 9 and 10 as well, and the port has had
it there since [[164]]. The reference ([[640]]) took "which areas" from the dungeon types that are a lake's,
and so never looked at the fields.

## Where it stands

`WORLD::Generate` gives five field types a lake (`Tables::lake_fields`), and `WORLD::SetFood` (INF
gcmn 0x005aa990) puts gimmick 20 at it whenever `WORLD.water` is not 0. `WORLD_MAN::EntryGimmick` runs that
for every field but a map of the story's own. piney-game's `a_lake_field_has_its_spring` enters such a field
and finds the one spring. So the codex now asks the generated field's type, and the lake's dungeon type
only where there is no field.

Over all addresses whose words the volume gives, counted from the words alone:

| | addresses | a lake for a field | a lake in the field | of those in rain or storm |
|---|---|---|---|---|
| Infection | 22,736 | 970 (4.3 %) | 11,300 (49.7 %) | 2,725 |
| Mutation | 154,548 | 11,689 (7.6 %) | 73,207 (47.4 %) | 14,048 |
| Outbreak | 450,604 | 35,825 (8.0 %) | 211,169 (46.9 %) | 46,261 |
| Quarantine | 1,050,600 | 86,352 (8.2 %) | 483,817 (46.1 %) | 116,600 |

About half of all areas had a spring the page did not show.

The page's map drew the lake as scenery, under "Trees, rocks and ruins". `field_map` now marks it, and the
legend names it where there is one.

![A story area's map with its spring](0891-springs-of-myst-stand-in-fields-too-not-in-lakes-only/spring-map.png)

## The third answer

`FountainMenu3` moves a piece by `GetBG`: weapons + 2 at 0 or 3, + 1 at 1 or 2, else - 1; armour - 1, + 1,
else + 2. Field type 4 keeps weathers 0-3 (`clamp_weather`), so [[640]] held the last arm to be out of
reach. Types 2 and 3 keep 0-3 as well, but 8, 9 and 10 keep 0-7, and 4-7 are rain and storms. There armour comes
back two places up its ladder and a weapon one down. The page now says so on each piece, and
the index of where an item comes from has those results too.

The six types read a weather row as the same sky, so one name stands for it, and the lines say "in weather
fine by day or cloudy by day" where they said "at a lake".

## Tests

On all eight discs, piney-codex: `springs_and_their_skies` (a spring in every area of the six types that is no
story map, in no other, and every sky each type can have comes up), `one_name_a_sky`, `rain_favours_armour`
and `items_at_the_spring`; piney-battle: `steps_by_sky`. `keywords_make_their_areas` makes the map of every story area with a field, and holds that
the mark is on it just where the area has a spring.

It came up while the areas were worked out for the page at toyz.github.io/gott.

**Still unknown:** nothing
