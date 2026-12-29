---
title: Which discs work
status: solid
volumes: all
covers: the four North American and four Japanese discs, and what the launcher says of any other
---

# Which discs work

Eight discs work: the four North American ones and the four Japanese ones.

## The discs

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

## Adding them

Drop the disc images (`.iso`) on the window, or press **Add discs** for your
system's file dialog. **Scan a folder** adds every .hack disc in a folder you
pick. Adding discs builds the game: one shared copy for all four parts, made
from your discs a few minutes per disc, its progress in the panel at the top.
Discs added while it runs are built right after it.

![The one build, its progress at the top](../images/launcher/building.png)

With a pad the D-pad or left stick moves, A (Cross) chooses, B (Circle) goes
back, and L1 and R1 turn the pages; with the keyboard the arrows, Enter and
Escape do.

![The focus, moved by a pad or the keys](../images/launcher/pad-focus.png)

## What the launcher says of a disc

Each disc you add is checked by its own data and named:

| the launcher says | what to do |
| --- | --- |
| This is Mutation (SLUS_205.62). | Nothing: it is in, and the build starts. |
| Needs Infection's disc too | Add Infection's disc as well. Mutation, Outbreak and Quarantine are made with Infection's disc beside them, so the build leaves them out until it is there. Of the Japanese volumes only Zettai Houi (Vol. 4) wants another: Shinshoku Osen (Vol. 3). |
| This is a .hack disc of another region (SLES_...); only North American and Japanese discs work for now. | Use a North American or a Japanese disc. PAL discs are planned. |
| This is .hack//fragment (SLPS_255.27), which is not supported yet. | Nothing yet: fragment comes later. |
| This is not a .hack disc. | Check that you picked the right file. |
| The image looks damaged or incomplete. | Make the image again from the disc; the copy is cut short or unreadable. |

## Once it is built

Once a part is built, it plays from the build: the disc images can move or
go. They are wanted again only when an update changes the build's own
file format (rare); an update that only changes the port's data remakes
the game from the build itself.

## How far each part plays

| part | disc | where it stands |
| --- | --- | --- |
| .hack//Infection | `SLUS_202.67` | The whole story, its bosses, the ending, the staff roll and the save after it |
| .hack//Mutation | `SLUS_205.62` | The whole story (all 16 events), its bosses (Innis, Magus, Cubia), the ending, and the post-game quest; carries Infection's clear data |
| .hack//Outbreak | `SLUS_205.63` | The whole story (all 19 events), its bosses (Fidchell, Cubia, Gorre), the ending and staff roll; carries Mutation's clear data |
| .hack//Quarantine | `SLUS_205.64` | The whole story, its bosses (Macha, Tarvos, Cubia, Corbenik in all three forms), the ending and its own credits; carries Outbreak's clear data |
