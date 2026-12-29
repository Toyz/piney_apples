# Lia Fail as a town one can live in

Quarantine's disc has a sixth Root Town, `town06`, that its story shows for one scene with
a fixed camera ([root-towns.md](../docs/engine/root-towns.md#lia-fail-qua)). It is all
modelled: a round plaza with the Chaos Gate in a ring of standing stones, painted towers
about it, a long stair up the hill between trees and lantern statues, and a
second ring on the summit. What it has not is what the scene did not need: a ground (its
`HIT_sr6hit` is one flat square of two triangles, no wall), people, shops, music, a place in
the gate's lists.

The rule **Back to Lia Fail** goes there already. This makes it a town, as a mod the port
brings (as Cheats and Cut scene models are), on hooks any mod has. Nothing of the disc is in
it: its own meshes and textures are read from the player's copy, and what we add is ours.

One worklog entry a step. All six are done (2026-12-28), and what came of them is on
[lia-fail.md](../docs/port/lia-fail.md); what a player says of it decides what is next.

1. **Solid by its shape.** A thing of a mod's own is solid as the model says: what faces up is
   ground, what stands is a wall, and it may be a shape nobody sees. One of the disc's models
   can be, too: with the town's own plaza and hill as ground, everything on them that is a floor
   can be walked to from the gate, the stair and the summit with it (`MDL_sr6flo1`,
   `MDL_sr6obj1` without its leaves). The rim gets a wall of ours. Now one walks off the hill.
2. **The disc's pictures on a mod's model.** A material that names a picture of the game's is
   drawn with it, so that a new wall is of the same stone as the old one and no picture is
   handed on.
3. **Light painted on it.** The towns' houses are not lit: their light is painted at the
   corners (128 is the picture as it is; Mac Anu's are 66 on average, Dun Loireag's 94, Carmina
   Gadelica's 58, and what stands in Lia Fail 119). A new house that is lit as a person is looks
   wrong beside them, so a mod's can be painted too.
4. **Keywords of a mod's own.** The words are a table and the save has room for 480, the disc
   uses 305. A new one has a name and no number
   ([tables.md](../docs/port/tables.md#a-row-by-a-name)), so that it goes with other mods' and a save
   keeps it. The town's own are told by the people who live there.
5. **The city.** A whole town made in Blender on and round what is there, in its style, not a
   few stalls. First all of it in plain blocks, walked through and shown to the user, and only
   then in detail, a quarter at a time:
   - the **plaza**: the Recorder and the Item Shop by the gate, the others at the market;
   - the **west and the east slope**, which are empty grass from the plaza to the summit:
     streets on terraces, houses, some to go into, small stairs between them and the long one;
   - the **summit**: a great stone gate at the second ring that frames the moon;
   - the **south**, over a bridge from the plaza: land the disc does not have, with a quarter
     of its own.

   People who say something and trade, players who come and go by the gate over ways of the
   town's own ([walkers.md](../docs/port/walkers.md)), and areas behind the new keywords.
   In the east a **ranch** with a stable and paddocks: a young Grunty to raise, as in Net
   Slum ([ranches.md](../docs/port/ranches.md)). What becomes of it is kept beside the save,
   whose five growth records (`+0x2194`) are the other towns'.

   The **moon** is a flat card of the disc's, 1,200 to each side and close behind the summit,
   which shows from there and from the new south. It gets a body: a ball of rock with real
   craters, painted by us in the colours of the disc's picture (dark above, black bands with
   glowing edges, pale where it is lit from below), farther off and larger, so that it is as
   big from the plaza as the card is.
6. **How it opens.** After the end a mail from CC Corp: the server is stabilized, its Root Town
   is open again. From then on the gates list it. With the setting "always" it is open at once.

## What the city is made of

Everything wears the game's own pictures, read from the player's copy (step 2), so that it
is of a piece with what is there. A first draft of all of it in those pictures, some 11,600
triangles, was looked at on 2026-12-28.

- **Towers and houses** as the disc's are: eight sides of some 270; to a storey 335 of wall
  (`TEX_sr6obj_8`, one side with the doorway of `TEX_sr6obj_9`, which fills three quarters of
  its picture) and 230 of painted roof (the upper half of `TEX_sr6obj_a`), flared by some 46
  and laid on in three bands at 65 and 165; the next storey 565 up. The disc's have no top. Ours
  get a shingled one, a quarter of Mac Anu's `TEX_sr1roo1`.
- **Stones**: `TEX_sr6obj_5` round a post and, its lower part, along a lintel.
- **Walls and steps** `TEX_sr6obj_1`, **grass** `TEX_sr6obj_4`, **leaves** and trunks
  `TEX_sr6obj_7`, **lanterns** `TEX_sr6obj_b`.
- **Streets** Mac Anu's cobbles (`TEX_sr1roa1`), **stalls and signs** Dun Loireag's cloths
  with the shops' signs on them (`TEX_sr2obj_3`), its planks and crates (`TEX_sr2obj_4`,
  `TEX_sr2obj_2`), **cliffs** Carmina Gade's rock (`TEX_sr3flo1`).

**How large it all is** was wrong in that draft, and one sees it at once beside Kite, who is
160 high. Measured on the disc's towns, by how long a picture lies on their models: Mac
Anu's cobbles 1,209 (the draft had 420), its shingles 907 (346), Dun Loireag's cloths 1,179 (366),
its crates 830 (194), Lia Fail's own walls 335 and grass 834. A doorway is 235 high, a tent in Dun
Loireag 552, a house of some 600 to 800 across. The disc's hill cannot be walked up as it is:
it is a stage set, built smaller towards the top so that it looks higher from the plaza. Its
lanterns are 71, 64, 60, 51 and 36 wide from the first to the last, a storey of its towers 335
below and 256 on the slope, a standing stone 300 by the gate and 150 on the summit. So the city
has a hill of its own, in the place of the disc's (`MDL_sr6obj1`): two streets round it at 450
and 900, the ring of stones at 1,400, the same size all the way up.

A picture of another town's is named with its file. The disc's sky ends at the ground, so
that from the summit and the bridge one looks past its edge: under it goes a floor of dark
cloud of ours.
