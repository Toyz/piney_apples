---
title: piney-events, what happens in play
status: partial
volumes: all
covers: crates/piney-events (Event, Observer, Events, View, journal), piney_battle::boss::Boss::own_row, the bosses' exits in piney-battle's boss/, piney_game's Session (step, tell_scene, place), piney_game::Mode::listeners, piney_data::home::Places::recent, the raise points in piney-battle, piney-event, piney-desktop, piney-fieldui and piney-world, recent.jsonl
worklog: 628, 782, 800, 802, 805
---

# piney-events, what happens in play

The game tells what happens as it plays (an area entered, a foe fought,
an item got) through one typed trait, so anything can listen without
touching the game. `piney-events` depends on piney-data's ids only, so
the launcher and any tool read events without the game.

## Shape

| item | what |
| --- | --- |
| `Event` | `#[non_exhaustive]`, serde, tagged by `kind`: typed ids, never text |
| `Observer` | `event(&mut self, at: Frame, e: &Event, view: &View)`, then `flush(at)` once a frame |
| `Events` | the hub a session owns: its observers, and what the session raised outside a frame |
| `View` | the save read-only: volume, play time, Kite's level and gold, an item's count, an event done or over, the Data Drains done, the volumes cleared |
| `raise(e)` | the game code's call, from anywhere |
| `journal::Journal` | the observer writing `recent.jsonl` |
| `journal::Tail` | the launcher's reader of it |

The [achievements](achievements.md) are the second observer, beside the journal.

`Frame` is the session's `ccSys.count` (frames since power-on).

## The raise

`Session::step` (piney-game) asks the hub to listen before the frame and
takes what was raised after it:

```
let listening = self.listeners.listen();   // nothing on the thread with no observer
let frame = self.frame(pad);               // the game's frame, as before
let raised = listening.finish();
self.tell(raised);                         // held + raised, to each observer, then flush
```

