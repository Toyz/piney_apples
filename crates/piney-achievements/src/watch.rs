//! The observer: the sets asked after every event of a session.

use std::sync::mpsc::Sender;
use std::time::{SystemTime, UNIX_EPOCH};

use piney_events::{Event, Frame, Observer, View};

use crate::ledger::{Entry, Ledger};
use crate::set::Set;
use crate::when::Pattern;

/// An achievement just earned, for whoever shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Earned {
    pub key: String,
    pub name: String,
    pub points: u32,
}

pub struct Watch {
    sets: &'static [Set],
    ledger: Ledger,
    told: Sender<Earned>,
    /// The last write failed (said once).
    failed: bool,
}

impl Watch {
    pub fn new(sets: &'static [Set], ledger: Ledger, told: Sender<Earned>) -> Watch {
        Watch { sets, ledger, told, failed: false }
    }
}

impl Observer for Watch {
    fn event(&mut self, _: Frame, event: &Event, view: &View<'_>) {
        let Ok(event) = serde_json::to_value(event) else { return };
        for set in self.sets {
            for a in set.all.iter().filter(|a| a.is_in(view.volume())) {
                let key = set.key(a);
                if self.ledger.earned(&key).is_some() {
                    continue;
                }
                let mut patterns = Vec::new();
                a.when.counts(&mut patterns);
                for (i, _) in patterns.iter().enumerate().filter(|(_, p)| p.fits(&event)) {
                    self.ledger.add_one(&key, i);
                }
                let counted =
                    |p: &Pattern| patterns.iter().position(|q| *q == p).map_or(0, |i| self.ledger.count(&key, i));
                if !a.when.holds(&event, view, &counted) {
                    continue;
                }
                let time = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
                self.ledger.earn(&key, Entry { volume: view.volume(), time });
                // No one to show it is no reason not to write it down.
                let _ = self.told.send(Earned { key, name: a.name.clone(), points: a.points });
            }
        }
    }

    fn flush(&mut self, _: Frame) {
        if let Err(e) = self.ledger.write()
            && !std::mem::replace(&mut self.failed, true)
        {
            tracing::warn!("the list of achievements: {e}");
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc::channel;

    use piney_data::save::SaveData;
    use piney_data::volume::Volume;
    use piney_events::{Foe, Item, Source};
    use serde_json::json;

    use super::*;
    use crate::When;
    use crate::set::bundled;

    const AT: Frame = Frame(0);

    fn got(from: Source) -> Event {
        Event::GotItem { item: Item { category: 12, id: 4 }, n: 1, from }
    }

    fn a_set(text: &str) -> &'static [Set] {
        Box::leak(Box::new([Set::read(text).unwrap()]))
    }

    #[test]
    fn it_counts_over_sessions_and_earns_once() {
        let path = std::env::temp_dir().join(format!("piney-achievements-watch-{}.json", std::process::id()));
        let sets = a_set(
            "id = \"t\"\nname = \"T\"\n[[achievement]]\nid = \"chests\"\nname = \"C\"\nabout = \"c\"\npoints = 5\n\
             when = { times = { of = { kind = \"GotItem\", from = \"Chest\" }, count = 3 } }",
        );
        let (tell, told) = channel();
        let view = View::new(Volume::Inf, None);
        for (from, n) in [(Source::Chest, 1), (Source::Shop, 1), (Source::Chest, 2), (Source::Chest, 3)] {
            // The game closed and opened again before each.
            let mut w = Watch::new(sets, Ledger::open(path.clone()), tell.clone());
            w.event(AT, &got(from), &view);
            w.flush(AT);
            if n < 3 {
                assert_eq!(sets[0].progress(&sets[0].all[0], &Ledger::open(path.clone())), Some((n, 3)));
            }
        }
        let mut w = Watch::new(sets, Ledger::open(path.clone()), tell);
        w.event(AT, &got(Source::Chest), &view);
        let told: Vec<Earned> = told.try_iter().collect();
        assert_eq!(told, [Earned { key: "t/chests".into(), name: "C".into(), points: 5 }]);
        std::fs::remove_file(path).unwrap();
    }

    /// What the save tells holds for play from before there was a list, at the
    /// first event of any kind; without a save nothing does.
    #[test]
    fn a_save_from_before_earns_what_it_shows() {
        let path = std::env::temp_dir().join(format!("piney-achievements-none-{}.json", std::process::id()));
        let earned = |volume, save: Option<&SaveData>| {
            let (tell, told) = channel();
            let mut w = Watch::new(bundled(), Ledger::open(path.clone()), tell);
            w.event(AT, &Event::VolumeStarted { volume }, &View::new(volume, save));
            told.try_iter().map(|e| e.key).collect::<Vec<_>>()
        };
        let mut save = SaveData::new();
        assert_eq!(earned(Volume::Mut, Some(&save)), [""; 0]);
        save.set_clear_flag(1);
        assert_eq!(earned(Volume::Mut, Some(&save)), [""; 0], "Mutation starts there");
        assert_eq!(earned(Volume::InfJp, Some(&save)), ["story/skeith", "story/infection"]);
        assert_eq!(earned(Volume::Inf, None), [""; 0]);
    }

    /// Every pattern of the bundled sets is like an event the game raises: a
    /// name misspelt in a file would never be earned.
    #[test]
    fn the_bundled_patterns_fit_an_event() {
        use Source::{Chest, Gift, Idol, Spring, TimeStatue, Trade, TrappedChest};
        let foe = Foe::Enemy(1);
        let mut events = vec![
            Event::Drained { foe, got: vec![] },
            Event::ProtectBroken { foe },
            Event::Defeated { foe },
            Event::Gave { member: 1, item: Item { category: 12, id: 4 } },
        ];
        events.extend((0..10).map(|n| Event::Defeated { foe: Foe::Boss(n) }));
        events.extend([Chest, TrappedChest, Idol, TimeStatue, Spring, Trade, Gift].map(got));
        let events: Vec<_> = events.iter().map(|e| serde_json::to_value(e).unwrap()).collect();
        fn patterns<'a>(w: &'a When, into: &mut Vec<&'a Pattern>) {
            match w {
                When::Event(p) | When::Times { of: p, .. } => into.push(p),
                When::All(all) | When::Any(all) => all.iter().for_each(|w| patterns(w, into)),
                _ => {}
            }
        }
        for a in bundled().iter().flat_map(|s| &s.all) {
            let mut all = Vec::new();
            patterns(&a.when, &mut all);
            for p in all {
                assert!(events.iter().any(|e| p.fits(e)), "{}: {p:?}", a.id);
            }
        }
        assert!(!Pattern(json!({ "kind": "Defeeted" })).fits(&events[2]));
    }
}
