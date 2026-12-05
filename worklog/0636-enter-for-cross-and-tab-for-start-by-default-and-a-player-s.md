---
number: 636
title: Enter for Cross and Tab for Start by default, and a player's own key wins over a default on it
date: 2026-12-04
area: ui
files: crates/piney-controls/src/keyboard/bindings.rs, crates/piney-game/src/settings/mod.rs, crates/piney-game/src/settings/keys.rs, README.md, docs/port/controls.md, docs/port/launcher.md
started: 2026-12-04T20:49:10-07:00
took: 11m
---

# 636. Enter for Cross and Tab for Start by default, and a player's own key wins over a default on it

The user wants Enter to confirm. Cross, the PS2's confirm, now defaults to Enter and Start to Tab. Reference: [the keyboard](../docs/port/controls.md#the-keyboard).

## What changed

`Bindings::DEFAULT`: Cross is Enter (it was Z) and Start is Tab (it was Enter). Everything else stays: arrows, X A S, Q W 1 2, C V, Backspace, I K J L. A button holds one key (`Bindings` keeps an `Option<Keycap>` per button), so Cross cannot keep Z beside Enter without giving bindings a list per button. That was not done for this, so Z is now unbound by default. The settings table takes its Keyboard rows' defaults from `Bindings::DEFAULT` (`key()` in table.rs), so the launcher's rows and their Reset follow without edits.

Tab was checked before it was taken:

- **The game window:** only the console reads Tab (completion), and only while it is open; the window then returns before the pad's keyboard sees a key. F11, Alt+Enter, F1, the backquote and Escape are handled before the pad, so Alt+Enter still switches fullscreen and never reaches Cross (`fullscreen::tests::alt_enter_is_not_cross`, renamed from `_start`).
- **The launcher:** `nav.rs` reads arrows, Enter or Space, Escape or Backspace, Page Up and Down. Tab is not among them, and Tab can be bound on the Keyboard rows like any named key.
- **Alt+Tab** moves the focus to another window, which already releases every held key.

## Players' own keys

A player's `key_*` line is read as before. A default could now land on a key a player had given another row: someone who bound Start to Enter by hand, or by a swap, would have Enter on Start and on Cross's new default. `Settings::value` therefore gives a Keyboard row at its default no key when another row was given that key. The player's line wins, the default gives way, and the launcher shows that row as Not set, so the page and the game agree.

## Tests

`keyboard::tests::the_default_keys` (Enter is Cross, Tab is Start, Z is nothing), `bindings::tests::from_fn_and_key_agree`, `settings::keys::tests::a_players_own_key_stays_theirs` (the defaults by key, then `key_start = "enter"` and `key_select = "tab"`: Enter is Start, Tab is Select, Cross has none), `settings::tests::key_bindings_round_trip` (its reset back to Enter), `options::tests::writes_the_games_file` (its swap now takes Enter from Cross), and `read::tests::the_defaults_change_no_byte`, which holds Enter where it held Z as the button key held. piney-controls 45 passed, the launcher 55, piney-game's settings, fullscreen, padlog and console tests 33. The option and desktop-menu harnesses pass on all four volumes, 12/12 and 5/5 each, after this commit and [[635]].

**Still unknown:**
- nothing
