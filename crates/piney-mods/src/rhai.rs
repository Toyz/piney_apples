//! Scripts in Rhai. Its functions see nothing outside them but `this` and,
//! by `global::NAME`, the constants the script begins with.

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};

use rhai::packages::{Package, StandardPackage};
use rhai::{
    AST, CallFnOptions, Dynamic, Engine, EvalAltResult, Module, ModuleResolver, NativeCallContext, Position, Scope,
    Shared,
};
use serde_json::Value;

use crate::actions::{self, FUNCTIONS, Noted};
use crate::files::Files;
use crate::questions::{Known, QUESTIONS};
use crate::room::{Room, TEXT, VALUES};
use crate::script::{Compiled, Done, Print, STEPS};

/// Rhai goes down into a list in a list by calling itself, and one may be as
/// deep as it may have elements (`VALUES`): more than the game's own stack
/// holds, and the end of the program. A script has a thread with this much, of
/// which only what is used is ever taken.
const STACK: usize = 64 << 20;

/// A script on a thread of its own: what the rest of the program has of it.
struct Script {
    functions: Vec<String>,
    /// Its calls and their answers, one at a time.
    line: Mutex<(Sender<Call>, Receiver<Answer>)>,
}

/// A hook's function by its name, the view, `this` and what it may ask about.
type Call = (String, Value, Value, Arc<Known>);

type Answer = Result<Done, String>;

/// The script's own side of it.
struct Running {
    engine: Engine,
    ast: AST,
    file: String,
    noted: Noted,
}

/// `this` is a call's only: nothing of a script runs before one.
pub(crate) fn compile(
    rule: &'static str,
    files: &Arc<Files>,
    file: &str,
    text: &str,
    _this: &Value,
) -> Result<Box<dyn Compiled>, String> {
    let ((calls, asked), (answer, answers)) = (channel::<Call>(), channel());
    let (tell, told) = channel();
    let (files, file, text) = (files.clone(), file.to_string(), text.to_string());
    let run = move || match Running::new(rule, &files, file, &text) {
        Ok((script, functions)) => {
            let _ = tell.send(Ok(functions));
            while let Ok((name, view, this, known)) = asked.recv() {
                if answer.send(script.call(&name, &view, &this, known)).is_err() {
                    break;
                }
            }
        }
        Err(why) => _ = tell.send(Err(why)),
    };
    std::thread::Builder::new().name(format!("rule {rule}")).stack_size(STACK).spawn(run).map_err(|e| e.to_string())?;
    let functions = told.recv().map_err(|_| FAILED)??;
    Ok(Box::new(Script { functions, line: Mutex::new((calls, answers)) }))
}

/// The thread is gone: a fault of Rhai's own.
const FAILED: &str = "Rhai itself failed, and the rule is off until the next start";

impl Compiled for Script {
    fn functions(&self) -> &[String] {
        &self.functions
    }

    fn call(&self, name: &str, view: Value, this: Value, known: Arc<Known>) -> Answer {
        let line = self.line.lock().unwrap_or_else(PoisonError::into_inner);
        line.0.send((name.into(), view, this, known)).map_err(|_| FAILED)?;
        line.1.recv().map_err(|_| FAILED)?
    }
}

fn engine(rule: &'static str, files: &Arc<Files>, noted: &Noted) -> Engine {
    let mut e = Engine::new_raw();
    StandardPackage::new().register_into_engine(&mut e);
    e.set_module_resolver(Modules { root: files.clone(), made: RefCell::default() });
    e.disable_symbol("eval");
    e.set_strict_variables(true);
    e.set_fail_on_invalid_map_property(true);
    e.set_max_operations(u64::from(STEPS));
    e.set_max_call_levels(32);
    e.set_max_expr_depths(128, 64);
    e.set_max_variables(256);
    e.set_max_array_size(VALUES);
    e.set_max_map_size(VALUES);
    e.set_max_string_size(TEXT);
    e.on_print(move |said| Print::Print.line(rule, said));
    e.on_debug(move |said, _, _| Print::Print.line(rule, said));
    e.register_fn("warn", move |said: Dynamic| Print::Warn.line(rule, &said.to_string()));
    // The standard `sleep` holds the game up and is one step: here it is a
    // fault. A function given to the engine goes before a package's.
    e.register_fn("sleep", |_: i64| no_wait());
    e.register_fn("sleep", |_: f64| no_wait());
    e.register_fn("coord", |bits: i64| f64::from(f32::from_bits(bits as u32)));
    let root = files.clone();
    e.register_fn("read", move |cx: NativeCallContext<'_>, name: &str| -> Result<Dynamic, Box<EvalAltResult>> {
        let from = root.whose(cx.call_source().unwrap_or_default());
        rhai::serde::to_dynamic(from.data(&root, name)?.1)
    });
    for f in &FUNCTIONS {
        let noted = noted.clone();
        with(&mut e, f.name, f.takes, move |given| {
            let plain = given.iter().map(|v| plain(v, 0, &mut noted.held().room)).collect::<Result<_, _>>()?;
            f.call(&noted, plain)
        });
    }
    for q in &QUESTIONS {
        let noted = noted.clone();
        with(&mut e, q.name, q.takes, move |given| {
            let plain = given.iter().map(|v| plain(v, 0, &mut noted.held().room)).collect::<Result<_, _>>()?;
            let known = noted.held().known.clone();
            rhai::serde::to_dynamic(q.ask(known.as_deref(), plain)?).map_err(|e| e.to_string())
        });
    }
    e
}

/// The other scripts a script imports, by their places in the mod's folder.
struct Modules {
    root: Arc<Files>,
    /// Each once made: its functions, and constants that stay as they are.
    /// None while it is being made.
    made: RefCell<HashMap<String, Option<Shared<Module>>>>,
}

