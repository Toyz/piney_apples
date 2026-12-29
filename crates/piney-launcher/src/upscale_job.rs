//! Not the game's: the texture upscale's own job, run when Settings' Upscale
//! now is pressed. Ensures Real-ESRGAN (downloading it first if needed),
//! exports every built disc's textures in turn (`--start N --
//! --export-textures`, one disc built already wanted) into one shared
//! folder — a texture's name is its own checksum, so discs sharing art
//! (the engine Mutation on shares with Infection, say) merge without
//! collisions — then runs `piney-texpack` once over all of it and installs
//! its own mod straight into the mods folder, overwriting one of the same
//! name there already (an earlier upscale, at another factor).

use std::io::{BufRead, BufReader};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

use piney_data::home::Places;
use piney_data::volume::Volume;

use crate::job::Outcome;

/// The mod's own name and id, installed under the mods folder.
const MOD_NAME: &str = "Sharper textures";
const MOD_ID: &str = "sharper-textures";

/// What the window reads of a running texture upscale.
#[derive(Clone, Debug, Default)]
pub struct Shared {
    /// The account's last line.
    pub line: String,
    /// Textures upscaled so far, and the total, for a progress bar; None
    /// before the total is known or once Installing begins.
    pub progress: Option<(usize, usize)>,
    pub outcome: Option<Outcome>,
}

/// A texture upscale running on a thread of its own.
pub struct UpscaleJob {
    shared: Arc<Mutex<Shared>>,
    thread: Option<JoinHandle<()>>,
}

impl UpscaleJob {
    /// Started: ensures Real-ESRGAN, exports every disc in `discs`'s
    /// textures, runs `piney-texpack` over all of it and installs the mod
    /// it makes — all on a thread of its own so the window keeps drawing
    /// while it does. `program` is the launcher's own path (`--start`
    /// re-runs it); `texpack_bin` is `piney-texpack`'s own, kept beside it.
    /// `scale` is Config's texture upscale factor (2-4).
    pub fn start(program: PathBuf, texpack_bin: PathBuf, places: Places, scale: u32, discs: Vec<Volume>) -> UpscaleJob {
        let shared = Arc::new(Mutex::new(Shared::default()));
        let thread = {
            let shared = shared.clone();
            std::thread::Builder::new()
                .name("texture-upscale".into())
                .spawn(move || Self::run(&program, &texpack_bin, &places, scale, &discs, &shared))
                .ok()
        };
        UpscaleJob { shared, thread }
    }

