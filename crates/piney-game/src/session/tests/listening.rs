//! Listening never changes the game: a player's pad log replayed through
//! the launcher with the journal, the achievements and a collecting observer
//! attached at the boot, and again with none, is the same frame for frame (the title, the
//! frame's events, the frame drawn, the save and the frame's samples).

use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::{Arc, Mutex};

use piney_data::volume::Volume;
use piney_events::{Event as Raised, Frame as At, Observer, View};

use super::*;

/// What the observed run heard, in order.
#[derive(Clone, Default)]
struct Heard(Arc<Mutex<Vec<(At, Raised)>>>);

impl Observer for Heard {
    fn event(&mut self, at: At, event: &Raised, _: &View<'_>) {
        self.0.lock().unwrap().push((at, event.clone()));
    }
}

/// Each frame's fingerprint, the log replayed with `attach` run on the
/// booted session's hub (with its volume).
fn replay(log: &str, mut attach: impl FnMut(&mut piney_events::Events, Volume)) -> Vec<u64> {
    let mut prints = Vec::new();
    let mut buf = vec![0i16; 2 * 800];
    let booted = |m: &mut dyn Mode| {
        let volume = m.session().map(|s| s.env.volume).unwrap_or_default();
        attach(m.listeners().expect("the game's session has listeners"), volume);
    };
    crate::mode::launcher::replay_pad_log_booting(
        log,
        |_, _, raw| raw,
        |_| true,
        booted,
        |_, mode, events, audio, frame| {
            let mut h = DefaultHasher::new();
            mode.title().hash(&mut h);
            format!("{events:?}").hash(&mut h);
            format!("{frame:?}").hash(&mut h);
            if let Some(s) = mode.save_copy() {
                s.record().hash(&mut h);
            }
            audio.render(&mut buf);
            buf.hash(&mut h);
            prints.push(h.finish());
        },
    );
    prints
}

/// `PINEY_PADLOG=FILE [PINEY_LAUNCHER_ROW=N] cargo test --release -p
/// piney-game listening_changes_nothing -- --ignored --nocapture`, once
/// per volume's log, with a build in the port's folder: both runs match
/// frame for frame, and the observed one heard events (counted by kind,
/// and written to the journal in the temporary folder).
#[test]
#[ignore]
fn listening_changes_nothing() {
    let Some(log) = std::env::var_os("PINEY_PADLOG") else { return };
    let log = log.into_string().unwrap();
    let journal = std::env::temp_dir().join(format!("listening-{}.jsonl", std::process::id()));
    let _ = std::fs::remove_file(&journal);
    let list = journal.with_extension("json");
    let heard = Heard::default();
    let observed = replay(&log, |l, volume| {
        l.attach(Box::new(heard.clone()));
        l.attach(Box::new(piney_events::journal::Journal::open(journal.clone(), volume)));
        crate::extra::earned::attach(l, list.clone());
    });
    let alone = replay(&log, |_, _| {});
    assert_eq!(observed.len(), alone.len(), "the runs' lengths");
    let first = observed.iter().zip(&alone).position(|(a, b)| a != b);
    assert_eq!(first, None, "the observed run left the other at frame {first:?}");
    let heard = heard.0.lock().unwrap().clone();
    assert!(!heard.is_empty(), "nothing was raised");
    let mut kinds = std::collections::BTreeMap::<String, usize>::new();
    for (_, e) in &heard {
        let k = format!("{e:?}");
        *kinds.entry(k.split([' ', '{', '(']).next().unwrap_or_default().to_string()).or_default() += 1;
    }
    let lines = std::fs::read_to_string(&journal).map_or(0, |t| t.lines().count());
    // Past the cap the journal holds the newest KEEP and up to a quarter more.
    let keep = piney_events::journal::KEEP;
    let held = if heard.len() <= keep { heard.len()..=heard.len() } else { keep..=keep + keep / 4 };
    assert!(held.contains(&lines), "the journal's {lines} lines for {} events", heard.len());
    eprintln!("{} frames alike; heard {} events {kinds:?}; journal {}", observed.len(), heard.len(), journal.display());
    assert!(heard.windows(2).all(|w| w[0].0 <= w[1].0), "frames in order");
    assert!(matches!(heard[0].1, Raised::VolumeStarted { .. }));
}

/// A frame's fingerprint in a scripted run: the title, the frame drawn
/// and the save.
fn print_of(s: &mut Session, frame: &Frame) -> u64 {
    let mut h = DefaultHasher::new();
    Mode::title(s).hash(&mut h);
    format!("{frame:?}").hash(&mut h);
    if let Some(save) = s.save_copy() {
        save.record().hash(&mut h);
    }
    h.finish()
}

