---
number: 866
title: Sizes for parts of the display, and a time for scripts
date: 2026-12-28
area: ui, script
files: crates/piney-fieldui/src/spr.rs, crates/piney-fieldui/src/overlay.rs, crates/piney-mods/src/questions.rs, docs/port/screen.md
---

# 866. Sizes for parts of the display, and a time for scripts

Parts of the display smaller or larger, and a time for scripts to count by.

A mod could hide a part of the display and move it, and not make it smaller: a fork of the
port had changed the engine for that. `size_piece(name, percent)` is for the frame, as
`hide_piece` and `move_piece` are. It goes over the size the player has set for the whole
display and for the map, and what several scripts say goes one on the other, between 25 and
300 per cent.

Each packet of the menu's sprites knows already which corner it belongs to (its `Anchor`),
for the player's own setting. A part is made smaller about that corner first and moved after,
so that `move_piece` is in the same units whatever the size. The map is not made of such
packets and takes the size with its own scale.

Six of the parts can have a size: the party's panels, the target's, the battle's sign, the
sign of new mail, the ride's gauge and the map. The names and the bars over the figures stand over
what they are of, with no corner to keep, and the windows are as large as the text in them was
written for; a script that asks for one of those is told so.

`play_time()` answers how long the player has played, in seconds, from the save's own
`playTime`. A script had no way to say "for ten seconds", since it can read no clock. The
computer's would have made a replay go otherwise than the play it is of; the save's is
counted by the frames, so it is the same in every replay and after every load.

`a_rule_draws_hides_and_moves_and_nothing_else_changes` has the panels and the map at half
their size: as many primitives, half as far from their corners. `a_script_asks_and_gives`
asks for the time.

A packet with a size of a rule's own is marked, and the mark was first left out of a state
file where it was not set. A state file holds values with no names (postcard), so what is
left out shifts all that comes after it. The height of a rule's point (`Point::z`,
[[851]]) was left out likewise, and a state made in a field was refused as damaged
(`an_address_leads_where_a_rule_has_it_lead`). Both are always written now;
`a_state_leaves_no_field_out` holds them to it.

**Still unknown:** whether anyone wants a size for the names and life bars over the figures.
