# Ripple 1 · Steam Deck

[Start here](START-HERE.txt) · [Progress](../TIMELINE.md) · [Toyz base](https://github.com/Toyz/piney_apples/commit/6e01630f81a77ff1766f96d99ad119bee266f1ac)

December 26, 2026. US Infection, Linux x86-64. Ripple brings forward the tested Anchor changes and integrates Toyz main through 6e01630 (0.1.18), including the achievements update after c7b68b7. Use the Control from **this** kit. Older versions differ in both game code and presentation. The launchers share a new preview profile. See START-HERE.txt for the save copy and test route.

## What changed

Both modes keep Orbit's camera and glow changes and Anchor's foot dust and condition sprites. Only PlayRipple enables the three experiments below. All three work on the intermediate picture between eligible game steps. Game timers, spell scripts, damage, lifetimes and authored animation rates stay intact. The extra GPU texture budget remains 1 GiB.

| Where to look | What Ripple tries | What to check in effects.csv |
|---|---|---|
| Mac Anu canal | Follow the two scrolling layers in wat1. For an unambiguous forward step of 1 or 2 units out of 256, sample the halfway point including fractional coordinates and wraparound. | water_seen includes the water model commands. water_paired counts eligible scrolls. water_changed counts adjusted commands. |
| Ground under a chest | Use the field entry, chest type, position and mesh together. Control's mesh-only matcher can reject two boxes using the same mesh. Keep existing projection and alpha checks. | chest_casts, chest_paired, chest_rebuilt count volume work inside matched passes. A rebuilt volume may produce the same pixels. |
| Monster portals | Pair a spark only across consecutive ages in the same portal and particle slot with matching generation data. Keep the latest sprite artwork and brightness. | circles is the number of drawn portal entries. ring_seen, ring_paired and ring_changed count spark packets during sampling. |

The town's reflection layer and the outdoor lake have separate code. Both water scrolls advance at the game rate (roughly 30 Hz at normal speed). Ripple leaves the field lake, reflected picture, portal model animation, targeting HUD and chest glints alone. A rejected or ambiguous sample keeps the current drawing. If a counter stays at zero, report the location and visible effect so we can identify a different path. Inspect [water](../../crates/piney-world/src/systems/water.rs), [lake](../../crates/piney-world/src/systems/lake.rs), [midpoint](../../crates/piney-game/src/deck/pose.rs), [shadows](../../crates/piney-desktop/src/draw/shadow/sample.rs) and [sparks](../../crates/piney-game/src/deck/anchor.rs).

## What the two Anchor recordings showed

The tester saw steadier dust and condition icons, smoother casting, boats in both runs and some remaining chat judder. The figures below count normal-speed field steps or application presentation slots as specified. Sprite counts are individual drawing packets, not unique characters or spells.

| Anchor measure | 4:3 | Wide |
|---|---:|---:|
| Foot dust packets changed | 14,131 | 10,266 |
| Condition packets changed / paired | 23,600 / 23,900 | 0 / 0 |
| Skill starts / updates including menu-labelled playback | 8 / 203 | 2 / 51 |
| Shadow volumes rebuilt / examined | 169,014 / 232,505 | 348,100 / 378,236 |
| Missing or duplicate shadow candidates, all types | 51,523 | 13,824 |
| Same-speaker chat slot shifts | 1,415 | 1,985 |
| Double taps / single taps | 5 / 0 | 14 / 1 |
| Missed presentation slots during normal play in the five seconds before each marker | 0 | 0 |

All ten skill starts were in rows labelled menu. The previous summary filtered these out. The new summary counts normal-speed single-step skill activity across contexts, including menu playback. The detailed effects table still isolates field steps. The observation about casting is visual feedback. Anchor did not retime the spells themselves.

At 336.74, 340.91 and 343.24 seconds in Wide, the preceding three seconds included inward camera contact changes of 1,223, 1,192 and 1,156 world units respectively. The player was stationary during the turns. This makes abrupt camera retraction worth testing at two zoom levels. The trace did not identify individual portal sparks or flames. The measured ambient smoke request count was zero. The named row 21 entrance effect is documented as unused in Infection in [host/fx.rs](../../crates/piney-game/src/host/fx.rs). Other fire or lighting paths remain possible. Keep collision protection while isolating these cases.

Between 331 and 344 seconds in Wide, 52 device-wide GPU busy samples had a median of 99%. Among the 693 normal-speed field redraws with canvas GPU data in that interval, the median was 10.83 ms and the maximum was 13.03 ms against a 16.68 ms slot. Canvas time covers only part of a frame. GPU busy includes activity outside the game and depends on current clocks. Neither number alone establishes the cause of the visible judder.

Two separate periods in Wide, about 2m10s–3m29s and 6m46s–6m55s, had sustained waits acquiring the display surface. The player and camera were stationary in the logged slow stretches. Late redraws in the first stretch had median acquisition time of 23.9 ms and measured canvas GPU time of 10.1 ms. These measure different work and can overlap. The cause of the waits is unresolved. The app timing does not establish exactly what Gamescope displayed.

## Reading a marker

Start with `focus.csv`. Each row reports the preceding five seconds of missed normal-speed field slots from markers.csv, then three seconds of eligible single steps from effects.csv. Compare camera contact drops and player movement with counts of water commands, chest casts, portal sparks, chat shifts and smoke requests. A packet count measures sampling activity. A count alone cannot tell whether an effect caused a hitch. Close taps can have overlapping windows, so avoid adding those rows together.

For an earlier Anchor recording, run `awk -f deck/ripple/lib/focus.awk markers.csv effects.csv` from a folder containing those files, adjusting the script path as needed. Fields absent from that older trace stay blank.

## Next checks

- Compare the canal and the same portal in both launchers. If either changes, split the three switches for a narrower follow-up. Keep shape, zoom and render scale fixed.
- Chat still uses integer placement with overlap correction on game steps. Across the two runs, 58 sampled steps had shifts over 50 layout units. Some may be legitimate relayouts. Move the window and glyphs as a unit only after checking speaker, text and layout continuity. Leave instant relayouts alone.
- Keep shadow resolution unchanged while checking pairing. Compare the chest's ground silhouette with the separate radiating highlight.
- The Mac Anu ship selection changed in both recordings. The selection mask measures which objects the scene selected. It cannot establish pixel visibility or a link to widescreen.

## Build and check

From this branch with Linux build dependencies and Rust installed, run the following from the repository root.

```bash
export LIBWEBP_SYS_STATIC=1 PINEY_COMMIT=6e01630-ripple1
cargo build --release --locked -p piney-game --bin piney-game -p piney-build --bin piney-build
cargo test --release --locked -p piney-game -p piney-world -p piney-desktop -p piney-render -p piney-render-modern -p piney-achievements -p piney-fieldui -p piney-effect --lib
python3 deck/ripple/test_launch.py deck/ripple
cp target/release/{piney-game,piney-build} deck/ripple/lib/
```

Use your own prepared game data. Keep save files, disc data, local diagnostics and raw traces out of commits. For prebuilt binaries, download the [Linux branch ZIP](https://github.com/MisterCletus/piney_apples/archive/refs/heads/ripple-1-linux.zip), extract it, open a terminal next to Unpack-Ripple.sh and run `bash Unpack-Ripple.sh`. It joins and verifies the parts offline. Open PineyDeckRipple and read START-HERE.txt. The standalone tar.gz already contains that folder and skips this step.
