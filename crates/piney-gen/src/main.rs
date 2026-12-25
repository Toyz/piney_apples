//! The table generator: each group of the manifest read out of the four discs'
//! executables (and their overlays) and written as a typed Rust module under
//! `crates/piney-data/src/tables` (`plans/volumes.md`, "The generator").
//! Commands: `gen [--group G] [--check]` writes or checks the tables, `show
//! GROUP [--volume V] [--full]` prints a group, `carry [--volume V] [--check]` makes a
//! later volume's carry, `syms [--volume V] [--check]` carries the symbols,
//! `places --volume V [--check]` finds a Japanese volume's tables.
#![forbid(unsafe_code)]

use std::process::ExitCode;

use piney_gen::context::Gen;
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
            let out = volume::root().join("crates/piney-data/src/tables");
            let mut current = true;
            let mut data_current = true;
            let mut put = |text: String, file: &str| -> Result<(), String> {
                current &= render::write_or_check(&text, &out.join(file), check)?;
                Ok(())
            };
            // Every group read before a file is written: one run names each
            // fault.
            let wanted = || groups.iter().filter(|g| only.as_deref().is_none_or(|o| o == g.name));
            let faults: Vec<String> =
                wanted().flat_map(|g| volume::READ.map(|v| cx.extract(g, v).err())).flatten().collect();
            if !faults.is_empty() {
                return Err(faults.join("\n"));
            }
            for g in wanted() {
                put(formatted(render::render(cx, g))?, &format!("{}.rs", g.name))?;
                // The group's values: the tools' and checks' copy.
                for v in volume::READ {
                    let bytes = piney_gen::data::group_bytes(cx, g, v)?;
                    let file = volume::work_tables(v).join(format!("{}.bin", g.name));
                    data_current &= write_bytes_or_check(&bytes, &file, check)?;
                }
            }
            // The placement groups' values (piney-data's own types).
            for g in piney_gen::placement::GROUPS {
                if only.as_deref().is_some_and(|o| o != g.name) {
                    continue;
                }
                for v in volume::READ {
                    let made = (g.make)(cx, v).map_err(|e| format!("{} ({}): {e}", g.name, v.tag()))?;
                    let Some(bytes) = made else { continue };
                    let file = volume::work_tables(v).join(format!("{}.bin", g.name));
                    data_current &= write_bytes_or_check(&bytes, &file, check)?;
                }
            }
            if only.is_none() {
                put(formatted(Ok(render::mod_rs(&groups)))?, "mod.rs")?;
                put(formatted(render::types_rs(cx, &groups))?, "types.rs")?;
                // Every group rendered: the characters they use are all known.
                put(formatted(render::sjis_rs(cx))?, "sjis.rs")?;
                // The game's classes, beside the tables.
                let file = volume::root().join("crates/piney-data/src/classes.rs");
                current &= render::write_or_check(&formatted(piney_gen::classes::render(cx))?, &file, check)?;
                let file = volume::root().join("crates/piney-data/src/names.rs");
                current &= render::write_or_check(&formatted(piney_gen::names::render(cx))?, &file, check)?;
            }
            Ok(if current && data_current { ExitCode::SUCCESS } else { ExitCode::FAILURE })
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
