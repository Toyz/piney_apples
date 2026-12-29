---
number: 850
title: Scripts are told what a page of the game's has its cursor on
date: 2026-12-28
area: ui, tooling
files: crates/piney-fieldui/src/menus/under.rs, crates/piney-fieldui/src/disp.rs, crates/piney-fieldui/src/overlay.rs, crates/piney-game/src/mode/area/screen.rs, crates/piney-rules/src/hook.rs, crates/piney-rules/src/screen.rs, mods/appraiser/appraiser.lua, docs/port/screen.md
started: 2026-12-28T08:39:28-07:00
took: 49m
---

# 850. Scripts are told what a page of the game's has its cursor on

A script could draw over The World (worklog 808) and open pages of its own (800 on), but while a
page of the game's was up it knew only that: `screen_drawn` had `menu = true` and nothing more. Now
it is told which page, what the cursor is on and whose page it is, and it can move or hide the
page and the window at the foot of the screen.

## One place that knows the row

The quick slots had a mark of their own for the row under the cursor (`MenuCtrl::pointed`), set by
Items, Skills and CHAT. Every other list had the same knowledge and used it once: it writes the
item's name and three lines into the window at the foot, each frame, as the game does
(`DispMsg({0x100, name, comment}, 0)`). That was ten copies of the same dozen lines, eight for
items (Items, Key Items, Status, what a chest gives, the springs, the shops with Elf's Haven, the
gifts, the trades) and two for skills. They are one module now, `piney_fieldui::menus::under`, and
where it writes the help it sets the mark. So a list cannot have one without the other, and the
shops, the trades and the rest are told to scripts without a line of their own.

Two pages write another help: Equipment, whose window has the numbers, and a piece's own page.
They set the mark themselves.

The mark was cleared at the start of each frame. Now it goes when the page does, because a page
that asks "how many" stops writing the help while its cursor stays where it is.

A chord still hears of the row on the four pages it did (`MenuCtrl::row`): a slot can hold what
those list, and not what a merchant has.

## Which page

The game's menus are 92 numbers, and one page can be three of them. `under::page` has them by what
one does there, 31 names; only 74, a boss's scene over the field, has none, and a
test holds that. `whose` is told where the page is one character's: Kite's bag and skills, the
one Status or Equipment is turned to, a member's orders.

## Moved and hidden

`"Page"` is all `list_window` draws, what the menus draw beside it, and the window of the target
while a menu asks for one; `"Message"` is `ccMsg`'s window. Both go by what a sprite is sent
with, as the parts of the display do, so nothing the page counts changes, and it hears the pad
while nobody sees it.

## Appraiser

The example draws, beside every list with weapons or armor, what the piece under the cursor would
change against the one worn: at a merchant's, in the bag, in a trade, at Elf's Haven, with one
function and no list of pages in it but the two that show it themselves.

## Checks

`session::tests::screen_drawn`: on all eight discs the pages Skills, Items, Equipment, CHAT and
Options from the frame they are up to the one after they went, and a merchant's list while it asks
how many; Items, Equipment and CHAT moved, every primitive of theirs alike and no other, and
hidden, exactly those gone; the example in a shop and in the bag, its pictures looked at. The
harnesses `test_fieldui_rs`, `_shop_rs`, `_talk_rs`, `_trade_rs` and `_personal_rs`, which hold
these pages to the game's code run in `eemu`, agree on Infection, Quarantine and Japan's
Infection now that ten copies are one.

Two things the first runs of the tests showed. What lies wholly outside the picture is not
drawn: Items moved by (-100, 50) had 67 primitives for 98, and the 31 were those. So the test moves by 8. And
Equipment opened without PERSONAL's `first_time` has its cursor on row 0 of a list that is empty:
nothing is under it, which is what a script is told.

**Still unknown:** whether scripts want the desktop's own pages told and moved the same way: the
mailer's letter, the News' article. They know which one is open, not what its cursor is on.
