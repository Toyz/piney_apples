---
title: piney-controls, the host's controls as the PS2 pad
status: partial
volumes: all
covers: crates/piney-controls (pads: Pads, the HID descriptor parser and layout, the HID reader, the XInput reader, the mapping lines, the guard, the merge, the PS2 bytes; keyboard: Keycap, Bindings; PadButton (the port's pad rows' buttons, by name), Keyboard, winit's events; read, button, Rumble; tuning; mouse), piney_game::settings::tuning, piney_game::settings::keys, piney_launcher::nav::Pads, piney_game::fast (fast-forward), piney_sound::Pace
worklog: 630, 631, 632, 633, 635, 636, 638, 644, 654, 811
---

# piney-controls, the host's controls as the PS2 pad

`crates/piney-controls` is everything of the host's that stands in for
the PS2 pad, for the launcher and the game: the gamepads (`pads`), the
keyboard (`keyboard`), the two read together as one `piney_input::Raw`
(`read`), scripted presses by name (`button`) and the pad's motors on a
gamepad (`Rumble`: gilrs's force feedback, or XInput's). The PS2 side, the game's port
of `ccPad` (`piney-input`: `Buttons`, `Raw`, the actuator), stays without
dependencies, so no game crate pulls in gilrs, hidapi, windows-sys or winit;
piney-controls depends on it, never the other way.

```
crates/piney-controls/src/
  lib.rs              read, button, Rumble re-exported with Pads, Keyboard, Bindings, Keycap
  read.rs             read(keyboard, pads, mouse, tuning, log) -> Raw; button(name)
  tuning.rs           Tuning: each stick's sensitivity and dead zone, how far its keys push
  mouse.rs            MouseCamera: the mouse as the right stick; hold_pointer(window)
  rumble.rs           Rumble: the large and small motors as gilrs effects or XInput speeds
  pads/mod.rs         Pads: gilrs, HID and XInput polled, merged, described for the log
  pads/hid/           descriptor (the parser), layout (the pad's report), reader (threads)
  pads/xinput/        the XINPUT_GAMEPAD decoder, reader (the thread), win32 (the calls, Windows only)
  pads/guard.rs  merge.rs  mapping.rs  reading.rs  raw.rs  sony.rs
  keyboard/mod.rs     Keyboard: the keys held, read through the bindings
  keyboard/keycaps.rs Keycap, Named: the bindable keys, their names and labels
  keyboard/bindings.rs Bindings (DEFAULT, from_fn, key), Bound, Dir
  keyboard/events.rs  keycap(&winit KeyEvent), us_keycap(KeyCode)
```

## The gamepads

The launcher and the game read every gamepad through one `Pads`: gilrs's
pads (Windows.Gaming.Input on Windows, evdev on Linux, IOKit on macOS), our
own HID reading of Sony's pads and, on Windows, our own XInput reading of
Xbox-type pads, merged so a pad seen two ways is one, each through a guard
that counts only movement away from where a control rests. Its output is one
`Input` (buttons, buttons tapped since the last poll, six axes, two
triggers); `raw::raw` makes the PS2 pad's bytes from it.

### Data flow

```
gilrs events + state ----\
HID reader threads -------+--> Seen per pad --> Merge::step --> Guard per pad --> Chosen{key, input}
XInput reader thread -----/                    (twins, active pad)                     |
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

### The XInput path (Windows)

Through gilrs, Windows's Xbox-type pads are Windows.Gaming.Input's
`Gamepad`s, read by gilrs-core's thread every 8 ms, which sends events
only when a reading's timestamp changes and keys its readings by the
controller's NonRoamableId. With Steam Input on, its virtual Xbox 360 pad
(28de:11ff) read that way lost presses and, after about 30 s, repeated a
direction or button by itself (#84); DS4Windows' virtual pad did not.
Where inside Windows.Gaming.Input or Steam it goes wrong is not known, so
those pads are now read as Sony's are over HID, through our own reader
(worklog 638):

- **The reader** (`xinput::reader`, thread `pads-xinput`) asks each of the
  four user slots for `XInputGetState`: a connected slot every 3 ms, the
  empty ones once a second (asking an empty slot is slow). An error, the
  usual `ERROR_DEVICE_NOT_CONNECTED` or any other, is no pad. Every slot is
  asked once before the reader returns, so the first poll knows the pads.
  A state is taken when its packet number or its contents change. The
  thread keeps the newest reading and the buttons pressed since the last
  look, as the HID reader does.
- **The decoding** (`xinput::Decoder`, pure, tested on every platform):
  A Cross, B Circle, X Square, Y Triangle, the shoulders L1 R1, Back
  Select, Start, the thumbs L3 R3, the D-pad as buttons (no hat); a stick
  is `v / 32767` clamped to -1, y up as XInput has it, so 0 is byte 128;
  the triggers are 0..1 of 255 and L2 or R2 with gilrs's hysteresis
  (pressed at >= 0.75, let go at <= 0.65).
- **No ids.** XInput's documented calls give no vendor or product id; the
  undocumented ordinals that do are not used. So an XInput pad is never a
  twin. DS4Windows (the real DualSense on HID, its virtual Xbox pad on
  XInput) comes out as before, when gilrs's copy (045e:028e) was no twin of
  the Sony pad either: two pads that move together and never fight.
- **One pad, one way.** gilrs-core's Windows.Gaming.Input backend gives a
  nil uuid exactly to a controller Windows takes as a `Gamepad`, which
  XInput reads too. While XInput has a pad, gilrs's nil-uuid pads are left
  out of the merge (still listed, marked `(left to XInput)`, and given no
  rumble); with XInput seeing none, gilrs reads them again. Each change is
  a log note.
- xinput1_4 (Windows 8 and later) is called through windows-sys 0.61.2
  (`Win32_UI_Input_XboxController`): the crate's only unsafe code
  (`xinput::win32`), its copies of Microsoft's constants held to
  windows-sys's at compile time.

### The guard

`guard::Guard`, one per pad and path:

- An axis's rest is what it holds when the guard first sees the pad: a
  gilrs pad when it is listed, a HID pad with its first report (it joins
  the merge only then), an XInput pad with its first state (all four
  stick axes known). Within 0.9 of the centre it is a centred axis and
  reads as it is. At an end (|v| >= 0.9: a trigger at -1 under a wrong
  mapping, a virtual pad's stale stick) it reads as its distance from
  that end, clamped; within 0.25 of the centre it reads as it is (so a
  stick whose first report was a push does not pull the other way), and
  after 1 s there it becomes a centred axis.
- An axis not reported then is centred, and its first value later is a
  move, read as it is. gilrs reports 0 for an axis it has no event for
  (an axis counts as reported once it has an event or a non-zero value),
  so through gilrs every axis of a pad at rest is unreported at connect,
  and its first event is the player's. Learning that event as the rest
  once swallowed a DualSense's first D-pad press and the D-pad for some
  seconds after, and let the HID twin take over (worklog 635).
- A hat (the D-pad as two axes) is centred whatever it holds: switches do
  not drift.
- Buttons down when a pad is first seen are ignored until let go.

Each thing learnt is a log note: `pad gilrs 1: left stick y rests at
-1.000: read from there`, `... has sat at the centre: read as centred`,
`... buttons 0010 down when first seen: ignored until let go`.

### The merge

`merge::Merge::step` takes every pad seen this poll:

- **Twins.** A HID pad and a gilrs pad with the same vendor and product
  are one pad (paired k-th with k-th); an XInput pad has no ids and is
  never one. It is read through gilrs when gilrs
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
its key: `Bindings::DEFAULT` holds the default keys (arrows, Enter X A S,
Q W 1 2, C V, Tab, Backspace, I K J L; the left stick none; Enter is
Cross, confirm, and Tab Start since worklog 636, Z left free, a button
having one key),
which the settings table takes as its Keyboard rows' defaults, and
`Bindings::from_fn` builds them from anything else. The game builds them
from the Keyboard section of `settings.toml`
(`piney_game::settings::keys::bindings`, its `KEYS` naming each row's
target; [the launcher's page](launcher.md#settings)). A key is
matched by what is printed on it, winit's key without modifiers, falling
back to its place on a US layout. A stick direction bound to a key pushes
that stick over the pad's, all the way by default (see the tuning). The
window losing the focus lets go of every key.

## Sensitivity and the mouse camera

`read` builds the frame's `piney_input::Raw` in this order:

```
pad's Raw (after the guard)   sticks through Tuning.left / Tuning.right
mouse camera                  its right stick over the pad's, while it moves or settles
stick keys                    over both, pushed Tuning.left_keys / right_keys of the way
level                         127 for a y of 128 on a stick that is not at rest
buttons                       the keys' and the pad's together
```

All of it is on the host side, before the game's pad: the pad log records
the `Raw` the game got, so a replay is exact whatever the settings were.
With the defaults every byte is what it was before the settings existed
(`the_defaults_change_no_byte` compares every stick byte, with keys and
without, against the earlier composition), but for the next.

**Exactly level is down to the game.** `SetAnalogStick` (INF SLUS_202.67:0x00102464)
takes a y byte of 128 for direction 0, which is down, whatever the x says. A
DualShock 2 is hardly ever there; a key to the left or right, a mouse moved sideways
and a pad with a dead zone are. `off_level` gives such a stick a y of 127, a step up,
so that J and L turn the camera and Kite walks to the side
(`a_level_push_is_not_down`).

**A stick** (`tuning::Stick`): its two bytes less 128 are the push. Inside
the dead zone (a circle, `deadzone` x 128 across, so a diagonal counts as
far as a straight push) the stick is centred; outside it is kept as it is,
not rescaled. Then each byte is `128 + round(push x sensitivity)`, clamped
to 0..=255. Sensitivity 1 and dead zone 0 change nothing (a DualSense's
resting 129 stays 129). The left stick pushed all the way is Kite running,
part-way walking, so a lower left sensitivity is a slower top speed.

**The stick keys**: a key pushes its stick `128 + round(d x strength)`, d
being -128 or +127: strength 1 is 0 and 255, as before; less is part-way
(on the left stick, walking).

**The mouse camera** (`mouse::MouseCamera`, off by default) turns raw mouse
motion (winit's `DeviceEvent::MouseMotion`, counts, not the pointer's
pixels) into the right stick. Each game frame takes the motion since the
last: the push is `counts x 4 x sensitivity` stick units, clamped to the
stick; a frame with no motion halves the last push (truncated), so the
stick settles to the centre over a few frames instead of flickering on
frames the mouse sent nothing in (`motion_then_decay`). `invert_y` flips
up and down. The game holds the pointer (`hold_pointer`: locked where the
system can, Wayland and macOS, else confined to the window, X11 and
Windows) and hides it only while the camera is on, the window has the
focus, and neither the console nor the quit prompt is open; it checks
each frame, so focus loss, F1, the backquote and Escape always give the
pointer back, and the camera's push is dropped when it does. Mouse
buttons stay unbound. The launcher reads the pads without the tuning:
its pages want the pad as it is.

## Fast-forward

Not the game's: `piney_game::fast`. While it is on, the window runs
several of the game's frames for each picture it shows. A frame is the
frame it is at normal speed; only how many a redraw runs changes, so the
game stays bit-exact.

**The frames a redraw runs** (`fast::Pace::due`): at normal speed the
vertical blanks since the last redraw (59.94 a second) pay for a frame
every `frameRate` blanks, at most four (`MAX_CATCH_UP`), each on the redraw
the last one came on ([launcher.md](launcher.md)). At
2x, 3x or 4x the blanks count that many times over, at most `4 x N`; at
the cap what is still owed drops to one frame's worth, so a stall never
runs the game fast afterwards. Max runs one frame, then more until 12 ms
of the redraw are gone, and owes nothing after it: the window keeps
answering whatever the game's frames cost.

**Each frame** reads the pad (`piney_controls::read`, the gamepads polled
again), goes into the pad log as its own line, steps the mode, and hands
its events on: the rumble, the display offset, and every sound event to
the engine with its `Audio::frame`. Only the last frame of a redraw is
drawn, and a frame before it when the next one samples its picture
(`catch_up::CatchUp`, `Frame::reads_previous`): the GS is stateless from
frame to frame otherwise (each frame's uploads are sent again). So a pad
log made while fast-forwarding replays at normal speed as the same game,
and `--replay` of any log can be fast-forwarded.

**The sound** (`piney_sound::Pace`): the engine renders on the output's
own clock, so while the game runs N frames a picture the mixer renders N
of the engine's samples for each one it plays, and the engine keeps in
step with the game's frames (a cutscene's queued samples, a voice line
against its window, a fade's length). At 2x to 4x each N samples are
averaged into one and played: the game's sound at that speed and pitch,
never stalled. Max is silent, its engine kept near the game's measured
pace (smoothed, at most 8x: the output's thread renders it). No event is
dropped at any speed. Movies (PSS) run as everything else: their frames
decode N to a picture and their sound comes N times as fast; their own
skip is unchanged.

**The controls**: a keyboard key (`fast_forward_key`, Space) and a pad
button (`fast_forward_button`, R3; any button or none on the page, a
`Kind::Button` row as the save states' are), held
(`fast_forward_mode` 0) or pressed to switch on and off (1). Tab, a
common fast-forward key, is Start here (worklog 636). The game never reads L3 or R3 (no part of
the port tests either bit); the button chosen is taken out of the pad the
game and the pad log see all the same, so the game cannot tell (another
button chosen, the game no longer gets it). On the
keyboard R3 is also V, so V fast-forwards too while R3 is the button.
The key is one of the Kind::Key rows: binding it on the page swaps with a
pad button's key, and a player's own key on Space leaves its default
none. Fast-forward stands still while the console (F1) or the quit prompt
(Escape) is open. The four settings are live (the console's
`fast_forward_speed 4`, say).

**The mark**: `>> 2x`, `>> 3x`, `>> 4x` or `>> max` in the game's ASCII
font on a dark box in the window's top right corner, drawn by the
presenter as an overlay (as the console is), never into the game's frame;
the console's band, when open, takes its place.

**Headless**: `--shot ... --fast N` runs the same frames and draws only
every Nth (the pictures asked for by `--every`, `--webp` and the last one
too), so a scripted run can be checked against fast-forward's pictures.

**Tests** (`fast::tests`): the frames each redraw runs at each speed; hold,
toggle and the button taken; the settings' defaults; the sound's pace.

## Save state controls

Not the game's either: F5 saves a state, F8 loads it, F6 and F7 choose
the slot. On the pad a hold button (`state_button`, L3) held makes four
buttons act: `save_state_button` (R1) saves, `load_state_button` (L1)
loads, `state_slot_previous_button` and `state_slot_next_button` (Left
and Right) choose the slot. They are read where fast-forward's are
(`states::Controls::see`, after `FastForward::see`): the hold button is
taken out of the pad, and while it is held the whole pad is let go before
the game and the pad log see it, so the four can be any of the pad's
buttons without the game seeing them. F2 to F10 and F12 are bindable keys
(`Named::F2` ..); F1 and F11 stay the window's.
[save-states.md](save-states.md) has the states themselves.

**Any button.** Every pad row of the port's own (fast-forward's, the hold
button, the four, the rewind's) is a `Kind::Button` row holding one
`piney_controls::PadButton` or none: any of the pad's sixteen buttons.
The launcher's Controls page sets one by pressing it on the pad
([launcher.md](launcher.md#settings)). A button already on another of
these rows swaps with it, as a key does, so no button is on two of them
(in a frame they would fight: fast-forward's is taken out first). A
default whose button the player gave another of them has none
(`Settings::value`), as a key's does. Choosing a button the game reads
for fast-forward or the hold button takes it from the game: the player's
choice, and the page says so. The defaults take nothing it reads (L3 and
R3; no part of the port tests either bit).

**No hold button.** With `state_button` none the four, and the rewind's
button, act alone: each is taken out of the game's pad for good
(`states::Config::taken`, `rewind::Config::taken`, the rewind's only
while it is on) and acts on its press; the rest of the pad goes through
and is never let go. A row still on its default is then none
(`settings::ALONE`): R1, L1, Left, Right and L2 were chosen to go with
the hold button, not to be taken from the game, so only a button the
player set acts alone. Clearing the hold button changes nothing the game
gets until one is set; the page then shows those rows as Not set.

**The file.** A button is written by its name, quoted (`state_button =
"l3"`, `rewind_button = "none"`). The numbers earlier versions wrote (0
none, 1 L2, 2 R2, 512 L3, 1024 R3; any one of the pad's bits) still
read. Their `state_button = 0` turned the pad's states and rewind off,
and still does: the four are on their defaults, so none, and a
`rewind_button` written as a number goes with it (it only ever worked
with the hold button), so L2 or R2 stays the game's
(`Settings::read`). The console takes a name, `none` or a number:
`state_button none`, `save_state_button r3`.

**The rewind** (`rewind_key`, R; `rewind_button`, L2) is read there
too, before the hold button lets the pad go: the key held, or the button
held with the hold button (L3 and L2 by default; neither alone), or alone
when there is no hold button. While it is held the game does not run, so
it sees no pad and the pad log gets no frame. [rewind.md](rewind.md) has
the rest.

With Infection's disc and tables (else they return early):
`fast_forward_is_the_same_game` runs event 3's start in area 14's field
for 360 frames at one a redraw and again at 2x, 3x, 4x and in Max's
uneven runs, the pad walking Kite and holding R3 at times, and finds every
frame's title, draw list, events and save the same, and every picture
shown the normal run's picture of that frame (a run with the pad let go
parts from it at frame 153, so the pad counts; event 11's start in Mac
Anu plays its scene for over 2000 frames whatever the pad does);
`a_fast_recording_replays_without_it` records 360 frames at 3x and in
Max's runs, replays the pad log at one a redraw and finds the same frames
and last picture. piney-sound's `fast_sound_keeps_in_step_with_the_game`
holds the engine after a fast stretch to a normal render of N times the
samples, and the played samples to their means.

## The Steam Deck

Steam gives the game the Deck's controls as a gamepad, read as any
other: A, B, X and Y are Cross, Circle, Square and Triangle by their
places, L1 and R1 the bumpers, L2 and R2 the triggers, L3 and R3 the
sticks pressed in. So by default on the Deck: hold the left stick pressed
in (L3) and press R1 to save a state, L1 to load it, Left or Right on the
D-pad to choose the slot, or L2 to rewind (held, with L3); hold the right
stick pressed in (R3) to fast-forward.

**The back grips** (L4, R4, L5, R5) are not part of that gamepad, and the
game cannot read them. Steam Input can map each one, per game, to a
keyboard key or to a gamepad button, in the game's controller settings
in Steam. Two ways to use them:

- **To keys** (the simplest): F5 (save), F8 (load) and R (rewind, held),
  and on the fourth F6 or F7 (the slot) or Space (fast-forward, held).
  The keys act alone, never reach the game, and are the defaults, so
  nothing on the Controls page changes.
- **To pad buttons**: a grip is one button, so the actions must act
  alone. On the launcher's Controls page clear State hold button, then
  set Save state button, Load state button and Rewind button to the
  buttons the grips give. L3 and R3 are the ones the game never reads
  (R3 is fast-forward's by default: the row that takes it swaps, so
  fast-forward is left with none); any other is taken from the game
  while it is bound.

**Rebinding with the Deck alone** (Game Mode): the launcher's Settings,
Controls; the D-pad moves, A chooses. A on a button row shows "Press a
button", and the next button pressed is put there; while it waits every
button counts (B too), and the one the row already has keeps it as it
is. Right then A is Clear (no button; on State hold button, the others
then act alone). A button already on another of these rows swaps with
it. Each change is written to `settings.toml` at once. The key rows wait
for a key from a keyboard; with the grips mapped to the default keys
they need no change.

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
pad xinput 0 connected: slot 0, type 1 (gamepad), subtype 1 (gamepad), flags 0000 (none), wired,
  no vendor or product id (XInput gives none); first state: sticks 0 0 0 0, triggers 0 0,
  buttons 0000, packet N
gilrs's Xbox-type pads: left to XInput, which has 1 pad(s)
pad xinput 0 disconnected: slot 0
```

On Windows a gilrs pad with a nil uuid is noted as "an Xbox-type pad to
Windows" (XInput or Windows.Gaming.Input's Gamepad: an Xbox pad, or Steam
Input's or DS4Windows' virtual one); while XInput has a pad, the
`pads` listing marks it `(left to XInput)`. The console's `pads` command, the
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
- The XInput reader has run only under Wine with no pad (its calls load
  and an empty slot is no pad) and on test slots. Whether Steam Input's
  virtual pad read through XInput is free of #84's lost and repeated
  presses, and what its packet numbers do, waits for a Windows player with
  Steam Input on. A Windows.Gaming.Input `Gamepad` XInput cannot see (a
  fifth Xbox-type pad, say) is not read while XInput has another pad.
- Over Bluetooth, whether Windows' HID stack gives the default report 1
  while Steam holds the pad in its own mode (the strays note says so).
- Rumble reaches gilrs's pads and XInput's (the pad read if it is an
  XInput pad, else gilrs's first with force feedback, else the first
  XInput pad; chosen once, at the game's first rumble); a pad read through
  HID does not vibrate (that needs Sony's own output reports).
- The Controls page's button rows have not been bound with a real pad:
  the shots (worklog 654) were driven by keys in a nested session with
  no pad, which go through the same `act`; the pad's part (`nav::Presses`,
  `pad_binding`) is tested on its own. Nor has a Deck run the Steam
  Deck part above: the back grips mapped in Steam Input to keys or to
  pad buttons are what Steam is known to offer, not tried here.
- The mouse camera has not been played: its arithmetic is tested, but
  how 4 stick units per count at 100% feels, and whether holding the
  pointer behaves on Windows (confined, not locked), waits for a player.
