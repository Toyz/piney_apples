---
number: 833
title: The finer Kite's shoes and the finer Mia's ears
date: 2026-12-27
area: render
files: crates/piney-render/src/figure.rs, crates/piney-game/src/session/tests/figures.rs, docs/port/models.md
---

# 833. The finer Kite's shoes and the finer Mia's ears

The finer Kite of the cut scenes, drawn in play, had shoes that hung down from the middle of the foot; a user saw it in a picture of the straw hat. The finer Mia's ears stood off her head. Both had one cause.

A finer body hangs on the joints of the playing one ([[825]]). The two skeletons have the same bones, but not all joints in the same place. Along the leg the playing Kite's toes are 12.07 under his ankle and the finer one's 9.69, since his shoe is lower: the toes were on the ground, the heel 2.4 cm over it, and the shoe bent between them. Balmung's ankles differ by 5.7 and Helba's, under her dress, by 3.3; BlackRose's, Mia's and Elk's are the same.

Now ([[crates/piney-render/src/figure.rs#fit]]):

- The bones down to the hands, the feet and the head stay on the playing body's joints, for what those hold, touch and wear.
- The toes stay where the playing body has them, on the ground, and the ankle is moved to where the figure's own foot has it over them. What is left of the difference is in the shin, whose skin goes with it. Balmung's comes out right by it: from knee to toe his two skeletons are nearly as long, only the ankle is elsewhere.
- All else, ears, hair, belts, cloth, wings and fingers, has its joint where the figure's own skeleton has it on the bone it is on, and is turned as the body's is.

Measured on the bodies at rest, in metres:

```
                                 before              now
Kite, lowest of heel and toes    0.028 and 0.004     0.004 and 0.004
Balmung, the same                0.073 and 0.010     0.016 and 0.010
Mia, lowest of an ear, over
the highest of her head          0.035               0.007 under it
```

`the_finer_ones_have_shoes_and_ears_of_their_own` holds all three on the eight discs. The finer bodies that `--export-models` writes out ([[829]]) are made by the same fit and have it too, and `a_model_comes_back_as_it_was` still finds them the same as the ones drawn from the disc. A mod's own model is not touched by it: its joints are the playing body's, as [[828]] has it.

**Still unknown:** nothing
