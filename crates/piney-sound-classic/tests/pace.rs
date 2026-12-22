//! The game fast-forwarded ([`Pace::Fast`]): its sound engine renders
//! `times` samples for each one played, so it stays in step with the game's
//! frames, every event delivered. After a fast stretch the engine is where
//! a normal render of `times` as many samples leaves it; heard, each played
//! sample is the mean of its `times`, else silence. Skipped without the
//! disc image; PINEY_ISO points at it elsewhere.

use std::path::PathBuf;

use piney_sound::Pace;
use piney_sound_classic::Audio;

fn iso_path() -> Option<PathBuf> {
    let p = std::env::var_os("PINEY_ISO")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../work/infection/infection.iso"));
    p.exists().then_some(p)
}

/// A sounding game: the desktop's music and a looping positioned effect.
fn sounding(iso: &PathBuf) -> Audio {
    let audio = Audio::headless(iso).unwrap();
    audio.desktop_bgm(0);
    let k = |x: f32| x.to_bits();
    assert_eq!(audio.se_on_3d_loop(230, None, &[k(300.0), 0, 0, 0]), 0);
    audio
}

/// The engine's state as far as it can be printed.
fn state(audio: &Audio) -> String {
    audio.with_engine(|e| format!("{:?} {:?} {:?} {} {:?}", e.spu.voices, e.driver, e.seq, e.ticks, e.spu.input_vol))
}

/// Game frame `f`'s sound events: the cursor's effect now and then.
fn events(audio: &Audio, f: usize) {
    if f % 7 == 3 {
        audio.se_on(4);
    }
    audio.frame();
}

#[test]
fn fast_sound_keeps_in_step_with_the_game() {
    let Some(iso) = iso_path() else {
        eprintln!("skipped: no disc image");
        return;
    };
    for times in [2usize, 3, 4] {
        for heard in [true, false] {
            let plain = sounding(&iso);
            let fast = sounding(&iso);
            fast.set_pace(Pace::Fast { times: times as u32, heard });
            // 120 game frames, `times` to a picture as the window runs
            // them: the plain run renders the `times` frames' 800 samples
            // each after them, the fast one plays 800 for the lot.
            let mut want = Vec::new();
            let mut got = Vec::new();
            for f in 0..120 {
                events(&plain, f);
                events(&fast, f);
                if (f + 1) % times == 0 {
                    let mut buf = vec![0i16; 1600 * times];
                    plain.render(&mut buf);
                    want.extend(buf);
                    let mut buf = vec![0i16; 1600];
                    fast.render(&mut buf);
                    got.extend(buf);
                }
            }
            assert_eq!(state(&plain), state(&fast), "{times}x: the engines part");
            assert!(want.iter().any(|&x| x != 0));
            let played: Vec<i16> = if heard {
                want.chunks(2 * times)
                    .flat_map(|run| {
                        let mean = |side: usize| {
                            let s: i32 = run.iter().skip(side).step_by(2).map(|&x| i32::from(x)).sum();
                            (s / times as i32) as i16
                        };
                        [mean(0), mean(1)]
                    })
                    .collect()
            } else {
                vec![0; want.len() / times]
            };
            assert_eq!(got, played, "{times}x heard {heard}");
            // Back to normal: the two go on alike.
            fast.set_pace(Pace::Normal);
            let (mut a, mut b) = (vec![0i16; 1600], vec![0i16; 1600]);
            plain.render(&mut a);
            fast.render(&mut b);
            assert_eq!(a, b, "{times}x: after the fast stretch");
        }
    }
}
