---
number: 883
title: Three pull requests: the minimap alone, the camera turned round, the last portal told
date: 2026-12-29
area: ui, script, world
files: crates/piney-game/src/settings/table.rs, crates/piney-game/src/settings/mod.rs, crates/piney-world/src/camera/mod.rs, crates/piney-world/src/combat/mod.rs, crates/piney-world/src/world/encounters.rs, crates/piney-rules/src/hook.rs, crates/piney-game/src/session/tests/area_cleared.rs
started: 2026-12-29T14:14:45-07:00
took: 23m
---

# 883. Three pull requests: the minimap alone, the camera turned round, the last portal told

Three pull requests of Cao-nabo's, each changed by its author after a first review and taken in as a
commit of theirs. What was added on top is in this entry's own commit.

- **#117, the minimap alone.** With `minimap_alone` on, Minimap size is the map's own size and no
  share of the HUD's. The HUD is handed `minimap_scale / hud_scale`, so nothing that draws had to
  change.
- **#118, up and down turned round**, behind Kite and through his eyes apart. The game's camera has a
  flag for it, `camRevUD`, which none of its four schemes sets. The switch goes into that flag
  (`Camera::set_turn`), so the tutorial's camera and the bosses' have it too, and only the eye view,
  which never asked for the flag, has one of its own. The mouse camera comes in as the right stick and
  turns with it. The help texts say so now.
- **#115, two facts for rules.** `area_cleared` is told as the game puts up "all portals open", and
  `experience_gained` has `full`, what a foe gives somebody of that level in the party, of which one
  out of it gets 60 %.

## Whose last portal it is

The page that came with `area_cleared` said a field's or a room's. Ours had said the same of `left` in
`portal_opened` since [[810]]. Both were wrong. `DUNGEON::SetMagicCircle` makes the portals of every
floor as a dungeon is first entered, each with its floor and block, and they stay on one list until
they are opened. `ccMagicCircle::main` starts the banner with the last one on that list, and the
banner says ALL DUNGEON PORTALS OPEN.

`a_dungeon_is_cleared_with_the_last_of_all_its_floors` goes through the rooms of area 16's dungeon,
nine portals on two floors, and opens them one by one: `left` counts from 9 to 1, and `area_cleared`
is told once, on the second floor. A field is counted through on an American and a Japanese disc.

At that moment what came out of the last portal is still to be fought. Its experience is given out
before `fight_ended`, as a foe leaves the list in the same frame.

**Still unknown:** nothing.
