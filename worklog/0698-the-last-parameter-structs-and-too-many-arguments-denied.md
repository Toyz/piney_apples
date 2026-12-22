---
number: 698
title: The last parameter structs, and too_many_arguments denied
date: 2026-12-21
area: build, ui, render
files: Cargo.toml, crates/piney-fieldui/src/spr.rs, crates/piney-fieldui/src/window.rs, crates/piney-gs/src/convert.rs, crates/piney-gs/src/shadow.rs, crates/piney-desktop/src/draw/anm.rs, crates/piney-audio/src/stream.rs
started: 2026-12-21T16:29:02-07:00
took: 56m
---

# 698. The last parameter structs, and too_many_arguments denied

The last 36 `#[allow(clippy::too_many_arguments)]` are gone, of the 152 the
clean-up started with. `Cargo.toml` no longer lowers the lint to a warning, so
it is denied with the rest of `clippy::all`, at clippy's own limit of seven
arguments. Behaviour is unchanged.

| crate | struct | replaces |
| --- | --- | --- |
| piney-gs | `convert::MmatInput` | what `mmat` draws a model's mmats with (11 of its 13) |
| piney-gs | `shadow::Gpu`, `Target`, `Step` | the shadow pass's device and frame; one step's pipeline |
| piney-fieldui | `spr::Grid` | `ccMenuWindow::SetType`'s seven numbers, 46 calls |
| piney-fieldui | `window::SelectBox` | `DispSelectCursol`, 32 calls |
| piney-fieldui | `panel::FacePanel`, `talk::SpcItem`, `option::PadRange` | `FacePanelDisp`, `AddSpcItem`, `SelectXY` |
| piney-desktop | `anm::TextRun`, `DrawHow`, `soft::Fragment`, a `Line` each in the data and name entry screens | `ccKanji::Disp`, a model's draw, a pixel |
| piney-stream | `Source`, `draw::ModelAt` | a stream's extra files; a scene's model |
| piney-audio | `stream::StreamCue`, `hsyn::Hit` | `ccSndStreamCtrl`; a note on one sample |
| piney-event | `exec::At` | event, block and level |
| piney-mpeg | `Block` | a square of a plane |

`Grid::cells` draws cells at their own size, which most calls spelled twice,
and `drawn` gives another. The item icons' grid, written out in eight places,
is `Grid::ITEM_ICONS`; the attributes' is `Grid::ATTR_ICONS`.
`Ctx::disp` was a copy of `disp_count` and now calls it with a count of -1.
The name entry screen's lines come from one closure a kind, and the trade
menu's three offers from one `offered`.

Nine allows stood on functions already within the limit (`draw_rect`,
`frame_box`, `StreamPlayer::event` and six in the battle probes); they were only
removed.

## Checks

`cargo clippy --workspace --all-targets` is clean with the lint denied. The
tests of the nine library crates pass (gs on lavapipe), and piney-game's
rewind, stream and name entry tests (18; 2 ignored ones not run).

22 harnesses pass on all four volumes (88 runs): fieldui, its option,
personal, shop, talk and trade pages, desktop, its data, menu, name and
savemenu pages, staffroll, sound, event_vm, demo, and battle's flow,
party_ai, chat, innis, kyvia, magus and gorre. The boss ones run nothing on
a volume without the boss (10 of the 88). `test_stream_rs.py` is not a
harness of this kind: run bare it prints its help, and what it compares is
in piney-stream's and piney-audio's tests, over the fixtures it writes.

**Still unknown:** nothing. The rest of plans/rust-cleanup.md's section 3 is
the two other `RefCell<&mut ..>`, then section 4.
