---
number: 832
title: The frame rate cap is what it says
date: 2026-12-27
area: ui, render
files: crates/piney-game/src/extra/frame_cap.rs, crates/piney-game/src/lib.rs
started: 2026-12-27T18:10:33-07:00
took: 54m
---

# 832. The frame rate cap is what it says

The frame rate cap showed fewer pictures than it was set to: the time it waits was counted from when a picture had been drawn and shown, so each took its own time and the cap's. With 120 set, a machine that needs 2 ms for a picture shows one every 8.33 + 2 ms, 97 a second. That is the number in a report on issue 94 (a Radeon RX 7800 XT at 19 % and a processor at 8.8 W, 10.33 ms a frame): nothing there was too slow. With 60 set and vsync on a 60 Hz display a picture could miss every other refresh.

[[crates/piney-game/src/extra/frame_cap.rs#FrameCap]] has the pictures begin on a beat. The next is due a beat after the time this one was for, not after when it came, so waking late does not add up; one more than a beat late begins a new beat and nothing is made up for.

## Measured

Infection's desktop in a compositor of its own, on the processor's graphics driver, which needs some 18 ms for a frame of the game. On Wayland the commits of the window were counted in the protocol's log over ten seconds, on X11 MangoHud counted, over eight, with the cap out of `settings.toml` as the launcher writes it:

```
cap    Wayland before  after     X11 before  after
none             57     54             223    219
30               16.7   29.9            15.1   30.0
60               26.6   55.3            28.7   59.4
120              45.3   50.3
```

(On X11 the pictures between two of the game's frames cost next to nothing.) Vsync off was the same within the noise. `a_cap_is_what_it_says` holds the beat for caps from 30 to 240, and that a machine which cannot keep up is not slowed further.

## Two more reports

Issue 111 has it that the cap does nothing on Linux and the game runs as without one. That did not show on Wayland or X11, from the flag or from the settings file.

The other half of the report on issue 94, that a texture pack does not show: it does. The scene of its screenshot (event 2, frame 900 of a new game) was drawn with the same settings and the same pack converted. Its floor is 0.5 levels from the reporter's picture with the pack and 5.6 without. **Sharper textures** at 4x makes the game's own textures come near the pack's, and both were on.

**Still unknown:** what a player on Linux saw whose game ran as without a cap, whatever was set (issue 111)
