---
title: Cheats, the mod the port brings
status: solid
volumes: all
covers: mods/cheats, piney_mods::shipped (ALL, load_shipped, shipped), the actions Unharmed, GiveExperience, GiveAddress, Join, Part, HarmFoes, BreakProtects, Go and SetRule, piney_rules::Book (take_deeds, is_unharmed, take_way, take_lines, party, rows_of), piney_world::world::deeds (World::deed, join, keep_well), AreaMode::rules_deeds, rules_go, invite, Session::take_rule_lines
worklog: 812
---

# Cheats, the mod the port brings

Not the game's. **Cheats in PERSONAL** (Rules, under Cheats; off by default) puts a row
**Cheats** below the game's own in the PERSONAL menu, in towns, fields and dungeons. It
opens a list in the game's window, by the pad like any menu. Circle goes back a list
(Japan's discs: Cross), and what is chosen is done before the list comes up again.

| list | what is in it |
| --- | --- |
| God mode | on or off: the party is kept at full HP and SP, and gets up at once if a blow took more. It stays with the save, on for whoever joins later |
| Heal the party | whoever is down gets up, and all are well; in a field or a dungeon |
| Items | whose bag, how many at a time (1, 10 or 99), then a kind and any item of it. The number at the right is how many they have |
| Characters | one of the party: 1, 10 or 99 levels, and each number behind them, a step at a time. Levels come in a field or a dungeon, one after the other |
| Party | everyone the disc has. OK has them join, or leave if they are in it. In a town they come at once, elsewhere with the next place |
| Keywords | each word of the Chaos Gate, or all of them |
| Foes, boxes, portals | fell every foe, break every Protect for a minute, and put a box, a trapped one, a portal or any foe before Kite. Nothing in a town |
| Go somewhere | the five Root Towns, or the area any three keywords make on this server |
| Other cheats | the rules that are cheats, the port's and other mods': switched and set as on the launcher's Rules page, and kept |
| Gold, Infection | more of the one, and what the other is from now on |

What it gives and changes is the save's from then on, and goes into the next volume with
it. The story is not looked after: a character who has no business in a place may stand
there and say nothing, and a town the story has closed has no one to open it.

The commands of the console (F1) are there as before, and some do more: see the README.

## It is a mod

It is written in Lua, by what any mod has ([mods.md](mods.md)), and its folder is
[mods/cheats](../../mods/cheats): a list is a file of `pages/`. Copied to the mods folder
of a player, that copy takes the place of the port's own, so it can be changed: a row
more, another set of steps.

The pages are written in English. `japanese.lua` has a Japanese line for each English one,
and `say` picks by the disc.

## For the port

The files are in the program (`piney_mods::shipped`), so that there is nothing to install
and the mods folder is the player's alone. `load_shipped` comes after `load` and passes
over one whose id a mod of the player's has. A test holds that the program has every file
of the folder.

It asks for its lists without rows and gives these at `menu_opened`, when what was chosen
is done ([menus.md](menus.md#rows-of-the-moment)).

**What a rule has done to the party** is a `Deed`, taken on the next frame by the world
(`World::deed`) or, for one who joins, by the mode, which has the faces of the panels
(`AreaMode::invite`). Each is done as the game does it: healing is `EntryAffect` 7 and 8,
getting up 20, the damage to the foes 1 from Kite, so that what they drop and give is the
game's. The console's `heal`, `god`, `kill`, `protect` and `invite_party` are the same
calls.

**`Unharmed`** is a state and no hook: who is kept is in the `Book`, with the rule that
asked, and `World::keep_well` fills their HP and SP after every frame's blows. A rule
switched off takes its own back.

**`SetRule`** gives the session a console line (`rule ID on`), taken for the frames after
it (`Session::rules_set`). The program keeps the same in `settings.toml`
(`settings::store_rules`), except while it plays a pad log, whose rules are the recorded
player's.
