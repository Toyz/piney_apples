//! The port's own screens holding the game's sound ([`Audio::hold`], the
//! quit prompt): while held the output is silent but for the screen's own
//! sounds, the game's state does not move, and once let go the game's
//! sound goes on bit for bit as if it had never been held. Skipped without
//! the disc image; PINEY_ISO points at it elsewhere.

use std::path::PathBuf;

use piney_sound_classic::Audio;

fn iso_path() -> Option<PathBuf> {
    let p = std::env::var_os("PINEY_ISO")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../work/infection/infection.iso"));
    p.exists().then_some(p)
}

/// SE 4, the jukebox's selection sound: heard, and short.
const CURSOR: usize = 4;

/// `frames` game frames, each `audio.frame()` and 800 stereo samples.
fn frames(audio: &Audio, frames: usize) -> Vec<i16> {
    let mut pcm = vec![0i16; frames * 1600];
    for chunk in pcm.chunks_mut(1600) {
        audio.frame();
        audio.render(chunk);
    }
    pcm
}

/// A sounding game: the desktop's music (sequencer, synthesizer, reverb),
/// a looping positioned effect, and BGM.BIN's track 0 in the input, two
/// seconds in.
fn sounding(iso: &PathBuf) -> (Audio, Vec<i16>) {
    let audio = Audio::headless(iso).unwrap();
    audio.desktop_bgm(0);
    let k = |x: f32| x.to_bits();
    assert_eq!(audio.se_on_3d_loop(230, None, &[k(300.0), 0, 0, 0]), 0);
    audio.bgm_stream(0).unwrap();
    let pcm = frames(&audio, 120);
    assert!(pcm.iter().any(|&x| x != 0));
    (audio, pcm)
}

/// The game's state as far as it can be printed: every SPU2 voice, the
/// driver, the sequencers, the ticks, the input.
fn state(audio: &Audio) -> String {
    let streaming = audio.bgm_streaming();
    audio.with_engine(|e| {
        format!(
            "{:?} {:?} {:?} {} {:?} {:?} {streaming}",
            e.spu.voices, e.driver, e.seq, e.ticks, e.spu.input_vol, e.spu.master
        )
    })
}

/// Held for callbacks of the device's odd sizes, the game not stepped.
fn held(audio: &Audio, callbacks: usize) -> Vec<i16> {
    let mut out = Vec::new();
    for n in 0..callbacks {
        let mut buf = vec![0i16; 2 * (441 + 37 * (n % 5))];
        audio.render(&mut buf);
        out.extend(buf);
    }
    out
}

/// Held without a sound of its own: silent, nothing moves, and after it
/// eight seconds come out as the unheld run's, sample for sample.
#[test]
fn a_hold_resumes_on_the_sample_it_stopped_at() {
    let Some(iso) = iso_path() else {
        eprintln!("skipped: no disc image");
        return;
    };
    let (plain, a0) = sounding(&iso);
    let (paused, b0) = sounding(&iso);
    assert_eq!(a0, b0);
    let before = state(&paused);
    let hold = paused.hold();
    assert!(paused.held());
    let quiet = held(&paused, 300);
    assert!(quiet.iter().all(|&x| x == 0), "the game sounds while held");
    assert_eq!(state(&paused), before, "the game's sound moved while held");
    drop(hold);
    assert!(!paused.held());
    let a = frames(&plain, 480);
    let b = frames(&paused, 480);
    let first = a.iter().zip(&b).position(|(x, y)| x != y);
    assert_eq!(first, None, "the resumed sound parts at sample {first:?}");
    assert_eq!(state(&plain), state(&paused));
}

/// The screen's own sounds are heard while held, on voices of their own:
/// the game's state is the same before and after them. Let go while one
/// still rings, its tail is heard over the game's sound, which comes out
/// as the unheld run's once the tail has died away.
#[test]
fn the_prompts_sounds_play_aside() {
    let Some(iso) = iso_path() else {
        eprintln!("skipped: no disc image");
        return;
    };
    let (plain, _) = sounding(&iso);
    let (paused, _) = sounding(&iso);
    let before = state(&paused);
    let hold = paused.hold();
    hold.se_on(CURSOR);
    let first = held(&paused, 40);
    assert!(first.iter().any(|&x| x != 0), "the prompt's sound is not heard");
    hold.se_on(CURSOR);
    let _ = held(&paused, 5);
    assert_eq!(state(&paused), before, "the prompt's sound moved the game's");
    drop(hold);
    let a = frames(&plain, 480);
    let b = frames(&paused, 480);
    // The tail rings over the first frames back, then nothing differs.
    let last = a.iter().zip(&b).rposition(|(x, y)| x != y).expect("no tail over the game");
    assert!(last < 2 * 48_000 * 2, "the prompt's sound still differs at sample {last}");
    assert_eq!(state(&plain), state(&paused));
    // Alone on the same aside, the cursor sounds the same as on the game's
    // own port 0 with nothing else playing.
    let fresh = Audio::headless(&iso).unwrap();
    fresh.se_on(CURSOR);
    let mut game = vec![0i16; 2 * 24_000];
    fresh.render(&mut game);
    let quiet = Audio::headless(&iso).unwrap();
    let hold = quiet.hold();
    hold.se_on(CURSOR);
    let mut aside = vec![0i16; 2 * 24_000];
    quiet.render(&mut aside);
    let peak = |p: &[i16]| p.iter().map(|&x| i32::from(x).abs()).max().unwrap_or(0);
    assert!(peak(&aside) > 0 && peak(&aside) >= peak(&game) / 2, "aside {} game {}", peak(&aside), peak(&game));
}

/// The SE volume the player chose carries over to the prompt's sounds:
/// with `seVol` 0 they are not heard.
#[test]
fn the_prompts_sounds_take_the_se_volume() {
    let Some(iso) = iso_path() else {
        eprintln!("skipped: no disc image");
        return;
    };
    let audio = Audio::headless(&iso).unwrap();
    audio.set_volumes(256, 0, 256);
    let _ = frames(&audio, 2);
    let hold = audio.hold();
    hold.se_on(CURSOR);
    assert!(held(&audio, 40).iter().all(|&x| x == 0));
}
