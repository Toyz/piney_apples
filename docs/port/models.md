---
title: Models of a mod's, made in Blender or the cut scenes'
status: partial
volumes: all
covers: piney_mods::models (Models, Recipe, Shape, OwnFile, Picture), piney_glb, piney_game::extra::models (--export-models), piney_render::shape (shape_of, Figure::of, Figure::shape), piney_render::rest, piney_render::figure (Figures, Figure, Places, Likeness), piney_render::canvas::figures (Dressed, Wardrobe), piney_game::figures, piney_stream::load::by_name, piney_data::scene::Scene::first_places, piney_rules::Look (Model, Beside), piney_render::Looks (models, beside), the mod_models setting row, mods/cutscene-models, mods/wooden-swords, mods/buckler, mods/straw-hats
worklog: 825, 828, 829, 830, 831, 833, 835, 837, 848, 851, 854, 855, 856, 860, 869, 873
---

# Models of a mod's, made in Blender or the cut scenes'

Not the game's. A [mod](mods.md) can have a character, a monster or a weapon
drawn as another model: one of the author's own, made in Blender or any program
that writes glTF, the one the game's cut scenes have, or any other on the disc. It
moves as the game moves its own, on the same bones, with the same weapon in the
hand; nothing but the picture changes. Both renderers draw it. Or a model is drawn
[beside the game's](#a-hat-a-pair-of-wings) and leaves it as it is: a hat, a pair of wings.

## Cut scene models

The program brings one such mod, **Cut scene models**, off until it is switched
on (the launcher's **Mods** page, or `rule cutscene_models on` in the console).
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

## One made in Blender

1. Write the game's models out, to begin from:

   ```
   piney-apples --start 1 -- --export-models my-models
   ```

   `my-models` has every character and monster that bends at its bones, 176 of them on
   Infection, on its skeleton and with its pictures: `ctu1body.glb` is Kite. The folder
   `parts` in it has what does not bend, 7,462 of them: weapons, chests, portals, pieces
   of the towns. The folder `cutscenes` has the six finer people of the cut scenes, on the
   skeletons they have in play and with their heads, hands and fingers, each called as the
   one it can take the place of. `piney-game --iso infection.iso --export-models my-models`
   does one disc. They are the game's: work on them, and do not hand them on.
2. In Blender, **File**, **Import**, **glTF 2.0**. Kite is 1.6 m high, stands on the ground
   and looks straight ahead, so that the one side can be made from the other. Change what
   you like, or put a model of your own on the skeleton.
3. **File**, **Export**, **glTF 2.0**, as **glTF Binary (.glb)** and without
   compression, under the same name, into the folder `models` of a mod:

   ```
   models/ctu1body.glb
   mod.toml
   ```

   ```toml
   api = 1
   name = "My Kite"
   ```

That is a whole mod. A `.glb` is drawn in place of what the game calls so: `ctu1body`
is the body in that file, `cwdhsw02+MDL_cwdhsw02l` one rigid model of a file, here the
left one of a pair of blades.

What holds for a model that bends:

- **Its bones are found by their names.** Leave those as they are, `OBJ_t0 l thigh` and
  the rest; `.001` after one does no harm. How a bone is turned does not matter. One the
  game's body does not have, for a hat's feather or a coat's tail, stays as it stands on the
  one it is on; or, where it shares its skin with bones the body has, goes with those.
- **The joints are the game's**, since what it holds and where it steps are too. Fit
  the model to the skeleton and not the skeleton to the model; a child's body on Kite's
  bones is drawn out to them. And leave the skeleton in the pose it came in as its
  rest pose.
- **Every part is on a bone**: by its weights, or an object put on a bone whole.
- It has 256 bones at most. Its own animations and shape keys are not read:
  [how it moves](#how-it-moves) is the game's.

And for any model:

- A material's colour, its picture (PNG or JPEG, up to 8192 a side), whether it is cut
  out or blended by its alpha and whether the picture repeats are what counts. Light,
  fog and colour are the game's own, so metal, roughness and glow are not read. Both
  sides of a face are seen.
- A picture may repeat as often as you like over a mesh, but six times at most over one
  triangle: cut a large floor up.
- A material can have one of the game's own pictures, read from the player's disc: name the
  file and the picture with a `+` between, `town01+TEX_sr1roa1` for the cobbles of Mac Anu,
  and other words beside it if you like (`town01+TEX_sr1roa1 Stone`). So a new house is of
  the same stone as the old ones, a texture pack changes both, and no picture of the game's
  is in your mod: write the model out with **Images** set to **None**. `--export-textures DIR`
  writes them to work with ([textures.md](textures.md)). Where the disc has not that
  file, as another volume's may not, the material's own colour or picture is seen.
- **Light can be painted on**, as the game's own houses have theirs: at the corners, and no
  other light falls on them. Yours is lit as people are, unless its material has the word
  `Unlit` in its name (`town01+TEX_sr1roa1 Unlit`) or is of the kind glTF calls so
  (`KHR_materials_unlit`). What is painted at the corners, a Color Attribute in Blender,
  is times the picture, lit or not: in the Shader Editor multiply the picture's colour by
  the attribute's (**Mix Color**, **Multiply**) into the material's Base Color, or Blender
  leaves it out. White is the picture as it is. A house beside the game's wants the walls
  in the shade at about half, as those of Mac Anu are. On a body that bends the
  corners' colours are not drawn.
- A rigid one goes where the game puts its own: a sword has its grip where the other
  has it.
- The file is 64 MB at most. The shadow on the ground stays that of the game's.

When the game shows a body in another picture, Kite in green, a foe in the colour of
its stronger kind, the shape changes to its own picture of that name if it has one,
and stays as it is if not. The exported file has them all, but Blender writes no picture
that is on no material. So put it beside the model, and say what it stands for in a file
of the same name ending in `.toml`:

```toml
# models/ctu1body.toml
file = "ctu1body.glb"

[pictures]
TEX_ctu1bodyc1 = "green.png"
```

`file` may be any `.glb` of the folder, so that several shapes can be made of one. What is
wrong with a model is in the log (`piney-apples-data/logs`), and the game draws its own.

## How it moves

There is nothing to animate. A model that bends goes on the skeleton it was exported with and
does whatever the game has that body do, each bone by its name: Kite's runs, swings, casts and
falls as Kite does. An animation made in Blender is left out of it, and does no harm in the file.

These are the movements in Kite's file, each called `ANM_ctu1` and what is below:

| | when |
| --- | --- |
| `nut0`, `nut1` | he stands in a field or a dungeon, and what he does when he has stood a while |
| `nut2`, `nut3`, `nut4` | the same in a town |
| `run0`, `wal0` | running, walking |
| `atc0`, `atc1` | the two swings of the plain attack |
| `mag0`, `mag1` | spells |
| `ski2`, `ski3`, `ski4` | the arts, by their kind |
| `dmg0`, `dmg1`, `dwn0` | hurt, hurt badly, falling |
| `hac4b` | the bracelet |
| `dgn0`, `dgn1`, `dgr0`, `dgw0` | on a Grunty: standing, standing a while, running, walking |

Everybody who can be in the party has the first seventeen in a file of their own
(`ANM_cbu4atc0` is Orca's first swing), but for the Wavemasters, who have `mag2` and `mag3` and no
arts. The bracelet and the Grunty are Kite's alone. All eighteen have the same 25 bones, and
some have more, for hair, a cape or wings.

| class | files |
| --- | --- |
| Twin Blade | `ctu1body` (Kite) to `ctu3body` |
| Blademaster | `cbu1body` to `cbu5body` |
| Heavy Blade | `chb1body`, `chb2body` |
| Heavy Axeman | `cha1body`, `cha2body` |
| Long Arm | `cla1body`, `cla2body` |
| Wavemaster | `cwm1body` to `cwm4body` |

So a blow lands when it always did, whatever the model looks like. A movement can be changed
only the long way, in a version of the whole file ([files.md](files.md)), for which there is no
editor. Movements out of a `.glb`, and one person's for another, are not there yet.

## A look for every class

Kite as a Heavy Blade or a Wavemaster is a body for each and a rule that chooses. Put
each on his skeleton in Blender ([above](#one-made-in-blender)) and give it a name that is none
of the game's files':

```
models/heavy-blade.glb
models/wavemaster.glb
classes.lua
mod.toml
```

```toml
api = 1
name = "Kite's classes"

[[rule]]
id = "kite_class"
name = "Kite's classes"
about = "Kite is dressed as the class you choose"
script = "classes.lua"

[[rule.setting]]
name = "class"
label = "Kite looks like a"
help = "what Kite is dressed as; he fights as he always does"
choice = [
    { name = "twin-blade", label = "Twin Blade" },
    { name = "heavy-blade", label = "Heavy Blade" },
    { name = "wavemaster", label = "Wavemaster" },
]
```

```lua
function draw()
    local class = this.settings.class
    if class ~= "twin-blade" then -- as that he is the game's own
        model("ctu1body", class)
    end
end
```

The rule is switched on, and the class chosen, on the Mods page. To see it work before anything is
modelled, let the disc's own people stand in: `models/heavy-blade.toml` with `file = "chb1body"`
and `models = ["MDL_chb1body"]` is BlackRose. What he fights with is still the Twin Blade's: his
class decides the weapons and the armour he can wear, and no rule changes it yet. A weapon can be
given another look ([below](#a-weapon-with-a-look-of-its-own)).

## A thing that stands somewhere

`put_spot({ who = "post", model = "signpost" }, place)` puts a shape into the world by
itself, where the game has nothing: [spots.md](spots.md#something-that-stands-there). For
that it needs no name of the game's. A `.glb` stands on the place as it stands on Blender's
grid: the origin is the place and what is solid is round it, its front is -Y, and a metre is
100 of the game's units, so that Kite is 1.6 high. Bones it need not have; if it has any
it stands as they rest. One can walk on it and up its stairs, too
([spots.md](spots.md#solid-by-its-shape)).

One of the game's own goes too, by a file that names it: a weapon, a part of a town, a
chair out of a cut scene:

```toml
# models/blade.toml
file = "cwdhsw02"
models = ["MDL_cwdhsw02l"]
```

As such a one was made to stand somewhere on its own map, it is put with its middle over
the place and its lowest point on the ground. A piece of a town or a dungeon that is to be
where it is there has `in_place = true` in its recipe, and is put at `{ x = 0, y = 0, z = 0 }`
with `turn = 0`: so [mods/lia-fail](../../mods/lia-fail) has the disc's hill, unseen, under
the one that is drawn, where it leaves the town as the disc has it.

## A hat, a pair of wings

A shape that says what it is `on` is in nobody's place. It is drawn beside each of the
game's models it names, on their bones, and they are drawn as ever:

```toml
# models/straw-hat.toml
file = "straw-hat.glb"
on = ["ctu1body", "chb1body"]
```

`mods/straw-hats` is that, for everybody who can be in the party and wears no helmet. Its
`.glb` has a skeleton of one bone, `OBJ_t0 head`, and the hat on it: a shape needs only the
bones it is on, and the number in the name is of no matter. To make one, import a body
`--export-models` wrote, put the new object on its skeleton, throw the body away and
export; or make a bone of that name where the joint is. It goes with the bone as it would
at rest, so one hat sits right on all heads: the joint is some 0.2 m under the top of each.

It stays with a body that another shape stands for, the cut scenes' Kite too, and is
drawn once however many mods name the body. A thing `on` a rigid model, a ribbon on
`cw1hsw00+MDL_cw1hsw00`, needs no bones: it goes where the model goes.

## For one alone

A person or a foe of a mod's own can have a shape that nobody else gets:
`put_person{ model = "scarecrow" }`, `put_foe{ model = "chief" }`
([people.md](people.md#a-model-of-their-own), [foes.md](foes.md#what-can-be-its-own)).
Give the shape a name that is none of the game's files', or it stands for that one too.

## A weapon with a look of its own

Many weapons of the game share a file: the Basic Sword is `cw1hsw00`, and so are six
others. So what one of the party holds goes by its place in the game's tables as well,
`weapon2.0` for the first of the swords, and that goes before the file's name. With a row
of your own for it ([tables.md](tables.md)) that is a weapon nobody has seen:

```toml
# tables/infection/sword.toml
[battle.weapon2.77] # the list ends at 76
like = 0            # Basic Sword
name = "Glass Sword"
```

and `models/weapon2.77.glb`. The game's file, here `cw1hsw00`, is still where the trail of
a blow comes from, so choose one of about the same length. A pair of twin blades is two
models of one file, and each hand has a name: `weapon1.82+MDL_cwdhsw02l.glb` and
`weapon1.82+MDL_cwdhsw02r.glb`.

A row has another number on another disc. `mods/wooden-swords` shows how one mod serves all
eight: its rule looks for the row and asks for the look of it (`model`, below). It is a pair
of practice swords made in Blender, with their numbers, a skill of their own and the rule
that gives them to Kite. With **Every pair of wood** on, all twin blades look like them.

## Armour that is seen

The game shows no armour: the numbers change, and Kite looks as he did. A mod can show it.
Each piece one of the party has on goes by its place in the tables, as a weapon does:
`head.12`, `body.3`, `arm.67`, `leg.0`, in the lists `battle.head`, `battle.body`,
`battle.arm` (the hands') and `battle.leg` ([tables.md](tables.md)).

As there is nothing to take the place of, a model called so is drawn beside whoever wears
the piece, on their bones, as a [hat](#a-hat-a-pair-of-wings) is: `models/arm.67.glb` is a
whole shield. It comes and goes as the piece is put on and taken off, on Kite and on
everybody else in the party. For several pieces that look alike, say so in a recipe:

```toml
# models/kettle-hat.toml
file = "kettle-hat.glb"
on = ["head.4", "head.5", "head.21"]
```

A piece that changes how somebody looks altogether, a suit of plate or a robe, stands in the
place of their body while they have it on. That is a model for each body, called as both:
`models/body.12+ctu1body.glb` is Kite in it, `body.12+chb1body.glb` BlackRose. Whoever has
none looks as ever. Where two pieces would each have a body of its own, the body armour's
holds, then the head's, the hands' and the legs'; and any of them goes before a model of the
body itself, the cut scenes' Kite too. `on = ["head.4+cbu4body"]` is a helmet beside Orca alone, for a
head the common one does not fit. What is for one body goes before what is for everybody:
Orca has that helmet on, and not `models/head.4.glb` as well.

`mods/buckler` has a row at the end of the hands' list on every disc, which the game never
had, a round shield made in Blender on one bone, `OBJ_t0 l forearm`, and the rule that gives
one to Kite. Its number is not the same on every disc, so the rule finds the row by its name
and asks for the look of it: `wear("arm." .. n, "buckler")`, [below](#asked-for-by-a-script).

The people of the towns wear nothing the tables know. Someone of a mod's who looks like a
member ([people.md](people.md)) has on what that member has.

## One of the disc's

A file in the folder `models` of a mod is a **shape**, called by its name without
the ending. One ending in `.toml` can also be made of the disc's own models. This is all
there is to a mod that draws Orca as Balmung:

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
a `+` between, it takes the place of that model alone: `cw1hsw00+MDL_cw1hsw00.toml` is a
sword's.

| key | what it says |
| --- | --- |
| `file` | the file of the disc the models are in: one of `DATA.BIN`, without its ending (`ctu1body`), or a scene's (`str0610e`) |
| `models` | their names, as the file has them (Elk's is `MDL_wm1body` in `cwm1body`; a name that is not there gets a line in the log with those that are). One **body** at most, the model that bends at its bones; the rest are rigid and go with the bone they are on, a head or a hand |
| `on` | the files and models of the game's, or the pieces of armour, it is drawn [beside](#a-hat-a-pair-of-wings), and then in the place of none |
| `[pictures]` | which of the game's pictures its own stand for, by name ([textures.md](textures.md#what-a-picture-is-called)). Where the game's model changes its picture, the shape changes to the one that stands for it, and what a rule says of the game's (`picture`, Kite's outfit) goes for the shape's; where it changes to one that is not named here, the game's model is drawn. With none named at all, the shape keeps its own. One of another file has the file before it: `TEX_ctu1bodyc1 = "str0130e+TEX_ckitbodh2"` |
| `[ground]` | what is solid of it where a thing is so [by its shape](spots.md#solid-by-its-shape), by the names of its materials |
| `fenced` | `true`: nobody goes over the edges of what is solid of it [into nothing](spots.md#solid-by-its-shape) |
| `gaps` | where it is not fenced, a list of `{ x, y, within }` |
| `in_place` | `true`: a thing of the disc's is as far from where it is put as it is from the middle of its own map, and not with its middle there |

The shape is fitted by the names of its bones: `OBJ_t2 l thigh` goes where
`OBJ_t0 l thigh` would, whatever the number. A bone the game's model does not have
stays as it stands at the beginning of the scene, on the one it hangs on: that is
how fingers get their pose. If some of its vertices are on bones the game's has too, it goes
with those, as the middle row of Balmung's feathers does with the rows beside it. A game's model shown in a picture `[pictures]` does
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

is drawn as `models/kite.toml` while that switch is on, and `model("ctu1body", false)` leaves
it out. The game asks again where it may be answered
otherwise: in another place, which `e.at` has, or once something in `this.saved` or `this.run`
has changed. `wear("ctu1body", "straw-hat")` has a
shape worn in the same way, without an `on`, and every one that is asked for is: so a hat
can be a switch, or what is found in a chest. Both take the name of a
[weapon](#a-weapon-with-a-look-of-its-own) or a [piece of armour](#armour-that-is-seen) as
well. A rule's word goes before a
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
- Someone's own (`ModelDraw::shape`) is said by the draw itself, for the models of the
  body's file: `Layers::in_shape` around a person's or a foe's draw. It goes before what
  the rules and the mods have for the file.
- A weapon's place in the tables is `ModelDraw::item`, which `Body::equip_weapon` gives its
  models from `chara::body::Weapon`; the wardrobe (`names_of`) asks for it before the file.
- What somebody wears is `ModelDraw::wears`, on the models of the body's own file.
  `Body::equip` reads it from the save with the weapon as a character is made, and
  `World::change_equip` as the Equipment menu or a gift changes it. The wardrobe asks for
  each piece with the body's file (`names_of`) before the file; a piece alone
  (`pieces_of`) is only ever beside.
- One worn (`Figures::beside`, `Looks::beside`) goes after what stands for the model, or
  after the model itself, in the same place of the frame, and asks for no picture of the
  game's: it is what it is, whatever the body shows.
- A figure's body is given the matrices of the bones the game gave its own; a rigid
  part gets its bone's, and the lights turned into its own space.
- A bone the game's body has not is put, each frame, where the vertices it shares with the
  others are, by the same fit that finds a body's rest (`piney_render::rest::met`, over sums
  made once, so that it costs the same for any number of vertices).
- A bone the game's own model needs larger or smaller than the figure's does is put
  right by the two files' first poses: Balmung's wings are short in his playing model,
  whose bones stretch them 5.6 times.
- The game draws its body in commands of some meshes each: the figure is drawn by
  the one with the body's first, and the others draw nothing.
- `piney-glb` reads and writes `.glb` as a `Shape`: bones at rest, meshes, materials,
  pictures, metres with Y up. It knows nothing of the game. At rest is where a skin's
  bind matrices put its bones, not where the file's nodes stand, which may be a pose.
- The disc has no pose at rest, only animations. `piney_render::rest` finds it: a
  vertex on two bones is kept in the space of each, and at rest both have it in one
  place. Each bone is turned from the one it is on until what they share meets; one that
  shares nothing keeps the turn its animations agree on most. The whole is then turned to
  have its thighs side by side and put in the middle: how the root stands is the stance of
  an animation, up to 59 degrees round.
- A finer body has the playing one's joints down to the hands, the feet and the head, for
  what those hold, touch and wear. The ankle is as far over the toes as in its own skeleton
  (Kite's, Balmung's and Helba's are lower), and what hangs loose, ears, hair, belts, wings
  and fingers, is where it has it, turned as the body's.
- A finer body has no animation in play to find its rest by. `Figure::shape` writes it as it
  is drawn on the game's body at rest, so that it comes back as exactly that.
- `piney_render::shape` makes a `Shape` of a body at rest, with the rigid parts on its
  bones, and a `Figure` of a `Shape`. The figure's vertices are kept in its bones' spaces
  as the game's are. A bone's space is the game's node's turned by what lies between the
  two at rest; if that is a turn by right angles for most, as for our own skeleton in
  whichever way a program names its axes, it is taken as exactly that.
- Texture coordinates of such a mesh are finer than the game's 4096 to a repeat and
  signed (`Mmat::fine`, 8192), and its pictures are RGBA with levels of their own
  (`File::own`).

`every_body_stands_as_it_did` writes all 176 bodies of Infection out, reads them back
and poses both in the first frame of each of their animations: of 3.9 million vertices
half are within 0.003 of where the game has them, and 99 % within 1.5, of Kite's 160.
What is off is on two bones, whose two places the file has as one.
`a_model_comes_back_as_it_was` holds the pictures of five people on every disc to it, the
game's and the finer ones, and with `PINEY_MODELS` and `PINEY_FINER` folders of what Blender
wrote instead.

`a_hat_is_worn_beside_the_body` puts the hats on, on every disc with both renderers: on those
named and on nobody else, on the finer bodies as on the game's.

`armour_of_a_mods_is_seen` puts the buckler on in the Equipment menu, on every disc with both
renderers: by its rule, by its name and in Kite's place, and not with another piece on.

`the_cut_scenes_models_are_drawn_in_play` draws all six on every disc with both
renderers, and holds the picture to be the game's, byte for byte, with the rule off.
