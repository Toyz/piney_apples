//! A rule whose hooks are a script's functions: `arrived`, `map_drawn` ...
//! (`HookKind::name`), each called with the hook's view. `this` holds what
//! else the rule may know (whether it is on, its settings, the game) and its
//! state, `this.saved` and `this.run`, taken back once the function is done.
//! Nothing else a script sets outlasts the call: the game's save states, the
//! rewind and a replay know of no state but the port's.

use std::borrow::Cow;
use std::collections::BTreeSet;
use std::path::Path;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use piney_rules::{Action, Cx, Hook, HookKind, Manifest, Rule, State, Value as Set, Volume};
use serde_json::{Map, Value, json};

use crate::files::Files;
use crate::manifest::{SaidRule, text_of};
use crate::questions::Known;
use crate::view::view;
use crate::{Fault, SAYS, Source, lua, rhai};

/// How much a call may do before it is stopped: a loop's round or a call in
/// Lua, an operation in Rhai.
pub(crate) const STEPS: u32 = 200_000;

/// How many different faults a rule's log lines tell of.
const TOLD: usize = 20;

/// What a call left: the actions it asked for and the rule's state.
pub(crate) struct Done {
    pub actions: Vec<Action>,
    pub saved: Value,
    pub run: Value,
}

/// A script compiled, in one of the languages.
pub(crate) trait Compiled: Send + Sync {
    /// The names of the functions it has.
    fn functions(&self) -> &[String];

    /// Its function `name` called with `view`, `this` in its reach and
    /// `known` to ask about. An error is one line for the script's author.
    fn call(&self, name: &str, view: Value, this: Value, known: Arc<Known>) -> Result<Done, String>;
}

pub(crate) struct Script {
    manifest: &'static Manifest,
    file: String,
    compiled: Box<dyn Compiled>,
    /// The faults said already: a hook may come every frame.
    told: Mutex<BTreeSet<String>>,
}

impl Script {
    /// The rule `said` of the mod `at`, whose files are `files`.
    pub(crate) fn of(at: &Source, files: &Arc<Files>, mut said: SaidRule) -> Result<Script, Fault> {
        let file = std::mem::take(&mut said.script);
        let compile = match Path::new(&file).extension().and_then(|e| e.to_str()) {
            Some("lua" | "luau") => lua::compile,
            Some("rhai") => rhai::compile,
            _ => return Err(Fault::Language(file)),
        };
        let manifest = said.kept(matches!(at, Source::Folder(_)))?;
        let defaults = manifest.settings.iter().map(|s| (s.name.into(), set(s.kind.default_value()))).collect();
        let this = this(manifest.on_by_default, Volume::Inf, &defaults, &State::default());
        // A script may be where [`Files`] does not look: the folder has it.
        let text = match (files.own(&file), at) {
            (None, Source::Folder(dir)) => text_of(dir, &file)?.into(),
            (own, _) => Cow::Borrowed(own.unwrap_or_default()),
        };
        let compiled = compile(manifest.id, files, &file, &text, &this).map_err(Fault::Script)?;
        let has = |k: &HookKind| compiled.functions().contains(&k.name());
        let hooks: Vec<HookKind> = HookKind::ALL.iter().copied().filter(has).collect();
        if hooks.is_empty() {
            return Err(Fault::NoHook { file });
        }
        manifest.hooks = Vec::leak(hooks);
        Ok(Script { manifest, file, compiled, told: Mutex::default() })
    }

    fn this(&self, cx: &Cx<'_>, state: &State) -> Value {
        let settings = self.manifest.settings.iter().filter_map(|s| Some((s.name.into(), set(cx.setting(s.name)?))));
        this(cx.on, cx.volume, &settings.collect(), state)
    }

    /// `why` in the log, once.
    fn tell(&self, hook: HookKind, why: &str) {
        let why = short(why, 300);
        let mut told = self.told.lock().unwrap_or_else(PoisonError::into_inner);
        if told.len() < TOLD && told.insert(why.clone()) {
            tracing::warn!(target: SAYS, "rule {}: {} at {}: {why}", self.manifest.id, self.file, hook.name());
        }
    }
}

/// What a script knows beside the view.
fn this(on: bool, volume: Volume, settings: &Map<String, Value>, state: &State) -> Value {
    json!({
        "on": on,
        "game": volume.number(),
        "region": volume.region().pick("America", "Japan"),
        "settings": settings,
        "saved": state.saved::<Value>(),
        "run": state.run::<Value>(),
    })
}

fn set(v: Set) -> Value {
    match v {
        Set::Bool(on) => on.into(),
        Set::Int(n) => n.into(),
        Set::Word(w) => w.into(),
    }
}

impl Rule for Script {
    fn manifest(&self) -> &'static Manifest {
        self.manifest
    }

    /// A call that fails leaves its state as it was and asks for nothing.
    fn hook(&self, cx: &Cx<'_>, hook: &Hook, state: &mut State) -> Vec<Action> {
        let kind = hook.kind();
        let known = Arc::new(Known {
            volume: cx.volume,
            save: cx.save.clone(),
            party: cx.party.to_vec(),
            stands: cx.stands.to_vec(),
            people: cx.people.iter().filter(|p| p.rule == self.manifest.id).cloned().collect(),
            place: cx.place,
            entrance: cx.entrance,
            idol: cx.idol,
            scenery: Arc::clone(cx.scenery),
            limits: cx.limits.to_vec(),
            config: cx.config().clone(),
        });
        let done = view(hook)
            .map_err(|e| e.to_string())
            .and_then(|v| self.compiled.call(&kind.name(), v, self.this(cx, state), known));
        match done {
            Ok(done) => {
                state.set_saved(&done.saved);
                state.set_run(&done.run);
                done.actions
            }
            Err(why) => {
                self.tell(kind, &why);
                Vec::new()
            }
        }
    }
}

/// The first `most` letters of `s`, and a sign that there are more.
fn short(s: &str, most: usize) -> String {
    match s.char_indices().nth(most) {
        Some((end, _)) => format!("{} ...", &s[..end]),
        None => s.into(),
    }
}

/// How many lines scripts may print before the mods are read again, and how
/// long one may be.
const PRINTED: u32 = 2000;
pub(crate) const LINE: usize = 2000;

static LINES: AtomicU32 = AtomicU32::new(0);

/// A script's functions for a line in the log.
#[derive(Clone, Copy)]
pub(crate) enum Print {
    Print,
    Warn,
}

impl Print {
    pub(crate) fn line(self, rule: &str, said: &str) {
        match LINES.fetch_add(1, Ordering::Relaxed) {
            n if n < PRINTED => {
                let said = short(said, LINE);
                match self {
                    Print::Print => tracing::info!(target: SAYS, "rule {rule}: {said}"),
                    Print::Warn => tracing::warn!(target: SAYS, "rule {rule}: {said}"),
                }
            }
            PRINTED => {
                tracing::warn!(target: SAYS, "the scripts have printed {PRINTED} lines; no more are shown");
            }
            _ => {}
        }
    }
}

/// The scripts may print as many lines again.
pub(crate) fn print_afresh() {
    LINES.store(0, Ordering::Relaxed);
}
