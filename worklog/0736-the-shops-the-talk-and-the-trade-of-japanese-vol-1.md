---
number: 736
title: The shops, the talk and the trade of Japanese Vol. 1
date: 2026-12-24
area: ui, volumes, tooling
files: crates/piney-fieldui/src/menus/trade.rs, crates/piney-fieldui/src/menus/talk.rs, crates/piney-fieldui/src/menus/shop.rs, crates/piney-fieldui/src/menus/breeder.rs, crates/piney-eemu/src/full.rs, tools/test_fieldui_trade_rs.py, tools/test_fieldui_talk_rs.py, tools/test_fieldui_shop_rs.py, tools/test_chat_msg_rs.py
took: 35m
---

# 736. The shops, the talk and the trade of Japanese Vol. 1

The options, the shops, the storage, talking, gifts, the breeders and the trade
run on Japan's Vol. 1 by its own code, and with them every menu of the field.
The rules are in
[the page of Vol. 1](../docs/engine/japanese-vol1.md#shops-and-storage).

## What a player would see

- A walking player names what they want first, and repeats the same trade until
  Kite leaves.
- A gift is worth its price and nothing else. The warmest thanks needs 200,000
  GP, and the other members say nothing about it.
- A trade takes one thing at a press.
- Shops and storage show no counts at the top, and storage greys nothing.

## A slip in the trade

After a trade the member uses what they were given (INFJ gcmn 0x005002d8 to
0x00500780): one book, then the dearest equipment until something does not suit
them, then the rest into the bag. The step after the book goes on with the
equipment. So a second book is met only by the last step, which has it read
without telling anyone. The port keeps this.

On the first page `TradeMenu` still writes the help of the item on the frame OK
is pressed. America's returns before it. The harness found that by a single
line of text on a single frame.

## An instruction

`TradeSubMenu` holds the only `madd` of this disc's program and `GCMN.PRG`, and
America's Infection has none. `madd`, `maddu`, `madd1` and `maddu1` are in both
of eemu's interpreters now, and `tools/test_eemu_rs.py` compares the two on
them.

## Checks

On `infection-jp`, against the running program: `test_fieldui_trade_rs.py` (11
cases), `test_fieldui_talk_rs.py` (48, of which 14 are of later discs),
`test_fieldui_shop_rs.py` (34), `test_fieldui_option_rs.py` (12) and
`test_chat_msg_rs.py` (2). The four American discs still match.

**Still unknown:** nothing.
