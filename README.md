# piney apples

> **Steam Deck · [Play Beacon](deck/beacon/START-HERE.txt) · [60 FPS measurements and test plan](deck/beacon/README.md) · [Timeline and roadmap](deck/TIMELINE.md) · [Project philosophy](PHILOSOPHY.md)**
>
> **December 29, 2026** — Beacon 1 tests targeting, Chaos Gate rings and field effects on Toyz 2d55a49. Includes Vanilla and Enhanced launchers. [Linux kit](https://github.com/MisterCletus/piney_apples/tree/beacon-1-linux) · Download that branch as a ZIP, extract it and run `bash Unpack-Beacon.sh`. The instructions below cover upstream.

A native port of the four .hack games for the PlayStation 2 (CyberConnect2 /
Bandai, 2002-2003): .hack//Infection, .hack//Mutation, .hack//Outbreak and
.hack//Quarantine. It is the games' engine rewritten in Rust, and it is made
on your computer from your own discs. Nothing from the games ships with it.

> **Built with AI, and open about it.** AI coding agents (Claude) do the
> reverse engineering and write the code, the tests and the docs. The
> maintainer designs the system, sets the rules, reviews the work, plays the
> games and decides what ships. Nothing is taken on the model's word: the port
> is checked against the games' own code.
> **[Read the full disclosure](#use-of-ai).**

All four parts play from power-on to their endings.

[Download](#download) | [Quick start](#quick-start) | [Steam Deck](#steam-deck) |
[Controls](#controls) | [Mods](#mods-and-extras) | [Report a bug](#reporting-a-bug) |
[The player's manual](docs/README.md#playing) | [For developers](#for-developers)

![The Library: two parts built, one not built yet, one with no disc](docs/images/launcher/library.png)

## Download

From [the Releases page](https://github.com/Toyz/piney_apples/releases), take
the file for your system (all 64-bit):

- **Windows 10 or 11**: `piney-apples-VERSION-windows-x86_64.zip`
- **Linux and the Steam Deck**: `piney-apples-VERSION-x86_64.AppImage`
- **Linux, as a plain program**: `piney-apples-VERSION-linux-x86_64.tar.gz`
- **Example mods**, for any system and not needed to play:
  `piney-apples-mods-VERSION.zip` (its `README.txt` says what to do with it)

macOS has no download yet; it [builds from source](#building-from-source).

You need a graphics card with Vulkan or DirectX 12 (most from the last ten
years, with current drivers) and about 2 GB of disk per disc.

GitHub builds the downloads from this repository, and every release after
0.1.15 is signed to say so. To check a file with the
[GitHub CLI](https://cli.github.com):
`gh attestation verify FILE --repo Toyz/piney_apples`.

## Quick start

1. **Unzip it anywhere you can write**, such as a folder in your Documents (not
   Program Files). The AppImage needs no unzipping: make it executable
   (right-click, Properties, "Is executable", or `chmod +x`).
2. **Run `piney-apples`**.
3. **Add your discs**: drop the disc images (`.iso`) on the window, or press
   **Add discs**.
4. **Wait for the build**, a few minutes per disc. After it the disc images can
   move or go.
5. **Press Play** on a part's row. With two or more parts ready, **Play .hack//**
   at the top opens the menu where you pick one.

The launcher works with a mouse, a touch screen, the keyboard or a gamepad.

## Steam Deck

Download the AppImage in Desktop Mode, make it executable, run it once to add
your discs, then add it to Steam as a non-Steam game. In Game Mode the launcher
and the game fill the screen and work with the Deck's own controls.

[On the Steam Deck](docs/play/steam-deck.md) has it step by step, with starting a
part straight away and what the back grips can do.

## Which discs work

Disc images (`.iso`) of the four North American releases and the four Japanese
ones. PAL discs are planned.

| part | North America | Japan |
| --- | --- | --- |
| .hack//Infection | `SLUS_202.67` | `SLPS_251.21` |
| .hack//Mutation | `SLUS_205.62` | `SLPS_251.43` |
| .hack//Outbreak | `SLUS_205.63` | `SLPS_251.58` |
| .hack//Quarantine | `SLUS_205.64` | `SLPS_252.02` |

**Mutation, Outbreak and Quarantine need Infection's disc too.** Of the Japanese
ones only Vol. 4 needs another, Vol. 3. The launcher checks each disc and says
what is missing: [Which discs work](docs/play/discs.md).

## Controls

| PS2 pad | keyboard | gamepad |
| --- | --- | --- |
| D-pad | arrow keys | D-pad |
| Cross / Circle | Enter / X | south / east button |
| Square / Triangle | A / S | west / north button |
| L1 / R1 | Q / W | shoulders |
| L2 / R2 | 1 / 2 | triggers |
| Start / Select | Tab / Backspace | Options / Create (or Start / Back) |
| left stick | (none) | left stick |
| right stick (camera) | I / J / K / L | right stick |

And what the games never had:

| | keyboard | gamepad |
| --- | --- | --- |
| fast-forward | Space (held) | R3 (held) |
| save / load a state | F5 / F8 | L3 held, R1 / L1 |
| rewind | R (held) | L3 held, L2 |
| fullscreen | F11 | |
| the console | F1 | |

Every key can be changed under **Settings**, and so can the pad's buttons for
these extras. [Controls, picture and sound](docs/play/controls.md) covers the
rest: sticks, mouse camera, save state slots, resolution, widescreen, draw
distance and the console's commands.

## Saves, settings and logs

Everything is kept in one folder beside the program, `piney-apples-data`: the
game it builds, your memory card, the settings and the logs. To move it, move
both; to remove it, delete both.

- **From PCSX2**: **Import saves** beside a part's Play brings its saves over
  and keeps the ones they replace.
- **From one part to the next**: save after the ending, then choose CONVERT on
  the next part's title, as on the PS2.
- **Updating**: put the new version beside the same `piney-apples-data`. Your
  saves and settings are not touched.

More in [Saves, settings and updates](docs/play/saves.md). The launcher can also
[edit a save and look up any item, area or enemy](docs/play/database.md).

## Mods and extras

With everything below off, the games play as they did on the PlayStation 2.

**Some that come with it**, each a switch on the launcher's **Mods** page:

- **Quick slots** for items, skills and party orders on the pad
- **Take the lead**: play as one of your party
- **Upgrade hints**: better equipment is shown in green
- **Dungeons remember** the chests you opened
- **Back to Lia Fail**: Quarantine's lost sixth town, as a whole city
- **Cut scene models** for Kite, BlackRose, Balmung, Mia, Elk and Helba in play
- **Cheats** in the PERSONAL menu

[All of them, and what else the port adds](docs/play/extras.md).

**Your own** are small scripts in Lua or Rhai. They can add people, foes, items,
areas, shops and menus, and bring textures, models, movements, music and voices.
The guide is at [imoq.dev/modding](https://imoq.dev/modding), and there are
examples to start from in [mods/](mods).

## Reporting a bug

On the launcher's **Logs and help** page, **Report on GitHub** opens the bug form
with your version, system and log filled in, your user name and home folder taken
out. Nothing is sent by the program itself. Say which part, where you were, what
you did and what you expected.

A recording helps most: open the console (F1), type `pad_log`, play until the
bug shows, then type `pad_log stop`. Attach the log and the `.card` folder it
made beside it. [More on reports](docs/play/trouble.md#reporting-a-bug).

## If something goes wrong

- **It will not start, or says no graphics adapter**: update your graphics
  drivers. On Linux, install your card's Vulkan driver.
- **It says it cannot write beside itself**: move it to a folder you can write
  to.
- **A gamepad does nothing**: press a button on it; the game reads the pad that
  last moved.
- **No sound**: check your system's default output, and the Option menu's
  volumes.

[More to try](docs/play/trouble.md), and what Linux needs.

## Status

Players have played each part through on the port, with no emulator involved, its
bosses, ending and staff roll included, and clear data carries from one part into
the next ([part by part](docs/play/discs.md#how-far-each-part-plays)). Thanks to everyone who played it and reported what they found, among
them ThreePendant, shugo21-bit, CrackedPixel and dothacknetwork: their bug
reports and pad recordings drove most of the fixes.

It is still a work in progress: some side events are not finished yet, and bugs
turn up as people play. What is missing is listed in [GAPS.md](GAPS.md), the
known bugs in [BUGS.md](BUGS.md) and on the
[issues page](https://github.com/Toyz/piney_apples/issues).

## Not an emulator

And not a recompilation, which puts a game's own program through a translator and
runs what comes out. Here the engine was written anew, from what reverse
engineering found out about the old one. None of the games' program code is in
it, and none of it runs while you play. What it reads from your discs is their
data, once, when it builds.

**How we know it matches.** The original functions are run one instruction at a
time in a small interpreter written for this project, and the port has to give
the same results. More than 2,000 tests, and over 90 harnesses that run the
game's own functions beside the port's, hold it to that.

## For developers

The port is a Cargo workspace under [`crates/`](crates/), and the reverse
engineering tools are under [`tools/`](tools/).

- [Building it, and how the workspace is laid out](docs/port/building.md): every
  crate, the commands, and how to run the checks with your own discs.
- [docs/](docs/README.md) is the reference: the file formats and how the engine
  works, with an honesty status on every page.
- [WORKLOG.md](WORKLOG.md) is how each piece was worked out. It is kept with
  [cairns](https://github.com/Toyz/cairns).
- [CONTRIBUTING.md](CONTRIBUTING.md) says what a pull request must keep.

### Building from source

With Git and the current stable [Rust](https://rustup.rs):

```sh
git clone https://github.com/Toyz/piney_apples.git
cd piney_apples
cargo build --release
```

The player's program is `target/release/piney-apples`. What each system needs
first, Linux's packages above all, is in
[Building from source](docs/port/building.md#building-from-source).

## License

The code in this repository is licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE))
- MIT license ([LICENSE-MIT](LICENSE-MIT))

at your option.

Unless you explicitly state otherwise, any contribution intentionally
submitted for inclusion in this work by you, as defined in the Apache-2.0
license, shall be dual licensed as above, without any additional terms or
conditions.

One part is not under them: the 3D models and pictures made for the city of
Lia Fail, in [mods/lia-fail](mods/lia-fail). They may be used in piney apples,
its forks and mods for them, with credit, and nowhere else:
[LICENSE-ART.txt](mods/lia-fail/LICENSE-ART.txt). The mod's scripts and tables
are under the licenses above.

These licenses cover this repository's own work only. The games
themselves, their data, text, art, sound and code, belong to their owners
and are not covered by it. .hack is a trademark of its owners; this project
is not affiliated with or endorsed by CyberConnect2 or Bandai Namco.

### Third-party

`piney-apples` carries the Fira Sans typeface (Regular and SemiBold),
digitized data copyright 2012-2018 The Mozilla Foundation, Telefonica S.A.,
Carrois Corporate GbR and bBox Type GmbH, under the SIL Open Font License
1.1: [crates/piney-launcher/assets/fonts/OFL.txt](crates/piney-launcher/assets/fonts/OFL.txt),
also in each release's `licenses` folder. The Rust crates the programs are
built from carry the licences [deny.toml](deny.toml) allows; CI checks
them. The launcher's Licenses page lists every one with its source and its
licence's text, and each release has the same list as
`licenses/THIRD-PARTY.txt`. One of them, `wayland-protocols-plasma`, is MIT
but is made from KDE's protocol files, some of them LGPL-2.1-or-later.

The Linux AppImage is made with appimagetool 1.9.1 and starts with the
AppImage type2 runtime 20251108 (both MIT, the AppImage project). The
runtime has other libraries built in, libfuse (LGPL-2.1) among them:
[RUNTIME.txt](crates/piney-launcher/appimage/RUNTIME.txt) has their licences
and sources, and is in the AppImage too. The program's icon and the launcher's volume marks are drawn for the project.

### Use of AI

This project is built with AI coding agents: Claude (Anthropic), through
Claude Code. The split is:

**The maintainer (Toyz)**
- defined the system: a port, not an emulator; one core for all four
  volumes; the crates and how they fit; data made from your own discs,
  never shipped;
- defined the rules the work is held to: every behaviour bit-exact to the
  game and checked against its own code; idiomatic Rust; typed tables, no
  byte blobs; no shortcuts or cheats in the tests; unknowns closed, not
  listed;
- set the requirements: what each piece must do, and when it is done;
- understands every piece of the agents' work and can audit any of it: the
  reverse engineering, the code, the tests and the harnesses;
- decides what is worked on and in what order, and what ships;
- plays the port, with a pad, and finds and reports what is wrong;
- triages the players' bug reports on GitHub and hands them on;
- reviews the work and sends it back when it falls short of those rules;
- wrote [cairns](https://github.com/Toyz/cairns), the worklog tool below.

**The agents**
- do the reverse engineering: they read the game's code with the tools
  under `tools/` (which they also wrote) and work out what it does;
- write the port's code, its tests and the harnesses that run the game's
  own code beside it;
- write the reference docs and every worklog entry;
- reproduce reported bugs, fix them, and draft the replies on the issues.

Nothing here is taken on the model's word. Each ported piece is checked
against the game's own code: the original routines run in an EE interpreter
(`piney-eemu`, `tools/eemu.py`) beside the port, and their results are
compared frame by frame or bit for bit. Those comparisons are part of the
test suite. Where something cannot be checked that way, the docs and the
worklog say so.

Keeping that record is what [cairns](https://github.com/Toyz/cairns) is for.
Every unit of work is a numbered worklog entry: what was found, how, what was
checked against the game, and what is still unknown. The [worklog](WORKLOG.md)
is the full history of how the port was worked out, AI included. If you want
to know how something here came to be, or how far to trust it, start there.
