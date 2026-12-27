---
number: 812
title: A cheat menu that is a mod, and what a mod could not yet do for it
date: 2026-12-27
area: ui, world, battle, tooling
files: mods/cheats/cheats.lua, crates/piney-mods/src/shipped.rs, crates/piney-mods/src/rules.rs, crates/piney-world/src/world/deeds.rs, crates/piney-game/src/mode/area/deeds.rs, crates/piney-fieldui/src/menus/own.rs, crates/piney-rules/src/book.rs, docs/port/cheats.md
started: 2026-12-27T02:31:56-07:00
took: 37m
---

# 812. A cheat menu that is a mod, and what a mod could not yet do for it

The cheats that the console had are in the game's own menu now: a row **Cheats** in
PERSONAL, by the pad, with god mode, any item, gold, levels and stats, the party,
keywords, foes and boxes put before Kite, the way anywhere, and the other cheats' switches
([docs/port/cheats.md](../docs/port/cheats.md)). It is a mod, `mods/cheats`, in Lua, that
the program has in itself. It is off until the player switches it on.

## Why a mod

The rule was that a hook or an action is one any mod can use, and that nothing is made for
one rule. A cheat menu needs most of what a mod could not yet do, so writing it as a mod
says which general pieces are missing. They were eleven functions (`give_experience`,
`give_address`, `join`, `part`, `unharmed`, `harm_foes`, `break_protects`, `go_town`,
`go_area`, `switch_rule`, `set_rule`) and two questions (`party`, `rules`). The console's
`heal`, `god`, `kill`, `protect` and `invite_party` are now the same calls in `World`
(`world/deeds.rs`), where each was code of its own.

God mode was first thought of as a hook, which it is not: nothing happens that a rule could
be told of. It is a state that a rule asks for (`Action::Unharmed`), and `World::keep_well`
keeps it after every frame's blows.

## What the menus had to learn

A list that is built in the answer to the one before says what was, as what an answer
gives is done only once the rule's call is over: ten potions given, and the list still
said 0. `menu_opened` is told of a mod's own menus too now, by name and to that mod alone,
as each comes up; the rows added there are of that moment. A menu may be asked for with no
rows at all.

The party had the same trouble one step further on. It was told to the rules with the
frames of play, and there are none under a menu: someone who joined was in the party and
the list did not say so. `World::tell_party` tells it at the start of every frame.

The whole of `battle.enemies` is past the 10,000 values a script may ask for at once, and
the first list of foes was empty for that. A place may have a `*` in it now, which is every
row: `game_table("battle.enemies.*.param.base")`.

## Foes

Each of the 303 rows of the enemy table has its model on every disc tried (INF, QUA, and
Japan's Vols. 1 and 4), so any foe of the four games can be put in any of them. 22 rows are
of level 0 with 50 HP, the first of each family (Razine, Porolin, Long Lived ...): what the
others of it are made from, by the look of the table. The mod leaves these out. A foe whose
model a disc did not have would now be left out by `World::foes`, where it stood unseen.

## Kept as the launcher keeps it

A rule switched on by a rule is a console line for the session (`Session::rules_set`) and a
line of `settings.toml` for the next start, by the program and not while it plays a pad
log. The launcher reads the file again as a game ends.

## In the program

`include_str!` of the folder's files (`piney_mods::shipped`), so there is nothing to
install and the mods folder stays the player's. A mod there with the same id takes its
place. `the_program_has_the_folders_files` holds the list to the folder.

`the_cheat_mod_does_what_it_says` goes through the lists by the buttons on INF, QUA and
Japan's Vols. 1 and 4; `every_list_of_the_cheats_opens` opens every list from every row on
all eight discs, and holds that Japan's have no English in them.

**Still unknown:** how the mod's Japanese lines read to a native reader.
