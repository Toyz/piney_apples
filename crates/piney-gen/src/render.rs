//! Each group as a Rust module, and the modules every group shares.

use std::path::Path;
use std::rc::Rc;

use crate::context::Gen;
use crate::layout::{Layout, StructDef, Value};
use crate::manifest::Group;
use crate::shown;
use crate::text;
use crate::volume::{PerVolume, Volume};

fn walk_layouts<'a>(l: &'a Layout, out: &mut Vec<&'a Layout>) {
    out.push(l);
    match l {
        Layout::Fixed { inner, .. }
        | Layout::CountedPtr { inner, .. }
        | Layout::Ptr(inner)
        | Layout::PtrOrEmpty(inner)
        | Layout::Opt(inner)
        | Layout::Array { inner, .. }
        | Layout::Keyed { inner, .. } => walk_layouts(inner, out),
        Layout::Custom { layout, .. } => walk_layouts(layout, out),
        Layout::Struct(s) => s.fields.iter().for_each(|f| walk_layouts(&f.2, out)),
        _ => {}
    }
}

/// Where a field starts: a fixed offset, or a loop's offset plus one.
#[derive(Clone)]
enum At {
    Lit(u32),
    Var(String, u32),
}

impl At {
    fn plus(&self, n: u32) -> String {
        match self {
            At::Lit(o) => format!("0x{:x}", o + n),
            At::Var(k, 0) if n == 0 => k.clone(),
            At::Var(k, o) => format!("{k} + 0x{:x}", o + n),
        }
    }
}

/// Rust statements laying `expr` (of `l`) at `at` of `b`; `depth` names
/// the loops of arrays within arrays apart.
fn write_field(expr: &str, at: &At, l: &Layout, depth: usize) -> Vec<String> {
    match l {
        Layout::Num(_) | Layout::Float => {
            let (a, b) = (at.plus(0), at.plus(l.size().unwrap()));
            vec![format!("b[{a}..{b}].copy_from_slice(&{expr}.to_le_bytes());")]
        }
        Layout::Bits { num, shift, width } => {
            let (a, b) = (at.plus(0), at.plus(l.size().unwrap()));
            let t = num.rust_name();
            vec![
                "{".into(),
                format!("    let w = b.read_le::<{t}>({a});"),
                format!("    let m: {t} = ((1u64 << {width}) - 1) as {t};"),
                format!("    let w = (w & !(m << {shift})) | (({expr} & m) << {shift});"),
                format!("    b[{a}..{b}].copy_from_slice(&w.to_le_bytes());"),
                "}".into(),
            ]
        }
        Layout::Struct(_) => vec![format!("{expr}.write(&mut b[{}..]);", at.plus(0))],
        Layout::Fixed { inner, .. } => {
            let suffix = if depth == 0 { String::new() } else { depth.to_string() };
            let (i, v, k) = (format!("i{suffix}"), format!("v{suffix}"), format!("k{suffix}"));
            let w = write_field(&v, &At::Var(k.clone(), 0), inner, depth + 1);
            if w.is_empty() {
                return Vec::new();
            }
            let mut lines = vec![
                format!("for ({i}, {v}) in {expr}.iter().enumerate() {{"),
                format!("    let {k} = {} + {i} * 0x{:x};", at.plus(0), inner.size().unwrap()),
            ];
            lines.extend(w.into_iter().map(|l| format!("    {l}")));
            lines.push("}".into());
            lines
        }
        Layout::FixedText(n) => {
            let (a, b) = (at.plus(0), at.plus(*n));
            vec![
                "{".into(),
                format!("    let t = crate::tables::sjis::encode({expr});"),
                format!("    let n = t.len().min(0x{n:x});"),
                format!("    b[{a}..{a} + n].copy_from_slice(&t[..n]);"),
                format!("    b[{a} + n..{b}].fill(0);"),
                "}".into(),
            ]
        }
        // A pointer (text or an address): the game's code sets it.
        _ => Vec::new(),
    }
}

