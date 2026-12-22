//! The quit prompt over the title's OPENING movie, every frame's events
//! routed from power-on: while it is open the game's sound is held (only
//! the window's own cursor sounds are heard), and once cancelled the game
//! goes on with the very pictures and samples of a run that never opened
//! it, the movie's picture and sound together.

use super::*;
use crate::extra::quit::{Answer, QuitPrompt};

/// A game frame as the window runs one: the pad, the step, every event to
/// the sound, its sound frame, then 800 samples.
fn frame(s: &mut Session, pad: &mut Pad, audio: &crate::sound::Audio, out: &mut Vec<i16>) -> (Frame, bool) {
    pad.read(&Raw::default());
    let f = s.step(pad);
    let events = s.take_events();
    let opening = events.iter().any(|e| matches!(e, Event::MovieAudio(_)));
    crate::handle(events, Some(audio));
    audio.frame();
    let mut buf = [0i16; 1600];
    audio.render(&mut buf);
    out.extend(buf);
    (f, opening)
}

/// Power on to `into` frames into OPENING (its sound starts at 2.57 s);
/// the frames since power-on.
fn to_opening(s: &mut Session, pad: &mut Pad, audio: &crate::sound::Audio, into: u32) -> u32 {
    let mut out = Vec::new();
    let mut n = 0;
    loop {
        n += 1;
        if frame(s, pad, audio, &mut out).1 {
            break;
        }
        assert!(n < 2000, "no opening: {}", Mode::title(s));
    }
    for _ in 0..into {
        frame(s, pad, audio, &mut out);
    }
    n + into
}

#[test]
fn the_quit_prompt_holds_the_game_and_its_sound() {
    let (Some(mut plain), Some(mut held)) = (session(false), session(false)) else { return };
    let a = crate::sound::Audio::headless(&plain.env.iso).unwrap();
    let b = crate::sound::Audio::headless(&held.env.iso).unwrap();
    let (mut pa, mut pb) = (Pad::default(), Pad::default());
    let at = to_opening(&mut plain, &mut pa, &a, 240);
    assert_eq!(to_opening(&mut held, &mut pb, &b, 240), at);
    // Escape: the prompt's first frame steps the game once, then holds.
    let iso = held.env.iso.clone();
    let archive = Arc::new(Archive::new(Iso::open(&iso).unwrap().read_path("DATA/DATA.BIN").unwrap()).unwrap());
    let fonts = crate::console_fonts(&iso, &archive).expect("the console's fonts");
    let mut q = QuitPrompt::open(piney_data::volume::Volume::Inf, &archive, fonts.clone(), held.save_copy());
    let (mut ra, mut rb) = (Vec::new(), Vec::new());
    let (fa, _) = frame(&mut plain, &mut pa, &a, &mut ra);
    let (fb, _) = frame(&mut held, &mut pb, &b, &mut rb);
    assert_eq!(fa, fb);
    q.hold(None, Some(&b));
    assert!(b.held());
    // The same window over a sound with nothing playing: what the prompt
    // alone makes.
    let c = crate::sound::Audio::headless(&iso).unwrap();
    let mut alone = QuitPrompt::open(piney_data::volume::Volume::Inf, &archive, fonts, held.save_copy());
    alone.hold(None, Some(&c));
    // The window: Up and Down (its cursor sounds), START on Cancel.
    let (mut sound, mut reference) = (Vec::new(), Vec::new());
    let mut back = None;
    for f in 0..600u32 {
        let buttons = match f {
            30 => Buttons::UP,
            60 => Buttons::DOWN,
            90 => Buttons::START,
            _ => Buttons::NONE,
        };
        let raw = Raw { buttons, ..Raw::default() };
        let answer = q.frame(&raw);
        // The window's pictures run its opening and closing.
        let rate = held.frame_rate();
        q.picture(rate);
        alone.picture(rate);
        assert_eq!(alone.frame(&raw), answer);
        let mut buf = [0i16; 1600];
        b.render(&mut buf);
        sound.extend(buf);
        c.render(&mut buf);
        reference.extend(buf);
        if answer == Answer::Back {
            back = Some(f);
            break;
        }
        assert_ne!(answer, Answer::Quit);
    }
    assert!(back.is_some(), "the prompt did not close");
    assert!(sound.iter().any(|&x| x != 0), "the prompt's sounds not heard");
    assert!(sound == reference, "the game heard under the prompt");
    drop(q);
    assert!(!b.held());
    // Five seconds on: the same pictures, and once the window's last sound
    // has rung out, the same samples.
    for n in 0..300 {
        let (fa, _) = frame(&mut plain, &mut pa, &a, &mut ra);
        let (fb, _) = frame(&mut held, &mut pb, &b, &mut rb);
        assert!(fa == fb, "picture {n} after the prompt differs");
    }
    assert!(title(&held).is_some_and(|t| t.movie.is_some()), "OPENING ended under the test");
    let last = ra.iter().zip(&rb).rposition(|(x, y)| x != y);
    assert!(last.is_none_or(|l| l < 2 * 48_000 * 2), "the sound parts at sample {last:?}");
    assert!(ra[ra.len() / 2..].iter().any(|&x| x != 0), "OPENING silent after the prompt");
}
