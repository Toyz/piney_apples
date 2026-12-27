//! Issue #110: the quit prompt keeps the game's picture on the GPU. It was
//! read back and an upload of every frame, 59 MB at render scale 8 and 78 MB
//! on a wide screen, each time copied and summed to be known again.

use super::*;
use crate::extra::quit::{Answer, QuitPrompt};

#[test]
fn the_quit_prompts_frames_are_as_cheap_at_any_scale() {
    let Some(mut s) = session(false) else { return };
    let archive = s.env.archive.clone();
    let Ok(mut gs) = crate::render::headless(archive.clone()) else { return };
    let fonts = crate::console_fonts(&s.env.iso, &archive).expect("the console's fonts");
    let mut pad = Pad::default();
    let mut title = Frame::new();
    for _ in 0..200 {
        pad.read(&Raw::default());
        title = s.step(&pad);
        s.take_events();
    }
    for scale in [1, 4] {
        gs.set_scale(scale);
        gs.render(&title);
        let picture = gs.read_back();
        let (w, h) = gs.target_size();
        assert!(picture.as_chunks::<4>().0.iter().any(|p| *p != picture[..4]), "a black screen");
        let mut q = QuitPrompt::open(piney_data::volume::Volume::Inf, &archive, fonts.clone(), s.save_copy());
        q.hold(Some(gs.as_mut()), None);
        let mut closed = None;
        for f in 0..200 {
            let buttons = if f == 60 { Buttons::START } else { Buttons::NONE };
            let answer = q.frame(&Raw { buttons, ..Raw::default() });
            if answer == Answer::Back {
                closed = Some(f);
                break;
            }
            let frame = q.picture(s.frame_rate());
            let sent: usize = frame.uploads.iter().map(|u| u.pixels.len()).sum();
            assert!(sent < 100_000, "frame {f}: {sent} bytes");
            gs.render(&frame);
            // The corner is outside the window: the game's, to the byte.
            let now = gs.read_back();
            let corner = |p: &[u8]| {
                (0..h / 8).flat_map(|y| p[(y * w * 4) as usize..][..w as usize].to_vec()).collect::<Vec<_>>()
            };
            assert!(corner(&now) == corner(&picture), "frame {f} at scale {scale}");
            assert_eq!(f == 50, now != picture && f == 50, "the window is open");
        }
        assert!(closed.is_some_and(|f| f > 60), "{closed:?}");
        gs.render(&q.backdrop());
        assert!(gs.read_back() == picture, "the game's picture again at scale {scale}");
    }
}