/// Whether a member is the game's value itself, which a save state can
/// hold a copy of (numbers, floats, a function's name, arrays and structs
/// of them), rather than a pointer into the tables (text, slices).
fn plain(l: &Layout) -> bool {
    match l {
        Layout::Num(_) | Layout::Bits { .. } | Layout::Float | Layout::Func(_) | Layout::Addr | Layout::Omit => true,
        Layout::Fixed { inner, empty: None, .. }
        | Layout::Opt(inner)
        | Layout::Ptr(inner)
        | Layout::PtrOrEmpty(inner) => plain(inner),
        Layout::Keyed { inner, .. } => plain(inner),
        Layout::Custom { layout, .. } => plain(layout),
        Layout::Struct(s) => s.fields.iter().all(|f| plain(&f.2)),
        _ => false,
    }
}

/// An array longer than serde's own (32) is written through
/// `piney_data::keyed::array`.
fn long_array(l: &Layout) -> bool {
    match l {
        Layout::Fixed { n, empty: None, .. } => *n > 32,
        Layout::Keyed { inner, .. } | Layout::Ptr(inner) | Layout::PtrOrEmpty(inner) => long_array(inner),
        Layout::Custom { layout, .. } => long_array(layout),
        _ => false,
    }
}

/// The derives that read a generated type from its group's file and write
/// it there, in the order the type declares its fields.
const STORE: &str = "crate::store::Load, crate::store::Store";

pub fn definition(s: &StructDef) -> String {
    let mut all = Vec::new();
    s.fields.iter().for_each(|f| walk_layouts(&f.2, &mut all));
    let eq = if all.iter().any(|l| matches!(l, Layout::Float)) { "PartialEq" } else { "PartialEq, Eq" };
    let doc = if s.doc.is_empty() { s.name.clone() } else { s.doc.clone() };
    // A plain row a save state can hold a copy of.
    let plain = s.fields.iter().all(|f| plain(&f.2));
    let serde = if plain { ", serde::Serialize, serde::Deserialize" } else { "" };
    let mut lines = vec![
        format!("/// {doc}"),
        format!("#[derive(Clone, Copy, Debug, {eq}{serde}, {STORE})]"),
        format!("pub struct {} {{", s.name),
    ];
    for (n, _, l) in &s.fields {
        if !matches!(l, Layout::Omit) {
            if plain && long_array(l) {
                lines.push("    #[serde(with = \"crate::keyed::array\")]".into());
            }
            lines.extend(shown::mark(&s.name, n).map(|m| format!("    {m}")));
            lines.push(format!("    pub {n}: {},", l.rust()));
        }
    }
    lines.push("}".into());
    let writes: Vec<String> = s
        .fields
        .iter()
        .filter(|f| !matches!(f.2, Layout::Omit))
        .flat_map(|(n, off, l)| write_field(&format!("self.{n}"), &At::Lit(*off), l, 0))
        .map(|w| format!("        {w}"))
        .collect();
    // A row of only pointers is never laid into memory: no `write`.
    if s.memory && !writes.is_empty() {
        lines.extend([
            String::new(),
            format!("impl {} {{", s.name),
            "    /// Its size in the game's memory.".into(),
            format!("    pub const SIZE: usize = 0x{:x};", s.size),
            String::new(),
            "    /// Laid into the game's memory at its fields' offsets (a pointer".into(),
            "    /// field, which the game's code sets itself, is left alone).".into(),
            "    pub fn write(&self, b: &mut [u8]) {".into(),
        ]);
        lines.extend(writes);
        lines.extend(["    }".into(), "}".into()]);
    }
    lines.join("\n")
}

/// The Struct layouts a group's entries use, each once, inner first.
pub fn structs_of(g: &Group) -> Vec<Rc<StructDef>> {
    fn walk(l: &Layout, out: &mut Vec<Rc<StructDef>>, g: &Group) {
        match l {
            Layout::Fixed { inner, .. }
            | Layout::CountedPtr { inner, .. }
            | Layout::Ptr(inner)
            | Layout::PtrOrEmpty(inner)
            | Layout::Opt(inner)
            | Layout::Array { inner, .. }
            | Layout::Keyed { inner, .. } => walk(inner, out, g),
            Layout::Custom { layout, .. } => walk(layout, out, g),
            _ => {}
        }
        if let Layout::Struct(s) = l {
            s.fields.iter().for_each(|f| walk(&f.2, out, g));
            match out.iter().find(|x| x.name == s.name) {
                None => out.push(s.clone()),
                // The manifest's mistake: two uses of one name laid out apart.
                Some(x) if definition(x) != definition(s) => {
                    panic!("{}: two layouts named {}: give their uses one override", g.name, s.name)
                }
                _ => {}
            }
        }
    }
    let mut out = Vec::new();
    g.entries.iter().for_each(|e| walk(&e.layout, &mut out, g));
    out
}

