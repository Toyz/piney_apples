---
number: 654
title: Every pad part of the save states and rewind rebindable, no hold button acting alone, the Steam Deck documented
date: 2026-12-11
area: ui, tooling, test
files: crates/piney-controls/src/pad_button.rs, crates/piney-game/src/states.rs, crates/piney-game/src/rewind.rs, crates/piney-game/src/fast.rs, crates/piney-game/src/settings/mod.rs, crates/piney-game/src/settings/table.rs, crates/piney-game/src/settings/values.rs, crates/piney-launcher/src/app/settings_page.rs, crates/piney-launcher/src/nav.rs, crates/piney-launcher/src/options.rs
started: 2026-12-11T01:31:52-07:00
took: 42m
---

# 654. Every pad part of the save states and rewind rebindable, no hold button acting alone, the Steam Deck documented

Every pad part of the save states and the rewind is now a row of the launcher's Controls page that takes any of the pad's buttons, set by pressing it on the pad: the hold button (`state_button`, L3), save (`save_state_button`, R1), load (`load_state_button`, L1), the slot down and up (`state_slot_previous_button`, `state_slot_next_button`, Left and Right) and the rewind (`rewind_button`, L2). Fast-forward's button (`fast_forward_button`, R3) became the same kind of row, so the port's seven pad rows look and work alike. The defaults are what they were, and the files earlier versions wrote load to what they did. The README and controls.md have a Steam Deck part.

## The rows

`settings::Kind::Button` and `Value::Button(Option<PadButton>)`: `piney_controls::PadButton` is one of the pad's sixteen buttons by name (`cross` .. `select`; `piney_controls::button` now reads names through it). A button is written by name, quoted (`save_state_button = "r1"`); the numbers older versions wrote (0 none, 1 L2, 2 R2, 512 L3, 1024 R3, any one bit) still read, and so does the console (`state_button none`, `save_state_button r3`, `rewind_button 2`). The rows stay live.

`states::Config` holds `hold: Option<PadButton>` and `buttons: [Option<PadButton>; 4]`; `rewind::Config::button` and `fast::Config::button` are `Option<PadButton>`. With a hold button, `Controls::see` is as it was with other buttons: the hold button taken out of the pad, the four acting only while it is held, and the whole pad let go meanwhile, so the four can be any of the pad's buttons.

## No hold button

With `state_button` none, the four and the rewind's button act alone: each is taken out of the game's pad for good (`Config::taken`, `rewind::Config::taken`, the rewind's while it is on) and acts on its press; the rest of the pad goes through and is never let go.

That must not take a button the game needs unless the player chose it. The defaults (R1, L1, Left, Right, L2) were chosen to go with the hold button, so with none a row still on its default is none (`Settings::value`, `settings::ALONE`): only a button the player set acts alone. Clearing the hold button changes nothing the game gets; the page then shows the five as Not set, and the notice says to set the ones wanted. A button the game reads, put where it no longer gets it (fast-forward's, the hold button, or one acting alone), is said in the notice.

The old `state_button = 0` turned the pad's states and rewind off. It reads as none, so the four on their defaults are none; a `rewind_button` written as a number goes with it (it only ever worked with the hold button), so L2 or R2 stays the game's (`Settings::read`). A name is written by the new code only, so a number is the old meaning.

## Buttons on two rows

A button put on one of the seven rows swaps with the row that had it, as keys do (`Options::bind`, now for keys and buttons): in a frame two of them would fight, fast-forward's being taken out first. A default whose button the player gave another of them has none, as a key's does. One file changes because of that: `state_button = 1024` with fast-forward left at its default R3. Before, fast-forward took R3 first and the hold button never worked; now the hold button has R3 and fast-forward none. Every other old file is the same.

## The launcher

A button row is the key row's box with Clear beside it. A or a click starts the wait ("Press a button"); the next button pressed on the pad is bound (`nav::Presses`: down now and not at the last poll, or tapped between two, so the A that started the wait is not taken). While it waits every button counts, B too, and the pad does nothing else; the row's line says the button it has (or Escape) keeps it. A key pressed instead says the row wants a button. So a pad alone binds every row; nothing needs a keyboard or mouse.

![The Controls page: the state and rewind rows, the Save state button waiting for a button](0654-every-pad-part-of-the-save-states-and-rewind-rebindable-no/controls-waiting.png)

![The State hold button cleared: the four and the rewind's button on their defaults are Not set](0654-every-pad-part-of-the-save-states-and-rewind-rebindable-no/controls-no-hold.png)

Shot in a nested `kwin_wayland --virtual --xwayland` under `dbus-run-session`, its own home and runtime folder, on lavapipe, keys by xdotool to its Xwayland (Enter on the row is the pad's A, through the same `act`). The rows match the page's others.

## The Steam Deck

The README and controls.md say: the default scheme on the Deck (L3 the left stick pressed in, R1 and L1 the bumpers, L2 the trigger, the D-pad); the back grips are not part of the gamepad Steam gives the game, and Steam Input can map each to a key or a pad button per game. Mapped to F5, F8 and R (the default keys) nothing changes; mapped to pad buttons the hold button is cleared first so the buttons act alone, L3 and R3 being the ones the game never reads. Rebinding with the Deck alone is the page's A and then the button. No Steam menu is named.

## Tests

- `pad_button::tests::names_and_bits`: each button one bit, read back by name, label and bit.
- `states::tests::the_controls_are_the_ports` (the defaults), `rebound_buttons_act` (Select held with Triangle, Square, Up, Down: the actions, the pad let go, the old buttons the game's), `no_hold_button_acts_alone` (the defaults none, the game's pad untouched; R3 and L3 set act alone and are taken, the rest goes through; the console's words and numbers), `old_settings_load_the_same` (no lines; the old numbers; the old none, a numbered rewind button with it; by name it acts alone).
- `states::tests::rebound_controls_replay` (Infection): a run held (Select, Triangle, Square) and one alone (R3, L3) through `Controls::see` as the window reads it, saving at frame 150 and loading at 400 with the pads from 150 again: frames 400 on are frames 150 on, the pad log has the two `state_save 0` / `state_load 0` lines and none of the buttons, and the log replays as the same 600 frames.
- `rewind::tests::the_controls_are_the_ports`: rebound, alone and taken, off (the game keeps it).
- `fast::tests::the_defaults`: the old numbers and names; `a_fast_recording_replays_without_it` and `fast_forward_is_the_same_game` unchanged.
- The launcher: `a_button_bound_by_the_pad` (the A that starts the wait is not taken, the next press is; a tap counts; a key row takes none; the swap with the hold button, written by name), `fast_forward_by_the_pad` (the rows' order, the defaults shown, buttons pressed not stepped), `options::tests::writes_the_games_file` (the button swap).
- `settings::tests` (every row's control, the round trip), `console::tests::tab_completes_the_commands` (the four new commands).

## Checks

clippy at zero (the workspace, all targets, and with `--features trace`), fmt, `cargo deny check`. The workspace suite with work/ and without: 1410 passed, 0 failed, 167 ignored each. `tools/test_fieldui_option_rs.py` (the Option menus, the settings table's own neighbours) on the four volumes: 12 tests OK each. No `PINEY_VOLUME` harness reaches the port's pad controls, the states or the launcher.

**Still unknown:** the button rows bound with a real pad (the shots were driven by keys in a nested session with no pad; the pad's part is tested on its own); the Steam Deck part tried on a Deck
