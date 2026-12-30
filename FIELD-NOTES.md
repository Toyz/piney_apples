# Piney Deck field notes

At this stage, PlayPaced was preferred and PlaySnow was an opt-in visual test. See the [progress timeline](deck/TIMELINE.md) for the later decisions. The [Play30 shortcut](deck/Play30.sh) remains available on this branch.

## December 23, 2026 • Steam Deck at 3×

The tester started at the Mac Anu portal, turned on the bridge, continued to the three NPCs, then held each camera direction for at least two seconds. They returned to the portal, entered a random field and tried combat. They preferred Paced over Play30 and Camera, with some remaining texture judder and a small camera hitch.

The two sessions differed in length and scene content. This comparison describes the observed runs. Each row excludes two seconds of warmup.

| Measurement | TryPaced | TryCamera |
|---|---:|---:|
| Time after warmup | 151.97 s | 92.90 s |
| Median app finish gap, original to intermediate | 16.66 ms | 22.08 ms |
| Median app finish gap, intermediate to original | 16.70 ms | 11.30 ms |
| Missed scheduled slots | 23 (0.25%) | 12 (0.22%) |
| Median GPU canvas duration | 7.85 ms | 9.02 ms |
| 95th percentile GPU canvas duration | 10.61 ms | 10.91 ms |
| Timed GPU canvas draws above 16.68 ms | 0 of 8,009 | 0 of 5,308 |

The app finished consecutive poses more evenly with pacing. Both trials still simulated fields near 30 updates per second. These numbers do not measure the panel or count unique displayed frames. GPU timestamps exclude prior uploads and final presentation.

## Pinned • Snow and other effects

The field clock drives snow. There is no separate snow thread to speed up.

- `crates/piney-world/src/field/def.rs` schedules the start and draw hooks. Field types 5 and 6 declare four snow sprites each, with 100 light or 200 heavy flakes.
- `crates/piney-world/src/systems/snow.rs` owns `Snow::fall`, `Flake::step` and `Flake::draw`. The initial ten falls seed the layer. The normal draw hook moves the flakes once per field tick. It also handles embers on another field type.
- `crates/piney-game/src/host/fx/sprites.rs` converts those requests to depth-sorted sprite packets. The original 3D pose matcher skips these primitives.
- The optional `--deck-snow` path in `crates/piney-game/src/deck/snow.rs` tracks only the eight snow names on the normal effects layer. It keeps invisible entries in flake order and uses exact command checks after sorting. Only the temporary in-between frame gets midpoint coordinates. It skips uncertain matches, wraps, large jumps and scene discontinuities. It leaves simulation state and random draws alone.
- Check `snow_interpolated` in the Snow run’s `redraw.csv`. A zero means no successful flake midpoint on that redraw. Confirm visually on the Deck. Leave rain, embers, smoke, particles and shadows at native cadence until individually verified.

## Pinned • Remaining frame work

- Recheck the camera sweep with the same saved area. Investigate texture coordinate animation and depth-sorted translucent edges separately. Current evidence does not isolate the cause.
- The 23 missed Paced slots cluster near 66 s (10), 147 s (11) and 153 s (2). The two longest host draws lasted about 167 and 148 ms while the respective canvas GPU draws took roughly 4.1 and 8.6 ms. Instrument scene changes, loading and simulation before changing clocks. The timestamps alone cannot identify specific gameplay events.

## Pinned • After frame pacing

1. **True 16:10 on the Deck.** Fullscreen is already requested. The presenter in `crates/piney-render/src/present.rs` uses a 4:3 viewport, leaving roughly 107 pixels per side at 1280 × 800. A simple fill would widen everything by 20%. Center cropping would remove 80 pixels at the top and bottom of a scaled 1280 × 960 image. Prefer a wider world projection with the existing vertical field of view. Inspect `VIEW_SCREEN` in `crates/piney-world/src/camera/mod.rs`, scene culling, clipping, reflections, shadows and effect coordinates together.
2. **HUD and text.** Preserve the original safe area and test dialogue, menus, maps, portraits and cutscenes before making widescreen the default.
3. **Launcher and settings.** Expose refresh target, render scale, aspect ratio, weather smoothing and controller mapping after the core choices settle. Keep a quick way back to 4:3 and Play30.

These display and menu items are deferred. This branch keeps 4:3.
