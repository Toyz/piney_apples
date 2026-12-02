---
number: 628
title: The game tells what happens in play: piney-events, its journal and the launcher's Recent tab
date: 2026-12-01
area: engine, ui, test
files: crates/piney-events/src/lib.rs, crates/piney-events/src/hub.rs, crates/piney-events/src/journal.rs, crates/piney-events/src/view.rs, crates/piney-game/src/session.rs, crates/piney-game/src/session/tests/listening.rs, crates/piney-game/src/launcher.rs, crates/piney-game/src/lib.rs, crates/piney-battle/src/chara.rs, crates/piney-battle/src/entry.rs, crates/piney-battle/src/enemy_ai.rs, crates/piney-battle/src/damage.rs, crates/piney-battle/src/drain.rs, crates/piney-battle/src/exp.rs, crates/piney-fieldui/src/menus/getitem.rs, crates/piney-fieldui/src/menus/talk.rs, crates/piney-event/src/state.rs, crates/piney-event/src/vm/exec.rs, crates/piney-desktop/src/savesys.rs, crates/piney-world/src/combat/boss.rs, crates/piney-battle/src/boss.rs, crates/piney-launcher/src/app/database/recent.rs, crates/piney-launcher/src/app/database/view.rs, crates/piney-launcher/src/app/widgets.rs
started: 2026-12-01T21:35:42-07:00
took: 3h 28m
---

# 628. The game tells what happens in play: piney-events, its journal and the launcher's Recent tab

The game now says what happens as it plays through one typed trait, and
the launcher's Database page has a Recent tab that follows it live, as
plans/game-events.md set out. A run with every observer attached and with
none is the same run frame for frame: a player's pad log replayed through
the launcher on each volume gave identical titles, events, draw lists,
saves and samples on every frame (numbers below).

## The crate

`piney-events` (new, on piney-data's ids only, piney-data gaining an
optional `serde` feature for `Volume`, `Server` and `Town`) holds the
`Event` enum (non_exhaustive, serde tagged by `kind`, typed ids only),
`Observer` (`event(at, &Event, &View)`, then `flush(at)` once a frame),
the `Events` hub a session owns, the read-only `View` of the save (volume,
play time, Kite's level and gold, an item's count, an event done, the
volumes cleared) and `journal` (`Journal` the writer, `Tail` the reader).

The raise is a free function, `piney_events::raise(e)`, called on the line
where the port's game code does the thing. `Session::step` asks the hub to
listen before the frame (`Events::listen`) and takes what was raised after
it; a collector is put on the thread only when an observer is attached,
the model being `tracing`'s subscriber in scope. The alternative, an
outbox field on each subsystem (World, FieldUi, Combat, EntryCtrl, the
event VM's host) drained by the session, was dropped: it puts listener
state into the game's own structs (several `PartialEq` and cloned with the
save) and threads a queue through every menu's `Ctx`, where one call at
the game's line does the same and the game never sees it. Measured with
`raise_alone_costs` (release): a raise with no session listening is 2.9 ns
(one thread-local look), a frame with no observer 4.0 ns; events come a
few a minute.

## Where each event is raised

- `VolumeStarted`: `Session::bare` (power-on, held by the hub until the
  first frame).
