---
number: 638
title: Xbox-type pads on Windows read through our own XInput reader: Steam Input's virtual pad through gilrs's Windows.Gaming.Input lost presses and repeated others
date: 2026-12-05
area: engine, test
files: crates/piney-controls/src/pads/xinput/mod.rs, crates/piney-controls/src/pads/xinput/reader.rs, crates/piney-controls/src/pads/xinput/win32.rs, crates/piney-controls/src/pads/mod.rs, crates/piney-controls/src/pads/merge.rs, crates/piney-controls/src/pads/merge/tests.rs, crates/piney-controls/src/rumble.rs, crates/piney-controls/src/lib.rs, crates/piney-controls/Cargo.toml, crates/piney-game/src/lib.rs, docs/port/controls.md, README.md
started: 2026-12-05T18:26:39-07:00
took: 13m
---

# 638. Xbox-type pads on Windows read through our own XInput reader: Steam Input's virtual pad through gilrs's Windows.Gaming.Input lost presses and repeated others

Issue #84 (after #83): on Windows with Steam Input on, Steam hides the real DualSense and the game read Steam's virtual Xbox 360 pad (28de:11ff, nil uuid, "Xbox 360 Controller for Windows") through gilrs 0.11.2, whose Windows backend is Windows.Gaming.Input (gilrs-core 0.6.8). Presses were sometimes lost, and after about 30 s a direction or button was pressed and released over and over with nothing touched. With Steam Input off the DualSense goes through our HID reader and all is well; DS4Windows' virtual pad (ViGEm) was fine through gilrs too.

## What gilrs does there

Read in gilrs-core's `platform/windows_wgi/gamepad.rs`: one thread lists the RawGameControllers every 8 ms, keys a pair of readings per controller by its NonRoamableId, and sends events only when a reading's timestamp differs from the last one. A stale timestamp would lose presses; two controllers with one id would swap readings and flip-flop. Neither can be confirmed without Steam on Windows, so the fix does not depend on which it is: those pads are no longer read through Windows.Gaming.Input at all.

The same file settles how to tell them: `uuid` is `Uuid::nil()` exactly when `Gamepad::FromGameController` takes the controller (Windows's Xbox-type `Gamepad`), every other controller an SDL-style uuid from its vendor and product. So `gilrs_line`'s nil-uuid test was the right one; it is now `left_to_xinput`. (Also seen there: gilrs 0.11.2's `mapping_source()` never returns `None`.)

## The reader

`pads::xinput`, built like the HID path:

- `reader`: a thread (`pads-xinput`) asks `XInputGetState` for a connected slot every 3 ms and the empty slots once a second; any error is no pad. Every slot is asked once before `Reader::spawn` returns, so the first poll knows the pads. A state is taken when its packet number or its contents change (so a driver that forgets to count still reads). It keeps the newest reading and the buttons pressed since the last look. The OS calls sit behind a small `Api` trait, so the schedule and the taps are tested on Linux with fake slots.
- `Decoder`: pure. XInput's buttons where a DualShock 2 has them (A Cross, B Circle, X Square, Y Triangle), D-pad as buttons, sticks `v / 32767` clamped to -1 (y up as XInput has it; 0 is byte 128), triggers 0..1 of 255 and L2/R2 with gilrs's 0.75/0.65 hysteresis so the pad reads as it did through gilrs.
- `win32`: xinput1_4 through windows-sys 0.61.2 (`Win32_UI_Input_XboxController`, already in Cargo.lock). The crate's `forbid(unsafe_code)` became `deny`, allowed in this one module (as piney-eemu's python.rs does); each block has its SAFETY note, and a const block holds our copies of Microsoft's constants to windows-sys's.
- Each pad's connect line: `pad xinput N connected: slot S, type 1 (gamepad), subtype 1 (gamepad), flags ... , wired | <kind> battery, <level>, no vendor or product id (XInput gives none); first state: ...`, a disconnect line, and a line in `describe()` (the console's `pads`, the bug report).

XInput's documented calls give no vendor or product id. The undocumented ordinal that does was not used: nothing documents its layout, and the merge does not need ids for these pads.

## The merge

`PadKey::XInput(id)`, ids None, known. Without ids an XInput pad is never a twin, so DS4Windows (the real DualSense on HID, its virtual Xbox pad on XInput) is two pads that move together, as it was when gilrs's copy (045e:028e) was no twin of the Sony pad either (`an_xinput_copy_is_no_twin`). The guard learns an XInput pad's rests from its first state (`a_steam_pad_on_xinput`).

One pad, one way: while the XInput reader has a pad, gilrs's nil-uuid pads are left out of the merge (listed as `(left to XInput)`, given no rumble); with XInput seeing none, gilrs reads them again, so a Gamepad XInput cannot see is not lost when it is the only one. Each change is a log note. Not twinning them instead was deliberate: a stand-by twin takes over when it moves and its partner does not, which is exactly what #84's phantom presses would do.

## Rumble

`Rumble` is now an enum behind a struct: gilrs's effects, or an XInput slot driven by `XInputSetState` at `xinput::vibration`'s speeds (large motor `large * 257` on the left, small 0 or 65535 on the right: the same as gilrs's gain over u16::MAX), stopped on drop. `Pads::rumble()` picks the read pad if it is XInput's, else gilrs's first force-feedback pad not left to XInput, else the first XInput pad; piney-game calls it in place of `gilrs_mut()` (removed).

## Checked

`cargo test -p piney-controls` (57 pass; new: `every_button_where_a_dualshock_2_has_it`, `sticks_y_up_on_the_ps2s_bytes`, `the_triggers_thresholds` (xinput), `vibration_as_gilrs_gave_it`, `capabilities_and_battery_described`, `empty_slots_asked_seldom`, `a_press_between_looks_is_kept`, `a_change_without_a_new_packet`, `unplugged_and_plugged_in_again`, `an_xinput_copy_is_no_twin`, `a_steam_pad_on_xinput`, `xbox_type_pads_are_left_to_xinput`); clippy clean on Linux and on x86_64-pc-windows-gnu (all targets); `cargo check` of piney-game and piney-launcher for the Windows target. The Windows test binary, linked with mingw, passes all 57 under Wine, and `pads_here` there starts the XInput reader and finds every slot empty (no pad attached to Wine).

**Still unknown:** Whether Steam Input's virtual pad (28de:11ff) read through XInput is free of #84's lost and repeated presses, and what its dwPacketNumber does, only a Windows player with Steam Input on can tell; the reader has run only under Wine with no pad and on test slots. Which part of Windows.Gaming.Input or Steam caused #84 stays unconfirmed. A Windows.Gaming.Input Gamepad that XInput cannot see (a fifth Xbox-type pad) is not read while XInput has another pad. Whether XInputSetState rumbles Steam's virtual pad on the real DualSense is a player's to say.
