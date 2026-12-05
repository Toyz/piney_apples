---
number: 630
title: Gamepads as one source: our own HID reading of Sony's pads, merged with gilrs, a guard against resting and frozen axes, and every pad logged at connect (issue 83)
date: 2026-12-04
area: engine, test
files: crates/piney-pads/src/lib.rs, crates/piney-pads/src/hid/descriptor.rs, crates/piney-pads/src/hid/layout.rs, crates/piney-pads/src/hid/reader.rs, crates/piney-pads/src/reading.rs, crates/piney-pads/src/guard.rs, crates/piney-pads/src/merge.rs, crates/piney-pads/src/sony.rs, crates/piney-game/src/input.rs, crates/piney-launcher/src/nav.rs
started: 2026-12-04T16:12:44-07:00
took: 55m
---

# 630. Gamepads as one source: our own HID reading of Sony's pads, merged with gilrs, a guard against resting and frozen axes, and every pad logged at connect (issue 83)

Issue 83's player (Windows, a DualSense) saw no pad without Steam Input or DS4Windows, and through Steam Input saw input arrive late or not at all and then the launcher's lists scroll by themselves until restarted. Their game log listed two gilrs pads with "No mapping found" and nothing else: the game never logged which pads it saw. The gamepads now go through one new crate, `piney-pads`, for the launcher and the game: gilrs as before, plus our own HID reading of Sony's pads, merged, each through a guard, every pad logged at connect. Reference: [the pads page](../docs/port/pads.md).

## Why the DualSense was not seen

gilrs-core 0.6.8 on Windows reads Windows.Gaming.Input only. A WGI `Gamepad` (an Xbox-type pad: XInput, or Steam's and DS4Windows' virtual pads) gets a nil uuid, so no database mapping, so "No mapping found": the log's two warnings, 0.5 s apart, fit two Xbox-type pads, most likely Steam's virtual ones. A DualSense would come through WGI as a `RawGameController` with the SDL-style uuid `030000004c050000e60c000000000000`, which the bundled database's Windows "PS5 Controller" line maps; even unmapped, gilrs's WGI codes follow DInput's order, which is the DualSense's. So had WGI listed it, it would have worked. Either WGI did not list it to us, or gilrs's WGI thread died: it calls `RawGamepadReading::new(controller).unwrap()` and `GetCurrentReading().unwrap()`, and a panic there freezes every gilrs pad with its last state held. That also fits "input stops, then the list scrolls forever": a frozen state with a direction in it, which the launcher's repeater repeats. The old reading also switched the active pad on any axis event past 0.5, so a virtual pad and the real one could take turns. Which of the two it was the log could not say; the connect lines below will.

## The HID path

hidapi 2.6.7 (MIT; its Windows backend builds under mingw here, `cargo check --target x86_64-pc-windows-gnu`) lists, opens and reads, and hands over the report descriptor. Everything after that is ours: `hid::descriptor` parses the descriptor per USB HID 1.11 (short items, globals with push and pop, locals with ranges and extended usages, input mains, report ids, signed ranges, unsigned short maxima), `hid::layout` takes the first Joystick or Game Pad report with X and Y and numbers its axes in usage order, hats and buttons as a gamecontrollerdb line counts them, and `reading::Decoder` applies the model's verbatim Windows line from gilrs's bundled database (the only Sony knowledge: ids and which button is which, `sony::MODELS`, five products). Values are scaled as gilrs scales them (`axis_value`, `btn_value`, the triggers' 0.75/0.65 hysteresis, Y negated), so a pad read either way gives the PS2 the same bytes: `reading::tests::gilrs_scale` and `a_report_as_the_ps2_reads_it` hold it, 128 of 0..255 reading +1/128 and byte 129 as the gilrs path on Linux does. The pad is never sent anything: only the descriptor's report is read (USB report 1, Bluetooth's default report 1), and a pad sending 200 reports of another id is logged as switched by another program. Each pad's thread keeps only the newest reading and the buttons pressed since the last look, so nothing queues behind a slow frame. The device list is looked at every second (hot plug before and after start); a pad that will not open is retried after 10 s. Hand-built descriptors test the parser (`hid::layout::tests`), and the 13 HID devices on this machine with readable descriptors all parse (`every_descriptor_here_parses`, ignored, by hand).

## The guard and the merge

`guard::Guard`: an axis's rest is its first reported value. Near the centre it reads as it is (the bytes unchanged); at an end (|v| >= 0.9) it reads as its travel from there, near the centre (0.25) as it is, and after 1 s near the centre it is a centred axis. A first design read every value relative to the rest, which made a stick whose first report was a push pull the other way once let go; `an_end_rest_that_was_a_push` holds the fix. Buttons down at first sight wait for a release. gilrs's 0 for an axis without an event counts as unreported.

`merge::Merge`: twins (same vendor and product on both paths) are one pad, read through gilrs when its mapping is known, else HID; the stand-by takes over only when its input is not followed by the twin within 100 ms. Among pads, the active one stays read; another takes over at once when the active pad is at rest and was before the move, otherwise only when the active one has not changed within 100 ms of it, and never with a move older than 500 ms. A first version let a pad lagging behind the active one take over as the active one went to rest; the at-rest-before condition fixed it. Tests with fake sources: `a_virtual_pad_mirroring_a_real_one`, `a_frozen_pad_gives_way`, `unplugged_while_held`, `twins_read_once`, `a_silent_twin_is_replaced`, `an_unmapped_twin_gives_way_to_hid`, `a_resting_trigger_at_minus_one`.

The launcher's repeater replaces its held list every feed, so nothing sticks once the input reads neutral; a pad unplugged while held drops out of the merge with its input. The launcher now also counts a button pressed and let go between two 20 ms reads (gilrs's ButtonPressed events and the HID taps), where reading the state alone lost it.

## The log

Each pad's connect line goes to the game's and the launcher's log at INFO: gilrs's name, OS name, ids, uuid (on Windows a nil one is marked "an Xbox-type pad to Windows"), mapping source, power and its axes now; HID's product, maker, ids, bus, path, descriptor length, report id and length, axes, hats, buttons and mapping, then its first report's rest values. What the guard learns and which pad is read are logged too. The console's new `pads` command, the game log's header and the launcher bug report's Gamepads section list every pad the same way, the read one marked. `pads_here` (ignored) prints them by hand; on this machine now it says "no gamepads": the DualSense plugged in has no driver bound (the running kernel 7.3.3 has no modules installed; only 7.3.7's are) and its descriptor reads 0 bytes, so it was left alone.

Rumble still goes through gilrs only. Tests: piney-pads 29 passed (3 ignored, by hand), piney-launcher 51, piney-game's input, settings, padlog, fullscreen and console tests pass; two piney-game session tests fail here on wgpu's GL fallback ("textureLoad from depth textures is not supported in GLSL"), as Vulkan is down on this boot, not from this change.

**Still unknown:**
- whether Windows.Gaming.Input lists a DualSense to gilrs at all without Steam or DS4Windows, or gilrs's WGI thread panicked for the reporter: a Windows log's "pad gilrs N connected:" lines (and their "an Xbox-type pad to Windows" mark) say which
- whether a real DualSense's and DualShock 4's descriptors lay out as the database lines expect, over USB and Bluetooth: the "pad hid N connected:" line and `both_paths_agree` (0 differing) say
- whether Steam holding a Bluetooth pad in its own mode leaves Windows' HID stack giving report 1: the "switched it into another mode" note says
