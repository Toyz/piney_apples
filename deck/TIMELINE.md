# Steam Deck progress

**December 29, 2026 · US .hack//Infection · 3× render scale**

[Beacon test and measurements](beacon/README.md) · [Ember test and measurements](ember/README.md) · [Prism test and measurements](prism/README.md) · [Journal test](journal/README.md) · [Run Ripple](ripple/START-HERE.txt) · [Anchor results](ripple/README.md) · [Anchor](anchor/README.md) · [Run Orbit](orbit/START-HERE.txt) · [Orbit test notes](orbit/README.md) · [Test camera return](stride/RETURN.md) · [Run Stride](stride/README.md) · [Scenery measurements](stride/FINDINGS.md) · [Pivot measurements](shadow/PIVOT.md) · [Earlier experiments](../DECK.md) · [Development principles](../PHILOSOPHY.md)

The first Deck photo showed **20 FPS and 49.2 ms** in Mac Anu. Dropping from 3× to 1× looked worse and felt about the same. The Stride Control run had **zero missed presentation slots in normal-speed field play**, yet the tester could still see occasional judder. The photo measured Gamescope output. The traces measure the application's submissions. They answer different questions.

## Beacon 1 · December 29

- **Enhanced defaults** now include Ember’s owner matching, smoke and mist, FineShadows at 2× per axis, and both Prism canal improvements. Shadow resolution is adjustable from 1× to 4× independently of render scale.
- **Under test** are targeting and combat labels, Chaos Gate motion behind its menu, field fades and sun flares. Track where NPC speech fails to reach the screen. [Evidence and comparison switches](beacon/README.md).
- **Player choice** starts with PlayVanilla and PlayBeacon sharing a separate Beacon card. Next, add a saved Vanilla or Enhanced choice in the settings UI, individual controls for every fork enhancement and a reset to stock. Cover pacing, camera and pose smoothing, draw distance and cache options, particles, lighting, water, shadow matching and scale, labels, bubbles, journal and shortcuts. Verify every disabled path against upstream and keep diagnostics optional.
- **Still open** are the identity of the field lamp effect, separately drawn gate rings, possible speech loss before layout, distant texture quality and actual display pacing.

## Ember 1 · December 29

- **Kept from Prism** — bubble and pickup smoothing, Start + Select history and 512×512 canal sampling in both launchers. Reflection timing is off by default after the FineOnly comparison.
- **Testing** — identify shadow owners, distinguish death transitions, move smoke and clouds on intermediate frames, and compare a separate higher-resolution shadow buffer. [Test plan and counters](ember/README.md).
- **Still open** — verify repeated enemies and NPCs on Deck, distinguish fades from mismatched shadows, isolate unknown death sprites, and confirm pacing at the display.

## What we kept through Prism

| Current status | What that means in the two Prism launchers |
|---|---|
| **Shared since Paced** | Toyz’s Modern renderer at 3× by default, original district detail, FIFO, guarded in-between poses and a timed handoff to the display. The game keeps its own simulation rate. |
| **Shared since Clock** | Camera arcs for matched scenery, steady deadlines through fixed-speed fast-forward and recovery, and interpolation for supported snow. |
| **Shared for comparison** | The 1 GiB extra texture cache limit and Pivot camera retry are on in both. Their individual benefits are still under study. |
| **Shared since Scenery** | Shadow reconstruction and animated-model recovery are on in both modes. Keep fast-forward markers from Shadow and light and camera measurements from Scenery. |
| **Shared since Return** | Both use Stride’s guarded held-pose fallback and keep the partial scenery retry off. |
| **Shared in Orbit** | Both use camera recovery outdoors and in dungeons. They record up to 15 minutes unless launched with `NoLog`. Both accept `Wide` for the upstream wide view. |
| **Shared since Anchor** | Town camera recovery and dungeon glow sampling from Orbit. |
| **Shared in Ripple** | Both launchers sample foot dust and overhead status sprites. |
| **Shared in Journal** | Both retain Ripple's canal motion, chest shadow pairing and portal sparks for comparison. |
| **Shared in Prism** | Both include Journal history, Start + Select with fallback controls, field effect counters and verified ZIP packaging when available. |
| **Experiment** | PlayPrism tests coordinated bubble motion, row 94 sparks and two independent water changes. PlayControl keeps Journal visuals. |

