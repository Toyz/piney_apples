---
number: 665
title: The picture shape's three ways - stretch kept beside the widescreen
date: 2026-12-19
area: ui
files: crates/piney-game/src/settings/table.rs, crates/piney-game/src/settings/mod.rs, crates/piney-game/src/lib.rs
started: 2026-12-19T12:39:18+13:00
took: 3m
---

# 665. The picture shape's three ways - stretch kept beside the widescreen

The widescreen of [[0664]] first went in as what 16:9 meant, the stretch it replaced gone entirely. That was the wrong shape for a setting: the stretched frame is the honest choice for anyone who wants the interface's proportions true over the world's, and a port that keeps the game's own everywhere else should keep both. The Picture shape is now three picks - 4:3, 16:9 stretch, 16:9 wide.

The change is small because [[0664]] did the work. The setting's int gains a third value (2), the display struct a `widescreen` flag beside the aspect float, and the scale applied to the projection is 4:3 over the aspect only when the wide pick is on - anything else exactly 1.0, so both the 4:3 and the stretched 16:9 keep the game's matrix bit for bit. The words on `--aspect-ratio` keep their meaning where they had one: `16:9` is the stretch it always was, `wide` and `widescreen` name the new pick; the setting file's existing 1s read as the stretch, unchanged in behaviour for anyone who had it set.

Verification: the settings tests pin the three picks' labels and cycling, the flag words, and which of them set the widescreen flag, and the suite passes; the matrix arithmetic itself is [[0664]]'s, tested there.

**Still unknown:** nothing new - [[0664]]'s question of how the wider view reads in play stands.
