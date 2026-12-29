//! What the launcher is built from, for its Licenses page and the file the
//! downloads carry (`--licenses`): every crate compiled into it for this
//! platform (`cargo tree`), the C libraries and data some of them hold, the
//! font, the art of the city of Lia Fail and the Rust standard library, each
//! with its licence's text. A build that is not a release goes on with an empty
//! list when it cannot be read; a release (`PINEY_RELEASE`) stops.

use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

#[path = "src/spdx.rs"]
mod spdx;

/// What a crate's own licence field does not say: the library or data
/// inside it, and the licence that adds.
const INSIDE: [(&str, &str, &str); 8] = [
    ("freetype-sys", "FreeType, copyright The FreeType Project (www.freetype.org)", "FTL"),
    ("gilrs", "SDL_GameControllerDB", "Zlib"),
    ("hidapi", "the hidapi C library", "BSD-3-Clause"),
    ("libwebp-sys2", "libwebp", "BSD-3-Clause"),
    ("luau0-src", "Luau, copyright Roblox Corporation, and the Lua it is made from, copyright Lua.org, PUC-Rio", "MIT"),
    ("wayland-protocols", "the Wayland protocol files", "MIT"),
    ("wayland-protocols-plasma", "KDE's Wayland protocol files, some of them under the LGPL", "LGPL-2.1-or-later"),
    ("zstd-sys", "Zstandard", "BSD-3-Clause"),
];

/// Crates only a build script uses, whose library it compiles into the
/// program all the same (`mlua-sys` builds Luau from this one): `cargo tree`
/// leaves them out of what is built in.
const LINKED: [&str; 1] = ["luau0-src"];

/// The GPL's text where a library inside a crate offers it beside the
/// licence taken, file by file: a rule on names or texts would also leave
/// out one that is owed.
const NOT_TAKEN: [(&str, &str); 2] = [("hidapi", "etc/hidapi/LICENSE-gpl3.txt"), ("zstd-sys", "zstd/COPYING")];

/// A licence file's name begins with one of these, or it is in a folder
/// named LICENSES.
const NAMES: [&str; 8] = ["LICENSE", "LICENCE", "COPYING", "COPYRIGHT", "NOTICE", "UNLICENSE", "UNLICENCE", "FTL"];
/// Folders with nothing in them that is compiled.
const NOT_BUILT: [&str; 6] = ["tests", "test", "examples", "benches", "fixtures", "target"];
/// Larger files are no licence, and shorter ones only name theirs
/// (`typenum`'s "MIT OR Apache-2.0"): the text is in a file beside it.
const MAX_TEXT: u64 = 256 * 1024;
const MIN_TEXT: usize = 100;

/// The project's own, but not under its license.
const CITY: &str = "Lia Fail City Art License";

struct Part {
    name: String,
    version: String,
    /// As it is offered and as it is taken, what is inside it included.
    offered: String,
    license: String,
    inside: &'static str,
    about: String,
    source: String,
    authors: String,
    /// Each file's name and its text's place in [`Texts`].
    texts: Vec<(String, usize)>,
}

/// The licence texts, each kept once.
#[derive(Default)]
struct Texts {
    all: Vec<String>,
    at: HashMap<String, usize>,
}

impl Texts {
    fn add(&mut self, text: &str) -> usize {
        let text = text.trim().replace("\r\n", "\n");
        *self.at.entry(text.clone()).or_insert_with(|| {
            self.all.push(text);
            self.all.len() - 1
        })
    }
}

type Failed = Box<dyn std::error::Error>;

fn main() -> Result<(), Failed> {
    let here = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR")?);
    println!("cargo:rerun-if-env-changed=PINEY_RELEASE");
    let read = [
        "build.rs",
        "src/spdx.rs",
        "assets",
        "../../Cargo.lock",
        "../../LICENSE-MIT",
        "../../LICENSE-APACHE",
        "../../mods/lia-fail/LICENSE-ART.txt",
    ];
    for file in read {
        println!("cargo:rerun-if-changed={}", here.join(file).display());
    }
    let mut texts = Texts::default();
    let parts = match gather(&here, &mut texts) {
        Ok(parts) => parts,
        Err(e) if std::env::var_os("PINEY_RELEASE").is_some() => return Err(e),
        Err(e) => {
            println!("cargo:warning=the Licenses page is empty: {e}");
            Vec::new()
        }
    };
    let out = PathBuf::from(std::env::var("OUT_DIR")?).join("licenses.rs");
    std::fs::write(out, code(&parts, &texts.all)?)?;
    Ok(())
}

