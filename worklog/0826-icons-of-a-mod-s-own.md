---
number: 826
title: Icons of a mod's own
date: 2026-12-27
area: ui, script, render
files: crates/piney-fieldui/src/icon.rs, crates/piney-fieldui/src/names.rs, crates/piney-render/src/canvas/pictures.rs, crates/piney-desktop/src/app/mail.rs, crates/piney-mods/src/lib.rs, crates/piney-launcher/src/app/rules_page.rs, crates/piney-game/src/session/tests/own_icons.rs, mods/small-quest
started: 2026-12-27T12:54:22-07:00
took: 1h 10m
---

# 826. Icons of a mod's own

A mod can have its own picture everywhere the game shows a small one: the sender's beside
a mail, one before an item's name, one before a row of its menu or a line at the side of
the screen; and the mod itself has one on the launcher's Rules page. The user asked for
it. What each takes is on [the page](../docs/port/icons.md). The pictures are the mod's
PNG files that `picture()` draws already ([[808]]); what is new is where they go.

## The sender

The mailer's photo is not a sprite but a model, two triangles for each sender (`INF
DATA/DATA.BIN::xddesk01.cmp`, `MDL_xddphot01` and on), and shows a part of its texture:
0.004 to 0.930 of the width, 0.008 to 0.988 of the height for `MDL_xddphot18`. So a mod's
photo is that same model draw with the mod's picture in its texture's place
(`TexRef::Picture` in `VertexEdits::tex`), and it opens, turns and closes with the mailer
as the game's does. `Canvas::dress` lays it: the mesh's texture coordinates are stretched
so that the least is 0 and the largest all of the picture. That happens before either
renderer sees the frame, so both have it. A name that no mod has a picture for leaves the
draw as the game's to the byte, and the photo under it is number 18, the game's own "NO
PICTURE".

`MailText` grew a field, `picture`, and mails are in the saves' sidecar: it is read as
absent from older ones (`serde(default)`).

## The icons

`item_named` is asked for each name that a page lists, for its text and colour ([[822]]
has the tables, [[809]] the menus). It now answers with an icon too, and every list draws
from one place, `Shown::beside`: the bag, the shops, Elf's Haven, a trade, Status,
Equipment, the quick slots and the notes of what was gained. The game tints its icons with
the text's colour, which would have made a mod's picture blue or gold with the name; a
mod's keeps its colours and takes only the brightness, so a greyed row's is dark.

A number in place of a name is the game's icon of that category of item, 0 to 15. The
prices' and the key items' rows have none, as before.

## A rule under the wrong heading

The picture taken of the launcher's Rules page showed **Cut scene models** ([[825]]) under
**Cheats**. The page put every mod the port brings there, from when there was one and it
was the cheats ([[812]]). It goes by the rule's own `cheat` now.

## What holds it

- `session::tests::own_icons`: on `INF`, Japan's Vols. 1 and 3 and `QUA`, the icons of
  Items, Status, Equipment, Sell, Buy and the store are each where the game has its own,
  to the pixel, some of the mod's and some of the game's; in the mailer (`INF`, Japan's
  Vol. 4, both renderers) nothing but the photo's place changes, and nothing at all for a
  picture nobody has.
- `own_menus` for a row's and a note's; `piney_mods::tests::a_mod_has_an_icon` for the
  file's limits; the launcher's `only_cheats_are_under_the_cheats_heading`.
- `mods/small-quest` has a sender and an icon of its own, drawn for it.

**Still unknown:** whether players want a face of their own elsewhere too: beside a post on the board, or for Kite in an answer to a mail
