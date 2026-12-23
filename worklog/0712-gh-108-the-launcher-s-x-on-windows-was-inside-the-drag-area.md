---
number: 712
title: GH 108: the launcher's X on Windows was inside the drag area
date: 2026-12-22
area: tooling, ui
files: crates/piney-launcher/src/frame.rs, crates/piney-launcher/tests/title_bar.rs, .github/workflows/launcher.yml
took: 1h 10m
---

# 712. GH 108: the launcher's X on Windows was inside the drag area

Issue #108: on Windows the launcher closes only when its X is right clicked.
The launcher's bar has been wrong there since `aaee3375` (0.1.3 to 0.1.15),
and not only the X.

## The X

GPUI (0.3.0) tells Windows which part of a title bar the pointer is on
(`WM_NCHITTEST`) from the areas the bar names (`window_control_area`). It
walks them in the order they were painted and answers with the first one under
the pointer. A parent is painted before its children, and the three buttons
were children of the bar, which was the drag area. So the answer on the X was
"the caption", never "the close button".

A left press on the caption starts Windows' own window move, which keeps the
button's release for itself. The X had seen the press and waited for a release
that never came. GPUI's click handler does not look at which button was
released, so the next right click's release finished the left click, and the
window closed.

`aaee3375` had fixed the same symptom on Wayland by letting a press on the
buttons through the bar's handler. Before it the bar's handler took the press,
which kept Windows from starting the move.

## The rest of the bar

- On Windows the bar could not be dragged or double clicked. Its handler
  took each press and called `start_window_move` or `titlebar_double_click`,
  which GPUI leaves empty on Windows.
- On Linux a double click did nothing: `titlebar_double_click` does its work
  on macOS only.
- On Linux a right click opened no window menu. `on_click` stopped receiving
  right clicks in GPUI 0.3; they go to `on_aux_click`.

## The fix

The drag area is now a sibling of the buttons (`frame.rs`, `drag_area`). On
Windows the bar has no handlers of ours (`SYSTEM_WORKS_BAR`): Windows moves
and maximises the window, GPUI presses the buttons, and the close arrives as
the window's own, which already asks first while a build runs. Elsewhere the
double click is `zoom_window` (macOS keeps its system setting) and the right
click is an aux click.

Making the buttons `occlude` what is behind them would also have given Windows
the right answer. It was not used because the bar's handler would still have
taken the drag.

## What shows it

`crates/piney-launcher/tests/title_bar.rs` opens the launcher on Windows and
works the bar with the mouse: a drag, a double click each way, and the three
buttons. CI runs it on `windows-2022`. On the bar as it was it fails at the
drag; on the new one it passes. A throwaway run of the reported clicks on the
old bar gave: left click on the X, still open after 8 s; then a right click,
closed.

On Linux the same steps were worked by a script in a nested KWin
(X11, the CPU's own drawing): the drag moved the window by what the pointer
moved, a double click maximised it and the next put it back where it was, a
right click opened KWin's window menu, and minimise, maximise and close each
did their work with the left button. macOS was not tried.

The time taken leaves out the wait for 0.1.16's sweep, 416 runs of the
harnesses with none failed, which had to end before this could land.

**Still unknown:** nothing.
