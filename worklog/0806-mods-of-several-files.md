---
number: 806
title: Mods of several files
date: 2026-12-26
area: script, tooling
files: crates/piney-mods/src/files.rs, crates/piney-mods/src/packed.rs, crates/piney-mods/src/switches.rs, crates/piney-mods/src/manifest.rs, crates/piney-mods/src/lua.rs, crates/piney-mods/src/rhai.rs, crates/piney-launcher/src/app/rules_page.rs, mods/small-quest/quest.lua
---

# 806. Mods of several files

A mod was one script, its manifest and folders of pictures, sounds and texts. It can
now be as many scripts and lists as its maker likes, lean on another mod, come as one
`.zip`, and be switched off by itself. This is the second step of
`plans/modding.md`.

**Scripts in parts.** Lua's `require("lib.place")` and Rhai's
`import "lib/place" as place` find a file in the mod's own folder.
`read("quests.toml")` gives a TOML or JSON file as tables and lists, and a `.txt` as a
text. All of it is read once, as the mod is loaded, and kept in memory: a script never
touches the disk while the game runs, so what it answers depends on what it is told, its
saved state and its own files, and a rewind or a pad log plays again the same. In Lua a
module is run afresh for every call, as the rest of a script is, so that nothing can be
kept in its locals behind the save state's back; data tables are frozen, and one copy
serves every call.

**What it may read** is the mod's folder and no more: 1 MB a file, 16 MB and 1000 files in
all, eight folders deep; names that begin with a dot and the folders `textures`, `sounds`,
`text` and `tables` are left out, for those are read by other parts.

**A mod on another.** `needs = ["other"]` in the manifest refuses the mod where the
other is not there or is off, with the reason on the Rules page, and lets it take the
other's files as `@other/lib/place`. `after = ["other"]` only orders the two where both
are there. Order is by the folder's name otherwise, as before; two mods that need each
other are both refused, as is the later of two with one `id`.

**A zip** in the mods folder is unpacked beside it into `.unpacked/NAME` and read from
there, again when its size or time changes. Names that lead out of the folder and links
are passed over, and 200,000 files and 16 GB are the most, counted as they are read and
not as the zip says. The `zip` crate is taken with deflate alone, under MIT.

**A switch each.** Rules were switched one by one and a mod that only brings pictures not
at all. Each mod has a row with a switch on the launcher's Rules page now; the ones off
are kept in the file `.off` in the mods folder, so it goes with the folder and holds for
the game started without the launcher too.

The bundled example `mods/small-quest` is three files now: the quests in `quests.toml`,
what tells a place in `lib/place.lua`, and the rule. `piney-mods`' own tests hold each of
these (`tests/files.rs`), and `both_languages_have_every_function` calls every function
and question in both languages: it found that `note_item`, `offer_item` and `heal` had
been given to Rhai with one value fewer than they take, which no release has had.

**Still unknown:** nothing
