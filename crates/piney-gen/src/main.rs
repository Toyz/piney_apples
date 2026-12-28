//! The table generator: each group of the manifest read out of the four discs'
//! executables (and their overlays) and written as a typed Rust module under
//! `crates/piney-data/src/tables` (`plans/volumes.md`, "The generator").
//! Commands: `gen [--group G] [--check]` writes or checks the tables of the
//! discs that are there, `show
//! GROUP [--volume V] [--full]` prints a group, `carry [--volume V] [--check]` makes a
//! later volume's carry, `syms [--volume V] [--check]` carries the symbols,
//! `places --volume V [--check]` finds a Japanese volume's tables.
#![forbid(unsafe_code)]

use std::path::Path;
use std::process::ExitCode;

use piney_data::tables::made::MADE;
use piney_data::{pack, store};
use piney_gen::context::Gen;
use piney_gen::manifest::Group;
use piney_gen::volume::{self, Region, Volume};
use piney_gen::{carry, dwarf, japan, render, syms};

const USAGE: &str = "usage: piney-gen gen [--group G] [--check] | show GROUP [--volume INF|MUT|OUT|QUA|INFJ|MUTJ|OUTJ|QUAJ] [--full] | carry [--volume MUT|OUT|QUA] [--check] | syms [--volume MUT|OUT|QUA|QUAJ] [--check] | places --volume INFJ|MUTJ|OUTJ|QUAJ [--check]";

/// The command; a fault in the discs or the manifest is said, and the run
/// ends with status 2.
fn main() -> ExitCode {
    run(&Gen::new()).unwrap_or_else(|e| {
        eprintln!("piney-gen: {e}");
        ExitCode::from(2)
    })
}

/// A built group's file written, or (with `check`) compared: whether it
/// was current.
fn write_bytes_or_check(bytes: &[u8], file: &std::path::Path, check: bool) -> Result<bool, String> {
    let same = std::fs::read(file).ok().as_deref() == Some(bytes);
    if check {
        if !same {
            eprintln!("{} is out of date", file.display());
        }
        return Ok(same);
    }
    if !same {
        if let Some(dir) = file.parent() {
            std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        }
        std::fs::write(file, bytes).map_err(|e| format!("{}: {e}", file.display()))?;
    }
    Ok(true)
}

fn formatted(text: Result<String, String>) -> Result<String, String> {
    text.and_then(|t| render::rustfmt(&t))
}

/// `gen`: each group's types into the repository and its values into the
/// tools' copy, of the volumes whose discs are there; with `check` only
/// compared. Whether all was current. The types are of all eight discs
/// together, so without one of them they stay as they are.
fn tables(cx: &Gen, groups: &[Group], only: Option<&str>, check: bool) -> Result<bool, String> {
    let here: Vec<Volume> = volume::READ.into_iter().filter(|&v| volume::is_there(v)).collect();
    if here.is_empty() {
        return Err(format!("no disc to read: {} is not there", volume::elf_path(Volume::Inf).display()));
    }
    let every = here.len() == volume::READ.len();
    if !every {
        let named: Vec<&str> = here.iter().map(|v| v.name()).collect();
        eprintln!("the discs in work/ are {}: their tables are made, the types stay as they are", named.join(", "));
    }
    // One group made again among others of another version would be told
    // from them by nothing.
    if only.is_some() && !check {
        for &v in &here {
            store::work_is_current(&volume::work_tables(v), v).map_err(|e| e.to_string())?;
        }
    }
    let out = volume::root().join("crates/piney-data/src/tables");
    let mut current = true;
    let mut put = |text: String, file: &Path| -> Result<(), String> {
        current &= render::write_or_check(&text, file, check)?;
        Ok(())
    };
    let mut data_current = true;
    let mut keep = |bytes: &[u8], file: &Path| -> Result<(), String> {
        data_current &= write_bytes_or_check(bytes, file, check)?;
        Ok(())
    };
    // Every group read before a file is written: one run names each fault.
    let wanted = || groups.iter().filter(|g| only.is_none_or(|o| o == g.name));
    let faults: Vec<String> = wanted().flat_map(|g| here.iter().map(|&v| cx.extract(g, v).err())).flatten().collect();
    if !faults.is_empty() {
        return Err(faults.join("\n"));
    }
    for g in wanted() {
        if every {
            put(formatted(render::render(cx, g))?, &out.join(format!("{}.rs", g.name)))?;
        }
        // The group's values: the tools' and checks' copy.
        for &v in &here {
            let bytes = piney_gen::data::group_bytes(cx, g, v)?;
            keep(&bytes, &volume::work_tables(v).join(format!("{}.bin", g.name)))?;
        }
    }
    // The placement groups' values (piney-data's own types).
    for g in piney_gen::placement::GROUPS.iter().filter(|g| only.is_none_or(|o| o == g.name)) {
        for &v in &here {
            let made = (g.make)(cx, v).map_err(|e| format!("{} ({}): {e}", g.name, v.tag()))?;
            let Some(bytes) = made else { continue };
            keep(&bytes, &volume::work_tables(v).join(format!("{}.bin", g.name)))?;
        }
    }
    if every && only.is_none() {
        put(formatted(Ok(render::mod_rs(groups)))?, &out.join("mod.rs"))?;
        put(formatted(render::types_rs(cx, groups))?, &out.join("types.rs"))?;
        // Every group rendered: the characters they use are all known.
        put(formatted(render::sjis_rs(cx))?, &out.join("sjis.rs"))?;
        // The game's classes, beside the tables.
        let src = volume::root().join("crates/piney-data/src");
        put(formatted(piney_gen::classes::render(cx))?, &src.join("classes.rs"))?;
        put(formatted(piney_gen::names::render(cx))?, &src.join("names.rs"))?;
    }
    // What each volume's tables are told by, in the program and beside them.
    let mut made = MADE;
    for &v in &here {
        let dir = volume::work_tables(v);
        let file = |name: &str| std::fs::read(dir.join(format!("{name}.bin"))).ok();
        made[v] = store::digest(file).ok_or_else(|| format!("{}: not every table is there", dir.display()))?;
        if made[v] != MADE[v] {
            eprintln!("{v}'s tables are others than this version's: data made before is made again");
        }
        keep(format!("{}\n", pack::version_text(made[v])).as_bytes(), &store::work_version(&dir))?;
    }
    put(formatted(Ok(render::made_rs(&made)))?, &out.join("made.rs"))?;
    Ok(current && data_current)
}

