//! Scripts in Lua: Luau, which can stop a script at every loop and call and
//! whose tables keep one order from run to run. A rule has an interpreter of
//! its own; each call runs the script anew in an empty environment over the
//! read-only libraries, so what it sets is gone afterwards. So does each
//! module it requires, once a call.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use mlua::chunk::{ChunkMode, Compiler};
use mlua::{Function, Lua, LuaOptions, StdLib, Table, VmState};
use serde_json::{Map, Value};

use crate::actions::{FUNCTIONS, Noted};
use crate::files::Files;
use crate::questions::QUESTIONS;
use crate::room::Room;
use crate::script::{Call, Compiled, Done, LINE, Print, STEPS};

/// The most memory a rule's interpreter may hold.
const MEMORY: usize = 16 << 20;

/// What of the libraries is taken out, beside Lua's own chance
/// (`math.random`), which a replay would not repeat as it does the port's
/// `random`: ways round the fresh environment, and what reads or runs other
/// code.
const TAKEN_OUT: [&str; 9] =
    ["_G", "getfenv", "setfenv", "loadstring", "load", "require", "collectgarbage", "gcinfo", "newproxy"];

struct Script {
    lua: Lua,
    /// The script itself, which defines its functions.
    chunk: Function,
    /// The mod's files, to look in first.
    files: Arc<Files>,
    functions: Vec<String>,
    noted: Noted,
    steps: Arc<AtomicU32>,
    /// One call at a time.
    turn: Mutex<()>,
}

/// What an interpreter keeps of the modules and data its script has asked for.
struct Modules {
    /// The mod the rule is of.
    root: Arc<Files>,
    /// What an environment falls back on: the libraries.
    libraries: Table,
    /// Each module, compiled at the first call that wants it.
    chunks: HashMap<String, Function>,
    /// Each file of data, read-only: the same table for every call.
    data: HashMap<String, mlua::Value>,
    /// What each module gave in the call under way; None while it runs.
    given: HashMap<String, Option<mlua::Value>>,
    /// The call's `this`.
    this: mlua::Value,
}

/// The endings `require` tries.
const LUA: [&str; 2] = ["lua", "luau"];

pub(crate) fn compile(
    rule: &'static str,
    files: &Arc<Files>,
    file: &str,
    text: &str,
    this: &Value,
) -> Result<Box<dyn Compiled>, String> {
    let noted = Noted::default();
    let made = || -> mlua::Result<Script> {
        let lua = Lua::new_with(
            StdLib::TABLE | StdLib::STRING | StdLib::UTF8 | StdLib::BIT | StdLib::MATH,
            LuaOptions::new(),
        )?;
        lua.set_memory_limit(MEMORY)?;
        let steps = Arc::new(AtomicU32::new(0));
        let taken = Arc::clone(&steps);
        lua.set_interrupt(move |_| {
            if taken.fetch_add(1, Ordering::Relaxed) < STEPS {
                Ok(VmState::Continue)
            } else {
                Err(mlua::Error::runtime("stopped: it does too much, or never ends"))
            }
        });
        open(&lua, rule, &noted)?;
        lua.sandbox(true)?;
        let chunk = chunk(&lua, file, text)?;
        let libraries = lua.create_table()?;
        libraries.raw_set("__index", lua.globals())?;
        libraries.raw_set("__metatable", false)?;
        libraries.set_readonly(true);
        lua.set_app_data(Modules {
            root: files.clone(),
            libraries,
            chunks: HashMap::new(),
            data: HashMap::new(),
            given: HashMap::new(),
            this: mlua::Value::Nil,
        });
        let mut script = Script {
            lua,
            chunk,
            files: files.clone(),
            functions: Vec::new(),
            noted: noted.clone(),
            steps,
            turn: Mutex::default(),
        };
        // Run once, as in a new game, for the functions it has.
        let env = script.run(this)?;
        for pair in env.pairs::<String, mlua::Value>() {
            if let Ok((name, mlua::Value::Function(_))) = pair {
                script.functions.push(name);
            }
        }
        Ok(script)
    };
    let script = made().map_err(|e| said(&e))?;
    script.noted.take();
    Ok(Box::new(script))
}

/// The code `text` of the file `name`, a function of its own.
fn chunk(lua: &Lua, name: &str, text: &str) -> mlua::Result<Function> {
    let code = Compiler::new().compile(text).map_err(|e| match e {
        mlua::Error::SyntaxError { message, .. } => {
            mlua::Error::runtime(format!("{name}:{}", message.trim_start_matches(':')))
        }
        e => e,
    })?;
    lua.load(code).set_mode(ChunkMode::Binary).set_name(format!("={name}")).into_function()
}

