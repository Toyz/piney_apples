//! The game's sound finer than the PS2's beside the SPU2's own: the same
//! voices at the same time, as loud, and nothing cut off. Skipped without the
//! disc image; set PINEY_ISO to point at it elsewhere, PINEY_AUDIO_WAV to a
//! directory to keep the renders.

use std::path::PathBuf;
use std::sync::Arc;

use piney_data::sound;
use piney_sound::own::Recordings;
use piney_sound::{AudioBackend, wav};
use piney_sound_classic as classic;
use piney_sound_modern as modern;

fn iso_path() -> Option<PathBuf> {
    let p = std::env::var_os("PINEY_ISO")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../work/infection/infection.iso"));
    if !p.exists() {
        eprintln!("skipped: no disc image");
    }
    p.exists().then_some(p)
}

/// `seconds` of the jukebox's row `track`, a sound effect every half second:
/// a game frame every 800 samples, then `each`.
fn run<B: AudioBackend>(
    audio: &piney_sound::Audio<B>,
    track: usize,
    seconds: usize,
    mut each: impl FnMut(&piney_sound::Audio<B>),
) -> Vec<i16> {
    let mut pcm = vec![0i16; seconds * 96_000];
    audio.desktop_bgm(track);
    for (n, chunk) in pcm.chunks_mut(1600).enumerate() {
        if n % 30 == 0 {
            audio.se_on(n / 30 % 40);
        }
        audio.frame();
        audio.render(chunk);
        each(audio);
    }
    pcm
}

fn fine(iso: &PathBuf) -> modern::Audio {
    let audio = modern::Audio::headless(iso).unwrap();
    audio.set_modern(true);
    audio
}

fn keep(name: &str, pcm: &[i16]) {
    if let Some(dir) = std::env::var_os("PINEY_AUDIO_WAV") {
        wav::write(PathBuf::from(dir).join(name), pcm, 48_000, 2).unwrap();
    }
}

fn rms(pcm: &[i16]) -> f64 {
    (pcm.iter().map(|&s| f64::from(s).powi(2)).sum::<f64>() / pcm.len() as f64).sqrt()
}

