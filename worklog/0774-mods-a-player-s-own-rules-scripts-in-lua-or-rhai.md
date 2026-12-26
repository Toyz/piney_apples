---
number: 774
title: Mods: a player's own rules, scripts in Lua or Rhai
date: 2026-12-26
area: engine, script, tooling, ui
files: crates/piney-mods/src/lib.rs, crates/piney-mods/src/script.rs, crates/piney-mods/src/lua.rs, crates/piney-mods/src/rhai.rs, crates/piney-mods/src/room.rs, crates/piney-mods/src/view.rs, crates/piney-mods/src/actions.rs, crates/piney-rules/src/hook.rs, .cargo/config.toml
started: 2026-12-26T01:54:18-07:00
took: 2h 3m
---

# 774. Mods: a player's own rules, scripts in Lua or Rhai

Not the game's. A player can now add rules of their own, scripts in a folder
beside the program, on the same hooks the bundled rules have ([[658]]). How to
write one is on [the mods page](../docs/port/mods.md); this is why it is built
as it is.

## One core, two languages

`crates/piney-mods` is a host behind `piney_rules::Rule`, so the game knows
nothing of mods: a mod's rule has its switch, its settings, its state in the
save's sidecar, the save states, the rewind and the pad log as a bundled rule
has. A script is Lua or Rhai. Both stand behind one small trait (`Compiled`: which
functions there are, and a call), and everything else is written once:

- **Views** go through their serde shape into plain values (`view.rs`), so a
  new hook, or a new field of one, reaches scripts with nothing written for it.
  An enum's variant is at `what`.
- **Actions** are functions a script calls (`remove`, `use_item`, `reveal` ...),
  noted down and handed over only when the call has ended well. A call that
  fails does nothing, and leaves the rule's state as it was.
- **The hooks** are listed once in `piney_rules::hook` (`hooks!`), which makes
  their kinds and the names of a script's functions.

`Action` and `Look` are no longer `non_exhaustive`: a test of `piney-mods` matches
every one, so an action with no function for scripts does not build.

## Each call starts afresh

A script's globals do not outlast a call; `this.saved` and `this.run` do, and
nothing else. A rule that kept a count in a global would keep it through a load,
a save state and the rewind, and a replay would go another way than the play it
records. For the same reason nothing random or timed is in reach: no clock, no
dice, no files, and not Rhai's own `sleep`, which is one step to its counter and
would hold the game up for as long as it says. A call is stopped by a count of
steps (200,000) and not by time, so it stops at the same place on every computer.

## Two ways past a step count

Both were found by trying them, after the limits on steps and memory stood:

- `local t = {} for _ = 1, 30 do t = { t, t } end this.saved = t` is 30 small tables
  in Lua and 2^30 values once written out for the save, outside Lua's memory. What a
  call hands over now has a bound of its own (`room.rs`, 10,000 values, 1 MB of
  text, 32 deep), one for both languages.
- `let a = []; loop { a = [a]; }` in Rhai is a list as deep as its steps allow. Rhai
  measures, copies, prints and drops it by calling itself, and the program ended
  with an overflowed stack. A Rhai script now has a thread of its own with 64 MB of
  stack, where 16 were enough for the deepest its limits allow (10,000 lists and
  as many tables); the calls go to it one at a time over a channel. A thread for
  each call was tried first and cost 0.1 ms a call.

Such a list still takes seconds to be refused, as each round copies all of it;
nothing but a clock would stop it sooner, and a clock would make replays differ.

## Luau, not LuaJIT or Lua 5.4

Read in their sources. LuaJIT's compiled code does not look at the debug hook
unless it is built with `LUAJIT_ENABLE_CHECKHOOK`, which is off by default, so an
endless loop in a mod would hang the game unless the compiler were switched off,
and then nothing is left of its speed. LuaJIT and Lua 5.4 both seed the hash of
their strings at random at each start, so `pairs` gives a table's keys in another
order on another run: a rule that goes through a table could answer otherwise in a
replay. Luau has an interrupt its loops and calls always look at, no seed, and
libraries that can be made read-only, so a script cannot hide anything in
`string` from one call to the next.

## A folder and its manifest

A mod is a folder with a `mod.toml` and its scripts. The manifest is read and the
script compiled before a rule is registered, and a mod's rules are registered all
or none (`register_all`): the launcher's Rules page then says "Not loaded:" and
why, with the line. Two ids alike, a script with no hook's function in it, a file
outside the folder and a manifest for a later version are such faults. Mods are
read in the order of their folders' names, which is also the order hooks reach
them in.

## What a call costs

Measured on this machine in a release build (`tests::what_a_call_costs`, run by
hand: 2,000 calls each, two hooks with large views):

| hook | Lua | Rhai |
| --- | --- | --- |
| `map_drawn`, 60 hidden marks | 0.15 ms | 0.13 ms |
| `item_named`, a bag of 40 and 3 wearers of 5 | 0.45 ms | 0.35 ms |

The script starts afresh and the view is copied each time, so a call's cost
goes with the size of its view. A list of eight names is then 3.6 ms of a frame's
33 at the worst; no cache was built for it. A hook without a listener that is
switched on is never made.

## Checked

`piney-mods`, 17 tests: two of the three example mods in `mods/` are copies of
bundled rules, one in each language, and answer as those do
(`map_portals_is_portals_shown`, `orb_keeper_is_the_orb_on_arrival`); the same rule
in both languages gives the same actions and state; an endless loop, a flood of
memory and every library left out are held off; a failed call changes nothing. In
the game, `session::tests::rules`: the test's rule that takes a dungeon's boxes
away, written in Lua and in Rhai, leaves the dungeon as the one in Rust does, and
its count comes through a save, a state file and the rewind. A third script asks
for nonsense at every hook (boxes and rooms that are not there, mails without a
text, replies past the end): `a_wild_mod_does_no_harm` walks a dungeon and
`a_wild_mod_s_mails_can_be_read` the desktop with it, with overflow checks on. A
mail with more than two replies is now refused where it is asked for, as the window
has two. The whole of `piney-game`'s tests pass, and the Rules page was looked at with
three sound mods and two faulty ones.

## What Luau brings with it

It is C++. The Linux programs now need `libstdc++.so.6`, which every desktop has
and the README names. On Windows a program that needs `VCRUNTIME140.dll` does not
start on a computer without Microsoft's redistributable, and looking at 0.1.17's
showed that it already did: `.cargo/config.toml` now links the C runtime in
(`crt-static`), and the launcher's workflow fails if the program names one of
those libraries. `luau0-src` is only a build script's dependency to Cargo, so the
licences page's list (`piney-launcher`'s `build.rs`) names it by hand.

**Still unknown:** nothing