/// The group's module; its values are in the build (`crate::data`): its
/// types, a struct of every entry that `Load` reads from the group's file,
/// its `store::Table` impl with `of(volume)` and `shared()` (the entries
/// alike on every volume say so), and the keyed entries' enum methods.
pub fn render(cx: &Gen, g: &Group) -> Result<String, String> {
    let values: Vec<Rc<Vec<Value>>> = Volume::AMERICAN.iter().map(|&v| cx.extract(g, v)).collect::<Result<_, _>>()?;
    let n = g.entries.len();
    let alike: Vec<bool> = (0..n).map(|i| values.iter().all(|vv| vv[i] == values[0][i])).collect();
    // The data run registers the functions and characters the values use.
    for &v in &Volume::AMERICAN {
        crate::data::group_bytes(cx, g, v)?;
    }
    let mut lines: Vec<String> = vec![
        "// Generated by piney-gen - do not edit. The values are in the build".into(),
        format!("// (`PINEY/TABLES/{}.bin`, plans/build-data.md).", g.name),
        String::new(),
        format!("//! {}", g.doc),
        String::new(),
        "use crate::volume::Volume;".into(),
    ];
    let mut used: Vec<&str> = g
        .entries
        .iter()
        .filter_map(|e| match &e.layout {
            Layout::Keyed { enum_, .. } => Some(*enum_),
            _ => None,
        })
        .collect();
    used.sort();
    used.dedup();
    if !used.is_empty() {
        lines.push(format!("use crate::world::{{{}}};", used.join(", ")));
    }
    let structs = structs_of(g);
    let mut typed: Vec<&str> = structs.iter().filter(|s| s.memory).map(|s| s.name.as_str()).collect();
    typed.sort();
    if !typed.is_empty() {
        lines.push(format!("pub use super::types::{{{}}};", typed.join(", ")));
    }
    lines.push(String::new());
    for s in &structs {
        if !s.memory {
            lines.push(definition(s));
            lines.push(String::new());
        }
    }
    let ty = |e: &crate::manifest::Entry| match &e.layout {
        Layout::Keyed { inner, .. } => format!("&'static [{}]", inner.rust()),
        l => l.rust(),
    };
    lines.push(format!("/// The `{}` group's values for a volume, from the build.", g.name));
    lines.push(format!("#[derive(Clone, Debug, {STORE})]"));
    lines.push(format!("pub struct {} {{", g.rust));
    for (e, &same) in g.entries.iter().zip(&alike) {
        let doc = match (e.doc.is_empty(), same && !matches!(e.layout, Layout::Keyed { .. })) {
            (false, true) => format!("{} Alike on every volume.", e.doc),
            (true, true) => "Alike on every volume.".into(),
            _ => e.doc.to_string(),
        };
        if !doc.is_empty() {
            lines.push(format!("    /// {doc}"));
        }
        lines.extend(shown::mark(g.rust, e.name).map(|m| format!("    {m}")));
        lines.extend(shown::fixed(g.rust, e.name).map(|m| format!("    {m}")));
        lines.push(format!("    pub {}: {},", e.name, ty(e)));
    }
    lines.extend(["}".into(), String::new()]);
    lines.push(format!("impl crate::store::Table for {} {{", g.rust));
    lines.push(format!("    const ID: usize = super::id::{};", g.name.to_uppercase()));
    lines.extend(["}".into(), String::new()]);
    for e in &g.entries {
        let Layout::Keyed { enum_, variants, inner } = &e.layout else { continue };
        lines.push(format!("impl {enum_} {{"));
        if !e.doc.is_empty() {
            lines.push(format!("    /// {}", e.doc));
        }
        lines.push(format!("    pub fn {}(self, v: Volume) -> {} {{", e.name, inner.rust()));
        lines.push("        let k = match self {".into());
        for (k, var) in variants.iter().enumerate() {
            lines.push(format!("            {enum_}::{var} => {k},"));
        }
        lines.push("        };".into());
        lines.push(format!("        of(v).{}[k]", e.name));
        lines.extend(["    }".into(), "}".into(), String::new()]);
    }
    lines.push(format!("/// The volume's {} (read once a run).", g.rust));
    lines.push(format!("pub fn of(v: Volume) -> &'static {} {{", g.rust));
    lines.push(format!("    <{} as crate::store::Table>::of(v)", g.rust));
    lines.extend(["}".into(), String::new()]);
    lines.push("/// The values every volume has alike, from whichever volume's can be had.".into());
    lines.push(format!("pub fn shared() -> &'static {} {{", g.rust));
    lines.push(format!("    <{} as crate::store::Table>::shared()", g.rust));
    lines.push("}".into());
    Ok(lines.join("\n").trim_end_matches('\n').to_string() + "\n")
}

