---
title: Unused content
status: partial
volumes: all
covers: DATA/DATA.BIN members no code opens, INF gcmn.prg:0x00696ce0 BossSkillTbl +0x34, enemyTbl rows nothing places, unused animations and models in the boss and town files
worklog: 715, 724, 759
---

# Unused content

What is on the discs and never shown: files no code opens, and what is inside
the files that are opened. Unless a volume is named, all four American discs
are the same. "Named by no program" means the name is in none of the disc's
executable and overlays; animations and models are asked for by name, so the
game cannot reach one that is not named.

## Files nothing opens

`DATA.BIN`'s members are opened by name through one lookup (`searchFname`),
and only two places build a name instead of holding it whole: the gate-hacked
cameras (`x` + the area's name + `.ccs`) and the field backgrounds
(`bg_<x>{w}`, `bg_<x>1_{w}`). These members are named by nothing:

| member | made | what it is |
| --- | --- | --- |
| `framebuf` | 2000-11-08 | a page `PAG_framebuff` with the words "drawing area" and "Z buffer" |
| `cnw1`, `cnw2` | 2001-01-19 | two shopkeepers, with clips `act0`-`2` and `nut0`-`1` |
| `xnoize1` | 2001-03-07 | a screen filter: noise and three textures of a hex dump |
| `inu` | 2001-04-12 | an early Grunty, clip `srzdognut0` |
| `rtpc1`-`rtpc3` | 2001-09-17 | player characters for a town, clips `cva2*`, `cwi2*`, `chk2*` |
| `xdl_log` | 2001-10-16 | a log-in panel for The World: "USER ID", "PASS WORD" |
| `xddwebn0`-`3` | 2001-11-28 | samples for the news pages, one of them CyberConnect's own site with a 2001 New Year picture (textures only) |
| `hanabira1` | 2002-08-27 | a petal (from Mutation on) |

Eighteen weapon models are opened by nothing either: `cw1hst12`, `cw1hsw02_4`,
`cw1hsw11`, `cw1hsw12`, `cw2hax02`, `cw2hax11`, `cw2hax12`, `cw2hkt07`,
`cw2hkt08`, `cw2hpw10`, `cw2hpw11`, `cw2hpw12`, `cw2hsw08`, `cwdhkn02_2`,
`cwdhkn03_2`, `cwdhsw04_2`, `cwdhsw07`, `cwdhsw08`. Several are one body under
two numbers (`hsw11` and `hsw12`, `hax11` and `hax12`, `hkt07` and `hkt08`,
`hpw10` to `hpw12`), and `cwdhsw08` is the used `cwdhsw00`.

On Infection these are opened by nothing, and used from Mutation on:
`cw2hax10`, `cw2hax0z`, `cwdhkn0z`, `xddwal49`-`55`, `xp_cup`, `xp_flag`,
`xp_text`.

Outbreak's `STREAM/STRT.BIN` has six scenes no code opens
([Outbreak's disc](../disc/outbreak.md)).

## Notes beside the boss attacks

`BossSkillTbl` ([game data tables](game-data.md)) has a row for each boss
attack. Its last field (+0x34), the help text of a player's skill, holds the
developers' own notes in Japanese. No code shows them.

| volume | table | rows |
| --- | --- | ---: |
| INF | gcmn.prg 0x00696ce0 | 61 |
| MUT | gcmn.prg 0x006cbdd0 | 79 |
| OUT | gcmn.prg 0x006ca880 | 79 |
| QUA | gcmn.prg 0x005c2290 | 79 |

Infection names the attacks of all eight phases and of Cubia, by working
names: row 21 is "Macha Genki-dama", rows 45 to 50 run from "Electric Dragon
8V" to "8,00000V". From Mutation on the names are the final ones and the notes
keep the old: row 62, Sodom's Curse, says it was formerly "Siberian Super
Express (?)". Others are about balance: row 5, "about 150-180, should be near
death after 3 hits"; row 61, Tarvos' Sacrifice, "skewered on a giant nail:
instant death, so no parameters needed".

## Attack names never shown

The names that fill the screen when a boss attacks are pictures, picked by
`_g_cinemaSkillName`. Rows 20 (Gorre) and 61 (Tarvos) give a file and no
texture, and no call passes 20 or 61. The pictures were drawn: row 1 of
`TEX_gol_skl` reads "Flare of Conspiracy", row 1 of `TEX_tal_skl` "Cursed
Death Play". Both attacks are in the game, without their names.

Infection also carries the name pictures of the later bosses (`x41`, `x51`,
`x61`, `x71`, `x81`, `x01`, `x04`), still in Japanese.

## Animations nothing plays

| file | animations | what |
| --- | --- | --- |
| `x81` Corbenik | `ANM_ex8nut3`, `ex8nut4`, `ex8open1`-`3` | the eyes with coins for pupils (`ex8body31`-`62`), moving |
| `x81` | `ANM_ex8me0` | 241 frames |
| `x81` | `ANM_ex8nut5` | the sky domes turning, 961 frames |
| `x81` | `ANM_ex8batc0`, `ANM_ex8bnut0` | named only by the Japanese Infection and Mutation, whose programs hold an early Corbenik |
| `x51` Gorre | `ANM_ex52act1` | the second brother's act 1; the first's, `ANM_ex51act1`, is named |
| `cwm1body` Elk, `cwm5body` Tsukasa | `mag2`, `mag3` | two more casts each |
| `xgvirus1`, `xdhcrys1`, `xdl_lod0`, `xddsel50`-`52`, `xddwal00`, `xdt_ne07`, `xdt_ne08` | their own | pieces of the desktop and of data drain |

Every boss animation a program names is in the files. Some acts have code and
no table that picks them: [Macha](../engine/boss-macha.md)'s eye lasers (16),
back dash (20) and transfer (21), [Tarvos](../engine/boss-tarvos.md)' dash (7),
return (17) and wander (20), and [Magus](../engine/boss-magus.md)' acts 23, 30
and 31.

Macha's three are what is left of an earlier fight. Japanese Infection holds
it: its `OnThinkNeutral` (INFJ gcmn 0x00466cc0) rolls dice by distance in place
of the tables, and picks Eye Laser (6), Back Dash (20) and Transfer (21)
itself. No event of that disc starts it.

The viewer plays them: `piney-viewer --iso work/quarantine/quarantine.iso
--hide ex8dom --anime open2 x81`.

## In the towns

- **Net Slum** (`town05`) has lights for its shops: `LGT_shop01` to `05`,
  `LGT_puti01`, `LGT_fspot01` and `LGT_omni20`, each shop light within 220
  units of a merchant's marker. No program names them, and no other town has
  such lights. Its lens flare is made and never drawn
  ([the later Root Towns](../engine/root-towns.md)).
- **Lia Fail** (`town06`) has 87 markers, and 80 of them, all six merchants'
  among them, sit on one spot, (-3000, -3000, 0). Only the gate and six event
  markers are placed.
- **Dun Loireag** (`town02`) has a third layer of clouds, `CMP_sr2clo_2`, that
  no program names.
- **Carmina Gade** (`town03`) on the Japanese Infection, a game that never
  goes there, has street floors across the gap that no later disc has.

## Items nothing gives

No volume's shops, treasure boxes, statues, enemies, trades, events, races,
Spring of Myst or new game give these, and no member starts out wearing one
(`cargo run -p piney-codex --example unreached`).

| kind | rows |
| --- | --- |
| Twin Blade | 63 Lady Killers, 65 Rusty Nails, 66 Soul Blades, 67 Gemini Soul, 68 Vampire Blades, 70 Hyakkidouran, 71 Crimson Raid |
| Blademaster | 72 Maniac Sword |
| Heavy Axe | 71 Watcher |
| Long Arm | 60 Marine Spear, 70 Spear Core MK3 |
| armour | head 64 Ceramic Helm, 65 Bent Glasses, 66 Lady's Cap; body 64 Kagayuzen, 65 Lady's Mail; arms 64 Lady's Gloves; legs 65 Lady's Shoes |
| recovery | 22 Risky Coffee |
| books | 25 BL Yokohama |
| treasure | 11 Chinese Food, 12 3-Floor Tower, 13 Doll Amulet, 14 Magnolia Miso, 15 Scent of Gero, 16 Boxed Lunch, 17 Field's Deed, 18 Rouge Fragment, 19 Maiden's Plot, 20 Christmas Card, 21 Ice Bar |
| key items | Virus Cores N, R, S, W, X and Y; 54 Remedy, 55 Custom Remedy, 56 True Remedy, 57 First Remedy; 66 Love Archery |

Many other weapons are given by nothing but worn by their owner, such as
Mia's 8 Phase Sword and Orca's Ends of Earth.

## Enemies never placed

Counted over the 35 lists of `ccEnemyListInfo`, the event scripts' enemies and
what a data drain turns each into. Rows that code places by a constant (chests,
a boss's helpers) are not looked at.

| volume | rows placed by nothing, of 303 | what |
| --- | ---: | --- |
| INF | 90 | finished foes of the later volumes, such as Nightmare, Holy Night, Hand of God, Hell Slicer, Maxwell, Gaia Turtle, Blue Wyrm and Hydrosaurus |
| MUT | 29 | the Data Bugs' spare forms, and rows 203 and 204 |

Rows 203 to 206 are named `AAAAAAA`, `BBBBBBB`, `CCCCCCC` and `DDDDDDD` on
Infection and Mutation, and are The Bracelet, The Guardian, Dawn Wanderer and
Temptress Lover on Outbreak and Quarantine.

Outbreak and Quarantine place the Data Bugs' spare forms in area 108, Delta
Reincarnated Purgatorial Altar.

## A debug menu with nothing in it

`ccSystem` has fields for a debug menu (`rootMenu`; `systemMenu` with `memmap`,
`load`, `still`, `mem`; `modelMenu` with `bbox`). `InitCCSys` makes the items
and every one keeps the default name, `----`. The line profiler
(`vLineSysInit`, `vLineSend`) and the chunk printer (`ccPrtChunkName`) are
empty functions, on the Japanese discs too.

`ccStream::PrtDebugStatus`, which prints where a scene is, is still whole. It
runs for a scene whose flag has bit 1 (INF 0x00149688), and none on any of the
eight discs has it. `ccCam::SetMatrix_PosRotXYZDebug` is in use, whatever its
name: every scene's camera goes through it.

## Unknown

- Voice lines no message plays are not counted.
- Whether every named boss animation is also played: a name in the program is
  as far as this goes.
