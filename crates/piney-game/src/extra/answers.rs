//! What each of a mail's two answers leads to, as the event scripts have it
//! (the hook `ReplyNamed`, docs/port/rules.md): a block that asks for one
//! (`mail_5`, `mail_6`) sends the next mail, raises the friendship or closes
//! the event.

use std::collections::BTreeMap;
use std::sync::{Arc, OnceLock};

use piney_data::volume::{PerVolume, Volume};
use piney_event::ir::{Cond, Event, Op};
use piney_rules::hook::{Answer, Answers};

static READ: PerVolume<OnceLock<Arc<Answers>>> = PerVolume::new([const { OnceLock::new() }; 8]);

/// The answers of `volume`'s mails; none before its scripts are read.
pub fn of(volume: Volume) -> Arc<Answers> {
    if let Some(read) = READ[volume].get() {
        return read.clone();
    }
    match piney_event::official::events_of(volume) {
        Ok(events) => READ[volume].get_or_init(|| Arc::new(asked(&events))).clone(),
        Err(_) => Arc::default(),
    }
}

/// By mail, what `events` do on its first and on its second answer; the mails
/// no script asks the answer of are not among them.
fn asked(events: &[Event]) -> Answers {
    let mut answers: Answers = BTreeMap::new();
    for (event, block) in events.iter().flat_map(|e| e.script.blocks.iter().map(move |b| (e, b))) {
        for (mail, which) in block.conds.iter().filter_map(answer) {
            let Answer { mails, friendship, ends } = &mut answers.entry(mail).or_default()[which];
            for op in &block.ops {
                match *op {
                    Op::Mail { mail } | Op::MailVol { mail } | Op::MailMember { mail, .. } => {
                        mails.extend(u16::try_from(mail));
                    }
                    Op::Friendship { num, .. } => *friendship += i32::from(num),
                    Op::EndEvent { grp } => *ends |= grp < 0 || u16::try_from(grp) == Ok(event.number),
                    _ => {}
                }
            }
        }
    }
    answers
}

/// The mail and the answer, 0 or 1, that `cond` asks for.
fn answer(cond: &Cond) -> Option<(u16, usize)> {
    let (mail, which) = match *cond {
        Cond::Mail5 { mail } => (mail, 0),
        Cond::Mail6 { mail } => (mail, 1),
        _ => return None,
    };
    Some((u16::try_from(mail).ok()?, which))
}