/// `types.rs`: every struct built from Infection's DWARF, written once.
pub fn types_rs(cx: &Gen, groups: &[Group]) -> Result<String, String> {
    let mut out: std::collections::BTreeMap<String, Rc<StructDef>> = Default::default();
    for g in groups {
        for s in structs_of(g) {
            if !s.memory {
                continue;
            }
            if let Some(x) = out.get(&s.name)
                && definition(x) != definition(&s)
            {
                return Err(format!("two layouts named {} ({}): give their uses one override", s.name, g.name));
            }
            out.entry(s.name.clone()).or_insert(s);
        }
    }
    let mut lines = vec![
        "// Generated by piney-gen from Infection's DWARF - do not edit.".to_string(),
        String::new(),
        "//! The game's own structs, as the generated tables hold them: each built".into(),
        "//! from Infection's DWARF once, whichever tables use it.".into(),
        String::new(),
        "use crate::le::Le;".into(),
        String::new(),
    ];
    for s in out.values() {
        lines.push(definition(s));
        lines.push(String::new());
    }
    // The closed sets of functions the tables name (every group rendered).
    {
        let funcs = cx.funcs.borrow();
        for (e, variants) in funcs.iter() {
            lines.push(format!("/// Which function a `{e}` pointer names, by the function's name."));
            lines.push(format!(
                "#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize, {STORE})]"
            ));
            // A group's file names the variant.
            lines.push("#[store(name)]".into());
            lines.push(format!("pub enum {e} {{"));
            for (v, symbol) in variants {
                lines.push(format!("    /// `{symbol}`"));
                lines.push(format!("    {v},"));
            }
            lines.extend(["}".into(), String::new()]);
        }
    }
    Ok(lines.join("\n").trim_end_matches('\n').to_string() + "\n")
}

