---
title: No-cheese dungeons, a random dungeon remembered until its statue is opened
status: solid
volumes: all
covers: piney_rules::bundled::dungeons_remember (DungeonsRemember, Memory, Dungeon, Standing, Room, remembers), piney_rules::hook (DungeonKey, Thing, Fresh, Statue, DungeonEntered, StatueOpened, RoomLeft, DungeonLeft), piney_world::rules (Room, placed, standing, opened_statues, breakables), World::rules_entries and rules_leave, Combat::start_entries (the DungeonEntered hook, Remove and Breakables), Carry::rule_room, SaveState::rules, the dhdataNN.rules sidecar and 0.1.13's dhdataNN.nocheese, MemoryCard write_beside and read_beside, card import_slots, rewrite_slot, restore_slot, save_files, the no_cheese_dungeons setting, INF main 0x001a1f20 (WORLD_MAN::EntryGimmick), INF gcmn 0x005477e0 (ItemIdolMenu), INF gcmn 0x00430200 (deleteEventEntry)
worklog: 653, 658
---

# No-cheese dungeons

Not the game's. An opt-in mode, off by default: the launcher's Rules
page, **Dungeons remember** (`rule.dungeons_remember = on` in
`settings.toml`; 0.1.13's `no_cheese_dungeons` line still reads as it),
and the console's `rule dungeons_remember on|off` in a running game. Off,
the game plays as the PS2 game did, frame for frame.

It is the bundled rule `dungeons_remember`
(`crates/piney-rules/src/bundled/dungeons_remember.rs`) on the port's rule
hooks ([rules.md](rules.md)): the core only reports the dungeon entered,
rooms and the dungeon left and statues opened, and removes what the rule
asks. Its logic and memory are the rule's.

## What the game does

A random dungeon (an area made from three words) is built from its seed
the same way on every entry, but what lies in it is placed anew.
`WORLD_MAN::EntryGimmick` (INF main 0x001a1f20, MUT 0x001b6f70, OUT
0x001acfb0, QUA 0x001b47c0) runs the dungeon's setters while the
dungeon's `entryFlag` (`WORLD_MAN` +0x58) is clear: `SetItemBox` (INF
gcmn 0x005beb30), `SetMagicCircle` (0x005bf590) and `SetIDOL`
(0x005be750), then sets the flag. `GO(0)` and `GO(1)` clear all three
flags (INF 0x001a03b8 and 0x001a0548; MUT 0x001b52b4, 0x001b5454; OUT
0x001ab258, 0x001ab410; QUA 0x001b2a68, 0x001b2c20), and a lake's stairs
and `GoField` clear the one left. So every entry from the field or a
town puts back every chest, food, portal and statue the player opened,
took or cleared. Gating out and back in farms them.

What is drawn on each entry, and when:

| what | draw |
| --- | --- |
| a box's slot: a food or a chest | `fieldrand(100)` in `SetItemBox`, from the seeded stream: the same each entry |
| a trapped box's trap | `ccRand() & 3` in `ccGimBox::ccGimBox` (gcmn 0x004534a0), rows 1, 3, 5 (no setter's row) |
| a chest's item | newlib `rand()` in `ItemBoxMenu` (gcmn 0x00546450), as it is opened |
| a portal's group | `ccRand` as it opens (`entryCircleObject`, gcmn 0x00430360) |
| a breakable's row | `fieldrand(4)` per dummy, every room entry (`EntryBreakObjectMain`, 0x005bfc40) |
| a breakable's drop | `rand() % 3` in `ItemObjMenu` (0x00546fd0) |
| the statue's item | `rand()` through `AreaItem` in `ItemIdolMenu` |

The places are fixed by the seed. What comes back is the state: an opened
chest shut again with a new item to draw, a cleared portal with a new
group, a broken object whole, and in every room a breakable's row drawn
again from wherever the stream has got to.

**The statue leaves no mark.** `ItemIdolMenu` (INF gcmn 0x005477e0; MUT
0x00566510, OUT 0x00561fb0, QUA 0x004548f0) writes only `idolCount`
(save +0x746e: INF 0x00547960-0x00547984, MUT 0x0056669c, OUT 0x00562154,
QUA 0x00454a94). `ccGimIdol::main` calls `deleteEventEntry` (INF gcmn
0x00430200; MUT 0x00445b90, OUT 0x004409f0, QUA 0x00333300), which
clears a save event bit only for an entry with `entRoot` 0 and a
`param[0]`; a random dungeon's statue has `entRoot` -1. Story dungeons
already keep their boxes and statue through those event bits.

## What the mode remembers

**Which dungeons.** A random dungeon (no story rows), not a lake's, not
the tutorial's (`game.field` 14), whose idol slot makes a Gott statue
(rows 38-43; `timeSym` makes the Zeit statue, row 44, and such a dungeon
is left to the game). Each is keyed by `game.server`, the three words,
`game.dungeon` and `dungeonSeed[dungeon]`.

**A visit.** It begins where the setters run (the dungeon entered from
outside) with the mode on, and is held until the party leaves, whatever
the setting does meanwhile. Turned on inside a dungeon, the mode starts
with the next entry. Turned off, it forgets nothing: a dungeon's memory
waits for the mode to come back on.

**Leaving a room** records its breakables: each dummy's row while its
object stands, none once broken. The next entry to the room, in this
visit or a later one, places the rows recorded and leaves out the broken
ones; `fieldrand(4)` is drawn for every dummy all the same.

