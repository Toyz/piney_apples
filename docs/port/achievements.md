---
title: Achievements, the port's own
status: solid
volumes: all
covers: crates/piney-achievements (Set, Achievement, When, Pattern, Ledger, Watch, sets/story.toml, sets/world.toml), piney_game::extra::earned, piney_data::home::Places::achievements, achievements.json, the launcher's Achievements page (app/achievements_page.rs), the setting achievement_notices
worklog: 800
---

# Achievements, the port's own

Not the game's. The port keeps a list of what a player has done: bosses beaten,
volumes finished, a hundred chests opened. An achievement only looks. It reads
what happens in play ([events.md](events.md)) and the save, neither of which it
can write to, so a run is the same frame for frame with them and without.

They are the port's own, made for it, and have nothing to do with
RetroAchievements' sets; plans/achievements.md has what those would need.

## A set

A set is a file, `crates/piney-achievements/sets/ID.toml`, built into the
program. Two are bundled: `story` (each volume's bosses and its end) and `world`
(what a player does in every volume).

```toml
id = "world"
name = "The World"

[[achievement]]
id = "chests_100"
name = "Nothing left behind"
about = "Open 100 treasure chests"
points = 15
when = { times = { of = { kind = "GotItem", from = "Chest" }, count = 100 } }
```

| field | what |
| --- | --- |
| `id` | its name in the player's list, after its set's (`world/chests_100`). Never changed once it is out |
| `name`, `about` | what the launcher shows: a title, and what the player does for it |
| `points` | what it adds to the total |
| `games` | the games it is in, by folder (`infection`, `mutation`, `outbreak`, `quarantine`), Japan's disc with America's; none for all four |
| `hidden` | the page says neither its name nor what it asks until it is earned |
| `when` | what it asks, below |

A field the port does not know, an `id` there twice or a game there is not is an
error, and the tests read both files.

## What it asks

Every condition is looked at after every event of the game, whichever it is.

| `when` | holds when |
| --- | --- |
| `{ event = PATTERN }` | the event is like the pattern |
| `{ times = { of = PATTERN, count = N } }` | such events have come N times, over all the player's play and volumes |
| `{ story = N }` | the story's event N is over (`eventFlag`, closed or done) |
| `{ ended = true }` | this volume's story is over (`clearFlag`, which starts at one less than the volume's number) |
| `{ level = N }`, `{ gold = N }`, `{ drains = N }` | Kite's level, his gold or his Data Drains (`drainCount`) are N or more |
| `{ holds = { category = C, id = I, count = N } }` | Kite carries N of the item |
| `{ all = [..] }`, `{ any = [..] }` | all of these, or any |

All but `event` and `times` are read from the save, so a player who did it before
there was a list has it at the next event. A boss is `any` of its defeat and the
volume's end for the same reason.

A pattern is an event as the journal writes it, with only the fields that matter:
`{ kind = "Defeated", foe = { Boss = 0 } }` is Skeith's defeat, `{ kind =
"Defeated" }` anyone's. A list asks that each of its entries be in the event's.
The kinds and fields are those of [events.md](events.md#the-events).

## The player's list

`achievements.json` in the port's folder, beside the saves and the settings:

```json
{
  "format": 1,
  "earned": { "world/drain": { "volume": "Inf", "time": 1798334000 } },
  "counts": { "world/chests_100": [43] }
}
```

- **One for the player**, not one for each save. A save state or the rewind takes
  the game back and not the list: what is earned stays earned, and what is done
  again after going back counts again.
- **Rules, mods, cheats and an edited save** do not stop it.
- **A replayed pad log earns nothing** (`--replay`): it may be another player's.
  Nor does a run with no window (`--shot`, `--webp`).
- It is written at the end of the frame that changed it, through
  `achievements.json.new`, with what another window of the game has added since.
- **A file that cannot be read**, damaged or written by a later version, is left
  as it is. What is earned then is told, and not written down.

To begin again, delete the file with the game closed.

## Where it shows

- **The launcher's Achievements page** ([launcher.md](launcher.md#achievements)).
- **In the game**, a line at the top left for two seconds, `Achievement: Oink`,
  when the setting `achievement_notices` is on (Settings, Gameplay; off by
  default). Several at once, as a save from before the list brings, are counted:
  `7 achievements`. The game's log has each one's name either way.

## In the code

`Watch` is an `Observer` on the session's events, attached beside the journal
(`App::listen`, `piney_game::extra::earned::attach`). It gets a `&Event` and a
`View` and has nothing else of the game. What is earned comes out of a channel,
which the window reads once a redraw.

## Tests

- piney-achievements: the bundled files read, and each volume has some of both;
  every pattern in them is like an event the game raises; a pattern asks only for
  what it names; a count goes on over sessions and is earned once; a save from
  before; a list that cannot be read stays; two windows keep each other's.
- piney-game `a_fight_listened_to_is_the_same_fight` runs Infection's event 3
  fight and Data Drain with the achievements attached and without: the same
  frames, and `world/drain` earned. `listening_changes_nothing` (ignored,
  `PINEY_PADLOG`) does so over a player's pad log.
- piney-launcher `achievements_page::tests`: what a row says of a hidden one, of
  one that counts, and the total.