pub fn mod_rs(groups: &[Group]) -> String {
    let mut lines = vec![
        "// Generated by piney-gen - do not edit.".to_string(),
        String::new(),
        "//! The engine's tables out of each volume's executable, generated by".into(),
        "//! `piney-gen` from its manifest (`crates/piney-gen/src/manifest.rs`;".into(),
        "//! `plans/volumes.md`, \"The generator\"). Each module is one group:".into(),
        "//! `of(volume)` gives that volume's.".into(),
        String::new(),
        "// A float near a constant (1.414214) is the game's number, not the".into(),
        "// constant; an offset keeps its form (`0x0 + i * 0x4`) as the layout has it.".into(),
        "#![allow(clippy::approx_constant, clippy::identity_op)]".into(),
        String::new(),
    ];
    for g in groups {
        lines.push(format!("pub mod {};", g.name));
    }
    lines.push("pub mod made;".into());
    lines.push("pub mod sjis;".into());
    lines.push("pub mod types;".into());
    // The store's groups: the generated ones, then the placement groups.
    let names: Vec<&str> =
        groups.iter().map(|g| g.name).chain(crate::placement::GROUPS.iter().map(|g| g.name)).collect();
    lines.push(String::new());
    lines.push("/// Each group's place in the store (`store::Table::ID`): the generated".into());
    lines.push("/// groups, then the hand-written ones, one list so no two share a place.".into());
    lines.push("pub mod id {".into());
    for (i, name) in names.iter().enumerate() {
        lines.push(format!("    pub const {}: usize = {i};", name.to_uppercase()));
    }
    lines.push("}".into());
    lines.push(String::new());
    lines.push("/// How many groups the store keeps.".into());
    lines.push(format!("pub const GROUPS: usize = {};", names.len()));
    lines.push(String::new());
    lines.push("/// Each group's file, `<name>.bin`, by its place.".into());
    lines.push("pub const NAMES: [&str; GROUPS] = [".into());
    for name in &names {
        lines.push(format!("    \"{name}\","));
    }
    lines.push("];".into());
    // Every group's type, for the check that its Load and Store agree.
    let types: Vec<String> = groups
        .iter()
        .map(|g| format!("{}::{}", g.name, g.rust))
        .chain(crate::placement::GROUPS.iter().map(|g| g.ty.to_string()))
        .collect();
    lines.extend([
        String::new(),
        "/// A group's file read by its type and written again: the same bytes".into(),
        "/// when `Load` and `Store` agree (`store`'s tests).".into(),
        "#[cfg(test)]".into(),
        "pub(crate) fn reload(id: usize, r: &mut crate::store::Reader) -> Vec<u8> {".into(),
        "    fn again<T: crate::store::Load + crate::store::Store>(r: &mut crate::store::Reader) -> Vec<u8> {".into(),
        "        crate::store::to_bytes(&T::load(r).unwrap())".into(),
        "    }".into(),
        "    match id {".into(),
    ]);
    for (name, ty) in names.iter().zip(&types) {
        lines.push(format!("        id::{} => again::<{ty}>(r),", name.to_uppercase()));
    }
    lines.extend(["        _ => unreachable!(\"no group {id}\"),".into(), "    }".into(), "}".into()]);
    lines.join("\n") + "\n"
}

/// `made.rs`: the digest of each volume's tables.
pub fn made_rs(made: &PerVolume<u64>) -> String {
    let mut lines: Vec<String> = [
        "// Generated by piney-gen - do not edit.",
        "",
        "//! The tables this version makes of each volume's disc, as one number",
        "//! (`store::digest`). A build, a disc image's data and the tools' copy",
        "//! keep the number theirs were made by, and are made again when it is",
        "//! another.",
        "",
        "use crate::volume::PerVolume;",
        "",
        "pub const MADE: PerVolume<u64> = PerVolume::new([",
    ]
    .map(String::from)
    .into();
    for (v, made) in made.iter() {
        lines.push(format!("    0x{made:016x}, // {}", v.dir()));
    }
    lines.push("]);".into());
    lines.join("\n") + "\n"
}