/// An environment with nothing set in it but `this` and the ways to `files`,
/// the files of the mod whose script it is for.
fn environment(lua: &Lua, files: &Arc<Files>, this: mlua::Value) -> mlua::Result<Table> {
    let env = lua.create_table()?;
    env.set_metatable(Some(modules(lua).libraries.clone()))?;
    env.raw_set("this", this)?;
    let of = files.clone();
    env.raw_set("require", lua.create_function(move |lua, name: String| require(lua, &of, &name))?)?;
    let of = files.clone();
    env.raw_set("read", lua.create_function(move |lua, name: String| read(lua, &of, &name))?)?;
    Ok(env)
}

fn modules(lua: &Lua) -> mlua::AppDataRefMut<'_, Modules> {
    lua.app_data_mut::<Modules>().expect("set as the interpreter is made")
}

/// What the module `name` of `files` gives back, run once a call.
fn require(lua: &Lua, files: &Arc<Files>, name: &str) -> mlua::Result<mlua::Value> {
    let root = modules(lua).root.clone();
    let found = files.find(&root, name, &LUA).map_err(mlua::Error::runtime)?;
    let had = modules(lua).given.insert(found.name.clone(), None);
    match had {
        Some(Some(given)) => {
            modules(lua).given.insert(found.name, Some(given.clone()));
            return Ok(given);
        }
        Some(None) => return Err(mlua::Error::runtime(format!("{} requires itself", found.name))),
        None => {}
    }
    let known = modules(lua).chunks.get(&found.name).cloned();
    let code = match known {
        Some(code) => code,
        None => {
            let code = chunk(lua, &found.name, found.text())?;
            modules(lua).chunks.insert(found.name.clone(), code.clone());
            code
        }
    };
    let this = modules(lua).this.clone();
    code.set_environment(environment(lua, found.of, this)?)?;
    let given = code.call::<mlua::Value>(())?;
    if given.is_nil() {
        return Err(mlua::Error::runtime(format!("{} gives nothing back: a module ends with return", found.name)));
    }
    modules(lua).given.insert(found.name, Some(given.clone()));
    Ok(given)
}

/// What the file of data `name` says, not to be changed: it is there for the
/// calls to come too.
fn read(lua: &Lua, files: &Arc<Files>, name: &str) -> mlua::Result<mlua::Value> {
    let root = modules(lua).root.clone();
    let (name, data) = files.data(&root, name).map_err(mlua::Error::runtime)?;
    if let Some(had) = modules(lua).data.get(&name) {
        return Ok(had.clone());
    }
    let made = plain(lua, data)?;
    freeze(&made)?;
    modules(lua).data.insert(name, made.clone());
    Ok(made)
}

fn freeze(v: &mlua::Value) -> mlua::Result<()> {
    let mlua::Value::Table(t) = v else { return Ok(()) };
    for pair in t.pairs::<mlua::Value, mlua::Value>() {
        freeze(&pair?.1)?;
    }
    t.set_readonly(true);
    Ok(())
}

/// The script's own functions, `print` and `warn` put beside the libraries, and what
/// it may not have taken out.
fn open(lua: &Lua, rule: &'static str, noted: &Noted) -> mlua::Result<()> {
    let globals = lua.globals();
    for name in TAKEN_OUT {
        globals.raw_set(name, mlua::Value::Nil)?;
    }
    let math: Table = globals.get("math")?;
    math.raw_set("random", mlua::Value::Nil)?;
    math.raw_set("randomseed", mlua::Value::Nil)?;
    for f in &FUNCTIONS {
        let noted = noted.clone();
        let call = lua.create_function(move |_, given: mlua::Variadic<mlua::Value>| {
            let mut plain = taken(f.name, f.takes, &given, &noted)?;
            // Lua counts a list from 1.
            if let (true, Some(place)) = (f.place, plain.first().and_then(|v| v.as_u64())) {
                plain[0] = place.checked_sub(1).ok_or_else(|| mlua::Error::runtime("a list begins at 1"))?.into();
            }
            f.call(&noted, plain).map_err(mlua::Error::runtime)
        })?;
        globals.raw_set(f.name, call)?;
    }
    for q in &QUESTIONS {
        let noted = noted.clone();
        let ask = lua.create_function(move |lua, given: mlua::Variadic<mlua::Value>| {
            let given = taken(q.name, q.takes, &given, &noted)?;
            plain(lua, &q.ask(&noted, given).map_err(mlua::Error::runtime)?)
        })?;
        globals.raw_set(q.name, ask)?;
    }
    globals.raw_set("coord", lua.create_function(|_, bits: u32| Ok(f32::from_bits(bits)))?)?;
    for (name, print) in [("print", Print::Print), ("warn", Print::Warn)] {
        let call = lua.create_function(move |_, given: mlua::Variadic<mlua::Value>| {
            let mut said = String::new();
            for (i, v) in given.iter().enumerate() {
                said.push_str(if i == 0 { "" } else { " " });
                match v {
                    mlua::Value::String(s) => said.push_str(&s.to_string_lossy()),
                    v => written(v, 0, &mut said)?,
                }
            }
            print.line(rule, &said);
            Ok(())
        })?;
        globals.raw_set(name, call)?;
    }
    Ok(())
}

