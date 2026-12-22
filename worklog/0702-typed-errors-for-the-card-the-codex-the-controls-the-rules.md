---
number: 702
title: Typed errors for the card, the codex, the controls, the rules and the sound
date: 2026-12-21
area: build, save, audio, ui
files: crates/piney-desktop/src/card/error.rs, crates/piney-desktop/src/card/mod.rs, crates/piney-codex/src/error.rs, crates/piney-controls/src/error.rs, crates/piney-rules/src/error.rs, crates/piney-audio/src/output.rs
started: 2026-12-21T18:44:03-07:00
took: 19m
---

# 702. Typed errors for the card, the codex, the controls, the rules and the sound

Every library crate now fails with a type of its own or piney-data's, but for
`keyed`, whose errors pass through serde, which keeps only text.

| type | says |
| --- | --- |
| `piney_desktop::card::CardError` | what an import or a slot edit on the card ran into: the file, the slot, the part |
| `piney_codex::CodexError` | the disc, its events or its tables |
| `piney_controls::ControlError` | HID, a reader's thread, a pad left alone, the pointer |
| `piney_rules::RuleError` | a `rule` line or a rule refused |
| `piney_audio::output::OutputError`, `OtherVolume` | no device or one that will not do; a state of another volume's sound |

fieldui's `new_game_save` and `read_tutorial` and the world's `ride_create`
use `piney_data::Error`. The programs (game, gen, build, launcher, viewer)
keep text: they turn the type into it where they show it.

The messages are the ones they were, the launcher's import and save pages
showing them as they are, but for a file inside a PCSX2 card image that does
not read, which now names the image too.

Two of the card's tests looked for words in the message and now match the
kind and the slot.

## Checks

Clippy is clean over the workspace, and piney-controls also checks for
Windows, where its XInput reader is built. The tests of desktop, launcher,
codex, controls, rules, audio, fieldui and world pass, piney-game's extras,
settings, rules, ride and mode tests (104; 11 ignored ones not run), and three
harnesses on four volumes (12 runs): the save menu, the data page and the
ride.

**Still unknown:** nothing.
