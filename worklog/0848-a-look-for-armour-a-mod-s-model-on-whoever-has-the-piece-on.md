---
number: 848
title: A look for armour: a mod's model on whoever has the piece on
date: 2026-12-28
area: render, content, script
files: crates/piney-demo/src/draw.rs, crates/piney-desktop/src/draw/anm.rs, crates/piney-game/src/session/tests/mod.rs, crates/piney-game/src/session/tests/own_weapon.rs, crates/piney-mods/src/tests.rs, crates/piney-render/src/canvas/figures.rs, crates/piney-render/src/figure.rs, crates/piney-render/src/frame.rs, crates/piney-stream/src/draw.rs, crates/piney-world/src/chara/body.rs, crates/piney-world/src/chara/kite.rs, crates/piney-world/src/draw.rs, crates/piney-world/src/lib.rs, crates/piney-world/src/town/party.rs, crates/piney-world/src/world.rs, crates/piney-world/src/world/people.rs, docs/port/models.md, docs/port/mods.md, docs/port/tables.md, plans/modding.md, crates/piney-game/src/session/tests/own_armour.rs, mods/buckler
resolves: 837
started: 2026-12-28T06:10:58-07:00
took: 1h 12m
---

# 848. A look for armour: a mod's model on whoever has the piece on

The game shows no armour. `ccSPC::ChangeEquip` hands a new weapon to `ChangeWeapon`, which
hangs its model on the hands; `ChangeHelmet`, `ChangeArmor`, `ChangeGlove` and `ChangeBoots`
show nothing (gcmn 0x0059f9e0). [[837]] gave a weapon of a mod's a look of its own and asked
whether players want the same for armour. One answered on GitHub (issue 112): yes, and most
of all for shields, which the game was once to have. The record of a
character's equipment still has six places, head, body, arm, leg, weapon and shield; the last is
0 for every character on all eight discs, and there is no list of shields it could be a row of.

## By its place in the tables

Each piece somebody of the party has on has the name its table gives it, as a weapon has
since [[837]]: `head.12`, `body.3`, `arm.67`, `leg.0`. The body's own models carry the list
(`ModelDraw::wears`), and the wardrobe asks for it
([[crates/piney-render/src/canvas/figures.rs]]):

- A model called as a piece alone is drawn beside whoever wears it, on their bones, as a hat
  is since [[830]]. There is nothing of the game's to take the place of.
- One called as the piece and a body, `body.12+ctu1body`, stands in the place of that body
  while the piece is on: a suit of plate, of which each body needs its own.
- What is for one body goes before what is for everybody, and the body armour before the
  head's, the hands' and the legs'.

`models/arm.67.glb` is enough for a shield, without a script; and `model` and `wear` take the
same names from one. `Body::equip` reads the pieces with the weapon as a character is made,
in one place for the five that did it each by themselves, and `World::change_equip`, which
returned at once for armour, now renews them. `Combat::change_member_weapon`, which nothing
called, is gone.

## The example

`mods/buckler`: a row at the end of the hands' list on all eight discs (67, and 66 on Japan's
Infection, whose list is one shorter), a round shield of 608 triangles made in Blender on one
bone, `OBJ_t0 l forearm`, and a rule that gives one to Kite once a save. The rule finds the
row by its name, as the wooden swords find theirs by their skill.

## Checks

`session::tests::own_armour` plays all eight discs: nothing is seen of it with the piece Kite
begins in, by which nothing in a mod is called; put on from the Equipment menu it adds the same
few pixels in either renderer whether the rule asks, the model is called as the piece or as the
piece on him; one in his place takes him out of the picture; with a common one beside it, his own
is the one drawn; it is on him in a town and gone with the piece; and on BlackRose it is on her
alone. `own_weapon` and the straw hat play as before. The pictures were looked at: on the left
forearm, straps closed round it, standing, running and in the menu.

**Still unknown:** nothing. Only suits of plate for every body would need a model each.
