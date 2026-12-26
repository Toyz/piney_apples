---
number: 790
title: Kite's later drains: what the Skills menu lists as a rule hook (#87)
date: 2026-12-26
area: ui, battle, volumes
files: crates/piney-rules/src/hook.rs, crates/piney-rules/src/bundled/later_drains.rs, crates/piney-fieldui/src/skills.rs, crates/piney-game/src/session/tests/later_drains.rs
started: 2026-12-26T14:38:53-07:00
took: 21m
---

# 790. Kite's later drains: what the Skills menu lists as a rule hook (#87)

The first of the requests in issue #87 that was still open: the Data Drains
Kite gets in the later volumes, from the start. They are rows 3, 4 and 5 of
`skillTbl` (Drain Arc, 2128 Drain, Drain Heart, at 20, 30 and 40 SP beside Data
Drain's 10), and all eight discs have them by name and cost, Infection's
two included, where no save ever reaches them. Nothing is missing for them
either: the drain's rules take the skill as it comes ([[773]] tells of the
infection each brings), and its film goes by the target, not by the skill.

What keeps them back is one list. `SetSkillList` (INF gcmn.prg:0x00526ed0)
makes the Skills menu's sixth page not from what Kite has learned but from
`saveData.drainEvolution` (+0x6860): row 2 once he has the skill, 3 from stage
9, 4 from 10, 5 from 11. Those stages come at 80, 160 and 240 drains, and only
where `volumeNum` is at least 2, 3 and 4.

## The hook

`SkillsListed`, where that list is made, for every page of it and for every
character: Kite's own menu (4, and TARGET after it) and the one that asks a
member of the party for a skill (72). It tells whose page it is, which, what it
lists, all they have learned, and how many drains Kite has done; the action
`Skills(rows)` lists others instead. A rule can take a skill away with it, put
the ones used most on top, or add one. The stage itself is never touched, so
the save is the game's whatever a rule lists.

Two things were looked at before letting a rule add what was not learned. Kite's
menu tests the SP, operation 17 and the reach, never the list again, so what is
listed can be used. A member does test it (`checkSkillList`, on taking the
order) and answers that they cannot: the page can show such a skill, and asking
for it is refused as the game refuses.

The list was counted by a second function that worked the stage out once more.
Its count is the list's length in every case, so it is now just that.

## The rule

**Kite's later drains**, `later_drains`, off by default and among the cheats:
the ones it adds are stronger than what the volume gives. Its settings are when
they come (from the start, or at 80, 160 and 240 drains in whichever volume)
and a switch for each. Before Kite has Data Drain the page stays empty.

## Checked

`later_drains`' own three tests on the book; `session::tests::later_drains`,
where Kite fights Infection's first goblin and drains it from the menu by each
of the three, with one drain counted in the save and the stage still 0, and
where each of the eight discs is asked for the four rows; and a script mod with
the same list, drawn in Mutation's Dun Loireag with its names, costs and help.

**Still unknown:** nothing.
