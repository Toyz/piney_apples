---
number: 805
title: Mods give, take and ask
date: 2026-12-26
area: script, save
files: crates/piney-rules/src/book.rs, crates/piney-rules/src/action.rs, crates/piney-rules/src/character.rs, crates/piney-mods/src/actions.rs, crates/piney-mods/src/questions.rs, crates/piney-battle/src/rules/item.rs, crates/piney-game/src/session/tests/gifts.rs, mods/small-quest/quest.lua, plans/modding.md
---

# 805. Mods give, take and ask

A player who read the page on mods wrote that they "can't put items into a
character's inventory, change or adjust their stats, give keywords", and asked for
a hook for an item used and a look at what a character has on. All of it is there
now, for the bundled rules, Lua and Rhai alike.

**Five actions of any hook.** `GiveItem` and `TakeItem` go through the game's own
`add_item` and `del_item`, so 99 of a kind, the bag's 40 places and the order of its
categories hold; `Gold`, `Raise` (the 18 lasting numbers of `ccSpcParam`, from most
HP to body) and `GiveWord`.

**Gold and stats cannot be written as they are asked for.** A frame of The World
works on its own copy of each member's record: `Combat::load_records` takes it from
the save as the frame begins, `store_records` writes it back as it ends, and a number
put into the save between the two is gone. So the book keeps such a gift and
`Book::settle` puts it in before the next frame, at every stage of the game.
`gifts_hold_in_the_field` has a drink used in story area 14: after 60 frames the
gold, Kite's most HP, Mia's attack and the keyword are there, and the fight's own
copy of Kite has the new most HP too.

**`ItemUsed`** hangs at the one door every use goes through, `ccUseItemRequest`
(gcmn 0x0057aa80): the menus, the quick slots, a rule's own use and a member's AI. It
says who, what, on whom and where.

**Eight questions** a script may ask at any hook: `bag`, `item_count`, `character`
(level, gold, stats, what they have on), `gold`, `has_word`, `word`, `word_text` and
`event_over`. They read a copy of the save made for the call; the save is 36 KB, so
that is no cost beside the call's own.

**A slip of [[794]] and [[796]] found on the way**: Rhai goes by how many values a
function takes, and every function of three was registered with two, so `note_item`,
`offer_item` and `heal` were there in Lua only. `both_languages_have_every_function`
now calls each function and question in both. No release had it.

The example mod **Small quest** uses all of it: a riddle by mail with the three
keywords of a field, a Health Drink used there, gold left, and a gift that is larger
for one who still has his first blades on. Quiet, Silent and Fertile Land have the
numbers 5, 23 and 37 on the American discs and on Japan's first and last.

**Still unknown:** nothing
