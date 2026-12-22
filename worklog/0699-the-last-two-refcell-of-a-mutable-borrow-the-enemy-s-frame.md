---
number: 699
title: The last two RefCell of a mutable borrow: the enemy's frame and the boss's field
date: 2026-12-21
area: battle, world, build
files: crates/piney-battle/src/boss/mod.rs, crates/piney-battle/src/enemy/races.rs, crates/piney-battle/src/enemy/ai.rs, crates/piney-world/src/combat/boss.rs
started: 2026-12-21T17:24:56-07:00
took: 45m
---

# 699. The last two RefCell of a mutable borrow: the enemy's frame and the boss's field

No `RefCell<&mut ..>` is left in the workspace. Behaviour is unchanged.

`enemy::races::WorldFrame` wrapped the world so that `ai::init_enemy` could
take a `&dyn Frame`. It read the frame once, for `posP`, so it now takes that
position.

`combat::boss::FieldView` shared the collision list with two closures in
`boss::Cx`: `collide`, the push on the boss's own body, and `land`, the
ground under a place. Both are now methods of `boss::Field`, `push` and
`land`, so `FieldView` holds the one `&mut Hits` and the two closures are gone
from `Cx`.

Only Innis's breaking mirror (`Mirror::mbreak`) asks for the ground. The
`land` closures the constructor and ten of the probes passed were never
called.

What a field with nothing in it does (a switch sets `sw`, nothing is touched)
was written out by `NoField` and by eight other implementations. It is the
trait's default now. The Kyvia probe's collision list implements `Field`
itself, without its own `RefCell`.

## Checks

`cargo clippy --workspace --all-targets` is clean. piney-battle's 163 tests
and piney-world's 140 pass, and piney-game's 43 boss session tests (40 more
are ignored ones and were not run). 15 harnesses were run on four volumes:
Skeith and each later boss (Corbenik's three forms), enemy_ai, spawn, foe
and world. All pass; 28 of the 60 runs are a boss on a volume without it and
test nothing, so 32 count.

**Still unknown:** nothing. Section 3 of plans/rust-cleanup.md is done as far
as its `RefCell`s and parameter structs go; section 4, errors and panics, is
next.
