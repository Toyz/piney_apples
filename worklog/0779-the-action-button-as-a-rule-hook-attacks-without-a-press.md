---
number: 779
title: The action button as a rule hook: attacks without a press for each (GH 91)
date: 2026-12-26
area: battle, world, tooling
files: crates/piney-rules/src/bundled/keep_attacking.rs, crates/piney-rules/src/hook.rs, crates/piney-world/src/rules.rs, crates/piney-world/src/event/talk.rs, crates/piney-world/src/world.rs, crates/piney-battle/src/rules/flow.rs, crates/piney-game/src/session/tests/keep_attacking.rs
started: 2026-12-26T06:48:42-07:00
took: 1h 5m
---

# 779. The action button as a rule hook: attacks without a press for each (GH 91)

Issue #91 asks to attack without a press for every blow: while the button is
held, or from one press to the next. Both are one rule with an option, on a
hook that is about the button and not about attacking.

## The hook

`ccThGameCtrl` reads the action button once a frame, last of its buttons, after
a row of tests: no menu up, no skill running that bars it (`ccSkillCheck` 2 or
more), no event leading Kite, Kite not held or down (`Targeting::frame`).
`ActionButton` is asked there on every frame that comes so far with operation 9
open, whether the button is pushed or not, and `Push(on)` says whether it
counts as pushed. What then happens is the game's: a foe gets a blow if none
is running, a box its menu, a person is spoken to. An event that waits for the
player's blows (`player_skill`, the first field's lesson) reads the confirm
button by itself and asks the same hook.

The rules are told the target, whether a blow would land on it from where
Kite stands, whether one of his still runs, and whether there is a fight.
`Target` has a kind more, a foe by its table and row, and the function that
names a target moved from piney-game's `Operate` hook to piney-world, where
both use it.

Whether the button may be used is asked with `may_operate`, which notes
nothing: `CheckOperate` also remembers the operation the player tried, and a
rule that only looks must not leave that behind.

## The rule

**Keep attacking**: Hold, or Press to start and stop. It pushes the button only
while a foe is the target, in reach, with no blow running: that is the first
frame on which the game would take a press, so the blows come as fast as by the
quickest hand and no faster. Kite walks as ever between foes. By presses, the
second press is no blow, and the end of the fight ends it too.

A foe that has just fallen first counted as in reach, as only the distance was
asked. The rule then pushed on every frame, each push fixed the target again
(`cmndTargetFix`), and Kite's aim stayed on the fallen goblin until it was gone,
where the game lets it go at once. `flow::in_reach` now asks what
`ccPlayer::CheckNote` (INF gcmn.prg:0x0059c300) asks before a hit: listed, alive,
HP left, within 450 on the ground to its edge.

## Checked

`session::tests::keep_attacking`, at the first field's goblin: the button held
for 200 frames is one blow, and with the rule a row of them until it is let go;
one press gives them for 400 frames; a second press at frame 150 and none starts
after it; a goblin felled with the button still held is no longer the target.
The unit tests of `bundled::keep_attacking` have the cases one by one.

**Still unknown:** nothing
