//! Not the game's: what the story does for a mail's two replies, read from
//! the scripts, and the bundled rule that colours the one that goes on.

use piney_data::volume::Game;
use piney_input::Buttons;
use piney_rules::hook::Answer;

use super::screen_drawn::{differ, keep};
use super::*;

fn answer(mails: &[u16], friendship: i32, ends: bool) -> Answer {
    Answer { mails: mails.to_vec(), friendship, ends }
}

/// Every disc's scripts: BlackRose's four mails of Infection, whose replies
/// all discs answer alike, and that a mail a reply brings is one of the disc's.
#[test]
fn the_scripts_say_what_a_reply_does() {
    for v in Volume::ALL {
        let Some(iso) = crate::testing::check_disc(v) else { continue };
        let mut disc = crate::open_disc(&iso).expect("the disc");
        piney_event::official::events(&mut disc).expect("the scripts");
        let answers = crate::extra::answers::of(v);
        let count = piney_desktop::content::mail_count(v);
        println!("{v}: {} mails", answers.len());
        assert_eq!(answers.len(), if v.game() == Game::Quarantine { 179 } else { 144 }, "{v}");
        assert_eq!(answers[&85], [answer(&[87], 10, false), answer(&[86], 10, false)], "{v}");
        assert_eq!(answers[&86], [answer(&[], 0, true), answer(&[87], 0, false)], "{v}");
        assert_eq!(answers[&87], [answer(&[88], 10, false), answer(&[], 10, true)], "{v}");
        assert_eq!(answers[&88], [answer(&[], 10, true), answer(&[89], 10, false)], "{v}");
        let next = answers.values().flatten().flat_map(|a| &a.mails);
        assert!(next.clone().all(|&m| usize::from(m) < count), "{v}");
        // The last mail of seven of Quarantine's closes the event as it is sent.
        let last = answers.values().flatten().filter(|a| a.ends && !a.mails.is_empty()).count();
        assert_eq!(last, if v.game() == Game::Quarantine { 7 } else { 0 }, "{v}");
    }
}

/// BlackRose's mail whose second reply brings the next.
const MAIL: usize = 86;

/// The desktop of a new game with [`MAIL`] come, as far as its two replies.
fn asked(disc: &str, rule: &[&str]) -> Option<(Session, Frame)> {
    let mut s = session_on(disc, true, Some(empty_card()))?;
    for line in rule {
        s.console(&format!("rule reply_hints {line}"));
    }
    let mut pad = Pad::default();
    new_game(&mut s, &mut pad);
    let v = volume_of(&s.env.iso);
    // `settle`, with OK as the disc has it.
    for n in 0.. {
        if matches!(&s.stage, Stage::Desktop(d) if d.playing()) {
            break;
        }
        assert!(n < 6000, "{disc}: the setup does not end: {}", Mode::title(&s));
        let skip = streaming(&s).then_some(Buttons::CIRCLE | Buttons::START);
        let push = if n % 30 == 29 { skip.unwrap_or(confirm(v)) } else { Buttons::NONE };
        press(&mut s, &mut pad, push);
    }
    let Stage::Desktop(d) = &mut s.stage else { panic!("not on the desktop") };
    d.save_state_mut().expect("its save").save.new_mail(MAIL);
    for f in 0..20_000 {
        let Stage::Desktop(d) = &s.stage else { panic!("left the desktop: {}", Mode::title(&s)) };
        let mailer = d.desktop().map(|d| d.mailer());
        let up = mailer.is_some_and(|m| m.open_mail() == Some(MAIL) && m.reply_state().2 == 9);
        let mut raw = desktop_player(d, f);
        // The player's OK and cancel are America's.
        raw.buttons = match raw.buttons {
            _ if up => Buttons::NONE,
            Buttons::CROSS => confirm(v),
            Buttons::CIRCLE => cancel(v),
            other => other,
        };
        pad.read(&raw);
        let frame = s.step(&pad);
        s.take_events();
        if up {
            return Some((s, frame));
        }
    }
    panic!("{disc}: no replies: {}", Mode::title(&s))
}

/// The second reply is in the rule's colour and all else is as without it.
#[test]
fn the_reply_that_goes_on_has_its_colour() {
    for (disc, line, colour) in [
        ("infection", "colour blue", [48, 96, 128]),
        ("quarantine", "colour gold", [128, 104, 32]),
        ("infection-jp", "colour green", [72, 128, 72]),
    ] {
        let (Some((_, plain)), Some((s, own))) = (asked(disc, &[]), asked(disc, &["on", line])) else { continue };
        let [gone, new] = differ(&plain, &own);
        assert!(!new.is_empty(), "{disc}: no colour");
        assert_eq!(gone.len(), new.len(), "{disc}");
        for (was, is) in gone.iter().zip(&new) {
            assert!(was.0.verts.iter().zip(&is.0.verts).all(|(a, b)| (a.x, a.y, a.u, a.v) == (b.x, b.y, b.u, b.v)));
            assert!(is.0.verts.iter().all(|v| v.rgba.0[..3] == colour), "{disc}: {:?}", is.0.verts[0].rgba);
        }
        let rows: std::collections::BTreeSet<_> = new.iter().map(|p| p.0.verts[0].y as i32).collect();
        println!("{disc}: {} lines in colour, at {rows:?}", new.len());
        assert_eq!(rows.len(), 1, "{disc}: one of the two");
        keep(&s, &own, &format!("reply_{disc}"));
    }
}
