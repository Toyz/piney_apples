---
number: 792
title: Later Grunties: the flute asks which one comes, on every disc
date: 2026-12-26
area: ui, world
files: crates/piney-rules/src/bundled/later_grunties.rs, crates/piney-rules/src/hook.rs, crates/piney-fieldui/src/flute.rs, crates/piney-fieldui/src/menus/keyitem.rs, crates/piney-world/src/world.rs, crates/piney-mods/src/actions.rs, docs/port/rules.md, docs/port/mods.md
started: 2026-12-26T15:22:22-07:00
took: 14m
---

# 792. Later Grunties: the flute asks which one comes, on every disc

From Mutation on the Grunty Flute lists the Grunties that can come and asks
which; Infection's calls one of them at random (`ImportantItemMenu`'s
proccess 20, docs/engine/field-ui.md). Issue #87 asks for the later way in
the first game. It is now the rule Later Grunties, off by default, whose
switch "The flute asks" does it, and what later volumes gave the Grunties
besides can join it as another switch.

The rule stands on a hook any rule or script can use. `FluteBlown` fires once
when Kite blows the flute in a field where a Grunty can come, on every disc:
its view has the kinds that can come, pen by pen, and whether this disc's
flute asks by itself. It takes two actions: `AskGrunty`, the player picks from
the list, and `Grunty(kind)`, that one comes and nobody is asked. So a script
can as well call the fastest one at once in Quarantine as ask in Infection.
Scripts have them as `ask_grunty()` and `call_grunty(kind)`.

The list is the later volumes' own code (`grunty_list` to `grunty_call`), run
on the discs before it as it is: the window, its names (`ccGetNpcParam(145 +
n)`, on the older discs too) and the way back to the key items on cancel. Only
the help line is missing there, since "Please select the Grunty you would like
to call." is a string of the later executables; the port says it in words of
its own, "Which Grunty will you call?", and in Japanese on Japan's discs.

Japan's Vols. 1 and 2 pick the Grunty at another place: not the menu but
`ccUseItemRequest` looks into the pens (`grunty_early`). The request's
argument, the kind, is 0 there and never read, and 0 is also the Noble
Grunty's kind, so it could not say "this one". `World::use_item` therefore
takes the kind as an `Option`: with one given, the pens the use looks into
hold it alone, and the game's own search finds it whatever its roll.

`later_grunties::the_flute_asks_on_every_disc` raises two Grunties, turns the
rule on, blows the flute through the menu and picks the second row on
Infection, Japan's Vols. 1 and 2 and Mutation: the second comes on all four.
The window was looked at on three of them, headless.

Nothing changes with the rule off: `the_grunty_flute_rides_and_dismounts` and
`japans_first_grunty_lets_go_by_cross_alone` pass as they did.

**Still unknown:** whether the search in a field, which Outbreak began, can go to the discs before it the same way: its lines are in no executable older than Mutation's
