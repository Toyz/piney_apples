---
number: 658
title: Rule hooks: piney-rules, with Dungeons remember and Helba's mail rebuilt on them as the first bundled rules
date: 2026-12-12
area: engine, world, save, ui, script, test
files: Cargo.lock, Cargo.toml, README.md, crates/piney-audio/src/hsyn.rs, crates/piney-audio/tests/hsyn.rs, crates/piney-battle/examples/battle_probe/enemy_motion.rs, crates/piney-battle/examples/battle_probe/evparty.rs, crates/piney-battle/examples/battle_probe/fellow.rs, crates/piney-battle/examples/battle_probe/main.rs, crates/piney-battle/examples/battle_probe/spawn.rs, crates/piney-battle/src/boss/corbenik/second.rs, crates/piney-battle/src/boss/corbenik/stardust.rs, crates/piney-battle/src/boss/fidchell/eff.rs, crates/piney-battle/src/boss/gorre.rs, crates/piney-battle/src/boss/gorre/message.rs, crates/piney-battle/src/boss/innis.rs, crates/piney-battle/src/boss/kyvia.rs, crates/piney-battle/src/boss/kyvia/fourth.rs, crates/piney-battle/src/boss/magus.rs, crates/piney-battle/src/boss/systems/mod.rs, crates/piney-battle/src/gimetc.rs, crates/piney-battle/src/weapon.rs, crates/piney-controls/src/pads/hid/reader.rs, crates/piney-data/Cargo.toml, crates/piney-data/src/field/generate.rs, crates/piney-data/src/lib.rs, crates/piney-data/src/no_cheese.rs, crates/piney-demo/Cargo.toml, crates/piney-demo/src/lib.rs, crates/piney-demo/src/opening.rs, crates/piney-desktop/Cargo.toml, crates/piney-desktop/src/card.rs, crates/piney-desktop/src/content.rs, crates/piney-desktop/src/extras.rs, crates/piney-desktop/src/lib.rs, crates/piney-desktop/src/mail.rs, crates/piney-desktop/src/save.rs, crates/piney-desktop/src/savesys.rs, crates/piney-desktop/tests/desktop.rs, crates/piney-effect/src/convergence.rs, crates/piney-effect/src/drawelm.rs, crates/piney-effect/src/fall.rs, crates/piney-effect/src/particle/condition.rs, crates/piney-effect/src/particle/starters.rs, crates/piney-effect/src/summoned.rs, crates/piney-effect/src/tarvos.rs, crates/piney-effect/src/upheaval.rs, crates/piney-event/Cargo.toml, crates/piney-event/src/extras.rs, crates/piney-event/src/host.rs, crates/piney-event/src/lib.rs, crates/piney-event/src/vm/exec.rs, crates/piney-event/src/vm/mod.rs, crates/piney-fieldui/examples/fieldui_probe.rs, crates/piney-fieldui/src/disp.rs, crates/piney-fieldui/src/menus/chat.rs, crates/piney-fieldui/src/menus/chat_member.rs, crates/piney-fieldui/src/menus/skill.rs, crates/piney-fieldui/src/menus/target.rs, crates/piney-game/Cargo.toml, crates/piney-game/src/console.rs, crates/piney-game/src/desktop.rs, crates/piney-game/src/desktop/openings.rs, crates/piney-game/src/ev_host.rs, crates/piney-game/src/lib.rs, crates/piney-game/src/mode.rs, crates/piney-game/src/session.rs, crates/piney-game/src/session/tests/kyvia_fourth.rs, crates/piney-game/src/session/tests/kyvia_third.rs, crates/piney-game/src/session/tests/mirror_world.rs, crates/piney-game/src/session/tests/no_cheese.rs, crates/piney-game/src/session/tests/rules.rs, crates/piney-game/src/settings/mod.rs, crates/piney-game/src/settings/table.rs, crates/piney-game/src/states/tests.rs, crates/piney-game/src/toppage.rs, crates/piney-game/src/world.rs, crates/piney-gen/src/placement/field.rs, crates/piney-launcher/src/save_edit.rs, crates/piney-mpeg/src/decoder.rs, crates/piney-rules/Cargo.toml, crates/piney-rules/src/action.rs, crates/piney-rules/src/book.rs, crates/piney-rules/src/bundled/dungeons_remember.rs, crates/piney-rules/src/bundled/mod.rs, crates/piney-rules/src/bundled/old_worlds.rs, crates/piney-rules/src/hook.rs, crates/piney-rules/src/lib.rs, crates/piney-rules/src/mail.rs, crates/piney-rules/src/sidecar.rs, crates/piney-viewer/src/mesh.rs, crates/piney-world/Cargo.toml, crates/piney-world/examples/world_probe.rs, crates/piney-world/src/carry.rs, crates/piney-world/src/chara/party.rs, crates/piney-world/src/combat/boss.rs, crates/piney-world/src/combat/mod.rs, crates/piney-world/src/dungeon/mod.rs, crates/piney-world/src/grunty/mod.rs, crates/piney-world/src/hit.rs, crates/piney-world/src/lib.rs, crates/piney-world/src/no_cheese.rs, crates/piney-world/src/rules.rs, crates/piney-world/src/world.rs, docs/README.md, docs/engine/desktop.md, docs/port/launcher.md, docs/port/no-cheese.md, docs/port/rules.md, plans/event-language.md
started: 2026-12-12T10:49:26-07:00
took: 3h 6m
---