- `Entered`, `FloorChanged`: `Session::enter_world`, the port's
  `ccSetupGameCtrl`, through `tell_scene`: a scene `Scene::changed` calls
  new is Entered; the same dungeon on another floor is FloorChanged; a
  room of the same floor says nothing. `Session::place` makes a town
  `Town`, a field or dungeon whose `WORLD_MAN.event` is the scene's field
  an `Area { server, words, story }`, anything else (a story map, an arena
  keeping the last area's `WORLD_MAN`) `Story(field)`.
- `Fought`: piney-battle `EntryCtrl::entry_enemy` (every enemy's entry),
  piney-world `Combat::start_boss` once its constructor has run (the
  first version read the row before it, and Corbenik's third form, made
  as code 7, was told as row 7, not its own 9), and the boss frame's
  `Out::Remade` (Corbenik's second form on the first's character).
- `Defeated`: piney-battle `enemy_ai`'s death beside `Out::Exp` (the
  `ccExpDistributor` call; `Out::KillRecord` is also pushed for a drain, so
  it was not used); a boss in `Combat`'s boss frame when its task exits
  from its death, act 14 (see the bosses' exits below).
- `ProtectBroken`: piney-battle `damage::protect`, both break branches.
- `Drained { foe, got }`: piney-battle `drain::drain`, with its drops.
- `GotItem`: piney-fieldui `getitem` (`GetItemMenu`'s add and
  `ReplaceItemMenu`'s swap), its source the game's own route to menu 29
  (list `prev`: 32, 84, 85 a box; 33 a trapped box; 34, 35, 37, 43 a
  breakable, virus core or food; 67 an idol's when 67 came from 38, else a
  drain's; `open_menu`'s -1, which `ItemAddMenu` takes, the story's);
  `shop` (Buy), `trade`, `breeder` (the Grunty's present), `drain`
  `evolve` (the bracelet's growth); piney-event `exec` `ItemAdd` (and
  `ItemAddMenu` outside play) for Kite's bag only.
- `Gave`: piney-fieldui `talk` `given` (Infection) and `gave` (Mutation on).
- `LearnedSkill`: piney-event `ScriptSave::add_skill` for `SaveData`, when
  the skill goes into a free slot.
- `LevelUp`: piney-battle `chara::check_level_up` (members in the fight)
  and `exp::level_up_absent` (members away, in the save).
- `Saved`: piney-desktop `SaveSys::write` on a write without error.

A foe is `Enemy(row)` or `Boss(row)` (`chara::foe_of`). An enemy's is
`base->id`; that it is the `enemyTbl` row was checked, not assumed:
`foe_ids_are_their_rows` holds it for every row on all four volumes. A
boss's was `base->id` too, until the Tarvos test below heard "Fought
Boss 42, ProtectBroken Boss 43, Drained Boss 6, Defeated Boss 6": its
guards (`set_def_mode`, `GUARD_ROWS`) put rows 42 and 43 under it and
its drain row 6 back. A boss is now its own row (`Boss::own_row`: its
code's, `bossFunc`'s index being the row, or Corbenik's second and
third forms' 8 and 9), whatever row its param holds that frame.

## The bosses' exits

The first version told a boss beaten when its task exited with HP at 0
or below, and left open which exits come with HP above. Walking the 27
writes of `exit` in piney-battle's `boss/` closed it from the code. Every
run's boss reaches its exit from its death, act 14 (`OnThinkDead`,
`OnThinkDie`): HP to 0 through `ccBoss::Affect` or the class's own, or
for Kyvia her cores gone (`live_flg` 0), and Kyvia's fourth fight sets
her HP back to its maximum before she leaves (fourth.rs `dead`, act
proccess 1), so the HP test would have missed her. A Data Drain never
ends a boss: affect 21 refills it (a tenth of its maximum in the base,
Skeith 4500, Fidchell 5000, Macha 6000, Tarvos 7000 in `on_drain`,
Gorre's three 6000) and the fight goes on to the death, so a drained boss
is `Drained` at the drain and `Defeated` at its death; no boss is drained
to its end. So `Defeated` is now act 14 at the exit.

| exit | case | raised |
| --- | --- | --- |
| skeith.rs `action` act 14 | death | Defeated |
| innis.rs `action` act 14 | death | Defeated |
| magus.rs `on_die` | death | Defeated |
| fidchell.rs `on_dead` | death | Defeated |
| gorre/message.rs `Msg::Dead` (Gorre in act 14 since `fall`) | death of the three | Defeated |
| macha.rs `on_dead` | death | Defeated |
| tarvos.rs `on_dead` | death | Defeated |
| kyvia.rs `dead` (fights 1-3) | death, cores gone | Defeated |
| kyvia/fourth.rs `dead` | death, cores gone, HP refilled | Defeated |
| corbenik/first.rs `on_die` | form change, `next_form` remakes the second | Fought (second form, row 8) |
| corbenik/second.rs `on_die` | form change, event 313's block 19 makes the third | nothing; the third's Fought follows |
| corbenik/third.rs `on_exit` from `on_die` | death | Defeated (row 9) |

The other 15 writes are parts', never the run's boss: Innis's mirror,
Corbenik's eyes, killer eyes, roots and seeds, Gorre's brothers, Kyvia's
gomoras and cores, Magus's leaves; blur.rs's is the blur effect's.
Corbenik's second form is told apart by its def
(`defs::CORBENIK_SECOND`, by address). `a_drained_boss_is_beaten_after_its_drain`
(Tarvos under god through event 310: Fought, Drained, then one
Defeated, all Boss 6) and `corbeniks_forms_end_in_one_defeat` (event 313
under god: Boss 7, 8 and 9 fought, one Defeated, row 9) hold it; the
second showed the constructor's row fault above. The i75 player log
(Quarantine, Corbenik) agrees: replayed, it now hears Boss 7, 8 and 9
fought and Boss 9 beaten, where the first version heard 7, 7 and 9.

## The journal

The game's window attaches `Journal` to each session it makes (a boot
from the launcher, the console's `story N`), writing `recent.jsonl` in
the port's folder (`Places::recent`): a frame's lines in one append and
flush, the newest 2000 kept (past 2500 they are written anew through
`recent.jsonl.new`). Headless runs (`--shot`, the harnesses) attach
nothing. `Tail` reads what was added since its last look, waits for a
half line, and starts again when the file is shorter than what it read
or its first line changed (a trim); the first version tested only the
length and read a trimmed file from the old offset
(`written_then_tailed_then_trimmed` caught it).

## The Recent tab

`app/database/recent.rs` and `view.rs`: the tab opens on the part played
last; on top, in the address panel's look, "You are here" while a game
runs on that part ("Last seen" otherwise) with the place as large as the
address's words, its line, and Open on Keywords; under it the entries
newest first, each play under Settings' section heading, each entry a row
in Settings' row look (`widgets::row`, new) 6 px apart as Settings' rows
are, the names chips, where it happened on a second line only where the
row above was elsewhere. A row opens its subject (a foe on Enemies, a boss
found by its `bossTbl` row among the codex's bosses; an item on Items; a
character on Characters through the new `Link::Member`); an Entered or
floor's row opens the area on Keywords with that place's column (Field,
Lake, F1...) lit as one band of tone down the Enemies and Treasure tables
and named under the heading (`Place::column`, moved from describe's
private `place_column`). Moves between an area's field and its dungeon
read "Went down to floor 1 of" and "Went out to the field of". The rows
are made when the journal grows or the part changes, not per drawing.

Before the design, Library, Settings and the Items and Keywords tabs were
shot in a nested KWin (own Xwayland, HOME, DBus) against a four-disc build
made by this branch's binary in scratch; the tab was then shot with the
journals the determinism runs wrote, live (the journal appended while
open: 16 entries became 36 on the next tick), with the pad's focus on a
row, and after Open on Keywords. Resident memory with the tab open on
Outbreak, a 48-line journal: VmRSS 391 MB, RssAnon 121 MB (the Items tab
on Infection in the same run, 379 MB and 112 MB; the difference is
Outbreak's codex). With 2000 entries: 392 MB and 122 MB.

Live: the game itself (`piney-apples --start 3 -- --mode dungeon:71
--mute`) ran in the same nested session before the window opened, so the
window found it running (`Game::Elsewhere`) and its journal (power-on,
then floor 1 of story area 71) showed as "You are here" with Open on
Keywords landing on F1 lit. Two faults showed and were fixed: the place
took the scene's server (the debug start's town, Theta) where story area
71 is Sigma's, so `Session::place` now takes a story area's own server
(`EVENTAREA_INFO.server`); and a new play's first Entered read "Went down
to" after the last play's rows in the same area, so a play's start now
clears the area the rows track. Resident memory with the game running
and the tab open: 391 MB, RssAnon 121 MB. `Drained`'s list of items is
built only while someone listens.

## Determinism

`session::tests::listening`:

- `listening_changes_nothing` (ignored; `PINEY_PADLOG`) replays a
  player's log through the launcher with a collecting observer and the
  journal attached at the boot (`replay_pad_log_booting`, new beside
  `replay_pad_log_with`), then with none, and compares each frame's title,
  events, draw list, save and samples. Infection (scratch talk.log, 1926
  frames: the power-on and Mac Anu), Mutation (the i74 player log, 28885
  frames: shop, towns, story area 66, seven gifts), Outbreak (i73's, 57798
  frames: story area 71's field and dungeon, 7 fights, 4 protects broken,
  3 defeated, 11 level ups), Quarantine (i75's, 69506 frames: Corbenik's
  three forms fought, the third beaten, a gift): all alike.
- `a_fight_listened_to_is_the_same_fight` runs Infection's event 3 fight
  and Data Drain (`drain_in_a_fight`) with an observer and without: the
  same frames, and Fought, Drained and GotItem from the drain in that
  order, the foe drained one fought and the item one the drain gave.
- `a_skill_learned_is_told` (piney-event) and `a_write_is_told`
  (piney-desktop) hold the two events no run raised: no pad log learns a
  skill or writes the card.

## Tests

The new crate's 7 tests; the touched crates' suites (piney-data,
piney-codex, piney-battle (162 unit tests), piney-event, piney-desktop,
piney-fieldui, piney-world, piney-game (367 passed, 155 ignored),
piney-launcher (51)); clippy `-D warnings` and fmt on all of them. The
python harnesses of the touched areas on all four volumes
(`PINEY_VOLUME`): test_battle_rs, _drain_rs, _flow_rs, _items_rs,
_enemy_ai_rs, _boss_rs, _fellow_rs, _kite_rs, _spawn_rs, test_fieldui_rs,
_shop_rs, _talk_rs, _trade_rs, test_event_vm, test_desktop_data_rs,
_savemenu_rs, test_gamectrl_rs, test_area_rs and test_world_rs: 76 runs,
all OK, the skips the same as main's sweep. The worktree had no
`tools/eemu_rs.so` (an ignored build artefact), so the first runs fell
back to the Python emulator, twelve times slower (battle_fellow_rs 213 s
against main's 18 s); copying main's in put them back to speed and
changed no result.

After the review's changes (the bosses' exits, the boss's own row, the
constructor's row, the story area's server, a play's start clearing the
area, `Drained`'s items built only for a listener) the same again: the
touched crates' suites (piney-game 367 passed, 157 ignored; the rest as
above), clippy and fmt, the determinism test on the four logs (all alike,
the same frame counts), the two boss tests, and test_battle_boss_rs and
test_world_rs on all four volumes.

**Still unknown:** nothing.
