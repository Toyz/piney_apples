//! What the game's code raises for the journal and whoever else listens
//! (`piney-events`), as hooks: so a rule hears of a foe felled or an item got
//! wherever the game does it, with no point of its own to be told from.

use piney_events::{Event, Foe as Raised, Item, On};

use crate::hook::{
    Carried, FightBegan, FightEnded, Foe, FoeDrained, FoeFelled, FoeMet, Hook, HookKind, ItemGiven, ItemGot, ItemSold,
    ItemUsed, LevelGained, Member, MemberFell, MemberRevived, Place, ProtectBroken, SkillLearned, StoryEnded, Target,
};

/// The hooks [`hook`] makes.
pub const HOOKS: [HookKind; 15] = [
    HookKind::FightBegan,
    HookKind::FightEnded,
    HookKind::MemberFell,
    HookKind::MemberRevived,
    HookKind::FoeMet,
    HookKind::FoeFelled,
    HookKind::ProtectBroken,
    HookKind::FoeDrained,
    HookKind::ItemGot,
    HookKind::ItemSold,
    HookKind::ItemUsed,
    HookKind::ItemGiven,
    HookKind::SkillLearned,
    HookKind::LevelGained,
    HookKind::StoryEnded,
];

/// The hook of an event at `at` with this `party`; None where the rules have
/// one of their own (the party come to a place) or nothing to do with it (the
/// game saved). `known` is the foe it is about as the world has it.
pub fn hook(event: &Event, at: Option<Place>, party: &[Member], known: Option<&Foe>) -> Option<Hook> {
    let party = || party.to_vec();
    let whole = |raised: Raised| {
        let (boss, row) = match raised {
            Raised::Enemy(row) => (false, row.into()),
            Raised::Boss(row) => (true, row.into()),
        };
        Foe { boss, row, ..known.cloned().unwrap_or_default() }
    };
    Some(match *event {
        Event::FightBegan => Hook::FightBegan(FightBegan { party: party(), at }),
        Event::FightEnded => Hook::FightEnded(FightEnded { party: party(), at }),
        Event::MemberFell { member, by } => {
            Hook::MemberFell(MemberFell { member: member.into(), by: by.map(whole), party: party(), at })
        }
        Event::MemberRevived { member } => {
            Hook::MemberRevived(MemberRevived { member: member.into(), party: party(), at })
        }
        Event::Fought { foe } => Hook::FoeMet(FoeMet { foe: whole(foe), at }),
        Event::Defeated { foe } => Hook::FoeFelled(FoeFelled { foe: whole(foe), at }),
        Event::ProtectBroken { foe } => Hook::ProtectBroken(ProtectBroken { foe: whole(foe), at }),
        Event::Drained { foe, ref got } => {
            let got = got.iter().map(|&i| so_many(i, 1)).collect();
            Hook::FoeDrained(FoeDrained { foe: whole(foe), got, at })
        }
        Event::GotItem { item, n, from } => Hook::ItemGot(ItemGot { item: so_many(item, n), from, at }),
        Event::Sold { item, n, price, gold } => Hook::ItemSold(ItemSold { item: so_many(item, n), price, gold, at }),
        Event::UsedItem { member, item, on } => {
            let on = on.map(|on| match on {
                On::Member(id) => Target::Member(id.into()),
                On::Foe(foe) => {
                    let Foe { boss, row, rule, who, .. } = whole(foe);
                    Target::Foe { boss, row, rule, who }
                }
            });
            Hook::ItemUsed(ItemUsed { member: member.into(), item: so_many(item, 1), on, at })
        }
        Event::Gave { member, item } => {
            Hook::ItemGiven(ItemGiven { member: member.into(), item: so_many(item, 1), at })
        }
        Event::LearnedSkill { member, skill } => {
            Hook::SkillLearned(SkillLearned { member: member.into(), skill: skill.into(), at })
        }
        Event::LevelUp { member, level } => {
            Hook::LevelGained(LevelGained { member: member.into(), level: level.into(), at })
        }
        Event::StoryEnded { event } => Hook::StoryEnded(StoryEnded { event: event.into(), at }),
        _ => return None,
    })
}

fn so_many(item: Item, n: u16) -> Carried {
    Carried { cat: item.category.into(), id: item.id.into(), count: n.into() }
}

#[cfg(test)]
mod tests {
    use piney_events::Source;

    use super::*;
    use crate::Point;

    /// Every hook listed here is one an event makes, and the other way round.
    #[test]
    fn the_events_make_the_hooks_listed() {
        let (foe, item) = (Raised::Boss(3), Item { category: 13, id: 2 });
        let (rule, who) = (Some("hunt".to_string()), Some("old".to_string()));
        let pos = Some(Point { x: 5, y: -8 });
        let known = Foe { boss: true, row: 2, rule: rule.clone(), who: who.clone(), pos };
        let events = [
            Event::FightBegan,
            Event::FightEnded,
            Event::MemberFell { member: 1, by: Some(foe) },
            Event::MemberRevived { member: 1 },
            Event::Fought { foe },
            Event::Defeated { foe },
            Event::ProtectBroken { foe },
            Event::Drained { foe, got: vec![item] },
            Event::GotItem { item, n: 2, from: Source::Chest },
            Event::Sold { item, n: 3, price: 100, gold: 150 },
            Event::UsedItem { member: 0, item, on: Some(On::Foe(foe)) },
            Event::Gave { member: 1, item },
            Event::LearnedSkill { member: 0, skill: 7 },
            Event::LevelUp { member: 0, level: 9 },
            Event::StoryEnded { event: 31 },
            Event::Saved { slot: 1 },
        ];
        let made: Vec<Hook> = events.iter().filter_map(|e| hook(e, None, &[], Some(&known))).collect();
        assert_eq!(made.iter().map(Hook::kind).collect::<Vec<_>>(), HOOKS);
        let two = Carried { cat: 13, id: 2, count: 2 };
        assert!(made.contains(&Hook::ItemGot(ItemGot { item: two, from: Source::Chest, at: None })));
        let on = Some(Target::Foe { boss: true, row: 3, rule, who });
        let one = Carried { count: 1, ..two };
        assert!(made.contains(&Hook::ItemUsed(ItemUsed { member: 0, item: one, on, at: None })));
        assert!(made.contains(&Hook::FoeFelled(FoeFelled { foe: Foe { row: 3, ..known }, at: None })));
    }
}
