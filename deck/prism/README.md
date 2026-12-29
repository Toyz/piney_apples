# Prism 1 • December 29, 2026

[Quick start](START-HERE.txt) · [Linux build](https://github.com/MisterCletus/piney_apples/tree/prism-1-linux) · [Roadmap](https://github.com/MisterCletus/piney_apples/blob/deck/deck/TIMELINE.md)

Prism targets an evenly paced 59.94 Hz presentation of US Infection on the Steam Deck. The world still advances at its original rate. A second image uses matched scene data between game steps. Combat timing, pickup awards, dialogue duration and save formats remain under the game's control.

Both shortcuts include Toyz main through [b65cc60](https://github.com/Toyz/piney_apples/commit/b65cc6098152218892c460141d2e5f8ae0ce1e2c), 35 commits beyond the Journal base. Those updates include mod support for custom areas, equipment and animation, developer camera tools and movie decoding changes. Upstream's free camera takes priority over Deck camera recovery. Both launchers keep the existing renderer, 3× default scale, original model detail, 1 GiB extra texture budget, camera guards, snow, shadows, dungeon glow, dust, status and portal handling.

## What changes in PlayPrism

| Area | Change | What to look for |
|---|---|---|
| Speech bubbles | Move the seven window pieces and every glyph together on the intermediate picture. Match the same slot, speaker, message lifetime, width and overlap adjustment. Skip partial boxes, missing labels and abrupt jumps. | Circle the trio, then hold still for 12 seconds. Watch for jitter, detached text or a box flying between speakers. |
| Canal | The third water layer samples the scene on a 512×512 grid instead of 128×128. Its camera-dependent texture coordinates step halfway when the mesh, texture and vertex indices agree. Large projection jumps fall back. | Watch the stone edge on the same stretch of canal while still, walking and turning. The two existing scrolling layers remain active. |
| Pickups | Follow generator row 94 with matching particle and generator serials. Interpolate position and opacity on compatible surviving sprites. Preserve spawn timing and texture cells. | Try a Bear Cat Egg or another Grunty food and a chest. This effect is shared. A row 94 count alone cannot identify an item. |
| Field light diagnostics | Count ambient sprite requests, lens flares and sparks. Compare pattern and transparency for unique sources at stable positions. | Mark a flicker while still, then repeat while rotating. These counters cover a subset of effects. Outdoor lighting remains under investigation. |

Use `bash PlayControl.sh Wide` to compare Journal visuals with the same new main branch, journal controls and instrumentation. Water switches on PlayPrism isolate resolution (`FineOnly`), timing (`TimeOnly`) or neither (`StockWater`). Both are on by default. The water experiment is specific to Mac Anu's wat1. Texture coordinates are still quantized. A high sampling resolution cannot guarantee a clean geometry edge.

## Controls and data

Start + Select opens or closes the journal. Press together, then release both. Individual presses are buffered for up to two input samples so a near-simultaneous chord can be recognized. A Steam Input chord that sends Escape can intercept it. L3 + D-pad Up and F4 remain available. History holds 512 dialogue and bubble events in memory and clears on exit. It stays available with NoLog.

First Play launch copies slot 1 and settings once from the first available prior profile in descending kit order, starting with Journal. The working profile is under `~/.local/share/piney-deck-clock/prism-profile` or the equivalent XDG data root. Both shortcuts save there. First launch may take several minutes to prepare a separate cache. If discovery fails, set PINEY_GAME_DIR to your own folder containing infection.disc and chunks.pak.

## How close is 60 FPS?

The reference below is the complete December 29 **Journal Wide** run at 3×. It establishes a baseline for Prism. Measurements use normal-speed field redraws after the first two seconds, including repeats. Field here covers active town, outdoor and dungeon play. The statistics exclude menus, journal reading, setup and fast-forward.

| Measure | Journal result |
|---|---|
| App submissions | 24,569 with zero missed slots, including 85 repeats |
| Longest app finish interval | 17.879 ms, zero intervals over 20 ms |
| Intermediate images on single-step updates outside speed changes | 12,207 of 12,260 (99.57%) |
| Turning updates with an intermediate image | 3,090 of 3,091 |
| GPU canvas work above 16.683 ms | 0 of 24,484 timed field draws |
| Missed slots across the whole trace | 103 during setup, 2 during departure |

### Where the 85 repeats came up

The preceding decision was a new scene for 31 repeats, journal for 21, fast-forward for 11, previous-frame feedback for 21 and a low model match for one. This describes adjacent trace rows. It does not establish what the display showed.

The 21 feedback repeats occurred in three groups of seven starting around 5:58, 6:03 and 6:28. When either frame samples the previous picture, the current safety check skips the midpoint to keep the input to the next effect intact. These groups are worth investigating next. Tag the source texture reads before changing the guard. The trace cannot identify the exact spell, pickup or effect.

The launcher now reports those field measures after each traced run. App submissions and GPU canvas timing cannot tell us which pictures the compositor showed. Before calling gameplay a stable 60 FPS, repeat the route with combat and heavy effects in both views, check the Deck frame-time graph at 60 Hz and compare the worst turns with Control. Look for repeated frames, tearing, visual distortion and input or audio regressions. Check transitions separately. Authored pose changes, menu motion and movie frames may still follow their original rates.

## Diagnostics

Capture covers up to 15 minutes from field entry. Double-tap fast-forward just after an issue. Quit normally. When zip and unzip are available the launcher verifies an archive containing this run's results only. Otherwise the CSVs and summary stay in results. No journal dialogue, private logs or save data are added to this archive. NoLog skips performance capture and packaging.

Read summary.txt first. In effects.csv, seen counts candidates, paired counts accepted identities and changed counts actual modifications to intermediate images. chat_slots_moved measures game-side layout changes, distinct from bubble_changed. The ambient counters describe requests before culling. focus.csv totals the three seconds before each marker. The raw redraw.csv preserves all contexts.