/// `sjis.rs`: each non-ASCII character the generated text uses, with its
/// Shift-JIS code, and `encode`.
pub fn sjis_rs(cx: &Gen) -> Result<String, String> {
    let used: Vec<char> = cx.used.borrow().iter().copied().collect();
    let mut lines: Vec<String> = [
        "// Generated by piney-gen - do not edit.",
        "",
        "//! The generated tables hold the game's text as Rust strings; the game",
        "//! draws Shift-JIS. `encode` gives a string's bytes back: ASCII as it",
        "//! is, every other character by the table (each one the tables use).",
        "",
        "/// Where the game's own glyphs sit: U+F0000 + their Shift-JIS code.",
        "const GLYPH_BASE: u32 = 0xf0000;",
        "",
        "/// (character, Shift-JIS code), sorted by character.",
        "static CODES: &[(char, u16)] = &[",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    for c in used {
        let b = text::encode_char(c).ok_or_else(|| format!("{c:?} has no code"))?;
        let code = b.iter().fold(0u32, |a, &x| a << 8 | u32::from(x));
        lines.push(if code > 0xff {
            format!("    ('{c}', 0x{code:04x}),")
        } else {
            format!("    ('{c}', 0x{code:02x}),")
        });
    }
    lines.extend(
        [
            "];",
            "",
            "/// Whether [`encode`] has bytes for all of `s`.",
            "pub fn has(s: &str) -> bool {",
            "    let known = |c: char| c.is_ascii() || c as u32 >= GLYPH_BASE || CODES.binary_search_by_key(&c, |&(k, _)| k).is_ok();",
            "    s.chars().all(known)",
            "}",
            "",
            "/// The game's Shift-JIS bytes of a generated string.",
            "pub fn encode(s: &str) -> Vec<u8> {",
            "    let mut out = Vec::with_capacity(s.len());",
            "    for c in s.chars() {",
            "        if c.is_ascii() {",
            "            out.push(c as u8);",
            "            continue;",
            "        }",
            "        // A glyph of the game's font Unicode does not assign: its code.",
            "        if let Some(code) = (c as u32).checked_sub(GLYPH_BASE) {",
            "            out.extend_from_slice(&(code as u16).to_be_bytes());",
            "            continue;",
            "        }",
            "        let code = CODES.binary_search_by_key(&c, |&(k, _)| k).map(|i| CODES[i].1);",
            "        match code {",
            "            Ok(v) if v > 0xff => out.extend_from_slice(&v.to_be_bytes()),",
            "            Ok(v) => out.push(v as u8),",
            "            Err(_) => out.push(b'?'),",
            "        }",
            "    }",
            "    out",
            "}",
            "",
            "/// Shift-JIS bytes, as a save holds a name, as text: each character by the",
            "/// table, `encode`'s inverse. One it lacks is U+FFFD.",
            "pub fn decode(bytes: &[u8]) -> String {",
            "    let mut out = String::new();",
            "    let mut it = bytes.iter().copied();",
            "    while let Some(b) = it.next() {",
            "        if b.is_ascii() {",
            "            out.push(b as char);",
            "            continue;",
            "        }",
            "        let single = (0xa1..=0xdf).contains(&b);",
            "        let code = if single { u16::from(b) } else { u16::from_be_bytes([b, it.next().unwrap_or(0)]) };",
            "        out.push(CODES.iter().find(|c| c.1 == code).map_or(char::REPLACEMENT_CHARACTER, |c| c.0));",
            "    }",
            "    out",
            "}",
        ]
        .iter()
        .map(|s| s.to_string()),
    );
    Ok(lines.join("\n") + "\n")
}

/// The text as `cargo fmt` leaves it (the workspace's rustfmt.toml).
pub fn rustfmt(text: &str) -> Result<String, String> {
    use std::io::Write;
    let cfg = crate::volume::root().join("rustfmt.toml");
    let mut child = std::process::Command::new("rustfmt")
        .args(["--edition", "2024", "--config-path"])
        .arg(&cfg)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .map_err(|e| format!("rustfmt: {e}"))?;
    let mut stdin = child.stdin.take().unwrap();
    let input = text.to_string();
    let writer = std::thread::spawn(move || stdin.write_all(input.as_bytes()));
    let out = child.wait_with_output().map_err(|e| format!("rustfmt: {e}"))?;
    writer.join().map_err(|_| "rustfmt: the writer panicked")?.map_err(|e| format!("rustfmt: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "rustfmt: {}",
            String::from_utf8_lossy(&out.stderr).chars().take(2000).collect::<String>()
        ));
    }
    String::from_utf8(out.stdout).map_err(|e| format!("rustfmt: {e}"))
}

/// Write `text` to `out`, or with `check` report whether it differs.
pub fn write_or_check(text: &str, out: &Path, check: bool) -> Result<bool, String> {
    if check {
        let same = std::fs::read_to_string(out).map(|t| t == text).unwrap_or(false);
        if same {
            eprintln!("{} is current", out.display());
        } else {
            eprintln!("{} is out of date; run without --check", out.display());
        }
        return Ok(same);
    }
    if let Some(d) = out.parent() {
        std::fs::create_dir_all(d).map_err(|e| format!("{}: {e}", d.display()))?;
    }
    std::fs::write(out, text).map_err(|e| format!("{}: {e}", out.display()))?;
    Ok(true)
}
