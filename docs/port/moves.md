---
title: Movements of a mod's, made in Blender or another person's
status: partial
volumes: all
covers: piney_mods::moves (Moves, MoveSets, OwnMoves, Of, move_as), piney_rules Action::MoveAs, piney_world Char::move_as, piney_desktop SceneFile (sets, in_set, clip), piney_glb::moves (read_moves, Move, Moves), piney_glb::write_moving, piney_render::moves (Body), piney_data::anim::write (Clip, remade, stretched), piney_data::archive::Versions, piney_game::moves (with_moves), mods/good-manners, mods/other-schools
worklog: 874, 880
---

# Movements of a mod's, made in Blender or another person's

Not the game's. A [mod](mods.md) can have a character or a monster move otherwise: run,
swing, cast, fall or stand as its author made it in Blender or any program that writes
glTF, or as somebody else in the game does. It is for the bodies the game animates by
bones, 175 on Infection, with their own look or a [model of a mod's](models.md): a movement
is the skeleton's, whatever is drawn on it.

## What there is

Each body has its movements in its own file, called by the file and a word. These are
Kite's, `ctu1run0` and so on:

| | when |
| --- | --- |
| `nut0`, `nut1` | he stands in a field or a dungeon, and what he does when he has stood a while |
| `nut2` | he stands in a town, comes through a gate and goes |
| `nut3`, `nut4` | after 15 seconds in a town, once, and how he stands from then on |
| `run0`, `wal0` | running, walking |
| `atc0`, `atc1` | the two swings of the plain attack |
| `mag0`, `mag1` | spells |
| `ski2`, `ski3`, `ski4` | the arts, by their kind |
| `dmg0`, `dmg1`, `dwn0` | hurt, hurt badly, falling |
| `hac4b` | the bracelet |
| `dgn0`, `dgn1`, `dgr0`, `dgw0` | on a Grunty: standing, standing a while, running, walking |

Everybody who can be in the party has the first seventeen (`cbu4atc0` is Orca's first
swing), but for the Wavemasters, who have `mag2` and `mag3` and no arts. The bracelet and
the Grunty are Kite's alone. All eighteen have the same 25 bones, and some have more, for
hair, a cape or wings.

| class | files |
| --- | --- |
| Twin Blade | `ctu1body` (Kite) to `ctu3body` |
| Blademaster | `cbu1body` to `cbu5body` |
| Heavy Blade | `chb1body`, `chb2body` |
| Heavy Axeman | `cha1body`, `cha2body` |
| Long Arm | `cla1body`, `cla2body` |
| Wavemaster | `cwm1body` to `cwm4body` |

What a body has is in its `.glb` ([below](#one-made-in-blender)), and in the log when a
mod asks for one that is not there.

## Another person's

No program is needed for this. A file in the folder `moves` of a mod, called as the body's
and ending in `.toml`, says which movement is to go as which:

```toml
# moves/ctu1body.toml: Kite runs as a Heavy Axeman and swings as BlackRose
ctu1run0 = "cha1body+cha1run0"
ctu1atc0 = "chb1body+chb1atc0"
ctu1atc1 = "chb1body+chb1atc1"
ctu1nut4 = "ctu1nut2"
```

`file+movement` is one of another file, and a movement alone one of the same. Each of his
bones is turned as theirs of that name is; the joints stay his, so he keeps his size, and
his hips are as much higher or lower as his legs are longer or shorter. What they have not,
his belts, goes on as it did. It is as long as theirs is, and their steps, their sounds and
**the moment the blow lands** come with it: a Heavy Blade's swing is a slower one.

With a body for each class ([models.md](models.md#a-look-for-every-class)) that is a class
to look at: `models/ctu1body.glb` in plate, and `moves/ctu1body.toml` with the seventeen
of `chb1body`. What lies in `moves` itself is so for as long as the game runs; for one that comes
and goes there are [sets](#sets-chosen-while-the-game-runs).

## One made in Blender

1. In a new file in Blender set the **Frame Rate** to **30** (Output Properties), as the
   game counts its movements so. Do that first: on the way in what is there is laid out on
   the frames there are. At Blender's own 24 it looks much the same, but all 22 of Kite's
   come back a little other than they went, and each then takes the place of the game's.
2. Write the game's models out (`--export-models`, [models.md](models.md#one-made-in-blender))
   and import the body, `ctu1body.glb`. Its movements are in it, each an action called as
   the game calls it. Choose one in the Action Editor and change it, or make another and give
   it the name of the one whose place it is to take.
3. Export as **glTF Binary (.glb)** with **Animation** on, under the body's name, into the
   folder `moves` of a mod:

   ```
   moves/ctu1body.glb
   mod.toml
   ```

What holds:

- **A movement takes the place of the game's of that name.** What Blender hangs on a name
  does no harm (`ctu1run0.001`). One whose name the body has not is told in the log, with
  those there are.
- **What you leave alone stays the game's.** All the movements may be in the file: one that
  goes as the game's goes is not touched.
- **It is as long as you make it**, two minutes at most. Whether it goes round (running,
  standing) or ends (a swing) is as the game's was. So are its steps, its sounds and the
  moment a blow lands: they come as far into yours as into the game's. In a swing of 20
  frames whose blow landed at the tenth, yours of 40 lands it at the twentieth.
- **He goes where the game takes him.** What moves him over the ground is not the
  movement: run on the spot, as the game's do.
- **Bones are found by their names**, and what counts is how far each is from its rest
  pose. The model beside them is not looked at, and may be left out of the file: as may
  every bone that does nothing of its own. One that is not there goes on as the game has
  it, on the bones that are; one that is there and lies still, stays still. So the back and the
  head by themselves are a nod, on legs that do what the game has them do.
- **With the hips in it he stands where your file has him**, on the ground of your scene, and
  not where the game's movement has lifted him to.
- A bone's place, its turn and its size are read, straight from key to key, held, or by a
  curve. Shape keys and what hangs on constraints are not: have Blender sample those
  (**Always Sample Animations**, on as it comes).

`mods/good-manners` was made from nothing: a skeleton of nineteen bones called as his are, no
body, and one movement, `ctu1nut3`. When Kite has stood a while in a town he bows, where the game
has him jump on the spot. A `.toml` beside its `.glb` has him walk as Elk.

What a `.toml` says goes before a `.glb` of the same mod, and a later mod before an earlier
one, movement by movement. **Everybody with that body** moves so: a townsman who looks like
Orca runs as Orca does. The log has a line of what a body moves by, and one for what
was wrong (`piney-apples-data/logs`). Mods with movements are read as the program starts.

They are the game's movements that `--export-models` writes: work on them, and do not hand
a file on that has them in it. Before you give a mod to others take out what you have not made.

## Sets, chosen while the game runs

A folder in `moves` is a set, with the same files in it. Nothing of it is seen until a rule asks
for it by the folder's name:

```
moves/heavy_blade/ctu1body.toml
moves/drunk/ctu1body.glb
moves/drunk/cbu4body.toml
```

```lua
function settings_changed(e)
    move_as(0, "heavy_blade")
end
```

`move_as(member, set)` is for one character, by their number, and any hook can say it. It holds
until a rule says otherwise, with `move_as(0, nil)` the game's own; until the rule is off; or until
another save is loaded, so say it at `settings_changed`, which comes then too. Of two rules that
speak of one character the last to speak has it.

- **He goes over at once.** Standing or running he goes on in the other movement as far into it as
  he was. A swing, a spell or a fall he has begun he ends first, as he began it: the blow of it
  lands when it was to.
- **What a set does not name goes on as before**: as the mods' `moves` have it, or the game.
- A set is for the bodies that are named in it. Somebody whose body is not moves as before.
- Sets of one name are one, whichever mods they are in, a later mod's movement before an
  earlier's. A name no mod has is told in the log, with those there are.
- A state kept while a set was on goes on with the mod gone.

What he wears, the weapons he can hold and his arts are his class's still, which a rule can change
as well: [classes.md](classes.md).

`mods/other-schools` has four sets and one setting: Kite moves as a Heavy Blade, a Blademaster, a
Heavy Axeman or a Long Arm. Its other rule makes him one.

## For the port

- The body's file is changed as the archive reads it, and everything that plays a clip plays
  the new one: `piney_game::moves` is a `Versions` of the archive
  ([files.md](files.md)), made once for a file and kept. A mod's own version of the file
  comes first, and the movements go into that.
- `piney_data::anim::remade` writes a clip's chunk again (`0xcccc0700`: its object, its
  frames, a record of every object a frame, the notes) and puts it where the old one was.
  Nothing in a file says where something else in it is, so what comes after may move. A
  clip is found by its object and played by its frames, and a state file has both.
- A set is the whole file made again, and its clips stand behind the file's own in
  `SceneFile::anims`, all of them for each set, in the file's order. So a clip of a set is the
  game's place for it and so many files on (`SceneFile::in_set`), its name is the game's, and what
  asks for a clip by its name need not know. `Char::move_as` chooses, each frame before anything
  moves; a place past the end, of a set that is not there now, is the file's own
  (`SceneFile::clip`).
- `piney_render::Body` goes between the two: the matrices of a body's nodes frame by frame,
  and those of a shape's bones. An author's is taken by how far a bone is from its rest, so
  that it does not matter how a program turns a bone at rest; another body's by the bones'
  own turns, which the game's have alike.
- A clip's records do not name the bones but objects of the clip's own that are there for them
  (`ExtObj`), so a bone's record is the one that comes to it (`Track::target`). A second for the
  same bone would be another bone to the game, on nothing.
- A bone whose next one up is not in the author's file goes with that one as the game moves it,
  and from there as far as it goes in the file from the next that is. The two bones that carry
  the hips, `OBJ_trall` and `OBJ_t0`, are the exception: what they do in the game's movement is
  no part of an author's who has moved the hips and left them out.
- What another body's hips do is made larger or smaller by how high the two have them over their
  feet at rest, and then the whole is set down so that his feet are at their lowest where theirs
  are: legs of another build, bent alike, do not end alike.
- A joint that never moves by more than 0.2 mm on the bone it is on, in the body and not in the
  file, stays where the body has it: so a skeleton of other lengths keeps the body's joints.
- A movement is the game's where no bone of it is further than 0.05 units and 0.002 of an
  axis from where the game has it at any frame.

`what_was_not_changed_is_the_games` writes four bodies of every disc out, reads them back and
holds the file to be the disc's, byte for byte. `a_movement_made_is_the_one_played` puts one of
Kite's in the place of another and finds each joint within 0.2 units of there.
`another_ones_movement_is_his` has him run as a Heavy Axeman and swing as BlackRose, every bone
turned as theirs. `he_nods_on_his_own_legs` and `he_bows_where_he_stands` are the two rules for
bones that are not there. `a_set_is_chosen_while_he_moves` holds the stride and the swing on every
disc, and `a_rule_has_him_run_by_a_set` has a rule do it in a town, gets him to the same places as
ever, and goes on from a state with the mod and without.
