---
title: piney-apples, the player's launcher
status: solid
volumes: all
covers: crates/piney-launcher (piney-apples, its AppImage, its Database page and its Recent tab, its Achievements page: app/achievements_page.rs, its Saves page: app/saves.rs and save_edit.rs, its Mods page: app/mods_page.rs and packs.rs), piney_desktop::card::read_save, rewrite_slot and restore_slot, piney_data::save's typed fields (save/fields.rs), piney_data::home, piney_build::build, piney_build::disc, piney_build::stamp, piney_game::run, piney_game::settings (the settings' table, settings.toml, the flags), piney_game's fullscreen, piney_game::settings::keys (the Keyboard rows), piney-controls as the launcher reads it, the save import (piney_desktop::card::import, import_moves, preview, preview_moves, offered, slots and holds; the launcher's pcsx2.rs and app/import.rs), the build's stamp.txt, the data folder's discs.txt, launcher.toml, playing.lock, building.lock, recent.jsonl and logs/
worklog: 618, 619, 621, 623, 624, 625, 626, 627, 628, 630, 631, 632, 633, 634, 636, 637, 641, 642, 643, 644, 654, 711, 712, 749, 751, 756, 761, 766, 767, 768, 769, 774, 777, 778, 783, 785, 800, 827, 838, 841
---

# piney-apples, the player's launcher

