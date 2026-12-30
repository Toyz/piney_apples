# Steam Deck camera, shadow and cache experiment

**Historical results.** [Timeline](../TIMELINE.md) · [Pivot follow-up](../shadow/PIVOT.md) · [Current Shadow test](../shadow/README.md)

On US .hack//Infection, the app kept its normal field schedule during all three runs. Some camera turns still jumped. **All 24 low-match decisions were followed by a repeated picture.** Every one happened when the measured camera position moved more than 350 game units in one game update.

Start with [Scenery::new and midpoint_with_snow](../../crates/piney-game/src/deck/pose.rs) and [the redraw trace](../../crates/piney-game/src/town_bench/live.rs). The [tested source](https://github.com/MisterCletus/piney_apples/commit/17c4a862b15d7f3727418aef1e91f6ec3864ec81) uses [Toyz b69ceaf](https://github.com/Toyz/piney_apples/commit/b69ceaf771c37640acfbe435c46be7fb73120b21). The local binary reported f090c87. Both revisions have the same Rust sources.

## Observations from three Steam Deck recordings

The player walked through Mac Anu, turned toward the bridge near the group of three NPCs, visited the field and fought enemies. The routes and idle intervals differed. The recordings contain no actor IDs, brightness readings, display captures or area names. The table covers normal speed in gameplay areas after a two-second warmup. The trace calls this context “field” in towns and dungeons too.

| Measurement | Baseline A | Baseline B | Cache |
|---|---:|---:|---:|
| Entire recording, seconds | 360 | 360 | 217 |
| Normal field redraws | 18,015 | 20,635 | 11,972 |
| Missed scheduled slots on these rows | 0 | 0 | 0 |
| App finish gap, 99th percentile | 16.81 ms | 16.84 ms | 16.83 ms |
| GPU canvas time, 95th percentile | 10.64 ms | 10.13 ms | 10.21 ms |
| Pairs evaluated for midpoint or low match | 8,993 | 10,313 | 5,948 |
| Pairs above 350 units of camera travel | 26 | 13 | 14 |
| Rejected for low match | 16 | 2 | 6 |
| Shadow pairs with camera motion | 4,486 | 2,107 | 2,630 |

The API timestamps measure app submissions. They cannot establish tearing, scanout timing or what Gamescope displayed. GPU canvas measurements exclude some transfers and final presentation. These runs do not isolate the effect of the cache on perceived smoothness.

### Camera and nearby characters

Above 350 units of travel or about 11.5 degrees of rotation, the code skips world-space matching of static scenery. A fallback compares projected model positions in both directions. When fewer than half of model draws match, the app shows the latest original immediately, then repeats it on the next slot. The camera guard alone does not force a repeat. Of 53 pairs over 350, 29 still succeeded. Of 25,201 evaluated pairs at or below 350, none failed for low match. Only two of the 24 failures exceeded the rotation limit. Camera distances in the CSV are rounded.

Baseline B gives a useful reproduction at 52.20 and 58.98 seconds. All four draws with node matrices matched both times, yet only 23 and 22 of 50 total draws matched. A character can appear to stutter when the entire midpoint is lost.

**Correction, December 24.** The older logger paired X with height (Z). Disregard the earlier 63-unit NPC proximity estimate and horizontal player travel in Cache recordings. Pivot switched both measurements to X/Y. The updated analyzer ignores those old ground readings. Counting only camera translation or rotation independently reproduces all 9,223 moving shadow pairs.

**Follow-up.** [Pivot and Strict](../shadow/PIVOT.md) tested the wider travel allowance. The current [Shadow comparison](../shadow/README.md) retains Pivot in every mode.

### Shadows, lights and world labels

Across 25,186 adjacent midpoint and exact draws with comparable shadow packets, the exact draw reused the same shadow geometry and settings every time. This held for all 9,223 pairs with measurable camera travel or camera turn. The geometry typically updates at about 30 Hz while models can move at about 60 Hz. Depth tests can still change individual pixels. The comparison covers all shadow packets together, so it cannot identify a flying enemy.

[RoomLights::step](../../crates/piney-world/src/systems/room_lights.rs) ties room light intensity to a glow pattern. Draw advances the pattern and Again holds it. In the Cache build, the [midpoint path](../../crates/piney-game/src/deck/pose.rs) adjusts model transforms and [selected snow](../../crates/piney-game/src/deck/snow.rs). It leaves light intensity, shadow packets, ordinary sprite effects and [chat balloon UI](../../crates/piney-fieldui/src/disp.rs) at their latest game values. Those layers can move in visible steps against a smooth camera. A 30 Hz update rate does not imply 30 complete flickers per second. Both baseline runs ended their capture at six minutes. A later inspection of the dungeon may fall outside that window.

A useful follow-up would track room light intensity and glow phase together, then test render-only interpolation of matched lights and speaker anchors. Retain the authored flicker, text, frame sequence, animation timing and combat logic. The [Shadow trial](../shadow/README.md) now matches casters before clipping. Clipped triangles can change order and count.

### Memory and area entry

The following figures cover the entire recordings. The extra reserve in Cache peaked at **7 MiB charged** against 1,024 MiB. It made 19 restores, avoided 1,409,024 bytes of RGBA uploads and evicted zero entries for budget pressure. Twenty-one of the 24 low-match draws across all runs created no file or runtime texture. Only four restores occurred on midpoint rows with measured rotation. Retaining more expired uploads would have had no further effect on these traces.

Linux reported no increase in process storage read_bytes during sampled play. That counter excludes cached reads, memory copies and decompression. The largest gap was 219.60 ms during setup, with 213.46 ms inside the game step. Across all contexts, 15 of 20 gaps over 33 ms were setup, four were menus and one was leaving an area. First use can still cost time. At 7.39 s in Cache the renderer created three file textures during a 21.14 ms gap.

The [game](../../crates/piney-game/src/lib.rs) reads DATA.BIN into a shared [archive](../../crates/piney-data/src/archive.rs). Members are compressed. [World entry](../../crates/piney-world/src/world.rs) already prepares area data and registered enemy appearances. [Dungeons](../../crates/piney-world/src/dungeon/mod.rs) share room assets and instantiate room-specific systems. The [renderer](../../crates/piney-render/src/assets.rs) decodes and retains files on demand and already has a background warmup path for stream overlays. The [extra reserve](../../crates/piney-render/src/canvas/textures.rs) only holds expired runtime textures.

Profile archive inflation, scene parsing, NPC construction, first mesh upload and pipeline creation separately before adding memory. For a small trial, warm one area's known immutable resources during loading and measure entry time, first turn, second turn and peak resident memory. Keep scripts, RNG, spawns, combat and light updates in game order. Cancel stale work on area changes. Decompressed vertices, RGBA textures, GPU copies and transient buffers can exceed compressed disc size.

## Reproduce locally

Build with the [upstream Linux prerequisites](../../README.md) from the repository root. Use your own US Infection data. The scripts check Clock's existing v37 data first, then a sibling piney-apples-data/game directory or PINEY_GAME_DIR. Older data may trigger a separate v37 build. The scripts store working data under the user's XDG data directory in piney-deck-clock.

```sh
cargo build --release --locked -p piney-game --bin piney-game -p piney-build --bin piney-build
install -m 755 target/release/piney-game target/release/piney-build deck/cache/lib/
bash deck/cache/Check.sh
bash deck/cache/TryBaseline.sh
bash deck/cache/TryCache.sh
```

Quit between runs. The Try launchers use Mac Anu without a save or story events. For a field test, use PlayBaseline.sh and PlayCache.sh. On first Play, these scripts copy the previous Clock slot 1 and settings into a shared cache-profile, falling back to the Preview slot if needed. Both Play launchers reuse this working profile on subsequent runs. If neither source exists, use Try. The original cards are left alone.

Both use the Modern renderer, original model detail, 3× scale, FIFO, paced 59.94 Hz presentation, camera arcs and snow interpolation. Only PINEY_DECK_CACHE_MIB changes, from 0 to 1024. Repeat the same camera sweep twice within each run, plus a menu revisit after 15 seconds. Reverse run order on a second comparison. Exit normally. Play captures up to six minutes from the first eligible area, including menu and idle time.

```sh
python3 deck/cache/analyze.py deck/cache/results/*/redraw.csv
cargo test --release --locked -p piney-game -p piney-render --features piney-render/gpu --lib
cargo test --release --locked -p piney-render --features gpu restore_real_upload_after_expiry -- --ignored
```

The final test needs a graphics adapter or software Vulkan. The [offline analyzer](analyze.py) prints aggregate counts. Each run also writes a per-second timeline, frame trace, load samples and a summary. The load samples and texture peaks cover the process and device differently. Do not add them together. Keep private logs, local paths, memory cards, game files and generated binaries out of Git.
