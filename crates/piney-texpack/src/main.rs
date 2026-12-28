//! A folder from `--export-textures`, run through Real-ESRGAN and packed as
//! a mod a player can drop straight into their mods folder
//! (docs/port/textures.md, "A pack made for PCSX2" and "What a picture is
//! called"):
//!
//! ```sh
//! piney-apples --start 1 -- --export-textures my-textures
//! piney-texpack my-textures /path/to/realesrgan-ncnn-vulkan realesrgan-x4plus 2 sharper-textures
//! ```
//!
//! writes `sharper-textures/mod.toml` and `sharper-textures/textures/*.png`,
//! ready to copy into the mods folder. Nothing the port runs itself, nor a
//! new way for the engine to show a picture — `textures.md`'s own mod
//! texture packs already do that part; this just feeds Real-ESRGAN's output
//! into them, in their own PNG-by-checksum shape, rather than inventing a
//! format of its own.

use std::fs;
use std::path::Path;
use std::process::{Command, ExitCode};

const USAGE: &str =
    "usage: piney-texpack TEXTURES_DIR REALESRGAN_BIN MODEL SCALE MOD_DIR [--min PIXELS] [--name NAME] [--author AUTHOR]";

/// Below this many pixels a side, a texture is UI/mask art not worth an AI
/// upscale (matches the spirit of a PCSX2 texpack's 32px floor).
const DEFAULT_MIN: u32 = 32;

/// 2D UI/HUD chrome: the desktop overlay and its wallpapers, the dialogue
/// window, the controller-settings menu, the bitmap font and the map's
/// arrow icon. Skipped regardless of size and left at native res, for two
/// separate reasons: Real-ESRGAN is a photo/anime model with no notion of
/// flat-palette, dithered, hard-edged PS2 UI art and turns it to blocky
/// noise; and at least the window and the font are drawn as a fixed
/// pixel-cell grid — the game's own code picks each glyph or icon by a
/// hardcoded pixel offset sized for the original resolution, so *any*
/// resize at all (even a safe, AI-free one) points those offsets at the
/// wrong part of the now-bigger image.
const UI_FILES: &[&str] =
    &["xddesk01", "xddwall0", "xddwall1", "xddwall2", "xwindow", "xcontrol", "xasc00", "xdttopen0", "xallow0"];

/// The command line, parsed; `None` for anything wrong with it.
struct Parsed {
    textures_dir: String,
    engine: String,
    model: String,
    scale: String,
    mod_dir: String,
    min: u32,
    name: Option<String>,
    author: String,
}

fn parse(mut args: impl Iterator<Item = String>) -> Option<Parsed> {
    let textures_dir = args.next()?;
    let engine = args.next()?;
    let model = args.next()?;
    let scale = args.next()?;
    let mod_dir = args.next()?;
    let (mut min, mut name, mut author) = (DEFAULT_MIN, None, String::new());
    while let Some(a) = args.next() {
        match a.as_str() {
            "--min" => min = args.next()?.parse().ok()?,
            "--name" => name = Some(args.next()?),
            "--author" => author = args.next()?,
            _ => return None,
        }
    }
    Some(Parsed { textures_dir, engine, model, scale, mod_dir, min, name, author })
}

