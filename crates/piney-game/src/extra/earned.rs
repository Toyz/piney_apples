//! Achievements in the running game (docs/port/achievements.md): the observer
//! that asks after them, and the line for what was just earned.

use std::sync::mpsc::{Receiver, channel};

use piney_achievements::{Earned, Ledger, Watch, set};
use piney_events::Events;

/// The port's sets on a session's events, the player's list at `path`; what
/// is earned comes out of the end returned.
pub fn attach(events: &mut Events, path: std::path::PathBuf) -> Receiver<Earned> {
    let (tell, told) = channel();
    events.attach(Box::new(Watch::new(set::bundled(), Ledger::open(path), tell)));
    told
}

/// The line for these, earned together: a save from before there was a list
/// brings several at once, which are only counted.
pub fn line(earned: &[Earned]) -> Option<String> {
    match earned {
        [] => None,
        [one] => Some(format!("Achievement: {}", one.name)),
        more => Some(format!("{} achievements", more.len())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_goes_by_its_name_and_more_by_their_number() {
        let e = |name: &str| Earned { key: "world/a".into(), name: name.into(), points: 5 };
        assert_eq!(line(&[]), None);
        assert_eq!(line(&[e("Oink")]).as_deref(), Some("Achievement: Oink"));
        assert_eq!(line(&[e("Oink"), e("A good trade")]).as_deref(), Some("2 achievements"));
    }
}
