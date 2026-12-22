---
number: 709
title: The PS2's float arithmetic in doubles, the same to the bit and the step 9 to 23% shorter
date: 2026-12-22
area: engine, render, test
files: crates/piney-data/src/field/ee.rs, crates/piney-data/src/vu0.rs, crates/piney-desktop/src/draw/shadow/vu1.rs, crates/piney-world/src/ee.rs, crates/piney-world/src/town/mod.rs, docs/engine/field.md, plans/modern.md
started: 2026-12-22T13:26:31-07:00
took: 1h 53m
---

# 709. The PS2's float arithmetic in doubles, the same to the bit and the step 9 to 23% shorter

[[708]] found the PS2's float addition to be 29 to 41% of the game's step. It is now worked out in doubles instead of in 128-bit integers, with every result the same to the bit, and the step is 9 to 23% shorter.

## Why a double is enough

An EE float is 24 bits of mantissa with an exponent from 1 to 255, no denormals, no infinities, and every result truncated toward zero. A double has 53 bits and a wider exponent, so it holds any of them exactly, 2^128 and up included. What each operation needs beyond that:

- **Product.** 24 bits by 24 is 48: exact, then truncated.
- **Quotient and square root.** One that is not itself a 24-bit number is at least 2^-24 of a last bit away from any, and the double is wrong by at most 2^-29 of it. It never rounds onto one, so truncating it gives what truncating the exact value does.
- **Sum.** Exact while the exponents are within 29 of each other. Past that the double may round, but stays on the right side of the larger operand, except when the smaller has the other sign and is lost whole: the exact sum is then just under the larger operand and truncates to the float below it, while the double gives the operand itself. That is the one case to mend: when the sum equals an operand and the other is not zero and has the other sign, the double's bits go down by one before truncating.
- **`rsqrt`** is a quotient by a root, and what the double drops of the root carries into the quotient. The margin above does not cover that, so it stays in integers.

Overflow holds at the largest float and underflow gives a signed zero, both on the way back to 32 bits.

## Four at a time

`Wide` is four such doubles, for the chains that make most of a frame (`vu0::apply`, `mul_matrix`): it truncates after each operation, as the VU does, but stays in doubles between them, and it uses masks where the scalar code branches, so the compiler works the lanes side by side. `Rows` is a matrix converted once, for the callers that put many points through one: the shadow volumes' VU1 program and Mac Anu's water.

| operation | before, ns | after, ns |
| --- | --- | --- |
| `ee::add` | 4.68 | 3.37 |
| `ee::mul` | 1.71 | 2.01 |
| `ee::div` | 4.15 | 1.95 |
| `vu0::apply` | 75.6 | 26.4 |
| `vu0::mul_matrix` | 299.5 | 90 |
| `vu0::vsub` | 17.8 | 8.1 |

A single product is slightly slower than it was. Inlining attributes, forced or not, gained nothing more and were left out.

## In the game

Two builds take turns, five runs each, and each frame keeps its best time: runs minutes apart cannot be compared on a machine in use (unchanged code moved by 7 to 18% between them).

| scene | step before, ms | after, ms | |
| --- | --- | --- | --- |
| Mac Anu (INF) | 2.69 | 2.17 | -19% |
| Dun Loireag (INF) | 3.49 | 2.70 | -23% |
| field (INF) | 2.00 | 1.72 | -14% |
| dungeon (INF) | 1.54 | 1.40 | -9% |
| Corbenik (QUA) | 1.93 | 1.56 | -19% |

The commands, vertices and uploads of every frame are the same. The draw's encode, whose code did not change, read 1 to 9% slower in the same runs.

## That nothing changed

The integer versions are kept in the tests as the reference (`field::ee::tests::exact`). `doubles_give_what_the_integers_do_at_the_edges` takes the exponents' ends and the signs in every pairing, `doubles_give_what_the_integers_do` two million generated pairs, three in four with exponents within 63 of each other so that sums cancel, carry or lose an operand; `doubles_give_what_the_integers_do_everywhere` (ignored; a minute or so on a release build) takes every one of the 2^32 floats through the one-operand functions and four billion pairs through the rest. Each compares the four-lane version too. With the sum's one-bit step taken out, three of the tests fail. `vu0::tests::apply_is_its_operations_one_by_one` holds `Rows` to the single operations.

The test suites of the fourteen crates that use the arithmetic pass (1,188 tests). Thirteen scenes a disc (title, desktop, two Root Towns, a field, a dungeon, story starts and others) were drawn by the build before and the one after on the CPU driver: 1,928 pictures over the four discs, none different. A first round had compared nothing on the three later discs and still counted no differences: the old build ran in a worktree without `work/`, found no tables and stopped, and the story scenes asked for Infection's starts. The script now asks for each disc's own.

Nineteen harnesses were run against the original code, the ones that lean on this arithmetic, 35 runs in all and every one passing: eleven of them on Infection and Quarantine (the VU programs, the shadows, the animation, fields, dungeons, the world, the battle, the event camera), the rest on one to three discs. They are not the full sweep, which has not been run since [[705]].

**Still unknown:** why the encode of the draw reads 1 to 9% slower between the two builds, its code being the same: the machine's noise, or where the linker put it.
