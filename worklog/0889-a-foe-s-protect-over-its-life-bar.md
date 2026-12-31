---
number: 889
title: A foe's Protect over its life bar
date: 2026-12-31
area: ui
files: crates/piney-rules/src/bundled/protect_gauge.rs, crates/piney-rules/src/hook.rs, crates/piney-game/src/mode/area/screen.rs, crates/piney-fieldui/src/disp.rs, crates/piney-game/src/session/tests/protect_gauge.rs, docs/port/screen.md, docs/port/rules.md
started: 2026-12-31T00:15:00-07:00
took: 31m
---

# 889. A foe's Protect over its life bar

Issue 126 asks for a way to see how much of a foe's Protect is left. The game counts it and shows the
break alone.

## What the game counts

`ccEnemyParam.PP` goes up with each blow that hits, by the attack against the row's `pDefPP` or
`mDefPP`, and at `maxPP` the Protect breaks: `PPCount` is 300, and with each frame of The World one less.
At 0 an enemy is back at half, and so is a boss the first time, later at a quarter of what it had
(`condition_time`). A row with a `maxPP` of -1 has none, and a drained form never fills.

It only fills while `plcol` is not 0, which is once Kite has the bracelet. In the first fields of
Infection a gauge would stand there full and never move, so until then there is none.

## What the rules are told

`Seen`, in the hook `ScreenDrawn`, has two more: `protect`, `{ left, most, broken }` or nothing, and
`distance`, by which the game fades its life bars. `over` is now the point the game's bar really has:
it is held on the screen (`life_bar`, taken out of `enemy_bars`), and near the edge a script's drawing
stood beside the bar. Where the game shows no life bars there is no `over` for a foe either: while a scene
forbids targets, and in the eye view of Japan's first two volumes.

**Protect gauge** is a bundled rule on it, off by default: a bar three high over the life bar, blue for
what is left, and gold and running down while the Protect is broken. It is there when the life bar is, a
menu open or a target asked for too, and fades with it. Its options have it on the target alone and with
numbers.

## Checked

- `a_foes_protect_is_told_through_its_break`, on Infection, Quarantine and Japan's Vol. 1: told whole,
  worn, nothing without the bracelet, then a break by a blow of Kite's, 300 frames of it one by one, and
  back at half.
- `the_gauge_is_all_that_is_new`: the same field with the rule on and off, primitive for primitive. New
  are one box over the life bar, two where the Protect is worn, and off again none.
- Three tests of the rule alone, a picture of four goblins, whole, worn, nearly gone and broken, and six of
  the fight with Tarvos, whose 25,000 go down by the party's blows.

The first version of the test wore the Protect of a goblin the picture did not show: one `put_enemy` of
the first fields' goblin brings one to four. The second had no bar over Tarvos while a skill asked for its
target, which is when it is of use: the rule left out every frame with a menu.

**Still unknown:** nothing.
