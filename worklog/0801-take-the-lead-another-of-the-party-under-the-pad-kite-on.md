---
number: 801
title: Take the lead: another of the party under the pad, Kite on the game's own AI
date: 2026-12-26
area: battle, world, ui
files: crates/piney-battle/src/party/lead.rs, crates/piney-battle/src/rules/exp.rs, crates/piney-world/src/combat/mod.rs, crates/piney-world/src/world.rs, crates/piney-rules/src/bundled/take_the_lead.rs, crates/piney-game/src/session/tests/party_lead.rs
started: 2026-12-26T19:06:56-07:00
took: 1h 28m
---

# 801. Take the lead: another of the party under the pad, Kite on the game's own AI

Issue #90 asks to play as a party member, with the game's own AI on Kite meanwhile
and Data Drain locked. The game has both halves already: `ccPlayer::Main` runs
`ccAI::Brains` on Kite in place of the stick while he is charmed, and
`ccFellow::Move` makes a member's step from four orders (a heading, `moveFlag`,
`runFlag`, `speedRate`) that `Brains` leaves and a stick can leave as well. So
nobody's model, stats or slot is swapped. The party has a **lead**, the slot the
pad drives, 0 as shipped ([the page](../docs/port/party-lead.md) says what goes
with it and what stays Kite's).

## What had to change hands

"The player" is written two ways. The party's AI asks for slot 0: 20 reads in
`piney-battle`, nearly all "how far", "whom is he fighting", "follow him", now
`Party::leader()`. The world asks for `plw`: the camera, the triggers, the target
cursor, the menus' skills, now `World::player()` and `Party::played()`. Reads that
mean Kite the person stay as they were.

Four things only showed in play:

- **Where Kite is.** A field holds each place against the middle of the map
  (`posP`), and the middle is the player's place, so his own was always (0, 0) and he
  thought himself beside whoever led. It is worked out for him as for a member
  (`W2PPos`) while another leads, and the middle moves in one frame as the lead does.
- **The map's edge.** `ccPlayer::MapLoopAdjustPos` brings Kite in at the other side
  past an edge. A member is never brought in, as his place follows Kite's; the first
  walk with Mia ended at (28228, -45835) on a map of 48000. `lead::moved` wraps hers.
- **The eye view.** `lostHeadFlag` hides Kite there. Mia was not hidden, and the
  picture was the inside of her head.
- **The next room.** A dungeon's door makes the battle's party anew, so the lead was
  lost at each one. It is kept beside the scene (`Carry::lead`) and in save states,
  not in the save.

A member has no clip of Kite's act 25 (`BreakSomething`), so the one who leads breaks
a box with the first swing of an attack. The menu opens the box 12 frames on by its
own count, whatever the act.

## The rule

**Take the lead** is a bundled rule, off by default, on the hooks that were there:
`Chord` and `ButtonHeld`, whose views now tell the party (`Member`: number, name, who
leads, who could). Its action is a plain `Lead(id)`, taken at any hook, so a script's
`lead(id)` does the same, on a foe met or a member's fall if it likes. While L2 is
held the next one's name is told at the side. A rule turned off gives Kite back, as
there would be no button left to do it.

## Checks

`session::tests::party_lead` in story area 14's field with Mia and Elk: the stick,
the camera and the map go with her and the others follow; Kite fights by himself; the
attack button is hers; Kite takes over where she falls; the two buttons go
round the party, over a save state too; she breaks a jar and Kite does not; across the
map's edge the others stay with her; and through a door of area 26's dungeon. The
rule's tests are beside it. With the lead at 0 the party's harnesses are as before.

**Still unknown:** whether the switch feels right in play: the camera goes to the next one's back in one frame, and a player may want it to glide
