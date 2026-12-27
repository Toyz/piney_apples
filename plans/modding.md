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
3. **The game's tables** (worklog 807). A folder `tables` with TOML that names a value by its
   place, `[battle.item_r.0]` `price = 5`: every number, switch and list the port
   reads of the disc (items, weapons, foes, bosses, skills, levels, shops, keywords,
   areas, story dungeons, positions on the menus). Lists can be made longer.
   `--export-tables` writes them all out with the names beside them.
4. **The screen** (worklog 808). A hook for each frame drawn, with what is on it, and
   actions that draw: text, boxes, windows, an item's icon, a picture of the mod's own.
   Parts of the game's own display hidden or moved.
5. **Menus of a mod's own** (worklog 809). A list or a question in the game's windows, opened from
   any hook, the answer told to a hook; a row of its own in PERSONAL.
6. **The world.** What a portal brings out, what a chest holds, which foes an area
   has, as hooks with lists; a thing, a foe or a person with lines of their own put
   somewhere in a town, a field or a dungeon.
7. **Files of the disc.** Any file of `DATA.BIN` in a mod's own version by its name
   (models, maps, animations), and the tools' ways in and out of them.
8. **Making one.** Scripts read again while the game runs, faults on the screen, a
   mod begun from a template, the names for an editor's completion.

Scripts of the story's events are a step of their own once these stand
([event-language.md](event-language.md)).
