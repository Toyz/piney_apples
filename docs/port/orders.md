---
title: Orders to the party
status: solid
volumes: all
covers: piney_rules::hook (PartyOrder, Command, Row::Order), the actions OrderParty and Note::Order, Book::take_order, piney_mods::orders, piney_fieldui::menus::order, AreaMode::rules_order, World::may_open_chat, mods/standing-orders
worklog: 849
---

# Orders to the party

Not the game's. The CHAT menu tells those with Kite what to do. A [mod](mods.md) can give
the same orders without it, and the rule **Quick slots** puts them on two buttons: hold a
shoulder button over a row of CHAT, of a member's own orders or of their skills, press a
face button, and in play the two give that order.

## Giving one

```lua
function fight_began(e)
    if #e.party > 1 then
        order_party({ order = "Skills" })
    end
end
```

`order_party` can be called at any hook. The order is given as soon as the player could open
CHAT: not in a scene, under a menu or in the saddle, but well while Kite is asleep or down, as
in the game. He says his line, the others answer theirs, and no menu comes up.

| field | |
| --- | --- |
| `to` | whom it is for, by the character's number, as in `e.party`; everyone with Kite where it is left out |
| `order` | one of the names below |
| `skill` | in its place, a skill to use by its number, the row of `battle.skill` ([tables.md](tables.md)) |

| `order` | in CHAT | where |
| --- | --- | --- |
| `"Skills"`, `"FirstAid"`, `"Weaken"`, `"Strengthen"`, `"NoSkills"`, `"Attack"`, `"Magic"` | the first page | a field or a dungeon |
| `"Ocarina"` | the same page, in a dungeon | where the page has it |
| `"WonderBattle"`, `"UnionBattle"`, `"FollowMe"`, `"Recover"` | the strategies | a field or a dungeon; `"FollowMe"` in a town too, where it is "Everyone gather!" |
| `"Scatter"` | the town's second | a town |
| `"Target"`, `"Assemble"`, `"Standby"` | a member's own | a fight |
| `skill` | a member's own | a field or a dungeon |

CHAT has the first pages for everyone and the rest for one member at a time. Here each can go
to either: `{ to = 1, order = "Attack" }` is for Mia alone, and `{ order = "Target" }` sends
everyone after one foe. A strategy for one member leaves the party's, which the save keeps, as
it is. Of a skill for everyone, those who have it and the SP use it.

## Whom on

A skill and `"Target"` need somebody. At `chord` in play the game asks, in the list it has for
this, unless `unasked()` is called too. Anywhere else, and with `unasked()`, it is the one the
action button is on, or the first the list would have: for a skill that heals or strengthens,
Kite.

## When it is not given

Why not is told at the side of the screen: nobody is with Kite, the member is not, is down, does
not have the skill or the SP for it, nobody is in reach, or the order is not one for this place.
The words are CHAT's where it has some. `e.party` has the HP and SP of each, to ask first.

## Over the menu, and shown

At `chord` and `button_held`, `e.on` is `{ what = "Order", to, order }` over such a row; for a
skill `order` is `{ what = "Skill", value }`. `order_party`, `offer_order` and `note_order` take
that table as it is, so that a mod can keep one and give it later:

| function | at | |
| --- | --- | --- |
| `offer_order(button, order)` | `button_held` | what this face button does: the order in Kite's words, grey when it could not be given now |
| `note_order(order)` | anywhere | the same words as a line at the side |

[mods/standing-orders](../../mods/standing-orders) tells the party what to do as a fight
begins, and to heal when one of them is badly hurt.

## For the port

The order goes the way of a use from Quick slots (`menus::quick`): CHAT is asked for without its
window and gives way on its first frame to the giving (`menus::order`), or to the list that asks
whom on (73), which ends on it with Cancel. CHAT's own rows give theirs through the same
function, so a slot's line and a menu's cannot come apart. `World::may_open_chat` is the test of
CHAT's button in `ccThGameCtrl`, which comes before those of a held and a fallen Kite.

`session::tests::party_orders` gives orders from CHAT and from their slots on all eight discs and
compares what Kite says and what the two with him then have to do; refuses in a town, for one
who is elsewhere, is down or has no SP; gives one with Kite asleep; and plays the example.
