---
title: On the Steam Deck
status: solid
volumes: all
covers: the AppImage on the Steam Deck: Desktop Mode, Game Mode, Find discs, --start, the grips
---

# On the Steam Deck

From the download to Game Mode, and what the back grips can do.

## Setting it up

1. In **Desktop Mode**, download `piney-apples-VERSION-x86_64.AppImage`
   from the Releases page into a folder of its own, such as
   `~/Games/piney-apples`.
2. Copy your disc images to `~/Downloads`, `~/Games` or an SD card, or add
   them from anywhere with **Add discs** (the normal file dialog).
3. Right-click the AppImage, Properties, Permissions, tick **Is
   executable**. Run it once and add your discs; the game builds by
   itself. The launcher's window opens to fit the Deck's screen.
4. In Steam, **Add a Non-Steam Game**, browse to the AppImage and add it.
   It now starts from Game Mode, where the launcher and the game fill the
   screen and work with the Deck's own controls.

In Game Mode the system's file dialogs cannot be used with the controls,
so **Add discs** becomes **Find discs**: it lists the .hack discs it finds
beside the AppImage, in `~/Downloads`, `~/Games` and your home folder, and
on SD cards and USB drives, and A adds one. If it finds none, copy them
there in Desktop Mode. The save folder can only be changed in Desktop Mode.

## Straight into a part

To skip the launcher and start a part straight away, give the AppImage
(or `piney-apples`) the launch option `--start N`, with N from 1
(Infection) to 4 (Quarantine), or `infection-jp`, `mutation-jp`,
`outbreak-jp` or `quarantine-jp` for the Japanese volumes. In Steam: the game's
Properties, Launch Options, `--start 1`. It plays as that row's Play does and
ends when the game ends.

![Find discs in Game Mode](../images/launcher/deck-find-discs.png)

## Save states, rewind and fast-forward on the Deck

By default: hold the left stick pressed in (L3) and press R1 to save a
state, L1 to load it, Left or Right on the D-pad to choose the slot, or
hold L2 to rewind; hold the right stick pressed in (R3) to fast-forward.

The back grips (L4, R4, L5, R5) are not part of the gamepad Steam gives
the game, so the game cannot see them, but Steam Input can map each one
to a keyboard key or a gamepad button for this game, in its controller
settings in Steam. The easiest setup maps them to keys: **F5** (save),
**F8** (load) and **R** (rewind, held), and the fourth to F6 or F7 (the
slot) or Space (fast-forward). Those keys are the defaults and act on
their own, so nothing else needs changing. To map grips to gamepad
buttons instead, first clear **State hold button** on the Controls page
(the save, load, slot and rewind buttons then act on their own), then
set those rows to the buttons the grips give; L3 and R3 are the only
ones the game never uses.

Every button can be changed with the Deck's own controls: in the
launcher's **Settings**, **Controls**, press A on a button row and then
the button to put there (the one it already has keeps it); move right
to **Clear** to take it off. See [Controls](controls.md) and
[docs/port/controls.md](../port/controls.md#the-steam-deck).