# 658. Rule hooks: piney-rules, with Dungeons remember and Helba's mail rebuilt on them as the first bundled rules

Not the game's. The port gains a layer of rules that may change play:
hooks at fixed points hand a rule plain data, the rule answers with
actions, and the port keeps the rule's state for it.
`docs/port/rules.md` is the reference. The no-cheese mode (653) and the
port's mail from Helba ("Old Worlds") move out of the core onto it, as
the two bundled rules; behaviour is unchanged, checked against 653's
fixtures and today's mail tests.

## The layer

- **Its own crate**, `piney-rules`, not `piney-events`. Those events
  only observe and promise that listening never changes the game; the
  launcher and the journal build on that promise. Rules act, keep saved
  state and need `SaveData`.
- **`Rule`**: `manifest()`, `hook(cx, &Hook, &mut State) -> Vec<Action>`,
  `migrate(&Legacy, &mut State)`. A rule keeps nothing between calls;
  the views and actions are plain serde data, `#[non_exhaustive]`, so a
  WASM or script host can stand behind one `impl Rule` later.
- **Reached** when it listens to the hook and is on, or has something
  under way (`run` not null). That keeps 653's "turned off mid-visit
  still records".
- **No rule on**: each hook point asks `Book::listening` first and builds
  nothing when no rule listens. No hook draws from a generator.
- **Hooks**: dungeon entered (after `EntryGimmick`'s setters; may
  `Remove` placed objects and set the room's `Breakables`), statue opened,
  room left, dungeon left; game started (`carried`), desktop entered
  (`first`), mail sent (from the VM's `mail_add`, right after the game's
  delivery), mail read, mail replied. Mail actions: `Deliver` (new or
  read, `Order` Last, First, Before, After) and `MarkRead`.

## State

- **`SaveState::rules`, a `Book`**: the switches (refreshed from the
  session each frame) and each rule's `State`: `saved` (JSON text, goes
  with the save), `run` (the running game only: a load clears it) and its
  port mails. Being in the save state, save states, their files and the
  rewind ring take it with no more code.
- **JSON text, not a Rust type per rule**: the state crosses to a host
  outside Rust as the same bytes, and the save state's serde needs no
  type per rule.
