//! Not the game's: what a page of the Skills menu lists, which the rules may
//! change (piney-rules' `SkillsListed` hook, docs/port/rules.md).

use piney_rules::hook::{SkillPage, SkillsListed};
use piney_rules::{Action, Hook, HookKind};

use crate::ctrl::Ctx;
use crate::items::{self, SKILL_SLOTS};

const PAGES: [SkillPage; 6] = [
    SkillPage::Attack,
    SkillPage::Magic,
    SkillPage::Recovery,
    SkillPage::Strengthen,
    SkillPage::Weaken,
    SkillPage::Drain,
];

/// Member `pc`'s skills on `page`: the game's list ([`items::skill_list`]),
/// or a rule's.
pub fn listed(x: &mut Ctx, pc: usize, page: i32) -> [i16; SKILL_SLOTS] {
    let mut list = items::skill_list(&x.texts.items, x.save, pc, page);
    let page = usize::try_from(page).ok().and_then(|p| PAGES.get(p));
    let Some(&page) = page.filter(|_| x.save.rules.listening(HookKind::SkillsListed)) else { return list };
    let skills = |of: &[i16]| of.iter().filter(|&&s| s >= 0).map(|&s| s.into()).collect();
    let learned: [i16; SKILL_SLOTS] = std::array::from_fn(|k| items::save_skill(x.save, pc, k));
    let hook = Hook::SkillsListed(SkillsListed {
        member: pc as i32,
        page,
        skills: skills(&list),
        learned: skills(&learned),
        drained: x.save.save.drain_count().into(),
    });
    for a in x.save.rules.hook(x.texts.volume, &hook, &mut x.save.save) {
        match a {
            Action::Skills(all) => {
                let known = |&s: &i32| s > 0 && x.texts.items.skill(s).is_some();
                let mut rows = all.into_iter().filter(known).filter_map(|s| i16::try_from(s).ok());
                list = std::array::from_fn(|_| rows.next().unwrap_or(-1));
            }
            a => tracing::warn!("{a:?} is not taken at SkillsListed"),
        }
    }
    list
}
