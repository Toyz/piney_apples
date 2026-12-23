---
number: 714
title: The viewer's window picks animations and hides pieces
date: 2026-12-22
area: tooling, render
files: crates/piney-viewer/src/pick.rs, crates/piney-viewer/src/main.rs, crates/piney-viewer/src/mesh.rs
took: 25m
---

# 714. The viewer's window picks animations and hides pieces

The viewer could already show an animation the game never plays, but only by
its number and only in `--shot`: its window dropped `--anime`, `--model`,
`--time` and `--placed-only`. A boss's file also opens inside its sky dome, so
the window showed the dome's wall and not the boss.

- `--anime`, `--model` and the new `--hide` take a number from 0 or part of a
  name, in the window as in `--shot`: `--anime mag2`, `--hide dom,sky`. A name
  the file does not have is reported with the names it does have.
- H in the window hides the largest model shown (the diagonal of the box round
  its vertices); pressed again it takes the next. U brings them all back. A
  model kept alone (M, `--model`) has nothing to hide.
- What is picked is one type, `Pick`, for the window and `--shot`. The files
  merged in with a town keep its hidden names and not its numbers, which
  count that file's own models.

`a_boss_without_its_sky` (piney-viewer) holds it on Corbenik's file, `x81` on
Quarantine: whole, the largest model is one of the domes; with `ex8dom` hidden
the boss is left, posed by the animation asked for. In a window on the same
file H took 67 models to 66 and then 65, U brought back 67, and A went on to
the next animation.

**Still unknown:** nothing.
