---
number: 879
title: The toolset's console, readable
date: 2026-12-29
area: tooling, ui
files: crates/piney-launcher/src/toolset.rs, crates/piney-game/src/session/console.rs
started: 2026-12-29T09:42:54-07:00
took: 1h
---

# 879. The toolset's console, readable

The Console tab of the toolset ([[873]]) was hard to read. It was a line to type in and under it one
grey text after another: what the console had said, with no word of what it had been asked. What
there is to type was shown by `help` alone, twenty commands in columns that are made with spaces, in
a typeface whose letters are not all of one width. The line went away with the rest as one scrolled.

- **The line stays where it is**, above the page.
- **The commands are rows**: the name with what it takes, and what it does. While a line is typed
  only those are left that it can become, and the last one tells the rest there is to know. Tab
  finishes its name, and a click says it, or types it where something has to follow.
- **An answer has its columns.** The console parts them by two spaces or more, for a terminal's
  sake. The window reads that as a table and lays it out.
- The line that was typed stands bold over its answer. Up and Down bring earlier ones back.

For this the console had to say what it knows as data. `COMMANDS` is a list of `Command`, each with
its name, what it takes, what it does and what else there is to know, and `help` is that list
printed. Three more, for the rules and the mods, are answered by the game's own window and left out
of `help` there; the toolset's world has no window, so the tab lists them too. Every text begins
with what the command does now. "Kite's gold, plus N" had been one of them.

Looked at in the real window, in the nested desktop: the list, the list as `go` is typed, a line
finished by Tab, two answers and an earlier line brought back.
`a_line_becomes_a_command` and `an_answer_has_its_columns` hold the two halves of it.

**Still unknown:** nothing.
