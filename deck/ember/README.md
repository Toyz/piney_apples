# Ember 1 · Steam Deck field test

[Start here](START-HERE.txt) · [Toyz base b65cc60](https://github.com/Toyz/piney_apples/commit/b65cc6098152218892c460141d2e5f8ae0ce1e2c) · [Linux kit branch](https://github.com/MisterCletus/piney_apples/tree/ember-1-linux)

## What the Prism runs told us

Across three Wide runs there were 15,478 normal-speed gameplay submissions after warmup and zero missed application slots. The main run produced 6,119 midpoints in 6,163 single-step opportunities. Gamescope delivery, edge shimmer and per-object motion still need visual checks.

During seconds 186–195 of the main dungeon run, 5,834 of 11,591 shadow components had no unique match. Every one of those 270 midpoints still had a changed shadow pass. This can leave some components moving in bigger steps than others. The old log cannot assign those misses to a corpse. Gameplay also included multiple identical meshes, alpha transitions and camera movement.

FineOnly looked good. TimeOnly still flickered and changed zero reflection samples. Both Ember shortcuts now use the 512×512 canal sample grid with the extra reflection timing experiment off. The previous two scrolling layers, bubbles, pickup sparkles, Journal, original audio and simulation timing stay in place. Use StockWater or TimeOnly to revisit the canal comparison.

## What changes in this test

| Command | Shadow owners | Smoke, clouds, masks | GPU shadow dimensions |
|---|---|---|---|
| `bash PlayControl.sh Wide` | Prism chest matching | Observe | Original |
| `bash PlayEmber.sh Wide` | On | On | Original |
| `bash PlayEmber.sh Wide OwnersOnly` | On | Observe | Original |
| `bash PlayEmber.sh Wide SmokeOnly` | Prism chest matching | On | Original |
| `bash PlayEmber.sh Wide FineShadows` | On | On | 2× per axis for buffers up to 256×256 |

Each run uses one shared Ember profile. The first start copies an earlier card, preferring Prism. Use the same save and scene for comparisons. Only the player supplies the prepared game data. This kit contains no extracted game assets.

**Shadows.** Match the mesh within a known owner. Enemy slot, row and death state travel together. NPCs use their game ID. Party members use slot and row. Static objects also require their source position. Untagged geometry uses the older checks. Ambiguous pieces, incompatible alpha, unsafe transforms and cuts keep the current pose. A dying foe and a static dungeon corpse may be different types of caster. Tags are transient. A reused slot with the same model and state can still be ambiguous.

**Effects.** General smoke and enemy dust share a particle generator separate from running dust. Match serial and generator before moving the drawn quad and fading it halfway. Map clouds retain a slot before culling. Drifting screen smoke uses its puff slot and the expected velocity range. Teleports, wraps and incompatible pictures keep the current sample. Texture animation, spawn rate, lifetimes, interactions, sound and combat retain the game's timing. Other spell or death generators can still advance at the original rate.

**FineShadows.** This independent opt-in doubles GPU raster dimensions for small shadow passes, scaling their coordinates consistently. It increases coverage samples and GPU cost. It does not add detail to the original mesh. Raw buffer sizes in redraw.csv describe the source packet. The summary records this option. Leave it off for the first comparison.

## Reading the capture

The first 15 minutes of gameplay are eligible. Double-tap fast-forward immediately after an issue, then resume normal speed. Exit normally to finish the ZIP. The app packages CSV files and the summary, excluding private logs, dialogue history, settings and cards. NoLog skips the performance trace and keeps the journal.

- **summary.txt** identifies the switches and aggregate outcomes. **markers.csv** measures the five seconds before a tap. **focus.csv** totals three seconds of single-step observations before it.
- **effects.csv** contains normal-speed gameplay steps. Use midpoint rows for pairing rates. For each cast group, seen is the sum of ambiguous (missing or duplicate), alpha change, unsafe setup, static and rebuilt. A rebuilt component can belong to a pass that ultimately stays unchanged. Consult shadow_changed_passes and shadow_unpaired in **redraw.csv**.
- **smoke**, **cloud** and **mist** describe general particle smoke, map cloud sprites and screen masks. Seen, paired and changed count drawn samples. Enter and leave include culling. Motion and alpha count differences across matched smoke samples. Active, oldest age, longest lifetime and fading describe the general smoke pool in source ticks. The earlier smoke_requests counter covers area and breath calls only.
- **other_row_plus_one_1…4** sample up to four other particle generators before culling. Subtract one for the source row. Zero means unknown or absent. These are leads for death effects, not proof of their owner.
- **redraw.csv** includes repeats, menus, fast-forward and zero-step rows. Avoid counting the same observation twice. A submission near 16.68 ms cannot establish what the panel displayed.

## Next decision

Compare a repeated group encounter with Control. Check ambiguous casts by owner and watch for wrongly connected shadows. Compare FineShadows only if edges still crawl while the camera is still or moving slowly. Keep the lower-cost path unless the new one clearly helps. Follow remaining unknown effects by generator and scene. Validate on Deck before promoting either experiment.
