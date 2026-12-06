---
number: 639
title: Steam Input's virtual pad through XInput holds on a player's Windows
date: 2026-12-06
area: test, engine
files: crates/piney-controls/src/pads/xinput/reader.rs
resolves: 638
started: 2026-12-06T01:14:54-07:00
took: 1m
---

# 639. Steam Input's virtual pad through XInput holds on a player's Windows

The #84 reporter ran the 0.1.8 beta (build 72fc1e3) on Windows with a DualSense on USB and Steam Input on, about five minutes each in the launcher and in Infection: no lost presses, nothing scrolling or repeating by itself, and the quit prompt answered from the pad. Under 0.1.6 and 0.1.7 the same setup lost presses at once and repeated input after about 30 seconds ([[637]], #83).

Their log shows the path of [[638]] taken. `pad xinput 0 connected: slot 0, type 1 (gamepad), subtype 1 (gamepad), flags 0002 (wireless), battery of an unknown kind, full; first state: sticks 899 385 -386 899, triggers 0 0, buttons 0000, packet 11297`, then `gilrs's Xbox-type pads: left to XInput, which has 1 pad(s)`, and gilrs's copy (`28de:11ff`, nil uuid) listed as `(left to XInput)` in the bug report. Steam's virtual pad reports itself wireless with a full battery of unknown kind although the DualSense is on a cable, and its packet number was already 11297 at connect. Its resting sticks (899 of 32767, under 3%) are what the guard and the game's dead zone see; nothing in the run read them as input.

So reading the pad through XInput cures #84 for this setup. Why Windows.Gaming.Input misread Steam's pad is not known, and with the pad no longer read that way, it is no longer a question the port has to answer.

**Still unknown:**
- whether XInputSetState through Steam's virtual pad rumbles the real DualSense (the reporter's run did not say)
- whether a fifth Xbox-type pad, one XInput cannot see, is ever met: it is not read while XInput has a pad
