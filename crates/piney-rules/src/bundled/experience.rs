//! "Experience" (issue #96): a foe felled gives more of it, or less, by a
//! percentage of what the game gives, to everyone who gains any.

use crate::action::Action;
use crate::book::State;
use crate::hook::{EarnedBy, ExperienceGained, Hook, HookKind};
use crate::{Cx, Kind, Manifest, Rule, Setting};

pub const ID: &str = "experience";

pub static MANIFEST: Manifest = Manifest {
    id: ID,
    name: "Experience",
    about: "A foe felled gives more experience, or less",
    on_by_default: false,
    cheat: true,
    carries: false,
    hooks: &[HookKind::ExperienceGained],
    settings: &[Setting {
        name: "percent",
        label: "Percentage",
        help: "200 is twice what the game gives, 50 half, 0 none",
        kind: Kind::Number { default: 200, from: 0, to: 1000, step: 50 },
    }],
};

pub struct Experience;

impl Rule for Experience {
    fn manifest(&self) -> &'static Manifest {
        &MANIFEST
    }

    fn hook(&self, cx: &Cx<'_>, hook: &Hook, _state: &mut State) -> Vec<Action> {
        match hook {
            Hook::ExperienceGained(ExperienceGained { gained, by: EarnedBy::Felled { .. }, .. }) if cx.on => {
                vec![Action::Experience(share(*gained, cx.number("percent") as i32))]
            }
            _ => Vec::new(),
        }
    }
}

/// `percent` of `gained`, to the nearest; what is left of something is 1 at
/// least, as a foe far below the party gives no more than that.
fn share(gained: i32, percent: i32) -> i32 {
    let least = i32::from(gained > 0 && percent > 0);
    ((gained * percent + 50) / 100).max(least)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Book, Config, Volume};

    fn felled(lines: &[&str], gained: i32) -> Vec<Action> {
        let (mut book, mut config) = (Book::default(), Config::default());
        for l in lines {
            config.apply_line(&format!("rule experience {l}")).unwrap();
        }
        book.configure(&config);
        assert_eq!(book.listening(HookKind::ExperienceGained), lines.contains(&"on"), "off by default");
        let by = EarnedBy::Felled { level: 20 };
        let gain = ExperienceGained { member: 0, in_party: true, level: 12, experience: 300, gained, full: gained, by };
        book.hook(Volume::Inf, &Hook::ExperienceGained(gain), &mut piney_data::save::SaveData::new())
    }

    #[test]
    fn a_foe_gives_so_much_of_it() {
        assert_eq!(felled(&["on"], 130), [Action::Experience(260)]);
        assert_eq!(felled(&["on", "percent 50"], 13), [Action::Experience(7)]);
        assert_eq!(felled(&["on", "percent 50"], 1), [Action::Experience(1)]);
        assert_eq!(felled(&["on", "percent 0"], 520), [Action::Experience(0)]);
        assert_eq!(felled(&["on", "percent 1000"], 0), [Action::Experience(0)], "a member's 60 % of 1");
        assert_eq!(felled(&[], 130), []);
    }
}
