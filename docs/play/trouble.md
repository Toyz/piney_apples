---
title: When something goes wrong
status: solid
volumes: all
covers: reporting a bug, pad_log recordings, what to try first, what Linux needs
---

# When something goes wrong

What to try first, and how to send a report that can be worked with.

## What to try

- **It will not start, or says no graphics adapter**: update your graphics
  drivers. On Linux, install your card's Vulkan driver (`mesa-vulkan-drivers`
  on Debian and Ubuntu, `vulkan-radeon` or `vulkan-intel` on Arch).
- **It says it cannot write beside itself**: it is in a folder you cannot
  write to. Move it (and the AppImage) to one you can.
- **The file dialog does not open**: the launcher says why. Drop the disc
  images on the window instead. On Linux the dialog is your desktop's
  (the XDG file chooser portal).
- **No sound**: the game plays on your system's default output. Check it
  there, and the Option menu's volumes.
- **A gamepad does nothing**: press a button on it; the game reads the pad
  that last moved. The log (and the bug report's Gamepads section, or the
  console's `pads` command) lists every pad seen when it connects: its
  name, ids and how it is read. Send that with the report.
- **More detail**: `PINEY_LOG=debug` makes the game's log say everything
  (or one part, e.g. `piney_world=debug,warn`).

On Linux the program uses only the system's own libraries, which a desktop
already has: the Vulkan loader and driver, Wayland or X11, `libxkbcommon`,
ALSA (`libasound.so.2`, which PipeWire and PulseAudio provide), udev
(`libudev.so.1`, for gamepads) and the C++ library (`libstdc++.so.6`, which
the graphics drivers need too), on glibc 2.35 or later (Ubuntu 22.04,
Debian 12, Fedora 36, SteamOS 3 and newer). The AppImage holds the program
and nothing else.

## Reporting a bug

![Logs and help: the bug report and the links](../images/launcher/help.png)

On the **Logs and help** page, **Copy bug report** puts what a report needs
on the clipboard: the version, your system and graphics card, your discs'
ids, the save folder and the last lines of the newest log, with your home
folder and user name taken out. **Report on GitHub** opens the bug form in
your browser with the same facts filled in. Nothing is sent by the program itself.
Then say which part, where you were, what you did and what you expected.
The build is also in brackets after "Ported by helba" on the disc menu and
in the console's `version` (a 7-digit commit such as `fc82e63`). A
screenshot helps; a recording helps most:

Open the console (F1 or `` ` ``) and type `pad_log`. The game has been
keeping every frame's pad since power-on, so this writes the whole run so
far and keeps recording. It prints where the file went: `padlogs/` in
`piney-apples-data`, next to a `.card` folder with your .hack saves as they
were at power-on (only the saves: nothing else in your save folder). Play until the bug shows, then type `pad_log stop`. Attach
the log and the `.card` folder (zipped) to the issue. `piney-game --replay
FILE` plays the run back exactly, console commands included.

If the game seems to use a lot of memory, type `memory` in the console: it
says what the game holds (its textures and files, the graphics card's
memory it has taken, and which graphics card and driver it is on). Put
that in the report with what Task Manager or your system monitor shows for
piney-apples, and whether the discs were just built.
