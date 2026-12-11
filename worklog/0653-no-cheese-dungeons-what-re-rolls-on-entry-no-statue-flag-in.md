---
number: 653
title: No-cheese dungeons: what re-rolls on entry, no statue flag in the save, a sidecar per slot that keeps a Gott dungeon as left until its statue is opened
date: 2026-12-10
area: world, save, ui, test
files: README.md, crates/piney-data/Cargo.toml, crates/piney-data/src/lib.rs, crates/piney-data/src/no_cheese.rs, crates/piney-demo/examples/demo_probe.rs, crates/piney-demo/src/card.rs, crates/piney-demo/src/lib.rs, crates/piney-desktop/examples/desktop_probe.rs, crates/piney-desktop/src/card.rs, crates/piney-desktop/src/data.rs, crates/piney-desktop/src/lib.rs, crates/piney-desktop/src/save.rs, crates/piney-desktop/src/savesys.rs, crates/piney-fieldui/src/lib.rs, crates/piney-fieldui/src/menus/record.rs, crates/piney-game/src/lib.rs, crates/piney-game/src/mode.rs, crates/piney-game/src/session.rs, crates/piney-game/src/session/tests/convert.rs, crates/piney-game/src/session/tests/no_cheese.rs, crates/piney-game/src/settings/mod.rs, crates/piney-game/src/settings/table.rs, crates/piney-game/tests/no_cheese_off_infection.txt, crates/piney-game/tests/no_cheese_off_mutation.txt, crates/piney-game/tests/no_cheese_off_outbreak.txt, crates/piney-game/tests/no_cheese_off_quarantine.txt, crates/piney-launcher/src/save_edit.rs, crates/piney-world/src/carry.rs, crates/piney-world/src/combat/mod.rs, crates/piney-world/src/dungeon/mod.rs, crates/piney-world/src/lib.rs, crates/piney-world/src/no_cheese.rs, crates/piney-world/src/world.rs, docs/port/launcher.md, docs/port/no-cheese.md
started: 2026-12-10T22:05:11-07:00
took: 56m
---

# 653. No-cheese dungeons: what re-rolls on entry, no statue flag in the save, a sidecar per slot that keeps a Gott dungeon as left until its statue is opened

Not the game's: an opt-in mode, off by default ("Dungeons remember",
Settings > Gameplay, `no_cheese_dungeons` in `settings.toml`, live). A
random dungeon whose end holds a Gott statue remembers what was done in
it (chests and item boxes opened, breakables broken, portals cleared)
until the statue is opened. `docs/port/no-cheese.md` is the reference;
this entry has the findings and the choices.

![the Settings row](0653-no-cheese-dungeons-what-re-rolls-on-entry-no-statue-flag-in/no-cheese-setting.png)

## What re-rolls on entry

The layout and the placement of every box, portal and idol come from the
dungeon's seed (`GO` seeds `fieldrand` with `dungeonSeed`), so they are
the same on every entry. `WORLD_MAN::EntryGimmick` runs `SetItemBox`,
`SetMagicCircle` and `SetIDOL` whenever `entryFlag` is clear, and `GO(0)`
and `GO(1)` clear it: every entry makes everything again. What changes
from visit to visit is the state and the draws made when a thing is
opened: a chest's item (`rand()`), a portal's group (`ccRand`), a room's
breakable rows (`fieldrand(4)` per dummy on every room entry), a
breakable's drop (`rand()%3`) and the statue's item (`rand()`). The trap
roll (`ccRand()&3`, rows 1/3/5) never applies to the setters' boxes (row 0
or food).

