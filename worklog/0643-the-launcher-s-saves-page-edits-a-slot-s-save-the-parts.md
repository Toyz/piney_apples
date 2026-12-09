---
number: 643
title: The launcher's Saves page edits a slot's save: the parts' names, each value held to the game's own range and changed by the game's own steps, the changes listed before writing, a backup and Revert
date: 2026-12-09
area: save, ui
files: crates/piney-data/src/save.rs, crates/piney-data/src/save/fields.rs, crates/piney-desktop/src/card.rs, crates/piney-launcher/Cargo.toml, crates/piney-launcher/src/main.rs, crates/piney-launcher/src/save_edit.rs, crates/piney-launcher/src/app.rs, crates/piney-launcher/src/app/saves.rs, crates/piney-launcher/src/app/import.rs, README.md, docs/port/launcher.md, docs/formats/save.md
started: 2026-12-09T09:27:46-07:00
took: 30m
---

# 643. The launcher's Saves page edits a slot's save: the parts' names, each value held to the game's own range and changed by the game's own steps, the changes listed before writing, a backup and Revert

The launcher has a **Saves** page between Database and Settings. Its tabs are the parts built; under them the part's twelve slots with each save's name, level and play time. A, or a click, opens a used slot: the file is read and checked as the game's load checks it, the part's tables are read on a thread from the built disc, and the editor opens on the save by section. Nothing is written until the changes are listed and confirmed.

## The fields and their ranges

`save_edit::Edit` holds the slot's `SaveData` and changes it only through the game's own code, each value held to the range the game keeps it in (docs/port/launcher.md has the table, docs/formats/save.md the offsets):

- **Player**: the name (at most 14 bytes, each on the name entry's English grid, not only spaces, not a name `CheckName` refuses: "Balmung" is refused); play time below `PLAY_TIME_LIMIT`, stepped a minute; gold 0 to 9,999,999; Kite's bracelet (`plcol` with skill 2 added to or taken from Kite's skills, as the event op `data_drain` does); Data Drains done (`drainCount`, 0 to 10000); the part cleared (`clearFlag` the part's number, or one below).
- **Party**, by member: level by `ccSetLevelParam` both ways (HP, SP and the 16 stats follow; 1 to 99, level 99 keeps no experience), experience 0 to 999, gold, max HP 1 to 9999, max SP 1 to 999, each stat 0 to 999, friendship up to the part's cap (250, 500, 750, 1000), and the five equipment slots: the pieces of the slot's category the job wears up to its level, put on by `ccChangeEquipment` with its skills.
- **Bag** (each member's) and **Storage**: counts through `AddItem`/`DelItem` and `AddPlItem`/`DelPlItem`, so the list keeps the game's order; 0 to 99, an item at 0 gone; Add an item offers the part's items `AddItem` keeps, while the list has room (40, 99). Focus lands on the item added.
- **Key items**: each of the 320 counts, 0 to 99.
- **Flags**: member addresses (`partyMemberFlag` and `partyMemberExp` together, as `member_add`), Other Servers (`townMoveFlag`), keywords (`wordList`), the bracelet again.

Names come from the part's own tables through the codex. Mutation on reads the extension's characters (18-20) by `by_id`. Everything else is left as it is and not shown.

Typed access lives in `piney_data::save` (`save/fields.rs`: `set_name`, `set_play_time`, `plcol`, `drain_count`, `drain_evolution`, `held`, `stock` over `Stock::Bag(n)` and `Stock::Storage`, `key_item`, `party_member_flag`, `party_member_exp`, `town_move_flag`, `word`, `set_clear_flag`, each with its setter). The rules a part's tables give (`Rules::of`: names, `CategoryOrder`, `EquipRaw`, the growth rows, the name grid and the refused names) are read once per part.

## Writing

There is no checksum inside a slot: the only check is the index record's 16-bit byte sum over the slot file, which the load compares (0x203f on a mismatch). `card::rewrite_slot` copies the slot file and the part's index into `backup-<secs>` beside the save folder, writes the slot and rebuilds its record from the new bytes with `slot_record` (name, level, clear and parody flags, play time, sum); the other records are kept. A slot the game wrote over since it was opened is refused. After a save, Close is focused; Right and A, or the button, is Revert (`card::restore_slot`: the slot file and its old record from the backup). `card::read_save` refuses an empty slot, a short file or a wrong sum. Opening, saving and Revert are off while a game or a build runs.

## The page

Pad and keys: Up and Down through the tabs and rows (L1 and R1 jump eight), Left and Right step the value (tab, member, number, switch), A opens an entry: digits for a number (Left and Right the digit, Up and Down change it, the keys type it), the name (typed, or Up and Down change the letter at the cursor), or a list with typed search. B with changes asks before leaving. The mouse works the same rows, arrows and tabs. The rows are the Settings rows' panels; the entries and questions are sheets over the window as the import chooser's.

![The Player tab](0643-the-launcher-s-saves-page-edits-a-slot-s-save-the-parts/03-player.png)
![The Party tab after Right twice on the level](0643-the-launcher-s-saves-page-edits-a-slot-s-save-the-parts/05-party.png)
![A weapon from the job's list](0643-the-launcher-s-saves-page-edits-a-slot-s-save-the-parts/07-weapon-pick.png)
![The changes listed before writing](0643-the-launcher-s-saves-page-edits-a-slot-s-save-the-parts/11-review.png)
![Written, with Close and Revert](0643-the-launcher-s-saves-page-edits-a-slot-s-save-the-parts/12-done.png)

The shots are from a nested `kwin_wayland --virtual --xwayland` with its own DBus session and home, on lavapipe, keys by xdotool to its Xwayland, the launcher in a portable folder whose build links to a four-disc build and whose save folder holds a port-written Infection card.

## Checks

- save_edit.rs: `each_field_moves_only_its_own_bytes` (Infection and Mutation: each of the 19 kinds of change alone moves only its field's bytes; setting a value to itself moves nothing), `numbers_are_held_to_the_game_s_ranges` (both ends of every number, the caps, level 99's experience, level down and up giving the same record, the name's refusals), `the_game_loads_an_edited_save` (written by `rewrite_slot`, the record equal to `slot_record` and `check_right_info` true, the backup holding the old slot, then `SaveSys`'s title load taking the slot and the loaded save holding the new name, level, gold, play time, bag count, bracelet, member and drains).
- app/saves.rs: `a_save_edited_by_the_pad`, `lists_and_flags_by_the_pad_and_leaving_unsaved`, `a_slot_changed_meanwhile_is_not_written`, all by presses alone.
- card.rs: `an_edited_slot_is_written_with_its_record` (backup, record, restore, a wrong sum refused).
- Every test needing tables returns early without them. piney-launcher, piney-desktop and piney-data tests pass with work/ there; piney-launcher and piney-desktop pass with work/ hidden (an empty folder bound over it with bwrap). clippy and fmt clean for the three crates.

**Still unknown:** Which drainCount values move drainEvolution, and does anything but DataDrainMenu recompute it (the editor changes drainCount and leaves drainEvolution as it is)? Does the game read any member's spcParam gold but Kite's (the Party tab edits each member's)? Do the single key items (the virus cores, the quest items) ever count above 1 in the game's own play, or does only AddItem's 99 bound them? Which eventFlag and eventStatus entries, mail and BBS states, trade lists and Grunty records could be named for the editor, and which of them may change without breaking the story's order (all left out and not shown)? The page was driven by keys in a nested session and by the tests' presses, not by a real pad in Game Mode, and only Infection's save was shot.
