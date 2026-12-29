//! `--export-tables`: the numbers, switches and names of the discs' tables as
//! TOML files, a folder a disc and a file a group, in which every value stands
//! at the place a mod's own `tables` folder names it by (docs/port/tables.md).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use piney_data::edits::Node;
use piney_data::store;
use piney_data::tables::NAMES;
use piney_data::volume::Volume;
use piney_data::words::Step;

use super::export::{Exported, put};

/// How long a line may be before what is on it is a table of its own.
const LINE: usize = 100;

/// The tables of `discs`, which are in use, into `dir`. A file there already
/// is left alone.
pub fn export(discs: &[PathBuf], dir: &Path) -> Result<Exported, String> {
    let mut done = Exported { what: "tables", written: 0, kept: 0 };
    // One of a volume, whichever region's; two copies of it say the same.
    let mut volumes = BTreeMap::new();
    for path in discs {
        let v = crate::open_disc(path).and_then(|mut d| d.volume());
        let v = v.map_err(|e| format!("{}: {e}", path.display()))?;
        volumes.insert(v.id(), v);
    }
    for v in volumes.into_values() {
        let own = dir.join(v.dir());
        std::fs::create_dir_all(&own).map_err(|e| format!("{}: {e}", own.display()))?;
        for name in NAMES {
            let Some(read) = store::seen(v, name, false) else { continue };
            let node = read.map_err(|e| e.to_string())?;
            let new = put(&own.join(format!("{name}.toml")), || page(v, name, &node).into_bytes())?;
            *(if new { &mut done.written } else { &mut done.kept }) += 1;
        }
    }
    Ok(done)
}

/// The group `name` as a file.
fn page(v: Volume, name: &str, node: &Node) -> String {
    let mut out = format!(
        "# {name}: as the disc of {v} has it. A mod says what differs and no more: copy the lines\n\
         # you change, with the [heading] over them, into a file of its folder tables. What is\n\
         # here is the game's: do not hand it on.\n"
    );
    table(&mut out, name, node, None);
    out
}

/// `node`, which has something under it, as the table `place`: first what goes
/// on a line each, then the rest as tables of their own.
fn table(out: &mut String, place: &str, node: &Node, note: Option<&str>) {
    let Node::Under(all) = node else { return };
    let list = matches!(all.first(), Some((Step::Row(_), _)));
    let lines: Vec<Option<String>> = all.iter().map(|(step, n)| line(*step, n)).collect();
    // The rows of a list look alike: all on lines, or none that has parts.
    let alike = !list || lines.iter().all(Option::is_some);
    let (own, rest): (Vec<_>, Vec<_>) =
        all.iter().zip(lines).partition(|((_, n), line)| line.is_some() && (alike || !matches!(n, Node::Under(_))));
    if !own.is_empty() || rest.is_empty() {
        out.push_str(&format!("\n[{place}]"));
        out.extend(note.map(|n| format!(" # {n}")));
        out.push('\n');
        own.into_iter().filter_map(|(_, line)| line).for_each(|line| {
            out.push_str(&line);
            out.push('\n');
        });
    }
    for ((step, n), _) in rest {
        table(out, &format!("{place}.{step}"), n, called(n).as_deref());
    }
}

/// `node` with its key, if that is short enough to read.
fn line(step: Step, node: &Node) -> Option<String> {
    match node {
        Node::Nothing => Some(format!("# {step}: nothing here")),
        Node::Under(all) if all.is_empty() => Some(format!("# {step}: a list with nothing in it")),
        // A text is on one line however long it is.
        Node::Under(_) => Some(format!("{step} = {}", within(node)?)).filter(|l| l.len() <= LINE),
        _ => Some(format!("{step} = {}", within(node)?)),
    }
}

/// `node` as a value. None with nothing somewhere in it, which TOML has no
/// word for.
fn within(node: &Node) -> Option<String> {
    Some(match node {
        Node::Nothing => return None,
        Node::Whole(n) => bits(*n).unwrap_or_else(|| n.to_string()),
        Node::Fraction(n) if n.is_finite() => format!("{n:?}"),
        Node::Fraction(n) if n.is_nan() => "nan".into(),
        Node::Fraction(n) => if *n > 0.0 { "inf" } else { "-inf" }.into(),
        Node::Switch(on) => on.to_string(),
        Node::Text(t) | Node::Name(t) => quoted(t),
        Node::Under(all) if all.is_empty() => return None,
        Node::Under(all) if all.iter().all(|(step, _)| matches!(step, Step::Row(_))) => {
            format!("[{}]", all.iter().map(|(_, n)| within(n)).collect::<Option<Vec<_>>>()?.join(", "))
        }
        Node::Under(all) => {
            let parts = all.iter().map(|(step, n)| Some(format!("{step} = {}", within(n)?)));
            format!("{{ {} }}", parts.collect::<Option<Vec<_>>>()?.join(", "))
        }
    })
}

