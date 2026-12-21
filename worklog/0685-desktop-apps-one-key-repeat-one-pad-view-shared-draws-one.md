---
number: 685
title: Desktop apps: one key repeat, one pad view, shared draws, one trace recorder
date: 2026-12-20
area: ui, build, test
files: crates/piney-demo/examples/demo_probe.rs, crates/piney-demo/src/dataload.rs, crates/piney-demo/src/opening.rs, crates/piney-desktop/examples/desktop_probe.rs, crates/piney-desktop/src/app/acces.rs, crates/piney-desktop/src/app/audio.rs, crates/piney-desktop/src/app/data.rs, crates/piney-desktop/src/app/mail.rs, crates/piney-desktop/src/app/mod.rs, crates/piney-desktop/src/app/news.rs, crates/piney-desktop/src/draw/anm.rs, crates/piney-desktop/src/event/name_entry.rs, crates/piney-desktop/src/keys.rs, crates/piney-desktop/src/lib.rs, crates/piney-desktop/src/trace.rs, crates/piney-input/src/lib.rs, crates/piney-input/src/repeat.rs, crates/piney-toppage/src/trace.rs, plans/rust-cleanup.md
started: 2026-12-20T20:37:24-07:00
took: 22m
---

# 685. Desktop apps: one key repeat, one pad view, shared draws, one trace recorder

The key repeat, the pad view, the shared draws and the harness traces of the desktop's apps each had one copy per screen. They are now one each. Behaviour is unchanged: the copies were identical in what they computed, and the differences between them (counter width, which buttons may repeat) are kept as parameters.

## The key repeat

`CurRepeat(key)` had eight copies: the five apps (mail at INF DESKTOP.PRG 0x00409230; the others inline it), the name entry (`CurRepeat`, 0x0041a4e0), and the demo's opening (`MoveCurNut`) and data load (`CurRepeat`, demo 0x00403710). All eight run the same machine. A push moves at once, a release puts `RepeatCount` back to 30 and clears the flag, and a held key counts its repeat frames: at 30 it moves, sets `RepeatCount` to 9 and restarts the count at 2, so after the first move it moves every 7 frames. They differ in two ways:

- the width of the flag and count: `int` in the apps, `short` in the name entry and the demo. The count wraps at that width, which matters when a task's own code leaves it past `RepeatCount` (the news's `WebMove` counts in it too);
- the data load never repeats OK or cancel (they move only when pushed).

`piney_input::repeat::CurRepeat<C>` is generic over the width (`Count`, for `i16` and `i32`), with `step` and `step_except(.., no_repeat)` for the data load. It reads the pad through `Edges`, which `Pad` and the desktop's `Keys` implement. The constants `REPEAT_FIRST`, `REPEAT_NEXT` and `REPEAT_RESTART` are defined once, in place of six copies. The apps' `+= 1` became the game's wrapping add; the result is the same in a release build, and a debug build can no longer panic on overflow. The top page's `ccIsKeyRepeat(key, n)` is a different rule (it counts to `n` and restarts at 0, with no first wait), so `KeyRepeat` stays its own. The test `held_moves_at_30_then_every_7` replaces the name entry's `repeat_waits_then_steps`.

The six private `Keys` structs (the five apps and the name entry: push, unpush, repeat, OK and cancel, and for two the held bits) are one `piney_desktop::keys::Keys`, with `of(pad, save)` and `probe(words, save)` for the probes.

## The shared draws

The five apps each held a `cell` module of `TEX_xddcurs1` cells, all with the same coordinates. They are now one `app::cell`, and the mailer's `CURSOR_BIG` is `CURSOR`. Three draws were repeated:

- `TimeAlphaCurDraw`'s draw (the alpha, the cell, the place, the packet, the send, then back to 128) in mail, news, wallpapers and audio: `app::blink_cursor`. `cursor_alpha` moves beside it from the mailer;
- the scroll bar's packet (the `SCROLL` cell stretched to the bar) in five places: `app::scroll_bar`;
- `SetLength`'s bar length and top (the same `eef` sequence, differing only in the top, the offset and which row counts as the end) in mail, news, wallpapers and audio: `app::bar_extent`.

The data screen's cursor keeps its own draw: it computes its alpha differently (held while the card is busy) and records every packet and send for its trace.

## One trace recorder

Five harness traces each kept a `thread_local!` `RefCell<Option<Vec<T>>>` with their own start, stop, take and push: the desktop's `ccAnm` calls, the data screen, the name entry, the demo's data load and the top page. `piney_desktop::trace::Recorder<T>` is the one type behind them (`start`, `stop`, `take`, `is_on`, and `record`, which builds the entry only while recording). The `ccAnm` trace keeps its scripted forward results beside it. Recorder is not behind the `trace` feature, because the top page uses it without the desktop's feature on.

Checks: clippy on the workspace, and again with the trace features of piney-desktop, piney-demo and piney-toppage; unit tests for piney-input, piney-desktop, piney-demo, piney-toppage and piney-fieldui. Harnesses: test_desktop_rs (INF, MUT), test_desktop_name_rs, test_desktop_data_rs, test_desktop_menu_rs, test_desktop_savemenu_rs, test_desktop_announce_rs and test_fieldui_rs (INF), test_toppage_rs and test_demo_rs (INF, MUT).

**Still unknown:** nothing.
