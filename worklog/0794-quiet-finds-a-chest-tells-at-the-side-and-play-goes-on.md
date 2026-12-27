---
number: 794
title: Quiet finds: a chest tells at the side, and play goes on
date: 2026-12-26
area: ui, engine
files: crates/piney-rules/src/hook.rs, crates/piney-rules/src/action.rs, crates/piney-rules/src/bundled/quiet_finds.rs, crates/piney-fieldui/src/notes.rs, crates/piney-fieldui/src/menus/getitem.rs, crates/piney-desktop/src/draw/kanji/written.rs, crates/piney-mods/src/actions.rs
started: 2026-12-26T16:04:24-07:00
took: 25m
---

# 794. Quiet finds: a chest tells at the side, and play goes on

Asked for in #87, as Fragment has it: a chest or a pickup that says what it held
without stopping play. The rule **Quiet finds** (`quiet_finds`, off by default)
does it. The item goes in at once, with the sound the window makes, and a line on
the right of the screen names it for four seconds, with its icon. A Data Drain's
items are told so too, and by an option what a scene gives.

## One window for all of them

Every item the field gives goes through `GetItemMenu` (menu 29), whichever menu
found it, so the hook has one point: `ItemShown`, before the item goes in. It
tells the item, where it came from and whether there is room for it. Its action,
`NoWindow`, leaves the window out. Where the bag is full, or holds 99 of the
item, the action is left undone, since the game has a question to ask or a refusal
to tell.

The stop is not that window's. Each menu that ends in 29 puts the other tasks to
sleep itself, before it draws its item (22 frames after a lid is touched, 16 after
a jar breaks). While a rule listens to `ItemShown` they leave that to 29, which
stops everything if no rule has the window left out. With no rule on, all is as
it was.

## A line at the side is an action of its own

`Note` is taken at every hook, and carried out by the book like a mail: an item,
with its icon, its name and how many, or a text. So a mod may write one wherever
it likes (`note`, `note_item`), and Quiet finds is only the two actions together.
The lines are in the chat balloon's window without its tail, below the map and
the bracelet's gauge, at most five. Under a menu, or while the world stands
still, they wait.

An item's name takes the colour `ItemNamed` gives it, as in the menus' lists. With
Upgrade hints on, a find that is better than what the party wears is green at
once. The games have no rarity to colour by.

## Two faults found on the way

- The journal said "from Data Drain" of what a Zeit statue and the Spring of Myst
  give, as both hand it out through the drain's page (67). They have sources of
  their own now (`TimeStatue`, `Spring`). On Japan's Vol. 1 a Gott statue's item
  was told as the story's: that disc goes from the statue straight to 29.
- The port's own words in ASCII are boxes on a Japanese disc, whose font has the
  keyboard's letters in full width alone. Mods' texts were written in full width
  since [[787]]; that is now a function of the font's crate
  (`kanji::written::own_words`), which the notes use.

## Checked

`session::tests::quiet_finds` walks Kite to a chest on four discs, two of them
Japanese, and presses the button. With the rule not one frame stands still, no
window comes up, the bag has one more of the item, and the line names it and is
gone a while later. Without the rule the window waits, and with a full bag it does
in either case. The pictures were looked at on both of a kind.

**Still unknown:** whether four seconds is long enough to read a line in a fight, which only play will tell
