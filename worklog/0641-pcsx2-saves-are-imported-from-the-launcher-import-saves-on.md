---
number: 641
title: PCSX2 saves are imported from the launcher: Import saves on each Library row and beside Play, Import from PCSX2 in Settings, one chooser of the cards found
date: 2026-12-06
area: ui, save
files: crates/piney-launcher/src/pcsx2.rs, crates/piney-launcher/src/app/import.rs, crates/piney-launcher/src/app.rs, crates/piney-launcher/src/app/settings_page.rs, crates/piney-launcher/src/library.rs, crates/piney-desktop/src/card.rs, crates/piney-data/src/ps2card.rs, crates/piney-game/src/lib.rs, README.md, docs/port/launcher.md, docs/formats/save.md
started: 2026-12-06T10:56:49-07:00
took: 21m
---

# 641. PCSX2 saves are imported from the launcher: Import saves on each Library row and beside Play, Import from PCSX2 in Settings, one chooser of the cards found

Players could bring PCSX2 saves over only through the game's console (`import_card PATH`), and a single later-part slot file only from that part's running game. The launcher now does it in three places, all opening one chooser:

- **Library**: Import saves beside each built part's Play imports that part's saves only (`card::Take::Part(v)`); a lone `dhdataNN` slot file is taken as that part's, so a Mutation slot no longer needs Mutation running.
- **Library**, beside Play .hack//: Import saves for every part's (`Take::All`).
- **Settings > Saves**: an Import from PCSX2 row under Save folder, the same as the one beside Play .hack//.

The buttons are off while a game runs (it holds the card), while a build runs (it rewrites the discs whose tables name the save directories) and until a part is built and current (`app::import::blocked`); the Settings row says which.

## The chooser

`pcsx2::Search` looks, each time it opens, in PCSX2's own memcards folders (Windows: `%USERPROFILE%\Documents` and OneDrive's Documents; Linux: `$XDG_CONFIG_HOME`, `~/.config`, the Flatpak's `~/.var/app/net.pcsx2.PCSX2/config`; macOS: `~/Library/Application Support`, each `/PCSX2/memcards`) and a portable PCSX2's (a folder whose name says PCSX2 holding `memcards`, beside piney apples or one level up, in the home folder or its Downloads, Desktop, Games, Documents, and on Windows the programs folders). Every `.ps2` file and folder card is listed once with what it holds: the parts' save directories and the saves each index marks used (`card::holds`, the same reader the import uses), "No .hack saves", or "Cannot be read". Desktop Mode adds Choose a file... and Choose a folder... (`prompt_for_paths`): the XDG portal picks files or folders, not both, so they are two lines. Game Mode lists the cards found only. Pad and keys move the list (up, down, LB/RB a page), A chooses, B closes.

Choosing a source previews it (`card::preview`, nothing written): what comes, and which of the save folder's saves it replaces, kept first in `backup-<secs>` beside the save folder. A runs `card::import` on a thread, a panic made its error; the result line names what came and the backup folder. The window does not close while an import writes.

## The card seam

`card::import(src, card, take)` now takes a `Take` (every part's with a hint for a later part's lone slot, or one part's) and returns `Imported` (what came as `Brought` records, the backup folder if one was made); `preview` and `holds` read the same `Saves::of` without writing. The console's `import_card` and `--import-card` say the parts and saves now ("Infection: 2 saves, Mutation: 2 saves; what it replaced is in ...").

## Worklog 637's trap, closed for the launcher and the CLI

The save directories' names come from each disc's `mcDirName`, read through the title tables. The launcher's own process never registered the build's discs, so a search or import there would have read `work/` (a player has none) and panicked. `Library::reload_build` now registers every disc of the build (`store::use_disc`) whenever it reads it. `--import-card` returned before the game registered its discs; it registers the build's first now.

Checked with the repository's `work/` hidden (`bwrap --dev-bind / / --bind <empty dir> /mnt/data/source/re/piney_apples/work`; the worktree's `work` is a symlink there): `library::tests::the_build_names_the_save_directories` (a four-disc build, a `.ps2` holding all four parts imported) passes, while a test that reads the tables without a registered disc panics there, as the control; `piney-apples --play --import-card <fake home>/Mcd001.ps2` imported Infection's and Mutation's saves and kept a backup.

## A card writer

`piney_data::ps2card::image` writes an 8 MB card of given directories (512-byte pages, two a cluster, 32 FAT clusters through one indirect cluster, ECC optional) in the layout `Card::open` reads, for the tests. The old test-only builder held 256 clusters, too few for a save directory of twelve slots.

## Seen

In a nested `kwin_wayland --virtual` with its own Xwayland, DBus session and a fake home under scratch (a four-disc build symlinked in, `work/memcard/slot1` as the save folder, PCSX2 cards made for the shots: `Mcd001.ps2` with Infection's real saves and a made Mutation directory, `Mcd002.ps2` of another game, a Flatpak folder card), keys sent with xdotool:

![The Library: Import saves beside each Play and beside Play .hack//, the focus on Infection's](0641-pcsx2-saves-are-imported-from-the-launcher-import-saves-on/library.png)

![Infection's chooser: the cards found, Mutation dimmed, the two dialogs](0641-pcsx2-saves-are-imported-from-the-launcher-import-saves-on/chooser.png)

![Asked first: what comes and what it replaces](0641-pcsx2-saves-are-imported-from-the-launcher-import-saves-on/confirm.png)

![The result line](0641-pcsx2-saves-are-imported-from-the-launcher-import-saves-on/result.png)

![Settings > Saves: Import from PCSX2 under Save folder](0641-pcsx2-saves-are-imported-from-the-launcher-import-saves-on/settings.png)

![Game Mode (SteamGamepadUI=1): every part's chooser, reached from Settings by keys, no dialogs](0641-pcsx2-saves-are-imported-from-the-launcher-import-saves-on/gamemode-chooser.png)

![A game running (playing.lock held): every Import saves off](0641-pcsx2-saves-are-imported-from-the-launcher-import-saves-on/playing.png)

Memory (VmRSS / anonymous, 1280x800): the Library 444.1 / 101.4 MB, the chooser 414.9 / 98.4, asking 414.7 / 98.6, after the import 424.1 / 108.1, Settings 404.3 / 88.9.

## Tests

piney-desktop `card::tests::{a_pcsx2_save_imports, a_card_image_imports_by_part, a_lone_slot_imports_with_its_record}`; piney-data `ps2card::tests::{a_save_directory_reads_back, four_parts_fit}`; piney-launcher `pcsx2::tests::{the_usual_folders, where_a_portable_pcsx2_may_be, the_cards_found_and_what_they_hold}` (a fake home: a `.ps2`, a card of another game, a Flatpak folder card, a portable PCSX2 in Downloads with an unreadable card), `app::import::tests::{game_mode_imports_by_the_pad, where_import_is_offered, an_import_waits_for_the_game_and_the_build, what_is_said}`, `library::tests::the_build_names_the_save_directories` (in a process of its own: a registered disc is the whole process's, and `dist/`'s older build made the Database tests read its tables). All tests of piney-launcher, piney-desktop and piney-data pass; clippy is clean for those and piney-game.

README's PCSX2 paragraph was there twice; it is one now, the launcher's way first and the console's second.

**Still unknown:** A real PCSX2 on Windows (installed, OneDrive-moved Documents, portable), the Flatpak and macOS have not been seen: the folders were checked against fake homes only. A memcards folder moved in PCSX2's own settings is not read. The chooser has not run on a Deck under gamescope (Game Mode imitated with SteamGamepadUI=1).
