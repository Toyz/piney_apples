---
number: 813
title: People of a mod's own, in towns, fields and dungeons
date: 2026-12-27
area: world, script, ui
files: crates/piney-world/src/world/people.rs, crates/piney-world/src/systems/npcs.rs, crates/piney-rules/src/put.rs, crates/piney-rules/src/menu.rs, crates/piney-fieldui/src/menus/own.rs, crates/piney-game/src/mode/area.rs, crates/piney-mods/src/placing.rs, mods/scout/scout.lua, docs/port/people.md
started: 2026-12-27T03:09:13-07:00
took: 47m
---

# 813. People of a mod's own, in towns, fields and dungeons

A mod can put someone in a town, a field or a dungeon's room: with the looks of one of
the people of the Root Towns, a name of their own, something to say, a question to ask.
They walk or run where they are sent and leave through the Chaos Gate's light
([people.md](../docs/port/people.md)). The first step of what was still to come under "The
world" in plans/modding.md, asked for by a player who wanted people who give hints.

## What they are

The games have all of this for their events. An event's `entry` makes a `ccRtownPC` whose
`thinkMode` is 1, and `evActNum` tells it what to do: -2 walk and -1 run to `evNextPos`, 2
stand, 3 come through the gate, 5 go for good. `RtownPc` already does each. So a person of
a rule's own is one of these (`Origin::Event`), in a wrapper that knows the rule, its name
for them and what they say: `piney_world::world::people::Person`, a fifth kind on the list
of NPCs. That list is in every place's cast, a dungeon's too, so nothing about fields had
to change for them.

- Their ids begin at 0x4000. `npcTbl` has 158 to 184 rows, and an NPC's id is its row.
- Townspeople are shown ten at a time (`eventMng+0x18`, `TownPcs::shown`). A person's
  frame leaves that count as it was, so the town's own come and go as before.
- The body's id (0x100 and up, by how many have been placed) is counted apart as well.
- Act 3 ends in a step that is done every frame until the event has its next word for
  them. A rule may have none, so a person stands (2) after the first.
- A row whose file is not a walking PC's is a merchant: `merchant::anm_tbl`'s clip at rest
  stands for all three of a walker's.

## What is said

`Menu` has a `Speech`, a name and texts, which comes before the list or alone. It is the
game's window for talk (`ccMessage`): `open` for the first three lines and `change` for
the next, with `emode` 2, which answers OK without closing the window, on all but the last
and 0 on that. A menu with no name is nobody's question, and no rule is told that it was
read.

`Operate` is told of the button on them, and of walking PCs and merchants as well, which
it was not before: `TalkRequest::Talk` and `Shop` went past it. `Taken` there keeps the
game's own menu shut. `Target::Person` has two words in it, so `Target` and the hooks with
one are no longer `Copy`.

## A bug found by it

On the Japanese discs the name over a townsman, a merchant or a dog was a row of boxes.
`Npcs::own` gave the name of the table as UTF-8, where the window reads the disc's own
encoding. The same bytes in English, so no American disc showed it. In 0.1.18 and before.
`sjis::encode` now; `a_townsman_s_name_is_the_disc_s` fails without it.

## Checked by

`session/tests/people.rs`, by the buttons: someone met, listened to, sent off on foot and
running, put there again and seen off, in Mac Anu on Infection, Japan's Mutation and
Quarantine, and in a field on Japan's Infection, Mutation and Outbreak; a rule switched off
takes them away; in a dungeon, through a state file in the middle of a speech, and gone
once the room is left. `the_scout_shows_the_way` plays the new example, `mods/scout`, from
its question in Mac Anu to the box it leads to. Pictures of each were looked at.

**Still unknown:** nothing. The looks of the story's characters, whose bodies are made another way, are the next step in plans/modding.md.
