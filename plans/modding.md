# Deep modding

Asked for 2026-12-26 by players and the maintainer: mods of several files, mods
that change what is on the screen, mods that edit the game's own things. What a
mod can do today is in [docs/port/mods.md](../docs/port/mods.md); this is what is
to come, in the order it is built. One worklog entry a step.

## What stays true

- **Generic.** A hook is named for what happens and fires wherever it happens; an
  action is a plain effect. Nothing is made for one mod.
- **Both languages.** What Lua can do Rhai can, with the same names and numbers.
- **Played again the same.** A script's answers depend on what it is told, its
  saved state and its own files and on nothing else, so save states, the rewind
  and pad logs hold. No clock, no files but the mod's, and no dice but the port's,
  which are part of that state (892).
- **Nothing of the game's in a mod.** A mod says what differs. What is exported to
  work from is the player's own disc's and stays with them.
- **Off is off.** With a mod off or taken away the game is the game, and a save
  made with it still loads.
- **A fault is told**, with the file and the line, and never ends the game.

## Steps

1. **Give, take and ask** (worklog 805). Items, gold, stats, keywords; questions
   about the save; the hook for an item used.
2. **Mods of several files** (worklog 806). A script in parts (`require` in Lua, `import` in
   Rhai) within the mod's folder; tables of the mod's own (`read("foes.toml")`, TOML
   or JSON); what a mod needs of another (`needs`) and goes after (`after`); a mod
   as one `.zip` in the folder; each mod with a switch of its own on the Mods page.
3. **The game's tables** (worklog 807, 822). A folder `tables` with TOML that names a value by its
   place, `[battle.item_r.0]` `price = 5`: every number, switch and list the port
   reads of the disc (items, weapons, foes, bosses, skills, levels, shops, keywords,
   areas, story dungeons, positions on the menus). Lists can be made longer: foes, skills
   and equipment of the mod's own, each like one of the game's in what it does.
   `--export-tables` writes them all out with the names beside them.
4. **The screen** (worklog 808). A hook for each frame drawn, with what is on it, and
   actions that draw: text, boxes, windows, an item's icon, a picture of the mod's own.
   Parts of the game's own display hidden or moved.
5. **Menus of a mod's own** (worklog 809). A list or a question in the game's windows, opened from
   any hook, the answer told to a hook; a row of its own in PERSONAL.
6. **The world** (worklog 810, 813 to 822, 835, 839, 842, 843, 845). Done. What a portal brings out, what a chest holds, which
   foes an area has; a foe, a chest or a portal put somewhere in a field or a dungeon;
   people of a mod's own, in towns too: a look, the story's characters' as well, a name,
   lines to say, a choice to answer, goods to sell and trades to make;
   spots a rule is told of as the player comes and goes, things to examine, and things of the
   mod's own that stand about, solid or not; the game's own trees and huts told of and
   cleared away; a foe of a
   mod's own name, size, colour, numbers and spoils, with a pace, a sight, spells and
   blows of its own, and where one fell; how strong any foe is, a boss in each of its
   forms too; how much harm either side does to the other, and each blow told of as it
   lands; what three
   keywords make: the kind of field, its weather and time, its level and its dungeon; the
   fog of a place, its sky and the light on who stands there; music of the mod's own for a
   place and its battles, and sounds it plays when it wants, from where it wants; where a
   dungeon's statue is, for what a mod has wait there.
7. **Models, and files of the disc** ([models.md](../docs/port/models.md)): a mod
   can have a model of the game's drawn as another on the disc, on the same bones, and
   the program brings one that does so with the cut scenes' finer people; or as one of
   the mod's own, a `.glb` made in Blender, and `--export-models` writes the game's
   with their skeletons to begin from; or beside it, on its bones: a hat, a pair of wings.
   Armour, which the game shows of nobody, is seen on whoever wears it once a mod has a model for it.
   A person or a foe of the mod's own can have one that nobody else gets. And any scene
   file of `DATA.BIN` can be a mod's own version ([files.md](../docs/port/files.md)): a map, an
   animation, handed on as a patch.
   Still to come here: the cut scenes' files.
