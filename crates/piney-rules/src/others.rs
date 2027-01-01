//! Rules that ask something of each other. One offers functions by name
//! ([`crate::Rule::offers`]); another calls one in the middle of its own hook
//! and has the answer at once ([`Others::call`]).

use std::collections::BTreeMap;
use std::sync::{Mutex, MutexGuard, PoisonError};

use serde_json::Value;

use crate::action::Action;
use crate::book::State;
use crate::{Cx, find};

/// How many calls one rule may come to at a hook, those of the called with
/// them, and how many may be under way in one another.
const CALLS: usize = 100;
const DEEP: usize = 8;

/// The other rules as they are while one is at its hook.
#[derive(Debug, Default)]
pub struct Others(Mutex<Talk>);

#[derive(Clone, Debug, Default)]
struct Talk {
    /// The states of those that offer something, as the calls so far have
    /// left them.
    states: BTreeMap<String, State>,
    /// Whose functions run, each called by the one before it: the hook's own
    /// rule is the first.
    busy: Vec<String>,
    calls: usize,
}

impl Others {
    /// For the rule `by` at its hook, with the `states` of those that offer
    /// something.
    pub(crate) fn of(by: &str, states: BTreeMap<String, State>) -> Others {
        Others(Mutex::new(Talk { states, busy: vec![by.into()], calls: 0 }))
    }

    /// Whether rule `id` is there, is on and offers `name`.
    pub fn offers(cx: &Cx<'_>, id: &str, name: &str) -> bool {
        find(id).is_some_and(|r| cx.config.is_on(r.manifest()) && r.offers().iter().any(|o| o == name))
    }

    /// What the function `name` of rule `id` answers to `given`, and what it
    /// does, for the caller to ask for with its own actions. One that fails
    /// has done nothing, and says why.
    pub fn call(&self, cx: &Cx<'_>, id: &str, name: &str, given: &Value) -> Result<(Value, Action), String> {
        let rule = find(id).ok_or_else(|| format!("there is no rule {id}"))?;
        let manifest = rule.manifest();
        if !rule.offers().iter().any(|o| o == name) {
            return Err(format!("the rule {id} offers no {name}"));
        }
        if !cx.config.is_on(manifest) {
            return Err(format!("the rule {id} is off"));
        }
        let before = self.begin(id)?;
        let mut state = before.states.get(id).cloned().unwrap_or_default();
        let done = rule.answer(&Cx { on: true, manifest, ..*cx }, name, given, &mut state);
        let mut talk = self.talk();
        talk.busy = before.busy;
        match done {
            Ok((answer, does)) => {
                let (saved, run, dice) = state.values();
                talk.states.insert(id.into(), state);
                Ok((answer, Action::As { rule: id.into(), saved, run, dice, does }))
            }
            Err(why) => {
                talk.states = before.states;
                Err(why)
            }
        }
    }

    /// A call to rule `id` begins: all as it was before it.
    fn begin(&self, id: &str) -> Result<Talk, String> {
        let mut talk = self.talk();
        if talk.busy.iter().any(|b| b == id) {
            return Err(format!("the rule {id} is in the middle of something itself"));
        }
        if talk.busy.len() > DEEP {
            return Err(format!("more than {DEEP} calls in one another"));
        }
        if talk.calls == CALLS {
            return Err(format!("more than {CALLS} calls to other rules at one hook"));
        }
        talk.calls += 1;
        let before = talk.clone();
        talk.busy.push(id.into());
        Ok(before)
    }

    fn talk(&self) -> MutexGuard<'_, Talk> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
