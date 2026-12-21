---
number: 687
title: Voice and disc timing: session options, not process-wide OnceLocks
date: 2026-12-20
area: engine, audio, build
files: crates/piney-desktop/src/save.rs, crates/piney-game/src/extra/dvd.rs, crates/piney-game/src/extra/states/tests.rs, crates/piney-game/src/host/stream.rs, crates/piney-game/src/lib.rs, crates/piney-game/src/mode/area.rs, crates/piney-game/src/mode/desktop.rs, crates/piney-game/src/mode/mod.rs, crates/piney-game/src/mode/toppage.rs, crates/piney-game/src/session.rs, crates/piney-game/src/session/loading.rs, crates/piney-game/src/session/settings.rs, crates/piney-game/src/session/state.rs, crates/piney-game/src/session/tests/area15.rs, crates/piney-game/src/session/tests/mod.rs, crates/piney-game/src/settings/tests.rs, plans/rust-cleanup.md
started: 2026-12-20T21:29:15-07:00
took: 26m
---

# 687. Voice and disc timing: session options, not process-wide OnceLocks

Two run options lived in process-wide `OnceLock`s that the first caller set for good: `--voice en|jp` (`mode::VOICE_ENGLISH`) and `--dvd SPEED` (`extra::dvd::DVD`, issue #81). Both are now values the run hands its session, `session::SessionOptions { dvd, voice }`, built once in `main` from the settings under the flags and kept in the launcher's `Options`, so a disc booted from the launcher gets them too. `make_mode` gives them to every session it builds (`Session::with_options`: the title's, `world`/`field`/`dungeon`'s and `story`'s). The direct `desktop` mode, which has no session, puts the voice into its save state itself.

## Where the voice is read

The voice language is read in six places: the desktop's and the area's `ccEvVoiceRequest`, the area's skill words, a game area's start, and every stream the stream player starts. All of them read a save state. So the override now travels the way the rules' switches already did. `SaveState` has a `voice: Option<bool>` beside `rules` (not the game's; `serde(default)`, so older states load). The session's per-frame `configure_rules`, now `configure_states`, puts both into every state the stage holds and into the carry. `mode::voice_english(save, voice)` and `voice_options(state)` read it. The one stream started from a bare save, the title's intro (from the demo's own copy of the save), takes the session's value as an argument. The top page gained `state_mut` for this, and the desktop's `rules_mut` went, replaced by its `save_state_mut`.

Behaviour is unchanged: the override still beats the save's Voiceover option, and the save itself is never written with it. The new test `the_voice_flag_reaches_the_save_states` sets English on a session, sets the save's own byte to Japanese, and checks that the title's state and the carry both hold the override and that the voice options say English. A run with the assertion flipped fails, so the test does run. The dvd timing is checked by area 15's existing loading-hold test, which now sets `options.dvd`.

Checks: clippy on the workspace; unit tests for piney-desktop and piney-game; test_sound_rs on INF and MUT, test_world_rs on INF.

**Still unknown:** nothing.
