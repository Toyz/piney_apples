---
number: 676
title: GPUI 0.3, wgpu 31, and the Steam Deck Game Mode scale
date: 2026-12-20
area: build, ui
files: crates/piney-launcher/src/main.rs, crates/piney-launcher/Cargo.toml, crates/piney-gs/src/lib.rs, docs/port/launcher.md
started: 2026-12-20T11:30:49-07:00
took: 13m
---

# 676. GPUI 0.3, wgpu 31, and the Steam Deck Game Mode scale

The launcher moves from GPUI 0.2.2 to 0.3.0, the first release published as
its own crates: `gpui` is the core and `gpui_platform` (features `x11`,
`wayland`) picks the backend, so the app starts with
`gpui_platform::application().run(..)`. GPUI 0.3 renders on Linux through
wgpu 31, so piney-gs, piney-game and piney-viewer move to wgpu 31 with it and
the workspace holds one wgpu (`cargo tree`).

## The API changes met

- `open_window` returns a `Task<Result<WindowHandle>>` and its build closure
  is `'static`; the window opens on the next turn of the loop, so `main.rs`
  spawns a task that quits if it failed.
- `on_window_closed` passes the window id; `window.focus(&handle, cx)`;
  `flex_grow` takes the factor; `uniform_list(..).track_scroll(&handle)`;
  `ScrollHandle::max_offset()` is a `Point` (`.y` used).
- wgpu 31: `TextureDescriptor` has `texture_binding_view_dimension`
  (`None`: inferred, as before) and `TextureFormat::is_srgb` is
  `has_srgb_suffix`, the same definition.

Two notes in [launcher.md](../docs/port/launcher.md) were checked against
0.3.0's source and still hold: Wayland's `primary_display` returns `None`
(gpui_platform_linux `src/linux/wayland/client.rs`), and `PathPromptOptions`
still has no file-type filter.

## #102: the squashed launcher in Game Mode

Selias4's photo of 0.1.14 on the Deck in Game Mode showed the launcher drawn
about twice too large, cut off. GPUI's X11 backend takes its scale from
`Xft.dpi`, then `GPUI_X11_SCALE_FACTOR`, and failing both from RandR's
physical size of the output: round(ppmm x 12 x 25.4 / 96) / 12. The Deck's
1280x800 panel reports about 151x94 mm, which gives 2.25, a logical window
of about 569x356. Desktop Mode sets `Xft.dpi` (scale 1), which is why it was
only Game Mode. Our headless gamescope reports 0 mm, so GPUI fell back to 1
and the earlier Deck checks never saw it.

The launcher (`#![forbid(unsafe_code)]`, so it cannot set an environment
variable in its own process) now, under Game Mode
(`piney_game::settings::game_mode`) with no `GPUI_X11_SCALE_FACTOR` of the
player's, runs itself again with it set to 1 and passes on the exit code
(`one_to_one_under_gamescope`).

Checked in a headless gamescope at 1280x800 on lavapipe: with
`GPUI_X11_SCALE_FACTOR=2.25` the Library page draws exactly as the report's
photo (the volume rows' titles cut, the page column cramped); with nothing set
the launcher re-ran itself (the parent's environment has no scale, the
child's `/proc/<pid>/environ` has `GPUI_X11_SCALE_FACTOR=1` beside
`GAMESCOPE_WAYLAND_DISPLAY=gamescope-0`) and the page fits 1:1.

Checks: clippy clean on the workspace; piney-launcher (75), piney-gs and
piney-viewer tests pass.

**Still unknown:** nothing
