# Playing as a party member

Issue #90 asks to take a party member over, with the game's own AI on Kite
meanwhile and what only Kite can do locked. An optional mode, off by default.
With it off every frame is the game's, bit for bit.

**Built** (worklog 801): the steps below, as [the lead](../docs/port/party-lead.md)
and the rule Take the lead. That page says how it is; this one why.

## What the game already has

Read in the port's code, INF addresses:

- **Kite can be driven by the AI.** `ccPlayer::Main` runs `ccAI::Brains` on him
  in place of the stick while he is charmed, confused or in manual mode
  (`party/kite.rs`, `motion`). His AI entry is made with him, and
  `ccPlayer::Attack` (0x0059c580) is his attack for it, arts and spells
  included. `manualSW` itself is no way in: under it `Brains` runs
  `ManualControl`, the event scripts' remote control, not the fighting.
- **A member's frame takes orders, not positions.** `Brains` leaves a heading,
  `moveFlag`, `runFlag` and `speedRate` on the member, and `ccFellow::Move`
  (0x0041bc50) makes the step from them. A stick can leave the same four.
- **A skill is asked for by anyone.** `ccSkillRequest(who, target, sid)` is the
  one door for the menus, the AI and the normal attack (`sid` 1).
- **"The player" is written two ways.** The party's AI asks for slot 0
  (`party.members[0]`: 20 places in `piney-battle`, nearly all "how far is
  Kite", "what is he fighting", "follow him"). The world asks for `plw`
  (`World::kite()`, `Combat::kite`): the camera, the player's frame the map
  wraps in, the triggers, the menus.

## The design: a lead

The party gets a **lead**: the slot the pad drives, 0 as shipped. Not a swap of
models or stats between two characters: events, the save and the party panel
know the characters by who they are, and that stays true.

| asks for | today | with a lead |
|---|---|---|
| who to follow, whose fight to join, how far back | slot 0 | the lead |
| whose frame the map wraps in, whose place wakes portals, traps, doors | Kite | the lead |
| the camera, the target cursor, the command menu's attack and skills | Kite | the lead |
| who opens boxes, books, statues, gates | Kite | the lead |
| Items, Equip, key items | Kite | Kite's bag, used by him |
| Data Drain | Kite | Kite alone: its page is not there while another leads |
| Gate Hacking, trades | Kite, in towns | Kite: no other leads in a town |
| events, towns, the Chaos Gate, game over | Kite | Kite: the lead goes back to 0 first |

Kite, not leading, is a member like the others: he follows the lead and fights
by the order given to the party.

**Going back to Kite by itself**: an event takes hold, a town, the lead falls,
leaves or is sent away, or a Grunty is mounted. A dungeon's doors and floors
keep the lead: it would be a chore to ask again in every room.
**Kite falling** while another leads is not the end, as it is not today: the
game is over when the whole party is down.

## Steps

Each is one commit that plays, with the mode reached by a console command
(`lead 0-2`) until step 5 gives it a button.

1. **`Party::lead`.** The AI's slot-0 reads go through it, each looked at:
   some mean Kite the person (Innis' target, Kyvia's fourth fight, the lines
   that say his name) and stay. No change at 0: the battle harnesses hold it.
2. **Kite by his AI.** `motion` runs `Brains` for a Kite who does not lead.
   A session test: he follows, fights, heals by strategy, comes through doors.
3. **The stick on a member.** `ccPlayer::ControlMove`'s stick reading, made to
   leave a member's four orders; `fellow::main` takes them in place of
   `Brains`' act and keeps the rest of it (messages, level, chat counters).
   The member's own acts and clips stay; he has no clip for a slow walk that
   Kite's lacks.
4. **The world on the lead.** Camera, wrap frame, triggers, target cursor,
   attack, skill list with the member's own skills and SP.
5. **The switch.** A chord, as a bundled rule on the `Chord` hook with the
   plain action `Lead(id)`, so that a mod can do the same; the panel marking who
   leads; docs and README.

## What could go wrong

- **The wrap frame.** In a field every place is held relative to the player.
  Changing the lead moves the frame's middle in one step; everything placed by
  `posP` must be read again the same frame. The camera should glide, the world
  should not.
- **Too far apart.** A member over 7000 from the player is not moved against
  the ground in a field (`fellow::far`), so Kite must be near before a switch
  or be brought along by the game's own recall.
- **Clips a member lacks.** Kite has 26 acts, a member fewer: opening a box,
  using a key. The lead uses the nearest he has (the first swing of an attack
  for a box), and Kite's are not loaded for him.
- **Save states** keep the lead, a saved game does not: loading one starts with
  Kite.
