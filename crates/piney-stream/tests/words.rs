//! The words a scene's effect task puts up reach the frame. The lines, their
//! place, letters and colour are the game's by
//! `tools/test_stream_tasks_rs.py`; here they are looked for in what the
//! stream hands the renderer. Skipped without the disc.

use std::path::Path;

use piney_data::archive::Archive;
use piney_data::iso::Iso;
use piney_data::rand::Rand;
use piney_input::Pad;
use piney_stream::event::EventStream;
use piney_stream::{Options, Stream};

/// Outbreak's `str1430`, whose words come first of all: at step 142.
const STREAM: usize = 60;
const FIRST: usize = 142;

#[test]
fn a_scenes_own_words_are_drawn() {
    for disc in ["outbreak", "outbreak-jp"] {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../work/{disc}/{disc}.iso"));
        if !path.exists() {
            eprintln!("skipped: no {}", path.display());
            continue;
        }
        let mut iso = Iso::open(&path).unwrap();
        let volume = iso.volume().unwrap();
        let data = Archive::new(iso.read_path("DATA/DATA.BIN").unwrap()).unwrap();
        let mut start = || {
            let mut rand = Rand::default();
            let stream = Stream::with_options(&mut iso, STREAM, Options::default(), &mut rand).unwrap();
            (stream, rand)
        };
        // Without fonts nothing is drawn of them: the frames differ by them
        // alone.
        let (stream, mut rand) = start();
        let mut played = EventStream::without_window(volume, &data, stream).unwrap();
        let (stream, mut bare_rand) = start();
        let mut bare = EventStream::with_subtitles(stream, None);
        for step in 1..=FIRST {
            let (with, without) = (played.step(&Pad::default(), &mut rand), bare.step(&Pad::default(), &mut bare_rand));
            let shown = played.stream().effect().map_or(&[][..], |t| t.text_draws());
            let lines = shown.iter().filter(|l| !l.text.is_empty()).count();
            assert_eq!(with.uploads.len() - without.uploads.len(), lines, "{disc} step {step}: a texture a line");
            assert_eq!(with.cmds.len() > without.cmds.len(), lines > 0, "{disc} step {step}");
            assert_eq!(lines > 0, step == FIRST, "{disc} step {step}: {lines} lines");
        }
    }
}
