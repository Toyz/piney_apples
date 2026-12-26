---
number: 765
title: Every map asks the rules what it leaves out, in ordinary areas too
date: 2026-12-25
area: ui, engine
files: crates/piney-rules/src/hook.rs, crates/piney-rules/src/bundled/portals_shown.rs, crates/piney-world/src/map/mod.rs, crates/piney-game/src/mode/area.rs
supersedes: 763
started: 2026-12-25T17:53:05-07:00
took: 36m
---

# 765. Every map asks the rules what it leaves out, in ordinary areas too

[[763]] gave the field's map a hook and an action. Two of its premises were wrong, and the hook was for one rule only; it is now for every map.

**The rule did nothing in ordinary fields.** The hook returned at `scene.field == 0`, taken for "not in a field". `ccGame.field` (+0x24) is the story area's number, and 0 is every area made of keywords (`AreaCode::field`, `ccGame::ChangeArea(1, 0)`), which is where a Fairy's Orb is spent. Towns have -1 there and no portals, and a dungeon keeps the number of the field it is under. So the hook reached the story areas' fields alone. The rule's own test hands it a view and never passes that check. With the check put back, both new tests fail: `an_ordinary_field_s_portals_show_as_an_orb_shows_them` and `a_dungeon_s_unseen_portals_show_by_the_rule_s_option` (piney-game, session/tests/map_drawn.rs) play an ordinary area from its gate.

**The portals are not the one thing a map leaves out.** `WORLD::ShowMap` (INF gcmn.prg:0x005ad990) sets the field's `mapFlag`; `DUNGEON::ShowMap` (0x005cf260) does the same service in a dungeon, whose map marks portals, gimmicks and stairs only in the rooms seen.

## The hook now

By the page's own rules for a hook (docs/port/rules.md, Adding a hook):

- It fires wherever a map is drawn: a town's, a field's, a dungeon's, out of battle, while the player has it on. It fired in battle too, where `DrawMiniMap` draws none.
- The view says which map and what it leaves out: `AreaMap::map_hidden` lists the marks, none once the orb is spent. Before, a spent orb still had the portals reported as left out.
- The action names one mark, `Reveal(place)`, and not a switch over all of them, so a rule can show one portal, the boxes, or the stairs down.

An unseen room itself is no mark. `DUNGEON::ShowMap` builds each room to scan it, and each draws from `fieldrand`, so revealing one would change what the dungeon does next.

Portals shown answers with the portals, in a field as before; its new option `dungeons` (off) has it answer in a dungeon too.

## What it leaves alone

An opened portal's fade (+0xec, less 1 a packet) runs when the rule draws it, as it does after an orb. Only the map reads that number, so play is the same. With no rule on `shown` is empty, and both draws take the paths they took.

**Still unknown:** nothing
