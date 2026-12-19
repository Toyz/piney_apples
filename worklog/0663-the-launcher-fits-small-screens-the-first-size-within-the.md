---
number: 663
title: The launcher fits small screens: the first size within the screen, a tighter column under 900 px
date: 2026-12-19
area: ui, build
files: crates/piney-launcher/src/main.rs, crates/piney-launcher/src/app.rs, crates/piney-launcher/src/app/settings_page.rs
---

# 663. The launcher fits small screens: the first size within the screen, a tighter column under 900 px

The launcher overflowed the Steam Deck's 1280x800 screen (the user's own Deck). Two things caused it, both on the launcher's side.

**The first size never saw the screen on Wayland.** `main.rs` opened the window at 1180x760 clamped by `cx.primary_display()`. Under GPUI 0.2.2 on Wayland `primary_display()` is always None, and `cx.displays()` is empty until the event loop has run, so the clamp never happened. On a 1024x640 nested KWin output the window opened at its full size and ran off the screen. The fix has two parts. `first_size(screen)` is now a function of its own: 1180x760, no wider than 94% of the screen and no taller than 90%, never under `MIN_SIZE` 760x480 (also the window's least size). The screen it is given is the primary display, else the smallest of `displays()`. Where neither is known, `Launcher::fit_display` runs once on the first frame: `window.display(cx)` does name the output by then, and the window is resized to `first_size` of it when it is larger than the screen. A maximised or fullscreen window is left alone. On the 1024x640 output the window now opens at about 962x576.

**The column of pages was taller than 800 px.** At 1280x800 the Settings page's column (six pages, the repo link, the version) and its section links pushed "Logs and help" off the bottom. Under `COMPACT_BELOW` (900 px of viewport height) the column draws tighter: entries py 6 and mb 4 (from 8 and 8), the header's gap 14 (from 32), the top padding 16 (from 24), the repo link 4/4/4 (from 8/12/6), and the Settings section links py 2 and mb 1 (from 4 and 2). The normal layout above 900 px is unchanged.

Checked in a nested `kwin_wayland --virtual` on lavapipe at 1280x800 (Library, Settings and Rules fit, every page's name shown) and at 1024x640 (the first-frame fit). A headless gamescope at 1280x800, which stands in for Game Mode, already fitted, because the window opens fullscreen there. The KWin `--scale 1.5` output only makes a larger screen, not a scaled one, so it says nothing about fractional scale. `the_first_size_fits_the_screen` holds the clamp; all 75 launcher tests pass.

**Still unknown:** whether the reported Steam Deck overflow was Desktop Mode (the first-frame fit) or Game Mode (gamescope, fullscreen, which fitted here already); waiting on the reporter's screenshot
