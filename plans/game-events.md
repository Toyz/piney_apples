# Game events: what happens in play, told to whoever listens

Goal: the game says what happens as it plays (an area entered, a foe fought,
an item got) through one typed trait, so anything can listen without
touching the game: the launcher's Recent tab first, then achievements,
presence, run stats, splits. Asked 2026-12-01 ("make it a trait so we can
also hook to it for retro achievements and other things").

## Rules

- Listening never changes the game. An observer gets `&Event` (and at most
  a read-only view of state), never `&mut` anything of the game's; a run
  with every observer and with none is the same frame for frame, pad log
  and samples included (a test checks it on a replayed log).
- Events are typed ids, not text: `Volume`, `ItemId { category, id }`,
  area (server and three word ids, or story area N), floor, enemy id, skill
  id, member id. Names come from piney-codex where they are shown.
- Each event is raised where the port's game code does the thing (the
  chest's open, the drop's add, the gate's warp), once, with the frame
  number; not inferred by diffing the save afterwards.

## Shape

- A small crate (`piney-events`), depending on piney-data's ids only, so
  the launcher and any tool can read events without the game:
  - `enum Event` (non_exhaustive): `Entered { area, floor }`,
    `FloorChanged`, `Fought { enemy }`, `Defeated { enemy }`,
    `ProtectBroken { enemy }`, `Drained { enemy, got }`,
    `GotItem { item, n, from: Source }` (chest, trapped chest, idol, shop,
    drop, trade, gift, event), `Gave { member, item }`, `LearnedSkill`,
    `LevelUp { member, level }`, `PartyChanged`, `StoryFlag`, `Saved`,
    `VolumeStarted`... the first set kept to what the Database can show.
  - `trait Observer: Send { fn event(&mut self, at: Frame, e: &Event); }`
    and, for rules that need conditions (achievements), a read-only
    `View` of the save's typed fields passed alongside.
  - `Events`: the hub the session owns, a list of boxed observers; raising
    with no observer costs nothing measurable.
- Serde for `Event`, so a journal line is the event as JSON.

## First observers

1. Journal: appends events as JSON lines to `recent.jsonl` in the port's
   folder (piney_data::home::Places), capped (oldest dropped), flushed per
   frame batch; the game only writes it.
2. The launcher's Recent tab (Database page): reads the journal, live
   while the game runs, each entry a link to its codex row ("Fought X"
   opens X; "Entered ..." opens the area with this floor's enemies and
   treasure; a "you are here" line).

## Later observers (not in the first step)

- Achievements: rules over events plus `View`, kept in the port's folder;
  an online service only if one takes a native port (RetroAchievements
  reads emulated memory, so a bridge would be its own question).
- Presence (Discord), run stats (time per area, drains, items), splits.
- The other direction (launcher to game: "Send to game" beside Copy) is a
  separate design: it changes state, so it goes through the console's
  existing commands only.

## Order

After the Database floor/Protect/gift fixes (worklog 627). One agent, one
worklog entry for the trait, events and journal, and the Recent tab; the
determinism test on a replayed pad log on all four volumes.
