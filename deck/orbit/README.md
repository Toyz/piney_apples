# Orbit 1 · Steam Deck test

[How to play and mark a hitch](START-HERE.txt) · [Progress and roadmap](../TIMELINE.md) · [Previous camera experiment](../stride/RETURN.md)

**December 25, 2026.** Built against [Toyz 72ece41](https://github.com/Toyz/piney_apples/commit/72ece41756b262c76f2daa8b50725c68ab6a32f6). US Infection, Linux x86-64. Supply your own game data. The two launchers use the same binary, card, 3× default and display clock. Orbit is a candidate awaiting Deck testing.

| Feature | PlayControl | PlayOrbit |
|---|---|---|
| Return camera recovery outdoors and in dungeons | On | On |
| Town collision recovery | Original | Ease outward only after contact clears |
| Dungeon glow packets | Measure | Measure and interpolate eligible packets |
| Stride, Pivot, snow, shadow reconstruction, 1 GiB extra texture cache limit | On | On |
| Tracing | 15 min or NoLog | 15 min or NoLog |
| Framing | 4:3 or Wide | 4:3 or Wide |

The two experiments affect different areas. Compare the same town corner and the same dungeon light. **Wide** selects upstream's wider view and anchored HUD at the current window aspect ratio. The Deck camera, snow, glow and shadow captures account for the extra horizontal pixels. Compare 4:3 first to keep the visible scene consistent.

## Why this test

The two December 25 Return runs covered different routes. At 3×, the GPU canvas median was 8.17 ms and 53 of 18,118 measured draws took over 16.68 ms. At 2× the median was 4.77 ms with zero over budget out of 16,627. Both had zero missed application slots after warmup during normal-speed gameplay. Display scanout was not measured. The tester preferred the sharpness and color at 3×.

In the 3× town run, all 53 long draws clustered in ten bursts with camera contact, a radius of 319–330 units (rounded), and a stationary player. The nearest displayed NPC was 120 units away. For the 2× stationary close-ups, the nearest NPC was 245 units away. The scenes differ enough to leave NPC cost, geometry and overdraw open. At 61.044 s in the 2× run the camera released from 47.95 to 1,950 units while the GPU took 5.15 ms. That particular snap can occur with substantial rendering headroom.

The earlier Return mode adjusted four steps during two outdoor releases in the 3× run. It never altered town views. The tester found Return smoother in town too, so we should check that impression against the new control.

## What changes on screen

- **Town.** [Camera probe and recovery](../../crates/piney-world/src/deck_probe.rs) keep both line and sphere contacts. During contact the normal camera wins. After a large release, the displayed distance can grow by 320 units per eligible game step. At the 47.95-unit example the first adjusted distance would be 367.95. A new contact, manual zoom, fast-forward, scene change, invalid view or large change of target or direction cancels the adjustment. Only the render matrices change. Camera collision and simulation timing retain the original logic.
- **Dungeon.** The two long spins recorded four room lights. The first measured light advanced through an 18-step cycle at about 30 steps/s, roughly 0.60 seconds per cycle. [Glow matching](../../crates/piney-game/src/deck/glow.rs) uses effect name, file and world position before sorting. It requires one matching current packet, compatible texture and blend, bounded motion and a continuous dungeon scene. Only the extra picture gets midpoint position, depth and alpha. Texture frames, random phases, the underlying omni light on geometry and gameplay effects retain the authored pattern. Look for a glow sliding off its source or a mismatch between the lamp and the wall.
- **Safety.** Control keeps the original glow packets. Both skip ambiguous or missing matches. The optional effect must still work with the logger disabled or expired. Neither mode increases draw distance or advances gameplay twice.

## Reading the measurements

The first 119 redraw columns retain Return's order. Columns 120–137 cover chosen camera distance, contact release, target travel, view-axis agreement, collision polygon indices, sphere displacement, smoke requests, NPC and balloon movement, and glow counts. No speech, actor names or speaker handles are written. Polygon indices are local to a collision model. They cannot identify an NPC by themselves.

The new movement.csv joins each timed 1× gameplay draw to the latest game step. Its step values repeat on the following display row. For step totals use the summary, or filter redraw.csv to one game step at 1×. Marker times are approximate. Continuous fast-forward can appear as a single press. The summary splits town GPU work at 340 units for comparison with Return. This is an analysis cutoff only.

The camera logger tracks aggregate motion in the first 32 displayed NPC list slots with plausible movement under or equal to 100 units. Slot turnover can affect counts. Active chat slots can be offscreen, and overlap correction can move the box. A smoke request does not prove a visible puff. Glow counts describe matched draw packets, not individual room lights. A zero applied count means the trial did not demonstrate that effect.

The logger reserves space for at most 60,000 redraws and 15 minutes. GPU timestamps and frame data flush at normal exit to avoid a large mid-session pause. The device sampler writes load.csv as it runs. A forced quit can lose the trace. NoLog skips these recorders and CSV postprocessing. The clock, collision handling and effect sampling needed for gameplay remain active.

## Build from the fork

From the repository root with normal upstream Linux build dependencies and stable Rust installed, run

```sh
export LIBWEBP_SYS_STATIC=1
cargo build --release --locked -p piney-game --bin piney-game -p piney-build --bin piney-build
install -m 755 target/release/piney-game target/release/piney-build deck/stride/lib/
bash deck/orbit/PlayOrbit.sh
```

The repository wrappers use the shared launcher in deck/stride. The standalone kit bundles that launcher under lib. Its source directory includes the engine patch against Toyz and instructions for reproducing the build. Existing saves remain in earlier profiles. The new profile defaults to ~/.local/share/piney-deck-clock/orbit-profile, honoring XDG_DATA_HOME. The first run can read a packed Infection source from the old cache. Set PINEY_GAME_DIR to the directory containing infection.disc and chunks.pak to choose a specific rebuild source.
