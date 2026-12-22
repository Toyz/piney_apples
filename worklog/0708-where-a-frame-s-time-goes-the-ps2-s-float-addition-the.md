---
number: 708
title: Where a frame's time goes: the PS2's float addition, the shadows and the vertices
date: 2026-12-22
area: render, engine, test
files: crates/piney-game/src/session/tests/frame_times.rs, plans/modern.md, plans/rust-cleanup.md
started: 2026-12-22T12:55:41-07:00
took: 30m
---

# 708. Where a frame's time goes: the PS2's float addition, the shadows and the vertices

The first step of the modern pass's rendering plan (plans/modern.md) is to measure. In every scene the same few things cost, and the biggest was on nobody's list: the PS2's float addition, `ee::add`, is 29 to 41% of the game's step.

## How it is measured

`session::tests::frame_times` (ignored; a release build) reaches 20 scenes on the four discs: six Root Towns, two random fields of Delta with Kite hunting, a random dungeon each of Delta (type 0) and Theta (type 3), and ten boss fights from the boss's making. Each frame's step and its draw's encode (`Renderer::render`, which does not wait for the GPU) are timed apart in the thread's own CPU time, so what else runs on the machine does not count. `PINEY_TIMES=FILE` keeps a row a frame. The driver was lavapipe; the GPU's own time is not measured here. The machine is a Ryzen 9 9950X3D, so these are close to the best a player will see.

| scene | commands | vertices | step ms: median, p99 | encode ms: median, p99 |
| --- | --- | --- | --- | --- |
| Mac Anu (INF) | 83 | 179,730 | 2.82, 4.41 | 2.84, 6.85 |
| Dun Loireag (INF) | 129 | 230,334 | 3.08, 4.69 | 3.92, 8.11 |
| Carmina Gadelica (QUA) | 115 | 73,764 | 2.54, 3.99 | 2.73, 4.94 |
| Fort Ouph (QUA) | 104 | 149,301 | 1.12, 2.04 | 2.94, 5.21 |
| Lia Fail (QUA) | 80 | 188,112 | 1.72, 2.77 | 3.22, 6.13 |
| Net Slum, town 5 (QUA) | 49 | 22,620 | 0.67, 1.15 | 0.56, 1.20 |
| field, low (INF) | 428 | 89,958 | 2.52, 3.76 | 2.18, 3.62 |
| field, high (INF) | 447 | 77,922 | 2.27, 3.33 | 1.68, 3.08 |
| dungeon, Delta (INF) | 138 | 51,822 | 1.52, 2.53 | 1.02, 2.21 |
| dungeon, Theta (INF) | 123 | 38,874 | 1.88, 2.96 | 1.12, 2.24 |
| Skeith (INF) | 57 | 110,979 | 1.29, 2.35 | 1.85, 3.70 |
| Innis (MUT) | 153 | 107,607 | 1.36, 2.35 | 1.83, 3.61 |
| Magus (MUT) | 203 | 123,843 | 1.89, 4.99 | 1.93, 3.62 |
| Fidchell (OUT) | 112 | 119,778 | 1.09, 1.66 | 2.10, 3.80 |
| Gorre (OUT) | 82 | 112,569 | 0.96, 1.53 | 1.96, 4.78 |
| Macha (QUA) | 148 | 128,103 | 2.43, 3.67 | 2.71, 4.97 |
| Tarvos (QUA) | 208 | 124,113 | 2.46, 3.50 | 2.51, 4.36 |
| Kyvia, fourth (QUA) | 279 | 169,506 | 3.01, 4.33 | 3.89, 6.92 |
| Corbenik, first (QUA) | 214 | 124,821 | 3.11, 4.46 | 3.89, 8.05 |
| Corbenik, third (QUA) | 168 | 57,930 | 3.04, 5.16 | 1.23, 2.91 |

600 frames each. A second run gave the same commands and vertices frame for frame, and medians within 0.3 ms but for Corbenik's first form (2.37 and 2.37) and Kyvia (2.53 and 2.81), which ran 25 to 40% faster: the shared machine still shows through its caches and clock. Theta's row is from a later run, in which Delta's was 1.85 and 1.37. No scene has a frame that stands out later on in both runs (Corbenik's frames 587 and 588 took 28 and 21 ms of encode in the first and 2.9 in the second). The large ones are a scene's first (15 to 50 ms of encode, 6 to 40 ms of step), when its textures are uploaded, its pipelines made and its files read.

## Where the time goes

`perf record` on the same test with frame pointers, eight scenes, as shares of the step:

| | Mac Anu | Dun Loireag | Lia Fail | field | dungeon | Magus | Kyvia | Corbenik |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `field::ee::add`, itself | 37 | 38 | 36 | 33 | 31 | 41 | 40 | 29 |
| `vu0::apply`, with what it calls | 42 | 38 | 35 | 29 | 26 | 43 | 39 | 32 |
| `shadow::vu1::kicks` | 32 | 42 | 40 | 33 | 44 | 47 | 48 | 25 |
| `pose::Play::worlds` | 8 | 12 | 14 | 11 | 12 | under 2 | 2 | 22 |
| `town::water_st` | 28 | - | - | - | - | - | - | - |

The rows overlap: the shadows, the water and the posing are what call `apply` and `add`. Magus's and Kyvia's profiles are mostly the cutscenes before the fight, whose shadows are the same code. `add` works each sum in 128-bit integers, which no compiler makes cheap.

And of the draw:

| | Mac Anu | Dun Loireag | Lia Fail | field | dungeon | Magus | Kyvia | Corbenik |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `convert::mmat` | 44 | 42 | 39 | 44 | 39 | 51 | 41 | 54 |
| copying (libc's, all callers) | 32 | 39 | 40 | 24 | 27 | 25 | 36 | 26 |
| wgpu's encoder `finish` | 5 | 4 | 4 | 8 | 13 | 6 | 7 | 6 |

The copying is the frame's vertices moved from each mmat's list to the frame's, that list growing, and wgpu's upload: about 10 MB a frame in Mac Anu, several times over.

## What it says about the plan

- The list of suspects in plans/rust-cleanup.md section 5 was made by reading. Of it, posing done two or three times and the renderer's copying are real. The rest is small, counted over whole call stacks in the field with the most commands and in Corbenik's fight: cloning the frame's draws 0.5% of the step, every clone together 1.5%, dropping them up to 2.1%, the linear searches (`Vec::contains`) up to 2.3%, all allocation 1.6%.
- `ee::add` comes first: the same results by a shorter way help the step in every scene, whichever renderer draws.
- The shadow volumes' VU1 program and the vertices are what plans/modern.md already moves to the GPU, and they are the right things to move.

Two mistakes on the way, both caught by the numbers: the two dungeons first had identical counts, as `random_areas` gives the first type it finds and both servers have a type 0; and perf refused call stacks until told to leave the kernel's out (`--user-callchains`).

**Still unknown:**
- what the GPU itself takes a frame, and what NVIDIA's or AMD's driver adds to the encode: both need a run on a real one
