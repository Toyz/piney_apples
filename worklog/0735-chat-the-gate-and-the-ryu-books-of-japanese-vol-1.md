---
number: 735
title: CHAT, the gate and the Ryu Books of Japanese Vol. 1
date: 2026-12-24
area: ui, volumes
files: crates/piney-fieldui/src/menus/chat_member.rs, crates/piney-fieldui/src/menus/gate.rs, crates/piney-fieldui/src/menus/hack.rs, crates/piney-fieldui/src/book/pages.rs, crates/piney-desktop/src/draw/kanji/japan.rs, tools/test_fieldui_rs.py
took: 30m
---

# 735. CHAT, the gate and the Ryu Books of Japanese Vol. 1

CHAT, the Chaos Gate with its hack, the Ryu Books and the lesson of the skills
run on Japan's Vol. 1 by its own code. The rules are in
[the page of Vol. 1](../docs/engine/japanese-vol1.md#chat).

## What a player would see

- CHAT gives no orders about equipment. In a town it is one window of two rows.
- The gate writes the address in large letters.
- The gate hack breaks the scene up while it moves, not as a still picture.
- The Ryu Books write every count in full width with its unit after it.

## Book VIII's keys

`PadControl08` (INFJ gcmn 0x003f36c0) was the one page whose keys are other
code. America's asks one window at a time and waits for it. This one asks its
menu without a wait and then looks again at what is open. A page just closed
hands the frame's other buttons to the menu under it. Closed while it is still
opening, the food page leaves its window a cell wide of its place. Both are in
the port, and the harness presses through them.

## Units

A reward's window says what was counted, by six strings America does not have
(`bookCountOverMsg0` to `5`). They are the first tables of the menus that only
Japan has, and the generator lists them as such (`japan_only`).

## Checks

On `infection-jp`, against the running program: the CHAT, gate, hack, book and
lesson cases of `tools/test_fieldui_rs.py`. The whole file is 77 cases, of which
5 are skipped, being of other discs. The four American discs still match.

**Still unknown:** nothing.
