---
title: Building it, and how the workspace is laid out
status: solid
volumes: all
covers: the Cargo workspace under crates/, building from source on every system, piney-build and piney-game, the checks, the worklog's tool
---

# Building it, and how the workspace is laid out

For whoever builds the port or works on it. [CONTRIBUTING.md](../../CONTRIBUTING.md) says what a pull
request must keep.

## Building from source

macOS has no prebuilt program: build it here (Windows and Linux can too).
You need Git and Rust (the current stable version).

- **Windows**: install [Git for Windows](https://git-scm.com/download/win)
  and run `rustup-init.exe` from [rustup.rs](https://rustup.rs). When it asks,
  let it install the Visual Studio C++ build tools. Use the commands below
  in PowerShell or the "Developer PowerShell".
- **Linux**: install Git, a C compiler, `pkg-config`, and the ALSA (sound),
  udev (gamepads) and xkbcommon / Wayland / X11 (the launcher's window)
  headers, then Rust from [rustup.rs](https://rustup.rs):
  - Debian, Ubuntu, Mint: `sudo apt install git build-essential pkg-config libasound2-dev libudev-dev libxkbcommon-dev libxkbcommon-x11-dev libwayland-dev libx11-xcb-dev libvulkan-dev libfontconfig-dev`
  - Fedora: `sudo dnf install git gcc pkgconf-pkg-config alsa-lib-devel systemd-devel libxkbcommon-x11-devel wayland-devel vulkan-loader-devel fontconfig-devel`
  - Arch: `sudo pacman -S git base-devel alsa-lib systemd-libs libxkbcommon-x11 wayland vulkan-icd-loader fontconfig`
  - then: `curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh`
- **macOS**: run `xcode-select --install`, then install Rust from
  [rustup.rs](https://rustup.rs).

```sh
git clone https://github.com/Toyz/piney_apples.git
cd piney_apples
cargo build --release
```

The first compile takes a while. The programs end up in `target/release/`
(`.exe` on Windows). `piney-apples` is the player's program described
above: copy it anywhere you can write and use it the same way. The
developers' programs are `piney-build` and `piney-game`:

```sh
# Linux and macOS
target/release/piney-build ~/isos/infection.iso ~/isos/mutation.iso
target/release/piney-game           # the four-part selector; --volume 1 (2, 3, 4) for one part

# Windows (PowerShell)
target\release\piney-build.exe "D:\isos\infection.iso" "D:\isos\mutation.iso"
target\release\piney-game.exe
```

`piney-build` tells the discs apart by their contents, checks every file
it reads, and keeps the game in the port's folder, which `piney-game`
finds by itself: `~/.local/share/piney/game` on Linux, `%APPDATA%\piney\game`
on Windows, `~/Library/Application Support/piney/game` on macOS
(`$PINEY_HOME` moves it). Given another disc later, it keeps the ones
already in. Saves go to `memcard/slot1` and the options to `settings.toml`
beside `game`. `piney-game --iso path/to/infection.iso` plays one image
without a build. After `git pull` and `cargo build --release`, a game that
says `no port data of this version ... run piney-build again` is remade by
`target/release/piney-build` with **no arguments**, from the discs already
in it. `piney-game` takes the settings' flags too, each for that run only
over `settings.toml` and never written back: `--fullscreen`, `--windowed`,
`--render-scale N`, `--hud-scale N`, `--draw-distance N`,
`--smooth-far-textures`, `--renderer modern`, `--sound modern`, `--no-vsync`, `--fps-cap N`, `--deflicker`, `--dvd [SPEED]` and `--voice en|jp` (`--help`
lists them, from the same table the Settings page reads).
`--import-card PATH` copies PCSX2's saves onto the card.

## The crates

| crate | what |
| --- | --- |
| `piney-data` | the disc: ISO 9660, the `DATA.BIN` gzip archive, CCSF scene files - textures, palettes, models, clumps, animation playback - and the engine's generators (towns' placement tables, dungeons, fields) |
| `piney-viewer` | every `DATA.BIN` scene textured, posed and playing, towns as their placement tables assemble them, generated dungeons and fields, with mouse, keyboard or a gamepad; `--shot` renders one to PNG without a window |
| `piney-input` | the pad as `ccPad::Read` reads it: held, pressed, released, repeat, the stick as a direction |
| `piney-controls` | the host's controls as the PS2 pad: the gamepads as one source (gilrs's pads, its own HID reading of Sony's, the report descriptor parsed, and its own XInput reading of Windows's Xbox-type pads, merged so one pad seen twice is one, through a guard that counts only movement from where a control rests), the keyboard through its bindings, the rumble |
| `piney-render` | what the game asks to be drawn: one frame as it hands it to the GS (primitives, model draws, run-time textures, blend and test state), the files it names, and the `Renderer` trait |
| `piney-glb` | models as `.glb` files, the binary glTF that Blender and others read and write: bones, meshes, materials and pictures both ways, for mods |
| `piney-render-classic` | the renderer that draws those frames as the GS does, on wgpu, in the game's 512 x 448 frame buffer |
| `piney-render-modern` | the renderer that keeps the meshes on the graphics card and runs VU1's programs there, for the same picture; not yet the default (`--renderer modern`) |
| `piney-game` | the game from power-on: the title with its movies and intro stream, New Game, the desktop with the game's own event scripts, the Root Towns, fields and dungeons, their cut scenes, voices and sound; modes on the game's own frame clock, pad or keyboard in, GS frames out |
| `piney-world` | The World: the Root Towns, fields and dungeons as their tasks run them, the camera, the characters, the party and its AI |
| `piney-battle` | the battle's rules: stats, hits, skills, items, conditions, the enemies' and members' AI, Data Drain |
| `piney-effect` | the effects: skills, spells, transfers, the particles |
| `piney-fieldui` | the field's menus and HUD |
| `piney-sound` | the game's sound up to the SPU2's registers: sound effects and the sequenced music through ports of the IOP's MIDI sequencer and hardware synthesizer, `BGM.BIN`'s streams and the voices, the `AudioBackend` trait; cpal output or headless WAV |
| `piney-sound-classic` | the backend that plays those registers as the SPU2 does, mixing at 48 kHz |
| `piney-sound-modern` | the SPU2's voices heard clearer: band-limited interpolation, volumes that slide, a limiter in place of clipping; not the default (`--sound modern`) |
| `piney-desktop` | the ALTIMIT desktop (`DESKTOP.PRG`) as a state machine: the opening, the main screen, the mailer, News, Accessory, Audio and Data (saving to a memory card), the event scripts' message windows and the START menu |
| `piney-demo` | the title screen (`DEMO.PRG`) as a state machine: the memory-card check, the logo movies and intro stream, the menu (New Game, Load, Option), and New Game's hand-off to the desktop |
| `piney-toppage` | THE WORLD's top page: the board, the news and the log in |
| `piney-mpeg` | the PSS movies: our own MPEG-2 decoder and the IPU's colour conversion, every picture within the rounding of ffmpeg's, and the movies' SPU2-format sound |
| `piney-event` | the event scripts: our own instruction set and its text form, the scripts and messages read from the disc and converted without loss, and the interpreter checked against the game's own code |
| `piney-achievements` | the port's own achievements: sets of them as data, asked after each thing that happens in play, and the player's list of those earned |
| `piney-rules` | the port's rules that may change play: hooks with plain views, actions back, each rule's state kept in a sidecar beside the save, in save states and the rewind; the twenty-one bundled ones |
| `piney-stream` | the in-engine cut scenes (`ccRequestLoadStream`): a stream's files read from `STREAM/*.BIN`, its scenes built and played frame by frame as the game's `InitScene` / `DecodeFrameSection` do them, pad in, draw list and PCM out |
| `piney-launcher` | `piney-apples`, the player's program: a GPUI window over the builder and the game, one portable executable that keeps everything beside itself |
| `piney-build` | one game from your discs: the disc images' files cut into chunks, each kept once and zstd-compressed, into a build `piney-game` finds by itself; the port's data generated from the discs into it |
| `piney-gen` | the table generator: each volume's engine tables read out of its executable through Infection's DWARF types, into the build; the carry that finds Infection's globals in the later volumes; and the symbol transfer that names the stripped executables |
| `piney-derive` | `#[derive(Load, Store)]` for the tables' types: the build's files read by the game and written by the generator in one field order |
| `piney-eemu` | the EE interpreter the checks run the game's own code in |
| `piney-codex` | the player's reference: a volume's tables as typed items, keywords, enemies, skills and trades, for the launcher's Database and the console |
| `piney-events` | what happens in play, told to whoever listens: the journal, the achievements |
| `piney-mods` | mods: their folders, scripts in Lua and Rhai, tables, textures, models and sounds |

## Running and checking

```
cargo run --release -p piney-viewer -- town01
cargo run --release -p piney-viewer -- --dungeon 1234,0,5
cargo run --release -p piney-viewer -- --field 777,2
cargo run --release -p piney-game -- --mode story:11      # the game at story event 11
cargo run --release -p piney-sound-classic --example render -- desktop 50 out.wav
cargo run --release -p piney-stream --example stream_shot -- --stream 2 --frame 600 --out stream.png
cargo test --workspace      # the checks; the disc tests need the images under work/
```

For the checks and the tools, put your disc images in `originals/`
and extract them under `work/` (both are ignored by git), then make their
tables with `cargo run --release -p piney-gen -- gen`: of the discs that are
there, all eight or fewer. After a `git pull` that changes the tables the
checks say so, and the same command makes them again.
[docs/](../README.md) is the reference: what the formats are and how the
engine works, with an honesty status on every page.
[WORKLOG.md](../../WORKLOG.md) is how each piece was worked out.

The worklog is kept with [cairns](https://github.com/Toyz/cairns), which
numbers the entries under `worklog/` and writes `WORKLOG.md`. You need it
only to write or check entries, not to build or play:

```sh
curl -fsSL https://raw.githubusercontent.com/Toyz/cairns/main/install.sh | sh
# or: brew install cairns
# or: cargo install --git https://github.com/Toyz/cairns cairns
cairns new "A short title" --area world --body - < entry.md
cairns check
```

## What runs

- **What runs** is the engine rewritten in Rust, part by part: the game
  loop and its tasks, the event-script interpreter, the battle rules and the
  AI, the Chaos Gate's area-word generator, the fields, dungeons and Root
  Towns, the menus, the ALTIMIT desktop, the in-engine cut scenes, the
  sound driver and synthesizer, and the movie decoder. The picture is drawn
  with wgpu from the port's own draw lists, and the sound is mixed by the
  port.
- **What it reads** is your discs, once. `piney-build` reads them into a
  build and generates the tables the engine needs from the discs' own
  executables. During play nothing from the PlayStation 2 runs, and no BIOS
  is needed.