**Leaving the dungeon** records what the setters placed that still
stands: on the entry control's lists, not owned by a portal (`entRoot` -1
or 0), at rest (a box shut, a food untaken, a portal whose group has not
come out, nothing fading). It is the state a room change keeps, less the
portals' groups, which a room change also deletes.

**Coming back** runs the setters as the game does, every draw made, then
deletes each object they made that the memory does not hold. Nothing is
drawn again: the places come from the seed, the chests' items and the
portals' groups are drawn only when opened, and each room's breakables
are the rows recorded.

**The statue opened** (a Gott statue at act 1 or 2 as a room or the
dungeon is left) forgets the dungeon. The next entry is the game's, and
the mode begins remembering it again from there.

## How the hooks carry it

| hook | the rule |
| --- | --- |
| `DungeonEntered`, fresh | with the rule on and the dungeon one it remembers, a visit begins (its `run` state, the dungeon's key); a dungeon remembered already gets `Remove` for every placed object its standing list does not match |
| `DungeonEntered` | in a visit, `Breakables` from the room's record (none: the game's draw) |
| `StatueOpened`, a Gott statue | in a visit: the dungeon forgotten, the visit over |
| `RoomLeft` | in a visit: the room's breakables recorded |
| `DungeonLeft` | in a visit: what still stands recorded, the visit over |

A visit under way keeps the rule reached while it is off, so turning it
off mid-visit still records to the visit's end.

## Where it is kept

The memory is the rule's saved state, the visit its run state, both in
`SaveState::rules` ([rules.md](rules.md)), so save states and the rewind
take them with the rest of the state. `Carry::rule_room` holds the room's
key and dummies between a room's set-up and its leaving. The PS2 save is
not changed.

Beside the card's slot file `dhdataNN` the save writes `dhdataNN.rules`
(every rule's saved state in one JSON file with the blake3 hash of the
slot file written), without this rule's entry when the memory is empty;
the file is removed when no rule keeps anything, so a player who never
turns the mode on gets none from it. A load of the disc's own slot takes
the sidecar only when its hash is the slot's; any other slot bytes (a
save written by something else, a copy of the slot alone) give an empty
memory. CONVERT and a new game start empty (the rule does not carry).

0.1.13 wrote `dhdataNN.nocheese` (a layout number, the hash, the
dungeons). It still loads: its dungeons become the rule's memory, and the
next save writes the `.rules` and removes the `.nocheese`.

| what | the sidecar |
| --- | --- |
| a save over the slot | written for the new bytes, or removed (a `.nocheese` with it) |
| a whole save directory imported | comes with it; the replaced one goes to the backup |
| a lone slot imported into a slot | the source's beside it comes along (it holds for the bytes, not the slot); the one it replaces is backed up and removed |
| the save editor | backed up with the slot, then bound to the edited bytes |
| the editor's undo | put back from the backup (removed if there was none) |
| a pad log's card | recorded with the slot files (`card::save_files`) |

## Tests

`piney-game`'s `session::tests::no_cheese` walks one random dungeon per
disc (the first words, server 0, whose first floor holds a chest and a
portal and whose dungeon holds a Gott statue: 1, 13, 26 on all four):
a chest opened, the first breakable broken, a portal opened and its group
felled, out by floor 0's stairs and back in from the field.

- `mode_off_plays_as_main_did`: with the mode off, a hash every hundred
  frames of the title, the events, the frames drawn, the save, the
  generators (`rand()`, `ccRand`, `ccRandS`, `fieldrand`) and the sound
  (every frame's events routed from the session's first frame), equal to
  `tests/no_cheese_off_<disc>.txt`, made by main's code before the mode.
- `mode_on_leaves_the_dungeon_as_it_was_left`: on, the chest, the portal
  and the breakable stay gone and the statue stands; the same walk off
  finds them all again.
- `the_statue_opened_forgets_the_dungeon`: the statue opened before
  leaving, everything is back and the memory begun again.
- `the_memory_survives_a_save_and_a_load` (every disc): the walk's memory
  saved to slot 4 through the save system, loaded back, and the dungeon
  entered again is as left. A slot changed by anything else makes its
  sidecar unread; a save with nothing remembered removes the sidecar.
- `a_state_keeps_the_visit_and_the_memory` (Infection): a state taken
  inside the visit, written to a file and loaded into a new run keeps the
  visit; the dungeon left and entered again is as left.
- `the_rewind_keeps_the_visit_and_the_memory` (Infection): 64 frames on
  the rewind's ring inside the visit, landed on frame 32: the same.

The tests set the rule's switch as the Settings row and the pad log do
(`rule dungeons_remember on|off`) and read its state from the book; their
assertions are 653's. A save with nothing remembered leaves nothing of
the rule's beside the slot (on the later volumes the sidecar stays for
Helba's mail). `session::tests::rules::a_0_1_13_save_loads_and_migrates`
loads a `.nocheese` and saves it as `.rules`.

`piney-desktop`'s `card::tests::a_sidecar_goes_with_its_save` (a
`.nocheese`) and `a_rules_sidecar_goes_with_its_save` cover import (the
sidecar goes with the slot; a stale one is removed), the save editor's
rewrite (re-stamped to the new bytes, in the file's own layout) and its
undo (restored).
