//! piney-build: one game from the .hack discs (`piney-build [--out DIR]
//! [--no-verify] [--export-symbols DIR] DISC...`; `README.md`). Each DISC is
//! an image or a folder of them, told apart by content. The build is
//! [`piney_build::build`]'s, into DIR (by default the port's `game` folder,
//! `piney_data::home`; `$PINEY_HOME` moves it), keeping an earlier build's
//! other discs and checking every file unless `--no-verify`.
//! `--export-symbols DIR` writes each disc's `<executable>.syms`; with no
//! DISC, the build's own. Its account is printed as it goes.
#![forbid(unsafe_code)]

use std::path::PathBuf;
use std::process::ExitCode;

use piney_build::build::{self, Options, Report};

/// The account on stdout, a line at a time.
struct Print;

impl Report for Print {
    fn say(&mut self, line: &str) {
        println!("{line}");
    }
}

fn main() -> ExitCode {
    let mut out: Option<PathBuf> = None;
    let mut verify = true;
    let mut export: Option<PathBuf> = None;
    let mut inputs: Vec<PathBuf> = Vec::new();
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--out" | "-o" => out = args.next().map(PathBuf::from),
            "--no-verify" => verify = false,
            "--export-symbols" => export = args.next().map(PathBuf::from),
            "-h" | "--help" => {
                println!("piney-build [--out DIR] [--no-verify] [--export-symbols DIR] DISC...");
                println!();
                println!("DISC: a .hack disc image (.iso), or a folder of them; one to four discs,");
                println!("in any order. DIR: where the build goes, by default {}.", show(piney_data::home::build()));
                println!("A disc of an earlier build in DIR that is not given again is kept.");
                println!("--export-symbols DIR: each executable's names as DIR/<executable>.syms too");
                println!("(the later volumes' carried from Infection's, which needs its disc);");
                println!("with no DISC, from the build's own discs, leaving the build as it is.");
                return ExitCode::SUCCESS;
            }
            s if s.starts_with('-') => {
                eprintln!("unknown option {s} (--help lists them)");
                return ExitCode::from(2);
            }
            _ => inputs.push(PathBuf::from(a)),
        }
    }
    let Some(out) = out.or_else(piney_data::home::build) else {
        eprintln!("no folder to build into: give --out DIR");
        return ExitCode::from(2);
    };
    match build::run(&Options { inputs, out, verify, export }, &mut Print) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("piney-build: {e}");
            ExitCode::FAILURE
        }
    }
}

fn show(p: Option<PathBuf>) -> String {
    p.map_or_else(|| "(none: set --out)".into(), |p| p.display().to_string())
}
