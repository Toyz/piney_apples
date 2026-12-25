---
number: 760
title: The Japanese port's questions that later work had answered
date: 2026-12-25
area: volumes, script, battle
files: docs/engine/japanese-vol1.md, tools/evscript.py, crates/piney-battle/src/rules/item.rs
resolves: 719.1, 720, 722.1, 722.2, 722.3, 724.1, 724.2, 725, 728.1, 728.2, 728.3, 730, 745
---

# 760. The Japanese port's questions that later work had answered

Eight entries of the Japanese port still showed questions that later work had
answered without saying so. Two were answered now; the rest are listed with the
entry that did it.

**Vol. 1's scripts do ask questions with a cursor.** Its `evMsgTbl` (INFJ
SLPS_251.21, read with `Events.messages` of `tools/evscript.py`) has 10 messages
whose `emode` ends in 3, and Parody Mode's table 10 more: events 11, 15, 18, 58,
61 and 157, America's own. In both tables 1,671 others end in 0 and 432 in 2.

**Vol. 1's Recovery Drink** has no skill call with an amount of its own: row 23
of the recovery items goes the way of the rest, `ccItemSkillRequest(cp, tp,
skillId, 0)` (gcmn 0x00527d50), so it heals what its skill heals. The port has
done so since the items were ported (`23 if !first`,
[[crates/piney-battle/src/rules/item.rs]]).

| asked | the question | answered |
| --- | --- | --- |
| [[719]] | where Vol. 4 stands in age | [[720]]: between American Infection and American Mutation |
| [[720]] | which of `later()`'s rules Vol. 3 has | [[754]] |
| [[722]] | the 27 instructions, and a notice's order | [[724]] |
| [[722]] | what Parody Mode's scenes show | [[747]] |
| [[724]] | how Kite walks, collides and is filmed | [[725]] |
| [[725]] | the party's AI | [[726]] |
| [[728]] | the elements of levels 3 and 4 | [[729]] |
| [[728]] | Skeith's magic and Gorre's flash | [[732]] |
| [[728]] | the menus' sprites off the screen | [[734]] |
| [[730]] | how the foes are made | [[731]] |
| [[745]] | the staff roll's layout | [[747]] |

Not closed: how many of Vol. 1's 1,168 differing functions hold another rule
([[719]]) was never counted; what became of [[721]]'s two and of [[726]]'s was
not read back here.

**Still unknown:** nothing.
