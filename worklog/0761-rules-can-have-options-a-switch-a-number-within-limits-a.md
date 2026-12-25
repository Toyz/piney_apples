---
number: 761
title: Rules can have options: a switch, a number within limits, a named choice
date: 2026-12-25
area: ui, engine
files: crates/piney-rules/src/setting.rs, crates/piney-rules/src/lib.rs, crates/piney-rules/src/hook.rs, crates/piney-rules/src/bundled/upgrade_hints.rs, crates/piney-fieldui/src/names.rs, crates/piney-launcher/src/app/rules_page.rs, crates/piney-launcher/src/app/widgets.rs
started: 2026-12-25T10:18:00-07:00
took: 28m
---

# 761. Rules can have options: a switch, a number within limits, a named choice

A rule can now have options of three kinds: a switch, a number within limits, and
one of a few named choices. Until now a setting was a default of `Bool` or `Int` and
a line of help; no bundled rule had one, the Rules page drew a number as bare text
with no ends, and a line was refused only for being of the other kind.

It came out of pull request 101's talk. Upgrade hints ranks two pieces by level and
then price, and its author would rather have stats decide, and nothing coloured
until a member is picked. Both are tastes, so neither is another rule or a switch in
the engine: they are settings of this one.

## What a setting is now

`Setting { name, label, help, kind }`, with `Kind::{Switch(bool), Number { default,
from, to, step }, Choice(&[Choice { name, label }])}`; the first choice is the
default. `Value` gained `Word(String)`, last in the enum, so what a save state wrote
before still reads. The kind says what it takes (`takes`), how a page steps it
(`step`, held at the ends; `cycle`, round) and how a refusal reads
(`upgrade_hints by takes level or stats`). A value kept from a version that took it
falls back to the default instead of reaching the rule. A rule reads its own with
`cx.switch`, `cx.number` and `cx.choice`.

`register` refuses a rule with a setting that no line could set: a name of two words,
one used twice, a choice called `on` (it would read as a switch's value), a default
out of range. The bundled rules are held to it by
`every_bundled_rules_settings_can_be_set`.

The Rules page draws them by the Settings page's own widgets, set in under the rule
and quieter while it is off; the stepper moved to `widgets::stepper` for both pages.
The console's `rule ID` now lists what each setting takes and does.

## Upgrade hints' three

- `by`, `level` (the default) or `stats`;
- `lists`, on: the bag, the shops and the other lists of everyone's things too; off,
  only the pages of one member's equipment;
- `lesser`, on: a piece lesser than the one worn is orange on a member's page. A
  worn piece the bag outdoes stays orange either way: that is an upgrade, not a
  lesser piece.

For `by` the `ItemNamed` hook's `Item` gained `adds`, everything the piece adds to
its wearer as the menus list it (`ccCharParamElement`), for any rule. What decides is
the rule's: a weapon by its physical attack, a wand by its magical, armor by its two
defences together, and what is equal by level, price and row as before.

The sum of both attacks was the first idea and is a bad one: Infection's Soul Blades
(level 12, 90 physical and -50 magical attack) would come under the Assassin of level 3
(40 and 20), though a Twin Blade strikes with the physical one alone.

Measured over the eight discs' 5,981 pieces, 220,958 pairs of one category and
different levels: the lower level is never the dearer (0), so price adds nothing to
level but an order within one; by the measure above the lower level is the stronger in
17,018 pairs (7.7 in 100; 3 to 15 a category on America's discs). Most stand against a
rare piece that gives something else, such as Infection's rare knives of level 4 with
990 accuracy and no attack. That is why level stays the default.

`the_upgrade_hints_go_by_level_or_by_stats` finds such a pair of knives in the disc's
own table and has the Equipment page colour it both ways.

**Still unknown:** nothing.
