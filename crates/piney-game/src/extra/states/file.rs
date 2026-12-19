//! Not the game's: a save state on disk. The file is the magic, the
//! format's number, the header's length and the header (postcard), then
//! the body: the [`Snapshot`] as [`piney_data::keyed::write`] writes it,
//! its disc data as the keys it is built again from. A load checks the
//! format, the port that wrote it, the volume, the build's data and the
//! body's hash before it reads a byte of the body, and says what is wrong.
//! The layout is in docs/port/save-states.md.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use piney_data::archive::Archive;
use piney_data::volume::Volume;

use super::Snapshot;

/// A state file's first bytes.
const MAGIC: [u8; 8] = *b"PINEYSTA";

/// The layout around the body: the magic, this number, the header. A file
/// of another number is refused before its header is read.
pub const FORMAT: u32 = 1;

/// The port as a state names it: its version and the commit it was built
/// from, which fix how the game's state is laid out.
pub fn port() -> String {
    format!("{}+{}", env!("CARGO_PKG_VERSION"), crate::mode::launcher::BUILD)
}

/// A build's data, hashed ([`identity`]).
pub type Identity = [u8; 32];

/// The running game a state is checked against.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Here {
    pub volume: Volume,
    pub build: Identity,
    pub port: String,
}

impl Here {
    /// The disc at `disc` (a build's `.disc`, or an image) in this port.
    pub fn of(disc: &Path) -> Result<Here, String> {
        let volume = crate::open_disc(disc).and_then(|mut d| d.volume()).map_err(|e| e.to_string())?;
        Ok(Here { volume, build: identity(disc)?, port: port() })
    }
}

/// What a state file says of itself.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Header {
    pub port: String,
    pub volume: Volume,
    pub build: Identity,
    /// The window's frame count when it was taken.
    pub frame: u64,
    /// Seconds since 1970 when it was written.
    pub written: u64,
    /// The BLAKE3 hash of the rest of the header and the body ([`seal`]).
    pub check: [u8; 32],
}

/// The hash a header's `check` holds: of the header with no check, then
/// the body, so a byte changed anywhere past the format is seen.
pub fn seal(h: &Header, body: &[u8]) -> [u8; 32] {
    let open = Header { check: [0; 32], ..h.clone() };
    let mut hash = blake3::Hasher::new();
    hash.update(&postcard::to_allocvec(&open).unwrap_or_default());
    hash.update(body);
    *hash.finalize().as_bytes()
}

/// Why a state file was not loaded. Nothing of the game is changed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refusal {
    Unreadable(String),
    NotAState,
    Format(u32),
    Port(String),
    Volume(Volume),
    Build,
    Damaged(String),
}

impl std::fmt::Display for Refusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Refusal::Unreadable(e) => write!(f, "it cannot be read ({e})"),
            Refusal::NotAState => write!(f, "it is not a save state"),
            Refusal::Format(n) => write!(f, "it is of state format {n}, and this port reads {FORMAT}"),
            Refusal::Port(p) => write!(f, "piney {p} made it; a state loads only in the version that made it"),
            Refusal::Volume(v) => write!(f, "it is {}'s", v.name()),
            Refusal::Build => write!(f, "it was made with another build of the discs' data"),
            Refusal::Damaged(e) => write!(f, "it is damaged ({e})"),
        }
    }
}

/// `s` as a file holds it, made by `here` at `written`.
pub fn encode(s: &Snapshot, here: &Here, written: u64) -> Result<Vec<u8>, String> {
    let body = piney_data::keyed::write(s, here.volume)?;
    let mut header = Header {
        port: here.port.clone(),
        volume: here.volume,
        build: here.build,
        frame: s.frame_no,
        written,
        check: [0; 32],
    };
    header.check = seal(&header, &body);
    let head = postcard::to_allocvec(&header).map_err(|e| e.to_string())?;
    let len = u32::try_from(head.len()).map_err(|e| e.to_string())?;
    let mut out = Vec::with_capacity(16 + head.len() + body.len());
    out.extend_from_slice(&MAGIC);
    out.extend_from_slice(&FORMAT.to_le_bytes());
    out.extend_from_slice(&len.to_le_bytes());
    out.extend_from_slice(&head);
    out.extend_from_slice(&body);
    Ok(out)
}

