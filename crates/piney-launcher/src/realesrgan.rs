//! Not the game's: downloading and verifying Real-ESRGAN-ncnn-vulkan for the
//! texture upscale option.
//!
//! Linux only for now: Windows and macOS would need their own pinned
//! SHA-256, independently verified rather than just computed once and
//! trusted, before this bundles them too.

use std::path::{Path, PathBuf};
#[cfg(target_os = "linux")]
use std::time::Duration;

#[cfg(target_os = "linux")]
use sha2::{Digest, Sha256};

#[cfg(target_os = "linux")]
const RELEASE: &str = "https://github.com/xinntao/Real-ESRGAN/releases/download/v0.2.5.0";

#[cfg(target_os = "linux")]
struct Asset {
    zip_name: &'static str,
    sha256: &'static str,
    /// The executable's path inside the zip.
    exe: &'static str,
}

#[cfg(target_os = "linux")]
const ASSET: Asset = Asset {
    zip_name: "realesrgan-ncnn-vulkan-20220424-ubuntu.zip",
    sha256: "e5aa6eb131234b87c0c51f82b89390f5e3e642b7b70f2b9bbe95b6a285a40c96",
    exe: "realesrgan-ncnn-vulkan",
};

/// Where it goes: a `realesrgan` folder beside the port's build and memory
/// card ([`piney_data::home::Places`]).
pub fn dir(places: &piney_data::home::Places) -> PathBuf {
    places.root.join("realesrgan")
}

/// The executable at `dir`, downloading and unpacking it there first if it
/// is not already present — checked by actually finding the executable
/// after unpacking, not just the folder's presence, so a previous partial
/// download does not pass as done. `say` gets a line of progress.
#[cfg(not(target_os = "linux"))]
pub fn ensure(_dir: &Path, _say: &mut dyn FnMut(&str)) -> Result<PathBuf, String> {
    Err("texture upscaling bundles Real-ESRGAN for Linux only for now".into())
}

#[cfg(target_os = "linux")]
pub fn ensure(dir: &Path, say: &mut dyn FnMut(&str)) -> Result<PathBuf, String> {
    let exe_path = dir.join(ASSET.exe);
    if exe_path.exists() {
        return Ok(exe_path);
    }
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    say(&format!("Downloading Real-ESRGAN ({})...", ASSET.zip_name));
    let url = format!("{RELEASE}/{}", ASSET.zip_name);
    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(300))
        .user_agent(format!("piney-apples/{}", env!("CARGO_PKG_VERSION")))
        .build()
        .map_err(|e| e.to_string())?;
    let bytes = client
        .get(&url)
        .send()
        .and_then(reqwest::blocking::Response::error_for_status)
        .map_err(|e| e.to_string())?
        .bytes()
        .map_err(|e| e.to_string())?;
    let got = {
        let mut h = Sha256::new();
        h.update(&bytes);
        hex(&h.finalize())
    };
    if got != ASSET.sha256 {
        return Err(format!("{}: expected sha256 {}, got {got}", ASSET.zip_name, ASSET.sha256));
    }
    say("Unpacking Real-ESRGAN...");
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(bytes)).map_err(|e| e.to_string())?;
    archive.extract(dir).map_err(|e| e.to_string())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut perms = std::fs::metadata(&exe_path).map_err(|e| e.to_string())?.permissions();
        perms.set_mode(perms.mode() | 0o111);
        std::fs::set_permissions(&exe_path, perms).map_err(|e| e.to_string())?;
    }
    if !exe_path.exists() {
        return Err(format!("{}: no {} after unpacking", ASSET.zip_name, ASSET.exe));
    }
    Ok(exe_path)
}

#[cfg(target_os = "linux")]
fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;

    #[test]
    fn already_there_is_not_downloaded_again() {
        let dir = std::env::temp_dir().join(format!("piney-realesrgan-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(ASSET.exe), b"stub").unwrap();
        let mut said = Vec::new();
        let got = ensure(&dir, &mut |s| said.push(s.to_string())).unwrap();
        assert_eq!(got, dir.join(ASSET.exe));
        assert!(said.is_empty(), "should not have tried to download: {said:?}");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