`piney-apples` is the program players download: one executable holding the
launcher's window (GPUI), the builder (`piney-build`'s library) and the game
(`piney-game`'s library). Everything it makes is kept in one folder beside
it. This page is what the program does and where it keeps things; the
discs' formats are elsewhere in the reference.

## One executable, three roles

```
piney-apples                     the window (Library, Database, Saves, Rules, Settings, Logs and help, Licenses)
piney-apples --play ARGS...      game mode: piney_game::run(ARGS)
piney-apples --add-disc ISO      a disc checked and remembered, then the window
piney-apples --page NAME         the window on library, database, achievements, saves, rules, settings, help or licenses
piney-apples --status            each volume's state, and whether a rebuild is due
piney-apples --build             the remembered discs built, progress printed
piney-apples --start N [-- ARGS] volume N (1-4, or infection-jp, mutation-jp, outbreak-jp, quarantine-jp) played as its row's Play does, waited for
piney-apples --toolset [N]       the running world of volume N to fly through and point at (toolset.md)
piney-apples --licenses FILE     what it is built from and each licence, written to FILE
piney-apples --build-job DIR DISCS...  build mode, the window's own (not in --help)
```

- **Play** runs the program again as
  `--play --game <data>/game [--volume N] --card <save folder>`. A row's
  Play names its volume. **Play .hack//**, offered when two or more
  volumes are ready, names none, so the game opens its own four-part
  selector (`piney-game`'s launcher mode). Either way the game takes
  every disc of the build as a source of tables (the card's saves are
  listed from each disc had: worklog 637). The program is
  `std::env::current_exe()`, or in an AppImage the `.AppImage` file
  (`$APPIMAGE`), which mounts itself again for the game. Its stdout and
  stderr go to a new log file, so a panic is kept too. On Windows the
  program is a GUI-subsystem executable with no console window, in both
  roles.
- **The game outlives the window.** The game-mode process holds an
  exclusive lock on `playing.lock` in the data folder for as long as it
  runs (`std::fs::File::try_lock`; the lock goes with the process however
  it ends). Closing the window leaves the game running. A window opened
  while the lock is held says a game is running and keeps Play, the build and
  Settings waiting until the lock is free; `--build` and `--start` refuse.
- **Closing during a build asks first**: keep building, or cancel the
  build and close once it has stopped (the old build stays as it was).
- **The build** is the program again in build mode, `--build-job <data>/game
  DISCS...` (`<data>/game-japan` for Japan's), the same program Play runs (the `.AppImage` in an AppImage),
  for the window and for `--build`. Its process runs
  `piney_build::build::run` and is gone when the build ends, its memory
  with it (in the window's own process glibc kept some 750 MB of the
  build's freed memory). A crash in it is a failed build, not a closed
  window. On Windows it is started
  with `CREATE_NO_WINDOW`, its stdin and stdout pipes.
- **The build's lines.** Its stdout is one message a line
  (`piney-launcher/src/builder.rs`): `say TEXT` (a line of the account,
  `\`, `\n` and `\r` escaped), `progress V STEP DONE TOTAL` (the
  volume's number in the disc list, `files`, `port-data` or `verify`, no oftener than every 50 ms but for
  a step's start and end), and last `done`, `cancelled` or `failed TEXT`.
  The window writes the account to the build's log, keeps the numbers it
  draws on its 150 ms timer, and logs a line that is no message as such.
  Its stderr (the generator's notes, a panic) goes to the log too. A
  process that ends without an outcome is a failed build, said with the
  last lines of its stderr. GPUI draws only a window that is visible: a
  hidden or locked screen holds the picture until it is shown, while the
  build goes on.
- **Cancel** writes `cancel` on the process's stdin; a thread there sets
  the flag the builder asks between chunks and files. Its stdin closing
  (the window closed or crashed) is a cancel too, so no build outlives the
  window. A process that says nothing for 120 s after Cancel is ended and
  its `.part` files removed. Making a disc's port data is its one quiet
  stretch (0.9 s for Infection, 16 to 57 s for the later volumes, with
  Infection's executable), and it comes before the old build is replaced,
  so an ended build leaves the old one too. Once the new build has
  replaced the old one, the check of every file runs to its end whatever
  is asked: a cancel then could not leave the old build.
- `piney-game` and `piney-build` remain the developers' programs. Their
  `main`s parse the same flags as before and call the same entry points:
  `piney_game::run(args) -> ExitCode` and `piney_build::build::run`.

## The folder

`piney_data::home` is the one resolver the game, the builder and the
launcher share. Its order is:

1. a portable folder the program names (`use_portable`; piney-apples sets
   `piney-apples-data` beside itself before anything else runs). Where
   "itself" is, is `home::portable`: the executable, or, when `$APPIMAGE`
   and `$APPDIR` are both set and the executable is inside `$APPDIR`, the
   `.AppImage` file. An AppImage runs from a read-only mount that goes when
   it ends, so the folder goes beside the file the player has;
2. `$PINEY_HOME`;
3. `piney` in the platform's data folder: `~/.local/share/piney` (or
   `$XDG_DATA_HOME/piney`), `%APPDATA%\piney`, or
   `~/Library/Application Support/piney`.

`piney-game` and `piney-build` never set a portable folder, so they keep
the second and third. Inside the folder (`home::Places`):

| path | what | written by |
| --- | --- | --- |
| `game/` | the build of the North American discs: `chunks.pak`, one `<volume>.disc` per disc, `build.txt`, `stamp.txt` | the builder |
| `game-japan/` | the same of Japan's discs | the builder |
| `data/<image>-<size hex>/` | a disc image's port data, when one is played without a build | the game |
| `memcard/slot1/` | the memory card a build's game plays with | the game |
| `settings.toml` | the options kept across the four parts | the game, the Settings page |
| `mods/` | the player's mods, a folder each ([mods.md](mods.md)); made by **Open mods folder** | the player |
| `padlogs/` | the console's `pad_log` recordings | the game |
| `states/<volume>/slot<N>.state` | the save states, ten slots a volume (`infection/` .. `quarantine/`, `infection-jp/` .. `quarantine-jp/`) | the game |
| `console_history.txt` | the console's typed lines | the game |
| `recent.jsonl` | the game's journal of what happens in play ([piney-events](events.md)), the newest 2000 entries | the game (a windowed run) |
| `logs/` | `game-*.log`, `build-*.log`, `launcher-*.log` | piney-apples |
| `discs.txt` | the disc images given, `<volume number> <path>` a line: 1 to 4 the North American volumes, 5 to 8 Japan's | piney-apples |
| `launcher.toml` | the launcher's own choices: `save_folder = "<path>"` when the player chose one, `region = "japan"` while Japan's volumes are shown | piney-apples |
| `playing.lock` | locked by a running game in game mode | piney-apples |
| `building.lock` | locked by a running build in build mode | piney-apples |

A log is named by its kind and the UTC time it began
(`game-20261128-112451.log`). Each kind keeps its newest 10. At start the
launcher writes and removes `.write-check` in the folder. If that fails, it
shows only a message saying it cannot write beside itself and naming the
folder.

## A disc's verdict

`piney_build::disc::identify` reads only the image:

1. Sector 16 must be an ISO 9660 primary volume descriptor (`01 "CD001"`).
   Without one the image is **not a .hack disc**.
2. The image must be at least the volume space size (u32 LE at +80) times
   the logical block size (u16 LE at +128). A shorter image is **damaged
   or incomplete**.
3. `SYSTEM.CNF`'s `BOOT2 = cdrom0:\NAME;1` names the boot file. Without it
   the image is not a .hack disc.
4. A boot file of the four North American discs (`SLUS_202.67`,
   `SLUS_205.62`, `SLUS_205.63`, `SLUS_205.64`) has its `DATA/GCMN.PRG`
   checked by length and FNV-1a 64 (`Volume::identify`). It must be that
   volume's. If it is, the disc is that volume ("This is Mutation
   (SLUS_205.62)."). If not, it is damaged. The four
   [Japanese discs](../disc/japanese.md), Kansen Kakudai (`SLPS_251.21`),
   Akusei Hen'i (`SLPS_251.43`), Shinshoku Osen (`SLPS_251.58`) and Zettai
   Houi (`SLPS_252.02`), are checked and played the same way.
5. `SLPS_255.27` is .hack//fragment's Japanese disc: **not supported yet**.
6. Any other boot file that is not `SLUS_`/`SCUS_`, on a disc with
   `DATA/DATA.BIN` and a `DATA/GCMN*.PRG`, is a **.hack disc of another
   region** (PAL, or a pressing the port has not seen). Without those files
   it is another game.

The four discs under `work/` and fragment's own `SYSTEM.CNF` were checked
this way (worklog 618), and so were the four Japanese ones. PAL boot files
are not listed: the region comes from the prefix and the engine's files.

Every disc of a build is of one region. The builder refuses a set that mixes
them by name, a disc kept from an earlier build in the same folder included.
The launcher keeps the regions apart itself: each has its own folder, stamp
and rebuild, and discs of both given together make two builds, one after the
other.

## The stamp

`game/stamp.txt`, written by every build after its discs are in place:

```
# What this build was made with (piney-build); another version remakes it.
data = 37
pack = 2
disc = 1 SLUS_202.67 2598567936 9349383e707e0cad
made = 1 86ff8d51106efde5
```

`data` is `pack::DATA_VERSION`, the port data's format. `pack` is
`pack::VERSION`, the chunk file's. Each `disc` line is a volume number, a
boot file, the image's length in bytes and `GCMN.PRG`'s FNV-1a 64 in hex.
A disc kept from an earlier build keeps its earlier line. Each `made` line is
a volume number and the digest of the tables this version makes of its disc
(`tables::made::MADE`, which `piney-gen gen` writes): tables of another shape
or with other values make the build another version's with no number raised by
hand. `PINEY/VERSION` on each disc says the same, as `37 86ff8d51106efde5`. A
build up to 0.1.18 has neither; the digest is then taken of the tables in it,
so one that is right stays as it is.

## The cards

Each volume's state comes from its remembered image, checked again at
start, the build's `.disc` files and the stamp:

| state | when |
| --- | --- |
| no disc | no image given and none built |
| disc moved | an image given, not built, and the file is gone or is no longer that volume |
| needs Infection's disc too | a later volume given, with neither Infection's image nor its build present (the later volumes' data is made with Infection's executable); of Japan's only Vol. 4, which needs Vol. 3's |
| ready to build | an image given and found, not built |
| needs rebuild | built, but the stamp is missing, of other formats or of other tables, or the image given is not the one built |
| ready | built, with a current stamp naming this disc |

A built volume plays from the build whether or not its image is still
there. At start, if any volume needs a rebuild because of the formats, its
region's build is made again from every remembered image and from the build itself:
the builder keeps a volume whose image is not given ("keeping ... from the
build") and makes its port data again from the build's own copy of its
files. That needs the build's chunk file to be of this builder's format
(`pack = pack::VERSION` in the stamp) and the stamp to name the volume's
disc. Only when a built volume's image is gone and its build cannot be
read that way does the launcher wait; its row then asks for the image
again. A later volume's row with neither Infection's image nor its build
says so ("Needs Infection's disc too, to build Mutation") and offers to add
Infection's disc instead of Build. A build always remakes `chunks.pak` from every disc it holds.
The old build is replaced only once the new one is whole. A cancelled or
failed build leaves the old one, its log is kept, and the `.part` files of
a build process that crashed or was ended are removed then, those of a
closed program at the next start. A build process holds `building.lock`
in the data folder while it runs, so a second window neither removes its
`.part` files at its start nor starts a build of its own beside it.

## The window

Flat, like a desktop shell: one solid colour per surface (the page, the
column of pages and the title bar, each row), 1px lines between them, no
gradients, glows or shadows. Colour means something where it is used: a
volume's own colour (Infection cyan, Mutation violet, Outbreak amber,
Quarantine crimson) on its row's edge bar and its mark (rings round a
point, parallel slants, a burst, nested squares sealed by a bar, drawn as
paths in `motif.rs`), the pad's focus rim, the main button.

- **Library**: a row per volume with "Vol. N", the name, the boot file and
  image name, its state where it needs saying ("Not built yet", "Needs
  Infection's disc too", "No disc", "Building"; built is said by a lit
  edge bar and Play), and at most one action: Play, Add disc, Add
  Infection's disc or Find the disc. A built volume has Import saves
  beside its Play ([Importing PCSX2 saves](#importing-pcsx2-saves)). A
  volume with no disc is dimmed but for its action.
- **Regions.** The rows are one region's volumes: the four North American
  ones, or Japan's. With discs or builds of both, a segmented control above
  the rows (the Database's) chooses, and the choice is kept in
  `launcher.toml`; a disc just added shows its own region. With one region
  there is no control.
- **Japanese text** (names of saves, the Database) is drawn in the system's own
  font, since the launcher carries Fira Sans alone. A machine without a
  Japanese font shows boxes there; the game is not touched, it has the disc's.
- **One build.** Of a region's discs piney-build makes one shared build (one `chunks.pak`, a
  `.disc` per volume), so the window shows one build, not four. Adding
  discs (the dialog, a drop, Scan a folder, Find discs, `--add-disc`)
  starts the build of the whole library by itself, every disc found but
  a later volume's without Infection, which its row explains. Discs added
  while a build or a game runs are built once that ends (one more build;
  the builder cannot take a disc into a build already running). The panel
  above the rows holds it: "Building the game from your discs" (or, for
  the rebuild after an update, "Updating the game data") with one overall
  bar, the disc and step being worked on, and Cancel; a failure with its
  reason, Try again and Open log; "Not built yet" with Build when discs
  were left unbuilt (a build cancelled); else Play .hack//, its strip lit
  in the colours of the volumes built, for two or more of them, with
  Import saves (every part's) beside its Play.
- **The frame** is the launcher's own (`frame.rs`): a slim title bar (the
  drag area; a double click maximises), minimise, maximise and close as
  line icons (close red under the pointer), a 1px border, resizing from a
  5px band along the edges. Linux asks for client-side decorations and
  draws the frame only when the compositor grants them; otherwise the
  system's bar stays and this one is not drawn. Windows and macOS get a
  transparent system title bar with this one drawn under it (macOS keeps
  its traffic lights). Windows works the bar itself: it is told which part
  is the drag area and which each button, and moves, maximises, minimises
  and closes the window; elsewhere the launcher does, and a right click on
  the bar opens the window menu (Linux). `tests/title_bar.rs` works it with
  the mouse on Windows, in CI. Fullscreen has none.
- **Size.** The window opens at 1180x760 logical pixels, made smaller to
  fit 94% of the screen's width and 90% of its height, never under
  760x480 (its least size too). Wayland under GPUI (0.3.0) names no screen
  before the window opens, so on the first frame it is shrunk to fit the
  screen it opened on, unless maximised or fullscreen. Under 900 pixels
  tall (the Steam Deck's 800 among them) the column of pages and the
  Settings section links are drawn tighter, so every page's name shows.
- **Dialogs** are the system's: `prompt_for_paths`, which is the XDG file
  chooser portal on Linux (Wayland and X11 alike) and the native dialog on
  Windows and macOS. GPUI (0.3.0) offers no file-type filter. When the
  dialog fails, the notice says why and points at drag and drop.
- **The Steam Deck's Game Mode** (`GAMESCOPE_WAYLAND_DISPLAY` set, or
  `SteamGamepadUI=1`; `piney_game::settings::game_mode`): the window is
  fullscreen, and so is the game unless `fullscreen` is set. The portal's dialogs do
  not show where a pad reaches them, so Add discs becomes Find discs
  (`found.rs`): the .hack discs beside the program (that folder), in
  `~/Downloads`, `~/Games` and `~` (one folder down) and on drives under
  `/run/media` (two folders down) are listed, each added with A. The save
  folder can only be reset there. GPUI's X11 backend, with no `Xft.dpi`
  to go by, takes its scale from the panel's physical size: on the Deck's
  1280x800 panel (about 151x94 mm) 2.25, a 569x356 logical window (#102).
  So under Game Mode the launcher runs itself again with
  `GPUI_X11_SCALE_FACTOR=1` unless the player set it (`main.rs`,
  `one_to_one_under_gamescope`).
- **Pad and keys** (`nav.rs`): the gamepads are read through
  `piney-controls` ([its page](controls.md)), the game's own reading, every 20 ms
  while the window is in front and no game runs; a button pressed and let
  go between two reads still counts. Each pad's connect line, and what its
  guard learns, go to the launcher's log at INFO. The D-pad or the left stick (past
  half way, by its larger axis) moves the focus; Cross (A) chooses, Circle
  (B) goes back, L1 and R1 turn the pages; a held direction repeats after
  400 ms, then every 110 ms. The keyboard's arrows, Enter or Space, Escape
  or Backspace and Page Up / Down do the same. A page's focus places are
  rows of items, one row per part of the page; up and down keep the item
  where they can, left from a row's first item goes to the column of
  pages. In the column up and down change the page, but down from
  Settings goes through its sections (and from the last on to Logs and
  help); right or A on one jumps there. The focus is drawn (a solid rim) after a pad or key moves it, and
  the pad's hints show in the column while a pad is the last input.
- **The column** lists the pages; while Settings is the page, its
  sections are listed under it, smaller and set in (`Group::all`, the one
  list the page is built from). Its list scrolls when the window is too
  short for it, so the repository's link and the version stay. The column
  ends with the repository's link and the version. Logs
  and help has the data folder's path and links to the repository, its
  Releases and its Issues.
- **A new version** (update.rs): at start, unless Settings' "Check
  GitHub for a new version at start" is off (`check_for_updates = false`
  in launcher.toml), one GET of the repository's releases/latest on a
  thread, through GPUI's own reqwest (rustls, ring, the system's roots),
  blocking, ten seconds at most. A published tag newer than the crate's
  version (semver) puts a panel at the top of the Library: Get it opens the
  release page, Skip this version writes `skip_version`. A failure or no
  network is a line in the launcher's log only. Nothing downloads or
  replaces the program.

## Database

The Database page (`app/database.rs`, drawn in `app/database/view.rs`)
shows a volume's reference as [piney-codex](codex.md) reads it from the
build. Nothing of it is kept or written: it is read again in each run of
the window. It is built of the window's shared controls (`app/widgets.rs`:
Settings' section heading, its segmented control, a page's tabs, a link
chip, a row), which Settings' choices now use too.

- **Layout**: the tabs (Items, Keywords, Skills, Enemies, Characters,
  Trades, Recent) under the title; the volume as a
  segmented control of the volumes built, with the servers beside it on
  Keywords (each named by its root town, "Δ Mac Anu", and only those the
  volume's gate opens, `Codex::servers`; a closed one chosen falls back to
  Δ); then the tab's own controls; then the chosen row's heading
  (name, the console line and Copy, its own lines) and a block per section
  of its detail, each with Settings' heading, Hide or Show (a click or A
  folds it), and its lines and tables on a panel. The page scrolls as a
  whole; each section is a block of it, so the pad's focus scrolls to it.
  With nothing built the page is one line pointing at the Library.
- **Reading**: the first time a volume is shown, `Codex::open(v, disc)`
  runs on a thread with the build's `.disc` (`<build>/<volume>.disc`): it
  checks the disc has `PINEY/TABLES/battle.bin`, reads its event scripts
  (`PINEY/EVENTS.EVS`, `piney_event::official::read_events`), registers it
  with `piney_data::store::use_disc`, reads every group of its tables
  (`store::preload`; what is wrong with one is the page's error) and builds
  the codex. The window's 150 ms timer takes the
  result. A volume's codex is kept for the run; the store keeps the tables
  it read for the run too, as it does in the game.
- **Items**: a category stepper (all, then 0-15) and a search box over the
  list (a GPUI `uniform_list`: `CAT ID`, name, price, under column heads).
  The search is `CAT ID` exactly (a pasted `item CAT ID` too), else every
  term of it (`piney_codex::text::terms`: words, split where letters and
  digits meet) in the name or a number term the category or row. The
  detail's sections: Price, What it does, Where it comes from (a line per
  kind of source: the six elements' lists of a server on one line, a story
  area's places on one, every start and every trader on one, a line per
  story event that gives it with where it plays, the Spring of Myst by
  weather), Data Drain (a table: enemy and where it is met, a mark under
  Rare, Uncommon or Common, rare first, only enemies a player meets and
  can drain), What takes it, and for a weapon or piece of armour Spring of
  Myst (where it is known, what it gives back in each weather as links, or
  that it comes back with both axes).
- **Keywords**: the address is the page's hero, a Chaos Gate address in
  one large line: the server's symbol and three slots, Word A, B and C.
  Choosing a slot opens its words under the address (a search box and the
  list, no column heads); moving through them changes the word at once,
  choosing one (or B) closes the list. Random draws an address; Story
  areas lists the server's story areas (number and address), and one
  chosen takes its address. The area the address makes on the server is
  the detail at once: what the area is (and, where these words make a
  story area on another server, a link there), the Map (the generated
  field, `field_map`, five bands of height, scenery, the Spring of Myst,
  the dungeon's entrance and the start as marks with a rim, scaled three times by whole pixels
  into a BMP once per address, with its legend), its words and what each
  sets, for an area with a lake or a lake in its field its Spring of Myst (where
  it stands, the weather, the step for a weapon and for armour, each ladder's known rows
  on this server at this level, the axes), the Enemies as one table (a row per enemy by level, a column per
  place: the field, or the lake of an area with none, and every floor of
  its dungeon, a story dungeon's down to its last), and the Treasure as a table per kind of box or
  statue (a row per item by kind and name, a mark under each place it can
  be). The console line is `gate A B C`, said with the town of the server
  where it is typed.
- **Skills, Enemies, Characters**: a search and the list (skill and SP;
  enemy or boss and level; character and class), then the chosen row's
  sections: a skill's numbers, help, the items that give it and the
  enemies that cast it; an enemy's numbers (abilities, element and status
  resistances), its Protect (the gauge, the physical and magic protect
  defences, how a hit fills it, what a break does), its Guards, Added
  effects and Behaviour, its Data Drain items by odds and the form a drain
  leaves, its skills and where it appears; a character's start, what each
  level adds, what it wears and carries, offers in trade and wants as a
  gift (the wanted gifts the volume's code reads and what one does; a
  blank row of the game's table said as the quirk it is). After the
  members, Characters lists the story's PCs (`Row::Pc`, "Story PC"): where
  each of the volume's events stands it (the town, the story area's field,
  lake or dungeon and floor) and, for one that trades, a link to its
  Trades row; a link to a PC that does not trade (`Link::Pc`) opens it.
- **Trades**: a search and the list (PC and its kind: walking PC, trading
  PC, Grunty, story PC; then Random offers), and the chosen PC's Where
  (with each story event that stands it somewhere),
  Offers (what comes back on each arrival in a town, what is traded once)
  and Takes in trade (its rate for each kind of item), or a trading PC's
  Swaps; Random offers is the town's pick of equipment for a PC's trade
  list, its rule and each category's ladder as a table with a mark per
  server. An item's trader is a link to its row here.
- **Recent** (`app/database/recent.rs`): the game's journal
  (`recent.jsonl`, [piney-events](events.md)) read with a `Tail` on the
  window's 150 ms timer once the page has opened, so it moves while the
  game runs. The tab opens on the part played last (when built); the
  volume's segments choose another part's entries. Its rows are made again
  when the journal grows or the part changes, not per drawing. On top, the
  address panel's look: "You are here" while a game runs on that part
  (the window's own game's, or the journal's newest for the selector or a
  game found running), else "Last seen"; the place as large as the
  address's words (an area's symbol and words, a town's name), its line
  (story area, the field, the lake or the floor, the server, how long
  ago), and Open on Keywords. Under it the entries, newest first, each
  play under a heading (Settings' section heading: "Played Mutation" and
  when), each entry a row in Settings' row look (`widgets::row`): the
  sentence with its names as chips, where it happened on a second line
  where the row above was elsewhere, how long ago on the right; 30 at
  first, Show more for 30 more. The rows sit 6 px apart as Settings' do.
  A row (or A on it) opens its subject: a foe its Enemies row (a boss by
  its `bossTbl` row among the codex's bosses), an item its Items row, a
  character Characters (`Link::Member`), an Entered or floor's row (and
  Open on Keywords) the area on Keywords with that place's column (Field,
  Lake, F1 ...) lit in the Enemies and Treasure tables and named under
  the heading; another address puts it out. A chip in a row opens its own
  link. With no entries the panel says what will show there.
- **Lines** break between words; text that follows a chip or a word with
  no space (", ", ": ") stays on it with no gap. A table's mark columns
  are 44 px, wider alike for a longer head ("Uncommon").
- **Links** are chips (`widgets::chip`), never broken across lines; each
  chooses its row on its own tab (clearing a search or category that hides
  it), and an area's opens the Keywords tab on that address.
- **Search** with no match: the list says `No rows match "..."` and the
  detail clears.
- **Keys and pad**: typing anywhere on the page goes into the search box
  (Space only while the box has the focus), Backspace there takes a
  letter back, Ctrl+V pastes the clipboard's first line. Up and down move
  the list's selection (up from its top reaches the search box) and
  between the page's rows; left and right move along a row: the segments,
  the address's slots and actions, a section's heading and its links. The
  category stepper takes left and right. The list's chosen row carries the
  focus rim while the focus is in it.

## Settings

**One table.** `piney_game::settings::table::TABLE` declares every
setting once: its key in `settings.toml`, its kind (a switch, a choice
from a list, an integer or float range with a step, a volume), its
default (and, for `fullscreen`, the Steam Deck Game Mode's), its section,
its label and one line for players, its flags, whether it is kept in the
save's option block too, whether the console changes it in a running
game, and whether the page shows it. The launcher's Settings page, the
game's reading and writing of `settings.toml`, the game's flags and its
console all read it. `Key` names the rows; `Settings` holds the values
given (by the file, a flag or a page), the rest taking their defaults;
`Display` is the typed view the game sets its window and picture up from.

| key | section | values | default | flag |
| --- | --- | --- | --- | --- |
| `fullscreen` | Display | `true` or `false` | false; true in Game Mode | `--fullscreen`, `--windowed` |
| `renderer` | Display | 0 classic, 1 modern ([renderers.md](renderers.md)) | 0 | `--renderer classic` or `modern` |
| `render_scale` | Display | 1 to 8 | 1 | `--render-scale N` |
| `picture_shape` | Display | 0 4:3, 1 stretched, 2 wide ([widescreen.md](widescreen.md)) | 0 | `--picture-shape 4:3`, `stretched` or `wide` |
| `hud_scale` | Display | 0.5 to 1 by 0.05 | 1 | `--hud-scale N` |
| `minimap_scale` | Display | 0.5 to 1 by 0.05, a share of `hud_scale` | 1 | `--minimap-scale N` |
| `minimap_alone` | Display | `true` or `false`: `minimap_scale` is its own size, not a share of `hud_scale` | false | `--minimap-alone` |
| `draw_distance` | Display | 1 to 3 by 0.05 | 1 | `--draw-distance N` |
| `smooth_far_textures` | Display | `true` or `false` | false | `--smooth-far-textures` |
| `mod_textures` | Display | `true` or `false` | true | `--no-mod-textures` |
| `mod_models` | Display | `true` or `false` ([models.md](models.md)) | true | `--no-mod-models` |
| `enlarge_textures` | Display | 0 off, 1 twice the size, 2 four times | 0 | `--enlarge-textures off`, `2x` or `4x` |
| `vsync` | Display | `true` or `false` | true | `--no-vsync` |
| `fps_cap` | Display | 0 (none), 30, 60, 90, 120, 144, 165, 240 (any N read) | 0 | `--fps-cap N` |
| `smooth_motion` | Display | `true` or `false`: pictures on the PS2's beat of 59.94 a second; a cap under 60 goes before it | false | |
| `deflicker` | Display | `true` or `false` | false | `--deflicker` |
| `screen_x`, `screen_y` | Display | -48 to 48 by 3, -16 to 16 by 1 | 0 | |
| `window_width`, `window_height` | (not shown) | 320 to 16384 logical pixels | 960, 720 | `--window-width N`, `--window-height N` |
| `main_volume`, `se_volume`, `bgm_volume` | Sound | 0 to 256 by 8 (the Sound page's 32 steps) | 256 | |
| `voice_volume`, `ambience_volume` | Sound | 0 to 256 by 8 ([sound.md](../engine/sound.md#voices-and-ambience-by-volumes-of-their-own)) | 256 | `--voice-volume N`, `--ambience-volume N` |
| `sound_output` | Sound | 1 stereo, 0 mono | 1 | |
| `sound` | Sound | 0 classic, 1 modern ([sound.md](../engine/sound.md#modern-sound)) | 0 | `--sound classic` or `modern` |
| `mod_sounds` | Sound | `true` or `false` ([sounds.md](sounds.md)) | true | `--no-mod-sounds` |
| `voice` | Sound | 1 English, 0 Japanese | 1 | `--voice en` or `jp` |
| `vibration` | Controls | 1 on, 0 off | 1 | |
| `controller_type` | Controls | 0 to 3: A-1, A-2, B-1, B-2 | 0 | |
| `field_camera` | Controls | 3 follow, 1 eye view | 3 | |
| `left_stick_sensitivity`, `right_stick_sensitivity` | Controls | 0.25 to 2 by 0.05 (shown as %) | 1 | |
| `left_stick_deadzone`, `right_stick_deadzone` | Controls | 0 to 0.5 by 0.05 | 0 | |
| `invert_camera_y` | Controls | `true` or `false`: the 3rd person camera alone | false | |
| `invert_eye_view_y` | Controls | `true` or `false`: the eye view (L2) alone | false | |
| `mouse_camera`, `mouse_invert_y` | Controls | `true` or `false` | false | |
| `mouse_sensitivity` | Controls | 0.1 to 4 by 0.1 | 1 | |
| `fast_forward_mode` | Controls | 0 hold, 1 toggle | 0 | |
| `fast_forward_speed` | Controls | 2, 3, 4 (frames a picture), 0 Max | 3 | |
| `fast_forward_key` | Controls | a key, or `none` | `space` | |
| `fast_forward_button` | Controls | a pad button, or `none` | `r3` | |
| `save_state_key`, `load_state_key` | Controls | a key, or `none` | `f5`, `f8` | |
| `state_slot_previous_key`, `state_slot_next_key` | Controls | a key, or `none` | `f6`, `f7` | |
| `state_button` | Controls | a pad button, or `none` (the four below then act alone) | `l3` | |
| `save_state_button`, `load_state_button` | Controls | a pad button, or `none` | `r1`, `l1` | |
| `state_slot_previous_button`, `state_slot_next_button` | Controls | a pad button, or `none` | `left`, `right` | |
| `rewind` | Controls | `true` or `false` | true | |
| `rewind_seconds` | Controls | seconds of play kept (15 to 600 listed, any read) | 60 | |
| `rewind_memory` | Controls | MB the ring may hold (64 to 2048 listed, any read) | 256 | |
| `rewind_key` | Controls | a key, or `none` | `r` | |
| `rewind_button` | Controls | a pad button, or `none` (held with `state_button`, alone without one) | `l2` | |
| `message_window` | Gameplay | 1 on, 0 off (the Movie Text option) | 1 | |
| `mod_text` | Gameplay | `true` or `false`, from the next start on ([text.md](text.md)) | true | `--no-mod-text` |
| `achievement_notices` | Gameplay | `true` or `false`: a line on the picture when an achievement is earned ([achievements.md](achievements.md)) | false | |
| `data_drain_movie` | Gameplay | 1 on, 0 off | 1 | |
| `map_mode` | Gameplay | the towns' map: 0 shown, 1 hidden | 0 | |
| `disc_speed` | Gameplay | 0 instant, else DVD 1x multiples (1 to 8 listed, any read) | 0 | `--dvd [SPEED]`, `--cdrom [SPEED]` |
| `rule.ID`, `rule.ID.SETTING` | (none) | `on` or `off`, or the setting's value: a rule without a row of its own ([rules.md](rules.md)) | the rule's | |
| `key_up`, `key_down`, `key_left`, `key_right` | Keyboard | a key, or `none` | `up`, `down`, `left`, `right` | |
| `key_cross`, `key_circle`, `key_square`, `key_triangle` | Keyboard | a key, or `none` | `enter`, `x`, `a`, `s` | |
| `key_l1`, `key_r1`, `key_l2`, `key_r2`, `key_l3`, `key_r3` | Keyboard | a key, or `none` | `q`, `w`, `1`, `2`, `c`, `v` | |
| `key_start`, `key_select` | Keyboard | a key, or `none` | `tab`, `backspace` | |
| `key_left_stick_up` ... `_right` | Keyboard | a key, or `none` | `none` | |
| `key_right_stick_up`, `_down`, `_left`, `_right` | Keyboard | a key, or `none` | `i`, `k`, `j`, `l` | |
| `key_left_stick_strength`, `key_right_stick_strength` | Keyboard | 0.1 to 1 by 0.05 | 1 | |

**A key** (`piney_controls::Keycap`) is written by its name, quoted: a
letter `a` to `z`, a digit, a mark by its word (`minus`, `equal`,
`bracketleft`, `bracketright`, `backslash`, `semicolon`, `quote`,
`comma`, `period`, `slash`), or one of `space`, `enter`, `backspace`,
`tab`, `up`, `down`, `left`, `right`, `home`, `end`, `pageup`,
`pagedown`, `insert`, `delete`, `shift`, `control`. A key is the one
with that printed on it in the player's layout (on AZERTY, `z` is the key
marked Z). Escape, F1, F11 and `` ` `` are the game's own and cannot be
bound. The mouse is not bound: the game uses it only for the console's
scroll bar.

**A pad button** (`piney_controls::PadButton`) is written by its name,
quoted: `cross`, `circle`, `square`, `triangle`, `up`, `down`, `left`,
`right`, `l1`, `r1`, `l2`, `r2`, `l3`, `r3`, `start`, `select`, or
`none`. The numbers earlier versions wrote for the three button rows (0
none, 1 L2, 2 R2, 512 L3, 1024 R3) still read; their `state_button = 0`
still turns the pad's states and rewind off
([controls.md](controls.md#save-state-controls)).

The thirteen kept in the save's option block (the volumes, output, screen,
vibration, `controller_type`, voice, `message_window`, `data_drain_movie`,
`field_camera`, `map_mode`) default to what a new save holds, and a test
holds them to it.

**The file.** `name = value` lines, with `#` notes. A save's option is
written as the number the save holds (as 0.1.0 wrote it, so an older
piney still reads it), the port's own as `true`/`false` or a number.
Reading takes the last line of each name it can read; a line it cannot
read, or a name it does not know, gives nothing. A save's value is kept as
written even outside its menu's list (a hand edit), but for an on/off
option any number but 0 reads as on and is written back as 1; the
port's own are put in range. Writing changes only the names asked for: the file is
written back grouped under `# Display`, `# Sound`, `# Controls`,
`# Keyboard` and `# Gameplay`, each other line as it was (a note after it too), then the
rules' `rule.` lines under `# Rules`, and names piney does not know kept at the end. The
rows 0.1.13 and 0.1.14 had for two rules, `no_cheese_dungeons` and `old_worlds_mail`,
are read as `rule.dungeons_remember` and `rule.old_worlds` and written back so
(`settings::RULE_ALIASES`). A setting reset is taken out of the
file, so it takes its default.

`draw_distance` scales how far off the world stays drawn: the people,
enemies, objects and land, and the fog and distance softening with them,
so nothing pops out of air the fog would have hidden. At 1 the distances
are the game's own, bit for bit. The game is the same at any of them:
what stands past its own reach is drawn and no more, and nobody is drawn
past the 10,000 units where the game stops an enemy
([field-walk.md](../engine/field-walk.md)). At 3 a field is drawn for nearly
half its width each way, five times the game's draws, and costs the computer
accordingly ([renderers.md](renderers.md)).

**Who writes it.** The game's Option menus (the thirteen, whenever a menu
changes one), F11 and Alt+Enter (`fullscreen`), the game's window as it
closes (`window_width` and `window_height`, when the player resized it out
of fullscreen and not maximised), and the launcher's Settings page. A flag
gives its setting a value for that run only, over the file's, and is
never written back; so do the console's commands (`fullscreen`,
`render_scale`, `picture_shape`, `hud_scale`, `minimap_scale`, `minimap_alone`, `draw_distance`, `invert_camera_y`, `invert_eye_view_y`, `smooth_far_textures`, `mod_textures`, `mod_models`, `enlarge_textures`, `vsync`, `fps_cap`, `smooth_motion`, `deflicker`, `voice_volume`, `ambience_volume`, `sound`, `mod_sounds`, `achievement_notices`, the four
`fast_forward_*`, each refusing a value out of range, and `settings`, which lists every setting
as the run has it). `--voice` goes through the game's voice override,
over the save's own as well. A headless run (`--shot`, `--webp`) reads no
file: the defaults, under its flags.

**Smooth motion.** With `smooth_motion` on each picture has its place on a
clock of the PS2's fields (`MotionClock`, 16,683,351 ns apart), and the program
sleeps up to it before it presents. With it off a picture is shown once its
step is done. The game's speed is the same, and there are no pictures in
between: The World still has 30 of its own. It waits for no word from the
desktop, so under Wayland, where a window nobody sees is asked for no
pictures, the game goes on in a hidden window; with it off it stands still
until it is seen. A cap under 60 and fast-forward at Max go before it.

**Which redraw a frame comes on.** The game's frames are due by the clock, at
59.94 a second or 30 in The World, and a display's refresh is a little off
that: 60 Hz slides past it once in 17 seconds. While a frame falls due just as
a redraw comes, redraws a little early or late would show frames too short and
too long in turn, for seconds. So a frame comes on the redraw the last one came
on (`fast::Pace`), until that is a quarter of a redraw out; then one stays up a
redraw longer. The speed is the game's either way. On a display whose refresh is
no multiple of 30, such as 75 or 144 Hz, frames take turns all the time.

**The page.** A section per group of the table (Display, Sound, Controls,
Keyboard, Gameplay), then the launcher's own: Saves and Updates, kept in
`launcher.toml`. Each row is the label, its line in muted text and a
control chosen by the kind (`Kind::control`): a switch for on and off,
the choices side by side for two to four, a stepper for a longer list, a
slider with its value for a range or a volume (a press or a drag on the
track sets the step under it), or for a key the key in a box of the
stepper's size with Clear beside it. A or a click on the box waits for a
key ("Press a key", in the accent colour): the next key pressed is bound,
Shift or Ctrl alone too; Escape, the pad's B, a click on another control or another
page stops waiting; a key that cannot be bound says so and keeps waiting.
A key already on another row swaps with it, and the notice says which
row now has which key. A pad button row (fast-forward's, the save
states' and the rewind's) is the same box: A or a click waits for a
button ("Press a button"), and the next button pressed on the pad is
bound (`nav::Presses`: down now and not at the last poll, or tapped
between two, so the A that started the wait is not taken). While it
waits every button counts, B too, and the pad does nothing else; the
row's line says that the button it has (or Escape) keeps it. A key
pressed instead says the row wants a button. A button already on
another of those rows swaps with it, and the notice says so; one the
game reads, put where the game no longer gets it, is said too, as is
clearing the hold button (the others then act alone). Left and right change the row with the
focus (on a key row they move between the box and Clear), A flips a switch or takes the next choice round, B goes back to the
column; the column shows "Left / Right change" while the pad is in use.
Each section's heading has Reset to defaults, which asks first and is
greyed while the section is at its defaults. A section in the column
(a click, or right or A on it) scrolls the page so its heading is at the
top, as far as the page goes, and puts the focus on its first row. The
section marked in the accent is the last whose heading has reached the
top (Display while none has); the one jumped to stays marked while the
page stays where the jump put it, since Gameplay, Saves and Updates
cannot reach the top. The mark is worked out from the headings' places
in the last frame (`section_at`, `jump_offset`). While a game runs the game's
rows are dimmed and do not change (it keeps its own copy and writes the
file); Saves and Updates still change.

## Achievements

The **Achievements** page (`app/achievements_page.rs`, `--page achievements`,
between Database and Saves) shows the port's own sets
([achievements.md](achievements.md)): how many the player has and what they are
worth, in words and as a bar, then a heading for each set with its own count and
a row for each achievement. A row has the name, what it asks, and its points; one
that counts says how far it is (`43 of 100`). An earned one is bright, with a
filled mark, the part it was earned in and how long ago. A hidden one says only
that it is part of the story.

The page reads `achievements.json`, and reads it again when the game has written
it, so it moves while the game runs. A file it cannot read is said in place of the
count.

## Mods

The **Mods** page (`app/mods_page.rs`, `--page mods`, between Saves and
Settings; `--page rules`, its name up to 0.1.18, is taken too) has every rule the
game knows and every mod, a card each: its picture or the first letter of its name,
bright while it is on, its name, version and author, its line, how many settings it has,
and one switch. To the player a bundled rule is a mod like any. A click on a card, or
A on the pad, opens the mod's own view; the switch is beside it (Right on the pad).
There are three parts:

- **Yours**, the mods of the player's mods folder ([mods.md](mods.md)), read as the
  launcher starts, with **Open mods folder** (`piney-apples-data/mods`, made when it is
  not there), **New mod**, which begins one there and opens its folder
  ([mods.md](mods.md#a-first-mod)), and **Add PCSX2 texture pack**. A mod that could not be loaded says "Not
  loaded:" and why in place of its line.
- **Bundled**, the rules the port brings and **Cut scene models**
  ([models.md](models.md#cut-scene-models)).
- **Cheats**, what makes the game easier than it was made to be, or harder
  (`Manifest::cheat`): **Cheats in PERSONAL** first, the other mod the port brings
  ([cheats.md](cheats.md)), then the rules. A cheat of a player's own mod stays under Yours, and
  its own view says that it is one.

A mod's own view has the mod's picture, what it says of itself, what it brings beside
its rules (textures, models, sounds, tables, files of the disc, a translation), its switch, the way to
its folder, and its settings, a row each: a switch, a number between two arrows, or a
choice's names side by side, by the widgets of the Settings page. Left and Right step
one, A goes round, a click sets it. While the mod is off they are quieter, and can be set
all the same. A mod of several rules has a row for each, with a switch, over its
settings. **Reset to defaults** in it (shown while one is set) puts back its settings and
leaves its switch. **All mods**, or B, goes back to the list, to the card it was opened from.

The switch of a mod of the folder is two things in one (`Launcher::switch_mod`): the mod's
own (`piney_mods::switch`, the file `.off`), without which nothing of it is loaded, and
its rules'. It shows on while the mod is not off and one of its rules is on, or it has
none. Switched on, it switches its rules on only if none of them was. So that one that is off
can be shown with its settings, the launcher registers its rules from their manifests alone
(`piney_mods::load_to_show`); the game never does.

The switches and settings are the `rule.ID = on|off` and `rule.ID.SETTING = VALUE` lines
of `settings.toml` (`Options::set_rule`, `set_rule_setting`,
`piney_game::settings::store_rules`), which the game reads as it starts
([rules.md](rules.md)); a note says a change takes effect the next time a game starts.
**Reset to defaults** beside it (shown while any rule is set) takes every rule's line
out. Like the game's settings the switches wait while a game runs.

**Add PCSX2 texture pack** asks for a pack's folder and makes a mod
of it ([textures.md](textures.md#a-pack-made-for-pcsx2)); a folder dropped on the
page does the same. The game's process does it (`job::Converting`: game mode with
`--convert-textures`), with the build of the region shown. How far it is stands
under the heading Yours, read from its log, and then what it did or why it did not.
Play and the build wait until it is done, and the Library page says so.

![The Mods page: a card for each mod with its switch, small quest and map portals under Yours](../images/launcher/mods.png)

![A mod's own view: Upgrade hints with its three settings](../images/launcher/mod.png)

## Importing PCSX2 saves

Three buttons open one chooser: **Import saves** on a Library row (that
part's saves only, and a lone slot file taken as that part's), **Import
saves** beside Play .hack// and **Import from PCSX2** in Settings > Saves
(every part's). They are off while a game runs (it holds the card), while
a build runs (it rewrites the discs whose tables name the save
directories) and until a part is built and current.

The chooser (`app/import.rs`) lists the PCSX2 cards found
(`pcsx2::Search`), looked for afresh each time it opens:

| system | PCSX2's own memcards folders |
| --- | --- |
| Windows | `%USERPROFILE%\Documents\PCSX2\memcards`, and in OneDrive's Documents (`%OneDrive%`, `%USERPROFILE%\OneDrive`) |
| Linux | `$XDG_CONFIG_HOME/PCSX2/memcards`, `~/.config/PCSX2/memcards`, the Flatpak's `~/.var/app/net.pcsx2.PCSX2/config/PCSX2/memcards` |
| macOS | `~/Library/Application Support/PCSX2/memcards` |

and a portable PCSX2's: a folder whose name says PCSX2, holding `memcards`,
in the program's folder or the one above it, in the home folder or its
Downloads, Desktop, Games or Documents, and on Windows in the programs
folders (`%ProgramFiles%`, `%ProgramFiles(x86)%`, `%LOCALAPPDATA%\Programs`).
A card is a `.ps2` file or a folder (a folder card) in a memcards folder;
each line says which parts' save directories it holds and how many saves
each index marks used (`card::holds`), "No .hack saves", or "Cannot be
read". In Desktop Mode two more lines open the system's dialog, one for a
file (a `.ps2` card or a slot file) and one for a folder (a folder card or
an exported `BASLUS-...DOTHACK` or `BISLPS-...`): the XDG portal picks either
files or folders, not both. Game Mode has only the cards found. A slot file
alone says its volume by its size. Infection's and the Japanese volumes' are of
one size: the player's name is in Shift-JIS on the Japanese ones alone, and
which of those it is goes by the last main event begun (`SaveData::story`).

Choosing a source opens its saves beside the save folder's
(`card::offered`, `card::slots`, nothing written): for the part (from a
Library row) or for each part it holds (from Settings or Play .hack//), a
heading and twelve rows, the card's slot on the left and the save
folder's slot of the same number on the right, each save with its name,
level and play time from its index record. A first line, **Bring
everything**, brings the card's save folders whole, in place of the
player's (`card::import`; a source of lone slot files puts each into its
own slot). Under it the player picks saves: A, or a click, picks a save
or leaves it out again; a picked save goes to its own slot number if that
is empty in the save folder, else to the first empty slot, else to its
own number over what is there. Left and Right, or the arrows beside it,
step it to the next slot no other pick has, round the twelve; a click on
a save folder slot sends the save the focus is on there. The right column
shows each pick coming in, marked New, or Replaces and the save it
writes over. Import (Down past the last save, or the button) asks before
anything is written: `card::preview_moves` says what each pick brings and
which of the save folder's saves it replaces; B goes back with the picks
kept. Bring everything asks the same way through `card::preview`. A, or
Import, runs `card::import_moves` (or `card::import`) on a thread (a
panic, such as a disc whose tables cannot be read, becomes its error);
the result line says what came and names the `backup-<secs>` folder
beside the save folder that keeps what was replaced. The slots not picked
are left as they were. The window does not close while it writes.

The save directories are named by the discs' own tables (`mcDirName`), so
the launcher registers the build's discs with the store whenever it reads
the build (`Library::reload_build`, `store::use_disc`). From then on only
registered discs have tables: the tools' copy in `work/`, which a player
does not have, no longer answers for the others (worklogs 637, 766). Only
the parts built are recognised.

## Saves

The Saves page edits one slot's save of a built part. Its tabs are the
parts built; under them the part's twelve slots, each used one with its
name, level and play time from the index (`card::slots`). A, or a click,
opens a used slot: `card::read_save` reads the file (it must be at least
the part's slot size and its byte sum must be its record's, as the
game's load checks), the part's tables are read on a thread
(`Codex::open` on the built disc, then `save_edit::Rules::of`), and the
editor opens. Nothing is opened while a game or a build runs.

The editor (`save_edit::Edit`) changes the save only through the
game's own steps, and holds each number to the range the game keeps it
in:

| tab | row | how it changes, and its range |
| --- | --- | --- |
| Player | name | at most 14 characters (`GAME_MAX`), each on the name entry's English grid (`eigo_block`), not only spaces, not a name `CheckName` refuses |
| Player | play time | 0 to `PLAY_TIME_LIMIT - 1` frames (the index's own check), stepped a minute |
| Player, Party | gold | 0 to 9,999,999 |
| Player, Flags | Kite's bracelet | `plcol` and the Data Drain skill (2) in Kite's skills, as the event op `data_drain` sets both |
| Player | Data Drains done | `drainCount`, 0 to 10000 (`DataDrainMenu` stops it there) |
| Player | (part) cleared | `clearFlag` the part's number, or one below (`ccStartEvent` gives a new save the part's number less one) |
| Party | level | `ccSetLevelParam` from the growth table, both ways: HP, SP and the 16 stats follow; 1 to 99, and level 99 keeps no experience |
| Party | experience | 0 to 999 (1000 makes the next level; 0 only at 99) |
| Party | max HP, max SP, the 16 stats | 1 to 9999, 1 to 999, 0 to 999 (`CheckLevelUp`, `ccAddParamElement`) |
| Party | friendship | 0 to the part's cap (`AddFriendship`: 250, 500, 750, 1000) |
| Party | head, body, arms, legs, weapon | the pieces of the slot's category the job wears up to its level (`job_weapon`, the Equipment menu's list), put on by `ccChangeEquipment`: the old piece's skills dropped, the new one's and a set's added |
| Bag, Storage | an item's count | `AddItem` and `DelItem` (`AddPlItem`, `DelPlItem` for the storage), so the list stays in the game's order; 0 to 99, an item at 0 gone; Add an item offers the part's items `AddItem` keeps, while the list (40, or 99) has room |
| Key items | each key item | `impItemList`, 0 to 99 |
| Flags | member addresses | `partyMemberFlag` and `partyMemberExp` bits together, as `member_add` sets them |
| Flags | Other Servers | `townMoveFlag`, a bit per town the gate reaches (Mac Anu always) |
| Flags | keywords | `wordList`, a bit per keyword the part names |

Names come from the part's own tables through the codex, as the Database
page names them. The rest of the save (the event flags and statuses, the
mail, the BBS, the trades, the Grunties, the options, the derived
`drainEvolution`) is left as it is and not shown.

Up and Down move through the tab's rows, Left and Right step the value
(a member, a tab, a number, a yes or no), A opens an entry: digits for a
number (Left and Right pick the digit, Up and Down change it, the keys
type it), the name (typed, or Up and Down change the letter at the
cursor), or a list to pick from (typed letters search it). The mouse does
the same: a row opens its entry, its arrows step it, the tabs switch.
Save (Down past the last row, or the button) lists every change
(`Edit::changes`) before anything is written; B with changes asks before
leaving. A writes (`card::rewrite_slot`): the slot file and the part's
index are copied into a `backup-<secs>` folder beside the save folder,
the slot is written, and its index record is rebuilt from the new bytes
(`card::slot_record`: name, level, clear and parody flags, play time and
the byte sum), the other records kept. A slot the game wrote over since
it was opened is refused. Revert, after a save, puts back the slot file
and its record from that backup (`card::restore_slot`). Saving and
Revert are off while a game or a build runs.

The slot carries no checksum of its own: the only check is the index
record's 16-bit byte sum over the slot file, which the game's load
compares (result 0x203f on a mismatch), so rebuilding the record keeps
the edited save loadable. The tests load an edited save through
`SaveSys`'s title load and see its new values.

## Licenses

The **Licenses** page (`app/licenses_page.rs`, `--page licenses`, last in
the column) lists every project built into the program, after the same page
in notesy:

- **A bar and its legend**: how many projects are under each license, the
  four most used by name and the rest as Other. One that asks for more than
  its notice (the MPL, the LGPL) is always named, in the warning colour,
  however few are under it. Choosing one narrows the list to it; choosing it
  again widens it.
- **A search** by name or license, typed anywhere on the page as on the
  Database page, whose search box and rows it shares (`app/widgets.rs`).
- **The chosen project**: what it is, the license it is offered under and
  the one taken, what is inside it, its authors, its source, and the texts.
  A text is cut into pieces of whole paragraphs that take the focus in turn,
  so a pad scrolls through it.

The list is made by the launcher's `build.rs`, so it is always the build's
own: the crates `cargo tree` gives for the target (normal dependencies with
the features the build has; what only builds or tests is not in the
program), the Fira Sans typeface and the Rust standard library. `cargo
metadata` says where each one's files are; it alone would not do for the
list, as it names some 50 crates more, which optional features would bring.

- **The license taken** (`spdx.rs`) is the option that asks least, MIT where
  it is offered. Files named for an option not taken are left out; one named
  for neither stays (`encoding_rs`'s `LICENSE-WHATWG` is its BSD notice).
- **Nested files** count too, since a C library inside a crate has its own
  license; `INSIDE` in `build.rs` names what a crate's own license field
  leaves out.
- **A crate that ships no text** gets its license's standard one.
- **A release** (`PINEY_RELEASE` set) stops when the list cannot be made or
  a crate has no text; any other build warns and has an empty page.

`--licenses FILE` writes the same as one text and does nothing else;
`release.yml` and the AppImage's `build.sh` run it for the downloads'
`THIRD-PARTY.txt`, so the file and the page cannot differ.

## The game's window

The game's window is winit's, 960 x 720 logical pixels unless the file
gives another size. Fullscreen is borderless (`Fullscreen::Borderless`, on
the monitor the window is on); F11 or Alt+Enter switches it and writes
`fullscreen`. Neither key reaches the pad (Alt+Enter would be Cross). The
pointer is hidden while fullscreen, unless the console, with its scroll
bar, is open. The picture keeps its 4:3 shape in any window (piney-render's
presenter, black bars on the long sides). Escape still opens the quit
prompt and does not leave fullscreen; the close button and the console
work as in a window.

**Fast-forward** (Space held, or the pad's R3, by default) runs 2, 3 or 4
of the game's frames for each picture, or as many as 12 ms a picture
holds (Max), and draws `>> 3x` (or `>> max`) in the window's top right
corner. Every frame is the frame it is at normal speed: it reads the pad,
goes into the pad log and hands its sound on; only how many run a picture
changes, and only the last is drawn. The sound is heard at that speed
(higher, every sample made), Max's not at all. Fast-forward stands still
while the console or the quit prompt is open.
[controls.md](controls.md#fast-forward) has the details; the four
`fast_forward_*` rows are on the Settings page's Controls.

**Save states** (F5 save, F8 load, F6 and F7 the slot; the pad's L3 held
with R1, L1, Left and Right, by default) keep the whole running game in one of ten
slots a volume and put it back, a line in the top left saying so. Each
slot is a file under the folder's `states/`, so a state outlives the run;
one made by another version of the port, another volume or another build
of the data is refused with the reason. The nine `state_*` rows (four
keys, the hold button and four buttons, any of the pad's) follow
fast-forward's on Controls.
[save-states.md](save-states.md) has the details.

**Rewind** (R held, or the pad's L3 held with L2) runs the game back
through the last minute of play, `<< 2x` in the top right, silent; let
go, it plays on from the picture shown, as a load of it would. The five
`rewind*` rows (on or off, how far back, the memory, the key and the
button) follow the save states' on Controls.
[rewind.md](rewind.md) has the details.

**The save folder** is the memory card the game plays with, passed as
`--card` to every game the launcher starts. By default it is
`memcard/slot1` in the data folder; Change (a folder dialog) keeps another
in `launcher.toml`. A change is checked first (`config::plan`): the new
folder must be writable and not inside the old one or around it. When the
old folder holds saves and the new one is empty, the player chooses to copy
them over (the originals stay) or start empty; when both hold saves,
nothing is copied or overwritten and the player chooses which folder the
game uses. The card's own layout inside the folder is the game's.

## The bug report

"Copy bug report" puts these on the clipboard:

- piney-apples's version (the release tag in CI builds) and
  `piney-game build <commit>`;
- the OS (`/etc/os-release`'s `PRETTY_NAME` where there is one);
- the adapter a high-performance request gets, as `piney_render::Gpu::headless` makes it;
- each volume's boot file and state;
- the save folder;
- every gamepad as the log has it at connect, the one read marked
  (Gamepads);
- the newest game or build log's last 40 lines.

The user's home folder is replaced by `~`, and the user name by `<user>`
where it stands as a whole word of three letters or more. "Report on
GitHub" opens the repository's new-issue page with the same text in its
`body`, cut at 6,000 bytes. The program sends nothing itself.

## What a release proves

`release.yml` makes four files on GitHub's own machines, the program three
times and the example mods (`.github/mods-zip.sh`: `mods/` without those the
program brings itself), and signs a build attestation for each
(`actions/attest`): the file's sha256, the workflow and the commit it ran
on. `gh attestation verify FILE --repo Toyz/piney_apples` checks a download
against it; 0.1.15 and before have none. The signing is in the draft job, which runs nothing but GitHub's own
actions and `gh`. The build job, which runs the dependencies' build
scripts, can only read the repository.

## The AppImage

`piney-apples-<version>-x86_64.AppImage` is made by
`crates/piney-launcher/appimage/build.sh` with appimagetool 1.9.1 and the
type2 runtime 20251108 (both MIT, the AppImage project; release.yml checks
their sha256). The runtime has libfuse 3.15.0 (LGPL-2.1), squashfuse,
Zstandard, zlib, mimalloc and musl linked in; `appimage/RUNTIME.txt` has
their licences and sources and goes in as `AppImage-runtime.txt`. The AppDir holds the program (stripped), its `.desktop`
file (named Piney Apples), the icon (drawn for the project, `piney-apples.svg`
and a 256px PNG) and the licences, and nothing else; its root is 0755 (mktemp's
0700 left it closed to every user but root). The release build (Ubuntu 22.04,
libwebp static) needs only `libasound.so.2`, `libudev.so.1`,
`libxkbcommon.so.0`, `libxkbcommon-x11.so.0`, `libstdc++.so.6` (Luau's, for
mods), `libgcc_s`, `libm` and `libc`,
and opens the Vulkan loader, Wayland and the X11 libraries itself: all in
SteamOS 3's base system and on any desktop. 0.1.11 carried Ubuntu 22.04's
libxkbcommon 1.4 for the AppImage catalog's test system, which has no
`libxkbcommon-x11`; on a newer system that old copy reads the system's newer
keyboard data (it reported the Compose file's `dead_hamza` as unknown), so
0.1.12 takes the system's again. The catalog's test itself cannot pass: under
its Xvfb the GPUI window is black, even on Mesa's lavapipe. The AppImage is
about 17 MB.

## Unknown

- The PCSX2 folders were checked against fake homes, not against PCSX2
  itself on each system: a real Windows install, a portable PCSX2, the
  Flatpak and macOS have not been seen. A memcards folder moved in PCSX2's
  own settings is not read from them.

- F11 and Alt+Enter were pressed (XTEST) only in an X11 window, in a
  nested KWin's Xwayland; on Wayland the switch ran from `--fullscreen`,
  Game Mode and a replayed console `fullscreen off`, not from a key.
- Fullscreen under gamescope on a Deck, on Windows and on macOS has not
  been seen; only KWin (Wayland and Xwayland) has.
- Whether GPUI's window shows on every Linux desktop the release reaches:
  it was run on KDE Plasma under Wayland and XWayland only.
- The AppImage and the pad navigation have not run on a Steam Deck: Game
  Mode was imitated with `SteamGamepadUI=1` and the pad with a uinput
  Xbox 360 pad. Whether Steam's default controller layout for a non-Steam
  game sends the pad (rather than mouse and keys) is the Deck's to show.
- The client-side frame on GNOME and on Windows has not been seen; macOS's
  only has to build from source and has not been built here.
- The Windows executable has not been run yet. CI's release workflow builds
  it for `x86_64-pc-windows-msvc`; locally the launcher was checked against
  `x86_64-pc-windows-gnu`, since the Linux machine has no MSVC SDK for the C
  dependencies' build scripts.
