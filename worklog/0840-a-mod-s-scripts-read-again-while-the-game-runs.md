---
number: 840
title: A mod's scripts read again while the game runs
date: 2026-12-28
area: script, tooling
files: crates/piney-game/src/extra/console.rs, crates/piney-game/src/extra/logging.rs, crates/piney-game/src/lib.rs, crates/piney-game/src/session.rs, crates/piney-game/src/session/console.rs, crates/piney-game/src/session/settings.rs, crates/piney-game/src/session/state.rs, crates/piney-game/src/session/tests/mod.rs, crates/piney-game/src/session/tests/own_files.rs, crates/piney-mods/src/files.rs, crates/piney-mods/src/lib.rs, crates/piney-mods/src/lua.rs, crates/piney-mods/src/rhai.rs, crates/piney-mods/src/script.rs, crates/piney-mods/src/tests.rs, crates/piney-rules/src/book.rs, crates/piney-rules/src/lib.rs, crates/piney-game/src/session/tests/mods_again.rs, crates/piney-mods/src/again.rs, crates/piney-mods/src/tests/again.rs
started: 2026-12-28T00:55:06-07:00
took: 41m
---

# 840. A mod's scripts read again while the game runs

Whoever writes a mod had to start the game again for each change to a script, and
found what a script had printed, or why a call had failed, in the log file. Now
`mods reload` at the game's console reads the scripts again while the game runs,
`mods watch` does so by itself whenever a file is saved, and all that scripts say is
shown in the console as it happens.

## Reading again

`piney_mods::reload` (`again.rs`) reads the mods folder as the start does and compares
the files a mod's scripts may use with those its rules in use were made of
(`Files::same`). A mod that has not changed is left alone. One that has, or that
needs one that has, is made whole first (`Made::of`, the same the start uses), and
only then do its rules take the place of the old ones in the registry
(`piney_rules::replace`, which refuses all or nothing). So a slip of the pen leaves
the game with the script it had, and says the file and the line.

The registry's rules are held for as long as the program runs, by `&'static`. A
script replaced is therefore not given back; giving it back would put a count on
every rule's every hook for the sake of a few edits in an evening.

What a book remembers for a rule goes by its id and stays: `this.saved`, `this.run`,
its mails. What holds only while a rule is there (its air, its music, its buttons,
its menus) goes when the new manifest has no such rule: `Book::configure` did that
when a switch changed, and it is a function of its own now (`rules_replaced`), since
here no switch has. The session asks the `draw` hook again as well.

Only scripts and their data are read again. Pictures, sounds, tables, models and files
of the disc are in use by the time a player could change one, some of them in tables
that the whole program holds as fixed; they wait for the next start, and the page
says so.

## Watching

A thread looks twice a second at the size and the time of every file a script may
use (`Watch`), and tells of a change once two looks in a row have found the same: an
editor may write a file in two goes, and half a script would be said to have a fault.
It ends with the `Watch` that holds it. A replay is not disturbed by it.

## What scripts say

Lines of `print`, of the new `warn` and of failed calls go to the log under a target
of their own (`piney_mods::SAYS`), which the console shows whatever the level; before,
it had only warnings. Lua's `print` gave a table as `table: 0x...`; both now
write it with what is in it, its list first and then its names in order, eight tables
deep and 2000 letters at most. Rhai did so already.

Held by `tests::again` in piney-mods (both languages: a script changed, one with a
fault, a mod that had a fault at the start, a rule renamed, a library changed, a file
seen once; how a table is written), `rules_take_the_place_of_others` in piney-rules
and `session::tests::mods_again` in the game, where a script's light changes in the
middle of a field and goes when its rule is taken out of the manifest.
In a window of its own it was watched at work as well: a script saved under
`mods watch` was running about a second later, and its two faults, one in the script and
one as it ran, stood in the console with file and line.

**Still unknown:** whether anybody wants pictures, sounds or tables read again as well
