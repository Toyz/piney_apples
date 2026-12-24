---
number: 748
title: Japan's Vol. 1 from its first mail to its staff roll
date: 2026-12-24
area: volumes, test, content
files: crates/piney-battle/src/rules/exp.rs, crates/piney-codex/src/describe.rs, crates/piney-codex/src/keywords.rs, crates/piney-codex/src/lib.rs, crates/piney-codex/src/sources.rs, crates/piney-fieldui/src/menus/getitem.rs, crates/piney-game/src/session/tests/survey.rs
took: 1h 40m
---

# 748. Japan's Vol. 1 from its first mail to its staff roll

The story of Japan's Vol. 1 (INFJ `SLPS_251.21`) plays from its first mail to
its staff roll in the port, and the player's reference reads that disc. The
story asked for no change to the port. The one stop on the way was the
autopilot's own mistake, and it showed an original one.

## The story

`japans_vol_1_whole_story` (piney-game, `session/tests/survey.rs`, an ignored
test) is the run the four American volumes have. All 31 events end, the last
with the staff roll, in 310,200 frames; it takes 487 s in a release build.
American Infection takes the same autopilot 309,300 frames. Event by event the
two are near each other; what differs is how many fights the way holds.

The autopilot is America's but for two things. It presses cross for OK and
circle for cancel, and `StoryPilot::next` swaps the two on a Japanese disc. And
"use a skill" is the last of a member's four orders in a fight, where America
has it first. `japans_story_survey` starts each of the events 1 to 31 by itself.

## A fight that stood still

The first run took 427,800 frames, 109,800 of them for event 28. In area 25's
dungeon a Data Bug worm is proof against blows, and the fight hung for 94,000
frames at 939 of 1,890 HP. Three things came together:

- The order "use Ganodoon (193) on it" never reached the member. On this disc
  a member's orders in a fight are 集合 (gather), 待機 (wait), ターゲット指定 (a
  target) and スキル指定 (a skill), and the autopilot pressed the first. That
  order also takes the leave to use skills away, so the member struck a foe no
  blow hurts, or stood.
- The other member was paralysed (157) in the middle of a combo and then did
  nothing at all. That is the game's: `ccFellow::Action` (INFJ
  `GCMN.PRG:0x003fccf0`) goes on with a combo from act 15 alone, and the act
  is over by the time they can move again. America's (INF
  `GCMN.PRG:0x0041c670`) has a line more, below act 7 `attack` goes to 3.
- Nothing set that member free. A blow does (`Influence__8ccFellowFv`,
  0x003fc530, calls the swing off), but the worm's blows went at Kite, whom the
  test keeps at level 75, and missed.

With the right row pressed the fight takes 3,000 frames. The foe that looked
stuck with `skillID` 157 was not: only a party member's is cleared when a spell
ends.

## The reference

piney-codex read America's six area lists. Vol. 1 has two: `areaItemList`, seven
rows a server (the seventh the story areas'), for whatever is opened, and
`idolItemList`, six rows a server. The rule that finds the entry was in the
chest menu; it is now `piney_battle::rules::exp::first_area_entry`, and the
menu and the reference both use it, so they cannot disagree.

Four of the reference's tests stated American facts. On Vol. 1:

- no enemy has a guard: `itemRate` stands in `Exdefense`'s place in the row;
- the story areas end at 117, so there is no area 125 and one dungeon past
  floor 5 (area 108);
- the names of the enemies a Data Drain cures hold `#` and `%` among their signs
  (マガ#ム@ロ for America's `Maga*umk\ro`), which are not escape codes there;
- a server's label has its reading, "Δ(デルタ) マク・アヌ".

Two sentences are worded by volume: the Death effect of a foe's weapon works on
a boss too, and a gift is worth its price without a rate for its kind.

## The one wanted gift

The page said the members of Vol. 1 have no tastes. That was wrong by one line:
`PresentMenu` (INFJ `GCMN.PRG:0x00503fdc`) has the same exception as America's
(INF `GCMN.PRG:0x00554920`), Mia's Aromatic Grass (item 14/10) at 50,000. The
port had it right already, since `gift_wanted` asks both volumes the same
question; only the page is corrected.

**Still unknown:** nothing