/// Infection's event 3 fight and Data Drain ([`super::drain_in_a_fight`])
/// with an observer and the achievements attached as it starts, and with
/// none: the same frames; the observer heard the fight, the drain and its
/// take as the game did them, and the drain earned its achievement.
#[test]
fn a_fight_listened_to_is_the_same_fight() {
    let heard = Heard::default();
    let list = std::env::temp_dir().join(format!("fight-{}.json", std::process::id()));
    let mut told = None;
    let mut observed = Vec::new();
    let run = super::drain_in_a_fight(false, |s, i, frame| {
        if i == 0 {
            s.listeners.attach(Box::new(heard.clone()));
            told = Some(crate::extra::earned::attach(&mut s.listeners, list.clone()));
        }
        observed.push(print_of(s, frame));
    });
    if run.is_none() {
        return;
    }
    let earned: Vec<String> = told.iter().flat_map(|t| t.try_iter()).map(|e| e.key).collect();
    assert!(earned.contains(&"world/drain".to_string()), "{earned:?}");
    std::fs::remove_file(&list).unwrap();
    let mut alone = Vec::new();
    super::drain_in_a_fight(false, |s, _, frame| alone.push(print_of(s, frame)));
    let first = observed.iter().zip(&alone).position(|(a, b)| a != b);
    assert_eq!((observed.len(), first), (alone.len(), None), "the observed fight left the other");
    let heard: Vec<Raised> = heard.0.lock().unwrap().iter().map(|(_, e)| e.clone()).collect();
    let fought = heard.iter().position(|e| matches!(e, Raised::Fought { foe: piney_events::Foe::Enemy(_) }));
    let drained = heard.iter().position(|e| matches!(e, Raised::Drained { .. }));
    let took = heard.iter().position(|e| matches!(e, Raised::GotItem { from: piney_events::Source::Drain, n: 1, .. }));
    assert!(fought.is_some() && fought < drained && drained < took, "{heard:?}");
    // The drained foe is one that was fought, and the item got the drain's.
    let (Some(Raised::Drained { foe, got }), Some(Raised::GotItem { item, .. })) =
        (drained.map(|k| &heard[k]), took.map(|k| &heard[k]))
    else {
        unreachable!()
    };
    assert!(heard.contains(&Raised::Fought { foe: *foe }), "{foe:?} drained, not fought");
    assert!(got.contains(item), "{item:?} not among {got:?}");
}

/// Tarvos (Quarantine's event 310) fought under god by the story's pilot
/// to the event's end with an observer: it comes into the fight, its
/// drain is told (a Phase's drain refills it, `EPITAPH_HP`, and the fight
/// goes on), then its death once, as the last of its events. The rule
/// Cleared areas, told the same, has its area's boss felled.
/// `cargo test --release -p piney-game a_drained_boss -- --ignored`.
#[test]
#[ignore]
fn a_drained_boss_is_beaten_after_its_drain() {
    use piney_events::Foe;
    let Some(mut s) = super::arena::arena_session(&super::arena::EVENT_310, &[15, 6]) else { return };
    let heard = Heard::default();
    s.listeners.attach(Box::new(heard.clone()));
    s.console("god");
    s.console("rule cleared_areas on");
    let tarvos = |b: &piney_battle::boss::Boss| std::ptr::eq(b.def, &piney_battle::boss::defs::TARVOS);
    let p = super::arena::play(&mut s, 310, tarvos, 60_000, |s, _, _| {
        s.take_events();
    });
    assert!(p.ended_at.is_some(), "event 310 did not end: {}", Mode::title(&s));
    let heard: Vec<Raised> = heard.0.lock().unwrap().iter().map(|(_, e)| e.clone()).collect();
    let boss = heard.iter().find_map(|e| match e {
        Raised::Fought { foe: f @ Foe::Boss(_) } => Some(*f),
        _ => None,
    });
    let Some(boss) = boss else { panic!("no boss fought: {heard:?}") };
    let at = |want: &dyn Fn(&Raised) -> bool| heard.iter().position(want);
    let fought = at(&|e| *e == Raised::Fought { foe: boss });
    let drained = at(&|e| matches!(e, Raised::Drained { foe, .. } if *foe == boss));
    let beaten: Vec<usize> =
        heard.iter().enumerate().filter(|(_, e)| **e == Raised::Defeated { foe: boss }).map(|(k, _)| k).collect();
    assert!(fought < drained && drained.is_some(), "{heard:?}");
    assert_eq!(beaten.len(), 1, "beaten once: {heard:?}");
    assert!(drained < Some(beaten[0]), "{heard:?}");
    use piney_rules::bundled::cleared_areas::{Boss, ID, Memory};
    let Stage::Area(a) = &s.stage else { panic!("left The World: {}", Mode::title(&s)) };
    let memory: Memory = a.world().state().rules.state(ID).expect("the rule's state").saved();
    let bosses: Vec<Boss> = memory.areas.iter().map(|a| a.boss).collect();
    assert_eq!(bosses, [Boss::Felled], "{memory:?}");
}

/// Corbenik (event 313) under god to the event's end with an observer:
/// each form comes into the fight (the second remade on the first's
/// character, the third made by block 19), and only the third's death is
/// told as beaten; the forms that give way say nothing.
/// `cargo test --release -p piney-game corbeniks_forms -- --ignored`.
#[test]
#[ignore]
fn corbeniks_forms_end_in_one_defeat() {
    use piney_battle::boss::defs;
    use piney_events::Foe;
    let Some(mut s) = super::arena::arena_session(&super::arena::EVENT_313, &[15, 6]) else { return };
    let heard = Heard::default();
    s.listeners.attach(Box::new(heard.clone()));
    s.console("god");
    let corbenik = |b: &piney_battle::boss::Boss| {
        [&defs::CORBENIK, &defs::CORBENIK_SECOND, &defs::CORBENIK_THIRD].iter().any(|d| std::ptr::eq(b.def, *d))
    };
    let p = super::arena::play(&mut s, 313, corbenik, 240_000, |s, _, _| {
        s.take_events();
    });
    assert!(p.ended_at.is_some(), "event 313 did not end: {}", Mode::title(&s));
    let heard: Vec<Raised> = heard.0.lock().unwrap().iter().map(|(_, e)| e.clone()).collect();
    let forms: Vec<Foe> = heard
        .iter()
        .filter_map(|e| match e {
            Raised::Fought { foe: f @ Foe::Boss(_) } => Some(*f),
            _ => None,
        })
        .collect();
    assert_eq!(forms.len(), 3, "three forms fought: {heard:?}");
    let beaten: Vec<&Raised> = heard.iter().filter(|e| matches!(e, Raised::Defeated { foe: Foe::Boss(_) })).collect();
    assert_eq!(beaten, vec![&Raised::Defeated { foe: forms[2] }], "{heard:?}");
}
