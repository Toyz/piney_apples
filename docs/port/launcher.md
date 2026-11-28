---
title: piney-apples, the player's launcher
status: solid
volumes: all
covers: crates/piney-launcher (piney-apples, its AppImage), piney_data::home, piney_build::build, piney_build::disc, piney_build::stamp, piney_game::run, piney_game::settings, the build's stamp.txt, the data folder's discs.txt, launcher.toml, playing.lock and logs/
worklog: 618, 619
---

# piney-apples, the player's launcher

`piney-apples` is the program players download: one executable holding the
launcher's window (GPUI), the builder (`piney-build`'s library) and the game
(`piney-game`'s library). Everything it makes is kept in one folder beside
it. This page is what the program does and where it keeps things; the
discs' formats are elsewhere in the reference.

## One executable, three roles

```
piney-apples                     the window (Library, Settings, Logs and help)
piney-apples --play ARGS...      game mode: piney_game::run(ARGS)
piney-apples --add-disc ISO      a disc checked and remembered, then the window
piney-apples --page NAME         the window on library, settings or help
piney-apples --status            each volume's state, and whether a rebuild is due
piney-apples --build             the remembered discs built, progress printed
piney-apples --start N [-- ARGS] volume N played as its row's Play does, waited for
```

- **Play** runs the program again as
  `--play --game <data>/game [--volume N] --card <save folder>`. A row's
  Play names its volume. **Play .hack//**, offered when two or more
  volumes are ready, names none, so the game opens its own four-part
  selector (`piney-game`'s launcher mode). The program is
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
- **The build** runs `piney_build::build::run` on a thread of its own. Its
  `Report` writes each account line to the build's log and keeps the
  numbers the window draws. The window reads them on a 150 ms timer. GPUI
  draws only a window that is visible: a hidden or locked screen holds the
  picture until it is shown, while the build goes on.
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
| `game/` | the build: `chunks.pak`, one `<volume>.disc` per disc, `build.txt`, `stamp.txt` | the builder |
| `data/<image>-<size hex>/` | a disc image's port data, when one is played without a build | the game |
| `memcard/slot1/` | the memory card a build's game plays with | the game |
| `settings.toml` | the options kept across the four parts | the game, the Settings page |
| `padlogs/` | the console's `pad_log` recordings | the game |
| `console_history.txt` | the console's typed lines | the game |
| `logs/` | `game-*.log`, `build-*.log`, `launcher-*.log` | piney-apples |
| `discs.txt` | the disc images given, `<volume number> <path>` a line | piney-apples |
| `launcher.toml` | the launcher's own choices: `save_folder = "<path>"` when the player chose one | piney-apples |
| `playing.lock` | locked by a running game in game mode | piney-apples |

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
   checked by length and FNV-1a 64 (`Volume::detect`). It must be that
   volume's. If it is, the disc is that volume ("This is Mutation
   (SLUS_205.62)."). If not, it is damaged.
5. `SLPS_255.27` is .hack//fragment's Japanese disc: **not supported yet**.
6. Any other boot file that is not `SLUS_`/`SCUS_`, on a disc with
   `DATA/DATA.BIN` and a `DATA/GCMN*.PRG`, is a **PAL or Japanese .hack
   disc**. Without those files it is another game.

The four discs under `work/` and fragment's own `SYSTEM.CNF` were checked
this way (worklog 618). The other regions' boot files are not listed: the
region comes from the prefix and the engine's files.

## The stamp

`game/stamp.txt`, written by every build after its discs are in place:

```
# What this build was made with (piney-build); another version remakes it.
data = 35
pack = 2
disc = 1 SLUS_202.67 2598567936 9349383e707e0cad
```

`data` is `pack::DATA_VERSION`, the port data's format. `pack` is
`pack::VERSION`, the chunk file's. Each `disc` line is a volume number, a
boot file, the image's length in bytes and `GCMN.PRG`'s FNV-1a 64 in hex.
A disc kept from an earlier build keeps its earlier line.

## The cards

Each volume's state comes from its remembered image, checked again at
start, the build's `.disc` files and the stamp:

| state | when |
| --- | --- |
| no disc | no image given and none built |
| disc moved | an image given, not built, and the file is gone or is no longer that volume |
| needs Infection's disc too | a later volume given, with neither Infection's image nor its build present (the later volumes' data is made with Infection's executable) |
| ready to build | an image given and found, not built |
| needs rebuild | built, but the stamp is missing or of other formats, or the image given is not the one built |
| ready | built, with a current stamp naming this disc |

A built volume plays from the build whether or not its image is still
there. At start, if any volume needs a rebuild because of the formats, the
build is made again from every remembered image and from the build itself:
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
failed build leaves the old one, its log is kept, and a `.part` file left
by a closed program is removed at the next start.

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
  Infection's disc or Find the disc. A volume with no disc is dimmed but
  for its action.
- **One build.** piney-build makes one shared build (one `chunks.pak`, a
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
  in the colours of the volumes built, for two or more of them.
- **The frame** is the launcher's own (`frame.rs`): a slim title bar (the
  drag area; a double click maximises), minimise, maximise and close as
  line icons (close red under the pointer), a 1px border, resizing from a
  5px band along the edges. Linux asks for client-side decorations and
  draws the frame only when the compositor grants them; otherwise the
  system's bar stays and this one is not drawn. Windows and macOS get a
  transparent system title bar with this one drawn under it (macOS keeps
  its traffic lights). Fullscreen has none.
- **Dialogs** are the system's: `prompt_for_paths`, which is the XDG file
  chooser portal on Linux (Wayland and X11 alike) and the native dialog on
  Windows and macOS. GPUI 0.2.2 offers no file-type filter. When the
  dialog fails, the notice says why and points at drag and drop.
- **The Steam Deck's Game Mode** (`GAMESCOPE_WAYLAND_DISPLAY` set, or
  `SteamGamepadUI=1`): the window is fullscreen. The portal's dialogs do
  not show where a pad reaches them, so Add discs becomes Find discs
  (`found.rs`): the .hack discs beside the program (that folder), in
  `~/Downloads`, `~/Games` and `~` (one folder down) and on drives under
  `/run/media` (two folders down) are listed, each added with A. The save
  folder can only be reset there.
- **Pad and keys** (`nav.rs`): the gamepads are read through
  `piney_game::input`, the game's own gilrs reading, every 20 ms while the
  window is in front and no game runs. The D-pad or the left stick (past
  half way, by its larger axis) moves the focus; Cross (A) chooses, Circle
  (B) goes back, L1 and R1 turn the pages; a held direction repeats after
  400 ms, then every 110 ms. The keyboard's arrows, Enter or Space, Escape
  or Backspace and Page Up / Down do the same. A page's focus places are
  rows of items, one row per part of the page; up and down keep the item
  where they can, left from a row's first item goes to the column of
  pages. The focus is drawn (a solid rim) after a pad or key moves it, and
  the pad's hints show in the column while a pad is the last input.
- **The column** ends with the repository's link and the version. Logs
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

## Settings

The Settings page is `piney_game::settings`, the same code the game uses
on the same `settings.toml`. It offers the file's thirteen options with the
values the game's own Option menus give them, plus the port's
`disc_speed`:

| key | values |
| --- | --- |
| `main_volume`, `se_volume`, `bgm_volume` | 0 to 256 in steps of 8 (the Sound page's 32 steps) |
| `sound_output` | 1 stereo, 0 mono |
| `screen_x`, `screen_y` | -48 to 48 by 3, -16 to 16 by 1 |
| `vibration`, `message_window`, `data_drain_movie` | 1 on, 0 off |
| `controller_type` | 0 to 3: A-1, A-2, B-1, B-2 |
| `voice` | 1 English, 0 Japanese |
| `field_camera` | 3 follow, 1 eye view (0, a new save's, follows) |
| `map_mode` | the towns' map: 0 shown, 1 hidden |
| `disc_speed` | 0 off, else DVD 1x multiples |

The page is locked while a game runs, since the game rewrites the file.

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
- the adapter a high-performance request gets, as piney-gs makes it;
- each volume's boot file and state;
- the save folder;
- the newest game or build log's last 40 lines.

The user's home folder is replaced by `~`, and the user name by `<user>`
where it stands as a whole word of three letters or more. "Report on
GitHub" opens the repository's new-issue page with the same text in its
`body`, cut at 6,000 bytes. The program sends nothing itself.

## The AppImage

`piney-apples-<version>-x86_64.AppImage` is made by
`crates/piney-launcher/appimage/build.sh` with appimagetool 1.9.1 and the
type2 runtime 20251108 (both MIT, the AppImage project; release.yml checks
their sha256). The AppDir holds the program (stripped), its `.desktop`
file, the icon (drawn for the project, `piney-apples.svg` and a 256px PNG)
and the licences, and nothing else. The release build (Ubuntu 22.04, libwebp
static) needs only `libasound.so.2`, `libudev.so.1`, `libxkbcommon.so.0`,
`libxkbcommon-x11.so.0`, `libgcc_s`, `libm` and `libc`, and opens the
Vulkan loader, Wayland and the X11 libraries itself: all in SteamOS 3's
base system, and none of them ones an AppImage should carry (glibc, the
graphics loaders and drivers, the sound libraries). The AppImage is about
17 MB.

## Unknown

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
