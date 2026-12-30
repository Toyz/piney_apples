# Beacon 1 • Steam Deck

[Start here](START-HERE.txt) · [Linux test kit](https://github.com/MisterCletus/piney_apples/tree/beacon-1-linux) · [Source and roadmap](https://github.com/MisterCletus/piney_apples/blob/deck/deck/TIMELINE.md)

This build includes Toyz main through `2d55a4982fd8753905597b76041494d5a7dec12f`. The player supplies the US Infection data and an earlier Deck test card. No disc content, saves or trace data ship with the kit.

## Why these changes

Both Ember traces used Wide at 3×. Across 28,874 normal gameplay submissions after warmup, the app reported zero missed slots. This measures scheduling at the application, not what Gamescope delivered. Motion can still visibly step within a well-paced scene.

| Ember observation | FineShadows | Original shadow size |
| --- | ---: | ---: |
| Normal gameplay submissions | 13,695 | 15,179 |
| Intermediate poses / opportunities | 6,789 / 6,807 | 7,529 / 7,550 |
| Matched overhead groups / observed | 1,702 / 1,750 | 2,099 / 2,119 |
| Overhead groups actually moved | 0 | 0 |
| Bubble layout samples | 783 | 1,661 |
| GPU p95, ms | 9.90 | 9.42 |

The routes and combat loads differed, so the GPU times do not measure the cost of supersampling. The tester preferred the pairing and detail on fallen characters and reported smoother smoke. Keep owner matching, smoke and mist, use 2× shadows, and restore Prism's combination of 512×512 canal sampling and intermediate reflection coordinates.

**Combat.** Ember's overhead sampler was observing only. Beacon draws an intermediate pose for uniquely matched primary reticles, Attack, enemy HP anchors, Protect and break marks. It moves the four corners with the centre and samples compatible pulses and fades. The bar keeps actual HP. A target switch, incompatible group, large jump or ambiguous match can still step. Damage, input, target selection, message lifetime and animation events retain the original game ticks. Other combat sprites and ordinary menu highlights are outside this pass.

**Chaos Gate.** The second run's 3:19–4:10 menu interval included 1,522 menu decisions, 1,523 repeats and 15 fast decisions. Both gate markers land here. On stable town gate pages only, sample reciprocally matched chgate models, including compatible node transforms, UV motion and fades. Keep the current UI and skip page transitions. Separate ring sprites or a different mesh can still step. Compare two ring bursts with NoGate if needed.

**Field.** The 4:40–4:43 cluster coincided with frequent sun flare requests and no tracked dungeon glows. That cannot identify the fixture. Beacon samples compatible flare sprites and small texture-coordinate and opacity changes on matched field models. Preserve large resets, culling, texture swaps and spawn times. The terrain path uses the main scaled picture. At 1280×800 Wide the normal 512×448 picture gains 51 columns on either side, yielding 614×448 before 3× scaling, or 1842×1344 internally. Original textures can be far smaller. The default tile fade runs from 6700 to 7200 world units with a separate distant cutoff. Props have other rules. No extra detail or draw distance was added.

**Speech.** There were 2,444 layout samples across both runs. These can include the same line many times. Before the first run's 50.3 s marker, three seconds contained 78 live slot samples and zero layouts. Offscreen characters can count. The motion code operates after layout and never creates or closes a conversation. Now count expiry, removal from the list, missing projected positions, layout, complete windows and labels separately. Use StockBubbles on the same route to check a possible visual regression. No dialogue content goes in these counters.

## Options

Use `bash PlayBeacon.sh Wide`. The enhanced and Control launches default to 3× rendering, a 60 Hz presentation target, the 1 GiB texture budget, the journal and 15 minutes of tracing. Control disables the three new motion experiments together. Append one or more switches to either launcher.

| Option | Effect |
| --- | --- |
| Shadows1x, Shadows2x, Shadows3x, Shadows4x | GPU shadow coverage scale per axis for buffers up to 256×256. At 256×256 the choices yield 256, 512, 768 or 1024 pixels per side. 2× is the enhanced default. FineShadows aliases 2×. Cost grows with area. |
| NoHUD, NoGate, NoFieldFX | Disable each new motion experiment independently. HUD stays visible. |
| StockBubbles | Keep original speech motion. Leave pickup and water changes enabled. |
| FineOnly, TimeOnly, StockWater | Use just the higher canal resolution, just reflection timing, or neither Prism addition. |
| OwnersOnly, SmokeOnly | Turn off Ember smoke or owner matching, respectively. |
| 1, 2, 3 | Set main render scale independently of shadows. |
| NoLog | Skip performance recording and the results ZIP. |

`bash PlayVanilla.sh` starts the same fork with the modern renderer, fullscreen and the shared Beacon profile, without Deck feature flags, cache overrides or performance capture. It still uses the selected render scale. This is a comparison preset. A persistent in-game selector is on the roadmap. Direct binary users may set PINEY_SHADOW_SCALE to 1–4 before launch. The binary defaults to native coverage unless overridden.

The ZIP contains summaries and counters. beacon.csv isolates single-step normal-speed field and menu samples. Compare seen, paired and changed within a category. A stationary match may need no change. Use redraw.csv for repeats, discontinuities and fast-forward. Compare the seconds before a marker and include a short description of what you saw.
