---
title: Controls, picture and sound
status: solid
volumes: all
covers: the keys and pads, fast-forward, save states, rewind, the console, and the settings for picture and sound
---

# Controls, picture and sound

Everything the keyboard, a gamepad and the Settings page change while you play.

## In the game

| PS2 pad | keyboard | gamepad |
| --- | --- | --- |
| D-pad | arrow keys | D-pad |
| Cross / Circle | Enter / X | south / east button |
| Square / Triangle | A / S | west / north button |
| L1 / R1 | Q / W | shoulders |
| L2 / R2 | 1 / 2 | triggers |
| L3 / R3 | C / V | stick clicks |
| Start / Select | Tab / Backspace | Options / Create (or Start / Back) |
| left stick | (none) | left stick |
| right stick (camera) | I / J / K / L | right stick |
| fast-forward (not the game's) | Space (held) | R3 (held) |
| save / load a state (not the game's) | F5 / F8 | L3 held, R1 / L1 |
| state slot before / after | F6 / F7 | L3 held, Left / Right |
| rewind (not the game's) | R (held) | L3 held, L2 |

The last four rows' keys and buttons can all be changed (below).

## Changing the keys

Keys can be changed on the launcher's **Settings** page, **Keyboard**:
every button and both sticks' four directions, each with its key and a
**Clear**; choose a row (A, Enter or a click) and press the key to put
there. A key already in use moves over, and the other button takes the
old key. **Reset to defaults** puts the table above back. Keys go by
what is printed on them, so on a French keyboard Square is the key marked
A. Escape, F1, F11 and `` ` `` stay the game's own. Mouse buttons are not
bound. Enter is Cross (confirm) and Tab is Start; earlier versions had Z
on Cross and Enter on Start, and Z is now free. Keys you set yourself are
kept, and a default on the same key as one of yours gives way to it.

## Sensitivity and the mouse

**Settings**, **Controls** has each stick's sensitivity
(the left stick all the way is Kite running, part-way walking, so less
sensitivity is a slower top speed) and dead zone (for a stick that drifts
at rest), and **Keyboard** how far the left stick's keys push it (less
than 100% walks) and how fast the right stick's keys turn the camera.
**Mouse camera** (off by default) turns the camera with the mouse, with
its own sensitivity and an invert option; the pointer is held and hidden
while the game has the window, and let go for the console, the quit
prompt (Escape) or another window. **Invert camera Y** turns the right
stick's up and down round, with a switch for the third person and one for
the eye view (L2). The mouse turns with it, and its own invert option turns
it back. At their defaults these change nothing.

## Fast-forward

Hold Space, or press the right stick in and hold it, and
the game runs 3 times as fast (`>> 3x` in the corner) for grinding,
walking and long talks. It is the game as it always plays, only more of
its frames for each one shown: nothing about how it plays changes, and a
pad log made while fast-forwarding replays the same at normal speed. The
sound comes at that speed. **Settings**, **Controls** sets it to toggle
(a press turns it on, the next off), the speed (2x, 3x, 4x, or Max, as
fast as your computer goes, silent), the key and the pad button (R3 by
default; the game never uses the stick clicks, and loses any other button
you choose). It waits while the console or the quit prompt is open.

## Save states

F5 (or L3 held and R1) keeps the whole running game,
any moment, battle and cutscene included, in the slot chosen; F8 (L3
held and L1) puts it back, and play goes on exactly as it would have.
F6 and F7 (L3 held and Left or Right) choose the slot, 0 to 9. They are
not the game's saves: each volume has its own ten, kept as files in the
port's folder (`states/`), so they are there the next time you play; a
state from another version of the port or another build of the data is
refused, saying why. **Settings**, **Controls** changes the keys and
every pad button: the hold button (L3) and the four it works with, each
set by pressing it on the pad (A on the row, then the button; a button
already used by another of these rows swaps with it). With no hold
button, the save, load and slot buttons you set work on their own, and
the game no longer gets those buttons; ones left at their defaults are
not used then, so clearing the hold button takes nothing from the game.

## Rewind

Hold R (or L3 and L2 on the pad) and the game runs backward
through the last minute of play, `<< 2x` in the corner, faster the
longer it is held, silent. Let go and it plays on from the picture
shown, exactly as loading a state there would. **Settings**, **Controls**
turns it off, sets how far back it goes and how much memory it may use
(256 MB by default; a minute of play takes about 15 to 30 MB, a movie
much more), and changes the key and the button (held with the state hold
button, or on its own when there is none).

## Fullscreen

F11 or Alt+Enter switches the game between a window and
the whole screen (borderless, on the screen the window is on). The picture
keeps the PS2's 4:3 shape, with black bars at the sides of a wide screen,
and the mouse pointer is hidden. piney remembers the choice, and the
window's size, for next time; **Settings**, **Fullscreen** sets it too. In
the Steam Deck's Game Mode the game starts fullscreen. Escape still asks
to quit and does not leave fullscreen. For one run only, `--fullscreen`
or `--windowed` (Launch Options on Steam, after `--start N --`) overrides
the setting without changing it.

## Gamepads

Any gamepad that [gilrs](https://gitlab.com/gilrs-project/gilrs) knows
works (an Xbox pad, and the Steam Deck's controls, which Steam presents as
a gamepad), with its buttons where a DualShock 2 has them. A DualSense or
DualShock 4 is also read directly, by USB or Bluetooth, without Steam or
DS4Windows. On Windows an Xbox pad, and the virtual one Steam Input or
DS4Windows makes, is read directly through XInput. Pads can be plugged in before or after starting. With more
than one connected, the one that last moved is read; a pad Steam or
DS4Windows makes as a copy of another moves with it and is not counted
twice, and a stick or trigger that rests off centre is read from where it
rests, so it does not hold a direction by itself.

## Quitting, and the console

Escape or the window's close button asks to
quit, with the game, its picture and its sound, stopped while it asks;
F1 or `` ` `` opens the console (`help` lists its commands; `items TEXT`
finds the ids `item CAT ID [N]` takes, by name; `gate A B C` warps to
three keywords' area; `fly` lets you fly through the place you are in and
`solids` shows its floors and walls, [docs/port/eye.md](../port/eye.md);
`piney-apples --toolset` is the same in a window with the mouse, for making
mods, [docs/port/toolset.md](../port/toolset.md)). Its
history scrolls with Page Up / Page Down, the mouse wheel or its scroll
bar; Tab completes a command and its arguments.

## The picture and the sound

![Settings: its sections listed under it in the column, each row a switch, choices or a slider](../images/launcher/settings.png)

On a console the game softens the picture for an interlaced TV, mixing each
line with the one above. The port shows it sharp, as PCSX2 does by default;
**Settings**, **TV softening** shows it as the console did. The picture's
other settings (the renderer, render scale, picture shape, HUD size, minimap
size, draw distance, smooth far textures, textures and models of mods, sharper
textures, vsync, the frame rate cap, smooth motion), the sound quality and
the sounds of mods are on the Settings page too. The console changes all but the renderer, for the run only:
`deflicker on`, `render_scale N` (1
to 8), `picture_shape wide` (or `stretched`, `4:3`), `vsync off`,
`fps_cap N` (0 for none), `smooth_motion on` (pictures on the PS2's even beat
of 59.94 a second, none added in between yet), `hud_scale N` (0.5 to 1), `minimap_scale N` (0.5
to 1, a share of the HUD size), `minimap_alone on` (its size is its own and no
share of the HUD's), `draw_distance N` (1 to 3, only what is drawn: the
game is the same) and `fullscreen on`; `settings` lists them all as the run
has them. The game itself runs at its own rate whatever these are. A render
scale past the window's own size smooths the picture's edges, and
`smooth_far_textures on` calms the shimmer of far floors and walls.
`mod_textures off` shows the game's own textures where a mod has others,
`mod_models off` its own models, and
`enlarge_textures 2x` (or `4x`) draws the game's own and its text larger, their
edges kept clean. `sound modern` plays the same music, effects and voices with the treble
the PS2's sound chip takes off, and turns the loudest passages down where the
chip cuts them off; `sound classic` is the PS2's. `mod_sounds off` plays the
game's own music and voices where a mod has others. `voice_volume N` and
`ambience_volume N` (0 to 256) are for the voices and for the wind, rain and
other sounds of a place, which the game's own Sound page has no volumes for.
