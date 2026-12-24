---
number: 730
title: How the enemies of Japanese Vol. 1 decide, move and strike
date: 2026-12-24
area: battle, volumes
files: crates/piney-battle/src/enemy/ai/first.rs, crates/piney-battle/src/enemy/motion/first.rs, tools/test_battle_enemy_ai_rs.py, tools/test_battle_enemy_motion_rs.py, docs/engine/japanese-vol1.md
started: 2026-12-24T00:15:44-07:00
took: 54m
---

# 730. How the enemies of Japanese Vol. 1 decide, move and strike

Vol. 1 of Japan's enemies decide, step, turn and strike by their own code now.
America's Vol. 1 rewrote enemy.cpp more than any other file of the fight: of its
decisions nothing but the names is the same, and most races got code of their
own. Japan's have one plan for every race with other rates in it, so its 22
races came out as one table (`enemy/motion/first.rs`, `Gait`) where America's
take 2,000 lines.

What a player would see:

- They never back off step by step or circle. One that is too close runs
  straight away, and comes back to strike once it is out of reach.
- They walk without asking for walls (`moveEnemy`, INFJ gcmn 0x00412ff0). Bodies
  still push them.
- Any blow makes them flinch, even a miss, unless they are striking.
- Half their picks of an attack fail: the draw keeps its sign and
  `ccRand() % n` is below 0 (`selectAttack`, 0x00414fb0).
- A curse feeds them SP and SP regeneration drains them: the two cases of
  `affectEnemy` (0x00412c70) are the wrong way round. Kite's are right.
- A gold goblin is a goblin that runs, twice a frame. No hoard, no tricks, and it
  can be frozen; only type 4 strikes back.
- A dog breathes from both heads at once.

Two bugs of the port came out of whole frames that single functions had passed.
A skill slot of Vol. 1 holds no parameters until `checkSkillList` fills it, and
the port read America's, filled when the foe was made: no attack of its own row
was ever ready. The check of one function had not seen it because it hands every
slot random parameters. And an area attack of a foe halved a bystander's damage
in the formula, not after it, as the party's already did; both use `damage::blow`
now.

Checked against the game's code on `infection-jp`:
`tools/test_battle_enemy_ai_rs.py`, 1,500 cases of each of its 14 checks, and
`tools/test_battle_enemy_motion_rs.py`, 3,000 of each of its 8 and 1,020 fights of
60 to 600 frames compared after every frame: no mismatch. The four American discs
still pass both.

**Still unknown:** how they are made on Vol. 1 (the constructors, weapon trails
and entry control are the next piece).