impl ModuleResolver for Modules {
    fn resolve(
        &self,
        engine: &Engine,
        source: Option<&str>,
        path: &str,
        _at: Position,
    ) -> Result<Shared<Module>, Box<EvalAltResult>> {
        let from = self.root.whose(source.unwrap_or_default());
        let found = from.find(&self.root, path, &["rhai"])?;
        let had = self.made.borrow().get(&found.name).cloned();
        match had {
            Some(Some(made)) => return Ok(made),
            Some(None) => return Err(format!("{} imports itself", found.name).into()),
            None => _ = self.made.borrow_mut().insert(found.name.clone(), None),
        }
        let made = || {
            let mut ast = engine.compile(found.text()).map_err(|e| format!("{}: {e}", found.name))?;
            ast.set_source(found.name.as_str());
            Module::eval_ast_as_new(Scope::new(), &ast, engine)
        };
        let made = made().map(Shared::new);
        let mut all = self.made.borrow_mut();
        match &made {
            Ok(m) => _ = all.insert(found.name, Some(m.clone())),
            Err(_) => _ = all.remove(&found.name),
        }
        made
    }
}

/// Function `name` of `takes` values given to the engine, which goes by how
/// many a function takes.
fn with<T: Clone + 'static>(
    e: &mut Engine,
    name: &'static str,
    takes: usize,
    call: impl Fn(&[Dynamic]) -> Result<T, String> + 'static,
) {
    type Made<T> = Result<T, Box<EvalAltResult>>;
    const { assert!(actions::VALUES == 4) };
    let call = move |given: &[Dynamic]| -> Made<T> { Ok(call(given)?) };
    match takes {
        0 => e.register_fn(name, move || call(&[])),
        1 => e.register_fn(name, move |a: Dynamic| call(&[a])),
        2 => e.register_fn(name, move |a: Dynamic, b: Dynamic| call(&[a, b])),
        3 => e.register_fn(name, move |a: Dynamic, b: Dynamic, c: Dynamic| call(&[a, b, c])),
        _ => e.register_fn(name, move |a: Dynamic, b: Dynamic, c: Dynamic, d: Dynamic| call(&[a, b, c, d])),
    };
}

fn no_wait() -> Result<(), Box<EvalAltResult>> {
    Err("a script cannot wait".into())
}

/// A Rhai value as a plain one.
fn plain(v: &Dynamic, deep: usize, room: &mut Room) -> Result<Value, String> {
    room.value(deep)?;
    if let Ok(all) = v.as_array_ref() {
        return all.iter().map(|v| plain(v, deep + 1, room)).collect();
    }
    if let Ok(all) = v.as_map_ref() {
        return all.iter().map(|(k, v)| Ok((room.text(k)?, plain(v, deep + 1, room)?))).collect();
    }
    if let Ok(s) = v.as_immutable_string_ref() {
        return room.text(&s).map(Value::String);
    }
    match (v.as_unit(), v.as_bool(), v.as_int(), v.as_float(), v.as_char()) {
        (Ok(()), ..) => Ok(Value::Null),
        (_, Ok(b), ..) => Ok(b.into()),
        (_, _, Ok(n), ..) => Ok(n.into()),
        (_, _, _, Ok(n), _) => {
            serde_json::Number::from_f64(n).map(Value::Number).ok_or_else(|| format!("{n} is no number to keep"))
        }
        (.., Ok(c)) => Ok(c.to_string().into()),
        _ => Err(format!("a {} cannot be kept or handed over", v.type_name())),
    }
}

impl Running {
    /// The script read, and the names of its functions.
    fn new(rule: &'static str, files: &Arc<Files>, file: String, text: &str) -> Result<(Running, Vec<String>), String> {
        let noted = Noted::default();
        let engine = engine(rule, files, &noted);
        let mut ast = engine.compile(text).map_err(|e| format!("{file}: {e}"))?;
        ast.set_source(file.as_str());
        let mut functions = Vec::new();
        for f in ast.iter_functions() {
            let hook = piney_rules::HookKind::ALL.iter().any(|k| k.name() == f.name);
            if hook && f.params.len() != 1 {
                return Err(format!("{file}: fn {} takes one value, what happened", f.name));
            }
            functions.push(f.name.to_string());
        }
        Ok((Running { engine, ast, file, noted }, functions))
    }

    fn call(&self, name: &str, view: &Value, this: &Value, known: Arc<Known>) -> Answer {
        self.noted.begin(known);
        let dynamic = |v: &Value| rhai::serde::to_dynamic(v).map_err(|e| e.to_string());
        let mut own = dynamic(this)?;
        let options = CallFnOptions::new().bind_this_ptr(&mut own);
        let view = dynamic(view)?;
        // What it answers is not looked at: a last line without its `;` is
        // no fault.
        let _answer = self
            .engine
            .call_fn_with_options::<Dynamic>(options, &mut Scope::new(), &self.ast, name, (view,))
            .map_err(|e| format!("{}: {}", self.file, one_line(&e)))?;
        let own = own.as_map_ref().map_err(|t| format!("this is {t} now, not a table"))?;
        let kept = |key: &str| {
            let v = own.get(key).map_or(Ok(Value::Null), |v| plain(v, 0, &mut self.noted.held().room));
            v.map_err(|e| format!("this.{key}: {e}"))
        };
        Ok(Done { saved: kept("saved")?, run: kept("run")?, actions: self.noted.take() })
    }
}

fn one_line(e: &EvalAltResult) -> String {
    e.to_string().lines().next().unwrap_or_default().to_string()
}
