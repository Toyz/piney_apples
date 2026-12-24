---
number: 737
title: The Ryu Books' titles and the enemy tag at the screen's edge
date: 2026-12-24
area: ui, volumes, test
files: crates/piney-fieldui/src/book/pages.rs, crates/piney-fieldui/src/ctrl.rs, crates/piney-world/src/chara/char.rs, tools/test_fieldui_rs.py
took: 10m
---

# 737. The Ryu Books' titles and the enemy tag at the screen's edge

Two things of the menus were wrong on every American disc. Reading Japan's Vol. 1
beside them showed both.

## The Ryu Books' titles

A book's title was drawn in the small font. `BOOK` makes it with
`ccInitKanji(32, 2)`, the large one, and [the font's page](../docs/engine/font.md)
had said so all along. The harness could not see it: it compared each text's
letters, place, colour and size, and not its font, because the port's menus kept
the font as a number nobody checked.

A text of the menus now carries `Kt`, the font as a type, and
`tools/test_fieldui_rs.py` compares it with what the game's `ccKanji` was made
with, for every text of every menu. The titles were the only ones that differed.

## "ENEMY" at the screen's edge

A foe off the screen has a tag "ENEMY" at the edge. `ccMenuCtrl::Disp`
(INF gcmn 0x00520c64) asks where the point 160 over the foe's feet falls. If
that is on the screen, the life bar goes to the point 0.9 of its height up. If
not, the tag goes to the point that was asked about. The port always used the
second point, so the tag of a tall or a short foe stood too high or too low.

The rule is one function, `piney_world::chara::char::life_bar_pos`, with the
test `a_life_bar_or_the_edge_tag`. The menus' harness is given the point and so
could not have found this.

The dungeon walks `mode_off_plays_as_main_did` and `no_rule_on_plays_as_main`
hash every frame drawn, so they failed. With the old point put back in
`life_bar_pos` alone both passed on all four discs: the tag is the only thing
that changed in them. Their fixtures were then made again.

**Still unknown:** nothing.