/// How deep in tables a line goes.
const SHOWN: usize = 8;

/// `v` as a script would write it at the end of `out`, a table with what is in
/// it: its list first, then its names in order. It ends where a line does.
pub(crate) fn written(v: &mlua::Value, deep: usize, out: &mut String) -> mlua::Result<()> {
    let t = match v {
        mlua::Value::Table(t) => t,
        mlua::Value::String(s) => {
            out.push_str(&format!("{:?}", s.to_string_lossy()));
            return Ok(());
        }
        v => {
            out.push_str(&v.to_string()?);
            return Ok(());
        }
    };
    // One that says itself how it is written.
    if t.metatable().is_some_and(|m| m.contains_key("__tostring").unwrap_or(false)) {
        out.push_str(&v.to_string()?);
        return Ok(());
    }
    if deep == SHOWN {
        out.push_str("{ ... }");
        return Ok(());
    }
    let list = t.raw_len();
    let mut all: Vec<(String, mlua::Value)> = Vec::new();
    for i in 1..=list.min(LINE) {
        all.push((String::new(), t.raw_get(i)?));
    }
    let mut names = Vec::new();
    for pair in t.pairs::<mlua::Value, mlua::Value>() {
        let (key, v) = pair?;
        if place(&key).is_some_and(|n| (1..=list).contains(&n)) {
            continue;
        }
        let name = match &key {
            mlua::Value::String(s) => format!("{} = ", s.to_string_lossy()),
            key => format!("[{}] = ", key.to_string()?),
        };
        names.push((name, v));
    }
    names.sort_by(|a, b| a.0.cmp(&b.0));
    all.append(&mut names);
    let start = out.len();
    for (name, v) in all {
        if out.len() > LINE {
            break;
        }
        out.push_str(if out.len() == start { "{ " } else { ", " });
        out.push_str(&name);
        written(&v, deep + 1, out)?;
    }
    out.push_str(if out.len() == start { "{}" } else { " }" });
    Ok(())
}

/// What the script `given` a function that takes so many, as plain values.
fn taken(name: &str, takes: usize, given: &[mlua::Value], noted: &Noted) -> mlua::Result<Vec<Value>> {
    if given.len() != takes {
        return Err(mlua::Error::runtime(format!("{name} takes {takes}, not {}", given.len())));
    }
    given.iter().map(|v| value(v, 0, &mut noted.held().room).map_err(mlua::Error::runtime)).collect()
}

impl Script {
    /// The script run in an environment of its own with `this` in it, which
    /// it leaves its functions in.
    fn run(&self, this: &Value) -> mlua::Result<Table> {
        self.steps.store(0, Ordering::Relaxed);
        let this = plain(&self.lua, this)?;
        {
            let mut modules = modules(&self.lua);
            modules.given.clear();
            modules.this = this.clone();
        }
        let env = environment(&self.lua, &self.files, this)?;
        self.chunk.set_environment(env.clone())?;
        self.chunk.call::<()>(())?;
        Ok(env)
    }
}

impl Compiled for Script {
    fn functions(&self) -> &[String] {
        &self.functions
    }

    fn call(&self, Call { name, given, this, known, answers }: Call) -> Result<Done, String> {
        let _turn = self.turn.lock().unwrap_or_else(PoisonError::into_inner);
        self.noted.begin(known);
        let called = || -> mlua::Result<(Table, mlua::Value)> {
            let env = self.run(&this)?;
            // Held here: the script may give its `this` another table.
            let own: Table = env.raw_get("this")?;
            let answer = env.raw_get::<Function>(name)?.call(plain(&self.lua, &given)?)?;
            Ok((own, answer))
        };
        let (own, answer) = called().map_err(|e| said(&e))?;
        let kept = |key: &str| {
            let v = own.raw_get::<mlua::Value>(key).map_err(|e| said(&e))?;
            value(&v, 0, &mut self.noted.held().room).map_err(|e| format!("this.{key}: {e}"))
        };
        let (saved, run) = (kept("saved")?, kept("run")?);
        let answer = if answers {
            value(&answer, 0, &mut self.noted.held().room).map_err(|e| format!("its answer: {e}"))?
        } else {
            Value::Null
        };
        Ok(Done { saved, run, answer, actions: self.noted.take() })
    }
}