8. **Making one.** Done: scripts are read again while the game runs, by the console's
   `mods reload` or by themselves once saved (`mods watch`); what a script prints and
   where it fails is shown in the game's console as it happens, a line can be a
   warning (`warn`), and a table is printed with what is in it. A mod is begun from a
   template (**New mod** on the Mods page, `--new-mod`), and the names for an editor's
   completion are made from [mods.md](../docs/port/mods.md) itself.

A step of its own beside these, done: **what a button is shown as**
([buttons.md](../docs/port/buttons.md)). A mod says, for each button of the pad, that it is
shown as the key the player has for it, as words or as a picture of its own, and whether
only while the keyboard or a pad is played with. The port brings no such mod.

Another, done: **icons of a mod's own** ([icons.md](../docs/port/icons.md)): a mail's
sender, an item on every page, a row of a menu, a line at the side of the screen, and the
mod itself on the launcher's Mods page.

Another, done: **voices for lines that have none** ([voices.md](../docs/port/voices.md)),
asked for by a player for the people in the Root Towns. A recording for a line of text is
named after the line as it is on the disc, so that it goes with a translation too. It is
heard as the window or the balloon with the line opens. `--export-lines` writes the list to
record from. A script is told of each line (`line_said`) and can have a sound be as loud as
the voices.

Another, done: **orders to the party** ([orders.md](../docs/port/orders.md)), asked for by a
player on the quick slots: what CHAT tells those with Kite, on two buttons and from a script
(`order_party`), given by the code CHAT itself gives it with.

The desktop and The World's title page have both too, step 4's drawings since worklog 846
and step 5's menus since worklog 847.

Another, done: **the game's own pages** ([screen.md](../docs/port/screen.md)). A script is
told which page is up in The World, what its cursor is on and whose it is, and can move or
hide the page and the window at the foot of the screen. The desktop's own pages can be
drawn over, not moved.

Another, done: **things that are solid by their shape** ([spots.md](../docs/port/spots.md)):
one goes up a mod's stair, over its bridge and into its house. It is the first step to Lia
Fail as a town to live in ([lia-fail.md](lia-fail.md)), which a mod's own keywords and a
town of one's own follow. The tool to do all this with a mouse has begun
([toolset.md](toolset.md)).

Another, done: **mods that know of each other**
([mods-together.md](../docs/port/mods-together.md)). A script asks which mods are there and
in what version, calls what another rule offers and gets its answer, whichever of the two
languages each is in, and sends word that any mod may listen to.

Another, done: **what a town lives by**. Players who walk ways of the mod's own
([walkers.md](../docs/port/walkers.md)), lamps that light who stands near them
([spots.md](../docs/port/spots.md)), a young Grunty to raise
([ranches.md](../docs/port/ranches.md)), and keepers with the game's own counters: to sell,
to keep things at Elf's Haven, to save ([counters.md](../docs/port/counters.md)).

Another, done: **rows by a name** ([tables.md](../docs/port/tables.md#a-row-by-a-name)). Keywords,
items, equipment and skills that several mods add beside one another, and a save that keeps
them whichever of the mods are on.

Another, done: **movements** ([moves.md](../docs/port/moves.md)). `--export-models` writes how
each body moves, a mod gives one made in Blender back, and a line of text has somebody move as
somebody else. A mod can have several sets of them, and a script says who moves by which.

Another, done: **another class** ([classes.md](../docs/port/classes.md)). A script makes Kite a Heavy
Blade while the game runs, with its weapons, its armour and its arts, and himself again.

To come next:

- **The steps and the blow of a movement.** A word on where in it they are, for one that is not timed
  as the game's.

- **What a fork had to change the engine for.** A balance pass should be a mod. Most of one
  can be already: the experience a level takes and a foe gives, more of it for foes felled one
  after another or for a place cleared of its portals, less for going round the same area, a
  share for those who stay behind. Since then: how fast a plain attack is swung, with the pause
  after it (`scale_pace`), a part of the display smaller or larger (`size_piece`) and a time to
  count by (`play_time`). Not yet: the turning of the camera, and the pace of the arts, whose
  lights and blows are timed by themselves.

Scripts of the story's events are a step of their own once these stand
([event-language.md](event-language.md)).
