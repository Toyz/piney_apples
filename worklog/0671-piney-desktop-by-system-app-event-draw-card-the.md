---
number: 671
title: piney-desktop by system: app, event, draw, card; the applications as one App trait
date: 2026-12-19
area: script, ui, build, test
files: crates/piney-desktop/src/app/mod.rs, crates/piney-desktop/src/lib.rs
started: 2026-12-19T15:26:40-07:00
took: 32m
---

# 671. piney-desktop by system: app, event, draw, card; the applications as one App trait

piney-desktop's `src/` root went from 29 files and two folders to six files and four folders, one per system. The five applications behind the icon ring are now one trait, so lib.rs names an icon's application in one place instead of three `match icon` blocks. This is piney-desktop's part of the clean-up's module-tree item, after [[669]] and [[670]].

## The tree

`git mv`, so every file keeps its history:

| folder | what | modules |
| --- | --- | --- |
| `app/` | the icons' applications | `mail` (`MailList_control`), `news` (`Web_control`), `acces` (`Acces_control`), `audio` (`Audio_control`), `data` (`SaveData_control`), and the `App` trait |
| `event/` | what the event engine opens | `dtmenu` (with its `save`), `message`, `name_entry`, `setup`, `staffroll` |
| `draw/` | the drawing | `anm`, `frames`, `sprite`, `kanji`, `layers`, `view`, `camera`, `fade`, `noiz`, `shadow` (with its three), `statics`, `soft` |
| `card/` | the memory card | `mod.rs` (was card.rs: the `MemoryCard` seam), `savesys` (`ccSaveSys`) |

The root keeps `desktop` (`Desktop_control`), `content`, `assets`, `save` (the event engine's seam), `eef` and `lib`. No module changed its name, so the rewrite of `crate::` and `piney_desktop::` paths, brace groups included, was mechanical (177 files across the workspace, docs and tools). piney-demo's own `card` module is untouched: only `piney_desktop::` paths were rewritten outside the crate. lib.rs, the crate root, had named its children bare (`fade::draw`, `staffroll::StaffRoll`, `pub use statics::{..}`); it now imports `draw::{fade, kanji, statics}` and `event::{dtmenu, staffroll}`. The shadow and dtmenu folders moved whole, so their `super::` paths still point inside themselves.

## The application table

`app::App` is what `ChooseMode` does with an application:

- `enter`: the mode's set-up, with the open sound where the game asks for it.
- `main`: one pass, returning `Pass::Open` or `Pass::Close` for the game's -1.
- `draw_back`: the mode's own `DrawBack`, drawn before the desktop's page.
- `draw_over`: the same drawn after the page instead (the Accessory's).
- `page`: `Page::Mailer` for the mailer's `DrawMailerBack`, else `Page::Titled { closing }` (the news passes its `closing()`).
- `close`: after the close sound.

Each application's quirks now live in its own impl. Data pushes `EnableReset(false)` and the open sound before its `enter`, and on `close` pushes `EnableReset(true)` and ends its request. The mailer's set-up takes the views. The Accessory draws over the page. The impls call the inherent methods by full path (`Mailer::main(self, ..)`), which the probes still use. `Desktop::app(icon, ctx)` returns the application and the `MailCtx` together: one borrow of the application's field beside the context's fields. It returns None for The World, whose fade stays in `enter`'s else branch. The unported-page fallback (cancel closes) is the None arm of `mode_frame`.

Order kept: every request, sound and draw comes in the same order as before. One thing moved: `ctl.draw_flg`'s reset now runs after the application's set-up instead of before it for four of the five. No application can see `ctl`, since `MailCtx` holds the save, requests, views, fonts and frame counters, so the reset reads and writes the same as it did. In `mode_frame`, `save.cancel()` is now read before the application is borrowed. It is a pure read, and the fallback is the only reader.

## Checks

- `cargo clippy --workspace --all-targets` is clean.
- `cargo doc` on piney-desktop and its users has no broken link to a moved path; the few it lists were there before.
- `cargo test -p piney-desktop -p piney-demo`: 6 + 9 + 56 + 1 + 17 + 2 pass.
- On all four volumes, all OK: tools/test_desktop_rs.py (20 tests), test_desktop_data_rs (6), test_desktop_menu_rs (5), test_desktop_name_rs (3), test_desktop_savemenu_rs (2), test_shadow_rs (3), test_staffroll_rs (1) and test_demo_rs (19; Infection skips one). test_desktop_rs and test_desktop_data_rs drive the applications' loops through the new table. test_stream_rs only writes fixtures when run bare. Its camera check is piney-desktop's tests/camera.rs, among the cargo tests above.

**Still unknown:** nothing