“Shared” applies to the current Deck comparison kit. Older shortcuts preserve earlier choices. A regular upstream launch does not enable these experiments.

## How we got here

| When | Build | What we saw | Decision |
|---|---|---|---|
| Dec 22–23 | Starting build | Login was smooth. Zooming out in town made movement choppy. Lowering resolution barely helped. | Use the same bridge, three NPCs and camera turn as a repeatable test. |
| Dec 23 | [Modern benchmark](../DECK.md#how-the-experiment-works) | At 3× the median offscreen draw through GPU idle took 20.67 ms with Classic, 15.08 ms with Modern full detail and 13.83 ms with Modern original detail. | **Keep** Modern with original district detail. These timings exclude simulation and display. |
| Dec 23 | Play30 / Play60 | Play30 was the first favorite. Play60 smoothed character movement, while fast pans still looked uneven. | **Keep Play30** as a fallback. Work on presentation timing before adding detail. |
| Dec 23 | Sync / Direct / TryCamera | FIFO and direct scheduling helped narrow the problem. The bridge turn still caught, especially when facing down the street. | Retain guarded camera matching. Move on from the unpaced Camera variant. |
| Dec 23 | [TryPaced](../FIELD-NOTES.md) | The first 60-target version preferred over Play30. Alternating median app finish gaps changed from 22.08 / 11.30 ms in Camera to 16.66 / 16.70 ms in Paced. | **Adopt paced presentation** for subsequent play tests. |
| Dec 23–24 | PlaySnow | Snow improved in Sleepy / Solitary / Holy Ground. Remaining judder was easiest to see while walking and turning. | **Carry snow forward** and compare it again under Clock. |
| Dec 24 | PlayClock / Reference | Snow looked smoother in Clock. Spell effects looked good in both. NPC passes and shadows still stood out. | **Adopt Clock** for the next comparisons. Preserve authored combat and animation timing. |
| Dec 24 | [PlayCache / Baseline](cache/README.md) | Rotation felt better with Cache. The extra reserve peaked at 7 MiB of 1,024 MiB. All 24 low-match events followed camera steps over 350 units. | **Hold the budget constant.** Defer area preloading and investigate the matching rule. |
| Dec 24 | [PlayPivot / Strict](shadow/PIVOT.md) | Pivot felt smoother. It lost one midpoint versus seven in Strict. Pivot selected zero retries in that run. Strict identified four opportunities. | **Use Pivot as the comparison build.** Repeat the test before attributing the improvement to retries. |
| Dec 24–25 | [PlayShadow](shadow/README.md) | Shadows followed the characters more closely at the original resolution. The marked run changed geometry in 97.6% of comparable pairs after warmup. | **Carry forward** with animated matching. |
| Dec 25 | [Scenery / Control](stride/FINDINGS.md) | Little visible difference. All three extra scenery selections were in the opening seconds. Running showed repeated matrix rejections about every 0.5 s. | **Experimental.** Preserve the probes and isolate the running hitch. |
| Dec 25 | [Stride / Control](stride/README.md) | Includes Toyz through 4e45080, including a shadow volume optimization. Separate root, joint and footstep dust measurements. | **Both tested.** Smoother steps and good combat reported with the Control upload. Stride used 284 eligible joint fallbacks. Visual benefit still open. |
| Dec 25 | [Return / Reference](stride/RETURN.md) | Return felt smoother, including in town. Only two outdoor releases engaged its filter over four steps at 3×. | Keep outdoor and dungeon recovery in both Orbit modes, pending further testing. |
| Dec 25 | [Return at 2×](orbit/README.md) | GPU canvas time fell and visual detail suffered. A town pullback from 48 to 1,950 units took one step despite ample GPU time. | Keep 3× as the default. Investigate camera contact independently. |
| Dec 25 | [Orbit / Control](orbit/README.md) | Merged Toyz through 72ece41, including native widescreen. Isolated town recovery and dungeon glows by area. | **Awaiting Deck testing.** |
| Dec 26 | [Anchor](anchor/README.md) | Dust stopped flickering and overhead conditions looked aligned. Ten skills were recorded under the menu context. | Keep dust and buff sampling. Include menu-labelled skill playback in the summary. |
| Dec 26 | [Ripple](ripple/README.md) | All 20 marker windows had zero missed normal-speed field slots. The final three turns involved sharp camera contact changes. | Compare water, chest shadows and portal sparks on Toyz 6e01630. Keep the original collision checks. |
| Dec 28 | [Journal](journal/README.md) | Ripple Wide field report noted smoother speech bubbles and less visible pop-in. The last dungeon turn still hit a camera distance change. | Keep the same camera guards and test the new history on Toyz 6fc8aeb. |
| Dec 29 | [Prism](prism/README.md) | Journal history worked and audio resumed. All eight marker windows had zero missed slots. Bubbles still wiggled, water edges shimmered and pickup effects flickered. | Retain the journal in both shortcuts. Test Prism's changes on Toyz b65cc60. |

## Prism roadmap · December 29

1. Recheck Mac Anu on the Deck with Prism and Control. Compare bubble group matches with the observed motion. Verify Start + Select alongside solo taps.
2. If the water edge still shimmers, compare FineOnly and TimeOnly at the same wall. Inspect depth and coverage if neither helps.
3. Mark a food pickup, field lights and dungeon turns. Identify any effects outside the tagged paths before expanding interpolation.
4. Confirm 60 Hz display cadence during traversal and combat. Identify the effect behind three clusters of seven previous-frame repeats in Journal and track area setup stalls separately. See the [reference measurements](prism/README.md).

## Ripple roadmap · December 26

1. Check the canal, chest ground shadows and portal sparks on the Deck. Use the new counters to distinguish failed matches from effects the experiment does not cover.
2. Repeat the entrance pan at two zoom levels. Investigate the long stationary presentation waits separately.
3. Track chat text and window identity together. Recheck the outdoor lake, reflections, flame sprites and shadow resolution independently.

## Orbit roadmap · December 25

1. **Camera and GPU.** At the same town corner compare contact, large outward jumps, displayed radius, NPC distance and time over budget. An eligible camera recovery should finish promptly when clear. Watch for clipping or a delayed zoom. The first measurements came from different camera routes.
2. **Dungeon lighting.** Compare a stationary view and two sustained turns at a lamp. Track matched and changed packets. If the halo improves while the wall still pulses, investigate the separate light intensity used on geometry.
3. **Steps and smoke.** In the 3× Return town run, 162 of 168 gaps between recorded player dust spawns rounded to seven or eight game steps. Six of 169 spawn steps also had a joint rejection. Preserve the footfall rhythm. Measure motion after spawn separately from requests and shadow alignment. Orbit also counts smoke events sent by the area.
4. **NPCs and text.** In 3× Return, 33,226 of 34,401 animated draw candidates matched on normal-speed intermediate pictures. This includes the player and enemies. Orbit records how many NPC slots moved. The [balloon layout](../crates/piney-fieldui/src/chat_msg.rs) projects a speaker then resolves overlaps. Track box movement first. A later render experiment should move the entire window and text together while preserving lifetime and overlap rules.
5. **Shadows.** In 3× Return, 553,395 of 592,990 paired shadow casts were rebuilt. The [field shadow packet](../crates/piney-desktop/src/draw/shadow/mod.rs) uses a 256×256 buffer. The 2× capture also reported 256×256. Investigate a separate resolution experiment after profiling close-ups. Retain the current filtering, timing and resolution tonight.
6. **Terrain.** All 1,120 outdoor selection changes in 3× Return occurred during measured movement. Probe opacity separately from membership before changing draw distance or preloading. Keep display timing, higher-detail models and upstream review as separate work items.

## Message history · proposed December 25, first test December 28

Journal 1 keeps 512 dialogue and bubble events with simulated timestamps. Verify speaker names, repeated lines, controller navigation and audio resume in Mac Anu. Consider system messages, mail, localization and opt-in persistence separately. No transcripts go into performance reports.
