---
number: 868
title: The game's own counters for a mod's people
date: 2026-12-28
area: script, ui
files: crates/piney-rules/src/menu.rs, crates/piney-fieldui/src/menus/own.rs, crates/piney-fieldui/src/menus/shop.rs, crates/piney-fieldui/src/menus/record.rs, crates/piney-mods/src/counters.rs, docs/port/counters.md, mods/pocket-haven/haven.lua
resolves: 819
started: 2026-12-28T16:38:49-07:00
took: 17m
---

# 868. The game's own counters for a mod's people

A mod's keeper can have the game's own counters: Kite sells there, leaves things with Elf's
Haven, takes them out again, or saves.

A mod could open the Buy and the Trade page with goods of its own (819), and no other. A town of a
mod's own then has shops that sell and do not buy, a storage nobody can reach and nowhere
to save. `open_page({ page = "Deposit" })` opens one of four: `SellMenu` (51), `RecordMenu` (53),
`ItemDepositMenu` (54), `ItemDrawMenu` (55).

They needed little. Such a page takes nothing from the list it was opened on except who the
target was, which it gives back as it closes. The rule's menu stands in that list's place, as it
does for Buy and Trade, and there the target is nobody (`MenuCtrl::target_again`). What is
sold, put in or taken out is told to the rule as an answer, as what is bought was
(`own::passed`, which the Buy page goes through now as well). A sale in the game's shops is
told to nobody new and the four pages are the game's to the bit without a rule.

`mods/pocket-haven` puts the last three into PERSONAL, so that a game can be saved in the
middle of a dungeon. That is the save a Recorder writes, and it loads on the desktop. It
has the rows' names from the disc, in either language. The list of them is not the same on
both: "Store Items" is `fieldui.elements.54` on America's four discs and 52 on Japan's, where 54 is
the row that feeds a Grunty.

`a_mod_opens_the_games_counters` does all three by the buttons in a field, on Infection,
Japan's Infection and Quarantine, and loads the save again.
`a_rule_is_told_what_is_sold_to_it` sells two drinks to a rule, on Infection and Japan's
Outbreak.

**Still unknown:**
- whether a mod wants the pages behind a target too, the Chaos Gate's above all
