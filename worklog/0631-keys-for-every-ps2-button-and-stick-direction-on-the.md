---
number: 631
title: Keys for every PS2 button and stick direction, on the launcher's Settings page and in settings.toml, matched by what is printed on them (issue 83)
date: 2026-12-04
area: ui
files: crates/piney-controls/src/keyboard/keycaps.rs, crates/piney-controls/src/keyboard/bindings.rs, crates/piney-controls/src/keyboard/events.rs, crates/piney-controls/src/keyboard/mod.rs, crates/piney-game/src/settings/keys.rs, crates/piney-game/src/settings/table.rs, crates/piney-launcher/src/app/settings_page.rs, crates/piney-launcher/src/options.rs, crates/piney-launcher/src/app.rs
---

# 631. Keys for every PS2 button and stick direction, on the launcher's Settings page and in settings.toml, matched by what is printed on them (issue 83)

The same player asked to change the keys. Every PS2 button and each of both sticks' four directions now has a key in a new Keyboard section of the one settings table (`settings::table::TABLE`, 24 rows `key_up` to `key_right_stick_right`), kept in `settings.toml` like the rest, shown on the launcher's Settings page and read by the game at start (`settings::keys::bindings`, into piney-controls' `Bindings`). The defaults are the old fixed keys (arrows, Z X A S, Q W 1 2, C V, Enter, Backspace, I K J L), the left stick unbound. Reference: the launcher page's [Settings](../docs/port/launcher.md#settings) and [the keyboard](../docs/port/controls.md#the-keyboard).

## Which key is which

A key is a `Keycap`: a letter, a digit, one of ten marks, or one of 16 named keys (Space to Delete, Shift and Ctrl). The file writes GPUI's name for it (`z`, `enter`) with marks as words (`minus`). The game matches a key by what is printed on it: winit's `key_without_modifiers` first, the US place of its physical key when that gives nothing. The launcher captures GPUI's `key`, which is the same logical key, so a player on AZERTY who presses the key marked Z binds `z` and the game sees that key. Before this the game matched physical places, so its Z was AZERTY's W. Held keys are kept by physical key with the key they were bound as, so a release always lets go of what its press held, even if the layout changes in between. Escape (quit), F1 and `` ` `` (the console) and F11 (fullscreen) are refused. A stick direction on a key pushes that stick all the way, over the pad's. The mouse has nothing to bind: the game uses it only for the console's scroll bar.

## The page

The Keyboard section uses the page's own pieces: each row is `row`, with a key box the stepper's size and border (`line_strong`, 30 px high, text 14) and Settings' `small_button` Clear beside it, the two being the row's focus places as the Saves row's buttons are. A or a click on the box waits for a key, shown as "Press a key" in the accent colour with the box's border in the accent too; the next key binds, Shift or Ctrl alone through GPUI's modifiers-changed event; Escape, the pad's B, a click on another control or another page stops waiting; a key that cannot be bound says why in the notice and keeps waiting. A key already on another row swaps with it (`Options::bind`, both lines written at once) and the notice says "Z was on Cross: Cross now has X." The section's Reset to defaults works as every section's.

Tests: `settings::tests::key_bindings_round_trip` (names, `none`, a bad name), `the_file_round_trips` with the key rows, piney-controls' `keyboard::keycaps::tests::names_round_trip` and `keyboard::tests::the_default_keys`, `settings::keys::tests::keys_from_the_settings` and `the_defaults_are_the_keyboards`, `options::tests::writes_the_games_file` (a swap, a clear). The page was not seen drawn: GPUI could not start a Vulkan device on this boot (NVIDIA's library and kernel module disagree until a reboot) and a software Vulkan was not used, so the screenshots are left for the next boot (`scratch/pads/outer.sh`, a nested KWin). The clock ran over this and [[630]] together; it is recorded there.

**Still unknown:**
- how the Keyboard section draws, normal and waiting for a key, beside the Library and the other sections: `scratch/pads/outer.sh` shots on a boot with a working Vulkan driver
- whether AltGr on a Windows layout (sent as Ctrl and Alt) binds Ctrl when pressed while a row waits
