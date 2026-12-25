---
number: 757
title: Tsukasa, Subaru and Sora can join on Quarantine
date: 2026-12-25
area: battle, volumes, ui
files: crates/piney-battle/src/party/ai.rs, crates/piney-battle/src/party/ai_move.rs, crates/piney-battle/src/party/fellow.rs, crates/piney-fieldui/src/menus/party.rs, crates/piney-fieldui/src/menus/equip.rs, crates/piney-fieldui/src/newgame.rs, crates/piney-gen/src/classes.rs, crates/piney-gen/src/manifest.rs, crates/piney-world/src/chara/party.rs, crates/piney-world/src/combat/mod.rs, tools/volume.py, tools/test_battle_party_ai_rs.py, tools/test_fieldui_personal_rs.py
started: 2026-12-25T01:38:52-07:00
took: 1h 5m
---

# 757. Tsukasa, Subaru and Sora can join on Quarantine

Tsukasa, Subaru and Sora (`charTbl` rows 18-20) can join the party on Quarantine and
on no other disc. The port stopped at row 17 in a dozen places, so on Quarantine they
could not be called from the menu, and had they come they would have stood frozen,
unarmed and without a face, with an AI of zeros. They are in now, and walk, fight and
talk as the disc has them.

## Where they were lost

Mutation gives the three rows in `charTbl`, `LevelUpParamTbl`, the faces and the
save's extension, but no body: its `ccSpcStart` ends at 17. Quarantine adds the rest.

| what | where | what the port did |
| --- | --- | --- |
| the lists of who can be called, sent away and shown | `PartyInMenu` and its kin loop to 21 from Mutation on | looped to 18 |
| the starting gear, items and skills | `InitSpcParam` (QUA 0x00176a10), rows 1-20 | filled 1-17 |
| `spcAIParam` | QUA gcmn 0x0057b160, 21 rows | read 18 |
| the faces | QUA gcmn 0x005783e0, 22 rows | read 19 |
| `fellowAnimTbl` | 1-17 together at QUA gcmn 0x004f70e0, 18-20 at 0x005cecd0, 0x005ced30, 0x005cec70 | read 1-17 |
| `spcAnmTbl`, the poses in the party's streams | 21 names from Mutation on (MUT gcmn 0x00682570) | had 18 |
| `storeCondition` | 21 rows from Mutation on | had 18 |

The three clip tables lie apart because their classes were compiled into files of
their own. No carried symbol names them and no pointer leads there: each class's
constructor hands its table to `ccFellow::Initialize`, and the generator now reads it
from there.

The face of a Kite without the bracelet is the row after the last member's. It is 18
on Infection and 21 from Mutation on. The port asked for 18 everywhere, which on the
later discs is Tsukasa. No story shows it, since Mutation starts with the bracelet.

## Their own ways

Comparing every function of Quarantine that tests for 18, 19 or 20 with Outbreak's
leaves four. `skillVoicePlay` and `ChatMessageAttackTarget` were ported. Two were not:

- **`SelectAttackSkill`** (QUA gcmn 0x004ad350). A member mostly uses its best attack,
  and now and then a lesser one, more often against a weaker foe. Tsukasa takes any of
  the best five each time, `(rand() >> 3) % 5`. Subaru and Sora never draw and always
  take the best. Tsukasa and Sora do not weigh what an attack costs either.
- **`ActInTown`** (QUA gcmn 0x004964b0). Idling in a town they skip act 7, as
  Orca does.

The harnesses had drawn ids below 18 only, which is why none of this showed. They now
draw from all of a disc's members, and the first run found `SelectAttackSkill` wrong
in 7 of 100 cases.

## One more row

`KyviaGeneratorForceField` has 30 rows from Outbreak on (OUT gcmn 0x0061d870) and the
port read 29. The last one goes with the generators Outbreak added.

## What else moved

A new game's save has their starting gear from Mutation on, so the pinned walk of
`mode_off_plays_as_main_did` differs on Mutation, Outbreak and Quarantine from its
first frame with a save. Run on the code before and after with the three members'
items, skills and `ccSpcParam` blanked, the walk is the same on all three, so its
pictures, sound and draws have not moved. The three pins are written anew.

## Tests

`quarantines_last_three_members_walk_in_the_party` puts them in Mac Anu: alive, armed,
with items and skills, each playing a clip of its own and showing its own face.
Against the disc's code: `test_battle_party_ai_rs`, `test_battle_fellow_rs`,
`test_battle_kite_rs` and `test_battle_navi_rs` with `PINEY_VOLUME=quarantine`, and
the menus with `test_party_last_members` and `test_status_last_members` in
`tools/test_fieldui_personal_rs.py`: the three called, sent away, and their status,
skills, items and equipment paged through.

**Still unknown:** nothing.
