---
number: 793
title: Grunties that search in Infection and Mutation: Triangle in the saddle, a hook
date: 2026-12-26
area: battle, ui, test
files: crates/piney-battle/src/party/ride.rs, crates/piney-world/src/rules.rs, crates/piney-world/src/combat/ride.rs, crates/piney-rules/src/hook.rs, crates/piney-rules/src/bundled/later_grunties.rs, crates/piney-fieldui/src/menus/useitem.rs, docs/engine/grunty-ride.md, docs/port/rules.md, docs/port/mods.md
resolves: 792
started: 2026-12-26T15:39:06-07:00
took: 15m
---

# 793. Grunties that search in Infection and Mutation: Triangle in the saddle, a hook

From Outbreak on Triangle in the saddle sends the Grunty to the nearest thing
its kind has a nose for (docs/engine/grunty-ride.md, "The search in a field").
Mutation has all of that code and nothing that starts it; Infection has none.
Issue #87 asks for it in the earlier games. It is the second switch of the
rule Later Grunties, "They search".

`SaddleButton` is the hook: Triangle on a Grunty's back in a field while it
looks for nothing, on every disc, with its kind, what that kind finds in the
later volumes and whether the game sends it by itself. The action is
`Search(what)`: a food, the dungeon or a portal, whatever the kind. So a
script can have every Grunty find portals in Quarantine as well as the noses of
Outbreak in Infection (`search("Portal")`).

What runs is the later volumes' own search, not a second one. The start that
only Outbreak's `ControlMove` had is now `seek_starts`, which a rule's answer
opens on any disc, and its end `seek_again`; Infection's `ControlMove` and
`Main` go through both, and with no search under way neither does anything.
Three things had to be found for the older discs:

- **The types and ranges** are Mutation's table (kinds 0, 1, 2, 1, 2, 1, 2,
  1, 2; 1000, 2400, 1000), as constants of the port.
- **The words.** Mutation's Grunties have lines of their own for this which the
  game never shows; with the rule they do. No disc before it has any, so the
  port speaks for them there, in English or Japanese.
- **The balloon.** It needs the ride on the command list, where the later
  constructor puts it and Infection's does not: the search's start does. On
  Japan's Vols. 1 and 2 the menu task draws no balloons while Kite rides, so
  there it draws them while the Grunty's own is up.

`later_grunties::it_leads_kite_on_the_discs_before_outbreak` rides to the
dungeon on Infection, Japan's Vols. 1 and 2 and Mutation, until within 2400 of
it, and then takes the stick back; `each_kind_goes_by_its_own_nose` goes to a
food and to a portal in Infection, `triangle_calls_it_off` ends it.
`mutations_grunty_never_searches_a_field` still holds with the rule off, and
`tools/test_ride_rs.py` passes against the code of all eight discs.

That harness failed on Japan's Vols. 3 and 4 at first, and rightly not for this:
since [[787]] the port keeps the balloon's line in the disc's encoding, as the
game does, and the harness still turned the game's into UTF-8. The full check of
[[787]] ran it on the four American discs only. Before [[787]] those two discs'
balloons had UTF-8 bytes in them, which nobody had seen.

**Still unknown:** how the port's Japanese lines read to a native reader