/// An error's first line: the file, the line in it and what is wrong.
fn said(e: &mlua::Error) -> String {
    let words = match e {
        mlua::Error::CallbackError { cause, traceback } => {
            // Where the script called it: the traceback's first line in it,
            // `s.lua:3: in function 'arrived'`.
            let at = traceback.lines().map(str::trim).find(|l| l.contains(".lua")).unwrap_or_default();
            format!("{}: {}", at.split(": ").next().unwrap_or_default(), said(cause))
        }
        mlua::Error::RuntimeError(s) | mlua::Error::MemoryError(s) => s.clone(),
        e => e.to_string(),
    };
    words.lines().next().unwrap_or_default().to_string()
}

/// A plain value as Lua has it; nothing is nil.
fn plain(lua: &Lua, v: &Value) -> mlua::Result<mlua::Value> {
    Ok(match v {
        Value::Null => mlua::Value::Nil,
        Value::Bool(b) => mlua::Value::Boolean(*b),
        Value::Number(n) => mlua::Value::Number(n.as_f64().unwrap_or(0.0)),
        Value::String(s) => mlua::Value::String(lua.create_string(s)?),
        Value::Array(all) => {
            let t = lua.create_table_with_capacity(all.len(), 0)?;
            for (i, v) in all.iter().enumerate() {
                t.raw_set(i + 1, plain(lua, v)?)?;
            }
            mlua::Value::Table(t)
        }
        Value::Object(all) => {
            let t = lua.create_table_with_capacity(0, all.len())?;
            for (k, v) in all {
                t.raw_set(k.as_str(), plain(lua, v)?)?;
            }
            mlua::Value::Table(t)
        }
    })
}

/// A Lua value as a plain one. A table is a list when its keys are 1, 2, 3
/// ..., else its keys are all words.
fn value(v: &mlua::Value, deep: usize, room: &mut Room) -> Result<Value, String> {
    room.value(deep)?;
    Ok(match v {
        mlua::Value::Nil => Value::Null,
        mlua::Value::Boolean(b) => (*b).into(),
        mlua::Value::Integer(n) => (*n).into(),
        mlua::Value::Number(n) => number(*n)?,
        mlua::Value::String(s) => room.text(&s.to_str().map_err(|_| "text that is not UTF-8")?)?.into(),
        mlua::Value::Table(t) => table(t, deep, room)?,
        other => return Err(format!("a {} cannot be kept or handed over", other.type_name())),
    })
}

/// A whole number, as nearly all are, or a fraction.
fn number(n: f64) -> Result<Value, String> {
    const WHOLE: f64 = 9_007_199_254_740_992.0;
    if n.fract() == 0.0 && n.abs() <= WHOLE {
        return Ok((n as i64).into());
    }
    serde_json::Number::from_f64(n).map(Value::Number).ok_or_else(|| format!("{n} is no number to keep"))
}

/// Which place of a list a table's key is.
fn place(key: &mlua::Value) -> Option<usize> {
    match key {
        mlua::Value::Integer(n) => usize::try_from(*n).ok(),
        mlua::Value::Number(n) if n.fract() == 0.0 && *n >= 1.0 => Some(*n as usize),
        _ => None,
    }
}

fn table(t: &Table, deep: usize, room: &mut Room) -> Result<Value, String> {
    let count = t.raw_len();
    let (mut list, mut fields) = (vec![Value::Null; count], Map::new());
    for pair in t.pairs::<mlua::Value, mlua::Value>() {
        let (k, v) = pair.map_err(|e| said(&e))?;
        let v = value(&v, deep + 1, room)?;
        match (&k, place(&k)) {
            (_, Some(n)) if (1..=count).contains(&n) => list[n - 1] = v,
            (mlua::Value::String(s), _) => {
                let key = room.text(&s.to_str().map_err(|_| "a key that is not UTF-8")?)?;
                fields.insert(key, v);
            }
            _ => return Err("a table's keys are 1, 2, 3 ... or words (tostring makes a number one)".into()),
        }
    }
    match (count, fields.is_empty()) {
        (0, false) => Ok(Value::Object(fields)),
        (_, true) => Ok(Value::Array(list)),
        _ => Err("a table is a list or has words for keys, not both".into()),
    }
}
