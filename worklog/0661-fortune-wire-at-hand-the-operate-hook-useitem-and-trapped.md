---
number: 661
title: Fortune Wire at hand: the Operate hook, UseItem, and trapped boxes from portals and fallen enemies
date: 2026-12-19
area: battle, ui, volumes
files: crates/piney-rules/src/hook.rs, crates/piney-rules/src/action.rs, crates/piney-rules/src/bundled/fortune_wire.rs, crates/piney-fieldui/src/menus/target.rs, crates/piney-fieldui/src/menus/mod.rs, crates/piney-game/src/area.rs
started: 2026-12-19T00:00:23-07:00
took: 18m
---

# 661. Fortune Wire at hand: the Operate hook, UseItem, and trapped boxes from portals and fallen enemies

Issue #86 asked for the Fortune Wire to be used on its own when a trapped
chest is opened. A first reading said only the tutorial's chest is ever
trapped, and was wrong: it looked only at the boxes the dungeon setters place
(`SetItemBox`, the story rows, `EntryBreakObject`). Two other entry creators
make boxes, and half of theirs are row 1 (Risky Treasure, base type 0x8000):

- `ccEntryCtrl::entryCircleObject` (INF gcmn.prg:0x00430360, MUT
  0x00445cf0, OUT 0x00440b70, QUA 0x00333480): an opened portal whose entry
  has `param[1]` -1 gives a gimmick instead of enemies when
  `(ccRand() & 7) == 3`, and a gimmick with `param[2]` -1 is row
  `ccRand() & 1`.
- `ccEntryCtrl::entryEnemyObject` (INF 0x00430250, MUT 0x00445be0, OUT
  0x00440a40, QUA 0x00333350): a dead enemy whose entry's `param[2]` is not
  0 (a portal's, whose entries are made with `param` all -1; never an
  event's) leaves a box when `(ccRand() & 3) == 0`, row `ccRand() & 1`.

Both were disassembled on all four volumes: the same constants (`andi 0x7`,
`li 3`, `andi 0x1` in the first; `andi 0x3`, `andi 0x1` in the second); OUT
and QUA's are 20 to 24 bytes longer only by the compiler's switch layout. The
port already had both (`piney-battle` entry.rs), so nothing was missing from
play; docs/engine/field-ui.md's table of what places rows 0 and 1 said
otherwise and is corrected. The lesson for later answers: "the game never
does X" needs every caller of `entryObject`, not one setter.

## The rule, on generic hooks

The first cut had a `TrapBoxOpened { trap, wires }` hook; that bakes one
situation and the inventory into a view. What landed instead:

- `Hook::Operate { target, menu }`: the action button on any target,
  `CheckOperate(9)` passed and no event taking it, before its menu opens
  (`Area::talk`'s `TalkRequest::Menu`). `Target` is an object by
  `ObjectKind` (the base type's menu, `ObjectKind::of_flags` over the same
  bits as `ccThGameCtrl`'s table), its gimmick row and trap (`Trap` from
  the `skillID`: 1, 156, 162), a member, an NPC, or flags.
- `Action::UseItem { cat, id }`: the item used on the target in place of the
  menu, as Items then Target use it. The port checks the bag and that the
  Target menu would list this target for the item (`candidates`, the
  wire's test being base type 0x28000 within 7000 and in view), so a rule
  never needs to know the inventory and can never use what the player
  lacks. The menu asked for still opens; on its first frame the handler
  gives way (`MenuCtrl::use_instead`, `menus::target::use_instead`: TargetFix,
  `del_item`, `ccUseItemRequest` with `Resume::AtOnce`). With no rule
  listening `use_instead` stays None and every menu runs as before.
- `fortune_wire` ("Fortune Wire at hand", off by default): `Operate` on a
  `TrappedBox` answers `UseItem(13, 0)`.

Tests: `the_rule_uses_a_fortune_wire_on_a_trapped_box` (story 4's first
room, a row 1 box with trap 0 put by `World::put_box`, the action button
alone: the wire's use is called, one wire gone, Kite's HP never drops, menus
33 then 32 then 29, the untrapped twin opened from the danger list) and
`the_rule_without_a_wire_opens_the_box_as_it_is` (menus 33 and 29, the trap
goes off); `a_trapped_box_asks_for_the_wire_only_with_the_rule_on` in
piney-rules. The existing `the_fortune_wire_disarms_a_trapped_box` and
`a_trapped_box_opened_as_it_is_goes_off` still pass.

The rule has no Settings row: `rule.fortune_wire = on` in settings.toml or
the console's `rule fortune_wire on`. A launcher page listing every rule from
its manifest comes next and replaces per-rule rows.

**Still unknown:** nothing
