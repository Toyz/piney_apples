---
number: 633
title: Sensitivity for each stick and its keys, and a mouse camera, on the host side with the defaults changing no byte
date: 2026-12-04
area: engine, ui
files: crates/piney-controls/src/tuning.rs, crates/piney-controls/src/mouse.rs, crates/piney-controls/src/read.rs, crates/piney-game/src/settings/tuning.rs, crates/piney-game/src/settings/table.rs, crates/piney-game/src/lib.rs
started: 2026-12-04T19:04:34-07:00
took: 15m
resolves: 631.1
---

# 633. Sensitivity for each stick and its keys, and a mouse camera, on the host side with the defaults changing no byte

The player can now tune the sticks, the stick keys and a new mouse camera. All of it is in piney-controls, on the host side before the game's pad: piney-input and the game's logic are untouched, and the pad log records the `Raw` the game got, so replays stay exact. With every setting at its default the report is byte for byte what it was. Reference: [Sensitivity and the mouse camera](../docs/port/controls.md#sensitivity-and-the-mouse-camera).

## What was added

Nine settings, in the one table, `settings.toml` and the launcher's existing rows (sliders and switches; no new widget):

| setting | section | range | default |
| --- | --- | --- | --- |
| `left_stick_sensitivity`, `right_stick_sensitivity` | Controls | 25% to 200% by 5 | 100% |
| `left_stick_deadzone`, `right_stick_deadzone` | Controls | 0% to 50% by 5 | 0% |
| `mouse_camera`, `mouse_invert_y` | Controls | on, off | off |
| `mouse_sensitivity` | Controls | 10% to 400% by 10 | 100% |
| `key_left_stick_strength`, `key_right_stick_strength` | Keyboard | 10% to 100% by 5 | 100% |

The game reads them at start (`settings::tuning::tuning` and `::mouse`, glue beside `settings::keys`). `read` now takes the mouse camera and a `Tuning`: the pad's sticks go through the tuning (after the guard), the mouse camera's right stick goes over the pad's, and the stick keys go over both, pushed as far as their strength says. A stick's dead zone is a circle that centres what is inside and keeps what is outside unchanged (no rescale); sensitivity scales the push from 128 and clamps. The tuning is applied to the pad's bytes only, so the report without a pad (all zero sticks) is not scaled into something else. The launcher reads the pads without the tuning.

The mouse camera reads raw motion (`DeviceEvent::MouseMotion`) only while it holds the pointer. A frame's push is counts x 4 x sensitivity stick units, clamped. A frame with no motion halves the last push, so the stick settles over a few frames rather than snapping to the centre on frames the mouse sent nothing in: at 60 game frames a second and a mouse reporting at its own rate, snapping made it flicker. The pointer is held (locked, else confined) and hidden only while the camera is on, the window has the focus and neither the console nor the quit prompt is open. `App::hold_pointer` checks that every frame, so focus loss, F1, the backquote and Escape always give it back, and a failed hold is logged and not retried in a loop. Mouse buttons stay unbound: the game uses the left button only for the console's scroll bar, and binding the others would need a second kind of key in the bindings, which was more than trivial.

## Verified

`read::tests::the_defaults_change_no_byte` runs every stick byte (and a second pattern) with no key, a right-stick key and a button key held, with and without a pad, against the earlier composition; `tuning::tests::the_defaults_are_the_identity`, `settings::tuning::tests::the_defaults_change_nothing`. The curves: `sensitivity_scales_then_clamps`, `the_dead_zone`, `keys_part_way`, `tuned_mouse_and_keys`; the mouse: `motion_then_decay` and `off_inverted_and_held`. piney-controls 41 passed (4 by hand), piney-launcher 51, piney-game's settings, fullscreen, padlog and console tests 32. `key_bindings_round_trip` now counts only the Keyboard section's key rows, since the strength rows sit there too. The new rows were shot in a nested KWin (`--virtual --xwayland`), and they use the page's own slider and switch as the reference `docs/images/launcher/settings.png` does:

![Controls: the new stick and mouse rows](0633-sensitivity-for-each-stick-and-its-keys-and-a-mouse-camera/controls-new.png)

![Keyboard: the right stick's keys and their camera speed](0633-sensitivity-for-each-stick-and-its-keys-and-a-mouse-camera/keyboard-strength-right.png)

The Keyboard section [[631]] could not draw, seen now: its key boxes and Clear beside the page's sliders, and a row waiting for a key.

![Keyboard: Right stick up waiting for a key](0633-sensitivity-for-each-stick-and-its-keys-and-a-mouse-camera/keyboard-waiting.png)

**Still unknown:** how the mouse camera's 4 stick units per count at 100% feels in play, and whether holding the pointer behaves on Windows (confined, not locked): a player's to say
