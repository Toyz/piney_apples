---
title: Carmina Gade, Fort Ouph, Net Slum and Lia Fail - ROOTTOWN03 to 06
status: partial
volumes: MUT, OUT, QUA
covers: MUT gcmn.prg:0x0043b980 ROOTTOWN03::ROOTTOWN03, 0x0043e400 ROOTTOWN03::Draw, 0x0043cb30 DrawBG, 0x0043ce60 DrawObj2, 0x0043cdc0 DrawObj, 0x0043cf00 DrawFloor, 0x00388f60 ROOTTOWN03 vtable, 0x0043af10 AIRSHIP::AIRSHIP, 0x0043b0c0 AIRSHIP::Move; OUT gcmn.prg:0x00439c50 ROOTTOWN04::ROOTTOWN04, 0x0043c430 ROOTTOWN04::Draw, 0x0043aa40 DrawBG, 0x0043af40 DrawObj2, 0x0043ae50 DrawObj, 0x0043b030 DrawFloor, 0x003842d0 ROOTTOWN04 vtable, 0x0043c5e0 ROOTTOWN05::ROOTTOWN05, 0x0043e8e0 ROOTTOWN05::Draw, 0x0043d200 DrawBG, 0x0043d410 DrawObj2, 0x0043d370 DrawObj, 0x0043d4b0 DrawFloor, 0x00384300 ROOTTOWN05 vtable; QUA gcmn.prg:0x004ec350 ROOTTOWN06::ROOTTOWN06, 0x004eca00 ROOTTOWN06::DrawBG, 0x004ecbf0 DrawObj, 0x004ecc90 DrawObj2, 0x004ecd30 DrawFloor, 0x004ecdd0 DrawMap, 0x004ecde0 ROOTTOWN06::Draw, 0x002785e0 ROOTTOWN06 vtable, 0x005ce5b0 RT_MODELTABLE06, 0x0047305c GtTownMenu's warp; QUA SLUS_205.64:0x001b2bf0 WORLD_MAN::GO's town 5, 0x001b3ac0 WORLD_MAN::SetCharPosition's towns, 0x00212afc townNameTbl's row 5, 0x002094b8 sqDataTown's row 11
worklog: 97, 198, 218, 219, 260, 442, 474, 592, 713, 799, 854, 863, 869
---

# Carmina Gade, Fort Ouph, Net Slum and Lia Fail - ROOTTOWN03 to 06

