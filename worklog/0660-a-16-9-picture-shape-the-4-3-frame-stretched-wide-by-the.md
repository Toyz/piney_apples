---
number: 660
title: A 16:9 picture shape, the 4:3 frame stretched wide by the presenter
date: 2026-12-11
area: ui, test
files: README.md, crates/piney-game/src/lib.rs, crates/piney-game/src/settings/mod.rs, crates/piney-game/src/settings/table.rs, crates/piney-game/src/settings/tests.rs, crates/piney-gs/src/lib.rs, docs/port/launcher.md, docs/README.md
---

# 663. A 16:9 picture shape, the 4:3 frame stretched wide by the presenter

The picture was always presented as 4:3. [[621]]'s settings table made
display choices rows that the launcher, the settings file, the flags and
the console can all share, but the presenter's aspect was still the fixed
`DISPLAY_ASPECT`. This adds a Display row, `aspect_ratio`, with two
choices: `4:3` (the default, as before) and `16:9`.

This is a picture-shape choice, not widescreen rendering. The game still
draws the same 512 x 448 frame and the same camera view. At 16:9 the
presenter stretches that frame wider; nothing is added at the sides. A
true wide view would be a rendering change of its own.

## The change

`piney-gs` now names the two shapes, `DISPLAY_ASPECT_4_3` and
`DISPLAY_ASPECT_16_9`, and `Presenter::present` takes the aspect for the
frame being presented. Its letterbox arithmetic is unchanged otherwise:
the picture is still the largest box of the chosen shape that fits the
surface, with the unused surface left black. The new
`present_wide_fills_a_16_9_surface` covers a 1280 x 720 target filling
exactly, while the older tests keep the 4:3 default.

`piney-game`'s settings table carries the row. `Display` reads it into
`aspect_ratio`, and the frame loop passes that value to the presenter.
The row is live, so the console's `aspect_ratio 0` and `aspect_ratio 1`
change the picture without restarting or reconfiguring the GPU: the next
present reads the value already in the screen configuration. The flags
are `--aspect-ratio 4:3` (also `standard`) and `--aspect-ratio 16:9`
(also `wide`); the file holds the choice number, as the other choice
rows do. Because the row is in the typed table, the launcher's Settings
page gets its two-choice control without launcher-specific code.

The README and `docs/port/launcher.md` now describe the row, the flag
and the console command. `docs/README.md` was regenerated with the docs
tool; that also brought its existing rewind and save-state rows up to
date with those pages' front matter.

## Verification

- `cargo test -p piney-game settings`: 18 passed, 0 failed.
- `cargo test -p piney-gs present`: 5 passed, 0 failed.
- `cargo check --locked -p piney-launcher`: passed.
- `cargo check --locked` for the workspace: passed.
- `py -3 tools/docs.py check`: passed.

The workspace checks had to use a target directory outside Dropbox on
this Windows machine; the linker repeatedly failed to rename its own
temporary files under the project's `target/`, a Dropbox locking
interaction rather than a code error.

**Still unknown:** nothing
