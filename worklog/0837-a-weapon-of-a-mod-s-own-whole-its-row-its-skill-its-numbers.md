---
number: 837
title: A weapon of a mod's own, whole: its row, its skill, its numbers and its look
date: 2026-12-27
area: render, content, script
files: crates/piney-world/src/chara/body.rs, crates/piney-render/src/canvas/figures.rs, crates/piney-render/src/frame.rs, crates/piney-game/src/session/tests/own_weapon.rs, mods/wooden-swords/swords.lua
started: 2026-12-27T22:12:54-07:00
took: 27m
---

# 837. A weapon of a mod's own, whole: its row, its skill, its numbers and its look

A mod could add a weapon with its own name, numbers and skill since [[822]], and draw a
weapon's file as a model of its own since [[825]], but not both for one weapon. A model
goes by its file, `cw1hsw00`, and weapons share files: on Infection the 77 swords have 43
between them, and seven are `cw1hsw00`. A new row must name one of the disc's files, so
its model went to every weapon that has it. The example Wooden swords showed that gap: it
drew every pair of twin blades as wood, and had no weapon to show. The maintainer missed
the numbers in it.

## By its place in the tables

What one of the party holds has a second name now, its place in the tables: `weapon2.77`
is row 77 of the swords. `Body::equip_weapon` is told the row beside the file
([[crates/piney-world/src/chara/body.rs#Weapon]]) and hangs the name on the models
(`Attached::item`, `ModelDraw::item`). The wardrobe asks for that name first and for the
file after it, for a model in its place as for one beside it, the whole file or one model
of it: `weapon1.82+MDL_cwdhsw02l` is a pair's left hand. So `models/weapon2.77.glb` is
enough for a sword, without a script.

The file still gives what the game reads from it, the points a blow's trail is drawn
between. The people of the towns have no row, as their weapons come from a list of
their own; a person of a mod's who has a member's looks holds what that member does.

## The example

`mods/wooden-swords` is a weapon of its own on all eight discs: a row and a skill in the
tables, a rule that gives the pair to Kite once a save (not while his bag's 40 places are
full), and two models. Its row has another number on each disc, 76 to 83, so the rule finds
it by its skill, whose row, 304, is the first free one on every disc. What it did before is a
switch, off by default.

The first numbers I gave it were useless: an attack of 24 looks like the 20 of the first
blades. The tables have tenths, and Status shows them divided: 30, 90 and 50 are an attack
of 3, an accuracy of 9 and an evasion of 5. [tables.md](../docs/port/tables.md) says so now.

`own_weapon::a_weapon_of_a_mods_has_its_own_look` plays it on every disc: given once, not
given to a full bag and given later, drawn as wood by both renderers while the first blades are
the game's to the pixel, its two skills on their pages. As the tables are read once in a run
it is a run of its own.

**Still unknown:** whether players want the same for armour, which the game never shows on anyone