/// A player's own recording is as it is in either sound, but for how late the
/// loudness is seen to.
#[test]
fn a_recording_is_heard_alike() {
    let Some(iso) = iso_path() else { return };
    let sum = {
        let audio = modern::Audio::headless(&iso).unwrap();
        audio.desktop_bgm(46);
        audio.with_engine(|e| e.seq.iter().map(|s| sound::sum(s.data())).next().unwrap())
    };
    let dir = std::env::temp_dir().join(format!("piney-fine-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let tone = |n: usize| (9000.0 * (n as f64 * 0.05).sin()) as i16;
    let pcm: Vec<i16> = (0..96_000).flat_map(|n| [tone(n), tone(2 * n)]).collect();
    wav::write(dir.join(format!("{sum:08x}.wav")), &pcm, 48_000, 2).unwrap();
    let mut recordings = Recordings::of([&dir]);
    recordings.waits = true;
    let recordings = Arc::new(recordings);
    let [spu2, fine] = [false, true].map(|modern| {
        let audio = modern::Audio::headless(&iso).unwrap();
        audio.set_modern(modern);
        audio.set_recordings(recordings.clone());
        audio.desktop_bgm(46);
        let mut pcm = vec![0i16; 48_000];
        audio.render(&mut pcm);
        pcm
    });
    std::fs::remove_dir_all(&dir).unwrap();
    let late = fine.iter().position(|s| s.unsigned_abs() > 400).unwrap() / 2;
    let late = late - spu2.iter().position(|s| s.unsigned_abs() > 400).unwrap() / 2;
    assert!(late < 100, "{late}");
    let apart = spu2.iter().zip(&fine[2 * late..]).map(|(a, b)| (i32::from(*a) - i32::from(*b)).abs()).max();
    assert!(apart < Some(4), "{apart:?} apart, {late} late");
}

/// Everything the synthesizer reads back, and all it set, is the SPU2's: the
/// voices are taken, ended and stolen as on the PS2.
#[test]
fn the_voices_are_the_spu2s() {
    let Some(iso) = iso_path() else { return };
    let (mut of_classic, mut of_fine) = (Vec::new(), Vec::new());
    run(&classic::Audio::headless(&iso).unwrap(), 46, 20, |a| {
        of_classic.push(a.with_engine(|e| format!("{:?} {:?}", e.spu.voices, e.synth.busy_voices())));
    });
    run(&fine(&iso), 46, 20, |a| {
        of_fine.push(a.with_engine(|e| format!("{:?} {:?}", e.spu.spu.voices, e.synth.busy_voices())));
    });
    let parted = of_classic.iter().zip(&of_fine).position(|(a, b)| a != b);
    assert_eq!(parted, None);
    assert!(of_classic.iter().any(|v| v != &of_classic[0]));
}

/// Not asked for, it is the SPU2's sound to the bit.
#[test]
fn off_it_is_the_spu2() {
    let Some(iso) = iso_path() else { return };
    let spu2 = run(&classic::Audio::headless(&iso).unwrap(), 46, 10, |_| ());
    let off = run(&modern::Audio::headless(&iso).unwrap(), 46, 10, |_| ());
    assert!(spu2 == off);
    assert!(rms(&spu2) > 100.0);
}

/// As loud as the SPU2 within a decibel or so, but where that cuts the
/// music's peaks off this does not: the loudest rows of the jukebox.
#[test]
fn as_loud_and_not_cut_off() {
    let Some(iso) = iso_path() else { return };
    // Past what the main volume leaves of a wave cut off at 16 bits.
    let cut = |pcm: &[i16]| pcm.iter().filter(|s| s.unsigned_abs() >= 32_760).count();
    for track in [3, 26, 46] {
        let spu2 = run(&classic::Audio::headless(&iso).unwrap(), track, 30, |_| ());
        let fine = run(&fine(&iso), track, 30, |_| ());
        keep(&format!("{track}-spu2.wav"), &spu2);
        keep(&format!("{track}-fine.wav"), &fine);
        let louder = 20.0 * (rms(&fine) / rms(&spu2)).log10();
        eprintln!("track {track}: {louder:+.2} dB, cut off {} -> {}", cut(&spu2), cut(&fine));
        assert!(louder.abs() < 1.5, "track {track}: {louder:+.2} dB");
        assert!(cut(&fine) <= cut(&spu2) / 20, "track {track}: {} cut off", cut(&fine));
    }
}

/// A save state is the SPU2's, whichever way it was heard, and is heard as
/// the player has it now.
#[test]
fn a_state_holds_the_spu2_alone() {
    let Some(iso) = iso_path() else { return };
    let bytes = |a: &modern::Audio| piney_data::keyed::write(&a.snapshot(), a.snddata().volume()).unwrap();
    let (off, on) = (modern::Audio::headless(&iso).unwrap(), fine(&iso));
    let spu2 = classic::Audio::headless(&iso).unwrap();
    // Nothing played yet, so the reverb holds the same silence.
    assert!(bytes(&off) == bytes(&on));
    assert!(bytes(&off) == piney_data::keyed::write(&spu2.snapshot(), spu2.snddata().volume()).unwrap());
    run(&off, 46, 5, |_| ());
    let state = off.snapshot();
    let next = |a: &modern::Audio| {
        let mut pcm = vec![0i16; 9600];
        a.render(&mut pcm);
        pcm
    };
    on.restore(state.clone()).unwrap();
    let heard_fine = next(&on);
    let heard = next(&off);
    assert!(heard != heard_fine && (rms(&heard) / rms(&heard_fine) - 1.0).abs() < 0.2);
    let kept_fine = on.snapshot();
    off.restore(kept_fine).unwrap();
    on.restore(state).unwrap();
    on.set_modern(false);
    assert!(next(&on) == heard);
}
