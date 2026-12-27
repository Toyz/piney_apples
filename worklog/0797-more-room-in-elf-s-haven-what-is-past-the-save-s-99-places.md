---
number: 797
title: More room in Elf's Haven: what is past the save's 99 places is kept beside it
date: 2026-12-26
area: ui, save
files: crates/piney-rules/src/haven.rs, crates/piney-rules/src/bundled/more_room.rs, crates/piney-rules/src/sidecar.rs, crates/piney-fieldui/src/storage.rs, crates/piney-fieldui/src/menus/shop.rs, crates/piney-game/src/session/tests/shops.rs
started: 2026-12-26T17:21:51-07:00
took: 20m
---

# 797. More room in Elf's Haven: what is past the save's 99 places is kept beside it

Issue #92 asks for more room in Elf's Haven. The storage is `plItemList`, 99
`ccItemList` at save +0xb70 on every volume, and the PS2 save has no place for
a hundredth, so what is past the 99 has to be kept outside the save.

## The hook

`StorageListed` tells a rule what the Haven keeps, on every page that shows it
or counts it, and `Room(kinds)` is the one answer: how many kinds find room. The
bundled rule **More room at Elf's Haven** (off by default) says 300, or 150 to
950 by its setting. A script has `storage_listed` and `room(n)`.

The first design had three hooks (what is listed, stored, withdrawn) and the
rule keeping the extra items in its own state. It was dropped before it was
built: a rule turned off, or two rules at once, would have hidden or lost items.
Now the items past the 99 belong to the port (`piney_rules::haven::Beside`, in
the `Book`), and a rule only says how much room there is. Turned off, nothing
more goes in and everything there can still be taken out.

## Where an item is

- Store fills the save's places first, then goes beside the save.
- Withdraw from the save frees a place, and the first item beside it in
  `AddItem`'s order moves in. The save always has the 99 it can hold.
- The save editor may free places, or add a kind that is beside the save too.
  Opening a page of the Haven settles both: the counts are added, up to 99.
- The slot's sidecar has them as `haven`, left out when empty, so the files of
  players without the rule are byte for byte what they were. An older version of
  the port reads such a file and drops the list at its next save.

`pl_item_list`, the counts at the top of the item pages, the refusals and the
Ryu Book's Item List (`registry::count`) read one list, the save's and the rest
together. With nothing beside the save that is `plItemList` place by place, as
before. The counts take three digits once the room does.

Two copies of the counts' drawing (`counts` in shop.rs, `counts_disp` in item.rs)
were the same code and are one now.

## Checks

`haven::tests` (the save's places first, a freed place filled again, a save
edited elsewhere), `sidecar::tests::a_sidecar_is_its_slot_s_alone` (the list
written, restamped, absent when empty), and `session::tests::shops` on
Infection, Quarantine and Japan's Vols. 1 and 3: with 99 kinds in, Store refuses
as the game does; with the rule on the hundredth goes in; with it off again it
comes out by Withdraw; and one of the save's own taken out lets it into the save.

**Still unknown:** nothing
