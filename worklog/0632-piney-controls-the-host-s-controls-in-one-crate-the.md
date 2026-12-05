---
number: 632
title: piney-controls: the host's controls in one crate, the keyboard and the rumble moved out of piney-game beside the pads
date: 2026-12-04
area: build, engine
files: crates/piney-controls/src/lib.rs, crates/piney-controls/src/keyboard/bindings.rs, crates/piney-controls/src/keyboard/mod.rs, crates/piney-controls/src/read.rs, crates/piney-game/src/settings/keys.rs, crates/piney-game/src/settings/table.rs
started: 2026-12-04T18:39:49-07:00
took: 24m
---

# 632. piney-controls: the host's controls in one crate, the keyboard and the rumble moved out of piney-game beside the pads

The host's controls are now one crate, `piney-controls`, in place of the pads-only `piney-pads` of [[630]]: the gamepads, the keyboard, the two read as one report, scripted button names and the rumble. piney-game keeps only its glue (the Keyboard rows of the settings table, and the calls). The code moved; nothing it does changed. Reference: [the controls page](../docs/port/controls.md).

```
crates/piney-controls/src/
  lib.rs                re-exports Pads, Keyboard, Bindings, Keycap, read, button, Rumble
  read.rs               read() and button(), from piney-game's input.rs
  rumble.rs             Rumble, from piney-game's input.rs (its hand test with it)
  pads/                 piney-pads's modules as they were: mod.rs (its lib.rs), guard, hid/, mapping, merge, raw, reading, sony
  keyboard/mod.rs       Keyboard, from piney-game's input.rs
  keyboard/keycaps.rs   Keycap and Named, piney-game's settings/keys.rs
  keyboard/events.rs    keycap(), named(), us_keycap(): winit's events, from input.rs
  keyboard/bindings.rs  Bindings (same fields), Bound, Dir
```

`piney-input` stays as it was: the game's port of `ccPad` with no dependencies, used by ten game crates, so none of them pulls in gilrs, hidapi or winit; piney-controls depends on it. piney-game drops its own gilrs dependency (the rumble's was its last use) and depends on piney-controls; the launcher takes `Keycap`, `Keyboard`, `Pads` and `read` from piney-controls rather than through piney-game.

One shape had to change for the move, not what it does. `Bindings::of(&Settings)` cannot live in a crate below the settings, so the bindings are built from a function, `Bindings::from_fn(|bound| key)`, and piney-game's new `settings::keys` holds the one table pairing each Keyboard setting with its target (`KEYS`: `Key::KeyCross` with `Bound::Button(Buttons::CROSS)`, and so on) and `bindings(&Settings)`. The defaults are written once, in piney-controls (`Bindings::DEFAULT`, a const); the settings table's Keyboard rows take theirs from it through `keys::bound`, a const lookup, where before each row repeated its key. `the_defaults_are_the_keyboards` holds the file's defaults equal to `Bindings::DEFAULT`, and `from_fn_and_key_agree` the builder and the lookup.

Checks after the move: piney-controls 33 passed (4 ignored, by hand: `pads_here`, `both_paths_agree`, `every_descriptor_here_parses`, `rumble_on_the_pad`), piney-launcher 51, piney-game's fullscreen, padlog, settings (with `settings::keys`) and console tests 30; `test_fieldui_option_rs` (12 tests) and `test_desktop_menu_rs` (5) OK on Infection, Mutation, Outbreak and Quarantine; clippy `-D warnings` on the three crates for Linux and for `x86_64-pc-windows-gnu`; `cargo deny check licenses advisories` ok.

After a reboot put Vulkan back, the two piney-game session tests [[630]] saw fail on wgpu's GL fallback pass: `idle_town::an_idle_town_draws_no_more_as_time_goes_on` and `side_events::the_tutorial_statue_s_glow_ends`. So that failure was the machine's, as [[630]] said.

**Still unknown:** nothing