fn main() -> ExitCode {
    let Some(p) = parse(std::env::args().skip(1)) else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };
    let mod_dir = Path::new(&p.mod_dir);
    let name = p.name.unwrap_or_else(|| {
        mod_dir.file_name().map_or_else(|| "Sharper textures".to_string(), |n| n.to_string_lossy().into_owned())
    });

    let (eligible, skipped) = match gather(Path::new(&p.textures_dir), p.min) {
        Ok(found) => found,
        Err(e) => return fail(&format!("{}: {e}", p.textures_dir)),
    };
    if eligible.is_empty() {
        return fail(&format!("no textures {}px or over in {} (run --export-textures first?)", p.min, p.textures_dir));
    }
    println!("{} textures to upscale, {skipped} skipped (too small, or UI art left alone)", eligible.len());

    let scratch = std::env::temp_dir().join(format!("piney-texpack-{}", std::process::id()));
    let textures_out = mod_dir.join("textures");
    if let Err(e) = fs::create_dir_all(&scratch).and_then(|()| fs::create_dir_all(&textures_out)) {
        return fail(&format!("{}: {e}", scratch.display()));
    }
    for (path, file_name) in &eligible {
        if let Err(e) = fs::copy(path, scratch.join(file_name)) {
            let _ = fs::remove_dir_all(&scratch);
            return fail(&format!("{}: {e}", path.display()));
        }
    }

    println!("upscaling with {} ({}, {}x)...", p.engine, p.model, p.scale);
    let run = Command::new(&p.engine)
        .args(["-i", &scratch.to_string_lossy(), "-o", &textures_out.to_string_lossy()])
        .args(["-n", &p.model, "-s", &p.scale, "-f", "png"])
        .status();
    let _ = fs::remove_dir_all(&scratch);
    match run {
        Ok(status) if status.success() => {}
        Ok(status) => return fail(&format!("{} exited with {status}", p.engine)),
        Err(e) => return fail(&format!("could not run {}: {e}", p.engine)),
    }

    write_manifest(mod_dir, &name, &p.author);
    println!("{name} ready at {}", mod_dir.display());
    println!("copy it into the launcher's mods folder (Mods page, Open mods folder) and start the game again.");
    ExitCode::SUCCESS
}

/// `textures_dir`'s PNGs (as `--export-textures` wrote them), split into
/// those worth an AI upscale and those left alone. Returns
/// `(worth it as (path, file name) pairs, left-alone count)`.
fn gather(textures_dir: &Path, min: u32) -> std::io::Result<(Vec<(std::path::PathBuf, String)>, u32)> {
    let (mut eligible, mut skipped) = (Vec::new(), 0u32);
    for entry in fs::read_dir(textures_dir)? {
        let entry = entry?;
        let path = entry.path();
        let Some(file_name) = path.file_name().and_then(|n| n.to_str()).map(str::to_string) else { continue };
        if !file_name.to_ascii_lowercase().ends_with(".png") {
            continue;
        }
        let stem = file_name.split('.').next().unwrap_or(&file_name);
        let Ok(bytes) = fs::read(&path) else { continue };
        let worth_it = !is_ui_chrome(stem) && png_size(&bytes).is_some_and(|(w, h)| w >= min && h >= min);
        if worth_it {
            eligible.push((path, file_name));
        } else {
            skipped += 1;
        }
    }
    Ok((eligible, skipped))
}

/// Whether a picture's name (its file name's stem, before `--export-textures`'s
/// own checksum suffix) is 2D UI/HUD chrome, not game art ([`UI_FILES`]).
fn is_ui_chrome(stem: &str) -> bool {
    UI_FILES.contains(&stem.strip_prefix("TEX_").unwrap_or(stem))
}

/// A PNG's width and height, read straight out of its `IHDR` chunk: no
/// decode, just the first 24 bytes every PNG begins with.
fn png_size(bytes: &[u8]) -> Option<(u32, u32)> {
    if bytes.len() < 24 || bytes[..8] != *b"\x89PNG\r\n\x1a\n" || bytes[12..16] != *b"IHDR" {
        return None;
    }
    let read_u32 = |at: usize| u32::from_be_bytes(bytes[at..at + 4].try_into().unwrap());
    Some((read_u32(16), read_u32(20)))
}

/// `mod_dir`'s `mod.toml`: only `name` is needed beyond `api`
/// (docs/port/mods.md, "The manifest") — no rule, since this mod is
/// textures alone.
fn write_manifest(mod_dir: &Path, name: &str, author: &str) {
    let mut s = format!("api = 1\nname = {name:?}\nversion = \"1.0\"\n");
    if !author.is_empty() {
        s += &format!("author = {author:?}\n");
    }
    fs::write(mod_dir.join("mod.toml"), s).expect("write mod.toml");
}

fn fail(msg: &str) -> ExitCode {
    eprintln!("{msg}");
    ExitCode::FAILURE
}
