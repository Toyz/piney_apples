# Modern rendering and sound

After the clean-up (plans/rust-cleanup.md). Today the picture and the sound
are made the PS2's way: the game builds a GS-shaped frame each frame
(`piney-render`: primitives with GS blend and test state, model draws with
VU1-style lighting and fog worked out on the CPU, frame-buffer copies for
blur, water and feedback, a 512 x 448 target scaled up), and `piney-render-classic`
draws it as the GS would. The sound is the IOP's: a MIDI sequencer, the
hardware synthesizer and an SPU2 model mixing 24 voices at 48 kHz with its
4-point Gaussian interpolation and its reverb, behind one mutex the cpal
callback holds for a whole buffer.

That made the port checkable: what the game asks for (the draw list, the
sound commands) is compared with the game's own code. It is also why the
picture and the sound cost what they do. This phase keeps that contract
and replaces what sits behind it with how modern engines render and mix.

## The rule

- The game's state stays bit-exact. Only presentation changes: nothing the
  renderer or the mixer does may feed back into the game.
- The checks move to the contract: the draw list and the sound commands
  stay compared with the game's code; pictures and audio are checked by
  their own tests (golden shots per mode, signal tests).
- A Classic mode stays: today's GS and SPU2 paths, kept as the reference
  and as an option for players who want the original look and sound
  (the maintainer's decision, 2026-10-29).
- The modern path aims at the faithful look and sound at modern quality:
  the same art, lighting and mix, sharper and smoother. Enhancements
  (real shadows, new lighting, post effects, a modern reverb) are opt-in
  extras, never the default (the maintainer's decision, 2026-10-29).

## Crates: a core per system, a crate per backend

Each output system gets a core crate that holds its contract and a crate
for each way of producing it (the maintainer's decision, 2026-10-29). The
game depends only on the cores; which backend runs is a setting.

| system | core (the contract) | Classic | Modern |
| --- | --- | --- | --- |
| picture | `piney-render` (made): the frame types (what the game asks to draw), the files they name, and with its `gpu` feature the `Renderer` trait, the device and the window's presenter | `piney-render-classic` (made): the GS drawn as the GS did | `piney-render-modern` (made, worklog 716): retained GPU resources, shader skinning and lighting; then the render graph |
| sound | `piney-sound` (made): everything checked against the game: the EE sound driver, the MIDI sequencer, the synthesizer's note, envelope and pitch logic, `se3d`, the voice and stream commands; its output is the SPU2 register-write stream plus the stream and voice PCM requests; an `AudioBackend` trait and the device output (cpal) | `piney-sound-classic` (made): the SPU2 model (2 x 24 voices, Gaussian interpolation, the SPU2 reverb) consuming those register writes | `piney-sound-modern` (made, worklog 785): the SPU2's voices read with a band-limited kernel, sliding volumes, a limiter; then buses and spatial audio |

- The cut lies where the checks against the game already stop: the frame
  for the picture, the SPU2 register writes for the sound (what
  `tools/iopemu.py` and `tools/sound_ee.py` compare). So moving to the
  cores changes no checked behaviour; it is files moving between crates.
- Backends never depend on each other or on the game; only on their core
  (and `piney-data` for assets). The modern sound is the exception: the
  synthesizer reads the SPU2's envelopes and ends back to choose its voices,
  and a save state must load whichever way it is heard, so
  `piney-sound-modern` runs `piney-sound-classic`'s SPU2 and only hears its
  voices its own way (worklog 785).
- Shared GPU plumbing both renderers use (the device and surface, the
  headless device, texture decode from CCS) lives in the core, so the two
  backends do not grow two copies of it.
- `piney-game` picks a backend at start-up from the settings and the
  command line (`--renderer classic|modern`, `--sound classic|modern`),
  and the console can switch at run time where the backend allows.
- First step (done, worklogs 706 and 707), before any modern work: make
  the cores and move Classic into its crates with no behaviour change (the
  suite, the harnesses and the golden shots identical), so Modern starts
  from a clean seam.

## Rendering

1. **Measure first** (the CPU side done, worklog 708; the GPU's waits for
   a real one). `session::tests::frame_times` times the step and the draw's
   encode in 20 scenes. What costs, in every scene alike:
   - the step: the EE's float addition (`ee::add`, 29 to 41%) and
     `vu0::apply` around it, most of it under the shadow volumes' VU1
     program (25 to 48%), then posing (up to 22%, Corbenik) and Mac Anu's
     water (28% there);
   - the draw: the vertices worked out on the CPU (39 to 54%) and copied
     (24 to 40%), every frame, which 2 and 3 below remove.
   Before those, as both renderers and the game's own state use it: the
   EE's arithmetic made cheaper with the same results (done, worklog 709;
   the step 9 to 23% shorter), and each pose worked out once instead of two
   or three times (done, worklog 710; the step another 8 to 18% shorter).
2. **Retained resources** (done, worklog 716; docs/port/renderers.md).
   `piney-render-modern` sends each file's meshes once and each frame only
   matrices, lights and a record a draw; textures and palettes were kept
   already, by the canvas both renderers draw on, which now keeps its copy
   textures and shadow buffers too. The draw's encode takes 0.15 to 0.6 ms
   where Classic's takes 0.6 to 5.
3. **The GPU does the per-vertex work** (done with 2, but for the batching).
   Skinning, the VU1 lighting, the fog and the triangles VU1 drops or cuts
   are in `mesh.wgsl`, the same arithmetic. Morphs and the vertices the EE
   writes over (water) still come from the CPU. Instancing and batching by
   material and state, with the draw order kept where the game's blending
   depends on it, wait for a frame's cost on a real card to be known: at
   50 to 450 draws a frame the encode no longer asks for it.
4. **A render graph** (measured 2026-12-25 and not needed; the shadows made
   cheap instead, worklog 762). `Canvas::steps` is the graph already: every
   copy and shadow pass is a named step between the draws. A frame has two
   to four passes and at most two copies (the water's in three towns, the
   two shrunk ones in the fields), each read by a draw, so there is nothing
   to merge or drop.

   Where VU0 and VU1 land. VU0 maths whose results the game reads back
   (hit and collision matrices, the camera, anything in game state) stays
   in the core, on the shared EE/VU0 ops, in both renderers. The shadow
   volumes stay there too: a draw reads what the last one left in VU1's
   memory, so they run in order, and saved states hold it. What only feeds
   the picture (the lighting, the skins) is on the GPU in Modern. Classic
   keeps the exact Rust ports, the reference Modern is checked against.
5. **Resolution and aspect.** Widescreen is done, in both renderers
   (worklog 764, docs/port/widescreen.md): more of The World at both
   sides, the HUD in the wider picture's corners. So is a longer draw
   distance (worklogs 767 to 769, docs/engine/field-walk.md), to 300 %,
   nearly half a field each way, and drawing alone: no hit, roll or step
   past the game's own. Anti-aliasing is the render scale (worklog 770,
   docs/port/renderers.md): what is drawn past the window's size is
   averaged down. Far textures can be smoothed (worklog 771), a setting,
   as the game reads them all at full size. A mod can bring textures of
   its own, of any size, and the others can be enlarged as they are
   drawn (GH 94, docs/port/textures.md). Left: what the draw distance,
   the smoothing and larger textures cost a real card.
6. **Frame pacing.** The game ticks at its own 30 or 60 Hz; the renderer
   runs at the display's rate and interpolates transforms, the camera and
   animation between ticks. Game state is never interpolated.
7. **Then the extras**, each optional: real shadow maps for the
   projected ones, better lighting, post effects (bloom, colour grading),
   all off in Classic. (Glows in fog are already a rule, `glows_fade`,
   on the `Draw` hook, GH 107.)
8. **The finest models there are** (asked for 2026-12-23). The discs hold
   one model a character, the same in the fields, the cut scenes and on all
   four discs; the only lighter copies are Mac Anu's `MDL_obj_02lod` and
   `MDL_obj_05lod` (3,879 and 1,062 triangles for 6,777 and 3,676), drawn
   when the camera is well north of them, the gate one arrives at included.
   Modern draws the full ones at any distance (done, worklog 717).
   Modern can also draw the bodies rounder than their models (done,
   worklog 783, GH 105): curved triangles from the stored normals, a
   setting. Left: replacement models in a texture pack's way.

## Sound

1. **No lock in the callback** (done, worklog 784). A thread of its own
   renders the mixer ahead into a ring, and the device's callback only
   copies from it. The game keeps its lock on the mixer: save states, the
   answers the game waits for and the tests all use it at once, which a
   queue of commands would have to be asked back for.
2. **Streams off the game's thread.** Dropped (worklog 785), and with it
   decoding the banks' samples once: a minute of music renders in 0.45 s,
   the decoding a part of it, and a `BGM.BIN` track is plain PCM, read
   whole in 11 to 31 ms the few times one starts.
3. **A modern mixer.** Done (worklog 785): a band-limited kernel in place of
   the SPU2's Gaussian table and to the device's own rate, a limiter on the
   master. Voices and ambience have volumes of their own (worklog 804).
   A mod can bring music and voices of its own (worklog 786,
   docs/port/sounds.md). Left: single samples in place of the sound
   effects'.
4. **The sequencer stays the game's.** The MIDI sequencer and the
   synthesizer's note, envelope and pitch logic keep the game's timing and
   values (that is what is checked against the IOP modules); only how a
   voice becomes samples changes.
5. **Space.** The game's 3D sound (`se3d`: distance, pan) mapped to proper
   spatial audio: stereo panning laws, surround (5.1 / 7.1) where the
   device has it, optional HRTF on headphones.
6. **Reverb.** A modern algorithmic or convolution reverb tuned per
   SPU2 preset, Classic keeping the SPU2's own.
7. **Latency.** A small device buffer once the lock is gone, so sound
   effects land on their frame.

## Built on defs and systems: achievements

The maintainer's idea, 2026-10-30; the full design is plans/achievements.md,
built after this pass. Achievements are a def and a system like any other (plans/rust-cleanup.md, "Defs and systems"):

```rust
pub struct AchievementDef {
    id: &'static str, name: &'static str, desc: &'static str,
    when: Condition,     // over the frame's events and the save: Event(..), Flag(saveData + off), Story(n), Count(..)
    volumes: VolumeSet,
}
trait AchievementBackend { fn unlock(&mut self, id: &str); fn progress(&mut self, id: &str, n: u32, of: u32); }
```

- The `Achievements` system only observes: it reads each frame's events and
  the save and never writes, so the game is bit-exact with it on or off.
- Backends behind one trait, interchangeable:
  - **Local** (default): a file in the port's folder and an in-game list.
  - **RetroAchievements**: RA's PS2 sets are conditions on the console's
    memory addresses, the game named by its disc hash. The port already
    holds the save and many globals at their game addresses, so a virtual
    memory view mapping those addresses onto the port's state could run
    RA's own .hack sets through `rcheevos` (MIT). Needs RA to accept a
    native port as a client: their call, asked before building.
  - **Steam**, and the consoles' trophies and achievements: the slot an
    official release would fill. We cannot publish the games, so we do not
    ship these; the trait is there so a rights holder can.
- The achievement list itself is data: a table of `AchievementDef`s per
  volume, written by us (never copied from another project's set).

## A platform layer a rights holder can use

The maintainer's aim (2026-10-30): if CyberConnect2 or Bandai Namco ever
wanted this port, they should find fair ground to build on. Everything the
port asks of "the platform" goes through a trait with a local default, so
a publisher plugs their platform in without touching the game:

| service | local default | what a release would plug in |
| --- | --- | --- |
| achievements | a file and an in-game list | Steam, PlayStation trophies, Xbox, Switch |
| saves | the port's memory-card folder | cloud saves, the platform's save API |
| presence | none | rich presence ("Δ Server, fighting Skeith") |
| input prompts | keyboard and pad glyphs | the platform's button glyphs |
| paths and settings | the port's folder | the platform's sandbox |
| overlay and suspend | none | the platform overlay pausing the game |

- One `piney-platform` core crate holds the traits and the local backends;
  other backends are crates of their own, as Classic and Modern are.
- The game never names a platform: it reports events and reads services,
  and the systems (achievements, presence) turn events into calls.
- The MIT / Apache-2.0 licence is part of this: permissive code is code a
  company can ship; a copyleft base would have shut that door. Hence the
  rule against taking other projects' work (CONTRIBUTING.md) and the
  dependency allowlist (deny.toml).

## Order

The crate split first (Classic moved into its crates, no behaviour change),
then rendering 1-3 (the largest perf win), sound 1-2 (the glitch risk), then
rendering 4-6 and sound 3-7, then the optional extras. Each step lands
with Classic still working and the contract checks unchanged.
