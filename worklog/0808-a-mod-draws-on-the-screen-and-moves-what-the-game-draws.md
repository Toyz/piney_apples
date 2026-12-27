---
number: 808
title: A mod draws on the screen and moves what the game draws there
date: 2026-12-27
area: ui, render, content
files: crates/piney-rules/src/screen.rs, crates/piney-game/src/mode/area/screen.rs, crates/piney-fieldui/src/overlay.rs, crates/piney-fieldui/src/spr.rs, crates/piney-render/src/assets.rs, crates/piney-mods/src/drawing.rs, crates/piney-desktop/src/draw/kanji/written.rs, mods/foe-health/health.lua, docs/port/screen.md
started: 2026-12-27T00:34:01-07:00
took: 50m
---

# 808. A mod draws on the screen and moves what the game draws there

Step 4 of plans/modding.md, asked for by players and the maintainer: mods that change what
is on the screen. A script now draws on it in The World, and moves or leaves out parts of
the display the game draws ([docs/port/screen.md](../docs/port/screen.md)).

**One hook, `ScreenDrawn`**, each frame just before the menu task draws the display
([[crates/piney-game/src/mode/area/screen.rs#rules_screen]]). It tells the facts the display
is about to be drawn from: the place, the party, the target, everyone on
`cmndSortRoot`'s chain with name, HP and the point their life bar stands at, whether a menu,
an event or a fight is on, and how far a wider picture goes on past the 512. The point is
this frame's, since `menu_world` works it out before the menus are drawn.

**What is drawn holds for one frame.** The other design, things put up that stay until they
are taken away, needs names, an owner and a rule for what becomes of them when a mod is
switched off, a state is loaded or the scene changes. With a frame at a time there is
nothing to clean up and nothing in a save state, and a script is as short.

**The display's parts have names now.** `disp` already set each sprite's HUD scale anchor
before a part drew, at every one of the places a part begins; the same call says which part
it is (`Piece`), each packet carries it, and `overlay::placed` moves or drops packets as
they are sent. The sprites' own state goes on untouched, so a hidden part's fades and
counters are where they would be. Two parts are not on the menu's layer: the map, which is
moved after it is drawn as the HUD scale moves it, and the numbers that fly up, on the
font's layer.

**A mod's own picture is one of its `textures`**, by name, not a folder of a new kind: so
another mod can give a display a new look by having a picture of the same name, as with the
game's own textures. The renderer has it as `TexRef::Picture`, read by the same threads as
the others and drawn from then on. Uploading its pixels with each frame, as the game's
lines of text are, would have been less code, but the key of an upload is a hash of all its
bytes, every frame. A picture's coordinates are counted in what the script says it is
(`part.of`), never in the file's size, so a sharper file needs no change in the script.

**A `%` in a rule's text is a `%`.** The game's texts have codes, `%` and the character
after it read as one, so `50% off` lost its sign and its space where a script drew it.
`own_line` ([[crates/piney-desktop/src/draw/kanji/written.rs#own_line]]) writes a rule's
line so that it reads as it was given, on both regions' discs, and the notes at the side
of the screen go through it as well.

`mods/foe-health` is the example, the seventh: a bar with a picture drawn for it here and
the HP in numbers, in the place of the game's bars. A picture of it over goblins had a near
foe's bar lying on Kite's panel, so its bars are drawn `behind` the display, as the game's
are.

The game has no map in a fight, so what is moved and hidden is tried before the goblin of
the test comes.

Held by `a_rule_draws_hides_and_moves_and_nothing_else_changes` (two sessions side by side:
with the rule silent the frames are the same primitive for primitive; drawing adds the
window's nine cells, the box, two lines and the icon and changes nothing; moving the map
moves every primitive of it by as much; hiding takes them out, and turning the rule off
brings all back), `a_mods_own_picture` in both renderers, and
`foe_health_draws_a_bar_over_each_foe`.

**Still unknown:** what a script costs that draws hundreds of things a frame on a slow machine: not measured
