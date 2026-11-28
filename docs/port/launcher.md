---
title: piney-apples, the player's launcher
status: solid
volumes: all
covers: crates/piney-launcher (piney-apples), piney_data::home, piney_build::build, piney_build::disc, piney_build::stamp, piney_game::run, piney_game::settings, the build's stamp.txt, the data folder's discs.txt and logs/
worklog: 618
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
piney-apples --start N [-- ARGS] volume N played as Play does, waited for
```

- **Play** runs `std::env::current_exe()` again as
  `--play --game <data>/game --volume N`. Its stdout and stderr go to a
  new log file, so a panic is kept too. On Windows the program is a
  GUI-subsystem executable with no console window, in both roles.
- **Build** runs `piney_build::build::run` on a thread of its own. Its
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
   `piney-apples-data` beside the executable before anything else runs);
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
build is made again from every remembered image. The launcher waits only
when a built volume's image cannot be found; its card then asks for the
image again. A build always remakes `chunks.pak` from every disc it holds.
The old build is replaced only once the new one is whole. A cancelled or
failed build leaves the old one, its log is kept, and a `.part` file left
by a closed program is removed at the next start.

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

## The bug report

"Copy bug report" puts these on the clipboard:

- piney-apples's version (the release tag in CI builds) and
  `piney-game build <commit>`;
- the OS (`/etc/os-release`'s `PRETTY_NAME` where there is one);
- the adapter a high-performance request gets, as piney-gs makes it;
- each volume's boot file and state;
- the newest game or build log's last 40 lines.

The user's home folder is replaced by `~`, and the user name by `<user>`
where it stands as a whole word of three letters or more. "Report on
GitHub" opens the repository's new-issue page with the same text in its
`body`, cut at 6,000 bytes. The program sends nothing itself.

## Unknown

- Whether GPUI's window shows on every Linux desktop the release reaches:
  it was run on KDE Plasma under Wayland and XWayland only.
- The Windows executable has not been run yet. CI's release workflow builds
  it for `x86_64-pc-windows-msvc`; locally the launcher was checked against
  `x86_64-pc-windows-gnu`, since the Linux machine has no MSVC SDK for the C
  dependencies' build scripts.