fn gather(here: &Path, texts: &mut Texts) -> Result<Vec<Part>, Failed> {
    let standard = Standard::read(here)?;
    let mut parts = crates(here, texts, &standard)?;
    parts.push(Part {
        name: "Fira Sans".into(),
        version: String::new(),
        offered: "OFL-1.1".into(),
        license: "OFL-1.1".into(),
        inside: "",
        about: "The typeface of the launcher.".into(),
        source: "https://github.com/mozilla/Fira".into(),
        authors: "Carrois Corporate GbR and bBox Type GmbH".into(),
        texts: vec![("OFL.txt".into(), texts.add(&std::fs::read_to_string(here.join("assets/fonts/OFL.txt"))?))],
    });
    let city = here.join("../../mods/lia-fail/LICENSE-ART.txt");
    parts.push(Part {
        name: "The city of Lia Fail".into(),
        version: String::new(),
        offered: CITY.into(),
        license: CITY.into(),
        inside: "",
        about: "The models and pictures of the town the mod Back to Lia Fail builds.".into(),
        source: "https://github.com/Toyz/piney_apples/tree/main/mods/lia-fail".into(),
        authors: "Toyz".into(),
        texts: vec![("LICENSE-ART.txt".into(), texts.add(&std::fs::read_to_string(city)?))],
    });
    let rustc = Command::new(std::env::var("RUSTC")?).arg("--version").output()?.stdout;
    parts.push(Part {
        name: "The Rust standard library".into(),
        version: String::from_utf8_lossy(&rustc).split_whitespace().nth(1).unwrap_or_default().into(),
        offered: "MIT OR Apache-2.0".into(),
        license: "MIT".into(),
        inside: "",
        about: "What every Rust program is built on.".into(),
        source: "https://github.com/rust-lang/rust".into(),
        authors: "The Rust Project contributors".into(),
        texts: vec![("MIT".into(), texts.add(&standard.mit("The Rust Project contributors")))],
    });
    parts.sort_by_key(|p| (p.name.to_lowercase(), p.version.clone()));
    if let Some(p) = parts.iter().find(|p| p.texts.is_empty()) {
        return Err(format!("{} {} ({}) comes with no licence text", p.name, p.version, p.license).into());
    }
    Ok(parts)
}

/// What a cargo command run here prints.
fn cargo(here: &Path, args: &[&str]) -> Result<Vec<u8>, Failed> {
    let output = Command::new(std::env::var("CARGO")?).args(args).current_dir(here).output()?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).trim().to_string().into());
    }
    Ok(output.stdout)
}

/// Every crate compiled into the program, without this workspace's own.
/// `cargo tree` gives them, with the features the build has: the metadata
/// also names what an optional feature would bring (`rav1e`, `quinn`). It
/// says where each one's files are, and reads the manifests of those too,
/// so it may have to fetch one the build did not.
fn crates(here: &Path, texts: &mut Texts, standard: &Standard) -> Result<Vec<Part>, Failed> {
    let target = std::env::var("TARGET")?;
    let tree =
        ["tree", "--locked", "-p", "piney-launcher", "-e", "normal", "--prefix", "none", "-f", "{p}", "--target"];
    let tree = String::from_utf8(cargo(here, &[&tree[..], &[&target]].concat())?)?;
    // "serde v1.0.228", then "(proc-macro)" or "(*)" on some.
    let mut built: HashSet<(&str, &str)> = tree
        .lines()
        .filter_map(|l| l.split_once(" v"))
        .map(|(name, rest)| (name, rest.split(' ').next().unwrap_or_default()))
        .collect();
    let meta = cargo(here, &["metadata", "--locked", "--format-version", "1", "--filter-platform", &target])?;
    let meta: Value = serde_json::from_slice(&meta)?;

    let mut parts = Vec::new();
    for p in list(&meta["packages"]) {
        let (name, offered) = (text(&p["name"]), text(&p["license"]));
        // A crate of this workspace has no source.
        let linked = LINKED.contains(&name) || built.remove(&(name, text(&p["version"])));
        if !linked || p["source"].is_null() {
            continue;
        }
        let authors: Vec<&str> = list(&p["authors"])
            .iter()
            .map(|a| text(a).split('<').next().unwrap_or_default().trim())
            .filter(|a| !a.is_empty())
            .collect();
        let authors = authors.join(", ");
        let dir = Path::new(text(&p["manifest_path"])).parent().ok_or("a manifest with no folder")?;
        let mut files = Vec::new();
        license_files(dir, dir, &mut files)?;
        files.retain(|(f, _)| !NOT_TAKEN.contains(&(name, f.as_str())));
        let license = spdx::taken(offered);
        // A file in a folder of its own is a library's inside, and stays.
        files.retain(|(f, _)| f.contains('/') || !spdx::left(f, offered, &license));
        if files.is_empty() {
            files.extend(standard.of(&license, name, &authors));
        }
        let (inside, adds) = INSIDE.iter().find(|(c, ..)| *c == name).map_or(("", ""), |&(_, what, adds)| (what, adds));
        let and = |l: &str| match l {
            _ if adds.is_empty() || l == adds => l.to_string(),
            _ if l.contains(" OR ") || l.contains('/') => format!("({l}) AND {adds}"),
            _ => format!("{l} AND {adds}"),
        };
        parts.push(Part {
            name: name.into(),
            version: text(&p["version"]).into(),
            offered: and(offered),
            license: and(&license),
            inside,
            about: text(&p["description"]).split_whitespace().collect::<Vec<_>>().join(" "),
            source: match text(&p["repository"]) {
                "" => format!("https://crates.io/crates/{name}"),
                url => url.into(),
            },
            authors,
            texts: files.into_iter().map(|(file, t)| (file, texts.add(&t))).collect(),
        });
    }
    if !built.is_empty() {
        return Err(format!("built in, but not in cargo's metadata: {built:?}").into());
    }
    Ok(parts)
}

