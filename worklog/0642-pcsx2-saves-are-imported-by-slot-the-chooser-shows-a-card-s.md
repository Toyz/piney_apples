---
number: 642
title: PCSX2 saves are imported by slot: the chooser shows a card's saves beside the port's twelve slots, the player picks which come and where, only the slots written over are backed up
date: 2026-12-09
area: save, ui, tooling
files: crates/piney-desktop/src/card.rs, crates/piney-launcher/src/app/import.rs, crates/piney-launcher/src/app.rs, crates/piney-desktop/src/savesys.rs, crates/piney-desktop/src/kanji.rs, crates/piney-desktop/tests/desktop.rs, crates/piney-desktop/tests/staffroll.rs, README.md, docs/port/launcher.md, docs/formats/save.md
started: 2026-12-09T08:31:16-07:00
took: 32m
---

# 642. PCSX2 saves are imported by slot: the chooser shows a card's saves beside the port's twelve slots, the player picks which come and where, only the slots written over are backed up

A player asked whether importing Infection from PCSX2 overwrites the Infection saves they already have on the port. It did: the import of 641 brought a part's whole save directory and moved the port's to a `backup-<secs>` folder, so saves on both sides could not be kept together. Now the player picks which of the card's saves come and which of the port's slots each goes into; the slots not picked stay as they were.

## The card side

`piney_desktop::card` lists and moves saves one at a time:

- `offered(src, take)`: the source's saves slot by slot (`Offered`: part, slot, the index record the port would write). For a save directory, each slot its index marks used whose `dhdataNN` is there; for lone slot files, each file. Slots whose bytes are no save are left out.
- `slots(card, part)`: the port's twelve records of a part, `None` for an empty one.
- `preview_moves` and `import_moves(src, card, take, &[Move])`: a `Move` is part, source slot, target slot. `chosen` refuses a move naming no save, a slot past 12, or one target twice; every record is made before anything is written.
- `import_slots`, the lone-file writer of 641, now takes `(save, target slot)` pairs and serves both: a lone `dhdataNN` goes to its own number, a picked save to its chosen slot. It makes the save directory as `make_dir` does when missing, copies each used slot it writes over and the index to the backup first (only those, no longer the whole directory), writes the slot file as it is and rebuilds that slot's record with `slot_record`.
- `Brought.slot` is now a `Moved` (from, to, the save's record, the record it replaces), so `said()` reads "Kite (level 34) from slot 1 into Infection slot 2", and `named` gives "Kite (level 34)".
- `import` and `preview` (the whole directory, "Bring everything") are unchanged for their callers: the console's `import_card`, `--import-card`, the library test.

Whether anything ties a save to its slot was checked in card.rs, savesys.rs and docs/formats/save.md: the index is exactly the twelve 28-byte records (`INDEX_SIZE` 336, nothing after them), each record's `sum` is over its own slot file's bytes, and `ccSaveData` holds no slot number. A save moved to another slot loads there; the rebuilt index passes `check_right_info`.

## The chooser

After a card (or a chosen file or folder) is taken, the chooser shows its saves beside the save folder's, for the part of the Library row, or for each part the card holds from Settings or Play .hack//: a heading with the part's number and name in its colour, then twelve rows, the card's slot on the left and the port's slot of the same number on the right, each save with name, level and play time. Above them **Bring everything** brings the card's folder whole (or each lone slot file into its own number).

- Pad and keys: Up and Down move through Bring everything, the card's saves and, once something is picked, the Import button; A picks a save or leaves it out; Left and Right step its slot round the twelve, past slots other picks have; B goes back. Mouse: a click picks, the arrows beside a pick step it, a click on a port slot sends the focused save there (swapping with a pick that had it).
- A pick goes to its own slot number if that is empty in the port, else to the first empty slot, else to its own number over what is there.
- The right column shows each pick coming in, marked New, or Replaces and the save written over in the warning colour; the target on the left turns that colour too.
- Import (or Bring everything) asks first, with `preview_moves` or `preview`: what each pick brings and the port's saves it replaces. B returns to the picks with them kept. A runs `import_moves` or `import` on a thread, off while a game or build runs as before; the result line names the backup folder.

The result banner (`banner_line`, shared) now wraps: the longer result lines ran past the panel.

![The card's saves beside the port's](0642-pcsx2-saves-are-imported-by-slot-the-chooser-shows-a-card-s/2-slots.png)
![Three picked: two new, one over Mia](0642-pcsx2-saves-are-imported-by-slot-the-chooser-shows-a-card-s/3-picked.png)
![Asked before writing](0642-pcsx2-saves-are-imported-by-slot-the-chooser-shows-a-card-s/4-confirm.png)
![The result](0642-pcsx2-saves-are-imported-by-slot-the-chooser-shows-a-card-s/5-done.png)

The shots are from a nested `kwin_wayland --virtual` with its own DBus session and home, on lavapipe, keys by xdotool to its Xwayland: a folder card with Kite, Orca and Balmung under the fake home's `~/.config/PCSX2/memcards`, the port's save folder holding BlackRose and Mia, a build folder of links to a four-disc build with a stamp. The backup after the import held `dhdata05` (Mia) and the index only.

## Checks

- card.rs: `saves_move_into_empty_slots` (offered names, levels and play times; a move into the empty card makes the directory, writes the slot, rebuilds its record, backs nothing up; a move to another slot number) and `a_move_over_a_used_slot_keeps_the_old_save` (the replaced save and the index in the backup, the other slots and records untouched, bad moves refused with nothing written, then Bring everything moving the folder aside).
- import.rs: `saves_picked_by_the_pad` (picks, default slots, Left past a taken slot, the ask naming the replaced save, B keeping picks, nothing written while a game runs, the files and the backup after; the port slot click and arrows; Bring everything) and `game_mode_imports_by_the_pad` updated for the new step; `what_is_said` for the slot wording.
- piney-launcher and piney-desktop tests pass with work/ there, and with work/ hidden (an empty folder bound over it with bwrap). Hidden, twelve piney-desktop tests that read the discs' tables panicked before this change: five in card.rs, four in savesys.rs, one in kanji.rs, and `content_tables_read` and `the_staff_roll_is_the_games` in tests/; they now return early without tables, as 6f3b808's did. CI runs neither crate's tests today except the launcher's.
- clippy and fmt clean for piney-desktop, piney-launcher and piney-game.

The clock ran across a disk stall and reboot in the middle of this work (about 27 minutes); the time given is the time worked.

**Still unknown:** The chooser was driven by keys and clicks in a nested session and by the tests' presses, not by a real pad in Game Mode; the Settings view with several parts' sections was not shot.
