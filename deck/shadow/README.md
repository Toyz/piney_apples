# Shadow test for Steam Deck

[Progress timeline](../TIMELINE.md) · [Pivot results](PIVOT.md) · [Development principles](../../PHILOSOPHY.md)

**Status on December 24, 2026** — built and checked locally. The first Steam Deck playtest of Shadow is pending. Start with **PlayShadow**. One short run is useful.

## Choose a run

| Launcher | Shadow timing | Extra animated-model matching | Purpose |
|---|:---:|:---:|---|
| `PlayShadow.sh` | On | On | First test |
| `PlayPivot.sh` | Off | Off | Compare with the previous behavior on this same build |
| `PlayShadowOnly.sh` | On | Off | Isolate shadow changes |
| `PlayModels.sh` | Off | On | Isolate character matching |

All four use Pivot, the Clock scheduler, supported snow, Modern rendering, original district detail, 3× scale by default and the same 1 GiB extra runtime texture limit. The cache grows on demand. The game still controls simulation, animation events and combat timing.

## Run from a checkout

If you have the prebuilt test kit, open its extracted folder and run `bash PlayShadow.sh` instead. This branch contains source and scripts. Use your own US Infection data. For a fresh Linux checkout, install the [upstream build prerequisites](../../README.md#building-from-source) and run the following commands.

```sh
git clone --branch deck https://github.com/MisterCletus/piney_apples.git
cd piney_apples
cargo build --release --locked -p piney-game --bin piney-game -p piney-build --bin piney-build
install -m 755 target/release/piney-game target/release/piney-build deck/shadow/lib/
bash deck/shadow/Check.sh
bash deck/shadow/PlayShadow.sh
```

The scripts reuse Clock's v37 data if present. Otherwise put `piney-apples-data/game` beside the repository or set `PINEY_GAME_DIR` to the folder containing `infection.disc` and `chunks.pak`. An older installation may need extra space and a few minutes to build a separate v37 copy.

On first Play, the launcher copies slot 1 and available settings from the first existing card in this order — Pivot, Cache, Clock, Preview. All four launchers reuse the same **Shadow copy** at `~/.local/share/piney-deck-clock/shadow-profile/memcard/slot1/`. A custom `XDG_DATA_HOME` replaces `~/.local/share`. Progress stays separate from earlier profiles. For a no-card Mac Anu trial use `bash deck/shadow/TryShadow.sh` or `bash deck/shadow/TryPivot.sh`. Try disables events and the R3 shortcut.

## What to watch

1. Load the same save at 60 Hz. Turn on the Mac Anu bridge and walk past the three NPCs. Look at the feet, the shadows and the roofline as you turn toward the bridge and back. Try a few seconds with the camera still.
2. **See a hitch? Double-tap fast-forward.** Release between taps, aim for about one second or less between presses and check that play has returned to normal speed. This still speeds up the game. Use it where safe. A single press is also recorded.
3. Quit normally after the route or an optional field battle. Logging lasts up to six minutes or 30,000 redraws from the first playable area. Menus and idle time count. Wait for the summary and share only the `results/` folder if requested. Keep `private/`, game data, saves and binaries out of Git.

## How to read the results

- **markers.csv** pairs presses up to 1.2 seconds apart. A normal on/off toggle can also look like a double tap. The summary covers normal-speed field rows before the first press.
- **before-taps.csv** copies up to five seconds of preceding redraws with relative timestamps. Nearby markers can overlap. Both files have only headers if there were no presses.
- **redraw.csv** keeps the first 72 Pivot columns. Columns 73–74 log fast-forward presses and mode. Columns 75–78 track animated draws recovered, missing, nonmutual or invalid. Columns 79–86 report paired casts, rebuilt casts, unchanged casts, missing or duplicate matches, rejected setups, changed passes, unpaired passes and shadow processing microseconds.
- **summary.txt**, **timeline.csv**, **camera.csv** and **load.csv** cover aggregate costs, per-second intervals, failed initial camera matches and resource samples. Judge shadow cost alongside missed slots and finish gaps. Shadow processing is included in interpolation time. Capturing the source geometry is included in step time.

## Implementation and checks

[Shadow sampling](../../crates/piney-desktop/src/draw/shadow/sample.rs) keeps temporary copies of caster transforms before clipping. It pairs unique meshes, checks projection and motion, then rebuilds the volume at the midpoint using a private copy of the rendering state. Mismatched or ambiguous casters retain their current pose. Shadow resolution stays unchanged. Watch for detachment, flicker or stretching.

[Animated-model recovery](../../crates/piney-game/src/deck/pose.rs) retries a failed screen-space match for a unique compatible skinned draw. In world coordinates, the roots must stay within 64 units and the first bones within 96. Existing matrix checks still apply. Counts refer to draw commands, not distinct NPCs. [Frame logging](../../crates/piney-game/src/town_bench/live.rs) compares the geometry submitted to the renderer. A successful match does not guarantee smooth physical display output.

The [published Rust source](https://github.com/MisterCletus/piney_apples/commit/5d796150b54f8ee2c73af61dfdba8e584ba7d47c) incorporates [Toyz main at 6575fb0](https://github.com/Toyz/piney_apples/commit/6575fb03186e76bb4ec260c1283c7fd48fa7ec85). The local archive reports `278ca82`. Its bundled patch also removes an unnecessary clone in a unit test. The release code is identical.

Local checks passed for 466 game tests and 68 desktop tests. The game suite skipped 167 ignored tests. The synthetic Vulkan check used software rendering. A moving-box fixture verifies the rebuilt shadow against an independently rendered halfway position. These checks cannot establish Deck performance.

```sh
cargo test --release --locked -p piney-game -p piney-desktop --lib
cargo clippy --release --locked -p piney-game -p piney-desktop --lib --bins --tests --no-deps -- -D warnings
python3 deck/cache/analyze.py deck/shadow/results/*/redraw.csv
```