/// The licence files in `dir` and under it, named from `root`.
fn license_files(root: &Path, dir: &Path, out: &mut Vec<(String, String)>) -> Result<(), Failed> {
    let mut entries: Vec<_> = std::fs::read_dir(dir)?.collect::<Result<_, _>>()?;
    entries.sort_by_key(std::fs::DirEntry::file_name);
    for e in entries {
        let (path, name) = (e.path(), e.file_name().to_string_lossy().into_owned());
        let kind = e.file_type()?;
        if kind.is_dir() && !name.starts_with('.') && !NOT_BUILT.contains(&name.as_str()) {
            license_files(root, &path, out)?;
        }
        let upper = name.to_uppercase();
        let named = NAMES.iter().any(|n| upper.starts_with(n)) || dir.ends_with("LICENSES");
        let source = [".RS", ".C", ".H", ".PY", ".XML"].iter().any(|x| upper.ends_with(x));
        if !kind.is_file() || source || !named || e.metadata()?.len() > MAX_TEXT {
            continue;
        }
        let t = String::from_utf8_lossy(&std::fs::read(&path)?).into_owned();
        if t.trim().len() >= MIN_TEXT {
            let shown = path.strip_prefix(root)?.to_string_lossy().replace('\\', "/");
            out.push((shown, t));
        }
    }
    Ok(())
}

/// The licences' own texts, for a crate whose package leaves them out.
struct Standard {
    mit: String,
    apache: String,
    mpl: String,
}

impl Standard {
    fn read(here: &Path) -> Result<Standard, Failed> {
        let read = |file: &str| std::fs::read_to_string(here.join(file)).map_err(|e| format!("{file}: {e}"));
        Ok(Standard {
            mit: read("../../LICENSE-MIT")?,
            apache: read("../../LICENSE-APACHE")?,
            mpl: read("assets/licenses/MPL-2.0.txt")?,
        })
    }

    /// The MIT text under `who`'s name.
    fn mit(&self, who: &str) -> String {
        let line = |l: &str| if l.starts_with("Copyright") { format!("Copyright (c) {who}") } else { l.to_string() };
        self.mit.lines().map(line).collect::<Vec<_>>().join("\n")
    }

    fn of(&self, license: &str, name: &str, authors: &str) -> Option<(String, String)> {
        let who = if authors.is_empty() { format!("the {name} authors") } else { authors.to_string() };
        let (id, t) = if license.contains("MIT") {
            ("MIT", self.mit(&who))
        } else if license.contains("Apache-2.0") {
            ("Apache-2.0", self.apache.clone())
        } else if license.contains("MPL-2.0") {
            ("MPL-2.0", self.mpl.clone())
        } else {
            return None;
        };
        Some((format!("{id}, the standard text"), t))
    }
}

fn code(parts: &[Part], texts: &[String]) -> Result<String, std::fmt::Error> {
    let mut s = String::from("static TEXTS: &[&str] = &[\n");
    for t in texts {
        writeln!(s, "    {t:?},")?;
    }
    s.push_str("];\n/// What is built in, by name.\npub static PARTS: &[Part] = &[\n");
    for Part { name, version, offered, license, inside, about, source, authors, texts } in parts {
        writeln!(
            s,
            "    Part {{ name: {name:?}, version: {version:?}, offered: {offered:?}, license: {license:?}, \
             inside: {inside:?}, about: {about:?}, source: {source:?}, authors: {authors:?}, texts: &{texts:?} }},"
        )?;
    }
    s.push_str("];\n");
    Ok(s)
}

fn list(v: &Value) -> &[Value] {
    v.as_array().map_or(&[], Vec::as_slice)
}

fn text(v: &Value) -> &str {
    v.as_str().unwrap_or_default()
}
