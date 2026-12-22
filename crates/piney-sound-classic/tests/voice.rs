//! The voice lines heard: each asked for as a message window asks, read off
//! the disc, and played through the sound-data input. The driver and the
//! stream are checked against the game in `piney-sound`'s `tests/voice.rs`.

use std::path::PathBuf;

use piney_data::iso::Iso;
use piney_data::sound::voice;
use piney_sound_classic::Audio;

fn iso_path() -> Option<PathBuf> {
    let p = std::env::var_os("PINEY_ISO")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../work/infection/infection.iso"));
    p.exists().then_some(p)
}

/// `x * v >> 15` after clamping to 16 bits, as the SPU2 model scales.
fn scale(x: i32, v: i32) -> i32 {
    (x.clamp(-0x8000, 0x7fff) * v) >> 15
}

#[test]
fn event_1_message_1_renders_headless() {
    let Some(path) = iso_path() else {
        eprintln!("skipped: no disc image");
        return;
    };
    // Event 1's registration line in English:
    // VOICE_E/EVVOL1_E.BIN at 159,744, 441,604 bytes.
    let mut iso = Iso::open(&path).unwrap();
    let line = voice::voice_pcm(&voice::read_voice(&mut iso, "VOICE_E/EVVOL1_E.BIN", 159_744, 441_604).unwrap());
    assert_eq!(line.len(), 220_802);
    let heard = 4096 * (441_604usize.div_ceil(8192) - 1);
    assert_eq!(heard, 217_088);

    let audio = Audio::headless(&path).unwrap();
    audio.set_voice_options(true, false, [0; 21]);
    assert!(audio.voice(1, 1));
    assert!(!audio.voice_playing(), "sent on the next frame");
    audio.frame();
    assert!(audio.voice_playing());
    assert_eq!(audio.with_engine(|e| e.spu.input_vol), (0x6fff, 0x6fff));

    let mut out = vec![0i16; 2 * (heard + 4800)];
    audio.render(&mut out);
    // Core 0's input at 0x6fff, core 0's master and core 1's master at
    // 0x3fff (0x7ffe as a fixed volume); nothing else sounds.
    for (i, f) in out.as_chunks::<2>().0.iter().enumerate() {
        let want = if i < heard { scale(scale(scale(line[i] as i32, 0x6fff), 0x7ffe), 0x7ffe) as i16 } else { 0 };
        assert_eq!(*f, [want, want], "sample {i}");
    }
    let loud = out[..2 * heard].iter().filter(|s| s.unsigned_abs() > 1000).count();
    assert!(loud > 20_000, "{loud}");
    assert!(!audio.voice_playing());
    assert_eq!(audio.with_engine(|e| e.spu.input_vol), (0, 0));
}

#[test]
fn a_line_plays_until_stopped_and_refuses_another_meanwhile() {
    let Some(path) = iso_path() else {
        eprintln!("skipped: no disc image");
        return;
    };
    let mut iso = Iso::open(&path).unwrap();
    let first = voice::voice_pcm(&voice::read_voice(&mut iso, "VOICE/EVVOL1.BIN", 0, 248_216).unwrap());
    let audio = Audio::headless(&path).unwrap();
    audio.set_voice_options(false, false, [0; 21]);
    assert!(audio.voice(1, 0));
    audio.frame();
    let mut a = vec![0i16; 2 * 10_000];
    audio.render(&mut a);
    // The next message's line is refused: channel 0 is still streaming.
    assert!(audio.voice(1, 2));
    audio.frame();
    let mut b = vec![0i16; 2 * 10_000];
    audio.render(&mut b);
    let want = |i: usize| scale(scale(scale(first[i] as i32, 0x6fff), 0x7ffe), 0x7ffe) as i16;
    for (i, f) in a.as_chunks::<2>().0.iter().chain(b.as_chunks::<2>().0).enumerate() {
        assert_eq!(f[0], want(i), "sample {i}");
    }
    // The confirm button: ccEvVoiceStop, then silence.
    audio.voice_stop();
    assert!(audio.voice_playing());
    audio.frame();
    assert!(!audio.voice_playing());
    let mut c = vec![0i16; 2 * 1000];
    audio.render(&mut c);
    assert!(c.iter().all(|&s| s == 0));
    // Parody Mode: no voice for events 0-49, but 50-99 keep theirs.
    audio.set_voice_options(true, true, [0; 21]);
    assert!(!audio.voice(1, 1));
    assert!(audio.voice(50, 0));
}

/// Mutation's own event lines play from its disc: the first of its
/// events (100-199) with a line, in English and in Japanese, sent on the
/// next frame and playing.
#[test]
fn a_mutation_event_line_plays() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../work/mutation/mutation.iso");
    if !path.exists() {
        eprintln!("skipped: no disc image");
        return;
    }
    let audio = Audio::headless(&path).unwrap();
    for english in [true, false] {
        audio.set_voice_options(english, false, [0; 21]);
        let asked = (100..200).flat_map(|e| (0..40).map(move |m| (e, m))).find(|&(e, m)| audio.voice(e, m));
        let (event, msg) = asked.expect("a Mutation event with a line");
        audio.frame();
        assert!(audio.voice_playing(), "event {event} message {msg}");
        audio.voice_stop();
        audio.frame();
    }
}