- **One sidecar per slot, `dhdataNN.rules`** (format 2: the slot's blake3
  and every rule's saved state and mails), not one per rule. The card's
  moves already handle one name beside a slot (import, the editor's
  re-stamp, undo, the pad log's card); a rule added later needs nothing
  from them. Rules with nothing kept are left out; with none, the file
  goes.
- **0.1.13's `.nocheese`** (format 1) still reads; its dungeons go to
  Dungeons remember's `migrate`. The next save writes `.rules` and
  removes `.nocheese`. Until then the editor re-stamps each file in its
  own layout, and import and undo carry both names.
- **The pad log** gets `rule ID on|off` (and setting) lines at power-on
  and on each change. The session takes them as console lines, so
  `--replay` switches the rules as the run had them.
- **Switches**: the bundled rules' Settings rows (`no_cheese_dungeons`,
  and a new `old_worlds_mail`), `settings.toml`'s `rule.ID` and
  `rule.ID.SETTING` lines for a rule without a row, and the console's
  `rule` and `rules`.

## Dungeons remember on the hooks

The four design calls stand as settled:

- the statue opened forgets the dungeon;
- Gott statues only;
- a half-done portal counts as cleared;
- off keeps the memory.

The core now only reports and removes: `piney_world::rules` builds the
views from the entry control, `World::rules_entries` and `rules_leave`
fire the hooks, and `Combat::start_entries` applies `Remove` and
`Breakables`. `Carry::rule_room` holds the room's key and dummies until
the room is left. `piney_data::no_cheese` and `piney_world::no_cheese`
are gone; the rule's types keep 0.1.13's JSON names.

One change of storage: an empty memory is written as `null`, so nothing
of the rule's goes in the sidecar, as 653 wrote no file then.

## Old Worlds on the hooks

- **Today's behaviour, kept.** On Infection the `MailSent` hook fires in
  the VM's `deliver`, straight after event 1 delivers Yasuhiko's mail
  (4). The rule delivers Helba's then, before 5 and 320. Event 1's ops
  run back to back, so it is the place the event patch put it, and the
  patch is gone. On the later volumes a new game gets it read where
  `ReadNewMail` puts it.
- **Carried saves**: CONVERT's `ConvGame` leaves the mail lists alone, so
  a save that had it keeps it as it was. The rule carries (its mapping
  comes from the previous volume's sidecar).
- **A fix, not a keep**: a carried save that never had the mail (a PS2
  save) did not get it on any later volume. It now gets it read, first in
  the order, as the oldest mail. Today's code could not do that: it gave
  the mail on new games only.
- **No mail number in any rule.** The book hands out port slots from
  `PORT_SLOTS` = 375..512, the highest free first, and keeps the mapping
  in the rule's state. The volumes' tables use 0-325 (Infection) and
  0-374 (Mutation on), checked in the tests. The range is the same on
  every volume, so a slot is stable across a carry, which needs it.
  Helba's, the first given, is 511, 0.1.13's.
- **0.1.13 saves**: at load, the port slots the save uses that no rule
  holds are offered to `migrate`; Old Worlds claims 511.
- **The special cases are gone**: `piney_desktop::extras`,
  `piney_event::extras`, the event-1 patch in `Vm::of_disc`, the
  mailer's table padding to 512, the title's `extras::new_game`, and the
  harness's and tests' uses. The mailer shows a rule's mail over its slot
  from the book. A slot past the table with no rule's mail shows an empty
  row, as the padded table did.
- **Settings**: a row of its own, "Helba's mail" (`old_worlds_mail`,
  Gameplay, on, live). Off: no port mail arrives; one already in the box
  stays.

## A bug of 653's on main

At Title to Desktop the session copied only the title's save
(`demo.save()`), so the sidecar a title Load read into
`demo.state.no_cheese` was dropped. A loaded save played on with an
empty memory until its next load in The World. The copy now takes the
book too (`state.rules = demo.rules().clone()`).

## Clippy 1.100

The toolchain update the day before brought new `needless_range_loop`
and `redundant_clone` hits on main's code (about 70 sites). They are
rewritten as iterators with the order of reads and writes unchanged, in
their own commits.

## Checks

Clippy at zero (workspace, all targets, and the trace feature), fmt,
`cargo deny check`; the workspace suite with and without `work/`; the
targeted harness (dungeon_rs, dungeon_rt, map_rs, lights_rs, area_rs,
world_rs, desktop_savemenu_rs, desktop_data_rs, save_init_rs, demo_rs,
fieldui_rs, battle_spawn_rs) on all four volumes: 48 runs, all OK (the
skips are the tests' own per-volume ones).

## Tests

- **653's no-cheese tests**: their assertions are unchanged; they switch
  the rule as the row does and read its state from the book. "Saved with
  nothing remembered" now checks that nothing of the rule's is beside the
  slot. On the later volumes the sidecar stays for Helba's mail.
- **New** (`session::tests::rules`):
  - a toy rule (`no_boxes`) removes every box at entry; its state
    survives a save and load, a state file, the rewind, and a recorded
    pad log replayed frame for frame;
  - every rule off plays the 653 walk as main: Infection against the
    fixture, the later volumes against the fixture walk with the port's
    mail slots left out of the hash;
  - Helba's mail on each later volume's new game, and none with the rule
    off (the save otherwise identical);
  - Infection with the rule off;
  - the mail through a state and the rewind;
  - the carry from Infection to Quarantine (as it was; read and first for
    a PS2 save; none off);
  - a 0.1.13 save (511 and a `.nocheese`) loads, migrates and saves as
    `.rules`.
- A toy rule hears each `MailRead` on the desktop (`desktop::tests`),
  and in `piney-desktop`'s tests a toy rule's mail with two replies is
  listed from its port slot, opened and replied (`MailReplied` heard; a
  mail that waits for a reply is never marked read, so it raises no
  `MailRead`), then its notice marked read (`MarkRead`).
- `openings_match_the_game` runs with every rule off, against the game's
  recording.

**Still unknown:** No WASM or script host exists yet: the interface is
shaped for one (plain views, JSON state, non-exhaustive enums), but
nothing outside Rust has run behind it. Loading rules from a mods
folder, the sandbox, a manifest file format and load order between rules
that answer one hook are not built (plans/event-language.md). The toy
rule's pad-log replay test plays the log on a session made in the
dungeon, not through `main`'s `--replay` and the launcher; the window's
own recording of `rule` lines (`App::apply_rules`) is covered only by
`Config::lines_since`'s unit test. `DesktopEntered` and `MarkRead` have
no bundled rule using them.
