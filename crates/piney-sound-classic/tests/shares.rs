//! Not the game's: how much of the voice lines and of the ambience is heard
//! ([`Audio::set_shares`]). All of it is the game's own sound, to the
//! sample. Skipped without the disc image.

use std::path::PathBuf;

use piney_sound::Share;
use piney_sound::driver::{BgmWorld, SqContext};
use piney_sound_classic::Audio;

fn audio() -> Option<Audio> {
    let iso = std::env::var_os("PINEY_ISO")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../work/infection/infection.iso"));
    if !iso.exists() {
        eprintln!("skipped: no disc image");
        return None;
    }
    Some(Audio::headless(&iso).unwrap())
}

/// `seconds` of it, a game frame every 800 samples.
fn run(audio: &Audio, seconds: usize) -> Vec<i16> {
    let mut pcm = vec![0i16; seconds * 96_000];
    for chunk in pcm.chunks_mut(1600) {
        audio.frame();
        audio.render(chunk);
    }
    pcm
}

fn silent(pcm: &[i16]) -> bool {
    pcm.iter().all(|&s| s == 0)
}

/// Dun Loireag, where the bank's third sequence plays beside the music.
fn town() -> Option<Audio> {
    let audio = audio()?;
    let ctx = SqContext::Town { town: 1, crisis: false };
    audio.sq_load(ctx);
    audio.game_start();
    audio.bgm_ctrl(BgmWorld { town: 1, ..Default::default() });
    Some(audio)
}

#[test]
fn a_line_is_as_loud_as_the_player_asks() {
    let Some(audio) = audio() else { return };
    audio.set_voice_options(false, false, [0; 21]);
    let input = || audio.with_engine(|e| e.spu.input_vol);
    let before = input();
    audio.set_shares(Share::new(128), Share::ALL);
    assert_eq!(input(), before, "no line is said");
    assert!(audio.voice(1, 0));
    audio.frame();
    assert_eq!(input(), (0x37ff, 0x37ff));
    assert!(!silent(&run(&audio, 1)));
    // Turned while it is said: down to nothing, and to all of it.
    audio.set_shares(Share::NONE, Share::ALL);
    assert!(silent(&run(&audio, 1)));
    assert!(audio.voice_playing(), "it goes on unheard");
    audio.set_shares(Share::ALL, Share::NONE);
    assert_eq!(input(), (0x6fff, 0x6fff));
}

#[test]
fn a_towns_ambience_without_its_music_and_its_music_without_it() {
    let Some(both) = town() else { return };
    let playing = both.with_engine(|e| [0, 1, 2].map(|n| e.seq[n].playing()));
    assert_eq!(playing, [true, false, true]);
    let whole = run(&both, 4);

    // The same with a share set and all of it.
    let all = town().unwrap();
    all.set_shares(Share::NONE, Share::ALL);
    assert!(run(&all, 4) == whole);

    // The third sequence's port at nothing: what is left is the music's.
    let none = town().unwrap();
    none.set_shares(Share::ALL, Share::NONE);
    let music = run(&none, 4);
    assert!(music != whole && !silent(&music));
    let stopped = town().unwrap();
    stopped.port_volume(3, 0);
    assert!(run(&stopped, 4) == music);

    // The other way round: the music at nothing, the ambience goes on.
    let alone = town().unwrap();
    alone.port_volume(1, 0);
    let loudest = |pcm: Vec<i16>| pcm.iter().map(|s| s.unsigned_abs()).max();
    assert!(loudest(run(&alone, 4)) > Some(1000));
    // Only the hall's echo is left, and dies away.
    alone.set_shares(Share::ALL, Share::NONE);
    run(&alone, 4);
    assert!(loudest(run(&alone, 1)) < Some(10));
}

/// Every bank's third sequence is a place's own sound; a scene's bank can have
/// one of them second.
#[test]
fn what_is_ambience() {
    let Some(audio) = audio() else { return };
    let snd = audio.snddata();
    let mut second = Vec::new();
    for info in snd.banks() {
        let bank = snd.load(info).unwrap();
        for n in 0..3 {
            let Some(sq) = bank.sequence(n) else { continue };
            match (n, snd.is_ambience(sq)) {
                (2, is) => assert!(is, "{}", info.refs[0]),
                (n, true) => second.push((n, info.refs[0].clone())),
                _ => {}
            }
        }
    }
    second.sort();
    assert_eq!(second, [(1, "stream[13]".to_string()), (1, "stream[4]".to_string())]);
}
