---
title: Models of a mod's, and the cut scenes' in play
status: partial
volumes: all
covers: piney_mods::models (Models, Recipe), piney_render::figure (Figures, Figure, Places, Likeness), piney_render::canvas::figures (Dressed, Wardrobe), piney_game::figures, piney_stream::load::by_name, piney_data::scene::Scene::first_places, piney_rules::Look::Model, piney_render::Looks::models, the mod_models setting row, mods/cutscene-models
worklog: 825
---

# Models of a mod's, and the cut scenes' in play

Not the game's. A [mod](mods.md) can have a character, a monster or a weapon
drawn as another model: the one the game's cut scenes have, or any other on the
disc. It moves as the game moves its own, on the same bones, with the same
weapon in the hand; nothing but the picture changes. Both renderers draw it.

## Cut scene models

The program brings one such mod, **Cut scene models**, off until it is switched
on (the launcher's **Rules** page, or `rule cutscene_models on` in the console).
The cut scenes have finer models than the game is played with, for six people:

| | in play | triangles | in the cut scenes | body | with head and hands |
| --- | --- | --- | --- | --- | --- |
| Kite | `ctu1body` | 1,575 | `str0610e` | 7,364 | 8,626 |
| BlackRose | `chb1body` | 1,496 | `str0301e` | 10,225 | 11,711 |
| Balmung | `cbu1body` | 1,357 | `str0610e` | 10,198 | 11,456 |
| Mia | `cbu3body` | 1,414 | `str0350e` | 6,604 | 8,116 |
| Elk | `cwm1body` | 1,313 | `str0350e` | 7,380 | 8,500 |
| Helba | `cwm2body` | 1,304 | `str0610e` | 6,180 | 7,216 |

Each has a switch of their own. All eight discs have these, so each volume draws
them from its own disc: the mod holds names and nothing of the game's. Everybody
else has one model, for the cut scenes and for play, and is drawn as before.

Kite wears what the story has him in, the green of his first hours too, and the
rule Kite's outfit ([rules.md](rules.md)) goes for this model as for the other. The
cut scenes move the lips and blink by swapping heads; in play the face is still,
as the game's own is.

## One of your own

A file in the folder `models` of a mod is a **shape**, called by its name without
the ending. This is all there is to a mod that draws Orca as Balmung:

```
models/cbu4body.toml
mod.toml
```

```toml
# models/cbu4body.toml
file = "cbu1body"
models = ["MDL_cbu1body"]
```

A shape called as one of the game's files is drawn in place of the body in it,
wherever the game draws that, and the parts beside the body in that file
(Balmung's shoulder plates) are left out. Called as a file and a model of it, with
a `+` between, it takes the place of that model alone: `w011+MDL_w011.toml` is a
sword's.

| key | what it says |
| --- | --- |
| `file` | the file of the disc the models are in: one of `DATA.BIN`, without its ending (`ctu1body`), or a scene's (`str0610e`) |
| `models` | their names, as the file has them. One **body** at most, the model that bends at its bones; the rest are rigid and go with the bone they are on, a head or a hand |
| `[pictures]` | which of the game's pictures its own stand for, by name ([textures.md](textures.md#what-a-picture-is-called)). Where the game's model changes its picture, the shape changes to the one that stands for it, and what a rule says of the game's (`picture`, Kite's outfit) goes for the shape's. One of another file has the file before it: `TEX_ctu1bodyc1 = "str0130e+TEX_ckitbodh2"` |

The shape is fitted by the names of its bones: `OBJ_t2 l thigh` goes where
`OBJ_t0 l thigh` would, whatever the number. A bone the game's model does not have
stays as it stands at the beginning of the scene, on the one it hangs on: that is
how fingers get their pose. A game's model shown in a picture `[pictures]` does
not have, as a foe in another colour, is drawn as it is.

`python3 tools/ccsmodel.py ls "infection.iso::STREAM/STR1E.BIN::str0610e.tmp"`
lists what is in a file.

## Asked for by a script

A shape with another name than a file's waits until a rule asks for it, on the
`draw` hook:

```lua
function draw()
    if this.settings.kite then
        model("ctu1body", "kite")
    end
end
```

is drawn as `models/kite.toml` while that switch is on. A rule's word goes before a
shape's own name, and the shapes of the mods folder before the program's own.
**Settings**, **Models of mods** switches all of them off and on, at once while a
game runs (`mod_models off` in its console).

## For the port

- `piney_mods::models` reads the recipes, `piney_game::figures` makes a `Figure` of
  one from the disc: the file, the places its objects stand in (the scene's first
  frame, whose file has the same name without the `e`; for a file of `DATA.BIN` its
  first animation) and the other pictures.
- Reading a scene's file takes a tenth of a second or two, so it is done on a thread
  as the shape is first to be drawn; until then the game's model is. A run that
  writes pictures waits instead (`Figures::waits`).
- `Canvas::dress` puts figures in the place of a frame's `ModelDraw`s, before either
  renderer looks at them, so both draw them as any other model. The frame itself,
  what the rules see and what a state keeps stay the game's.
- A figure's body is given the matrices of the bones the game gave its own; a rigid
  part gets its bone's, and the lights turned into its own space.
- A bone the game's own model needs larger or smaller than the figure's does is put
  right by the two files' first poses: Balmung's wings are short in his playing model,
  whose bones stretch them 5.6 times.
- The game draws its body in commands of some meshes each: the figure is drawn by
  the one with the body's first, and the others draw nothing.

`the_cut_scenes_models_are_drawn_in_play` draws all six on every disc with both
renderers, and holds the picture to be the game's, byte for byte, with the rule off.
