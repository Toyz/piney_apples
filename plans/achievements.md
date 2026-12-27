# Achievements

Issue #89 asked for RetroAchievements. The maintainer's call (2026-12-18):
fine, but designed properly, as an abstraction fed by hooks, not one
service bolted on. This plan grows the sketch in plans/modern.md ("Built on
defs and systems: achievements") and plans/game-events.md ("Later
observers").

**Built** (2026-12-26, [docs/port/achievements.md](../docs/port/achievements.md)):
steps 1 and 2 below, for all four volumes, simpler than sketched here. There is
one observer and one list, `achievements.json`, and no `Set` or `Ledger` trait: a
second kind of set or list brings them when it comes. What is left is
RetroAchievements: steps 3 and 4.

## The rule it keeps

Achievements only observe. They read the frame's events and read-only
views, and never write game state, so a run is bit-exact with them on or
off. That puts them with piney-events (observers), not piney-rules (which
act). A test holds it: a recorded walk's frame hashes equal with every set
on and with none.

## Layers

```text
 game code ──raise──> Event (piney-events)        ┐
 game state ─read──>  View (typed, read-only)     ├─> Set::frame() ──> Unlock ──> Ledger(s)
 game memory ─peek─>  EeMemory (virtual PS2 RAM)  ┘        │                     ├ Local (file, toast, launcher)
                                                       progress                  └ RetroAchievements (casual)
```

1. **Hooks in.** The game raises `piney_events::Event`s where things
   happen (they exist today for the journal: `Entered`, `Defeated`,
   `Drained`, `GotItem`, `LevelUp`, `Saved` ...). New ones are added as
   sets need them (`StoryFlag`, `PartyChanged`, `BossDefeated`,
   `StatueOpened`, `GruntyGrown` ...), each raised at the one place the
   game does the thing. A `View` gives typed reads of the save and the
   running game (`view.save().key_item(n)`, `view.party()`), never a
   reference that can write.
2. **Sets.** A set is defs plus an evaluator, behind one trait:

   ```rust
   pub trait Set: Send {
       fn id(&self) -> &str;                       // "piney", "ra"
       fn defs(&self) -> &[Def];                   // for the lists
       fn frame(&mut self, cx: &Frame<'_>) -> Vec<Unlock>;
       fn progress(&self) -> Progress;             // kept with states
       fn restore(&mut self, p: &Progress);
   }
   pub struct Frame<'a> { pub volume: Volume, pub events: &'a [Event],
                          pub view: &'a dyn View, pub memory: &'a dyn EeMemory }
   pub struct Def { id, name, desc, points, icon, volumes, hidden }
   ```

   Two kinds:
   - **`Defs`, our own.** Conditions as data (serde, TOML), evaluated over
     events and the view: `Event { kind, where: field filters }`,
     `Count { of, at_least }`, `Flag { view field, is }`, `All`, `Any`,
     `Then` (in order), each with a volume filter. Written by us per volume,
     never copied from another set. Mods add files later (the event
     language's loader, plans/event-language.md).
   - **`Ra`, RetroAchievements' own sets.** RA's conditions read the PS2's
     memory, so this set evaluates them against `EeMemory` (below). Casual
     mode only, as RA's policy for native ports asks (no hardcore unlocks).
3. **Ledgers out.** Where an unlock is recorded, behind one trait:
   - **Local** (always): `home/achievements/<set>.json` (who, when, which
     volume), an in-game toast on the port's overlay, and a launcher
     Achievements page built from the Library and Settings components.
   - **RetroAchievements**: the unlock sent to RA's server (casual), queued
     while offline. Only the `Ra` set reports here.
   - Steam and console trophies stay a slot for a rights holder
     (plans/modern.md, "A platform layer").

## EeMemory: the PS2's RAM as RA's sets see it

RA's sets name EE addresses (the save at its global, the party, flags).
The port keeps the same data in typed Rust, much of it in the game's own
layout. `EeMemory::peek(addr, size)` answers from a map of regions:

- **Region** = an EE address range on one volume, from the ELF's symbol
  (Infection's DWARF; the `.syms` sidecars for the others), and a reader
  into the port's state.
- **saveData first.** `SaveData` is the game's bytes 1:1, so its region is
  a plain slice: likely most of a story set's conditions.
- **Typed globals next** (`game`, the party's characters, `WORLD_MAN`):
  a reader per DWARF type that writes the port's struct back into the
  original layout on demand, generated from the types as the typed tables
  are (no byte blobs).
- **Coverage, not guessing.** Every peek outside the map is counted with
  its symbol (`piney-game --ra-coverage`): one session with a set loaded
  lists exactly the addresses still to map. This is how we learn what a
  set reads; RA's site refuses automated fetches (403, 2026-12-18), and we
  do not need to scrape it.
- Reads are per frame, after the frame's game step, as an emulator's
  vblank would see them.

## RetroAchievements specifics

- **The game's identity.** RA names a PS2 game by a hash of its boot
  executable. The builder computes it from the disc (it holds the disc
  then) and keeps it in the build, so no disc is needed to log in.
- **The client.** Either RA's own `rcheevos` (C, MIT: condition runtime,
  server protocol, rich presence, leaderboards) vendored and built with
  `cc`, or our own Rust evaluator of RA's documented condition format plus
  their web API. Recommendation: rcheevos. Its semantics (hit counts,
  pause and reset, delta and prior, add-source, measured) must match RA's
  exactly or unlocks reach their server wrong. Decision for the maintainer.
- **Login.** Launcher Settings > Achievements: RA user and password once,
  the token kept, the password not. Off by default.
- **States and rewind.** rcheevos' runtime progress goes into the
  `Snapshot` (not the game's field), restored on a load or rewind, so delta
  conditions never see a jump as an event. Casual mode allows states.
- **Rules.** A set evaluates whatever the game does; rules that change play
  (Dungeons remember, later the backports of #87) are allowed in casual.

## What the local set holds

Our own per volume, from what the game already tells us: the story's
chapters, each boss, every Gott statue in an area, Data Drain counts, the
Grunty, Ryu Books, collection (all of an item kind), member affection
milestones. Hidden ones for the secret bosses. Points so the launcher can
total them. Tested by replaying pad logs that reach each.

## Order

After the modern pass (plans/modern.md), the maintainer's call
(2026-12-19): achievements build on its defs and systems and its platform
layer, so they wait for them rather than shaping them first.

1. `piney-achievements`: `Set`, `Ledger`, `Defs` with the condition
   language, the Local ledger, toasts; the session runs sets after each
   frame beside the journal. The on/off frame-hash test.
2. A first local set for Infection (story, bosses, drains), the launcher
   page.
3. `EeMemory` with saveData and the coverage counter.
4. The `Ra` set behind a feature: hash, login, casual unlocks; run the
   Infection set with coverage on and map regions until coverage is full;
   checked by replays that reach known unlocks.
5. The other three volumes: their sets, their symbol addresses.

**Still to decide:** rcheevos or our own evaluator (step 4); where the
achievements' progress lives for local sets (per player, not rewound, is
the proposal: an unlock is a fact about the player).
