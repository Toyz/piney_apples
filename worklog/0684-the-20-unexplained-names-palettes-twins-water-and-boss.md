---
number: 684
title: The 20 unexplained names: palettes, twins, water and boss bodies reached as the game reaches them
date: 2026-12-20
area: decomp, render, battle, world
files: crates/piney-battle/src/boss/corbenik.rs, crates/piney-battle/src/boss/defs.rs, crates/piney-data/src/anim.rs, crates/piney-data/src/keyed.rs, crates/piney-data/src/texture.rs, crates/piney-demo/src/dialog.rs, crates/piney-demo/src/seam.rs, crates/piney-desktop/src/app/mail.rs, crates/piney-desktop/src/assets.rs, crates/piney-desktop/src/event/message.rs, crates/piney-desktop/src/lib.rs, crates/piney-fieldui/src/render.rs, crates/piney-game/src/host/loaddisp.rs, crates/piney-game/src/host/stream.rs, crates/piney-stream/examples/stream_shot.rs, crates/piney-toppage/src/assets.rs, crates/piney-toppage/src/lib.rs, crates/piney-world/src/chara/body.rs, crates/piney-world/src/combat/boss.rs, crates/piney-world/src/dungeon/def.rs, crates/piney-world/src/grunty/race.rs, crates/piney-world/src/map/dungeon.rs, crates/piney-world/src/map/field.rs, crates/piney-world/src/map/town.rs, crates/piney-world/src/systems/smoke.rs, crates/piney-world/src/systems/sparks.rs, crates/piney-world/src/systems/water.rs, crates/piney-world/src/town/carmina_gadelica.rs, crates/piney-world/src/town/dun_loireag.rs, crates/piney-world/src/town/mac_anu.rs, crates/piney-world/src/town/mod.rs
resolves: 682
started: 2026-12-20T19:16:36-07:00
took: 1h 2m
---

# 684. The 20 unexplained names: palettes, twins, water and boss bodies reached as the game reaches them

The 20 objects [[682]] could not explain are all reached the way it guessed: through another chunk's reference, or through a name the code builds, never by a literal the executables hold. The port now reaches each one the same way. So do Corbenik's twelve unnamed bodies, which [[682]]'s count missed. None of these 32 names is a literal in production code any more; the tests keep them, to check that the port finds the same objects. The chunk layouts were checked on INF. The boss bodies were checked on all four volumes.

## Palettes: the texture chunk's second word

`CLT_xasc00`, `CLT_xddcurs1`, `CLT_xgtcur00` and `CLT_xwindo00` are never named. A texture chunk (0x0300) holds two object indices: word 0 is the TEX object and word 1 its CLUT object, and `Decode_Texture` reads the palette from that second word (INF SLUS_202.67:0x0014d9a0). `tools/ccstex.py ls` shows each pairing: `TEX_xasc00` to `CLT_xasc00`, `TEX_xddcurs1` to `CLT_xddcurs1` (xddesk01), `TEX_xgtcur00` to `CLT_xgtcur00` (title1), `TEX_xwindo00` to `CLT_xwindo00` (xwindow).

The port used to pass the palette's name next to the texture's. `WindowTexture::read_named` lost that argument and always takes the texture's own palette. The new `piney_data::texture::clut_of` does the same for the desktop's mail cursor, the font (`TEX_xasc00`) and the demo dialog's cursor.

## Dungeon palette twins: a name built with strcat

`CLT_sd100o11c1`, `CLT_sd100o11c2`, `CLT_sd200o19c1` and `CLT_sd200o19c2` are built at run time. `DUNGEON::ChangeClut(ccEff*, char*)` (INF GCMN.PRG:0x005c17b0) copies the base name from gp 0x003783a0 (type 0) or 0x003783a4 (type 1), appends its second argument with `strcat`, then calls `GetChunkAdrsF`. `DUNGEON::SetWater` calls it with "c1" (0x006f8370) at 0x005c4428 when worldman+0x140 is 3, and with "c2" (0x006f8378) at 0x005c4458 when it is 4.

`SparksDef` now holds only the base palette (`CLT_SD100O11`, `CLT_SD200O19`, both exe names). `Sparks::new` appends the twin's suffix and interns the result through `keyed::intern`, which is now public.