fn run(cx: &Gen) -> Result<ExitCode, String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let groups = cx.groups()?;
    match args.first().map(String::as_str) {
        Some("show") => {
            let name = args.get(1).ok_or(USAGE)?;
            let (mut v, mut width) = (Volume::Inf, 200);
            let mut rest = args[2..].iter();
            while let Some(a) = rest.next() {
                match a.as_str() {
                    "--volume" => v = rest.next().and_then(|t| Volume::from_tag(t)).ok_or(USAGE)?,
                    "--full" => width = usize::MAX,
                    _ => return Err(USAGE.into()),
                }
            }
            let g = groups.iter().find(|g| g.name == name).ok_or_else(|| format!("no group {name}"))?;
            for (e, v) in g.entries.iter().zip(cx.extract(g, v)?.iter()) {
                let line = format!("{}: {v:?}", e.name);
                println!("{}", line.chars().take(width).collect::<String>());
            }
            Ok(ExitCode::SUCCESS)
        }
        Some("gen") => {
            let (mut only, mut check) = (None, false);
            let mut rest = args[1..].iter();
            while let Some(a) = rest.next() {
                match a.as_str() {
                    "--group" => only = Some(rest.next().ok_or(USAGE)?.clone()),
                    "--check" => check = true,
                    _ => return Err(USAGE.into()),
                }
            }
            Ok(if tables(cx, &groups, only.as_deref(), check)? { ExitCode::SUCCESS } else { ExitCode::FAILURE })
        }
        Some("global") => {
            // Infection's DWARF: each global's type, and its struct's members.
            let dw = cx.dwarf()?;
            for name in &args[1..] {
                if dw.global_named(name).is_empty()
                    && let Some((ms, size)) = dw.members(name)
                {
                    println!("{name} (0x{size:x} bytes)");
                    for (off, m, ty) in ms {
                        println!("    +0x{off:02x} {m}: {ty}");
                    }
                }
                for (addr, t) in dw.global_named(name) {
                    println!("{name} 0x{addr:08x}: {}", dw.describe(&t));
                    let mut inner = &t;
                    while let dwarf::Ty::Array(_, x) | dwarf::Ty::Ptr(x) | dwarf::Ty::Cv(x) = inner {
                        inner = x;
                    }
                    if let dwarf::Ty::Named(i) = inner
                        && let Some(n) = dw.die(*i).name()
                        && let Some((ms, size)) = dw.members(n)
                    {
                        println!("  {n} (0x{size:x} bytes)");
                        for (off, m, ty) in ms {
                            println!("    +0x{off:02x} {m}: {ty}");
                        }
                    }
                }
            }
            Ok(ExitCode::SUCCESS)
        }
        Some("places") => {
            let (v, check) = match &args[1..] {
                [f, t] if f == "--volume" => (Volume::from_tag(t), false),
                [f, t, c] if f == "--volume" && c == "--check" => (Volume::from_tag(t), true),
                _ => (None, false),
            };
            let v = v.filter(|v| v.region() == Region::Japan).ok_or(USAGE)?;
            let current = write_bytes_or_check(japan::list(cx, v)?.as_bytes(), &japan::path(v), check)?;
            Ok(if current { ExitCode::SUCCESS } else { ExitCode::FAILURE })
        }
        Some(cmd @ ("carry" | "syms")) => {
            let (mut only, mut check) = (None, false);
            let mut rest = args[1..].iter();
            while let Some(a) = rest.next() {
                match a.as_str() {
                    "--volume" => only = Some(rest.next().and_then(|t| Volume::from_tag(t)).ok_or(USAGE)?),
                    "--check" => check = true,
                    _ => return Err(USAGE.into()),
                }
            }
            let mut current = true;
            let stripped = volume::READ.into_iter().filter(|&v| !volume::named(v));
            for v in stripped.filter(|&v| only.is_none_or(|o| o == v)) {
                let written = if cmd == "carry" { carry::write(cx, v, check) } else { syms::write(cx, v, check) };
                current &= written?;
            }
            Ok(if current { ExitCode::SUCCESS } else { ExitCode::FAILURE })
        }
        _ => Err(USAGE.into()),
    }
}