The Root Towns the later volumes add, each built by `WORLD_MAN::GO(0)` for
its `game.town` and drawn by `ccThFieldDisp` each frame, as Mac Anu
([the field game](field-game.md#what-the-town-draws)) and Dun Loireag
([Dun Loireag](town02.md)) are. Infection's executable carries earlier
`ROOTTOWN03`-`05` classes that no disc reaches; these are the later
volumes'. The ports are `crates/piney-world/src/town/carmina_gadelica.rs`,
`fort_ouph.rs`, `net_slum.rs` and `lia_fail.rs`, each a `TownDef` naming
its systems and its `Draw`'s steps (`crates/piney-world/src/systems/`);
what a town alone has is its own system (Carmina Gade's `Airship`, Net
Slum's `Glows`).

## Carmina Gade (MUT)

`ROOTTOWN03` (MUT gcmn town03.cpp), the third Root Town (`game.town` 2),
new in Mutation.

```text
ROOTTOWN03()  the map's layers: WORLD_MAN +0x490 (50), +0x1b4 (40) over
  0x0043b980  (340, 36) 160 x 160, +0x1b8 (45) the screen; town03
              (town03d in crisis); the AIRSHIP (town03Ship); SetFog(3000,
              15000, 0, 85, 0x0014140c) and ccSys.bgColor the same; 34
              STATICMODELs (RT_MODELTABLE03), no STATICOBJECTs; the
              clumps CMP_sr3bac1, _bac2, _mou1, _mou2 (+0x1c8..+0x1d4),
              in crisis CMP_sr3dat1_1-3 (+0x74..+0x7c), each SetFogSw(0);
              the map's four sprites (TEX_sr3map1 three times, xallow0);
              the lights from ANM_sr3bac1a (town03Light: LGT_sr3lig1,
              LGT_omni01-11); BLT_bg, _obj, _obj2, _floor; three ccAnms
              of ANM_sr3wat1a, SetFogSw(0), OBJ_sr3wat00 duplicated
              (8200, 8192, 8192), rooted at the origin and stepped once;
              a 128 x 128 ccTexChunk (+0x1f4) swapped into water 0's
              model
Draw()        cameraGetPos; on effLayer waterUVModifi2 of water 0 (reach
  0x0043e400  32000); on objLayer water 0 stepped and drawn, then
              MakePacketDrawBuffTrans into its texture; the airship's
              Move and its ccAnm's Draw; DrawBG; on obj2Layer DrawObj2,
              DrawObj, DrawFloor, DrawWithOutFog of rows 29-33 and of the
              type-0 rows below 29 (24-28), DrawMap; u$1875 += 0.005
              (back to 0 at 1, read by nothing)
DrawBG()      v$1474 += (0.001, 0.002), each back to 0 past 1; the four
  0x0043cb30  clumps at the origin on bgLayer[0]-[3] (-100 .. -70); in
              crisis MAT_sr3dat1_2's U and _3's U and V from vftoi12 of
              the second, CMP_sr3dat1_1-3 on bgLayer[4]-[6] (-60, -50,
              -45)
DrawObj2, DrawObj  0x0043ce60, 0x0043cdc0: the rows of type 3, 2
DrawFloor     0x0043cf00: rows 0-7
```

Water 1 and 2 are made and stepped once but never drawn. The BLT chunks
(`ccBltGrpChunk::LockBlt`, `MakePacketLoadData`) load the textures into
the GS, which the port's renderer does not need.

The airship (`AIRSHIP`, 0x0043af10, `Move` 0x0043b0c0) flies a round of
six legs between the dummies `DMY_marker69`-`72`: 69 to 70, 70 to 71,
71 to 72, then back. A leg takes 2000 frames (its `t` += 0.0005), then
the ship turns for 300 frames (`dirc.z` by pi/300 or pi/600 a frame, to
the leg's heading), then waits 300 frames. It puffs smoke from its two
chimneys while it flies and while it waits, and sounds (SE 257) as each
puff comes while it waits. The puffs draw from `fieldrand`.

## Fort Ouph (OUT)

`ROOTTOWN04` (OUT gcmn town04.cpp), the fourth Root Town (`game.town` 3,
the server Sigma), new in Outbreak. Quarantine's is the same.

```text
ROOTTOWN04()  the map's layers; town04 (town04d in crisis); SetFog(1500,
  0x00439c50  10000, 0, 30, 0x00c8f0fb) and ccSys.bgColor the same; 16
              STATICMODELs (RT_MODELTABLE04) and 1 STATICOBJECT
              (RT_OBJTABLE04); the clumps CMP_sr4bac1 (+0x228),
              CMP_sr4clo1_1, _1_2, CMP_sr4clo2 (+0x22c..+0x234),
              CMP_sr4sun1 (+0x238), each SetFogSw(0); in crisis
              CMP_sr4dat1_1-3 (+0x74..+0x7c); the map's sprites
              (TEX_sr4map1 three times, xallow0); the lights from
              ANM_sr4bac1a (town04Light: LGT_sr4lig1, LGT_sr4omn1-5);
              BLT_bg, _obj, _obj2, _floor; town_z (+0x1c0), 25 CLOUDs
              (+0x1c4) and its LENSFLARE (+0x1bc)
Draw()        the clouds' Init on the first call (+0x04); cameraGetPos;
  0x0043c430  on objLayer DrawBG, DrawObj2, DrawObj, DrawFloor, DrawMap;
              on effLayer LENSFLARE::Draw(town04, DMY_sr4lig1point, 0),
              then each cloud's Move and Draw
DrawBG()      v$ (gp 0x00386ed0) += 0.01, v2 (0x00386ed4) += 0.002, each
  0x0043aa40  back to 0 past 1; MAT_sr4clo1's and _2's U offsets vftoi12
              of the first less their crops; the sky on bgLayer[0]
              (-100), the sun at DMY_sr4lig1point on bgLayer[1] (-90); in
              crisis MAT_sr4dat1_2's U and _3's U and V from the second,
              CMP_sr4dat1_1-3 on bgLayer[2]-[4] (-80, -70, -60); the three
              cloud clumps on bgLayer[5] (-50)
DrawObj2, DrawObj, DrawFloor  0x0043af40, 0x0043ae50, 0x0043b030: the
              rows of type 3, 2, 1 (and the static object of types 3
              and 2)
```

Unlike Dun Loireag it has no water, draws no type-0 rows, puts its
cloud layers on `bgLayer[5]` rather than effLayer and scrolls them in U.
The BLT chunks only load textures into the GS. The clouds and the lens
flare are Dun Loireag's (`CLOUD`, `LENSFLARE`, `town_z`).

## Net Slum (OUT)

`ROOTTOWN05` (OUT gcmn town05.cpp), the fifth Root Town (`game.town` 4,
the server Omega), new in Outbreak. Quarantine's is the same. Its loading
card and its server's button say Lia Fail, the town it takes the place of:
in event 301 the gate opens on Lia Fail (below), and Helba takes the party
out of it to here ("Net Slum?").

```text
ROOTTOWN05()  the map's layers; town05 (no crisis file); SetFog(1500,
  0x0043c5e0  10000, 0, 75, 0x00f0c080) and ccSys.bgColor the same; 7
              STATICMODELs (RT_MODELTABLE05), no STATICOBJECTs; the sky
              CMP_sr5bac1 (+0x4c4), SetFogSw(0); the map's sprites
              (TEX_sr5map1 three times, xallow0); the lights from
              ANM_sr5bac1a (town05Light: LGT_fdirect01, LGT_omni01-19);
              BLT_bg, _obj, _obj2, _floor; town_z and six ccEffs of its
              lens flare (EFF_sflenz_1-6, never drawn); 19 ccEffs of
              EFF_se1_1ef1 (+0x1b4), each with a pattern fieldrand(patNum)
              (+0x330), a wait fieldrand(100) + 30 (+0x37c) and a flicker
              fieldrand(15) + 1 (+0x3c8), at DMY_omnpoint01-19 (+0x200)
Draw()        DrawBG; on objLayer DrawObj2, DrawObj, DrawFloor, DrawMap,
  0x0043e8e0  the type-0 rows; on effLayer each omni point's glow: while
              it waits, its pattern drawn and stepped (back to 0 at
              patNum); then it flickers, a pattern fieldrand(patNum) a
              frame for its count, and waits again (both drawn anew)
DrawBG()      three scrolls stepped (0.01, 0.02, 0.001, each back to 0
  0x0043d200  past 1) that nothing reads; the sky at the origin on
              bgLayer[0] (-100)
DrawObj2, DrawObj, DrawFloor  0x0043d410, 0x0043d370, 0x0043d4b0: the
              rows of type 3, 2, 1
```

The BLT chunks only load textures into the GS.

## Lia Fail (QUA)

Quarantine's sixth Root Town (`game.town` 5, file `town06`), the sixth case
of `WORLD_MAN::GO(0)`'s town switch (QUA main 0x001b2bf0). No symbol names
its class; the port calls it `ROOTTOWN06`. Only event 301 goes there.

```text
ROOTTOWN06()  0x004ec350: town06; SetFog(1500, 10000, 0, 75, 0x00f0c080)
              and ccSys.bgColor the same (Net Slum's); WORLD_MAN +0x490
              cleared (no map); 3 STATICMODELs (RT_MODELTABLE06, QUA gcmn
              0x005ce5b0: MDL_sr6flo1 floor, _obj1 obj, _obj2 obj2, each
              clip 100,000); the clumps CMP_sr6met1 (+0x1ac),
              CMP_sr6bac1, _cro1, _cro2, _cro3 (+0x264..+0x270), each
              SetFogSw(0); the lights from ANM_sr6town1a: one,
              LGT_sr6lig1 (SetLightDirection's), whose record is a
              direct light's: a white beam from (0, 2650.8, 2500), 23
              degrees off upright, full to 2,300 round its middle and gone
              at 2,500: it lights the plaza and nothing beyond; BLT_bg,
              _obj, _obj2, _floor
Draw()        0x004ecde0 (vtable 0x002785e0): DrawBG; on objLayer
              DrawObj2 (type 3), DrawObj (type 2), DrawFloor (type 1),
              DrawMap (0x004ecdd0, nothing), the type-0 rows (none)
DrawBG()      0x004eca00: Net Slum's three scrolls (read by nothing);
              CMP_sr6bac1 at the origin on bgLayer[0] (-100), the three
              crosses on refLayer (30), CMP_sr6met1 on bgLayer[1] (-90)
```

How the game gets there and what it reads:

- **The gate's warp.** `GtTownMenu` turns the chosen town 4 into 5 while
  `eventStatus[51]` is set (QUA gcmn 0x0047305c; the same code is in
  Mutation's and Outbreak's, MUT 0x0058499c, OUT 0x0058071c, not in
  Infection's). Event 301's block 3 sets the byte; block 8 clears it
  before its `scene` to town 4. Quarantine's carry names this code
  `GtRandomMenu+0x964`: the `GtTownMenu` symbol was not carried.
- **The start.** `WORLD_MAN::SetCharPosition` (QUA main 0x001b3ac0) has
  cases for towns 0-4 only. For town 5 `StartPos` (main bss 0x00670190)
  keeps what the scene before left: in the story, Fort Ouph's gate
  (0, 6000, 0). Block 8's `pc_put` then stands Kite at (0, 30, 0).
- **The loading card.** `townNameTbl` has a sixth row (QUA main
  0x00212afc), the fifth's words again: "Relic City", "Lia Fail".
- **The music.** `sqDataTown` runs to twelve rows on the disc. Town 5's
  rows, 5 and its crisis 11 (QUA main 0x002094b8), are empty (-1): the
  town loads no bank.
- **The gate.** After 301 nothing sets `eventStatus[51]` again, and in
  town 5 block 8 plays on arrival with the menus barred. So no input
  reaches town 5's own gate or its departure stream.

**A visit that is not the story's** exists in the port alone: a rule may have the
gate go to town 5 (`TownsListed`, [rules.md](../port/rules.md); the mod Back
to Lia Fail, `mods/lia-fail`). `eventStatus[51]` is clear then, and for such a visit the port gives
what the game leaves unset (`town::lia_fail::off_the_story`): Kite stands where
block 8 puts him, (0, 300) with his back to the gate, and `game.server` is 4, Net
Slum's, where `ChangeScene` would make it 5, a server with no gate lists (there
are five of each, 0 to 4). The areas go from this gate as from Net Slum's, and
Gate Out comes back to it, for `game.town` stays 5. A log out there writes 4 to
`lastTown`: a PS2 that loaded a 5 would log in on server 5, whose Warp History
(+0x50ac + 5 * 80) is the words the player holds (`wordList`, +0x523c).

The town has no ground but the square under its plaza (`HIT_sr6hit`, two triangles,
1,000 to each side of the gate at height 0), and no wall: the scene needs no more. The
mod gives it one, its own `MDL_sr6flo1` and `MDL_sr6obj1` without the leaves
([spots.md](../port/spots.md#solid-by-its-shape)): from the gate all of it can be
walked to, the long stair (y 1,090 on) and the ring on the hill 1,216 up with it. That is
with its setting "As on the disc". Otherwise it builds a city there and leaves the hill
out ([lia-fail.md](../port/lia-fail.md)).

## The scroll statics

Each Root Town's `DrawBG` (and `Draw`, for its water) keeps its scrolls
in function statics: Mac Anu's `v$1334` (two) and `u$1841`; Dun
Loireag's `v$1346` (two), `v2$1347` and `u$1777`; Carmina Gade's
`v$1474` (two) and `u$1875`; Fort Ouph's `v$1269` (two); Net Slum's
`v$1244` (two) and `v2$1245`; Quarantine's town 5 its three (QUA gp
0x00279980). All sit in the executable's own small data (INF
0x00378168-0x00378b98; OUT gp 0x00386e98-0x00386ee8), 0 as it loads. No
load sets them again: GCMN.PRG's load at log in brings code and its
own data, not main's, and the soft reset boots nothing. So each scroll
goes on from its town's last visit, across log ins and resets, until
power-off. The same holds for `EVENTAREAB0::DrawBG`'s `v$1597`,
`EVENTAREAB8::DrawBG`'s `v` (MUT gp 0x0038ba78, set to 1.0 at its
first use, its flag at 0x0038ba7c), `DUNGEON::DrawWater`'s `u$8862`,
the lakes' `DrawBG` `v$8917` and `WORLD::DrawBG`'s sky `v$4519`, and
for the minimaps' arrow pulses, each town's `DrawMap` `r$` among them
([map](map.md#the-arrows-pulses)).

The port keeps them in `MainMemory::scroll_statics`
(`town::scroll_statics` names the slots). Each town, arena, dungeon and
field takes them as it is made and hands them back as it is left (a
town or story map through each system's `take` and `put`: its `Scrolls`
and `Water` each from its def's slot, a first-use flag with it where
the code keeps one, `ScrollsDef::first`; the map's pulse is stepped
in the world's own, `MapFrame::statics`);
`SaveState::carry_memory` keeps them through the soft reset (worklog
474).

A town map's signs are not such statics: `RT01ICONPOS` - `RT05ICONPOS`
are GCMN.PRG's data, kept from visit to visit only until GCMN.PRG loads
again, at log in or an event's `overlay 3` (`GcmnData::town_signs`;
[map](map.md#the-sign-tables), worklog 592).

## Unknown

- The BLT chunks' GS uploads (`ccBltGrpChunk::LockBlt`,
  `MakePacketLoadData`) are not described; the port's renderer does not
  need them.