| | INF | MUT | OUT | QUA |
| --- | --- | --- | --- | --- |
| EntryGimmick (main) | 0x001a1f20 | 0x001b6f70 | 0x001acfb0 | 0x001b47c0 |
| GO | 0x0019f8e0 | 0x001b4740 | 0x001aa770 | 0x001b1f80 |
| GO's entryFlag clears | 0x001a03b8, 0x001a0548 | 0x001b52b4, 0x001b5454 | 0x001ab258, 0x001ab410 | 0x001b2a68, 0x001b2c20 |
| ItemIdolMenu (gcmn) | 0x005477e0 | 0x00566510 | 0x00561fb0 | 0x004548f0 |
| its idolCount write | 0x00547960-84 | 0x0056669c | 0x00562154 | 0x00454a94 |
| deleteEventEntry (gcmn) | 0x00430200 | 0x00445b90 | 0x004409f0 | 0x00333300 |

INF gcmn only: SetItemBox 0x005beb30, SetMagicCircle 0x005bf590, SetIDOL
0x005be750, EntryBreakObject 0x005bff10, EntryBreakObjectMain 0x005bfc40,
ItemBoxMenu 0x00546450, ItemObjMenu 0x00546fd0, ccGimBox 0x004534a0,
entryCircleObject 0x00430360.

## The statue leaves no flag

`ItemIdolMenu` writes only `idolCount` (save +0x746e), a running count
over every statue. `deleteEventEntry` acts on `entRoot` 0 entries; a
random dungeon's idol is `entRoot` -1. So nothing in the save says a given
dungeon's statue was opened; the port watches it instead: a Gott idol
(rows 38-43; 44 is Zeit, 20 the lake spring) whose act is not 0 when a
room or the dungeon is left.

## Which dungeons, and the key

A dungeon counts when it is not a story dungeon, not the lake, not a
Zeit (time_sym 1) dungeon, field is not 14, and its slots hold a kind 2
(Gott) statue. It is keyed by server, the three words, the dungeon and
`dungeonSeed[dungeon]`, so a reseeded dungeon is a new one.

## Exactly as left, draws unchanged

On a remembered entry the setters run as always, so every draw is made in
the same order; then the objects they made that were not standing when
the dungeon was left are deleted (matched by circle or id, floor, block,
x and y within 1.0). A standing object is on the lists, `ent_root` -1 or
0, not fading, at rest. Breakables are kept per room: a row, or none once
broken; `fieldrand(4)` is still drawn for every dummy. The dummies are
taken at room entry (by keep time the next room's are built).

A visit is decided at a fresh entry and held until the dungeon is left,
whatever the setting does meanwhile: turning it on mid-dungeon starts
remembering from the next entry; turning it off mid-visit still records
that visit. Off, the memory is not forgotten, only not used.

## The sidecar

The memory lives in the save state (`piney_desktop::SaveState`), outside
the PS2 save, and on disk beside the slot as `dhdataNN.nocheese`: JSON
`{format, slot, dungeons}`, `slot` the blake3 of the slot's bytes as
written. The game's save writes it (or removes it when nothing is
remembered); the own volume's load (proccess 8) takes it only when the
hash is the slot's, so a slot overwritten by anything else loses it.
CONVERT (9) and a new game start empty. The launcher's import carries a
slot's sidecar with it (and backs up and removes the one it writes over);
the save editor re-stamps it to the new bytes, and its undo restores it.
Pad-log cards include sidecars. A slot copied by hand without its sidecar
just has none.

## Tests

`session::tests::no_cheese` walks a dungeon on every disc (words 1, 13,
26): a chest, a breakable, a portal and its group, out and back in.
Off, hashes every hundred frames (title, events, frames, save, the four
generators, the sound with every event through `handle()` from the first
frame) equal fixtures made on main before the mode, on all four discs.
On, the chest, portal and breakable stay gone and the statue stands; the
same walk off finds them all (the contrast that shows the check can
fail). The statue opened forgets the dungeon. The memory survives a save
and a load (all discs), a state file and the rewind (Infection).
`card::tests::a_sidecar_goes_with_its_save` covers import, the editor and
its undo.

**Still unknown:** One dungeon per disc is walked end to end (words 1, 13, 26); dungeons whose rooms hold entRoot 0 objects or several breakables per room are kept by the same rules but not walked by a test.
