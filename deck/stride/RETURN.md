# Return 1 · camera recovery and terrain visibility

[Progress](../TIMELINE.md) · [Field drawing](../../crates/piney-world/src/field/area.rs) · [Camera correction](../../crates/piney-world/src/camera/mod.rs) · [Experiment](../../crates/piney-world/src/deck_probe.rs)

## What the Deck showed

The December 25 uploads contain two 3× Play runs and a short card-free Stride trial. The tester reported smoother foot movement and good combat with the Control upload. Both Play runs used the Stride 1.1 kit. The routes and lengths differ. A visual preference between the movement modes is still open.

| Normal-speed gameplay after warmup | Control | Stride |
|---|---:|---:|
| Application redraws | 11,172 | 9,162 |
| Missed slots | 0 | 0 |
| Longest application finish gap | 18.08 ms | 19.34 ms |
| Largest gap in any five seconds before a mark | 16.882 ms | 16.910 ms |

The four late redraws with missed slots in each run occurred during setup. The application cannot measure how consistently the display shows those frames. Including warmup, Stride moved the intact skeleton in all 284 eligible draw commands. Control counted 254 opportunities and used none. These counts include other actors. The short trial applied 46 fallbacks and had no marks. It is excluded from the comparison.

### Five seconds before each double tap

Use normal-speed intermediate samples. Contact means a line hit or sphere push. A large release means the hit cleared and the raw camera radius increased by over 350 units between consecutive samples less than 50 ms apart. Marks indicate a preceding observation with unknown reaction time. Two Stride windows overlap briefly, with a fast-forward break.

| Run and first tap (s) | Samples | Moving | Turning | Contact | Model commands | Large releases | Stride draws applied |
|---|---:|---:|---:|---:|---:|---:|---:|
| Control 70.42 | 149 | 0 | 148 | 76 | 48–53 | 0 | 0 |
| Control 83.50 | 149 | 0 | 144 | 77 | 48–53 | 0 | 0 |
| Control 222.06 | 149 | 0 | 138 | 36 | 228 | 3 | 0 |
| Control 234.03 | 149 | 0 | 140 | 47 | 228 | 4 | 0 |
| Stride 27.61 | 149 | 0 | 138 | 109 | 58–74 | 1 | 2 |
| Stride 40.49 | 149 | 0 | 125 | 149 | 58–74 | 0 | 0 |
| Stride 44.73 | 131 | 0 | 102 | 109 | 58–74 | 0 | 0 |
| Stride 61.44 | 149 | 142 | 120 | 88 | 50–77 | 2 | 24 |
| Stride 151.13 | 149 | 0 | 149 | 51 | 240 | 2 | 0 |
| Stride 160.91 | 149 | 0 | 140 | 47 | 240 | 3 | 0 |

Nine windows recorded no player movement or player dust. At 61.44 s there were 19 dust spawns alongside camera corrections and joint fallbacks. Keep that case open. At 231.031 s in Control the radius jumped from 133.27 to 1,950 in a single step. At 158.742 s in Stride it jumped from about 290 to 1,950.

A useful cross-check restricts both samples in a pair to stationary turns. Inside the combined marked windows there were 13 large releases in 1,198 such pairs, versus 10 in 1,284 outside. This is a modest difference. Four windows had no large release. The experiment asks whether the worst pullbacks feel better, without assuming they explain every hitch. Previous logs cannot identify tiles or distinguish outdoor fields from town or dungeon by context alone.

## Where the clocks meet

[The world clock](../../crates/piney-world/src/lib.rs) uses two vertical blanks per game step by default, about 29.97 Hz. The session can override this. During a normal step World::frame asks the current area to draw. The field task ccThFieldDisp (96) calls the outdoor drawing path. FieldArea::draw visits a wrapped 12 × 12 window around its center. Distances are measured from the player. Turning in place can change the view without changing these distances. Ground candidates pass a distance check up to 8,400 units. Both ground and cover opacity fall from 6,700 to 7,200 units. Low opacity can suppress a command before the outer distance limit. Field object updates also maintain collision data. Dungeon rooms and town objects use separate systems.

The Deck renderer can present a matched model at a halfway camera position. Its intermediate frame starts with the latest command list, including that step's material opacity. It does not revisit the window or generate a new set of tiles at 59.94 Hz. This says nothing about how often the drive is read. The build leaves these thresholds intact and measures selection directly.

## One variable to test

Run PlayReference and PlayReturn from this kit. Both use the PlayStride settings including the joint fallback, animated matching, Pivot, snow and shadow reconstruction. Keeping that fallback constant lets us compare camera behavior independently. Both use Toyz 4e45080.

Return eases a large outward release of the normal follow camera after a line collision in an outdoor field or dungeon. It shortens the displayed radius along the existing view axis, advancing up to 320 units per eligible step until the remaining gap fits. New contact takes priority. The experiment leaves input, zoom settings, the active camera position, collision tests and the simulation rate intact. It temporarily adjusts the view matrices during drawing and supplies the same projection to midpoint matching. Effects that read the raw eye separately may still look different. Check for clipping, misplaced effects, a delayed zoom or a distracting rebound. A return that feels worse is grounds to keep Reference.

Town sphere pushes, normal zoom changes, scene changes, unsupported views and large target or angle changes are excluded. A zero adjustment count means the route did not exercise the change. Reference counts potential starts using its unmodified view. Return may adjust multiple steps per release.

## Measurements

The original 107 redraw columns retain their order. Columns 108–119 add the area kind, center chip, tile and cover counts, fading count, selection and opacity signatures, raw radius change, displayed radius, candidate radius and application flag. The signatures track outdoor ground and cover candidates at the minimum opacity threshold before material checks and GPU clipping. They do not identify on-screen pixels, NPCs, streamed bytes or dungeon rooms.

In terrain.csv, compare set_changed and opacity_only against markers.csv. Blank change fields denote missing comparable pairs. Constant counts can hide exchanged tiles. A changed signature identifies a candidate for inspection, without establishing visible pop-in. If future marks align with stable membership but changing opacity, test a draw-only fade on matched surfaces. Avoid stepping the area twice.

## Run from the fork

Use the standard Linux prerequisites and your own US Infection data. Run from the repository root.

```sh
export LIBWEBP_SYS_STATIC=1
cargo build --release --locked -p piney-game --bin piney-game -p piney-build --bin piney-build
install -m 755 target/release/piney-game target/release/piney-build deck/stride/lib/
bash deck/stride/PlayReference.sh
bash deck/stride/PlayReturn.sh
```

The two modes share a separate return-profile under the Clock data directory, seeded once from Stride or an earlier supported card. The builder-specific cache from Stride 1.1 can be reused with the identical builder. A changed builder requires space for a separate copy. Keep earlier profiles and game data.