/// A file's header and body, its format checked; the body not yet.
pub fn header(bytes: &[u8]) -> Result<(Header, &[u8]), Refusal> {
    let rest = bytes.strip_prefix(&MAGIC).ok_or(Refusal::NotAState)?;
    let word = |b: &[u8]| b.first_chunk::<4>().map(|w| u32::from_le_bytes(*w));
    let format = word(rest).ok_or(Refusal::Damaged("it ends in its header".into()))?;
    if format != FORMAT {
        return Err(Refusal::Format(format));
    }
    let len = word(&rest[4..]).ok_or(Refusal::Damaged("it ends in its header".into()))?;
    let (head, body) =
        rest[8..].split_at_checked(len as usize).ok_or(Refusal::Damaged("it ends in its header".into()))?;
    let header = postcard::from_bytes(head).map_err(|e| Refusal::Damaged(format!("its header: {e}")))?;
    Ok((header, body))
}

/// What a state is loaded into: the running game's build's archive, its
/// disc, and the memory card folder it plays with (the port's, kept).
pub struct Loading<'a> {
    pub archive: Arc<Archive>,
    pub disc: &'a Path,
    pub card: Option<PathBuf>,
}

/// The state in `bytes`, for the game `here`, loaded `into` it; refused,
/// saying why, unless all of it is this game's.
pub fn decode(bytes: &[u8], here: &Here, into: Loading) -> Result<Snapshot, Refusal> {
    let (h, body) = header(bytes)?;
    if h.port != here.port {
        return Err(Refusal::Port(h.port));
    }
    if h.volume != here.volume {
        return Err(Refusal::Volume(h.volume));
    }
    if h.build != here.build {
        return Err(Refusal::Build);
    }
    if seal(&h, body) != h.check {
        return Err(Refusal::Damaged("it is not the file written".into()));
    }
    let against = piney_data::keyed::Against {
        archive: into.archive,
        volume: here.volume,
        disc: Some(into.disc.to_path_buf()),
        card: into.card,
    };
    piney_data::keyed::read(body, against).map_err(Refusal::Damaged)
}

/// `s` written to `path` (its folder made), whole or not at all.
pub fn save(path: &Path, s: &Snapshot, here: &Here) -> Result<(), String> {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let bytes = encode(s, here, now)?;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    let part = path.with_extension("part");
    std::fs::write(&part, &bytes).map_err(|e| format!("{}: {e}", part.display()))?;
    std::fs::rename(&part, path).map_err(|e| format!("{}: {e}", path.display()))
}

/// The state at `path` ([`decode`]).
pub fn load(path: &Path, here: &Here, into: Loading) -> Result<Snapshot, Refusal> {
    let bytes = std::fs::read(path).map_err(|e| Refusal::Unreadable(e.to_string()))?;
    decode(&bytes, here, into)
}

/// The build's data at `disc`, hashed once a run: a build's disc by its
/// manifest (each file's path and hash), an image by its label, its length
/// and the port data made beside it.
pub fn identity(disc: &Path) -> Result<Identity, String> {
    use std::collections::HashMap;
    use std::sync::Mutex;
    static MADE: Mutex<Option<HashMap<PathBuf, Identity>>> = Mutex::new(None);
    let mut made = MADE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some(id) = made.get_or_insert_default().get(disc) {
        return Ok(*id);
    }
    let mut iso = crate::open_disc(disc).map_err(|e| format!("{}: {e}", disc.display()))?;
    let mut h = blake3::Hasher::new();
    let label = iso.label().map_err(|e| e.to_string())?;
    h.update(label.as_bytes());
    h.update(&[0]);
    match iso.manifest() {
        Some(m) => {
            h.update(b"build");
            for e in &m.entries {
                h.update(e.entry.path.as_bytes());
                h.update(&[0]);
                h.update(&e.hash);
            }
        }
        None => {
            h.update(b"image");
            h.update(&std::fs::metadata(disc).map_err(|e| e.to_string())?.len().to_le_bytes());
            if let Some(dir) = piney_data::home::image_data(disc) {
                hash_folder(&mut h, &dir).map_err(|e| format!("{}: {e}", dir.display()))?;
            }
        }
    }
    let id = *h.finalize().as_bytes();
    made.get_or_insert_default().insert(disc.to_path_buf(), id);
    Ok(id)
}

/// Every file under `dir`, by name in order, its path and bytes.
fn hash_folder(h: &mut blake3::Hasher, dir: &Path) -> std::io::Result<()> {
    if !dir.exists() {
        return Ok(());
    }
    let mut entries: Vec<_> = std::fs::read_dir(dir)?.collect::<Result<_, _>>()?;
    entries.sort_by_key(std::fs::DirEntry::file_name);
    for e in entries {
        let path = e.path();
        h.update(e.file_name().as_encoded_bytes());
        h.update(&[0]);
        if e.file_type()?.is_dir() {
            hash_folder(h, &path)?;
        } else {
            h.update(&std::fs::read(&path)?);
        }
    }
    Ok(())
}