`listen` puts a collector on the thread only when observers are attached;
`raise` pushes into it, or, with none there, returns after one
thread-local look (the model is `tracing`'s subscriber in scope). The
collector is taken off when the frame ends, also when the step unwinds.
The session's own raises (the power-on, a scene set up in a constructor)
go into the frame when one is listened to, else into the hub's held list,
told before the next frame's.

Observers get `&Event` and the `View`; nothing they hold reaches the game,
and the game never reads what was raised. A run with every observer and
with none is the same frame for frame (the determinism tests below).

## The events

| event | raised at | when |
| --- | --- | --- |
| `VolumeStarted { volume }` | piney-game `Session::bare` | power-on (held until the first frame) |
| `Entered { place, floor }` | piney-game `Session::enter_world` (`tell_scene`) | `ccSetupGameCtrl` sets up a scene that `Scene::changed` calls new |
| `FloorChanged { floor }` | the same | a set-up of the same dungeon on another `ccGame.floor` (a room of the same floor says nothing) |
| `FightBegan`, `FightEnded` | piney-world `InBattle::set` | `ccGame.inBattle` goes to 1, and from 1 to 0 (2 for the frames after a fight). A scene left in the middle of a fight raises no end |
| `MemberFell { member, by }` | piney-battle `affect::spc_influence` | Kite or a party member goes down: a blow or a poison that leaves no HP, unless a level waits; `by` the foe, none for a poison's |
| `MemberRevived { member }` | the same, affect 20 | one who was down is brought back: Resurrect, a Spring of Myst, an event |
| `Fought { foe }` | piney-battle `EntryCtrl::entry_enemy`; piney-world `Combat::start_boss` and the boss frame's `Out::Remade` | an enemy's entry (a portal's, a placed one, a drained form's); a boss's start as its constructor made it; Corbenik's second form made on the first's character |
| `Defeated { foe }` | piney-battle `enemy_ai` `check_enemy`'s death, beside `Out::Exp`; piney-world `Combat`'s boss frame | the enemy's `ccExpDistributor` call (not a drain's kill record); a boss's exit from its death (act 14), but not Corbenik's second form's |
| `ProtectBroken { foe }` | piney-battle `damage::protect` | the gauge full and broken (`effProtect(.., 0, ..)`) |
| `Drained { foe, got }` | piney-battle `drain::drain` | Data Drain's rules on the target, with the drops they gave |
| `GotItem { item, n, from }` | see below | an item into Kite's bag |
| `UsedItem { member, item, on }` | piney-battle `rules::item::use_item_request` (`ccUseItemRequest`) | an item used by Kite, from a menu, a quick slot or by a rule, or by a member on their own or when asked. `on`: the member (themselves too) or the foe it is used on, none on a thing |
| `Gave { member, item }` | piney-fieldui `talk` `given` (Infection), `gave` (Mutation on) | `PresentMenu`'s gift taken from the bag |
| `LearnedSkill { member, skill }` | piney-event `ScriptSave::add_skill` for `SaveData` | a skill put in a free slot of `skillList` (Data Drain's 2-5 as 2) |
| `LevelUp { member, level }` | piney-battle `chara::check_level_up`, `exp::level_up_absent` | a party member's levels in the fight, an absent member's in the save |
| `Saved { slot }` | piney-desktop `SaveSys::write` | the slot and index written without a card error |
| `StoryEnded { event }` | piney-event `exec` `EndEvent` | the story's event is closed by its own script (`event_end`) as it plays, the first time; not by the dry run a later volume makes of the earlier ones' |

`GotItem`'s sources:

| `from` | raised at |
| --- | --- |
| `Chest`, `TrappedChest`, `Idol`, `TimeStatue`, `Spring`, `Drop`, `Drain`, `Event` | piney-fieldui `getitem` (`GetItemMenu`'s add, and `ReplaceItemMenu`'s swap), by the menu that changed to 29: 32, 84, 85 a box; 33 a trapped box; 34, 35, 37, 43 a breakable, a virus core, a Grunty food; 38 and 67 from 38 a Gott statue; 67 from 39 a Zeit statue, from 40 to 42 the Spring of Myst, from 66 a drain; anything else (`ItemAddMenu` opening it) the story's |
| `Shop` | piney-fieldui `shop` `BuyMenu`'s OK |
| `Trade` | piney-fieldui `trade` |
| `Gift` | piney-fieldui `breeder` (the Grunty's present) |
| `Drain` | piney-fieldui `drain` `evolve` (the bracelet's growth) |
| `Event` | piney-event `exec` `ItemAdd` (and `ItemAddMenu` outside play), Kite's bag only |

A foe is `Foe::Enemy(row)` or `Foe::Boss(row)` (`chara::foe_of`). An
enemy's is its `base->id`, which on every volume is its `enemyTbl` row
(`foe_ids_are_their_rows`). A boss's is its own `bossTbl` row
(`Boss::own_row`): its code's, or Corbenik's second and third forms'
(8, 9), not `base->id`, which changes in a fight (Tarvos's guards put
rows 42 and 43 under him, its drain row 6 back).

A place (`Session::place`) is `Town(Town)` for area 0; `Area { server,
words, story }` for a field or dungeon whose `WORLD_MAN.event` is the
scene's field (`story` the field when not 0, a generated area); else
`Story(field)`, a story map or an arena, which keeps the last area's
`WORLD_MAN`. `Floor { dungeon, floor }` only in a dungeon: field type 4's
lake is dungeon 0.

## The journal

`recent.jsonl` in the port's folder (`Places::recent`), one entry a line,
newest last:

```
{"volume":"Mut","at":6678,"time":1796188138,"event":{"kind":"Entered","place":{"Area":{"server":"Theta","words":[162,190,205],"story":66}},"floor":null}}
```

`time` is the clock's seconds since 1970. The game's window (`App::listen`,
a windowed run with the port's folder there) attaches a `Journal` to every
session it makes (a boot from the launcher, the console's `story N`).
A frame's lines are one append and a flush; past `KEEP` (2000) lines and a
quarter more, the newest 2000 are written to `recent.jsonl.new` and
renamed over it. A write that fails is said once in the log and the game
goes on.

`Tail` (the launcher) reads what was added since its last look; a half
line waits for its end; a file shorter than what was read, or whose first
line changed (trimmed), is read again from its start; a line it cannot
parse (a later build's event) is skipped. It keeps the newest 2000.

## Tests

- piney-events: the events read back as JSON, the hub's frames (raised in
  a frame told with its number, after what was held; nothing collected
  with no observer; nested frames and an unwound one), the view, the
  journal tailed while written, a half line, the trim.
- piney-game `session::tests::listening`:
  `a_fight_listened_to_is_the_same_fight` runs Infection's event 3 fight
  and Data Drain with an observer and without: the frames (title, draw
  list, save) match, and the observer heard `Fought`, `Drained` and
  `GotItem { from: Drain }` in that order, of the foe fought and an item
  the drain gave. `listening_changes_nothing` (ignored, `PINEY_PADLOG`)
  replays a player's pad log through the launcher with the journal and an
  observer attached at the boot, and again with none: every frame's title,
  events, draw list, save and samples match.
- piney-launcher: the Recent tab's rows and links (`recent`), and
  `recent_rows_open_their_rows`.
- piney-game `a_drained_boss_is_beaten_after_its_drain` (ignored, about
  a minute: Tarvos under god, Fought, Drained, then one Defeated) and
  `corbeniks_forms_end_in_one_defeat` (ignored, about two: three forms
  fought, one Defeated, the third's).
- piney-event `a_skill_learned_is_told`, piney-desktop
  `a_write_is_told`, piney-battle `foe_ids_are_their_rows`.

## The bosses' exits

A boss's fight ends when its task exits (`BossBase::exit`, which the
world reads once a frame for the boss of its run). Every boss reaches
its exit from its death, act 14 (`OnThinkDead`, `OnThinkDie`): HP to 0
through `ccBoss::Affect` or the class's own, or for Kyvia her cores gone
(`live_flg` 0; the fourth fight sets her HP back to its maximum before
she leaves, so HP is not the test). A Data Drain never ends a boss: its
affect 21 refills the boss (a tenth of its maximum, Skeith's 4500,
Fidchell's and Macha's and Tarvos's Epitaph HP, Gorre's three at 6000)
and the fight goes on to that death, so a drained boss is told
`Drained` at the drain and `Defeated` at its death.

| exit | case | raised |
| --- | --- | --- |
| skeith.rs `action` (act 14, 30 frames on) | death | Defeated |
| innis.rs `action` (act 14, 30 frames on) | death | Defeated |
| magus.rs `on_die` | death | Defeated |
| fidchell.rs `on_dead` | death | Defeated |
| gorre/message.rs `Msg::Dead` (Gorre in act 14 since `fall`) | death of the three | Defeated |
| macha.rs `on_dead` | death | Defeated |
| tarvos.rs `on_dead` | death | Defeated |
| kyvia.rs `dead` (fights 1-3) | death (cores gone) | Defeated |
| kyvia/fourth.rs `dead` | death (cores gone, HP refilled) | Defeated |
| corbenik/first.rs `on_die` | form change: `next_form` remakes the second form | Fought (the second form) |
| corbenik/second.rs `on_die` | form change: event 313's block 19 makes the third | nothing (the third's Fought follows) |
| corbenik/third.rs `on_exit` (from `on_die`) | death | Defeated |

The other `exit` writes are parts' and never the run's boss: Innis's
mirror (innis.rs), Corbenik's eyes and killer eyes (eye.rs: the killer's
constructor and `on_exit`), roots (second.rs: the constructor and three
in `root_think` and the roots' fall) and seeds (seed.rs), Gorre's
brothers (brother.rs), Kyvia's gomoras and cores (gomora.rs, core.rs),
Magus's leaves (leaf.rs); blur.rs's is the blur effect's own.
`a_drained_boss_is_beaten_after_its_drain` (Tarvos) and
`corbeniks_forms_end_in_one_defeat` hold it.

## Unknown

Nothing.
