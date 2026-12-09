---
number: 644
title: Fast-forward: while Space or R3 is held (or toggled) the window runs 2, 3 or 4 of the game's frames a picture, or as many as fit in 12 ms, each frame reading the pad, logged and heard as at normal speed, only the last drawn
date: 2026-12-09
area: engine, ui
files: crates/piney-game/src/fast.rs, crates/piney-game/src/fast/tests.rs, crates/piney-game/src/lib.rs, crates/piney-game/src/settings/table.rs, crates/piney-game/src/console.rs, crates/piney-audio/src/lib.rs, crates/piney-audio/tests/pace.rs, crates/piney-controls/src/keyboard/mod.rs, crates/piney-launcher/src/options.rs, crates/piney-launcher/src/app/settings_page.rs, README.md, docs/port/controls.md, docs/port/launcher.md
started: 2026-12-09T15:27:30-07:00
took: 46m
---

# 644. Fast-forward: while Space or R3 is held (or toggled) the window runs 2, 3 or 4 of the game's frames a picture, or as many as fit in 12 ms, each frame reading the pad, logged and heard as at normal speed, only the last drawn

Players asked for emulator conveniences, save states and the like. This is the first: fast-forward, the port's own and not the game's. The game's state stays bit-exact: fast-forward changes how many of the game's frames a redraw runs, never what a frame does.

## The frames

`piney_game::fast` holds it. `Pace::due` turns the time since the last redraw into the frames to run: at normal speed the vertical blanks (59.94 a second) pay for a frame every `frameRate` blanks, at most four, as the window did before (`MAX_CATCH_UP` moved here). At 2x, 3x and 4x the blanks count N times over, at most 4N a redraw; at the cap the debt drops to one frame's worth, so a stall never makes the game run fast afterwards. Max runs one frame and then more until 12 ms of the redraw are gone, and owes nothing: the window stays responsive whatever a frame costs.

Each frame reads the pad, goes into the pad log as its own line, steps the mode and hands on its events (rumble, display offset, every sound event with `Audio::frame`). Only the last frame is drawn, plus a frame the next one samples (`CatchUp`, `Frame::reads_previous`), as catch-up already did.

## The controls

`FastForward::see` reads the key and the button each frame. Hold sets it on while either is down; Toggle flips on a press. The button is taken out of the raw pad before the game or the pad log sees it, so a recording made fast-forwarding has no trace of it and replays the same without it.

The default key is Space, not Tab: Tab has been Start since 636. The default button is R3, because the game never reads L3 or R3 (no part of the port tests either bit) and the chosen one is stripped anyway. On the keyboard R3 is also V, so V fast-forwards too. Four live settings in Controls: `fast_forward_mode` (Hold, Toggle), `fast_forward_speed` (2x, 3x, 4x, Max), `fast_forward_key` (a Kind::Key row, so the page's swap and the taken rule apply), `fast_forward_button` (None, L3, R3). The launcher's page shows them with the existing rows; `Options::change` gives Left/Right and A one path. Fast-forward stands still while the console or the quit prompt is open.

The mark, `>> 3x` (or `>> max`), is an overlay in the top right corner, drawn by the presenter in the game's ASCII font as the console is. It is never part of the game's frame.

![the mark while Space is held](0644-fast-forward-while-space-or-r3-is-held-or-toggled-the/ff-mark.png)

![Settings > Controls](0644-fast-forward-while-space-or-r3-is-held-or-toggled-the/ff-settings.png)

## The sound

The engine renders on the output thread's clock, so `piney_audio::Pace` keeps it in step: at Nx the mixer renders N engine samples for each one it plays. At 2x to 4x each N are averaged and played, so the game's sound plays at that speed and pitch without stalling. Max is silent, its engine paced near the game's measured frame ratio (smoothed, 1 to 8x). No event is dropped. Movies are left alone and run fast like everything else.

## Headless

`--shot ... --fast N` runs the same frames and draws only every Nth plus the pictures asked for. Story 11 for 600 frames at `--fast 1`, 3, 4 and 7 gave byte-identical last pictures.

## Tests

- `fast::tests`: the frames a redraw runs at each speed; hold, toggle and the button taken; the defaults; the sound's pace at each speed.
- `fast_forward_is_the_same_game`: event 3's start in area 14's field, 360 frames at one a redraw, then 2x, 3x, 4x and Max's uneven runs with R3 held at times. Every frame's title, draw list, events and save match, and every picture shown matches the normal run's picture of that frame. A run with the pad let go parts from the normal one at frame 153, so the pad matters. Event 11's town start was dropped for this: its scene plays past frame 2000 whatever the pad does.
- `a_fast_recording_replays_without_it`: 360 frames recorded at 3x and in Max's runs, replayed from the pad log at one a redraw; same frames, same last picture.
- piney-audio `fast_sound_keeps_in_step_with_the_game`.
- The launcher's `fast_forward_by_the_pad`.

The disc tests return early without the tables. With work/: piney-game fast:: 6, settings:: 18, catch_up 1, padlog 3 and console 11 passed; piney-launcher 72, piney-audio and piney-controls 57 passed. With work/ bound empty under bwrap: the launcher's 72 passed, and fast:: passed by returning early.

GPU tests need `__EGL_VENDOR_LIBRARY_FILENAMES=/usr/share/glvnd/egl_vendor.d/50_mesa.json` beside lavapipe's `VK_ICD_FILENAMES`. Without it wgpu took NVIDIA's EGL for its GL backend and failed with "Parent device is lost".

**Still unknown:** what the sound engine costs at 8x on a slow machine. Max paces it at most 8x, so past that a sound that runs on sample time (a voice line, a cutscene's stream) lasts more game frames than at normal speed; the game never reads the sound, so only what is heard after Max differs. Also unknown: whether a held key in a Wayland-native window repeats as it does under X11. In the nested Xwayland, the XTEST key let go by itself after about a second, and the game saw that as a release.
