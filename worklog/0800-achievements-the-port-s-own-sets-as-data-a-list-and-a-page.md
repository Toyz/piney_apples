---
number: 800
title: Achievements, the port's own: sets as data, a list and a page
date: 2026-12-26
area: ui, script, save
files: crates/piney-achievements/src/watch.rs, crates/piney-achievements/src/when.rs, crates/piney-achievements/src/ledger.rs, crates/piney-launcher/src/app/achievements_page.rs, crates/piney-event/src/vm/exec.rs
started: 2026-12-26T18:07:00-07:00
took: 59m
---

# 800. Achievements, the port's own: sets as data, a list and a page

Issue #89 asked for RetroAchievements. The first two steps of plans/achievements.md
are in: the port's own achievements, which need no account and no memory map. An
achievement is data that asks; nothing in it can write to the game.

- **`piney-achievements`** holds the sets (TOML, built in), the conditions, the
  player's list and the observer that asks. It depends on `piney-events` and
  `piney-data` alone, so the launcher reads the same sets and the same list as the
  game.
- **Two sets**: `story` (each volume's bosses and its end, the bosses hidden until
  beaten) and `world` (what a player does in any volume: Data Drains, foes, statues,
  chests, trades, gifts, levels).
- **The launcher's Achievements page**, between Database and Saves, made of the
  Settings page's rows.
- **A line in the game** when one is earned, a setting (`achievement_notices`, Settings,
  Gameplay), off by default: like the rules, nothing is added to the game's picture
  that the player did not ask for. The list is kept either way, as the journal is.
- **`StoryEnded`**, a new event: the story's event is closed by its own script. It is
  raised where `event_end` runs in play, not in the dry run Mutation, Outbreak and
  Quarantine make of the earlier volumes' scripts at a new game, and only the first
  time. Rules and scripts have it as a hook too (`story_ended`).

## Decisions

**A condition reads the save where the save knows.** `level`, `gold`, `drains`,
`story`, `ended` and `holds` are true or not whoever is asking, so a player with a
save from before has those at the first event. A count of events cannot be made up for
the time before the list, and is not. A boss is `any` of its defeat and the volume's
end, since no flag says who fell.

**Finished volumes are only seen on their own disc.** `clearFlag` starts at one less
than the volume's number, so a new game of Mutation shows the same 1 as one converted
from a finished Infection. Infection's end is asked on Infection.

**One list for the player**, as the plan proposed, not one for each save: loading a
state does not take back what was earned. Going back and doing a thing again counts it
again. Cheats and rules do not stop it; there is no one to be fair to.

**A replay earns nothing.** `--replay` plays someone's pad log, often another
player's, sent with a bug report.

**The file is not written over when it cannot be read.** A damaged list, or one a later
version wrote, stays as it is, and the page says so. Two windows of the game each write
what the other has added since.

## Checks

`piney-achievements` (10 tests), among them that every pattern in the sets is like an
event the game raises: a misspelt kind would never be earned, and nothing else would
say so. `session::tests::listening::a_fight_listened_to_is_the_same_fight` now runs
Infection's event 3 fight with the achievements attached: the same frames, and
`world/drain` earned.

**Still unknown:** nothing. RetroAchievements is steps 3 and 4 of plans/achievements.md.
