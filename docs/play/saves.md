---
title: Saves, settings and updates
status: solid
volumes: all
covers: piney-apples-data, the memory card, the Settings and Mods pages, the import from PCSX2, the Saves page, updating
---

# Saves, settings and updates

Where everything is kept, how to bring saves over from PCSX2, and what an update does.

## The folder

Everything piney apples makes is kept in one folder beside it,
`piney-apples-data` (beside the `.AppImage` file for the AppImage): the
game it builds, your memory card, the settings, the logs and the list of
your discs. Nothing goes anywhere else. To move it, move both; to remove
it, delete both.

- **Saves** go to one memory card shared by all four parts,
  `piney-apples-data/memcard/slot1`, one folder per part
  (`BASLUS-20267DOTHACK` is Infection's). To keep them somewhere else, such
  as a folder a sync service backs up, use **Settings**, **Save folder**,
  **Change**. If the old folder has saves, it offers to copy them over; the
  originals stay where they are, and a folder that already holds saves is
  never overwritten. **Reset to default** goes back.
- **Settings**: the Settings page has a section each for Display
  (fullscreen, render scale, picture shape, HUD size, minimap size (a share of the
  HUD's, or its own), draw distance, vsync, the frame rate cap, TV softening, the picture's
  position), Sound (the volumes, stereo or mono, the voices' language), Controls (vibration, the camera controls, the
  field camera, invert camera Y for the third person and the eye view apart, each stick's sensitivity and dead zone, the mouse camera),
  Keyboard (a key for every button, how far the stick keys push), Gameplay (the movies' text, the Data Drain movie, the
  town map, the loading time between areas), Saves and Updates. Each row
  says what it does, with a switch, choices side by side, a slider or
  arrows. With a pad or the keys, up and down move between rows, left and
  right change the value, A switches it and B goes back to the pages.
  The sections are listed under Settings in the column: one jumps there,
  and the one you are reading is marked as you scroll.
  Each section's **Reset to defaults** asks before it resets. While a game
  is running its settings wait (it keeps its own copy); Saves and Updates
  can change any time. The game's own settings live in
  `piney-apples-data/settings.toml`, and each part's Option menu changes
  the same values.
- **Mods**: your own mods first (**Open mods folder** is where they go), then
  those that come with piney apples, such as Dungeons remember, Helba's mail
  or Fortune Wire at hand, then the cheats. Each has a switch and a line
  saying what it changes; click one for its settings. With all of them off it
  plays as the PS2 game did; a change takes effect the next time a game starts.
- **Logs**: each game, build and launcher run writes a log to
  `piney-apples-data/logs` (Logs and help, **Open logs folder**).

## From one part to the next

A part's clear data carries into the next as on the PS2: save after the
ending's staff roll, then choose CONVERT on the next part's title and the
cleared save. Leave the earlier part's folder where it is; the next part
reads it there, and needs no save of its own first. Copying slot files
into another part's folder does not convert them.

![Settings after a jump to Updates: Gameplay, Saves and Updates, Updates marked in the column](../images/launcher/settings-more.png)

## Saves from PCSX2

Saves from PCSX2 can be brought over. On the Library page, **Import
saves** beside a part's Play brings that part's saves; Settings > Saves
has **Import from PCSX2** for every part's (so does the button beside
Play .hack//). Both open a list of the PCSX2 memory cards found on the
computer, each with the parts' saves it holds. piney apples looks in
PCSX2's own `memcards` folder (Windows: `Documents\PCSX2\memcards`;
Linux: `~/.config/PCSX2/memcards`, or the Flatpak's under
`~/.var/app/net.pcsx2.PCSX2`; macOS:
`~/Library/Application Support/PCSX2/memcards`) and in a portable PCSX2's
folder beside piney apples or in Downloads, Desktop, Games or Documents.
In Desktop Mode **Choose a file...** or **Choose a folder...** takes any
other: a `.ps2` card, a folder memory card, one exported save folder such
as `BASLUS-20267DOTHACK`, or a single slot file. The card's saves are
then shown beside yours, slot by slot, with each one's name, level and
play time: pick the ones to bring and the slot each goes to (A and
Left/Right on a pad), or **Bring everything** to take the card's save
folder in place of yours. Your other saves stay where they are. Before
anything is written it says what comes and which of your saves it
replaces; those are kept in a `backup-...` folder beside the save folder. Only the North
American discs' saves are recognised, and only those of the parts you
have built. Importing waits while a game or a build runs.

A single slot file (`dhdata01` to `dhdata12`) shows as used only through
its entry in its folder's index file, so copying the file in by hand
leaves it "unused"; the import writes that entry for it. A later part's
slot file is imported from that part's Import saves (its size does not
say which part it is).

## Editing a save

The **Saves** page edits a save. Pick a built part and one of its used
slots: the save opens by section (the player's name, play time, gold and
Kite's bracelet; each party member's level, stats and equipment; the bags,
the storage and the key items; member addresses, Other Servers and
keywords). Every value is picked from the game's own names and held to
the range the game itself keeps, and a level, a piece of equipment or an
item changes as the game changes it (a level up's stats, a weapon's
skills). Nothing is written until **Save** lists the changes and you
confirm; the slot as it was is kept in a `backup-...` folder beside the
save folder, and **Revert** puts it back. Saving waits while a game or a
build runs.

## Importing from the console

The game's console (F1 or `` ` ``) imports too: type `import_card` and the
path of any of these. Every part's saves on it come onto the card, and a
later part's slot file is taken as the running part's:

```
import_card path/to/Mcd001.ps2
```

## Updating

Download the new release and put it beside your `piney-apples-data`
(replace the old program, or keep both). On its first start it notices the
game was made by an older version and makes it again by itself. Your saves
and settings are not touched. When a new version is out, the Library
says so at the top, with **Get it** (its release page) and **Skip this
version**. To know, the launcher asks GitHub for the newest release's
number once at start; nothing else is sent and nothing is downloaded.
Settings turns this off ("Check GitHub for a new version at start").
