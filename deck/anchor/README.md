# Anchor 1 · Movement of character effects

This test follows the December 26 Orbit recordings. The engine uses Toyz [089650c](https://github.com/Toyz/piney_apples/commit/089650c62ae931fa84aacf683cd239f3ecb3646e), the main revision checked at the start of this build, plus the Deck changes. Both modes retain Orbit's camera recovery, dungeon glows, animated models, foot pose fallback, shadow reconstruction and snow. New upstream presentation code averages larger pictures down to window size. Leave draw distance and texture settings alone for the comparison. Use the Control in this folder.

| Feature | PlayAnchor | PlayControl |
|---|---|---|
| Existing camera and glow improvements | On | On |
| Foot dust position and fade | Sample between game steps | Original |
| Eligible condition sprite positions | Sample between game steps | Original |
| Target, health and protect overlays | Measure | Measure |
| Gameplay, casting and damage | Original | Original |

## What the recordings showed

Of 32,437 measured GPU canvas draws, zero exceeded 16.68 ms. App slot misses occurred only while setting up or leaving an area. The three routes differed. The logs cannot measure physical display scanout.

In the outdoor field, Wide had two inward camera corrections above 350 units. They occurred at 126.33 and 130.90 seconds. In the latter, a stationary player and an active camera line hit coincided with a radius change from 1,738 to 767. Control went from 970 to 461 at 92.29 seconds. The short 4:3 Orbit field visit had no comparable correction. The contact trigger is a strong lead for some hitches. An immediate inward correction can be necessary to keep a wall out of the camera. Test a forward collision probe separately before changing that behavior.

Orbit adjusted 4,562 glow packets in 4:3 and 5,895 in Wide. The reported lighting improvement warrants keeping the glow path in both modes. A halo and light on a wall are separate effects.

Across all three runs 12 of 897 successful player dust spawns coincided with a joint rejection, which could be another actor's. A zero in the earlier area smoke counter says nothing about footsteps. The game starts a puff at the lower foot, varies its initial lifetime from 5 to 10 game steps, and sets separate fade increments.

## What changes

The extra picture between two game steps previously inherited particle sprites from the newer step. Eligible particles now get an intermediate position. For a foot puff, the opacity and compatible alpha reference also move halfway. The latest pattern, texture and color remain. The game still decides when to emit, fade and remove each particle. No new random calls or simulation ticks run.

The matching key includes the particle and generator serials. Reused slots, duplicate origins, large movement, missing packets and incompatible graphics state fall back to the latest sprite. A condition can own several emitters, some above the head and others at mid-height. Buff and ailment sparks use additional emitters checked against the character and active effect. Only matching sprite draws change. Models, unrelated spell flashes, HUD icons, target brackets, enemy bars and speech bubbles keep their timing. The experiment does not guarantee every visible status uses these generators.

## How to read effects.csv

One row per eligible single game step. The units in camera distance are world units. Use redraw.csv for all presentation slots. Marker windows can contain fast-forward. A blank mask means the Mac Anu selection probe did not run.

- Each seen, paired and changed triplet counts sprites or groups, not game frames. Paw covers running foot dust for all characters using that generator. Status counts the eligible condition family. Cursor includes target, health and protect groups in observation mode only. A zero changed count for a status does not demonstrate an improvement.
- Skill starts count effect start calls. Skill updates count the spell-system calls and spell runs count the attack systems that ran. Other sprites and effect draws include simultaneous ambient effects. These counters help find casts without recording a spell name. They cannot judge visual quality.
- Contact drop measures large inward collision changes separately from the recovery filter. The radius on each row is recorded on the game step. The object mask records the Mac Anu object rows selected before final rasterization. A selected object may still be occluded or outside the view. Neither these counters nor the logs contain chat text.
- The sampling time in microseconds covers matching and adjustment only. It excludes capture, frame cloning and the original game work.

## Next decisions

Keep Orbit lighting and town recovery in the comparison. Check overhead movement during an active buff, then inspect effects near the cast and the field entrance. If the shake coincides with contact at the same corner in both modes, try anticipating the obstacle during rotation. Preserve immediate collision handling. Compare boat selection from exactly the same bridge position and camera angle. Test shadow resolution and any changes to message windows separately.

See START-HERE.txt for controls and source/BUILD.txt for the engine patch.
