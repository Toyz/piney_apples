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
  and pad logs hold. No clock, no dice of its own, no files but the mod's.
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
   as one `.zip` in the folder; each mod with a switch of its own on the Rules page.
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
6. **The world** (worklog 810, 813 to 820). What a portal brings out, what a chest holds, which
   foes an area has; a foe, a chest or a portal put somewhere in a field or a dungeon;
   people of a mod's own, in towns too: a look, the story's characters' as well, a name,
   lines to say, a choice to answer, goods to sell and trades to make;
   spots a rule is told of as the player comes and goes, and things to examine; a foe of a
   mod's own name, size, colour, numbers and spoils, with a pace, a sight, spells and
   blows of its own, and where one fell; what three
   keywords make: the kind of field, its weather and time, its level and its dungeon; the
   fog of a place, its sky and the light on who stands there; music of the mod's own for a
   place and its battles, and sounds it plays when it wants, from where it wants.
   Still to come here, a step each:
   - what stands about: a map's own objects put, moved and taken away;
   - a boss's numbers, which each of its forms takes anew;
   - what waits on a dungeon's last floor: the statue, its chest, a boss of the mod's own.
7. **Files of the disc.** Any file of `DATA.BIN` in a mod's own version by its name
   (models, maps, animations), and the tools' ways in and out of them.
8. **Making one.** Scripts read again while the game runs; a mod begun from a template;
   the names for an editor's completion. What a script prints and where it fails shown
   in the game's console as it happens, not in the log alone; a line can be a warning
   (`print` is always one of information), and a table is printed with what is in it.

A step of its own beside these: **what a button is shown as.** A mod asks which key the
player has for a button of the pad and which of the two was used last, and has it drawn
as a key's cap with a text or as a picture of its own, in the windows (`DispButton`, the
menus' sheet) and within texts (`%5` to `%8`, the font's) alike. The port brings no such
mod.

Another: **voices for lines that have none**, asked for by a player for the people in
the Root Towns. A mod's `sounds` stand for recordings the game has; a walking PC's line
has none (`TalkMenu` opens it with voice group -1, where the few who speak have theirs by
`ccCheckVoiceGrp`). Two parts:

- a recording for a line of text: named after the line as it is on the disc, so that it
  goes with a translation too, played as that window opens and ended as it closes or
  goes on. For all that is said in a window: people in town, merchants, the party's talk,
  an event's messages without a voice. The tools write the list to record from, each line
  with its speaker and the name its file needs.
- a hook for a line said (who, which, where), at which `play_sound` can play whatever the
  rule wants heard with it; and a way to have that as loud as the player has the voices.

After these: drawing and menus on the desktop and the title screen, which have
none of steps 4 and 5, and the parts of the game's own pages (Items, Status,
Equipment, the shops) to move and hide as those of the display are.

Scripts of the story's events are a step of their own once these stand
([event-language.md](event-language.md)).