## Town water: the Obj chunk's model word

`MDL_wat00`, `MDL_sr2wat00` and `MDL_sr3wat00` are reached through their objects. The executable holds the OBJ names (`watername`). Word 2 of an Obj chunk (0x0100) is its model: `OBJ_wat00` (wat1) gives `MDL_wat00`, `OBJ_sr2wat00` (town02) gives `MDL_sr2wat00`, and `OBJ_sr3wat00` (town03) gives `MDL_sr3wat00`. Each name is held by two objects. The first is an ExtObj copy (0x0a00, whose third word is the second object) and the second is the Obj itself. So `WaterZero::new` follows the ExtObj to its target, as `ccMatchIndex` does for clump nodes, then takes `Scene::model_of`. A first try looked the name up without following the ExtObj; it found no model, and 12 piney-world town tests failed. `WaterDef.model` is now `obj`.

## Boss bodies: the clump an animation poses

`CMP_ex21mon1`-`3`, `CMP_trallx`, `CMP_trall3` and `CMP_trallex01`-`04` are never named, because the game never asks for a clump for these bodies. `ccBoss02Slave::ccBoss02Slave` (INF SLUS_202.67:0x00486e20) calls `ccAnm::SetAnm(GetCCSAdrs("x21"), "ANM_ex21mon1", 0)` at 0x00486f84. `ANM_ex21mon1` has one record, an ExtObj whose target is `OBJ_ex21mon1`, the only node of `CMP_ex21mon1`. The game draws through the animated objects, so the clump is only the port's way of grouping them. The executables' `CMP_trall1` and `CMP_trall2` belong to `ccGimEtc::initFountain` and `CMP_trall` to `ccFellow::Initialize`; the bosses take the same names only because their files reuse them.

A scratch walk over each file's animations, following ExtObj targets, matched each body to the animations that pose it:

| file | clump | posed by |
| --- | --- | --- |
| x21 | `CMP_ex21mon1`-`3` | `ANM_ex21mon1`-`3` |
| x41 | `CMP_trallx` | `ANM_ex4xact1`, `ANM_ex4xdea0`, `ANM_ex4xnut` |
| x51 | `CMP_trallx` | `ANM_ex5x*` |
| x01-x04 | `CMP_trallex0N` | `ANM_ex0N*` |
| x01-x04 | `CMP_trall3` | `ANM_ex0g*` |

A boss def now names each body as `Clump::Named` (a name the code holds) or `Clump::PosedBy` (an animation the code names). The new `Body::posed_by` takes the first clump whose nodes hold the object the animation's first track drives. That is the rule `clip_image` already used to choose an image for a clip. The port names each body's neutral animation (`ANM_ex4xnut`, `ANM_ex0Nnut0`). The test `animated_bodies_are_the_files_clumps` checks every animation of each family (every `ANM_ex4x*` in x41, and so on; Innis's exactly its three) on all four discs. All 168 give the old clump's nodes, so it does not matter which animation a constructor sets first.

## Corbenik: every clump its clips pose

Corbenik's look listed 14 clumps of x81, and only `CMP_trall1` and `CMP_trall2` are in an executable. Neither its body nor its parts take an image by index. Both are chosen by clip (`BodyPick::ByClip`, `PartBody::ByClip`): the first listed clump that holds the clip's first track's object. The list is therefore a lookup table for the clips, and the file already has it. `Clump::EveryPosed` gives every clump of the file that some animation's first track lands in, in the file's order. With that order, `clip_image` picks the same clump as `Body::posed_by`.

The scratch walk found no animation that poses `CMP_ex8body30` or `CMP_ex8lbod06`, so the old list could never choose them. Leaving them out changes nothing: x81 gives 12 posed clumps on INF, OUT and QUA (14 listed) and 7 on MUT (9 listed). The test `corbeniks_clips_choose_the_same_bodies` checks every clip of x81 on all four discs, 96 in all. Each one picks the same body as under the old list, including the old look's dropping of listed clumps a file lacks. `corbenik::BODIES` is gone.

`every_boss_image_is_found` checks that every boss's images are found, on every disc that has its file. The old lookup dropped an image it could not find, with no error.

**Still unknown:** nothing.
