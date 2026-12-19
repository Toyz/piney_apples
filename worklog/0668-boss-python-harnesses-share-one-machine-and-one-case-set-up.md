---
number: 668
title: Boss Python harnesses share one machine and one case set-up
date: 2026-12-19
area: test, battle, tooling
files: tools/test_battle_boss_rs.py, tools/test_battle_fidchell_rs.py, tools/test_battle_macha_rs.py, tools/test_battle_tarvos_rs.py, tools/test_battle_gorre_rs.py, tools/test_battle_corbenik_rs.py, tools/test_battle_corbenik_b_rs.py, tools/test_battle_corbenik_c_rs.py, tools/test_battle_innis_rs.py, tools/test_battle_magus_rs.py, tools/test_battle_kyvia_rs.py, plans/rust-cleanup.md
started: 2026-12-19T12:25:35-07:00
took: 32m
---

# 668. Boss Python harnesses share one machine and one case set-up

The eleven boss harnesses (`tools/test_battle_{boss,fidchell,macha,tarvos,gorre,corbenik,corbenik_b,corbenik_c,innis,magus,kyvia}_rs.py`) now share their set-up, stand-ins and per-frame compares through `test_battle_boss_rs.py`. Each file still holds its own boss's cases, state readers and the hooks only it has. Together the eleven files went from 8,385 lines to 5,756.

## What moved into test_battle_boss_rs.py

`BossGame` is the base machine. Its `__init__` makes the game's Checks, asks battle_probe for the clips' lengths (`CLIPS`), and resets the stand-in and heap places (`FAKE`, `HEAP`). It then calls the boss's `own()` for its own attributes, `hooks()`, `install_blur` and `install_draw`, in that order, as every harness already did.

`hooks()` pops EntryAffect and checkPartyAnnihilation, so the game's own run, and installs the 30 hooks that all eleven Games had byte for byte:
- the 11 universal nops (`NOPS`);
- the ccCoord and ccDrawPacketCtrl constructors;
- GetCCSAdrs;
- both SetAnms, with `ANM_CHUNK` naming where a stand-in chunk carrying frameMax goes: none for Skeith, Innis and Kyvia, +0xa8 for Fidchell, Macha, Gorre and Tarvos, +0xa8 and +0x94 for Corbenik and Magus;
- _AnimateForward;
- the stage fader's init, begin and end;
- the three ccSeOn;
- the cinema on and off;
- the fly font, the hit mark and ccClearSpcCondition;
- W2P and P2W.

After those it calls the boss's `boss_hooks()`.

Hooks that only some bosses have are opt-in methods:

| method | what it hooks |
| --- | --- |
| `hook_new(scalar)` | operator new and/or new[] from HEAP |
| `hook_chunks` | DMY_center01 at the case's centre |
| `hook_objs` | GetObjAdrsF/GetSubstAdrsF stand-ins |
| `hook_anm_ct` | ccAnm's constructor |
| `hook_push` | CollisionDetection in the case's push frames |
| `hook_flash` | EntryFlash |
| `hook_flash3` | EntryFlash3 |
| `hook_count` | ccCalcTagPos and MakeSignedNum |
| `hook_skills` | ccItemSkillRequest and Compel |
| `hook_eff_init` | ccEff::Init |
| `hook_notes` | calls that only note themselves |
| `hook_after_image_kind` | EntryAfterImage |
| `hook_plane` | ccHitCheckLM on the plane z 0 |

The name groups `TEMPLATE_NOPS`, `LIGHT_NOPS`, `CLUMP_NOPS` and `SPELL_NOTES` list what the Outbreak/Quarantine template leaves out or notes.

The effect manager's helpers:
- `stand_in(kind, life, ret)` replaces the eight copies of the `effect(kind)` closure;
- `manager_pass(starts, start_life)` is ccBossEffManager::Draw's loop. It reads each slot live, as every copy did, because a native Draw may fill a later slot in the same pass;
- `effects_by_vtable` and `slots` read the slots back.

Module functions take the rest:
- `begin_case` lays out the common set-up. `wm` is optional because Kyvia's worldman points at its disc area, and `ene_root` is optional because Innis leaves cmndEneRoot alone. The centre is taken only if the case has one;
- `lay_party`, `seed_rands`, `reset_menu` and `frame_start`;
- the script's affects (`hit`, `affect` with a skill, `set_gauge`, `set_restore`, `stop_skill`, `member_hp`, `set_act`);
- `boss_char(game, row)`, which was eleven copies of `boss_char_pre`;
- `char_tokens` and `party_tokens`. Tarvos's request also carries the members' addresses (`va=True`), and Kyvia's has no centre, so it uses `char_tokens` alone;
- `list_tokens`;
- `compare_frames`, with an optional `same` hook. Gorre uses it to trim the slot off its "eff" notes. `diffs` now walks dicts too, as Gorre's did;
- `native_life`, taking the vectors and whether scFadeDef is set;
- `blur_state(own=)` for Macha's and the second form's callbacks;
- `needs`.

## How it was checked

Every Game was built twice, once from HEAD's file and once from the tree's, and the two sets of hooked addresses compared. They were identical for all bosses: Skeith 103, Fidchell 121, Macha 118, Tarvos 129, Gorre 112, Corbenik 124, second form 139, Innis 109, Magus 123, Kyvia 110 (Mutation) and 113 (Quarantine, fight 4). Corbenik's third form could not be checked this way, because HEAD's file imports the tree's second form; its tests are the check. The full set of 15 harness and volume runs then passed as before the lift:

    boss infection 3 OK, corbenik 1, corbenik_b 1, corbenik_c 1 (quarantine),
    innis 2, magus 2 (mutation), fidchell 2, gorre 3 (outbreak), macha 2,
    tarvos 3 (quarantine), kyvia 4 each on mutation, outbreak, outbreak
    fight 1, quarantine, quarantine fight 4.

Some apparent duplicates were left in place because they are not the same:
- Kyvia's `effects_pass` clears the top quadword of the callee's frame before each Draw (the magical ball's DrawPlasma read);
- Tarvos's operator new writes `_ccMalloc`'s frame (the phantom's first view reads it);
- Corbenik's ground has a hole;
- Magus's ground misses on a schedule;
- Innis's square takes its life from a1.

These stay in their own files. Innis's `natives` dict was written and never read, and was dropped.

**Still unknown:** nothing.
