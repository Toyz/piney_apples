---
title: piney-controls, the host's controls as the PS2 pad
status: partial
volumes: all
covers: crates/piney-controls (pads: Pads, the HID descriptor parser and layout, the HID reader, the mapping lines, the guard, the merge, the PS2 bytes; keyboard: Keycap, Bindings, Keyboard, winit's events; read, button, Rumble), piney_game::settings::keys, piney_launcher::nav::Pads
worklog: 630, 631, 632
---

# piney-controls, the host's controls as the PS2 pad

`crates/piney-controls` is everything of the host's that stands in for
the PS2 pad, for the launcher and the game: the gamepads (`pads`), the
keyboard (`keyboard`), the two read together as one `piney_input::Raw`
(`read`), scripted presses by name (`button`) and the pad's motors on a
gamepad (`Rumble`, gilrs's force feedback). The PS2 side, the game's port
of `ccPad` (`piney-input`: `Buttons`, `Raw`, the actuator), stays without
dependencies, so no game crate pulls in gilrs, hidapi or winit;
piney-controls depends on it, never the other way.

```
crates/piney-controls/src/
  lib.rs              read, button, Rumble re-exported with Pads, Keyboard, Bindings, Keycap
  read.rs             read(keyboard, pads, log) -> Raw; button(name)
  rumble.rs           Rumble: the large and small motors as gilrs effects
  pads/mod.rs         Pads: gilrs and HID polled, merged, described for the log
  pads/hid/           descriptor (the parser), layout (the pad's report), reader (threads)
  pads/guard.rs  merge.rs  mapping.rs  reading.rs  raw.rs  sony.rs
  keyboard/mod.rs     Keyboard: the keys held, read through the bindings
  keyboard/keycaps.rs Keycap, Named: the bindable keys, their names and labels
  keyboard/bindings.rs Bindings (DEFAULT, from_fn, key), Bound, Dir
  keyboard/events.rs  keycap(&winit KeyEvent), us_keycap(KeyCode)
```

## The gamepads

The launcher and the game read every gamepad through one `Pads`: gilrs's pads (XInput and Windows.Gaming.Input on
Windows, evdev on Linux, IOKit on macOS) and our own HID reading of Sony's
pads, merged so a pad seen both ways is one, each through a guard that
counts only movement away from where a control rests. Its output is one
`Input` (buttons, buttons tapped since the last poll, six axes, two
triggers); `raw::raw` makes the PS2 pad's bytes from it.

### Data flow

```
gilrs events + state ----\
                          +--> Seen per pad --> Merge::step --> Guard per pad --> Chosen{key, input}
HID reader threads -------/                    (twins, active pad)                     |
                                                                         raw::raw -> piney_input::Raw
```

`Pads::poll(now)` is called once a frame by the game and every 20 ms by
the launcher (while its window is in front and no game runs).

### The HID path

Only Sony's pads are opened (`sony::MODELS`, vendor 054c):

| product | pad | gamecontrollerdb name |
| --- | --- | --- |
| 05c4 | DualShock 4, first model | PS4 Controller |
| 09cc | DualShock 4, second model | PS4 Controller |
| 0ba0 | DualShock 4 USB wireless adaptor | PS4 Controller |
| 0ce6 | DualSense | PS5 Controller |
| 0df2 | DualSense Edge | PS5 Controller |

Each model carries its Windows line from gilrs's bundled gamecontrollerdb,
verbatim: the only Sony knowledge in the crate is which of the pad's
buttons, axes and hat directions is which control. Everything else comes
from the pad's report descriptor.

**Finding pads.** A thread (`pads-hid`) lists the HID devices every
second, so a pad plugged in before or after start is found. A device
counts when its ids are a listed model and its top usage is Generic
Desktop Joystick (4) or Game Pad (5), or unknown (0). One that will not
open is tried again after 10 s. Each opened pad gets its own thread
(`pad-hid-N`) reading with a 100 ms wait. hidapi (2.6.7, MIT, with
`macos-shared-device`) is the transport only: it lists, opens, reads and
hands over the descriptor (rebuilt from the preparsed data on Windows).

**The descriptor** (`hid::descriptor`, USB HID 1.11 section 6.2.2):
short items (tag, type, size 0/1/2/4), long items skipped; the global
items (usage page, logical minimum and maximum, report size, id and
count, push, pop), the local items (usage, usage minimum and maximum, an
extended 4-byte usage carrying its own page) and the main items (input,
collections; output and feature counted for nothing). A logical minimum
below 0 makes the range signed and the field sign-extended; otherwise
the maximum reads unsigned (a 1-byte `0xff` is 255). Fields are kept
per input report with their bit offset, size, range, usage (a variable)
or usages (an array) and the application collection they sit in. When
any report id is given, every report starts with its id byte.

**The layout** (`hid::layout`): the first input report with fields in a
Joystick or Game Pad collection that has X and Y. Its axes are its
Generic Desktop variables X (0x30) to Wheel (0x38), in usage order, so
the k-th is a mapping line's `ak`; its hat switches are `h0`, `h1`...; a
Button usage n is `b(n-1)`. A hat's logical minimum is north, each step
the next position clockwise, evenly spaced; a value outside the range is
centred.

**Reading** (`reading::Decoder`): only the layout's report is read; one
with another id is a stray. A pad that has sent 200 strays and none of
its own is noted ("another program may have switched it into another
mode"): piney never sends a pad anything, so it reads the report the
descriptor describes (USB report 1, Bluetooth's default report 1) and
nothing else. The thread keeps the newest reading and the buttons pressed
since the last look, nothing older, so a slow frame never replays queued
input.

**Values as gilrs gives them**, so both paths make the same bytes:

```
axis    range = max - min, +1 if odd;  v = (x - min) / range * 2 - 1;  Y axes negated (0 stays 0)
button  (x - min) / (max - min)
trigger a button with hysteresis: pressed at >= 0.75, let go at <= 0.65
```

A DualSense's stick at 128 of 0..255 is +1/128, which `raw::square_stick`
makes byte 129: the same byte the gilrs path gives on Linux.

### The guard

`guard::Guard`, one per pad and path:

- An axis's rest is the first value its pad reports for it. Within 0.9 of
  the centre it is a centred axis and reads as it is. At an end (|v| >=
  0.9: a trigger at -1 under a wrong mapping, a virtual pad's stale stick)
  it reads as its distance from that end, clamped; within 0.25 of the
  centre it reads as it is (so a stick whose first report was a push does
  not pull the other way), and after 1 s there it becomes a centred axis.
- gilrs reports 0 for an axis it has no event for; an axis counts as
  reported once it has an event or a non-zero value.
- Buttons down when a pad is first seen are ignored until let go.

Each thing learnt is a log note: `pad gilrs 1: left stick y rests at
-1.000: read from there`, `... has sat at the centre: read as centred`,
`... buttons 0010 down when first seen: ignored until let go`.

### The merge

`merge::Merge::step` takes every pad seen this poll:

- **Twins.** A HID pad and a gilrs pad with the same vendor and product
  are one pad (paired k-th with k-th). It is read through gilrs when gilrs
  knows its mapping (the database or the driver), else through HID. The
  other stands by, and takes over only when it shows input its twin has
  not followed within 100 ms (`FOLLOW`), the twin unchanged since before
  that input: a path that lists the pad but delivers nothing. The log
  says `pad hid 1: read in place of its twin gilrs 0, which did not follow
  its input`.
- **Which pad is read.** A pad "moves" when its buttons or any axis's
  side (beyond half way) change. The active pad stays read. Another takes
  over at once when the active one is at rest and was before that move;
  while the active one is held, only when it has not changed within 100 ms
  of the other's move. A move older than 500 ms (`FRESH`) never takes
  over. So a virtual pad mirroring a real one (Steam Input, DS4Windows)
  moves with it and the two never fight, and a pad frozen holding a
  direction gives way to the first pad that moves.
- With no active pad (none yet, or it went), the first pad not standing by
  is read.
- A pad gone from the list is forgotten, its held input with it.

## The keyboard

`Keyboard` holds the keys down by physical key, each with the key it was
bound as when pressed (so a release always lets go of what the press
held). `Bindings` give each PS2 button and each stick direction (`Bound`)
its key: `Bindings::DEFAULT` holds the keys the game always had (arrows,
Z X A S, Q W 1 2, C V, Enter, Backspace, I K J L; the left stick none),
which the settings table takes as its Keyboard rows' defaults, and
`Bindings::from_fn` builds them from anything else. The game builds them
from the Keyboard section of `settings.toml`
(`piney_game::settings::keys::bindings`, its `KEYS` naming each row's
target; [the launcher's page](launcher.md#settings)). A key is
matched by what is printed on it, winit's key without modifiers, falling
back to its place on a US layout. A stick direction bound to a key pushes
that stick all the way, over the pad's. The window losing the focus lets
go of every key.

## The log

At connect, at INFO in the game's and the launcher's log:

The shape of the lines (the values are illustrative, not a capture):

```
pad gilrs 0 connected: "PS5 Controller" (os name "DualSense Wireless Controller"), 054c:0ce6,
  uuid 030000004c050000e60c000000000000, mapping "PS5 Controller" (gamecontrollerdb),
  power Wired, sticks and hat now +0.008 -0.008 +0.008 -0.008 +0.000 +0.000
pad hid 1 connected: "DualSense Wireless Controller" by "Sony Interactive Entertainment",
  054c:0ce6 over USB, path ..., descriptor N bytes, report 1 of N bytes: 6 axes (X Y Z Rx Ry Rz),
  1 hat, N buttons; mapping "PS5 Controller" (gamecontrollerdb)
pad hid 1: first report: sticks at rest +0.008 -0.008 ..., triggers 0.000 0.000, buttons 0000
pad gilrs 0: read (it moved)
```

On Windows a gilrs pad with a nil uuid is noted as "an Xbox-type pad to
Windows" (XInput or Windows.Gaming.Input's Gamepad: an Xbox pad, or Steam
Input's or DS4Windows' virtual one). The console's `pads` command, the
game log's header and the launcher's bug report (its Gamepads section)
list every pad the same way, the one read marked `[read]`.

## Unknown

- No Sony pad has been read through the HID path on real hardware: the
  parser and the reading were tested with hand-built descriptors, and 13
  descriptors of this machine's HID devices parse. Whether a DualSense's
  and a DualShock 4's descriptors lay out as expected (report 1, X Y Z Rz
  sticks, Rx Ry triggers, one hat, 14 or 15 buttons) is the `pad hid N
  connected:` line's to say, and `both_paths_agree` (ignored; by hand)
  compares the two paths' bytes.
- Windows has not been run: whether Windows.Gaming.Input lists a
  DualSense to gilrs without Steam or DS4Windows (the `pad gilrs N
  connected:` lines, and their "Xbox-type" mark) is a Windows log's to
  say.
- Over Bluetooth, whether Windows' HID stack gives the default report 1
  while Steam holds the pad in its own mode (the strays note says so).
- Rumble reaches gilrs's pads only; a pad read through HID does not
  vibrate (that needs Sony's own output reports).
