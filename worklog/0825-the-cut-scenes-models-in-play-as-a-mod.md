---
number: 825
title: The cut scenes' models in play, as a mod
date: 2026-12-27
area: render, content, tooling
files: crates/piney-render/src/figure.rs, crates/piney-render/src/canvas/figures.rs, crates/piney-game/src/figures.rs, crates/piney-mods/src/models.rs, crates/piney-stream/src/load.rs, crates/piney-data/src/scene.rs, crates/piney-game/src/session/tests/figures.rs, mods/cutscene-models
supersedes: 783
started: 2026-12-27T11:39:55-07:00
took: 1h 14m
---

# 825. The cut scenes' models in play, as a mod

The cut scenes have finer models of six people than the game is played with, and a mod the
program brings now draws them in play. It took the place of Rounder characters, which is
gone. [[716]], [[717]] and [[783]] say that the discs hold one model a character. That was
wrong: they looked at `DATA.BIN`, where the models of the fields and towns are, and at the
light copies in it, not into the scenes' own files in `STREAM/`. A player's issue (#105)
had it right, and other players said so too.

## What the discs have

A scan of every model in `DATA.BIN` and `STREAM/*.BIN` of all eight discs (type, triangles,
vertices, a checksum of the geometry) found these, by the bodies that bend at bones:

| | in play | triangles | in a scene | body | with head and hands |
| --- | --- | --- | --- | --- | --- |
| Kite | `ctu1body::MDL_ckitbody` | 1,575 | `str0610e::MDL_ckitbod1h` | 7,364 | 8,626 |
| BlackRose | `chb1body::MDL_chb1body` | 1,496 | `str0301e::MDL_crosbodh` | 10,225 | 11,711 |
| Balmung | `cbu1body::MDL_cbalbody` | 1,357 | `str0610e::MDL_cbalbod1` | 10,198 | 11,456 |
| Mia | `cbu3body::MDL_cbu3body` | 1,414 | `str0350e::MDL_cmiabodh` | 6,604 | 8,116 |
| Elk | `cwm1body::MDL_wm1body` | 1,313 | `str0350e::MDL_celkbodh` | 7,380 | 8,500 |
| Helba | `cwm2body::MDL_cwm2body` | 1,304 | `str0610e::MDL_chelbodh` | 6,180 | 7,216 |

The scenes named are in `STREAM/STR1E.BIN` (INF) and on every other disc, the Japanese ones
in `STR1.BIN`. Nobody else has a second body. Aura (`MDL_caurbod1`), Tsukasa
(`MDL_ctsubodh`) and a third (`MDL_cmmlbodh`) are in scenes of the later American discs.

A scene's body is headless and handless: the head and each finger are rigid models on
objects of their own, several heads a person for blinking and speech. Models whose type has
the bits 0x600 are the targets those morph to. The bones are the game's, by name but for
the number of the body: `OBJ_t0 l thigh` and `OBJ_t2 l thigh`. That is what lets the
animations of play move them.

## How it is drawn

A mod's folder `models` has **recipes**: the file, the models of it, and which of the game's
pictures its own stand for (`docs/port/models.md`). The first time one is to be drawn,
`piney_game::figures` makes a figure of it on a thread. `Canvas::dress` then puts it in the
place of the game's body before either renderer sees the frame: the bones the game's body
has too get that body's matrices, the others stay on the bone they hang on, as the scene
begins (its first `F_Obj` records, in the file of the same name without the `e`). Rigid
parts get their bone's matrix, with the lights turned into their space. The frame, the
rules' view of it and the save states stay the game's.

Four things came out of trying it:

- Balmung's wings stood as slabs from over his head to below his feet. The playing model's
  wings are short, and every animation of `cbu1body` stretches `OBJ_t0 l wing2` 5.57 times
  (a scale of 0, 4.51, -3.27 along its axis) and draws `wing3` in again by 0.18. The scene's
  are full length. So a bone's size in the first pose of the one file is set against its
  size in the other's, all six people alike; only the wings differ.
- A name can fit two pictures. The scene's Kite has two textures with a palette each, the
  game's one with two, and the picture of a texture through a palette is called after the
  palette: the lookup took the red outfit's texels through the green's colours. It now
  takes a texture through its own palette first.
- Kite has two outfits. `[pictures]` says that `TEX_ckitbodh` stands for `TEX_ctu1body`, and
  `TEX_ckitbodh2` of `str0130e` for `TEX_ctu1bodyc1`. So he changes when the story has him
  change, and the rule Kite's outfit goes for this model with nothing added to it. Naming
  the scene's pictures in that rule instead would have changed some films and not others:
  one scene of Infection's (`str0300e`) and four more on Quarantine's disc have both.
- A picture the recipe does not know leaves the game's model as it is, so a foe in another
  colour is not drawn in the wrong one.

The mod is off by default, as every rule that changes the look is, with a switch a person.
It holds names, none of the game's data. The setting `mod_models` switches the models of all
mods; an old `rounder_characters` line in `settings.toml` is kept and does nothing.

## What went

Rounder characters ([[783]]): the setting, `round.rs`, the patches in `mesh.wgsl` and its
tests. It bent flat triangles to hide what was thought to be missing.

## Checked

`the_cut_scenes_models_are_drawn_in_play` has all six in a party in Mac Anu on all eight
discs with both renderers, and holds the picture to be the game's to the byte with the rule
off and with the setting off. `the_finer_kite_wears_what_the_rule_says` holds Kite's outfit,
green, red and turned blue, on Infection and Quarantine. `the_cut_scenes_models_have_a_switch_each`
and `a_folder_of_models_is_read` hold the mod and the reader.

**Still unknown:** whether Tsukasa's model in the American discs' str3010e can stand for Quarantine's cwm5body, which needs hands of its own found; whether some move of the many shows a seam at a wrist or a neck, which players will see first