/// A whole number that is a fraction's bits, as that fraction: a round one,
/// which no count, flag or colour comes near.
fn bits(n: i64) -> Option<String> {
    let bits = u32::try_from(n).ok().or_else(|| i32::try_from(n).ok().map(|n| n as u32))?;
    let n = f32::from_bits(bits);
    let round = (1e-4..1e7).contains(&n.abs());
    Some(format!("{n:?}")).filter(|s| round && s.trim_start_matches('-').len() <= 7)
}

fn quoted(text: &str) -> String {
    let mut out = String::from('"');
    for c in text.chars() {
        match c {
            '"' | '\\' => out.extend(['\\', c]),
            '\n' => out.push_str("\\n"),
            c if c.is_control() => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// What a row is called: the first text of its own.
fn called(node: &Node) -> Option<String> {
    let Node::Under(all) = node else { return None };
    let text = all.iter().find_map(|part| match part {
        (Step::Name(_), Node::Text(t)) => Some(t.trim()).filter(|t| !t.is_empty()),
        _ => None,
    })?;
    let line = text.lines().next()?;
    Some(line.chars().take(40).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use piney_data::edits::use_edits;
    use piney_data::store::has_tables;
    use piney_mods::Tables;

    /// Whatever the export writes is a mod's `tables` folder, and as one it
    /// changes nothing: every value stands at the place it is read from.
    #[test]
    fn an_export_is_a_mods_tables_and_changes_nothing() {
        let dir = std::env::temp_dir().join(format!("piney-export-tables-{}", std::process::id()));
        for v in Volume::PLAYED.into_iter().filter(|v| has_tables(*v)) {
            let own = dir.join(v.dir());
            std::fs::create_dir_all(&own).unwrap();
            let mut count = 0;
            for name in NAMES {
                let Some(node) = store::seen(v, name, false) else { continue };
                std::fs::write(own.join(format!("{name}.toml")), page(v, name, &node.unwrap())).unwrap();
                count += 1;
            }
            assert!(count > 20, "{v}: {count} groups");
            let mut edit = Default::default();
            Tables::read(&dir).unwrap().put(v, "export", &mut edit);
            use_edits(v, edit);
            for name in NAMES {
                let Some(own) = store::seen(v, name, false) else { continue };
                assert!(store::seen(v, name, true).unwrap().unwrap() == own.unwrap(), "{v}: {name}");
            }
            use_edits(v, Default::default());
            std::fs::remove_dir_all(&own).unwrap();
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_table_reads_as_it_is_written() {
        let row = |i, n| (Step::Row(i), n);
        let field = |s, n| (Step::Name(s), n);
        let item = |name, price| {
            Node::Under(vec![
                field("name", Node::Text(name)),
                field("price", Node::Whole(price)),
                field("mate", Node::Nothing),
                field("drops", Node::Under(vec![row(0, Node::Whole(1)), row(1, Node::Whole(2))])),
            ])
        };
        let node = Node::Under(vec![
            field("size", Node::Whole(0x3f80_0000)),
            field("flag", Node::Whole(0x0100_0000)),
            field("colour", Node::Whole(0x4040_4040)),
            field("none", Node::Under(vec![])),
            field("words", Node::Under((0..30).map(|i| row(i, Node::Text("Aura"))).collect())),
            field("items", Node::Under(vec![row(0, item("A \"b\"\nc", 5)), row(1, item("", -6))])),
        ]);
        let mut out = String::new();
        table(&mut out, "t", &node, None);
        let words: String = (0..30).map(|i| format!("{i} = \"Aura\"\n")).collect();
        let out = out.replace(&words, "...\n");
        let want = r#"
[t]
size = 1.0
flag = 16777216
colour = 1077952576
# none: a list with nothing in it

[t.words]
...

[t.items.0] # A "b"
name = "A \"b\"\nc"
price = 5
# mate: nothing here
drops = [1, 2]

[t.items.1]
name = ""
price = -6
# mate: nothing here
drops = [1, 2]
"#;
        assert_eq!(out, want);
    }
}
