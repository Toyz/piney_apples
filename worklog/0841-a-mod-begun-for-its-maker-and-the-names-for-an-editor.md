---
number: 841
title: A mod begun for its maker, and the names for an editor
date: 2026-12-28
area: script, tooling, ui
files: crates/piney-mods/src/begun.rs, crates/piney-mods/src/names.rs, crates/piney-mods/src/lib.rs, crates/piney-rules/src/hook.rs, crates/piney-game/src/lib.rs, crates/piney-launcher/src/app/mods_page.rs
started: 2026-12-28T01:36:33-07:00
took: 21m
---

# 841. A mod begun for its maker, and the names for an editor

The first thing someone who wants to write a mod met was a page to copy two files
from, and then an editor that knew none of the names on it. **New mod** on the
launcher's Mods page now begins one, `piney-game --new-mod NAME` does the same from a
command line, and what is begun has with it the names an editor completes.

## What is begun

`piney_mods::begin` makes a folder that was not there: a manifest with one rule and
one switch, and a script of a single hook that shows what a first script has to know,
what is kept (`this.saved`), a setting, `print` and `note`, each explained where it
stands. The folder and the rule's id are made of the mod's name, and numbered where a
folder is there already or a rule has the id: "Old worlds" becomes `old_worlds_2`. The
launcher does not ask for a name; the manifest is the place for it, and the page it
would go on has nowhere to type one.

## The names

The Lua language server (LuaLS, the "Lua" extension of Visual Studio Code) reads a file
that declares what a program gives its scripts. Such a file written by hand would be the
third place, after the code and the page, in which 86 functions, 15 questions and 54
hooks are told of, and the first to be out of date. So `names.rs` makes it from
docs/port/mods.md: its three tables have each function as it is called and what it
does, and the words an editor shows are the page's.

What a hook's `e` has is asked of the code. The views are `Deserialize`, and the first
thing a struct's `deserialize` does is to hand over the names of its fields: a
`Deserializer` that takes them and then fails is enough (`HookKind::fields`).

The two hold each other to account in `the_names_are_the_games`: every function takes as
many values on the page as in the code, and every field of every hook is named in its row.
Both held at the first run.

## Tried on the language server itself

LuaLS 3.19.4 was run (`--check`) over the begun mod and all the example mods with the
names in them. That is what the settings beside the names, `.luarc.json`, came from:

- Lua 5.2 with `utf8` is the nearest it knows to Luau; `+=`, `continue` and text in
  backticks are allowed one by one. `io`, `os`, `debug` and `coroutine` are taken out.
- `string.split`, `table.find` and five more of Luau's own are declared, since it has not
  heard of them.
- A variable in small letters with no `local` is reported by default. That is left as it
  is, because the hooks are declared: what it then reports is a hook misspelt.
- It does not know the type of a hook's `e` by the hook's name; the line
  `---@param e Arrived` tells it, and the begun script has it.

What is left are two scripts of the cheat mod that write `if a then b else c` as a value,
which Luau has and LuaLS does not, and three warnings in the White Devil that something might be
nothing. A server for Luau itself exists (luau-lsp) and knows the language whole. It was
not taken: it wants its settings in the editor's own files, and a file that ends in
`.lua` is not its to open unless told. It can be served from the same tables if anybody
asks.

The button was pressed in a desktop of its own: the folder opened with its two files, and
at the launcher's next start **My mod** stood among the player's, on, with its one setting.
`a_mod_is_begun` runs both first scripts and holds that a second mod of a name gets a
folder and a rule of its own.

**Still unknown:**
- whether anybody writes Rhai in an editor that could read such names
- whether players who write Luau want luau-lsp served as well
