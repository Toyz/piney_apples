//! A player's own sounds in place of the game's: recordings that count their
//! samples, so what comes out says which of them was played. Skipped without
//! the disc image; set PINEY_ISO to point at it elsewhere.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use piney_data::iso::Iso;
use piney_data::sound::{self, voice};
use piney_sound::own::Recordings;
use piney_sound::{flac, midi::Course};
use piney_sound_classic::Audio;

fn iso_path() -> Option<PathBuf> {
    let p = std::env::var_os("PINEY_ISO")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../work/infection/infection.iso"));
    if !p.exists() {
        eprintln!("skipped: no disc image");
    }
    p.exists().then_some(p)
}

/// A folder of recordings, gone with it.
struct Sounds(PathBuf);

impl Sounds {
    fn new(name: &str) -> Sounds {
        let dir = std::env::temp_dir().join(format!("piney-own-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        Sounds(dir)
    }

    /// One of `frames` that count, for the sound that sums to `sum`.
    fn put(&self, sum: u32, frames: usize) {
        std::fs::write(self.0.join(format!("test.{sum:08x}.flac")), flac::encode(&counting(frames), 2, &[])).unwrap();
    }

    fn read(&self) -> Arc<Recordings> {
        let mut from = Recordings::of([&self.0]);
        from.waits = true;
        Arc::new(from)
    }
}

impl Drop for Sounds {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// `frames` whose left side counts to 20,000 and whose right side the times.
fn counting(frames: usize) -> Vec<i16> {
    (0..frames).flat_map(|n| [(n % 20_000) as i16, (n / 20_000 * 100) as i16]).collect()
}

/// `seconds`, a game frame every 800 samples.
fn run(audio: &Audio, seconds: f64) -> Vec<i16> {
    let mut pcm = vec![0i16; (seconds * 48_000.0) as usize * 2];
    for chunk in pcm.chunks_mut(1600) {
        audio.frame();
        audio.render(chunk);
    }
    pcm
}

/// `pcm` as it comes out at `volume`, both cores' outputs after it.
fn heard(pcm: &[i16], volume: f32) -> Vec<i16> {
    let main = |x: i32| (x * 0x7ffe) >> 15;
    pcm.iter().map(|&s| main(main((f32::from(s) * volume).round() as i32)) as i16).collect()
}

/// The sequencer playing, what its sequence sums to and its port's volume.
fn playing(audio: &Audio) -> (usize, u32, f32) {
    audio.with_engine(|e| {
        let n = e.seq.iter().position(|s| s.playing()).expect("music");
        (n, sound::sum(e.seq[n].data()), e.synth.volume(n + 1) as f32 / 256.0)
    })
}

/// What the game knows of its music: every voice's place and envelope, not
/// how loud.
fn voices(audio: &Audio) -> String {
    audio.with_engine(|e| {
        let of = |v: &piney_sound_classic::spu::Voice| (v.active(), v.pitch, v.place(), v.env.level());
        format!("{:?} {:?}", e.spu.voices.iter().map(of).collect::<Vec<_>>(), e.synth.busy_voices())
    })
}

fn row(iso: &Path, track: usize) -> Audio {
    let audio = Audio::headless(iso).unwrap();
    audio.desktop_bgm(track);
    audio
}

/// The recording and nothing else is heard, at the music's volume, while the
/// game's sequence and its voices go on; and a sound effect with it.
#[test]
fn in_a_sequences_place() {
    let Some(iso) = iso_path() else { return };
    let game = row(&iso, 46);
    run(&game, 0.1);
    let (n, sum, volume) = playing(&game);
    let sounds = Sounds::new("music");
    sounds.put(sum, 48_000 * 20);

    let own = row(&iso, 46);
    own.set_recordings(sounds.read());
    let whole = heard(&counting(48_000 * 20), volume);
    let tenth = |n: usize| &whole[n * 9600..(n + 1) * 9600];
    assert!(run(&own, 0.1) == tenth(0));
    assert_eq!(playing(&own), (n, sum, volume));
    for n in 1..50 {
        run(&game, 0.1);
        assert!(run(&own, 0.1) == tenth(n), "tenth {n}");
        assert_eq!(voices(&own), voices(&game));
    }
    own.se_on(4);
    assert!(run(&own, 0.1) != tenth(50));

    own.bgm_stop();
    let tail = run(&own, 4.0);
    assert!(tail[tail.len() - 9600..].iter().all(|&s| s == 0));
}

/// There before the music is asked for, as in the game: from its start.
#[test]
fn there_before_the_music() {
    let Some(iso) = iso_path() else { return };
    let (_, sum, volume) = {
        let game = row(&iso, 46);
        run(&game, 0.1);
        playing(&game)
    };
    let sounds = Sounds::new("before");
    sounds.put(sum, 48_000 * 5);
    let audio = Audio::headless(&iso).unwrap();
    audio.set_recordings(sounds.read());
    assert!(run(&audio, 0.5).iter().all(|&s| s == 0));
    audio.desktop_bgm(46);
    assert!(run(&audio, 1.0) == heard(&counting(48_000), volume));
}

/// Set, taken away and set again while the music plays, and over a save
/// state: each time where the game's is, within a beat's fraction.
#[test]
fn taken_up_where_the_game_is() {
    let Some(iso) = iso_path() else { return };
    let audio = row(&iso, 46);
    run(&audio, 3.0);
    let (n, sum, volume) = playing(&audio);
    let sounds = Sounds::new("taken-up");
    sounds.put(sum, 48_000 * 30);
    let near = |pcm: &[i16], at: usize| {
        let place = f32::from(pcm[0]) / volume + (f32::from(pcm[1]) / volume / 100.0).round() * 20_000.0;
        assert!((place - at as f32).abs() < 1500.0, "{place} for {at}");
    };
    // The voices the music had sounding stay in the reverb for a moment.
    let settle = |audio: &Audio| {
        run(audio, 0.5);
        audio.with_engine(|e| e.spu.reverb_on = false);
        let pcm = run(audio, 0.1);
        audio.with_engine(|e| e.spu.reverb_on = true);
        pcm
    };
    audio.set_recordings(sounds.read());
    near(&settle(&audio), 48_000 * 35 / 10);
    let course = audio.with_engine(|e| Course::of(&e.seq[n]));
    assert!(course.end > 48_000 * 20, "{}", course.end);

    audio.set_recordings(Arc::default());
    let spu2 = row(&iso, 46);
    run(&spu2, 3.6);
    assert_eq!(voices(&audio), voices(&spu2));
    audio.set_recordings(sounds.read());
    near(&settle(&audio), 48_000 * 41 / 10);

    let state = audio.snapshot();
    run(&audio, 5.0);
    audio.restore(state).unwrap();
    near(&settle(&audio), 48_000 * 47 / 10);
}

/// A file with no sound in it leaves the game's to be heard, to the bit.
#[test]
fn a_bad_file_leaves_the_games() {
    let Some(iso) = iso_path() else { return };
    let game = row(&iso, 46);
    let mut spu2 = run(&game, 0.1);
    let sounds = Sounds::new("bad");
    let (_, sum, _) = playing(&game);
    std::fs::write(sounds.0.join(format!("test.{sum:08x}.flac")), [b'x'; 5000]).unwrap();
    let audio = row(&iso, 46);
    let from = sounds.read();
    assert_eq!(from.len(), 1);
    audio.set_recordings(from);
    // It is found out before the first note.
    std::thread::sleep(std::time::Duration::from_millis(200));
    spu2.extend(run(&game, 3.0));
    assert!(run(&audio, 3.1) == spu2);
}

/// A line of its own is heard at the line's volume, through to its end when
/// it is longer, and the game's says it is over when the disc's would be.
#[test]
fn in_a_lines_place() {
    let Some(iso) = iso_path() else { return };
    let line = voice::read_voice(&mut Iso::open(&iso).unwrap(), "VOICE_E/EVVOL1_E.BIN", 159_744, 441_604).unwrap();
    let samples = 4096 * (441_604usize.div_ceil(8192) - 1);
    let sounds = Sounds::new("line");
    sounds.put(sound::sum(&line), samples + 30_000);
    let audio = Audio::headless(&iso).unwrap();
    audio.set_recordings(sounds.read());
    audio.set_voice_options(true, false, [0; 21]);
    assert!(audio.voice(1, 1));
    audio.frame();
    let volume = f32::from(0x6fffu16) / 32768.0;
    let whole = heard(&counting(samples + 30_000), volume);
    let mut out = vec![0i16; 2 * (samples - 100)];
    audio.render(&mut out);
    assert!(audio.voice_playing());
    assert!(out == whole[..out.len()]);
    let mut rest = vec![0i16; 2 * 40_100];
    audio.render(&mut rest);
    assert!(!audio.voice_playing());
    assert!(rest[..2 * 30_100] == whole[out.len()..]);
    assert!(rest[2 * 30_100..].iter().all(|&s| s == 0));

    // Stopped by the player it stops.
    assert!(audio.voice(1, 1));
    audio.frame();
    audio.render(&mut vec![0; 2000]);
    audio.voice_stop();
    audio.frame();
    let mut after = vec![1i16; 2000];
    audio.render(&mut after);
    assert!(after.iter().all(|&s| s == 0));
}

/// A sequence taken out and put back untouched sounds as the game's own:
/// from its start, as loud, and past the place it goes round at.
#[test]
fn taken_out_and_put_back() {
    let Some(iso) = iso_path() else { return };
    let game = row(&iso, 46);
    let of_game = run(&game, 100.0);
    let (n, sum, volume) = playing(&game);
    let places = game.snddata();
    let has_it = |b: &&sound::BankInfo| {
        let bank = places.load(b);
        bank.is_ok_and(|b| b.sequence(n).is_some_and(|sq| sound::sum(&sq.data) == sum))
    };
    let info = places.banks().iter().find(has_it).expect("its bank");
    let piece = game.alone(&info.row(), n, false).unwrap().expect("a sequence");
    assert_eq!(piece.sum, sum);
    let turn = piece.turn.expect("it goes round");
    let back = turn.back.unwrap();
    assert!(back < 48_000 * 90 && back * 2 == piece.pcm.len(), "{turn:?}, {volume}");

    let sounds = Sounds::new("taken-out");
    let tags = [("LOOPSTART", turn.from.to_string()), ("LOOPLENGTH", (back - turn.from).to_string())];
    std::fs::write(sounds.0.join(format!("{sum:08x}.flac")), flac::encode(&piece.pcm, 2, &tags)).unwrap();
    let own = row(&iso, 46);
    own.set_recordings(sounds.read());
    let of_own = run(&own, 100.0);

    let square = |pcm: &[i16]| pcm.iter().map(|&s| f64::from(s).powi(2)).sum::<f64>();
    let louder = |own: &[i16], game: &[i16]| 10.0 * (square(own) / square(game)).log10();
    assert!(louder(&of_own, &of_game).abs() < 0.3);
    // And at the player's own volumes.
    for bgm in [192, 128, 40] {
        let [own, game] = [Some(sounds.read()), None].map(|recordings| {
            let audio = row(&iso, 46);
            audio.set_recordings(recordings.unwrap_or_default());
            audio.set_volumes(256, 256, bgm);
            run(&audio, 1.0);
            run(&audio, 20.0)
        });
        let by = louder(&own, &game);
        eprintln!("music at {bgm}: {by:+.2} dB, {:.1} dB under full", louder(&of_game[96_000..2_016_000], &game));
        assert!(by.abs() < 0.3, "music at {bgm}: {by:+.2} dB");
    }
    // Alike at every place, a tick to either side: also as the game's goes
    // round, at 80 s, and the recording, at 84.
    for second in [1, 20, 40, 79, 80, back / 48_000, 98] {
        let at = second * 96_000;
        let a = &of_game[at..at + 48_000];
        let like = |by: isize| {
            let b = &of_own[at.wrapping_add_signed(2 * by)..][..a.len()];
            let both: f64 = a.iter().zip(b).map(|(&a, &b)| f64::from(a) * f64::from(b)).sum();
            both / (square(a) * square(b)).sqrt()
        };
        let most = (-300..=300).map(like).fold(-1.0, f64::max);
        eprintln!("at {second} s: {most:.4}");
        assert!(most > 0.98, "at {second} s: {most:.4}");
    }
}
