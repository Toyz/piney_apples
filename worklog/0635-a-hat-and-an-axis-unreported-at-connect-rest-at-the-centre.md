---
number: 635
title: A hat, and an axis unreported at connect, rest at the centre: the guard learnt a DualSense's first D-pad press through gilrs as the hat's rest
date: 2026-12-04
area: engine
files: crates/piney-controls/src/pads/guard.rs, crates/piney-controls/src/pads/mod.rs, crates/piney-controls/src/pads/reading.rs, crates/piney-controls/src/pads/merge/tests.rs, docs/port/controls.md
started: 2026-12-04T20:39:29-07:00
took: 10m
---

# 635. A hat, and an axis unreported at connect, rest at the centre: the guard learnt a DualSense's first D-pad press through gilrs as the hat's rest

A user's game log (DualSense on USB, the 9296edf build) showed the guard learning a D-pad press as the D-pad's rest:

```
03:32:17 pad gilrs 0: hat x rests at -1.000: read from there
03:32:19 pad hid 0: read in place of its twin gilrs 0, which did not follow its input
03:32:20 pad gilrs 0: hat y rests at +1.000: read from there
03:32:21 pad gilrs 0: hat x has sat at the centre: read as centred
03:32:26 pad gilrs 0: hat y has sat at the centre: read as centred
```

## Cause

The guard took an axis's rest from the first value its pad ever reported for it. gilrs has no value for an axis until the axis's first event; commit 7099c90's `both_paths_agree` fix ran into the same thing. `Pads` reports such an axis as None (unless gilrs holds a non-zero value without an event), so through gilrs every axis of a pad at rest is unreported at connect. The first value that arrives is the player's first move. For the hat that was a D-pad press at -1 or +1, at an end (|v| >= 0.9), so the guard learnt it as a rest. It then read the D-pad from there: the press and every press after it read as nothing until the hat had sat at the centre for a second. HID's reading of the same pad followed the press, so the merge saw gilrs's twin not follow its input and handed the pad to HID.

## The fix

In `guard.rs`, for every path:

- A rest is learnt only at connect, meaning the guard's first sight of the pad: a gilrs pad when it is listed, a HID pad with its first report. An axis unreported then rests at the centre, and a value first seen later is a move, read as it is. The guard's `Rest::Unknown` is gone, so nothing can be learnt after connect.
- A hat's axes (`Axis::is_hat`) always rest at the centre, whatever they hold at connect. A hat is switches and cannot drift; one held at connect is a press.
- A HID pad joins the merge only with its first report (`Pads::poll`). Before, it joined as an all-unreported reading, which under the new rule would have made every axis centred and dropped the stuck-at-end check for HID.
- Sticks and triggers that report a value at connect keep the stuck-at-end check: `a_trigger_resting_at_minus_one` and `an_end_rest_that_was_a_push` are unchanged and pass.

The cost: a stale stick that a gilrs pad reports at an end only after connect is now read as a push. Through gilrs that value carries the same information as a press, so nothing at connect can tell them apart. The HID path and gilrs's held values still catch it at connect.

## Tests

`guard::tests::a_hat_first_reported_by_a_press` replays the log's sequence: nothing reported at connect, hat x -1 two seconds later read as -1 at once, centre, hat y +1, then both, with nothing learnt. Also `a_hat_never_rests_at_an_end` and `a_stick_first_reported_after_connect`. `merge::tests::a_first_dpad_press_keeps_the_twin` has gilrs (no axis until the press) and HID (all axes from the start) press together: gilrs stays the pad read, reads the press, and there is no take-over or learnt note. All four fail against the old guard and pass now. piney-controls 45 passed (4 by hand), launcher 55. The fix was not tried on the DualSense here: the hardware checks are the coordinator's.

**Still unknown:**
- the run on the DualSense with this build: a D-pad press first thing after connect, through gilrs, with no take-over line in the log
