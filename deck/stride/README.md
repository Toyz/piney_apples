# Stride 1.1 · running hitch comparison

[Progress timeline](../TIMELINE.md) · [Previous findings](FINDINGS.md) · [Test route and save handling](START-HERE.txt)

**Startup fix for the Infection stream format error.** Older data and the new generator both report data 37 and pack 2. The generated stream table gained fields. The launcher now treats an older cache as source material only, regenerating and verifying a separate copy keyed by the bundled builder’s SHA-256. An explicit PINEY_GAME_DIR takes priority as the rebuild source. Keep the previous cache and memory cards. The game and builder binaries are unchanged.

The first question is whether the hitch tracks the model moving forward, the animation advancing, or a footstep particle. This fork keeps the normal game clock, authored poses, event notes, sounds, lighting, dust and collision logic. The 60 Hz renderer only changes an intermediate picture.

| Launcher | What happens when one joint cannot be blended safely |
|---|---|
| `PlayControl.sh` | Calculate and count any safe fallback, then keep the original picture. |
| `PlayStride.sh` | Use that fallback on eligible intermediate pictures. |
| `TryStride.sh` | Same treatment, no card or events, for a quick town check. |

Both Play modes include Toyz through [4e45080](https://github.com/Toyz/piney_apples/commit/4e45080991bab5d0ec8b064bd7ffa9dfbdcb62ee), the Modern renderer, original district detail, paced FIFO, snow, the 1 GiB extra texture budget, Pivot, shadow interpolation and animated matching. The separate partial scenery retry is disabled. Use the two new launchers together for a fair comparison.

## Run from source

Use the repository's Linux build prerequisites and your own extracted US Infection data. Set `PINEY_GAME_DIR` to the directory containing `infection.disc` and `chunks.pak` if the launcher cannot find them. A data upgrade can take a few minutes and extra space. From the repository root run the following commands.

```sh
export LIBWEBP_SYS_STATIC=1
cargo build --release --locked -p piney-game --bin piney-game -p piney-build --bin piney-build
install -m 755 target/release/piney-game target/release/piney-build deck/stride/lib/
bash deck/stride/PlayControl.sh
bash deck/stride/PlayStride.sh
```

## How to interpret the comparison

The [sampler](../../crates/piney-game/src/deck/pose.rs) checks the root transform first. A bad root still rejects the draw. On a failed joint blend, Stride can retain the current skeleton as one unit and move it to the halfway root. The same transform is applied to all nodes to avoid separating limbs. It requires a compatible unique model, bounded root and first-node movement, valid endpoints, a safe camera pair and an already eligible midpoint. A fallback cannot turn a failed scene match into a successful one. This experiment preserves the original animation rate on failed blends. Watch for foot sliding, distortion, or separation from the shadow.

The first 97 redraw columns retain the Scenery format. The ten additional columns appear in `redraw.csv` and are summarized in `stride.csv` for single normal-speed field steps.

- `root_rejects` and `joint_rejects` count rejected animated draw commands, including those recovered by Stride. The first rejected joint per sample carries a model number, zero-based node index and failure reason. A node index alone does not identify a body part. A single actor may have several draws.
- `eligible` counts possible recoveries. Compare `used` on actual intermediate pictures. If none qualify, the run tests diagnostics only. Control always uses zero. Raw candidate counts on a discarded frame are not displayed.
- `player_requests` and `player_spawned` separate calls to the player's running dust routine from successful allocations. Other tracked actors are counted separately. Particles can be offscreen. Check nearby steps too, since a particle can remain visible after spawning.
- Check `markers.csv` and `before-taps.csv` for the five seconds before each mark. Separate speed changes and area loads. Check frame gaps, acquisition waits and shadow cost alongside model counts. These measure application activity, not what the panel displayed.

A useful result is less visible pulsing on the same route without new pose artifacts or worse pacing. The next upstream contribution remains a separate, opt-in paced presentation change. See [Toyz's guidance](https://github.com/Toyz/piney_apples/issues/109#issuecomment-8059408546). Keep this test kit and diagnostics on the fork.
