---
number: 796
title: Quick slots: items and skills on a shoulder button and a face button together
date: 2026-12-26
area: ui, engine, test
files: crates/piney-input/src/chord.rs, crates/piney-rules/src/bundled/quick_slots.rs, crates/piney-rules/src/hook.rs, crates/piney-fieldui/src/menus/quick.rs, crates/piney-fieldui/src/notes.rs, crates/piney-game/src/mode/area/chords.rs, crates/piney-game/src/session/tests/quick_slots.rs, crates/piney-mods/src/actions.rs
started: 2026-12-26T16:46:55-07:00
took: 30m
---

# 796. Quick slots: items and skills on a shoulder button and a face button together

Quick slots, the last piece of issue #87: an item or a skill on a face button with
a shoulder button held, sixteen in all, as the reporter remembers them from
Fragment. Nothing of Fragment was read for it. The rule itself is a table of
sixteen places; what is new are two hooks and four actions any rule or mod can use.

## The hooks

- `Chord`: a face button pushed while a shoulder is down, in play (where PERSONAL
  could be opened) or over a row of the Items or the Skills page, which the view
  names. A rule may use an item (`UseItem`), a skill (`UseSkill`), with no
  question for the target (`Unasked`), or only take the buttons (`Taken`). When
  none of them is asked for, both buttons are the game's: a free slot takes
  nothing away.
- `ButtonHeld`: a shoulder held for more than 10 frames. `Offer` says at the side
  what a face button would do.

So the rule fills a slot and uses it with the same two buttons, and has no menu of
its own.

## What a shoulder button already does

All four have work in the field: L1 and R1 turn the camera (or zoom), L2 changes
its type, R2 or L1 resets it, by the scheme; on the pages all four turn them. What
is done while a button is down goes on as ever. What is done at the push would come
before any chord, so while a rule listens it waits until the button is let go, and
is left out after a chord or a hold (`piney_input::chord::Chords`). With no rule
listening the pad is not touched.

## The use

`menus::quick` asks for the Items or the Skills page without its window and gives
way on its first frame, as an item used on arrival does since [[772]]. The page's
own tests are asked (`item::refused` and `skill::refused`, lifted out of the two
handlers, which call them now), then TARGET opens, or the use is made at once. A
refusal is the game's own help, told at the side and not in a window. The page's
list is put back as it was, so the player finds the cursor where they left it.

## Checked

`session::tests::quick_slots`: slots filled and used in a field on Infection,
Outbreak, Japan's Infection and Mutation, and Quarantine's Japanese disc, by OK and
Cancel in TARGET, unasked until the last is gone, a cure with and without SP, a
spell at the goblin aimed at in the first fight, and the game's buttons beside a
free slot. `test_fieldui_rs` and `test_fieldui_personal_rs` pass on Infection,
Quarantine, and the Japanese Infection and Outbreak with the two handlers' tests
moved. The slots were looked at in pictures on two discs, over a page and in play.

**Still unknown:** whether a third of a second is the right line between a tap and a hold on a real pad, which only play will tell
