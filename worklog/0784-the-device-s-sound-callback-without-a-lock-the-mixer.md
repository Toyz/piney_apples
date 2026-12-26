---
number: 784
title: The device's sound callback without a lock: the mixer rendered ahead on a thread of its own
date: 2026-12-26
area: audio
files: crates/piney-sound/src/ahead.rs, crates/piney-sound/src/output.rs
started: 2026-12-26T10:51:00-07:00
took: 10m
---

# 784. The device's sound callback without a lock: the mixer rendered ahead on a thread of its own

The device's callback locked the mixer, resized a buffer and ran the
sequencer, the synthesizer and the SPU2 in the time the device leaves it. The
game takes the same lock for every sound call and holds it while a save state
copies the sound memory, 2 MB. Whatever it held the lock for was taken from
the callback's time.

Now a thread of its own renders the mixer ahead into a ring, 240 frames (5 ms)
at each hold, and the callback only copies from the ring
([[crates/piney-sound/src/ahead.rs]]). The ring is atomics, a frame in each,
so the crate still forbids unsafe code. The callback takes no lock and
allocates nothing.

plans/modern.md had the game send commands over a queue to an audio thread
that owns the mixer. That was not built. Save states, the answers the game
waits for (`voice_playing`, the ids of loops) and the headless tests all use
the mixer at once, on the game's thread, and each would have needed a way back
from the queue. The callback is as free either way.

## What it costs

One of the device's periods is kept ready, so a sound is heard that much
later. cpal opens PipeWire's ALSA device with 512 frames, 10.7 ms. A callback
that finds too little is a gap; past the first tenth of a second, which fills
the device's own buffer, each one makes the thread keep one period more, up to
four.

## Measured

On a PipeWire of its own, a null sink its only device, with the desktop's
music playing for 8 s and the mixer held by the game's thread once a frame:

| held for | gaps in 8 s |
| --- | --- |
| 0 ms | 0 |
| 4 ms | 1 |
| 9 ms | 0 |
| 14 ms | 1 |
| 30 ms | 2 |

The sink's monitor recorded for 14 s and compared with the headless render of
the same music: from the third second, when the fade in is over, to the end,
527,736 frames in a row are equal to the last bit, with none missing.

Tests: `every_frame_is_taken_once_and_in_order`,
`a_held_mixer_does_not_hold_the_callback`, `running_dry_keeps_more_ready` and
`dropped_it_ends_its_thread` in piney-sound.

**Still unknown:** how it fares on Windows, whose sound (WASAPI) has periods of its own: only PipeWire was measured
