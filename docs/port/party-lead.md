---
title: The lead, another of the party under the pad
status: solid
volumes: all
covers: piney_battle::party::lead (Stick, by_pad, steer, moved, camera, break_something, attack_cancel), piney_battle::rules::exp::Party (lead, leader, played, led), piney_world World::set_lead, World::player, World::party_members, World::rules_party, Combat::set_lead, piney_fieldui World::played, World::name_colour, piney_rules::bundled::take_the_lead
worklog: 801
---

# The lead

Not the game's. The game drives Kite (`ccPlayer`) with the pad and the two
others of the party (`ccFellow`) with `ccAI`. The port's party has a **lead**,
the slot the pad drives: 0, Kite, as shipped, and every frame is the game's
own then. With another there, the two change places: Kite runs the party's AI,
as he does in the game when he is charmed, and the one who leads takes the
stick and the buttons. Nobody's model, stats or slot is swapped, so the events,
the save and the panels know everyone as before.

It is asked for by the rule **Take the lead** ([rules.md](rules.md)), by a mod's
`lead(id)` ([mods.md](mods.md)), or by the console's `lead N`, N the slot.

## What goes with the lead

| | whose |
| --- | --- |
| walking and running, the attack button, Skills and what they cost | the lead's |
| the camera, the target the action button is on, the map drawn at the side | the lead's |
| the middle of the field's map, which comes round at its seams; the ground that leads on; portals, traps, doors | the lead's |
| whom the AI follows, whose fight it joins, how far it stays back | the lead's |
| breaking boxes and jars | the lead's, with the first swing of an attack: a member has no clip of Kite's act 25 |
| Items and what they are used by, Equip, gold, key items | Kite's |
| Data Drain | Kite's alone: its page is not there while another leads |
| the Grunty Flute | Kite's: he is under the pad again as he mounts |

The party's strategy and the orders in the chat reach Kite as they reach the
others. The one who leads hears them and does nothing about them.

## Kite again

The lead goes back to Kite when an event takes hold, when he mounts a Grunty
and in a town. Where the one who leads falls or leaves, it goes to the first of
the party who is up. It stays through a dungeon's doors and floors and in save
states; a saved game does not keep it.

A charm or a confusion on the one who leads drives them until it wears off, as
it drives Kite in the game.

## How

- `Party::lead` is the slot. `Party::leader` is who the AI asks for where the
  game's reads slot 0, `Party::played` who the world asks for where the game
  reads `plw`. Reads that mean Kite the person (the events, a boss that hunts
  him, the lines that say his name) stay on slot 0.
- `lead::Stick` reads the lean as `ccPlayer::ControlMove` does: the dead zone,
  the line between a walk and a run, the turn against the camera.
  `lead::steer` leaves it as the orders `ccFellow::Move` takes from the AI, so
  the step, the walls and the clips are the member's own.
- A place on the field is held against the middle of the map (`posP`), which is
  the player's place in the game. It is the lead's here, and moves in one frame
  as the lead changes (``centre_on` of its `Hits``).
- On the panels the name of the one who leads is yellow (`ccSpriteColorTable`
  6). At 0 nothing is drawn otherwise.
