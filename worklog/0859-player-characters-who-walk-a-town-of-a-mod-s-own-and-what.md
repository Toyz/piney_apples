---
number: 859
title: Player characters who walk a town of a mod's own, and what they have to trade
date: 2026-12-28
area: world, script
files: crates/piney-world/src/town/ways.rs, crates/piney-world/src/town/pc.rs, crates/piney-world/src/chara/navi.rs, crates/piney-world/src/world/walkers.rs, crates/piney-battle/src/rules/restock.rs, crates/piney-mods/src/walkers.rs, docs/port/walkers.md
---

# 859. Player characters who walk a town of a mod's own, and what they have to trade

A mod can have players walk about a town on ways of its own, with a gate they leave by and come
back in at ([walkers.md](../docs/port/walkers.md)). They are the game's walking player characters,
`ccRtownPC`, on another map: they greet Kite, stop at the shops, talk, trade.

It is for a town a mod has built. In Lia Fail there is no one on the disc, `town06`'s definition
has no such system at all, and people a mod puts there stand where they are put ([[814]]). A
walker written in a script, moved a little each frame, would have been a poor copy of what the
game has: ways, manners, a chat balloon, a trade.

## Whose map

The game's walkers read three things: the map of marks and main lines of the town (`ccNavi`), four
marks for each of the 16 slots (`markPosTbl`), and which marks are a shop's or the gate's, by
number in the code. A rule's ways are the same three made anew
([[crates/piney-world/src/town/ways.rs#Ways]]).

They cannot take the place of the town's. Those who stand in the town for an event, and the
members Kite looks for (`SEARCH`), are `ccRtownPC` too, and find their way over the town's map by
numbers written in the event. So a rule's ways have a map of their own, and only one who has a slot
reads it; the others have none and keep to the game's.

`RouteSearchByMap` goes from the mark nearest to one along the main lines the town's tables have, by
which mark of which line is nearest to each mark. Nobody writes those by hand for a mod, so over a
rule's map it is the shortest way along the links
([[crates/piney-world/src/chara/navi.rs#own_route]]).

## The gate

`gateVisit` is on the disc complete, with the fading out at the gate, a wait of three seconds and the
fading in, and nothing reaches it. It begins at mark 44 of Mac Anu, and in `markPosTbl` none of
the 16 slots has 44 among the marks it goes between, on any of the eight discs. On a rule's ways every second walker has the gate. One who left out of Kite's sight waited there for good,
since the way back in was the game's own test of how near Kite is to the first of its marks: here
one comes in by a gate that is near him, after a wait of its own.

## How many, and for how long

The game draws as many of the rows 30 to 79 as its server has walkers, fewer late in the story. A
rule says how many it wants, so as many are drawn as are asked for, wherever in the story the
player is.

On Japan's first volume one who is turned back four times by a wall gives up: off the list, and
still counted among the ten that may be shown, so that in time nobody more comes into sight. The
later discs have them turn round and go on. In a town of the game's that disc's walkers do what
they did; on a rule's ways they turn round, on all eight.

## What they trade

No one in a town has a level. `npcTbl` has the field, and it is 0 in every row on all eight
discs. How far on a player is shows in what they trade, and there the game goes by Kite: at
each coming to a town `SetTradeItemTown` draws for about half of the players a piece one row
under to two over what he has on, within the first `f_limitTbl[10 + server]` rows of its
ladder, which end between Lv. 74 and 93 on Quarantine's last server.

So a town of a mod's at the end of the game has players who carry no better than Kite does.
`offers` is what they have instead: each draws one of the mod's list, and it goes where the
game's own pick goes, the 16th place of their list in the save
([[crates/piney-battle/src/rules/restock.rs#put_town_pick]]). All that comes after, what they
want for it and that it is gone once it is traded, is the game's. Rows 66 to 79 have three
fixed trades of their own on the disc and no list in the save, and keep those.

## What it holds for

`players_walk_the_ways_of_a_rule` lays nine places and their ways round the gate of Mac Anu, on
Infection, Quarantine and Japan's Infection, and follows them for 4,000 frames, with a save state
in the middle. On Infection six of the twelve left by the
gate and came back in, on Quarantine six too, on Japan's Infection three, and nobody was ever more than
118 from the lines between the places. Then two of
named looks walk, with the one thing to trade that can be traded of three, then nobody, and with the rule off nothing of its ways is left. The tests of
`piney_world::town::ways` have the tables, those of `piney_mods::walkers` what a script says.

The game's own are untouched where no rule asks: the harnesses that run the walking PCs of the
towns beside the game's code (`tools/test_world_rs.py`) see no difference on any disc.

**Still unknown:**
- whether scripts want lines of their own in the walkers' balloons
- whether another player should come in at the gate for one who left by it, and not the same one
