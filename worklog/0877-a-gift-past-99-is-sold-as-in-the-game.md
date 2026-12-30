---
number: 877
title: A gift past 99 is sold, as in the game
date: 2026-12-29
area: ui, script
files: crates/piney-fieldui/src/menus/talk.rs
started: 2026-12-29T09:48:30-07:00
took: 39m
---

# 877. A gift past 99 is sold, as in the game

A member who carries 98 Health Drinks and is given 99 more takes all of them, keeps 99, and the
other 98 are sold for them on the spot, or are lost in a field. The port had begun to hand Kite the
rest back. The sweep before 0.1.19 found it, in `test_gift_full` of `test_fieldui_talk_rs`.

It came with the limits of [[853]]. Whoever is given something is asked how much room they have, so
that what a mod's limit keeps out stays with Kite. Where no mod has said anything the answer was the
room up to the game's own 99, and the gift stopped there. But the game does not ask that before a
gift. It adds them all and then sees to what is past 99.

`member_room` now tells the two apart: a rule's limit keeps the rest with Kite, the game's own keeps
nothing back. The other places that ask for room were read for the same slip. Shops, Elf's Haven,
chests and trades have none, as the game looks at its 99 there itself.

The fault is in 0.1.19-beta.1 and in no release. `no_more_is_given_than_they_may_carry` has the
game's own case beside the mod's now, and `test_fieldui_talk_rs` is at 0 on all eight discs,
unchanged.

**Still unknown:** nothing.