    fn run(
        program: &std::path::Path,
        texpack_bin: &std::path::Path,
        places: &Places,
        scale: u32,
        discs: &[Volume],
        shared: &Arc<Mutex<Shared>>,
    ) {
        let say = |text: &str| {
            if let Ok(mut s) = shared.lock() {
                s.line = text.to_string();
            }
        };
        let fail = |msg: String| {
            if let Ok(mut s) = shared.lock() {
                s.outcome = Some(Outcome::Failed(msg));
            }
        };

        say("Finding Real-ESRGAN...");
        let mut say_mut = say;
        let dir = crate::realesrgan::dir(places);
        let engine = match crate::realesrgan::ensure(&dir, &mut say_mut) {
            Ok(p) => p,
            Err(e) => return fail(e),
        };

        let scratch = std::env::temp_dir().join(format!("piney-upscale-{}", std::process::id()));
        let textures_dir = scratch.join("textures");
        let mod_dir = scratch.join("mod");
        if let Err(e) = std::fs::create_dir_all(&textures_dir) {
            return fail(format!("{}: {e}", textures_dir.display()));
        }

        for (i, disc) in discs.iter().enumerate() {
            say(&format!("Exporting {}'s textures ({}/{})...", disc.name(), i + 1, discs.len()));
            let export = Command::new(program)
                .args(["--start", &disc.id().to_string(), "--", "--export-textures"])
                .arg(&textures_dir)
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .stdin(Stdio::null())
                .status();
            match export {
                Ok(status) if status.success() => {}
                Ok(status) => {
                    let _ = std::fs::remove_dir_all(&scratch);
                    return fail(format!("exporting {}'s textures: {status}", disc.name()));
                }
                Err(e) => {
                    let _ = std::fs::remove_dir_all(&scratch);
                    return fail(format!("could not export {}'s textures: {e}", disc.name()));
                }
            }
        }

        say(&format!("Upscaling textures ({scale}x, this can take a while)..."));
        let out_textures = mod_dir.join("textures");
        let mut cmd = Command::new(texpack_bin);
        cmd.arg(&textures_dir)
            .arg(&engine)
            .args(["realesrgan-x4plus", &scale.to_string()])
            .arg(&mod_dir)
            .args(["--name", MOD_NAME])
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .stdin(Stdio::null());
        let child = cmd.spawn();
        let mut child = match child {
            Ok(c) => c,
            Err(e) => {
                let _ = std::fs::remove_dir_all(&scratch);
                return fail(format!("could not run piney-texpack: {e}"));
            }
        };
        // `piney-texpack`'s first line is "N textures to upscale, M
        // skipped..."; read on a thread of its own, each holding its own
        // `Arc` clone (no borrowed references crossing the thread
        // boundary), so the main one is free to poll `out_textures`'s own
        // file count against it, for a live "done / total" instead of one
        // static line for the whole run.
        let total: Arc<Mutex<Option<usize>>> = Arc::new(Mutex::new(None));
        let reader = child.stdout.take().map(|stdout| {
            let (total, shared) = (total.clone(), shared.clone());
            std::thread::spawn(move || {
                for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                    if let Ok(mut t) = total.lock()
                        && t.is_none()
                    {
                        *t = line.split_whitespace().next().and_then(|n| n.parse().ok());
                    }
                    if let Ok(mut s) = shared.lock() {
                        s.line = line;
                    }
                }
            })
        });
        loop {
            match child.try_wait() {
                Ok(Some(_)) => break,
                Ok(None) => {
                    if let Some(total) = *total.lock().unwrap_or_else(|e| e.into_inner()) {
                        let done = std::fs::read_dir(&out_textures).map(|d| d.count()).unwrap_or(0);
                        if let Ok(mut s) = shared.lock() {
                            s.line = format!("Upscaling: {done} / {total} textures");
                            s.progress = Some((done, total));
                        }
                    }
                    std::thread::sleep(Duration::from_millis(500));
                }
                Err(e) => {
                    let _ = std::fs::remove_dir_all(&scratch);
                    return fail(format!("waiting on piney-texpack: {e}"));
                }
            }
        }
        if let Some(r) = reader {
            let _ = r.join();
        }
        let status = child.wait();
        match status {
            Ok(s) if s.success() => {}
            Ok(s) => {
                let _ = std::fs::remove_dir_all(&scratch);
                return fail(format!("piney-texpack exited with {s}"));
            }
            Err(e) => {
                let _ = std::fs::remove_dir_all(&scratch);
                return fail(format!("waiting on piney-texpack: {e}"));
            }
        }

        if let Ok(mut s) = shared.lock() {
            s.line = "Installing as a mod...".to_string();
            s.progress = None;
        }
        let installed = places.mods().join(MOD_ID);
        let result = std::fs::remove_dir_all(&installed)
            .or_else(|e| if e.kind() == std::io::ErrorKind::NotFound { Ok(()) } else { Err(e) })
            .and_then(|()| std::fs::create_dir_all(places.mods()))
            .and_then(|()| copy_dir(&mod_dir, &installed));
        let _ = std::fs::remove_dir_all(&scratch);
        match result {
            Ok(()) => {
                if let Ok(mut s) = shared.lock() {
                    s.outcome = Some(Outcome::Done);
                }
            }
            Err(e) => fail(format!("installing the mod: {e}")),
        }
    }

    /// The upscale as it stands.
    pub fn snapshot(&self) -> Shared {
        self.shared.lock().map(|s| s.clone()).unwrap_or_default()
    }

    /// Its outcome, once: joins the thread the first time it is seen.
    pub fn finished(&mut self) -> Option<Outcome> {
        let outcome = self.shared.lock().ok()?.outcome.clone()?;
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
        Some(outcome)
    }
}

/// `from`'s files and folders copied into `to`, made first.
fn copy_dir(from: &std::path::Path, to: &std::path::Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let dest = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_dir(&entry.path(), &dest)?;
        } else {
            std::fs::copy(entry.path(), &dest)?;
        }
    }
    Ok(())
}
