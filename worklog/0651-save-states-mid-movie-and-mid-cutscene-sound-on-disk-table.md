---
number: 651
title: Save states mid-movie and mid-cutscene sound on disk; table tests skip without work/
date: 2026-12-10
area: save, engine, test
files: crates/piney-data/src/pcm.rs, crates/piney-mpeg/src/decoder.rs, crates/piney-mpeg/src/movie.rs, crates/piney-game/src/movie.rs, crates/piney-game/src/states.rs, crates/piney-game/src/states/tests.rs, crates/piney-stream/src/subtitle.rs, crates/piney-audio/src/lib.rs, docs/port/save-states.md
resolves: 650.1, 650.2, 650.3
started: 2026-12-10T15:46:20-07:00
took: 1h 36m
---

# 651. Save states mid-movie and mid-cutscene sound on disk; table tests skip without work/

[[650]] kept a state taken while a movie played, or while a cutscene's
or a movie's sound played, for the run only: the decoder's reference
pictures and the queued samples were decoded disc data with no key. Both
are keyed now, so every state the game can take is written to its file.
`docs/port/save-states.md` is the reference.

## The queued samples

`piney_data::pcm::Pcm` is the sound engine's queue of PCM as the pieces
it was made of: a PSS movie's sound by its path (`Piece::Movie`), and a
stream file's Pcm blocks as runs (`Piece::Stream`: the file's `FileKey`
and `Blocks { at, words, count }`, made by `Blocks::within`, which stops
at the file's end as the old decode did). It is an `OwnKey`: written as
its pieces, and a load reads the PSS again and demuxes its audio, or
inflates the stream file and decodes the runs, with the decode play used
(`Blocks::decode`: the left channel at `block + 2i`, the right at
`block + 2(words + i)`). A run that follows the last on the same file
grows that run, so event 11's stream queues one piece.
`piney_audio::Samples` is `Track` (a BGM track, keyed before) or
`Queued(Pcm)`; the `Unwritten` queue is gone, and the stream's
`Request::Pcm` and the game's `MovieAudio` and `StreamPcm` events carry a
`Pcm`. piney-stream's `pcm_samples` went, with its test.

## The movie

`piney_game::movie::Playing` is written as `At` (the PSS path, the
pictures returned, the pictures shown). A load opens the movie again,
takes its audio as play did, and seeks to the last picture returned:
`Movie::seek(n)` over `Decoder::skip_to(k)`, which counts the pictures to
the place without decoding them, goes back to the I-picture before the
last one before the place, and decodes from there only the reference
pictures. Decoding on from the start took 0.45 s at picture 200 and
5.8 s at OPENING's last (2771 pictures); the seek takes 44-63 ms
anywhere, 40 of them the open, which reads and demuxes the whole file.
The snapshot's last picture is written as `Picture::Movie` when it is the
movie's frame, not as its pixels.

One subtlety: the first anchor decoded after the restart has an older
reference that was never kept, and it still counts as a picture shown
when the next anchor comes (the ghost count in `skip_to`).
`a_seek_is_the_decode_to_the_place` (piney-mpeg) seeks every 19th
picture and the last six of LOGO_B, LOGO_C, LOGO_H and OPENING (146,
180, 151 and 2771 pictures) and compares the whole `Movie` (decoder,
references, counters, pictures ahead) and the next picture with a decode
from the start: 200 seeks, all equal, 7-18 ms each. Without the ghost
count, or begun at the last I-picture instead of the one before, it
fails.

## The subtitle table

The no-disc-bytes scan of the new stream moment found 17 windows of
English lines in the body: the stream's `Subtitles` held the rows of
`evStrMsgTbl[num]` by value (the executable's and the tables'
`stream.bin`). They are `piney_stream::subtitle::Table` now, an `OwnKey`
written as the stream's number and Parody Mode and read again from the
volume's tables. The rescan finds 0 windows in all six moments.

## Tests

`a_movie_restores`: the title 400 frames into OPENING (the logos played
by the launcher, an empty card in), 300 frames on with every frame's
events through `handle()`. `a_cutscene_sound_restores`: event 11's start
300 frames in, its stream in Mac Anu queuing Pcm blocks. Both restore
from memory and from a file and see the same frames, events and samples;
a picture more or less on the movie (`At::perturb`) parts the frames, the
sound input a stereo sample on parts the samples. Each checks the file:
the movie's 16 MiB of queued samples written as `PSS/OPENING.PSS`, the
stream's 1777 KiB as one `Piece::Stream`, no 32-byte run of the samples
or of the movie's picture in the body. The movie's file is 165 KiB,
written in 0.5 ms and loaded in 119 ms; the cutscene's 2857 KiB, 6.3 ms
and 237 ms (most of its body is Mac Anu and the stream's own state).
`a_state_holds_no_disc_bytes` has six moments now, the movie and the
cutscene added.

The only `Unwritten` left is the field UI harness's fixed `Numbers` (a
closure a check gives it); no part of the game is one. A state is still
kept for the run only when there is no port folder (no home, a headless
run without `--states`) or its file cannot be written.

## Tests without work/

With `work/` hidden (the worktree's `work` link removed), 84 tests failed
on this branch, each in code main has unchanged, so main fails them the
same way: 76 at `piney_data::store` reading
`work/data/<volume>/TABLES` (store.rs:194; `a_group_is_read_once` also
at the thread join, :243), 7 at `session::tests::dressing`'s
`areas_where` opening `work/infection/infection.iso` (dressing.rs:42),
and piney-event's `boot_save_is_the_game_s` asserting on text read from
the image (vm.rs:178). [[650]] counted 85 in its run. Each now skips the
way the disc tests do: a guard on `piney_data::store::has_tables` (the
one volume the test reads, or all four), the area tests' `tables()`
helper giving `None` without them, `areas_where` finding no areas
without the image and `delta_and_theta_rooms_are_dressed` skipping, and
the boot save test skipping without the Infection image. No second
helper.

The suite: 1380 passed, 0 failed with `work/` hidden; 1380 passed, 0
failed, 164 ignored with it there.

## Checks

Clippy at zero (workspace, all targets, and the desktop's, demo's and
field UI's trace features), fmt, `cargo deny check` clean. The targeted
harness on all four volumes (lavapipe): test_demo_rs, test_fobj_rs,
test_sound_rs, test_sound3d_rs and test_sound_rt, 20 runs, all OK;
test_stream_rs bare prints its usage (it writes fixtures), the streams
being checked by piney-stream's and piney-audio's cargo tests.

**Still unknown:**

- a_state_holds_no_disc_bytes looks for decoded data only where a moment names it (the movie's picture, the queued samples); a texture or other picture decoded from a file and held by value elsewhere would still pass it
- the launcher's Controls rows for the states are still checked by its test only, not by a screenshot (from [[649]])
- no thumbnail in the slot line
