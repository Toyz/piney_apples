# Pivot and Strict on Steam Deck

[Progress timeline](../TIMELINE.md) · [Run Shadow](README.md) · [Earlier camera evidence](../cache/README.md)

The tester preferred Pivot and still saw light hitching. **Pivot selected no extra midpoints on this route.** The comparison supports using it as the next control. It cannot establish that the widened camera limit caused the preference.

## Two December 24 recordings

Both runs used US Infection at 3× and a nominal 60 Hz output. Normal field counts exclude the first two seconds, menus, setup and fast-forward. The paths and time spent in each area differed.

| Measurement | Pivot | Strict |
|---|---:|---:|
| Normal field redraws | 6,039 | 7,082 |
| Scheduled slots missed on those redraws | 0 | 0 |
| Initial low matches followed by a repeat | 1 | 7 |
| Second matches attempted | 1 | 5 |
| Retry passed | 0 | 4 |
| Extra midpoints actually selected | 0 | 0 |
| First recorded 3× speed, seconds | 57.79 | 47.45 |

[Pivot source](https://github.com/MisterCletus/piney_apples/commit/6c0127b33411fa5deedc9922c0f4ac3b4768783a) matches the Rust code of the local kit labeled `9a4bbe1`. For a lost match after a camera move over 350 and up to 2,048 units, the renderer may try matching static scenery again. Both samples must use the field follow camera. The tracked point may move at most 100 units. Rotation, matrix, scene and coverage checks still apply. Each passing retry needs at least two confirmed changed static draws. Strict logs a qualifying retry as `would_show` and keeps its original fallback.

At 3.89 s Pivot improved from 15 to 19 of 71 model draws, below the halfway threshold. Strict's four qualifying retries came at 4.32, 22.14, 23.34 and 24.64 s. Two other events lacked a follow-camera pair. The remaining retry matched 37 of 78 draws. The largest gaps in both recordings occurred during area setup. Each run missed 13 scheduled slots there.

## The turn near the three NPCs

The tester used fast-forward after passing the group. The window below covers 15 seconds before each first 3× row, excluding the transition into fast-forward. It approximates the location. The logs contain no NPC identities.

| Measurement in that window | Pivot | Strict |
|---|---:|---:|
| Comparable midpoint → exact pairs | 449 | 449 |
| Pairs with identical shadow packets | 449 | 449 |
| Midpoints with at least one unmatched animated draw | 36 | 55 |
| Whole midpoints lost to low matching | 0 | 0 |
| Longest app finish gap | 16.915 ms | 16.860 ms |

That mix is consistent with shadows advancing once per game update while other geometry moves twice. The shadow packets describe geometry and settings. Depth tests, the compositor and the physical display can change what the player sees. A missed draw may be a new arrival at the edge of the frame. These counts do not identify the cause of a particular hitch.

The next test measures the shadow geometry submitted on the intermediate draw itself, separately counts model recoveries and records the first fast-forward press. Use the new kit's PlayPivot as a control for Shadow. Reproducing the earlier Strict experiment requires the older source and its observation flag.
