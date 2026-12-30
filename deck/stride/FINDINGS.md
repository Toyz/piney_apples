# Steam Deck observations · December 25, 2026

US Infection at 3×, Modern renderer, original district detail, 60 Hz target. [Test the new comparison](README.md) · [Timeline](../TIMELINE.md)

## Shadow

The player reported much better alignment of shadows with character models at the same resolution. In the marked Shadow run, 6,444 of 6,600 normal-speed field midpoint–exact pairs after warmup had different shadow geometry. Pivot had zero such differences in 2,974 comparable pairs on an earlier route. The change confirms that shadow sampling reached the renderer. The player report is the evidence for visual improvement. The runs do not isolate animated matching from shadow sampling.

## Scenery

The player followed the bridge, NPC and dungeon route in both modes and saw negligible difference. A broader static scenery search could replace part of an already accepted midpoint. The two sessions differed in duration, camera placement and time spent idle.

| Observation | Control | Scenery |
|---|---:|---:|
| Approximate duration | 321 s | 174 s |
| Normal-speed field redraws after warmup | 17,744 | 9,370 |
| Eligible partial retries | 17 | 3 |
| Partial retries selected | 0 | 3 |
| Double-tap groups | 8 | 7 |
| In-game scheduling misses in the five seconds before those groups at 1× | 0 | 0 |
| Overall normal field slots missed after warmup | 190 | 0 |

All three Scenery selections occurred before 8.1 seconds. None occurred in the five seconds preceding a marked double tap. Control deliberately withheld its candidates. The comparison gives little evidence about the benefit of those 25 additional draw matches. Keep the feature available for study and leave it off in both Stride launchers.

### Running

In two stretches with one animated draw, the rejection intervals clustered at about 500.5 ms, or 15 game ticks. Control had eight consecutive intervals from 126.88 to 130.88 seconds and Scenery had twenty from 101.42 to 111.43 seconds. These were selected stretches. Other intervals varied, particularly around starts and stops.

Across both sessions, among normal-speed intermediate poses with an active room-light sample and a single animated draw, 40 of 283 with player movement and 10 of 6,421 with a stationary player failed the animated matrix check. These counts cover that subset only. Repeated samples and different routes limit comparisons. The old counters cannot distinguish a bad root from a rejected joint. They did not measure whether a dust particle spawned. The next test separates all three.

### Other leads

- Across the two recordings, all 11 intermediate poses with a stationary player and camera turn above 4° had a camera sphere correction. Collision can change the camera path even when submissions arrive regularly. Preserve collision logic while testing movement.
- The sampled dungeon light had 18 pattern steps over a median 600.6 ms, five intensity levels between 85% and 100%, and one advance per normal game step during steady intervals. That is about 29.97 samples per second. It measures the first active light, which may be offscreen. Preserve authored flicker and test presentation-only brightness sampling separately.
- All 190 normal field misses in Control occurred around 196.9–203.4 s. From 197 to 203 s, median acquisition wait was 24.67 ms. One 138.20 ms gap included 130.24 ms acquiring the display surface. No attribution to the compositor or the game follows from those timings alone. A separate presentation trace would help if this recurs.
- In Scenery, app finish gaps alternated around 22 and 11 ms near 25.7–26.0 s even without a skipped slot. Shadow work reached 7.25 ms. Repeat with the upstream shadow optimization before drawing conclusions. Neither trace measured physical display cadence.

## Contribution plan

[Toyz invited one change per pull request](https://github.com/Toyz/piney_apples/issues/109#issuecomment-8059408546). Start on current main with paced presentation only, an off-by-default setting and an unchanged disabled path. Measure both modes with the same route on Infection. Keep logging and launchers here and summarize timings in the review text. Later candidates are camera and model interpolation, the texture reserve, then snow and shadows. The combined experimental branch is not the proposed upstream patch.
