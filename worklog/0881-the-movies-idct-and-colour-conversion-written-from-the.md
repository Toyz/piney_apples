---
number: 881
title: The movies' IDCT and colour conversion written from the standards
date: 2026-12-29
area: video
files: crates/piney-mpeg/src/idct.rs, crates/piney-mpeg/src/csc.rs, crates/piney-mpeg/src/decoder.rs, crates/piney-mpeg/tests/ffmpeg.rs
started: 2026-12-29T12:25:52-07:00
took: 47m
---

# 881. The movies' IDCT and colour conversion written from the standards

The MPEG decoder is ours, and that was to be said in public. Looked at first, in two places it was
not:

- **`idct.rs`** went step by step as ffmpeg's "simple IDCT" does, which is under the LGPL: its
  constants with their names, its shifts, its rounding folded into the first coefficient. Entry [[49]]
  says "in ffmpeg's integer arithmetic", and it was taken for that reason, to be equal to ffmpeg's
  pictures to the bit.
- **`csc.rs`** named a function of PCSX2 as where it had the colour conversion from, which is under
  the GPL.

Both were in every release up to 0.1.19-beta.1. They are written anew, from the standards alone.

## The inverse DCT

It begins at the formula of ISO/IEC 13818-2's Annex A. A coefficient's worth at a sample is a table
made from seven cosines as the program is compiled, a row or a column is its even half and its odd
half, and nothing is rounded before the sample is done. With a root of two in every cosine the first
and the fourth are whole numbers, so that a flat block is exact and its halves are true halves.

A row with nothing in it is passed over. That is all there is of a shortcut.

## The colours

The five numbers of the conversion are BT.601's own, from its weights of red and blue and the studio
range, and are now worked out from these. All 16,777,216 colours come out as they did.

That each product is cut to half a level before the sum is rounded cannot be had from BT.601. It is
how PCSX2 has the hardware, it is not measured, and [the page](../docs/formats/pss.md) says so.

## What it is worth

| | before | now |
| --- | --- | --- |
| against IEEE 1180's reference | within 1, as it asks | the same but for 74 of 3,840,000 samples |
| the seven movies against ffmpeg | equal to the bit | 61 dB and better in every picture, no sample more than 5 off |

Being ffmpeg's to the bit was never what the console shows: the IPU has its own rounding, and that is
not documented. The tests hold the count and the order of the pictures and how far they may be off.

## The rest of the tree

Searched for the names of emulators, of ffmpeg and of other decoders. The rest of the decoder goes by
the standard, section for section, with the code tables as it prints them. Four facts about the
hardware were read in PCSX2's source in September and are a line each, named where they stand: how
the SPU2 rounds its ADPCM ([[243]]), what the EE's `div` by zero leaves ([[58]]), what a V2 unpack puts
in z and w ([[244]]) and the merge circuit's 255 ([[340]]). The SPU's tables are from psx-spx, which is
a description of the hardware. ffmpeg stays as a program the tests run beside ours.

**Still unknown:** how the IPU itself rounds its inverse DCT, and whether it cuts the colour
products as said. Neither is documented.
