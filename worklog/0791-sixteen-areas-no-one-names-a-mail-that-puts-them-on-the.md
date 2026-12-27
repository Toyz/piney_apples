---
number: 791
title: Sixteen areas no one names: a mail that puts them on the Word List (#87)
date: 2026-12-26
area: world, script, volumes
files: crates/piney-rules/src/bundled/unlisted_areas.rs, crates/piney-rules/src/book.rs, crates/piney-data/src/save/fields.rs, crates/piney-event/tests/official.rs
started: 2026-12-26T14:59:53-07:00
took: 22m
---

# 791. Sixteen areas no one names: a mail that puts them on the Word List (#87)

The second request of issue #87: a mail like Helba's that puts "the external
fields" on the Word List, so nobody has to look them up. The first question was
which they are, and the discs answer it. Of the areas with an address, sixteen
are never added by any script (`gate_add`, `gate_add_msg`), and they are the
same sixteen on all eight discs: 36, 37, 38, 68, 69, 70, 92 to 99, 118, 119.
Searching every built table of the four American discs, mails, boards and news
among them, finds none of their addresses either.

The first count was seventeen. Area 67 has an address and no script lists it,
but the address is 66's: its row repeats it, and 66's last door leads there
([[472]]). Looking an address up finds the first row, so 67 is not a place of
its own to list.

That sixteen is the right number shows in two places in the games. The Word
List's table of notes, `gateWordListMsg`, has "There might be a hidden item."
for each of them, a line nothing can bring up; and New Keyword, which leaves the
story's areas out of the Warp History, makes an exception for exactly these.
Every word of theirs is also one the player holds by the volume that opens the
server, from `SetDefaultWord` or from another area's `gate_add`. So they were
meant to be found, by the words alone.

## What was made

- The action `ListArea(n)`: story area `n` goes on its server's list and its
  words are held, as `gate_add` does it, unless it is there already. Any hook
  takes it, like the mail actions: the book finds the address in the volume's
  own tables. `gate_add` and the action now share `SaveData::set_gate_list`,
  which was the script machine's alone.
- `DesktopEntered` tells how many times the player has gone to an area by a
  gate (`areaCount`).
- The rule **Unlisted areas**, off by default. After the first trip a mail from
  Helba is on the desktop; read, it lists those the volume's servers reach (3, 6,
  14 and 16). Each volume has a mail of its own, as a carried save has read the
  last one. It is not among the cheats: it gives nothing the words would not.

A first draft of the mail wrote the addresses out. It names none now, so no word
of the discs is in the port's text, and it reads the same on every disc.

## Checked

`the_unlisted_areas_are_those_no_script_lists` decodes every script of the eight
discs and holds the rule's list to what is left over, server by server. The
rule's own tests read the mail on each volume's tables: the areas come on top of
the list in order, the words are held, and reading it again leaves the list as
the player has it. The scripts' own `gate_add` is
as it was: the announcements' test still finds every byte of the save as the
game's `Execute` leaves it, for every area on each disc.

**Still unknown:** nothing.
