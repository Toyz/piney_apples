//! The rules of a mod that is switched off, for a program that only shows them:
//! what the manifest says of each, and no script read.

use piney_rules::{Action, Cx, Hook, Manifest, Rule, State};

use crate::Fault;
use crate::manifest::SaidRule;

struct Shown(&'static Manifest);

impl Rule for Shown {
    fn manifest(&self) -> &'static Manifest {
        self.0
    }

    fn hook(&self, _: &Cx<'_>, _: &Hook, _: &mut State) -> Vec<Action> {
        Vec::new()
    }
}

/// The rules `said` of a mod of the folder registered, or none of them.
pub(crate) fn registered(said: Vec<SaidRule>) -> Result<Vec<&'static Manifest>, Fault> {
    let kept = |r: SaidRule| Ok(&*Box::leak(Box::new(Shown(r.kept(true)?))));
    let rules = said.into_iter().map(kept).collect::<Result<Vec<&'static Shown>, Fault>>()?;
    let all: Vec<&'static dyn Rule> = rules.iter().map(|&r| r as _).collect();
    piney_rules::register_all(&all)?;
    Ok(rules.into_iter().map(|r| r.0).collect())
}
