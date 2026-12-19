---
number: 664
title: The game's heap follows the disc's timing, not only the play: the heap-model lift cannot be the game's for any history
date: 2026-12-19
area: engine, decomp, tooling
files: crates/piney-eemu/examples/ee_run.rs, crates/piney-eemu/src/sys.rs, docs/engine/heap.md, plans/rust-cleanup.md
started: 2026-12-19T10:17:51-07:00
took: 7m
---

# 664. The game's heap follows the disc's timing, not only the play: the heap-model lift cannot be the game's for any history

The clean-up's heap item ([[436]], [[439]], [[602]], [[614]] left it) asked for one heap model fed by every allocation and free the game makes, so that every word a constructor leaves unwritten is the game's for any history. That cannot be met as written. The game's heap is not a function of the history: it also follows when the disc's sectors arrive.

## Who hands out blocks during a load

`ee_run` on Quarantine from power-on, 3,000 vblanks, `EE_HEAP` and `EE_TRACE` (4.7 s): 30,623 handouts, 21,669 frees and 137 cuts, from 147 return addresses in 76 functions. The asset pipeline dominates: `ccRingBufferTh::OpenData` 12,120, `ccUngzip::huft_build` 5,556, `ccStream::Decode_Mmat01` 1,787, `Decode_ExtObj` 1,342, `ccAnmChunk::ConvLCNum2ALCNum` 1,308, `__nwa` 1,161, then the other `Decode_*` and animation-control set-ups.

They come from several threads. While a file loads, two of them alternate: the loader (`ccFileListLoad`, running the `ccStream` chunk decoders) and the ungzip thread (`ccUngzip::Decode` with its 0x8010 window, `huft_build` with its tables). Of the decoders' handouts, 6,333 are made while an ungzip block is held, so where they land depends on how far the ungzip thread has got. The two take turns as the sectors arrive. `ccCdStRead` (INF SLUS_202.67:0x00159a40) breathes while `sceCdStatus` says 1, then calls `sceCdStRead` in blocking mode (a2 = 1), so the reading thread sleeps until its sectors come and the other runs meanwhile. Every streamed read in the run was blocking. `ccCdvd::Read2` (0x001598a0), the other path, spins on `sceCdSync(1)`.

## A read a vblank late

`ee_run`'s disc answered every read at once. `EE_CD_JITTER=seed` now delivers about half the streamed reads at the next vertical blank instead, with the thread asleep meanwhile (`Sys::wait_vsync`, the hook returning `Hooked::Wait`). The inputs are the same:

| run | handouts | first placed elsewhere | held at vblank 3,000 | at other addresses |
| --- | --- | --- | --- | --- |
| reads at once | 30,623 | - | 9,333 | - |
| seed 1 | 30,528 | the 82nd (a `0x8010` window against a `0x1a0` decoder block) | 9,333 | 8,552 |
| seed 2 | 30,523 | the 484th (`0x1a0` at 0x9dba90 against 0x9e5420) | 9,333 | 8,621 |

The same blocks are held at the end, nearly all of them at other addresses. A real drive's timing is not set by the player: a seek's length and where the disc is in its turn when the request comes are not tied to the frame. So the layout after a load, and with it Gorre's and `ccBoss08`'s `m_exit`, Tarvos's phantom's first view and the shadow check's `vf21`, follows from the drive as well as from the play. A one-vblank delay is a model, not a measured drive. That the console's own runs differ from each other is an inference from it, not something measured on a PS2. What the model does show is that the layout is sensitive to read timing at this grain.

## What it means for the port

The plan's wording ("the game's for any history") names no single answer, so the lift cannot be built to it. Two ways remain:

- Keep what the port has: `HEAP_EXIT`, `BOSS08_HEAP_EXIT` and `PARTY_VA`, each one history's outcome under eemu's drive, now documented as one drive timing's outcome among many.
- Model eemu's drive (every read at once) exactly: a shadow heap that every port object feeds with the game's sizes, in the game's order and across its threads' turns, plus the bytes each owner writes (decoded meshes, blit buffers, clump objects). That matches no console exactly either, and it reaches into every crate.

That choice is the maintainer's, so the item stays open with this entry's finding beside it. docs/engine/heap.md has the section "The disc's timing decides it too".

**Still unknown:** which way the maintainer takes the heap lift: keep the one-history words (HEAP_EXIT, BOSS08_HEAP_EXIT, PARTY_VA) as one drive timing's outcome, or model eemu's drive (every read at once) at the cost of mirroring every handout in the port
