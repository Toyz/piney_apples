---
number: 849
title: Orders to the party without the CHAT menu
date: 2026-12-28
area: ui, world, tooling
files: crates/piney-fieldui/src/menus/order.rs, crates/piney-fieldui/src/menus/quick.rs, crates/piney-fieldui/src/menus/chat.rs, crates/piney-fieldui/src/menus/chat_member.rs, crates/piney-game/src/mode/area/chords.rs, crates/piney-rules/src/hook.rs, crates/piney-rules/src/book.rs, crates/piney-mods/src/orders.rs, mods/standing-orders/orders.lua
started: 2026-12-28T07:28:23-07:00
took: 1h 11m
---

# 849. Orders to the party without the CHAT menu

Asked for on issue #87: orders to the party on the quick slots, "R1+X = Mistral use Rai Don!" or
"L1+O = Everyone use Skills!". The slots take what is under the cursor of a page, so CHAT's rows
had to become something a rule can be told of and can give back: `piney_rules::hook::PartyOrder`,
whom it is for and one of sixteen commands or a skill.

## One way to give an order

CHAT (menu 3) had three arms of its own for its pages, each with its number, its words and its
requests, and a member's orders (71 to 73) their own again. The pages' orders now go through
`piney_fieldui::menus::order`: `listed` says which one a row is, `known` its number for
`RequestChatCmd` and its row of `chatMenuStr`, `line` what Kite says, `whom` who gets it or why
nobody does, `give` sends it. CHAT's OK calls `give`; so does an order without the menu. A slot's
line and the menu's are the same bytes because they are made in the same place.

Without the menu it goes as a use from a quick slot does (`menus::quick`): CHAT is asked for
without its window and gives way on its first frame. A skill or a foe to attack needs a target:
the game's own list (73) comes up from there, and Cancel ends it.

## While Kite can do nothing

`ccThGameCtrl` tests CHAT's button before it looks at whether Kite is held or down
(`Targeting::step`, the test of operation 10 stands above those of `cond.held()` and `cond.dead`),
so the game lets a sleeping Kite call for first aid. The chords were only heard where PERSONAL
could be opened, which comes after. `World::may_open_chat` is the earlier test, and there a chord
gives an order and nothing else.

## For mods

`OrderParty` works at every hook: at a chord as a use, anywhere else the order waits
(`Book::take_order`) for the first frame CHAT could be opened in. Scripts have `order_party`,
`offer_order` and `note_order`; a row out of a hook's view can be handed to them as it is. The
example **Standing orders** tells the party what to do as a fight begins and calls for first aid
once in it. [orders.md](../docs/port/orders.md) has the names and what each needs.

Any of CHAT's orders can be for one member, and any of a member's own for all, which the menus do
not offer: `RequestChatCmd` is called for each member anyway. A strategy for one does not touch
`saveData.tactics`, which is the party's.

## Seen while testing it

- An order given without the menu stops the game for two or three frames, as CHAT itself does
  when it closes.
- Mia answers "Magic!" with "Hmm, don't have that skill." and stays as she was. That is the
  game's: an order does not stick with a member who has no skill for it.
- As a fight begins Kite calls out the party's strategy anyway (`ccSpcShoutOperationName`), some
  forty frames in, and that balloon takes the place of a mod's order given at `fight_began`. The
  order stands all the same.
- Four offers of a shoulder button reached into the panel of a third member. The list now ends
  above the panels, so with four it begins 26 higher.
- `blow_landed` tells the HP a blow found, not what it left. The example's first version read it
  the other way and called for first aid a blow too late.

## Checks

`session::tests::party_orders`: the same order from CHAT and from its slot on all eight discs,
compared by Kite's line and by what each of the two then has to do; the town's two orders; a
member's skill with its question and without; an order with Kite asleep; the example in a fight.
The harnesses `test_fieldui_rs` and `test_gamectrl_rs` compare CHAT and the menus' opening with the
game's code, and still agree now that CHAT's rows go through `menus::order`.

**Still unknown:** whether players want the orders the menus do not offer, any of them for one
member and a skill for everyone, on the slots too: a mod can give those, but a slot takes only
what a row of the menus is.
