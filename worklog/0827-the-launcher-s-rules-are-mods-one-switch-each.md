---
number: 827
title: The launcher's rules are mods, one switch each
date: 2026-12-27
area: ui, tooling
files: crates/piney-launcher/src/app/mods_page.rs, crates/piney-mods/src/lib.rs, crates/piney-mods/src/shown.rs, crates/piney-mods/src/manifest.rs, crates/piney-game/src/test_mods.rs, docs/port/launcher.md, docs/port/mods.md
started: 2026-12-27T14:14:53-07:00
took: 34m
---

# 827. The launcher's rules are mods, one switch each

The launcher's Rules page is the Mods page. Every rule the program brings is a mod to
the player, so the page has one list of cards: a picture (or the name's first letter),
the name, the version, whose it is, its line, and one switch. A card opens the mod's own
view, where its settings are.

## What was wrong

The Rules page had been made for a dozen rules and had grown by a heading at a time. A
mod of the player's stood on it twice: a row for the mod, with the switch that says
whether it is loaded, and under it a row for its rule, with the switch that says whether
it does anything. So a new mod read "Map portals On" and right below "Map portals Off",
and did nothing until the second one was found. And every setting of every rule was laid
out below its row: the 22 bundled rules and their 32 settings stood before the player's own
mods.

## One switch

`Launcher::switch_mod` works both. A mod shows on while it is not switched off
(`piney_mods::switch`, the file `.off`) and one of its rules is on, or it has none. Switched
on, it turns its rules on only if none of them was: which of several are on is left as the
player had it. A mod of several rules has a switch for each in its own view.

**A mod put into the folder is on.** `on` in a rule's manifest was `false` when left
out, so a mod did nothing until it was looked for; left out it is now `true` for a mod
of the folder, and `on = false` still says otherwise. For the two mods the program brings it
stays `false` (`SaidRule::kept`). This changes what a mod already in the folder does at the
next start, if the player never touched its rule's switch.

The tests felt this first. The rules of `piney-mods`' tests share one registry, and a
rule that is on when nothing is said reaches every other test's book
(`a_call_that_fails_does_nothing` had a stranger's action in its answer). The tests' own
mods say `on = false`, and so do the copies of the example mods the game's tests load
(`test_mods.rs`).

## A mod that is off has settings to show

Nothing of a mod that is off is loaded, so the registry had no rules of it and the page no
settings. The launcher plays no game: it reads the folder by `piney_mods::load_to_show`,
which registers such a mod's rules from the manifest alone, with no hook and no script
read, after those of all the mods that are on, so that an id both have is the other's
(`a_mod_that_is_off_is_shown`). The game's own `load` is as it was.

## Checked

The page was gone through by mouse and by keys in the nested desktop: a card opened, its
switch in the list and in the view, a number stepped, back to the card it came from, a mod
with a fault in its manifest, one of two rules, one with textures; and what
`settings.toml` and `.off` said after. `only_cheats_are_under_the_cheats_heading` holds
that everything the program brings is on the page once.
`--page rules` opens the page still.

**Still unknown:** whether players miss a way to see every setting at once, as the old page had them.
