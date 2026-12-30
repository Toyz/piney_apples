---
number: 886
title: Two pull requests: the rewind borrows its frame, the paced clock
date: 2026-12-30
area: ui, render
files: crates/piney-game/src/lib.rs, crates/piney-game/src/extra/frame_cap.rs, crates/piney-game/src/settings/table.rs
started: 2026-12-30T13:00:35-07:00
took: 4h 30m
---

# 886. Two pull requests: the rewind borrows its frame, the paced clock

MisterCletus had offered both on pull request 121 as pieces of their own, and sent them so.

**123, the rewind's frame.** `keep_rewind_state` was given a clone of the frame's drawing commands every
tick, and used it only when a state was due. It borrows `undrawn.latest()` now, at the place that needs
it. On `main` as their own commit, `905bce6b`.

**124, an even beat.** The game's step is a field of 59.94 Hz, and a picture was shown when its step was
done: early by a quick one, late by a slow one. With **Smooth motion** on (`smooth_motion`, off as it
comes) each picture is given a place on a clock of 16,683,351 ns and the program sleeps up to it before
it presents (`MotionClock` in `extra/frame_cap.rs`). A lower cap on the frame rate goes before it.

It makes no pictures in between, so The World still moves at 30 a second and the setting says so.

## Measured

In a window on a desktop of its own, drawn by the CPU driver, 20 seconds each:

| | Off | On |
|---|---|---|
| the desktop, pictures a second | 59.50 | 59.90 |
| how far their distances spread | 4.0 ms | 0.5 ms |
| pictures over 25 ms after the last | 17 | 1 |
| The World, steps a second | 29.90 | 29.93 |

With the cap at 30 as well The World makes 29.91 steps. So the game's speed is the same, and the beat is
the evener one.

One thing is another: under Wayland a window nobody sees is asked for no pictures. With the setting off
the game stands still until it is seen again; with it on it goes on, at full speed and with no jump when
it comes back. [launcher.md](../docs/port/launcher.md) has it.

**Still unknown:** how even The World's beat is on a real graphics card. The CPU driver draws it at
about 22 pictures a second, too few to tell.
