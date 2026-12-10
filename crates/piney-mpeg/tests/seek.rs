//! A seek ([`Movie::seek`]) leaves a movie as playing it to the place does:
//! for every PSS on Infection's disc, at every 19th picture and the last
//! few, the seeked movie's next picture and its whole state (the decoder
//! with its reference pictures and counters, the pictures ahead) are the
//! ones a decode from the start made. Skipped without the disc image
//! (PINEY_ISO).

use std::path::PathBuf;

use piney_data::iso::Iso;
use piney_mpeg::Movie;

fn iso_path() -> Option<PathBuf> {
    let p = std::env::var_os("PINEY_ISO")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../work/infection/infection.iso"));
    p.exists().then_some(p)
}

#[test]
fn a_seek_is_the_decode_to_the_place() {
    let Some(path) = iso_path() else {
        eprintln!("infection.iso not present; skipped");
        return;
    };
    let mut iso = Iso::open(path).unwrap();
    for movie in ["PSS/LOGO_B.PSS", "PSS/LOGO_C.PSS", "PSS/LOGO_H.PSS", "PSS/OPENING.PSS"] {
        // Every picture is shown once: as many as the picture start codes.
        let video = piney_data::pss::demux(&iso.read_path(movie).unwrap()).unwrap().video;
        let total = video.windows(4).filter(|w| *w == [0, 0, 1, 0]).count() as u32;
        let fresh = Movie::open(&mut iso, movie).unwrap();
        let mut played = fresh.clone();
        let mut n = 0u32;
        let mut checked = 0;
        let mut seeking = std::time::Duration::ZERO;
        loop {
            let mut seeked = fresh.clone();
            let check = n.is_multiple_of(19) || n + 6 >= total;
            if check {
                let t = std::time::Instant::now();
                seeked.seek(n).unwrap();
                seeking += t.elapsed();
            }
            let next = played.next_picture().unwrap();
            if check {
                let got = seeked.next_picture().unwrap();
                assert!(got == next, "{movie}: picture {n} after a seek is another");
                assert!(seeked == played, "{movie}: the movie after a seek to {n} is another");
                checked += 1;
            }
            if next.is_none() {
                break;
            }
            n += 1;
        }
        assert_eq!(n, total, "{movie}");
        eprintln!(
            "{movie}: {n} pictures, {checked} seeks the same, {:.1} ms a seek",
            seeking.as_secs_f64() * 1e3 / f64::from(checked.max(1))
        );
        assert!(checked > 5, "{movie}");
    }
}
