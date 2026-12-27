//! "Kite's later drains" (issue #87): the Data Drains the bracelet grows into
//! in Mutation, Outbreak and Quarantine, listed in every volume once Kite has
//! the first: from the start, or by as many drains as those volumes ask. Each
//! does what it does there. Nothing of it goes into the save, so off, the
//! menu lists what the bracelet has earned.

use crate::action::Action;
use crate::book::State;
use crate::hook::{Hook, HookKind, SkillPage, SkillsListed};
use crate::{Choice, Cx, Kind, Manifest, Rule, Setting};

pub const ID: &str = "later_drains";

/// Rows of `skillTbl`: the first drain.
const DATA_DRAIN: i32 = 2;

/// The later ones, as the menu lists them: the setting, the skill, and the
/// drains done at which the bracelet grows into it.
const LATER: [(&str, i32, i32); 3] = [("arc", 3, 80), ("single", 4, 160), ("heart", 5, 240)];

pub static MANIFEST: Manifest = Manifest {
    id: ID,
    name: "Kite's later drains",
    about: "Drain Arc, 2128 Drain and Drain Heart, which come with the later volumes, in all of them",
    on_by_default: false,
    cheat: true,
    carries: false,
    hooks: &[HookKind::SkillsListed],
    settings: &[
        Setting {
            name: "when",
            label: "When",
            help: "as soon as Kite has Data Drain, or after 80, 160 and 240 Data Drains, as the later volumes ask",
            kind: Kind::Choice(&[
                Choice { name: "start", label: "From the start" },
                Choice { name: "earned", label: "By drains done" },
            ]),
        },
        Setting {
            name: "arc",
            label: "Drain Arc",
            help: "Data Drain on every foe near the target whose protect is broken, for 20 SP",
            kind: Kind::Switch(true),
        },
        Setting {
            name: "single",
            label: "2128 Drain",
            help: "Data Drain on one foe, with better chances of its rarer items, for 30 SP",
            kind: Kind::Switch(true),
        },
        Setting {
            name: "heart",
            label: "Drain Heart",
            help: "2128 Drain on every foe near the target whose protect is broken, for 40 SP",
            kind: Kind::Switch(true),
        },
    ],
};

pub struct LaterDrains;

impl Rule for LaterDrains {
    fn manifest(&self) -> &'static Manifest {
        &MANIFEST
    }

    fn hook(&self, cx: &Cx<'_>, hook: &Hook, _state: &mut State) -> Vec<Action> {
        let Hook::SkillsListed(SkillsListed { page: SkillPage::Drain, skills, drained, .. }) = hook else {
            return Vec::new();
        };
        if !cx.on || !skills.contains(&DATA_DRAIN) {
            return Vec::new();
        }
        let earned = cx.choice("when") == "earned";
        let given = |&(name, _, drains): &(&str, i32, i32)| cx.switch(name) && (!earned || *drained >= drains);
        let mut all = skills.clone();
        all.extend(LATER.iter().filter(|&l| given(l)).map(|&(_, skill, _)| skill));
        all.sort_unstable();
        all.dedup();
        if all == *skills { Vec::new() } else { vec![Action::Skills(all)] }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Book, Config, Volume};

    fn listed(lines: &[&str], page: SkillPage, skills: &[i32], drained: i32) -> Option<Vec<i32>> {
        let (mut book, mut config) = (Book::default(), Config::default());
        for l in lines {
            config.apply_line(&format!("rule later_drains {l}")).unwrap();
        }
        book.configure(&config);
        assert_eq!(book.listening(HookKind::SkillsListed), lines.contains(&"on"), "off by default");
        let hook = SkillsListed { member: 0, page, skills: skills.to_vec(), learned: vec![2, 6], drained };
        match &book.hook(Volume::Inf, &Hook::SkillsListed(hook), &mut piney_data::save::SaveData::new())[..] {
            [] => None,
            [Action::Skills(all)] => Some(all.clone()),
            a => panic!("{a:?}"),
        }
    }

    #[test]
    fn all_of_them_once_kite_has_the_first() {
        assert_eq!(listed(&["on"], SkillPage::Drain, &[2], 0), Some(vec![2, 3, 4, 5]));
        assert_eq!(listed(&["on"], SkillPage::Drain, &[2, 3], 90), Some(vec![2, 3, 4, 5]));
        assert_eq!(listed(&["on"], SkillPage::Drain, &[2, 3, 4, 5], 240), None);
        assert_eq!(listed(&["on"], SkillPage::Drain, &[], 0), None, "before he has the bracelet");
        assert_eq!(listed(&["on"], SkillPage::Attack, &[6], 0), None);
        assert_eq!(listed(&[], SkillPage::Drain, &[2], 0), None);
    }

    #[test]
    fn the_ones_switched_off_are_the_games() {
        assert_eq!(listed(&["on", "heart off", "single off"], SkillPage::Drain, &[2], 0), Some(vec![2, 3]));
        assert_eq!(listed(&["on", "arc off"], SkillPage::Drain, &[2, 3], 90), Some(vec![2, 3, 4, 5]), "earned");
    }

    #[test]
    fn earned_by_the_later_volumes_counts() {
        let by = |drained| listed(&["on", "when earned"], SkillPage::Drain, &[2], drained);
        assert_eq!((by(79), by(80)), (None, Some(vec![2, 3])));
        assert_eq!((by(160), by(240)), (Some(vec![2, 3, 4]), Some(vec![2, 3, 4, 5])));
    }
}
