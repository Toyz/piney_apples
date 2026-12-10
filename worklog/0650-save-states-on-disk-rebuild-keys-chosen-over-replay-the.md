---
number: 650
title: Save states on disk: rebuild keys chosen over replay, the file, refusals
date: 2026-12-10
area: save, engine, test
files: crates/piney-data/src/keyed.rs, crates/piney-game/src/states/file.rs, crates/piney-game/src/states.rs, crates/piney-game/src/states/tests.rs, docs/port/save-states.md
resolves: 649
started: 2026-12-10T10:56:18-07:00
took: 4h 48m
---

# 650. Save states on disk: rebuild keys chosen over replay, the file, refusals

Save states now outlive the run: each volume has ten slots, each a file
under the port's home (`states/<volume>/slot<N>.state`), and a load
refuses another volume's, another build's, another port version's or
another format's state, and a damaged one, with the reason on screen and
nothing of the running game changed. No byte of disc data is written into
a state: every piece of it the running game holds is written as the key
it is built again from. `docs/port/save-states.md` is the reference.

## Two routes, measured

[[649]] left the question of how a state on disk avoids disc data. Two
routes were weighed.

Route 2 writes the set-up the scene started from (a save, the area word)
and the pads since, and a load plays them again headless. It is exact
whenever play is (the pad log's `--replay` already is), and small.
`states::tests::a_replay_costs` measured its load time: the frames played
again at full speed with nothing drawn or hashed (the pad, the step, the
events through `handle()`, the sound's frame), on a Ryzen 9 9950X3D in
the dev profile:

| moment | ms a frame | a minute of play |
| --- | --- | --- |
| Mac Anu | 1.9 | 6.9 s |
| field:14 | 1.3 | 4.7 s |
| event 3 in the field (sound) | 2.2 (2.6) | 9.3 s |
| event 4's dungeon (sound) | 1.5 (1.9) | 6.9 s |
| the desktop (sound) | 0.10 (0.27) | 1.0 s |

A field or dungeon visit has no set-up until it is left (battles are
played in place), so loading a state ten minutes into one would take 70
to 90 s here and minutes on a slow machine.

Route 1 writes the whole `Snapshot` and gives every shared piece of disc
data a key. It is exact by construction (the value a load makes is the
value play made, and the round trips below prove it moment by moment),
loads in milliseconds (table below), and costs code: `piney_data::keyed`
(988 lines and 150 of tests), serde on every Clone type of the session's
crates and about 40 kinds keyed. Both are exact; route 1 wins on load
time by three to four orders of magnitude, so it was taken, and route 2
stays a measurement.

## piney_data::keyed

- `Keyed<T>` / `KeyedSync<T>`: disc data (an `Rc` or `Arc` of a `Disc`
  kind), made only by `Keyed::build(key, source)`, written as the key and
  built again against the running build's archive and the state's
  volume. Kinds: scene files (by `FileKey`: origin and stem, so a
  stream's members are read again from the disc), shadow meshes, hit
  polygons, file models, animation lights, a dungeon's rooms, a
  generated field and its scene, battle data, the Grunty and ride
  tables, the sound bank, BGM tracks, voice lines, fonts, the title's
  dialog assets, the field UI's texts, the event library, the effects'
  assets, the announcements, the desktop's tables (`content::Rows`) and
  palettes (`piney_draw::Colours`, by scene file and CLUT object).
- `Shared` / `SharedSync`: a value of the game's own that several parts
  hold (bodies, looks, circles), written once and shared again on a load;
  two equal values stay two, as combat's `Rc::ptr_eq` tests need.
- `Static` (`with = fixed`): a `&'static` def or table row as its place
  among its kind (the generated tables, the town, field, dungeon, story
  map, minimap, system and boss defs, the fog rows).
- `OfVolume` (`with = of_volume`): built from the volume alone and never
  changed (battle's tables, enemy lists, the spell table, the town PCs'
  tables, the desktop's strings and the menus' texts), written as nothing.
- `Wired`, `name`: `'static` names and lists written as what they hold.
- `Unwritten`: what cannot be keyed: a movie playing and the samples a
  movie or a cutscene queued (decoded data), and the field UI's test
  hook. A save then is kept for the run only and the line says why.

Serialisation is serde with postcard (default features off, use-std);
bincode is unmaintained and `cargo deny` flags it. `keyed::read` keeps the
first reason a value could not be read, which postcard drops.

## The file

`PINEYSTA`, the format (1) as u32 LE, the header's length as u32 LE, the
postcard header (`port`: version and commit; `volume`; `build`: BLAKE3
over the disc's label and its manifest's entries, path and hash, or an
image's label, length and every file of its `image_data/` folder;
`frame`; `written`; `check`), then the body.
`check` is BLAKE3 of the header with `check` zeroed and the body
(`file::seal`): the first version hashed the body only, and
`a_wrong_state_is_refused` found that a changed byte in `frame` or
`written` was accepted. A load checks magic, format, header, port,
volume, build, check, then reads the body; the game is untouched until
the body is whole. No thumbnail: the state's picture is a draw list, not
pixels.

## What one costs on disk

Measured by the round trips (`--nocapture`, same machine and profile):

| moment | file | write | read and built again |
| --- | --- | --- | --- |
| Mac Anu | 788 KiB | 1.6 ms | 100 ms |
| field:14 | 1520 KiB | 3.2 ms | 176 ms |
| event 3 in the field, with the sound | 1792 KiB | 3.4 ms | 194 ms |
| event 4's dungeon room, with the sound | 1513 KiB | 2.1 ms | 376 ms |
| a battle at the east portal | 1510 KiB | 3.7 ms | 197 ms |
| the desktop, with the sound | 174 KiB | 0.5 ms | 10 ms |
| the title | 199 KiB | 0.4 ms | 3.2 ms |

A load from a file builds the state's disc data again from an archive
opened fresh (scene files inflated and parsed, a dungeon's rooms laid
out, the sound bank put back in the SPU's RAM), which is where its time
goes; the write is the postcard encoding and the file. A load from the
run's own slot copies the kept state, as before.

## What the no-disc-bytes test found

`a_state_holds_no_disc_bytes` writes states at Mac Anu, event 4's
dungeon room with its sound, the desktop with event 10's mail and the
title, and looks for every 32-byte run of 12 or more different bytes in
all 1165 disc files (1958 MiB, each DATA.BIN member inflated, the port's
tables). Its first run found the desktop's wallpaper, music, movie, news
and mail tables, the mailer's, Audio's and Data's strings, the option
and save menus' texts, the town PCs' chat lines, the spell table's
thunder lists, the dungeon's fog row (held by value, and the room's fog
by value as well: now a `&'static` row and `RoomFog`) and the palettes
uploads carry (the minimaps', the kanji's `CLT_xasc00`). All are keyed
now. What the game keeps by value though it began on the disc stays and
the test names it (`Mode::by_value`): the save (it starts as charTbl's
rows) and the message window's lines. The test was seen to fail before
the keying; it cannot see decoded data (PCM, pixels).

## Proof

The six moment round trips of [[649]] (town, field, dungeon, event 3's
script, the desktop, the title), `a_battle_restores` and
`the_sound_restores` now go through a file: the state is written, the run
dropped, the file read into a fresh power-on against an archive read
again, and the frames, events, save and samples must match the in-memory
restore; with one field changed (rand a draw on, Kite a step east,
`ccSys.count`, a save byte, the SPU's master volume) they part.
`a_wrong_state_is_refused`: another volume, build, port and format, a
file that is not a state, every header cut and every 997th body cut, a
byte flipped everywhere, all refused with their reason and no panic; 64
bodies changed with the check made right again: 21 still read (as
states), none panic; two damaged slot files refused by the slots.

Across two processes on lavapipe: `piney-game --mode story:3 --replay`
with a save into slot 3 at frame 300 and `--states DIR`, ended at frame
301; a second process loads slot 3 before its first frame and plays the
same 600 frames of pads. Its 59 pictures (`--every 10 --fast 4`) are byte
for byte the one-process run's from frame 310 on, all 59 different; the
file is 1.8 MiB. `Headless::line` had taken the mode's archive, a playing
stream's own (none in the field), so every headless save and load said
"no game is running": it takes DATA.BIN's now.

## Checks

The targeted harness on all four volumes (`PINEY_VOLUME` infection to
quarantine): test_desktop_rs, test_desktop_menu_rs,
test_desktop_savemenu_rs, test_desktop_data_rs, test_desktop_name_rs,
test_desktop_announce_rs, test_dungeon_rs, test_map_rs, test_area_rs,
test_lights_rs, test_field_rs, test_town02_rs, test_town03_rs,
test_world_rs, test_effect_spell_rs, test_effect_particle_rs,
test_effect_draw_rs, test_chat_msg_rs, test_fieldui_rs, test_demo_rs,
test_toppage_rs, test_sound_rs and test_battle_rs: 92 runs, all OK.
test_stream_rs only writes fixtures (bare, it prints its usage); the
streams are checked by piney-stream's and piney-audio's cargo tests in
the suite. The workspace suite: 1377 passed, 0 failed, 164 ignored.
Clippy at zero (workspace, all targets, and the desktop's, demo's and
field UI's trace features), fmt, `piney-gen gen --check`, `cargo deny
check` clean.

With `work/` hidden (an empty folder bound over it), the states and
keyed tests skip. 85 other tests of the touched crates fail there, each
at code this branch does not change: `piney_data::store` reading
`work/data/<volume>/TABLES` (store.rs:194 and 243, the tables read
before anything asks whether they are there), `session::tests::dressing`
opening a file under `work/` (dressing.rs:42), and piney-event's
`boot_save_is_the_game_s` (vm.rs:178, no text read). Main was not run the
same way to compare.

## Fixed on the way

The desktop's trace feature did not build (`Trace` held `&'static str`
and derived serde; the simulated card had no `state()`), and a memory
card no state can hold now refuses the write instead of panicking.
[[649]] had made the generated group structs `Clone` by hand in the
generated files, while piney-gen still wrote `#[derive(Debug)]`, so the
next `gen` would have taken it away again; piney-gen writes
`Clone, Debug` now, and serde on the plain rows and the function enums.

**Still unknown:**

- a state taken while a movie plays, or while a cutscene's or a movie's own sound plays, is kept for the run only: the decoder's reference pictures and the queued samples are decoded disc data with no key yet (the frame and sample they were decoded to would be one)
- a_state_holds_no_disc_bytes compares raw and inflated file bytes only, so decoded disc data (PCM, pixels) held by value in a state would pass it
- whether main fails the same 85 tests with work/ hidden (they fail at store.rs, dressing.rs and vm.rs, unchanged here; main was not run that way)
- the launcher's Controls rows for the states are still checked by its test only, not by a screenshot (from [[649]])
- no thumbnail in the slot line
