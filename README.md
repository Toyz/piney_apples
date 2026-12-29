# piney apples

A native port of the four .hack games for the PlayStation 2 (CyberConnect2 /
Bandai, 2002-2003): .hack//Infection, .hack//Mutation, .hack//Outbreak and
.hack//Quarantine. It is the games' engine rewritten in Rust, and it is made
on your computer from your own discs. Nothing from the games ships with it.

It is not a recompilation, and not an emulator. A recompilation puts a game's
own program through a translator and runs what comes out. Here the engine was
written anew, from what reverse engineering found out about the old one: none of
the games' program code is in it. What it reads from your discs is their data.

![The Library: two parts built, one not built yet, one with no disc](docs/images/launcher/library.png)

| | |
| --- | --- |
| ![The one build, its progress at the top](docs/images/launcher/building.png) | ![The focus, moved by a pad or the keys](docs/images/launcher/pad-focus.png) |
| ![Settings: its sections listed under it in the column, each row a switch, choices or a slider](docs/images/launcher/settings.png) | ![Logs and help: the bug report and the links](docs/images/launcher/help.png) |

## Download

From [the Releases page](https://github.com/Toyz/piney_apples/releases), take
the file for your system (all 64-bit):

- **Windows 10 or 11**: `piney-apples-VERSION-windows-x86_64.zip`
- **Linux and the Steam Deck**: `piney-apples-VERSION-x86_64.AppImage`
- **Linux, as a plain program**: `piney-apples-VERSION-linux-x86_64.tar.gz`
- **Example mods**, for any system: `piney-apples-mods-VERSION.zip`. It is not
  needed to play; what to do with it is in its `README.txt`

macOS has no download yet; it builds from source
([below](#building-from-source)).

The downloads are built from this repository by GitHub, not on anyone's
own computer. Every release after 0.1.15 is signed to say so, and with the
[GitHub CLI](https://cli.github.com) you can check that a file is one of them
and which commit it was built from:

```sh
gh attestation verify FILE --repo Toyz/piney_apples
```

You also need a graphics card with Vulkan or DirectX 12 (most from the last
ten years, with current drivers) and about 2 GB of disk per disc.

## Quick start

1. **Unzip it anywhere you can write**, such as a folder in your home or
   Documents folder (not Program Files). The AppImage needs no unzipping:
   make it executable (right-click, Properties, "Is executable", or
   `chmod +x`).
2. **Run `piney-apples`** (`piney-apples.exe` on Windows, the `.AppImage`
   file on Linux).
3. **Add your discs**: drop the disc images (`.iso`) on the window, or press
   **Add discs** for your system's file dialog. **Scan a folder** adds every
   .hack disc in a folder you pick.
4. **Wait for the build.** Adding discs builds the game: one shared copy
   for all four parts, made from your discs a few minutes per disc, its
   progress in the panel at the top. Discs added while it runs are built
   right after it.
5. **Press Play** on a part's row to start that part. With two or more parts
   ready, **Play .hack//** at the top starts the game's own menu, where you
   pick the part (the four-part selector Outbreak's disc carries but never
   uses).

The launcher works with a mouse, a touch screen, the keyboard (arrows,
Enter, Escape) or a gamepad: the D-pad or left stick moves, A (Cross)
chooses, B (Circle) goes back, L1 and R1 turn the pages.

The launcher's **Database** page looks up what the game's own tables say,
read from your build, one part at a time. Its Items list has every item
and piece of equipment with the two numbers the console's `item` command
takes (`CAT ID`), its name and price; choose one for its description, what
it does (the skill it casts, its stats, who can wear it), where it comes
from (the towns' shops, the areas' treasure lists, trades, what a new game
carries, the story events that hand it over, the Spring of Myst, and a
table of the enemies a Data Drain takes it from) and what
takes it; a weapon or piece of armour also says what the Spring of Myst
gives back for it at each kind of lake, and on which servers and area
levels it knows it. Names in it are links to the item or skill
they name. Pick a part and a category, or just type to search by name or
`CAT ID`; **Copy** puts the console line, such as `item 10 3`, on the
clipboard for the game's console.
Its Keywords tab builds a Chaos Gate address on one of the servers that
part's gate opens (each named by its root town, Δ Mac Anu to Ω Lia Fail),
word A, word B and word C,
each chosen from its list (or a story area's, or a random one), and shows
the area it makes on a server, worked out as the game works it out: the
battle level, element, weather, the dungeon's floors, a table of the
enemies of the field and each floor, a table of what each kind of
treasure box and statue can hold where, a map of the field generated
from the words, and for an area with a lake its Spring of Myst: the kind of
lake, what it does to a weapon and to armour, and how far up each
equipment ladder it knows on that server at that level. The console's `gate A B C` warps there as the Chaos Gate
does. The Skills, Enemies and Characters tabs list the rest: what a skill
does and what gives or casts it; an enemy's level, HP, resistances, its
protect (and the protect defences that decide how fast it breaks), guards,
added effects, what a Data Drain of it can give and where it appears (or
that the game never places it); each
character's class, stats, growth, equipment and what they carry, trade and
want, and after the party the PCs the story's events stand somewhere, with
where each event puts them. The Trades tab lists every PC that trades, where it stands, what it
offers and how it weighs your offer, and the equipment a town may add to a
PC's trade list. The Recent tab follows your play as it happens: where you
are (or were last) and what you did there, newest first (areas entered,
foes fought and beaten, protects broken, Data Drains, items got and from
where, gifts, level ups, saves), each a link to its row: a foe opens
Enemies, an item Items, an area Keywords with the floor you were on marked
in its tables of enemies and treasure. The game writes this to
`recent.jsonl` in its folder (the newest 2000 entries).

The **Achievements** page lists the port's own achievements and which of them
you have: the story's bosses and endings, and what you do in The World in any
part (chests, statues, Data Drains, gifts, levels). The game keeps them as you
play, in `achievements.json` in its folder. It says nothing on the screen when
you earn one unless you turn on **Settings**, **Achievement notices** (or
`achievement_notices on` in the console).

## Steam Deck

1. In **Desktop Mode**, download `piney-apples-VERSION-x86_64.AppImage`
   from the Releases page into a folder of its own, such as
   `~/Games/piney-apples`.
2. Copy your disc images to `~/Downloads`, `~/Games` or an SD card, or add
   them from anywhere with **Add discs** (the normal file dialog).
3. Right-click the AppImage, Properties, Permissions, tick **Is
   executable**. Run it once and add your discs; the game builds by
   itself. The launcher's window opens to fit the Deck's screen.
4. In Steam, **Add a Non-Steam Game**, browse to the AppImage and add it.
   It now starts from Game Mode, where the launcher and the game fill the
   screen and work with the Deck's own controls.

In Game Mode the system's file dialogs cannot be used with the controls,
so **Add discs** becomes **Find discs**: it lists the .hack discs it finds
beside the AppImage, in `~/Downloads`, `~/Games` and your home folder, and
on SD cards and USB drives, and A adds one. If it finds none, copy them
there in Desktop Mode. The save folder can only be changed in Desktop Mode.

To skip the launcher and start a part straight away, give the AppImage
(or `piney-apples`) the launch option `--start N`, with N from 1
(Infection) to 4 (Quarantine), or `infection-jp`, `mutation-jp`,
`outbreak-jp` or `quarantine-jp` for the Japanese volumes. In Steam: the game's
Properties, Launch Options, `--start 1`. It plays as that row's Play does and
ends when the game ends.

![Find discs in Game Mode](docs/images/launcher/deck-find-discs.png)

### Save states, rewind and fast-forward on the Deck

By default: hold the left stick pressed in (L3) and press R1 to save a
state, L1 to load it, Left or Right on the D-pad to choose the slot, or
hold L2 to rewind; hold the right stick pressed in (R3) to fast-forward.

The back grips (L4, R4, L5, R5) are not part of the gamepad Steam gives
the game, so the game cannot see them, but Steam Input can map each one
to a keyboard key or a gamepad button for this game, in its controller
settings in Steam. The easiest setup maps them to keys: **F5** (save),
**F8** (load) and **R** (rewind, held), and the fourth to F6 or F7 (the
slot) or Space (fast-forward). Those keys are the defaults and act on
their own, so nothing else needs changing. To map grips to gamepad
buttons instead, first clear **State hold button** on the Controls page
(the save, load, slot and rewind buttons then act on their own), then
set those rows to the buttons the grips give; L3 and R3 are the only
ones the game never uses.

Every button can be changed with the Deck's own controls: in the
launcher's **Settings**, **Controls**, press A on a button row and then
the button to put there (the one it already has keeps it); move right
to **Clear** to take it off. See [Controls](#controls) and
[docs/port/controls.md](docs/port/controls.md#the-steam-deck).

## Which discs work

Disc images (`.iso`) of the four North American releases, and of the four
Japanese ones:

| part | disc |
| --- | --- |
| .hack//Infection | `SLUS_202.67` |
| .hack//Mutation | `SLUS_205.62` |
| .hack//Outbreak | `SLUS_205.63` |
| .hack//Quarantine | `SLUS_205.64` |
| .hack//Kansen Kakudai Vol. 1 (Japan) | `SLPS_251.21` |
| .hack//Akusei Hen'i Vol. 2 (Japan) | `SLPS_251.43` |
| .hack//Shinshoku Osen Vol. 3 (Japan) | `SLPS_251.58` |
| .hack//Zettai Houi Vol. 4 (Japan) | `SLPS_252.02` |

The Japanese discs play in Japanese, as their own games: Circle confirms and
Cross goes back, and the rules, menus and foes are those of each release.
North American and Japanese discs are built apart, each region's volumes
beside each other; with discs of both, the Library has a switch between
them.

Each disc you add is checked by its own data and named:

| the launcher says | what to do |
| --- | --- |
| This is Mutation (SLUS_205.62). | Nothing: it is in, and the build starts. |
| Needs Infection's disc too | Add Infection's disc as well. Mutation, Outbreak and Quarantine are made with Infection's disc beside them, so the build leaves them out until it is there. Of the Japanese volumes only Zettai Houi (Vol. 4) wants another: Shinshoku Osen (Vol. 3). |
| This is a .hack disc of another region (SLES_...); only North American and Japanese discs work for now. | Use a North American or a Japanese disc. PAL discs are planned. |
| This is .hack//fragment (SLPS_255.27), which is not supported yet. | Nothing yet: fragment comes later. |
| This is not a .hack disc. | Check that you picked the right file. |
| The image looks damaged or incomplete. | Make the image again from the disc; the copy is cut short or unreadable. |

Once a part is built, it plays from the build: the disc images can move or
go. They are wanted again only when an update changes the build's own
file format (rare); an update that only changes the port's data remakes
the game from the build itself.

## Controls

In the game:

| PS2 pad | keyboard | gamepad |
| --- | --- | --- |
| D-pad | arrow keys | D-pad |
| Cross / Circle | Enter / X | south / east button |
| Square / Triangle | A / S | west / north button |
| L1 / R1 | Q / W | shoulders |
| L2 / R2 | 1 / 2 | triggers |
| L3 / R3 | C / V | stick clicks |
| Start / Select | Tab / Backspace | Options / Create (or Start / Back) |
| left stick | (none) | left stick |
| right stick (camera) | I / J / K / L | right stick |
| fast-forward (not the game's) | Space (held) | R3 (held) |
| save / load a state (not the game's) | F5 / F8 | L3 held, R1 / L1 |
| state slot before / after | F6 / F7 | L3 held, Left / Right |
| rewind (not the game's) | R (held) | L3 held, L2 |

The last four rows' keys and buttons can all be changed (below).

**Keys** can be changed on the launcher's **Settings** page, **Keyboard**:
every button and both sticks' four directions, each with its key and a
**Clear**; choose a row (A, Enter or a click) and press the key to put
there. A key already in use moves over, and the other button takes the
old key. **Reset to defaults** puts the table above back. Keys go by
what is printed on them, so on a French keyboard Square is the key marked
A. Escape, F1, F11 and `` ` `` stay the game's own. Mouse buttons are not
bound. Enter is Cross (confirm) and Tab is Start; earlier versions had Z
on Cross and Enter on Start, and Z is now free. Keys you set yourself are
kept, and a default on the same key as one of yours gives way to it.

**Sensitivity**: **Settings**, **Controls** has each stick's sensitivity
(the left stick all the way is Kite running, part-way walking, so less
sensitivity is a slower top speed) and dead zone (for a stick that drifts
at rest), and **Keyboard** how far the left stick's keys push it (less
than 100% walks) and how fast the right stick's keys turn the camera.
**Mouse camera** (off by default) turns the camera with the mouse, with
its own sensitivity and an invert option; the pointer is held and hidden
while the game has the window, and let go for the console, the quit
prompt (Escape) or another window. At their defaults these change
nothing.

**Fast-forward**: hold Space, or press the right stick in and hold it, and
the game runs 3 times as fast (`>> 3x` in the corner) for grinding,
walking and long talks. It is the game as it always plays, only more of
its frames for each one shown: nothing about how it plays changes, and a
pad log made while fast-forwarding replays the same at normal speed. The
sound comes at that speed. **Settings**, **Controls** sets it to toggle
(a press turns it on, the next off), the speed (2x, 3x, 4x, or Max, as
fast as your computer goes, silent), the key and the pad button (R3 by
default; the game never uses the stick clicks, and loses any other button
you choose). It waits while the console or the quit prompt is open.

**Save states**: F5 (or L3 held and R1) keeps the whole running game,
any moment, battle and cutscene included, in the slot chosen; F8 (L3
held and L1) puts it back, and play goes on exactly as it would have.
F6 and F7 (L3 held and Left or Right) choose the slot, 0 to 9. They are
not the game's saves: each volume has its own ten, kept as files in the
port's folder (`states/`), so they are there the next time you play; a
state from another version of the port or another build of the data is
refused, saying why. **Settings**, **Controls** changes the keys and
every pad button: the hold button (L3) and the four it works with, each
set by pressing it on the pad (A on the row, then the button; a button
already used by another of these rows swaps with it). With no hold
button, the save, load and slot buttons you set work on their own, and
the game no longer gets those buttons; ones left at their defaults are
not used then, so clearing the hold button takes nothing from the game.

**Rewind**: hold R (or L3 and L2 on the pad) and the game runs backward
through the last minute of play, `<< 2x` in the corner, faster the
longer it is held, silent. Let go and it plays on from the picture
shown, exactly as loading a state there would. **Settings**, **Controls**
turns it off, sets how far back it goes and how much memory it may use
(256 MB by default; a minute of play takes about 15 to 30 MB, a movie
much more), and changes the key and the button (held with the state hold
button, or on its own when there is none).

**Fullscreen**: F11 or Alt+Enter switches the game between a window and
the whole screen (borderless, on the screen the window is on). The picture
keeps the PS2's 4:3 shape, with black bars at the sides of a wide screen,
and the mouse pointer is hidden. piney remembers the choice, and the
window's size, for next time; **Settings**, **Fullscreen** sets it too. In
the Steam Deck's Game Mode the game starts fullscreen. Escape still asks
to quit and does not leave fullscreen. For one run only, `--fullscreen`
or `--windowed` (Launch Options on Steam, after `--start N --`) overrides
the setting without changing it.

Any gamepad that [gilrs](https://gitlab.com/gilrs-project/gilrs) knows
works (an Xbox pad, and the Steam Deck's controls, which Steam presents as
a gamepad), with its buttons where a DualShock 2 has them. A DualSense or
DualShock 4 is also read directly, by USB or Bluetooth, without Steam or
DS4Windows. On Windows an Xbox pad, and the virtual one Steam Input or
DS4Windows makes, is read directly through XInput. Pads can be plugged in before or after starting. With more
than one connected, the one that last moved is read; a pad Steam or
DS4Windows makes as a copy of another moves with it and is not counted
twice, and a stick or trigger that rests off centre is read from where it
rests, so it does not hold a direction by itself. Escape or the window's close button asks to
quit, with the game, its picture and its sound, stopped while it asks;
F1 or `` ` `` opens the console (`help` lists its commands; `items TEXT`
finds the ids `item CAT ID [N]` takes, by name; `gate A B C` warps to
three keywords' area; `fly` lets you fly through the place you are in and
`solids` shows its floors and walls, [docs/port/eye.md](docs/port/eye.md);
`piney-apples --toolset` is the same in a window with the mouse, for making
mods, [docs/port/toolset.md](docs/port/toolset.md)). Its
history scrolls with Page Up / Page Down, the mouse wheel or its scroll
bar; Tab completes a command and its arguments.

On a console the game softens the picture for an interlaced TV, mixing each
line with the one above. The port shows it sharp, as PCSX2 does by default;
**Settings**, **TV softening** shows it as the console did. The picture's
other settings (the renderer, render scale, picture shape, HUD size, minimap
size, draw distance, smooth far textures, textures and models of mods, sharper
textures, vsync, the frame rate cap), the sound quality and
the sounds of mods are on the Settings page too. The console changes all but the renderer, for the run only:
`deflicker on`, `render_scale N` (1
to 8), `picture_shape wide` (or `stretched`, `4:3`), `vsync off`,
`fps_cap N` (0 for none), `hud_scale N` (0.5 to 1), `minimap_scale N` (0.5
to 1, a share of the HUD size), `minimap_alone on` (its size its own, not a share
of the HUD size), `draw_distance N` (1 to 3, only what is drawn: the
game is the same) and `fullscreen on`; `settings` lists them all as the run
has them. The game itself runs at its own rate whatever these are. A render
scale past the window's own size smooths the picture's edges, and
`smooth_far_textures on` calms the shimmer of far floors and walls.
`mod_textures off` shows the game's own textures where a mod has others,
`mod_models off` its own models, and
`enlarge_textures 2x` (or `4x`) draws the game's own and its text larger, their
edges kept clean. `sound modern` plays the same music, effects and voices with the treble
the PS2's sound chip takes off, and turns the loudest passages down where the
chip cuts them off; `sound classic` is the PS2's. `mod_sounds off` plays the
game's own music and voices where a mod has others. `voice_volume N` and
`ambience_volume N` (0 to 256) are for the voices and for the wind, rain and
other sounds of a place, which the game's own Sound page has no volumes for.

## Saves, settings and logs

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
  (fullscreen, render scale, picture shape, HUD size, minimap size (alone or as a share of the HUD's), draw
  distance, vsync, the frame rate cap, TV softening, the picture's
  position), Sound (the volumes, stereo or mono, the voices' language), Controls (vibration, the camera controls, the
  field camera, each stick's sensitivity and dead zone, the mouse camera),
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

A part's clear data carries into the next as on the PS2: save after the
ending's staff roll, then choose CONVERT on the next part's title and the
cleared save. Leave the earlier part's folder where it is; the next part
reads it there, and needs no save of its own first. Copying slot files
into another part's folder does not convert them.

![Settings after a jump to Updates: Gameplay, Saves and Updates, Updates marked in the column](docs/images/launcher/settings-more.png)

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

The game's console (F1 or `` ` ``) imports too: type `import_card` and the
path of any of these. Every part's saves on it come onto the card, and a
later part's slot file is taken as the running part's:

```
import_card path/to/Mcd001.ps2
```

### Updating

Download the new release and put it beside your `piney-apples-data`
(replace the old program, or keep both). On its first start it notices the
game was made by an older version and makes it again by itself. Your saves
and settings are not touched. When a new version is out, the Library
says so at the top, with **Get it** (its release page) and **Skip this
version**. To know, the launcher asks GitHub for the newest release's
number once at start; nothing else is sent and nothing is downloaded.
Settings turns this off ("Check GitHub for a new version at start").

## Reporting a bug

On the **Logs and help** page, **Copy bug report** puts what a report needs
on the clipboard: the version, your system and graphics card, your discs'
ids, the save folder and the last lines of the newest log, with your home
folder and user name taken out. **Report on GitHub** opens the bug form in
your browser with the same facts filled in. Nothing is sent by the program itself.
Then say which part, where you were, what you did and what you expected.
The build is also in brackets after "Ported by helba" on the disc menu and
in the console's `version` (a 7-digit commit such as `fc82e63`). A
screenshot helps; a recording helps most:

Open the console (F1 or `` ` ``) and type `pad_log`. The game has been
keeping every frame's pad since power-on, so this writes the whole run so
far and keeps recording. It prints where the file went: `padlogs/` in
`piney-apples-data`, next to a `.card` folder with your .hack saves as they
were at power-on (only the saves: nothing else in your save folder). Play until the bug shows, then type `pad_log stop`. Attach
the log and the `.card` folder (zipped) to the issue. `piney-game --replay
FILE` plays the run back exactly, console commands included.

If the game seems to use a lot of memory, type `memory` in the console: it
says what the game holds (its textures and files, the graphics card's
memory it has taken, and which graphics card and driver it is on). Put
that in the report with what Task Manager or your system monitor shows for
piney-apples, and whether the discs were just built.

## If something goes wrong

- **It will not start, or says no graphics adapter**: update your graphics
  drivers. On Linux, install your card's Vulkan driver (`mesa-vulkan-drivers`
  on Debian and Ubuntu, `vulkan-radeon` or `vulkan-intel` on Arch).
- **It says it cannot write beside itself**: it is in a folder you cannot
  write to. Move it (and the AppImage) to one you can.
- **The file dialog does not open**: the launcher says why. Drop the disc
  images on the window instead. On Linux the dialog is your desktop's
  (the XDG file chooser portal).
- **No sound**: the game plays on your system's default output. Check it
  there, and the Option menu's volumes.
- **A gamepad does nothing**: press a button on it; the game reads the pad
  that last moved. The log (and the bug report's Gamepads section, or the
  console's `pads` command) lists every pad seen when it connects: its
  name, ids and how it is read. Send that with the report.
- **More detail**: `PINEY_LOG=debug` makes the game's log say everything
  (or one part, e.g. `piney_world=debug,warn`).

On Linux the program uses only the system's own libraries, which a desktop
already has: the Vulkan loader and driver, Wayland or X11, `libxkbcommon`,
ALSA (`libasound.so.2`, which PipeWire and PulseAudio provide), udev
(`libudev.so.1`, for gamepads) and the C++ library (`libstdc++.so.6`, which
the graphics drivers need too), on glibc 2.35 or later (Ubuntu 22.04,
Debian 12, Fedora 36, SteamOS 3 and newer). The AppImage holds the program
and nothing else.

## Status

**Status: all four parts play from power-on to their endings.** Players
have played each of them through on the port, with no emulator involved:
Infection to its staff roll, Mutation on into its post-game quest,
Outbreak through Gorre and its ending, and Quarantine through Corbenik, the
ending and its credits. Thanks to everyone who played it and reported what
they found, among them ThreePendant, shugo21-bit, CrackedPixel and
dothacknetwork: their bug reports and pad recordings drove most of the
fixes.

| part | disc | where it stands |
| --- | --- | --- |
| .hack//Infection | `SLUS_202.67` | The whole story, its bosses, the ending, the staff roll and the save after it |
| .hack//Mutation | `SLUS_205.62` | The whole story (all 16 events), its bosses (Innis, Magus, Cubia), the ending, and the post-game quest; carries Infection's clear data |
| .hack//Outbreak | `SLUS_205.63` | The whole story (all 19 events), its bosses (Fidchell, Cubia, Gorre), the ending and staff roll; carries Mutation's clear data |
| .hack//Quarantine | `SLUS_205.64` | The whole story, its bosses (Macha, Tarvos, Cubia, Corbenik in all three forms), the ending and its own credits; carries Outbreak's clear data |

It is still a work in progress: some side events are not finished yet, and
bugs turn up as people play. What is still missing is listed in
[GAPS.md](GAPS.md), and the known bugs in [BUGS.md](BUGS.md).

## Not an emulator

An emulator runs the PlayStation 2's code: it imitates the console's
processors and the game runs as it did on the hardware. This project runs
none of that code.

- **What runs** is the engine rewritten in Rust, part by part: the game
  loop and its tasks, the event-script interpreter, the battle rules and the
  AI, the Chaos Gate's area-word generator, the fields, dungeons and Root
  Towns, the menus, the ALTIMIT desktop, the in-engine cut scenes, the
  sound driver and synthesizer, and the movie decoder. The picture is drawn
  with wgpu from the port's own draw lists, and the sound is mixed by the
  port.
- **How we know it matches.** Each part is checked against the game's own
  code: the original functions are run one instruction at a time in a
  small interpreter written for this project, and the port has to give the
  same results. More than 1,200 tests, and 85 harnesses that run the
  game's own functions beside the port's, hold it to that.
- **What it reads** is your discs, once. `piney-build` reads them into a
  build and generates the tables the engine needs from the discs' own
  executables. During play nothing from the PlayStation 2 runs, and no BIOS
  is needed.

## What owning the engine gives you

The games' systems become ordinary source code, so you can read them, change
them and build on them. You do not have to patch a binary.

**Today:**

- **One program for all four parts.** One build holds your discs and one
  memory card serves all four parts. It opens on the four-part selector
  that Outbreak's disc carries but never uses.
- **Every Root Town from any disc.** The console's `town N` reaches Mac
  Anu, Dun Loireag, Carmina Gadelica, Fort Ouph and Net Slum from any part,
  and on Quarantine Lia Fail as well.
- **Cheats by the pad.** Switch on **Cheats in PERSONAL** on the launcher's Mods page
  and the PERSONAL menu has a row for them: god mode, any item, gold, levels, anyone in
  the party, keywords, foes and boxes put before Kite, and the way to any town or
  keywords. It is a mod, off until you want it, and yours to change:
  [docs/port/cheats.md](docs/port/cheats.md).
- **A console** (F1 or `` ` ``) into the running game. It has god mode, items
  (`items TEXT` finds their ids) and gold, warps to any town, and any character into the party whatever
  the story says. It also sets event flags and the bracelet's infection,
  and restarts the game at any story event (`help` lists them all).
- **A scriptable, repeatable game.** The same input gives the same game.
  - `--pad-log FILE` records your pad from power-on, or type `pad_log` in
    the console at any time to write the run so far and go on recording;
    `--replay FILE` plays either back.
  - `--press` scripts button presses and `--console` scripts console commands.
  - `--mode story:N` starts at story event N.
  - `--shot` and `--webp` capture frames and video without a window.

  The test suite plays the story this way and checks what the game draws
  and plays.
- **Dungeons that remember** (the launcher's Mods page; off by default). A
  random dungeon left before its Gott statue is opened keeps its opened
  chests, broken objects and cleared portals for the next visit, so gating
  out and back in no longer refills them. The memory is kept beside the
  save, never in it: [docs/port/no-cheese.md](docs/port/no-cheese.md).
  It is a rule on the port's rule hooks, as Helba's mail is
  ([docs/port/rules.md](docs/port/rules.md)).
- **Mods.** Rules of your own, written as small scripts in Lua or Rhai in a
  folder beside the program: a script is told when something happens in the
  game and answers with something to do. They work in every volume, and with
  save states and the rewind. How to write one, with every hook and action:
  [docs/port/mods.md](docs/port/mods.md), the whole guide to read and search at
  [imoq.dev/modding](https://imoq.dev/modding); some to start from: [mods/](mods).
  They can draw on the screen too, and move or hide parts of the game's display:
  [docs/port/screen.md](docs/port/screen.md). And they can have menus of their own
  and rows in PERSONAL: [docs/port/menus.md](docs/port/menus.md). They can choose an
  area's foes and what a portal brings out, and put foes, chests and portals of their
  own in the world: [docs/port/encounters.md](docs/port/encounters.md). There can be
  [people](docs/port/people.md) of a mod's own to talk to, with the looks of
  someone in the game or a model of their own, and with
  [things to sell or trade](docs/port/counters.md), [foes](docs/port/foes.md) with names
  and numbers of their own, [spots](docs/port/spots.md) to find and models of their
  own standing there, whole [areas](docs/port/areas.md) behind three keywords, and the
  [fog and light](docs/port/air.md) and [music](docs/port/music.md) of a place, and a
  town can have [a map of its own](docs/port/town-maps.md). The
  buttons in the game's texts and windows can be shown as
  [the keys you play with](docs/port/buttons.md), or as anything else.
  A mod can also bring textures, PNG files of any size drawn in place of the
  game's own; `--export-textures` writes yours out to begin from, and
  `--convert-textures` makes a mod of a texture pack for PCSX2:
  [docs/port/textures.md](docs/port/textures.md). And it can bring sounds,
  recordings (FLAC, Ogg, MP3 or WAV) played in place of the game's music and
  voices; `--export-music` and `--export-voices` write yours out:
  [docs/port/sounds.md](docs/port/sounds.md). The people in the towns, who have no
  voices, can be given some: `--export-lines` writes the list to record from:
  [docs/port/voices.md](docs/port/voices.md). Or it can translate the game:
  `--export-text` writes all it says into files that translators' tools read:
  [docs/port/text.md](docs/port/text.md). Or it can change what the game is made of,
  what a foe has and an item costs and a shop sells: `--export-tables` writes all
  of it out to look up: [docs/port/tables.md](docs/port/tables.md). Or it can bring
  models made in Blender, a character, a monster or a sword drawn in place of the
  game's, or a hat for one, on its bones: `--export-models` writes yours out as
  `.glb` files to begin from, with their movements: [docs/port/models.md](docs/port/models.md).
  Those can be made anew, or be another person's:
  [docs/port/moves.md](docs/port/moves.md). Or any
  other scene file of the disc in its own version, a map or an animation, handed on
  as a small patch: [docs/port/files.md](docs/port/files.md).
- **Fortune Wire at hand** (the Mods page; off by default). The action
  button on a trapped chest with a Fortune Wire in the bag uses the wire
  first, as the Items menu would, so the trap never goes off; the chest
  then opens as a disarmed one. Without a wire it opens as ever.
- **Glows fade in fog** (the Mods page; off by default). On the PS2 a
  far-off glow, such as one of Net Slum's lamps, shows as a pale square in
  the fog; with the rule on it fades into the fog instead.
- **Upgrade hints** (the Mods page; off by default). In the menus,
  equipment better than what a party member wears is green, and on the
  status page a worn piece is orange when the bag holds a better one. Its
  options say what better means (the higher level, or the stronger stats),
  whether the lists of everyone's items are coloured too, and whether a
  lesser piece is marked.
- **Portals shown** (the Mods page; off by default). A field's map shows
  its magic portals without a Fairy's Orb. By its option a dungeon's map
  shows those of the floor's rooms you have not entered yet, too.
- **Fairy's Orb on arrival** (the Mods page; off by default). Entering a
  field or a dungeon's floor uses a Fairy's Orb from the bag by itself, if
  the map has anything left to show. Its options say where (fields,
  dungeons or both) and how many orbs to keep.
- **Infection limit** (the Mods page; off by default). Data Drain raises
  the infection as ever but never past 99 %, or a lower limit you set, so
  SYSTEM ERROR never ends the game.
- **Keep attacking** (the Mods page; off by default). Kite goes on attacking
  the foe in his reach while the attack button is held. By its option one
  press starts it, and the next one or the end of the fight stops it.
- **Cleared areas** (the Mods page; off by default). The Chaos Gate writes
  an area's words in green once you have opened every chest in its dungeon,
  on one visit or over several, and beaten its boss. Its options count the
  magic portals too, and show the areas with something left in orange.
- **Unlisted areas** (the Mods page; off by default). Sixteen areas have
  words that no mail, no board and no one in the games ever tells. Once you
  have been through a Chaos Gate a mail from Helba arrives, and reading it puts
  those your servers can reach on the Word List.
- **Later Grunties** (the Mods page; off by default). The Grunty Flute asks
  which of your Grunties comes, as from Mutation on, in Infection too. And in
  Infection and Mutation, Triangle in the saddle sends a Grunty to the nearest
  food, dungeon or magic portal, whichever its kind has a nose for, as from
  Outbreak on. Each has a switch of its own.
- **Quiet finds** (the Mods page; off by default). What a chest, a jar or a
  Data Drain gives is told by a line at the side of the screen, with the item's
  icon, and play goes on; the games stop there and wait for the button. A full
  bag still asks. By its option the story's gifts are told so too.
- **Quick slots** (the Mods page; off by default). Sixteen places for items,
  skills and orders to the party: hold L1, R1, L2 or R2 and press a face
  button. Do that over a row of the Items or the Skills menu, of CHAT or of a
  member's own skills to put it there, again to take it away, and in play to
  use it. The slots of the button you hold are shown at the side, and by its
  option nothing asks for the target.
- **More room at Elf's Haven** (the Mods page; off by default). It keeps 300
  kinds of item, or 150 to 950, where the game stops at 99. A PS2 save has places
  for 99, so what is past them is kept in the port's own file beside the save
  (`dhdataNN.rules`): take that file along when you copy a save by hand.
- **Shops sell what you sold** (the Mods page, under Cheats; off by default).
  Sell a shop anything, and from then on the shop for its kind has it in every
  town, as many as you like, for three times its price or what you set.
- **Back to Lia Fail** (the Mods page; off by default). Quarantine's disc has a
  sixth Root Town, which the story shows for one scene and never opens again.
  With this the Chaos Gates go there once the story is over, or always, by its
  option, and CC Corporation writes to say so. It is a whole city: two streets
  round the hill and a stone gate on top of it, a market over the bridge, all the
  shops, a Grunty Ranch, players who come and go with the best gear of the
  game, people who know keywords no disc has, and a map like the other towns'.
  Or have it as the disc does, an empty plaza and a hill to walk up. The disc has
  no music for it: choose which town's plays there, or none.
- **Take the lead** (the Mods page; off by default). Hold L2 and press Triangle
  in a field or a dungeon to play as the next of your party: you walk, fight and
  use their skills, and Kite follows and fights on his own. The name of the one
  you play is yellow. Kite is back by himself for the story's scenes, in towns,
  and when they fall. Both buttons can be changed.
- **Kite's outfit** (the Mods page; off by default). Kite wears the green he
  begins in all through the game, or the red one from the start, on the field
  and in the menus. Its options turn the outfit to any colour. The films stay
  as they are.
- **Cut scene models** (the Mods page; off by default). Kite, BlackRose,
  Balmung, Mia, Elk and Helba look in play as they do in the cut scenes, which
  have finer models of them: five to eight times the triangles, with fingers and
  a face. Each has a switch. It is a mod, and any mod can have the game's models
  drawn as others: [docs/port/models.md](docs/port/models.md).
- **Experience** (the Mods page, under Cheats; off by default). Every foe
  felled gives twice the experience, or anything from none to ten times as
  much, by its setting.
- **Walk through walls** (the Mods page, under Cheats; off by default). No
  wall stops Kite, in towns, fields and dungeons.
- **Kite's later drains** (the Mods page, under Cheats; off by default).
  Drain Arc, 2128 Drain and Drain Heart, which Kite's bracelet grows into in
  Mutation, Outbreak and Quarantine, are there in every volume, each with a
  switch of its own: from the start, or after as many drains as those volumes
  ask.
- **A viewer** (`piney-viewer`) for every scene on the discs: models,
  animations, towns as they are assembled, and any dungeon or field from
  its seed. `--anime mag2` starts on an animation by part of its name, and
  H takes away the largest piece, such as the sky round a boss.
- **Unused content, reachable.** Outbreak's unused cut scenes play with
  `--mode loose:STREAM/STRT.BIN:N`. The earlier builds of the later towns
  left in Infection's executable are documented.
- **Documentation for everyone.**
  - [docs/](docs/README.md) is the reference for the formats and the engine.
  - [WORKLOG.md](WORKLOG.md) records how each piece was worked out.
  - `piney-build --export-symbols DIR` writes the function and data names of
    all four executables for other reverse engineers.

**Possible because of it** (not done yet):

- Changing the rules in code: the battle, the AI, items and skills, the
  area words, the story's events. The event scripts already have a
  readable text form of their own.
- Fixing the originals' bugs, or keeping them. Either way it is a choice
  made in code.
- Drawing beyond the PS2, such as other resolutions and aspect ratios,
  since the picture is the port's own.
- Running on any platform that Rust, wgpu and cpal reach.

## For developers

The port is a Cargo workspace under [`crates/`](crates/):

| crate | what |
| --- | --- |
| `piney-data` | the disc: ISO 9660, the `DATA.BIN` gzip archive, CCSF scene files - textures, palettes, models, clumps, animation playback - and the engine's generators (towns' placement tables, dungeons, fields) |
| `piney-viewer` | every `DATA.BIN` scene textured, posed and playing, towns as their placement tables assemble them, generated dungeons and fields, with mouse, keyboard or a gamepad; `--shot` renders one to PNG without a window |
| `piney-input` | the pad as `ccPad::Read` reads it: held, pressed, released, repeat, the stick as a direction |
| `piney-controls` | the host's controls as the PS2 pad: the gamepads as one source (gilrs's pads, its own HID reading of Sony's, the report descriptor parsed, and its own XInput reading of Windows's Xbox-type pads, merged so one pad seen twice is one, through a guard that counts only movement from where a control rests), the keyboard through its bindings, the rumble |
| `piney-render` | what the game asks to be drawn: one frame as it hands it to the GS (primitives, model draws, run-time textures, blend and test state), the files it names, and the `Renderer` trait |
| `piney-glb` | models as `.glb` files, the binary glTF that Blender and others read and write: bones, meshes, materials and pictures both ways, for mods |
| `piney-render-classic` | the renderer that draws those frames as the GS does, on wgpu, in the game's 512 x 448 frame buffer |
| `piney-render-modern` | the renderer that keeps the meshes on the graphics card and runs VU1's programs there, for the same picture; not yet the default (`--renderer modern`) |
| `piney-game` | the game from power-on: the title with its movies and intro stream, New Game, the desktop with the game's own event scripts, the Root Towns, fields and dungeons, their cut scenes, voices and sound; modes on the game's own frame clock, pad or keyboard in, GS frames out |
| `piney-world` | The World: the Root Towns, fields and dungeons as their tasks run them, the camera, the characters, the party and its AI |
| `piney-battle` | the battle's rules: stats, hits, skills, items, conditions, the enemies' and members' AI, Data Drain |
| `piney-effect` | the effects: skills, spells, transfers, the particles |
| `piney-fieldui` | the field's menus and HUD |
| `piney-sound` | the game's sound up to the SPU2's registers: sound effects and the sequenced music through ports of the IOP's MIDI sequencer and hardware synthesizer, `BGM.BIN`'s streams and the voices, the `AudioBackend` trait; cpal output or headless WAV |
| `piney-sound-classic` | the backend that plays those registers as the SPU2 does, mixing at 48 kHz |
| `piney-sound-modern` | the SPU2's voices heard clearer: band-limited interpolation, volumes that slide, a limiter in place of clipping; not the default (`--sound modern`) |
| `piney-desktop` | the ALTIMIT desktop (`DESKTOP.PRG`) as a state machine: the opening, the main screen, the mailer, News, Accessory, Audio and Data (saving to a memory card), the event scripts' message windows and the START menu |
| `piney-demo` | the title screen (`DEMO.PRG`) as a state machine: the memory-card check, the logo movies and intro stream, the menu (New Game, Load, Option), and New Game's hand-off to the desktop |
| `piney-toppage` | THE WORLD's top page: the board, the news and the log in |
| `piney-mpeg` | the PSS movies: our own MPEG-2 decoder and the IPU's colour conversion, every picture exact against ffmpeg, and the movies' SPU2-format sound |
| `piney-event` | the event scripts: our own instruction set and its text form, the scripts and messages read from the disc and converted without loss, and the interpreter checked against the game's own code |
| `piney-achievements` | the port's own achievements: sets of them as data, asked after each thing that happens in play, and the player's list of those earned |
| `piney-rules` | the port's rules that may change play: hooks with plain views, actions back, each rule's state kept in a sidecar beside the save, in save states and the rewind; the twenty-one bundled ones |
| `piney-stream` | the in-engine cut scenes (`ccRequestLoadStream`): a stream's files read from `STREAM/*.BIN`, its scenes built and played frame by frame as the game's `InitScene` / `DecodeFrameSection` do them, pad in, draw list and PCM out |
| `piney-launcher` | `piney-apples`, the player's program: a GPUI window over the builder and the game, one portable executable that keeps everything beside itself |
| `piney-build` | one game from your discs: the disc images' files cut into chunks, each kept once and zstd-compressed, into a build `piney-game` finds by itself; the port's data generated from the discs into it |
| `piney-gen` | the table generator: each volume's engine tables read out of its executable through Infection's DWARF types, into the build; the carry that finds Infection's globals in the later volumes; and the symbol transfer that names the stripped executables |
| `piney-derive` | `#[derive(Load, Store)]` for the tables' types: the build's files read by the game and written by the generator in one field order |
| `piney-eemu` | the EE interpreter the checks run the game's own code in |

```
cargo run --release -p piney-viewer -- town01
cargo run --release -p piney-viewer -- --dungeon 1234,0,5
cargo run --release -p piney-viewer -- --field 777,2
cargo run --release -p piney-game -- --mode story:11      # the game at story event 11
cargo run --release -p piney-sound-classic --example render -- desktop 50 out.wav
cargo run --release -p piney-stream --example stream_shot -- --stream 2 --frame 600 --out stream.png
cargo test --workspace      # the checks; the disc tests need the images under work/
```

For the checks and the tools, put your disc images in `originals/`
and extract them under `work/` (both are ignored by git), then make their
tables with `cargo run --release -p piney-gen -- gen`: of the discs that are
there, all eight or fewer. After a `git pull` that changes the tables the
checks say so, and the same command makes them again.
[docs/](docs/README.md) is the reference: what the formats are and how the
engine works, with an honesty status on every page.
[WORKLOG.md](WORKLOG.md) is how each piece was worked out.

The worklog is kept with [cairns](https://github.com/Toyz/cairns), which
numbers the entries under `worklog/` and writes `WORKLOG.md`. You need it
only to write or check entries, not to build or play:

```sh
curl -fsSL https://raw.githubusercontent.com/Toyz/cairns/main/install.sh | sh
# or: brew install cairns
# or: cargo install --git https://github.com/Toyz/cairns cairns
cairns new "A short title" --area world --body - < entry.md
cairns check
```

[CONTRIBUTING.md](CONTRIBUTING.md) says what a pull request must keep and
how to report a bug.

### Building from source

macOS has no prebuilt program: build it here (Windows and Linux can too).
You need Git and Rust (the current stable version).

- **Windows**: install [Git for Windows](https://git-scm.com/download/win)
  and run `rustup-init.exe` from [rustup.rs](https://rustup.rs). When it asks,
  let it install the Visual Studio C++ build tools. Use the commands below
  in PowerShell or the "Developer PowerShell".
- **Linux**: install Git, a C compiler, `pkg-config`, and the ALSA (sound),
  udev (gamepads) and xkbcommon / Wayland / X11 (the launcher's window)
  headers, then Rust from [rustup.rs](https://rustup.rs):
  - Debian, Ubuntu, Mint: `sudo apt install git build-essential pkg-config libasound2-dev libudev-dev libxkbcommon-dev libxkbcommon-x11-dev libwayland-dev libx11-xcb-dev libvulkan-dev libfontconfig-dev`
  - Fedora: `sudo dnf install git gcc pkgconf-pkg-config alsa-lib-devel systemd-devel libxkbcommon-x11-devel wayland-devel vulkan-loader-devel fontconfig-devel`
  - Arch: `sudo pacman -S git base-devel alsa-lib systemd-libs libxkbcommon-x11 wayland vulkan-icd-loader fontconfig`
  - then: `curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh`
- **macOS**: run `xcode-select --install`, then install Rust from
  [rustup.rs](https://rustup.rs).

```sh
git clone https://github.com/Toyz/piney_apples.git
cd piney_apples
cargo build --release
```

The first compile takes a while. The programs end up in `target/release/`
(`.exe` on Windows). `piney-apples` is the player's program described
above: copy it anywhere you can write and use it the same way. The
developers' programs are `piney-build` and `piney-game`:

```sh
# Linux and macOS
target/release/piney-build ~/isos/infection.iso ~/isos/mutation.iso
target/release/piney-game           # the four-part selector; --volume 1 (2, 3, 4) for one part

# Windows (PowerShell)
target\release\piney-build.exe "D:\isos\infection.iso" "D:\isos\mutation.iso"
target\release\piney-game.exe
```

`piney-build` tells the discs apart by their contents, checks every file
it reads, and keeps the game in the port's folder, which `piney-game`
finds by itself: `~/.local/share/piney/game` on Linux, `%APPDATA%\piney\game`
on Windows, `~/Library/Application Support/piney/game` on macOS
(`$PINEY_HOME` moves it). Given another disc later, it keeps the ones
already in. Saves go to `memcard/slot1` and the options to `settings.toml`
beside `game`. `piney-game --iso path/to/infection.iso` plays one image
without a build. After `git pull` and `cargo build --release`, a game that
says `no port data of this version ... run piney-build again` is remade by
`target/release/piney-build` with **no arguments**, from the discs already
in it. `piney-game` takes the settings' flags too, each for that run only
over `settings.toml` and never written back: `--fullscreen`, `--windowed`,
`--render-scale N`, `--hud-scale N`, `--draw-distance N`,
`--smooth-far-textures`, `--renderer modern`, `--sound modern`, `--no-vsync`, `--fps-cap N`, `--deflicker`, `--dvd [SPEED]` and `--voice en|jp` (`--help`
lists them, from the same table the Settings page reads).
`--import-card PATH` copies PCSX2's saves onto the card.

### Tools

The reverse engineering started on a machine with no tools for it, so they
are written here as the work needs them, under [`tools/`](tools/), in Python
with nothing outside the standard library:

| tool | what it does |
| --- | --- |
| `tools/iso.py` | list, extract and cat files from an ISO 9660 DVD image; map an LBA back to a file |
| `tools/elf.py` | the EE executable: headers, sections, symbols, reads by VA |
| `tools/mips.py` | R5900 instruction decoder: base MIPS, EE extensions, MMI, FPU, VU0 macro mode |
| `tools/image.py` | the program image: main plus one overlay, symbols and relocations; a stripped volume's `.syms` sidecar |
| `tools/disasm.py` | disassemble a function or range, exact xrefs from the relocations |
| `tools/fold.py` | functions folded into statements with their members' names, and two discs' versions of them compared |
| `tools/fdtbl.py` | the DATA.BIN index compiled into the executable; `check` verifies it against the archive |
| `tools/gzarc.py` | list, cat and extract the sector-aligned gzip archives (`DATA.BIN`, `STREAM/*.BIN`) |
| `tools/ccs.py` | CCSF scene files: header, name table, objects, chunk walk |
| `tools/dwarf1.py` | the DWARF 1 debug information: functions, types, globals, lines, per-unit headers |
| `tools/demangle.py` | CodeWarrior C++ symbol demangler, works like c++filt |
| `tools/ccstex.py` | textures and palettes out of CCSF files, as PNG |
| `tools/ccsmodel.py` | models out of CCSF files as Wavefront OBJ, optionally posed from an animation or a cutscene frame |
| `tools/areas.py` | the Chaos Gate keywords, the story areas, and the area generator reproduced exactly |
| `tools/tables.py` | any global table decoded through its DWARF type: enemies, skills, items, equipment, bosses |
| `tools/sound.py` | sound banks, voice lines, streamed music and cutscene audio, through the game's own indexes |
| `tools/scei.py` | Sony's SCEI .hd / .sq sound-bank formats |
| `tools/adpcm.py` | PS-ADPCM decoder |
| `tools/midi.py`, `tools/hsyn.py` | models of the IOP's MIDI sequencer and hardware synthesizer, checked against the modules |
| `tools/irx.py` | IOP module (.IRX) disassembler: imports, exports, functions |
| `tools/iopemu.py` | IOP modules run in `eemu.py`, the synthesizer's register writes recorded |
| `tools/sound_ee.py` | the game's EE sound code run in `eemu.py`, what it sends to the IOP recorded |
| `tools/wav.py` | WAV writer |
| `tools/vu.py` | VU0/VU1 microcode: labels, disassembly, and the game's model packets built in the interpreter |
| `tools/vif.py` | VIF code streams, DMA tags and GIFtags |
| `tools/evscript.py` | event scripts: list, disassemble with dialogue and voice inlined, survey, check against the game code |
| `tools/dungeon.py` | dungeon layouts from the area seed, reproduced exactly, as ASCII maps |
| `tools/battle.py` | the battle rules reproduced: effective stats, hit and damage, protect break, status, experience, Data Drain |
| `tools/field.py` | field terrain and objects from the area seed, with PNG height maps |
| `tools/anim.py` | Anime chunks evaluated at any time as the game plays them: poses, texture offsets, morphs |
| `tools/png.py` | minimal PNG writer |
| `tools/eemu.py` | a small EE interpreter: runs static initialisers, and game functions to check reimplementations against |
| `tools/font.py` | text rendering: glyph tables, measuring, and strings drawn to PNG as the game draws them |
| `tools/text.py` | the desktop's mail, bulletin board and news text, English or parody |
| `tools/portdata.py` | the port's data files (`work/data`, the build's `PINEY/TABLES`) read back for the other tools |
| `tools/save.py` | the memory-card save as each volume's own code writes it, and the carry-over into the next volume |
| `tools/xfer.py` | code compared across volumes: a body with its address fields masked, the addresses it forms, its opcode shape |
| `tools/docs.py` | regenerate and check the reference index |

## License

The code in this repository is licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE))
- MIT license ([LICENSE-MIT](LICENSE-MIT))

at your option.

Unless you explicitly state otherwise, any contribution intentionally
submitted for inclusion in this work by you, as defined in the Apache-2.0
license, shall be dual licensed as above, without any additional terms or
conditions.

One part is not under them: the 3D models and pictures made for the city of
Lia Fail, in [mods/lia-fail](mods/lia-fail). They may be used in piney apples,
its forks and mods for them, with credit, and nowhere else:
[LICENSE-ART.txt](mods/lia-fail/LICENSE-ART.txt). The mod's scripts and tables
are under the licenses above.

These licenses cover this repository's own work only. The games
themselves, their data, text, art, sound and code, belong to their owners
and are not covered by it. .hack is a trademark of its owners; this project
is not affiliated with or endorsed by CyberConnect2 or Bandai Namco.

### Third-party

`piney-apples` carries the Fira Sans typeface (Regular and SemiBold),
digitized data copyright 2012-2018 The Mozilla Foundation, Telefonica S.A.,
Carrois Corporate GbR and bBox Type GmbH, under the SIL Open Font License
1.1: [crates/piney-launcher/assets/fonts/OFL.txt](crates/piney-launcher/assets/fonts/OFL.txt),
also in each release's `licenses` folder. The Rust crates the programs are
built from carry the licences [deny.toml](deny.toml) allows; CI checks
them. The launcher's Licenses page lists every one with its source and its
licence's text, and each release has the same list as
`licenses/THIRD-PARTY.txt`. One of them, `wayland-protocols-plasma`, is MIT
but is made from KDE's protocol files, some of them LGPL-2.1-or-later.

The Linux AppImage is made with appimagetool 1.9.1 and starts with the
AppImage type2 runtime 20251108 (both MIT, the AppImage project). The
runtime has other libraries built in, libfuse (LGPL-2.1) among them:
[RUNTIME.txt](crates/piney-launcher/appimage/RUNTIME.txt) has their licences
and sources, and is in the AppImage too. The program's icon and the launcher's volume marks are drawn for the project.

### Use of AI

This project is built with AI coding agents: Claude (Anthropic), through
Claude Code. The split is:

**The maintainer (Toyz)**
- defined the system: a port, not an emulator; one core for all four
  volumes; the crates and how they fit; data made from your own discs,
  never shipped;
- defined the rules the work is held to: every behaviour bit-exact to the
  game and checked against its own code; idiomatic Rust; typed tables, no
  byte blobs; no shortcuts or cheats in the tests; unknowns closed, not
  listed;
- set the requirements: what each piece must do, and when it is done;
- understands every piece of the agents' work and can audit any of it: the
  reverse engineering, the code, the tests and the harnesses;
- decides what is worked on and in what order, and what ships;
- plays the port, with a pad, and finds and reports what is wrong;
- triages the players' bug reports on GitHub and hands them on;
- reviews the work and sends it back when it falls short of those rules;
- wrote [cairns](https://github.com/Toyz/cairns), the worklog tool below.

**The agents**
- do the reverse engineering: they read the game's code with the tools
  under `tools/` (which they also wrote) and work out what it does;
- write the port's code, its tests and the harnesses that run the game's
  own code beside it;
- write the reference docs and every worklog entry;
- reproduce reported bugs, fix them, and draft the replies on the issues.

Nothing here is taken on the model's word. Each ported piece is checked
against the game's own code: the original routines run in an EE interpreter
(`piney-eemu`, `tools/eemu.py`) beside the port, and their results are
compared frame by frame or bit for bit. Those comparisons are part of the
test suite. Where something cannot be checked that way, the docs and the
worklog say so.

Keeping that record is what [cairns](https://github.com/Toyz/cairns) is for.
Every unit of work is a numbered worklog entry: what was found, how, what was
checked against the game, and what is still unknown. The [worklog](WORKLOG.md)
is the full history of how the port was worked out, AI included. If you want
to know how something here came to be, or how far to trust it, start there.
