---
title: How much is carried
status: solid
volumes: all
covers: piney_rules::carry (Limit, Goods, Room, room), the action CarryLimit, Cx::room_for, piney_rules::hook (SettingsChanged), piney_fieldui::room (room_for, refusal), piney_mods::limits, mods/light-bags
worklog: 853, 877
---

# How much is carried

Not the game's. The game lets anyone have 99 of an item, and 40 kinds of them. A [mod](mods.md) can keep
that lower: for one item, for each item of a kind, or for a whole kind together, and for Kite, one
of the others or everybody.

```lua
function settings_changed()
    -- Nobody carries more than 20 Health Drinks,
    carry_limit({ cat = 10, id = 0, most = 20 })
    -- nor more than 10 of any one scroll,
    carry_limit({ cat = 11, most = 10 })
    -- and Kite 15 weapons and pieces of armor in all.
    carry_limit({ member = 0, cats = { 0, 1, 2, 3, 4, 5, 6, 7, 8, 9 }, together = true, most = 15 })
end
```

| | |
| --- | --- |
| `cat`, `id` | the one item: its category, 0 to 14, and its number there |
| `cat` alone, or `cats`, a list | every item of these categories |
| `together` | `true` for all of them in one count, and not each by itself |
| `member` | whose bag it is, by the character's number, 0 for Kite; left out for everybody's |
| `most` | how many. Left out, what the mod has said of the same items and the same one is taken back |

What is said stands until the same mod says otherwise or is switched off. It is not in the save: say
it at `settings_changed`, which comes as the rule comes on, as a game is begun or loaded, and with
every change of the rule's settings. Of several limits on an item the tightest counts, those of other
mods too.

**Nothing is taken away.** One who has more already keeps it, and is given no more until there is
room again. What is worn is not in the bag, and a piece taken off always goes in it. A key item
(category 15) is the story's and always fits, as does what the story gives, and what a mod gives
with `give_item`.

## Where it counts

Wherever the game looks at its 99, and in the game's own words, with the limit's number in them:

| | |
| --- | --- |
| a chest, a drop, what a Data Drain leaves | "You already have 20 Health Drinks": it is not taken |
| a shop | no more can be chosen than there is room for |
| Elf's Haven | likewise as things are withdrawn. It keeps 99 of a thing itself, as ever |
| a trade | not made where Kite would have too many after it: what he gives makes room for what he gets |
| a gift | the member takes as many as the limit has room for, and none where they have too many. The game's own 99 keeps nothing back: what is past it is sold for them. A book is read at once, and always taken |
| the others' own supplies | they buy no more than the limit as they come back to a town |

A member who trades for more than they can carry sells the rest in a town, as the game has it with
the hundredth.

## Whether there is room

`room_for(member, cat, id)` says how many more of an item one can be given, 0 where there is no
room: with nobody's limit, what is left of 99. It does not look at the 40 kinds. `item_shown`
has in its `room` whether both let the item in.

[mods/light-bags](../../mods/light-bags) has a limit for the drinks and the potions, one for each
scroll and one for the equipment together, all set on the launcher's Mods page.
