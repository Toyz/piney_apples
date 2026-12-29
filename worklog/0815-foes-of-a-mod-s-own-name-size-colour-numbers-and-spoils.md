---
number: 815
title: Foes of a mod's own: name, size, colour, numbers and spoils
date: 2026-12-27
area: battle, script, world
files: crates/piney-battle/src/enemy/own.rs, crates/piney-battle/src/enemy/entry.rs, crates/piney-rules/src/put.rs, crates/piney-rules/src/happened.rs, crates/piney-events/src/hub.rs, crates/piney-mods/src/foes.rs, crates/piney-world/src/world/encounters.rs, crates/piney-game/src/session/tests/own_foes.rs, docs/port/foes.md
started: 2026-12-27T04:19:20-07:00
took: 24m
---

# 815. Foes of a mod's own: name, size, colour, numbers and spoils

A mod makes a foe of its own out of a row of `enemyTbl`: a name, a size, a colour, a
level, HP, SP, Protect, any of the sixteen stats, and what Data Drain gives
([foes.md](../docs/port/foes.md)). It is put somewhere, comes out of a portal, or is one of the
game's that has just come. And every hook that tells of a foe now says whose it is, what its
rule calls it and where it is, so that a rule knows its own as it falls and can leave
something there.

**The numbers** go into the character's own copy of its row. The port keeps one for each
foe, since some bosses change theirs in the fight, and the battle reads that.
What it reads by the row's number instead stays the row's: the attacks (`atc`, `ski`), the
thinking (`ccEnemyThinkParam`) and the size class by which Data Drain picks its movie. HP is
held to 22,000, since the game adds a heal of up to 9999 in a halfword.

**The size** is in the base's height and width, which the body's cylinder is set from every
frame (`motion.rs`, the radius and half the height), the distance to a target is measured
with and the cursor stands by, and in the matrix of `dispEnemy`. The weapon's trail and the
breath hang on that matrix and grow along. **The colour** is `SetFogBlend`'s, which the
game's `ccChar::Draw` sets for a blow (its flash), a condition (a pulse up to 60) and a dead
one (60). A rule's is there where none of those is.

**Drained**, a foe is taken away and another is made of the first row of its race
(`entryDrainEnemy`). It has nothing of the rule's but the name the rule knows it by: a mod
that waits for its foe to fall would wait forever otherwise.

The events the journal and the achievements hear were left as they are. The hub notes beside
each which foe of the scene it is about (`raise_of`), for the rules alone, and
`World::rules_happened` asks the scene at the frame's end.

`Target::Foe` has the two names as well. A foe's kind and row are where they were, so a
script for 0.1.18 reads on.

## Checks

`session/tests/own_foes.rs`, on both Infections, Japan's Outbreak and Quarantine: an "Old
Goblin" of twice the size put before Kite, a small one and a plain one out of a portal, the
plain one made a "Thief" as it comes; their numbers, names and the model's matrix; through a
state file; the small one drained and still known; the old one felled, told of with its place,
and a chest where it lay. Pictures were looked at. `enemy::own::tests` holds the sums.
[[810]]'s page called Kite 180 high in these units. He is 160 high and 45 wide
(`charTbl`), and the page says so now.

mods/last-portal makes use of it.

**Still unknown:** nothing
