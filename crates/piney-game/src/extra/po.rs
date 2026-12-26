//! Translation files as gettext has them (`.po`), which translators' tools
//! read and write: a text of the game's (`msgid`), what is said in its place
//! (`msgstr`), and for one place alone the place before them (`msgctxt`).

use std::fmt::Write;

/// One text of a file.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Entry {
    pub context: Option<String>,
    pub id: String,
    /// Empty while it is not translated.
    pub text: String,
    /// Marked as not sure (`#, fuzzy`), which gettext takes as not there.
    pub fuzzy: bool,
    /// The line of its `msgid`, from 1.
    pub line: usize,
}

/// What cannot be read of a file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fault {
    pub line: usize,
    pub why: String,
}

impl std::fmt::Display for Fault {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "line {}: {}", self.line, self.why)
    }
}

/// Which of an entry's strings goes on in the lines after it.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Part {
    None,
    Context,
    Id,
    Text,
    /// A plural's: no text of the game's has one.
    Passed,
}

/// The entries of `file` but its header, in their order.
pub fn read(file: &str) -> Result<Vec<Entry>, Fault> {
    let mut entries: Vec<Entry> = Vec::new();
    let mut now = Entry::default();
    let mut part = Part::None;
    let mut fuzzy = false;
    for (n, line) in file.trim_start_matches('\u{feff}').lines().enumerate() {
        let fault = |why: String| Fault { line: n + 1, why };
        let line = line.trim();
        if let Some(comment) = line.strip_prefix('#') {
            fuzzy |= comment.strip_prefix(',').is_some_and(|flags| flags.split(',').any(|f| f.trim() == "fuzzy"));
            continue;
        }
        if line.is_empty() {
            continue;
        }
        let (word, string) = match line.find('"') {
            Some(at) => (line[..at].trim_end(), &line[at..]),
            None => return Err(fault(format!("no \"text\" in {line}"))),
        };
        let string = unquote(string).map_err(fault)?;
        // The first word after a text begins the next entry.
        if matches!(word, "msgctxt" | "msgid") && matches!(part, Part::Text | Part::Passed) {
            entries.push(std::mem::take(&mut now));
        }
        part = match word {
            "" if part != Part::None => part,
            "msgctxt" => Part::Context,
            "msgid" => {
                (now.line, now.fuzzy) = (n + 1, std::mem::take(&mut fuzzy));
                Part::Id
            }
            "msgstr" | "msgstr[0]" => Part::Text,
            _ if word == "msgid_plural" || word.starts_with("msgstr[") => Part::Passed,
            "" => return Err(fault("a text that belongs to nothing".into())),
            _ => return Err(fault(format!("{word} is not a word of a translation file"))),
        };
        match part {
            Part::Context => now.context.get_or_insert_default().push_str(&string),
            Part::Id => now.id.push_str(&string),
            Part::Text => now.text.push_str(&string),
            Part::None | Part::Passed => {}
        }
    }
    if part != Part::None {
        entries.push(now);
    }
    entries.retain(|e| !e.id.is_empty());
    Ok(entries)
}

/// What a quoted string says.
fn unquote(string: &str) -> Result<String, String> {
    let inner = string
        .strip_prefix('"')
        .and_then(|s| s.strip_suffix('"'))
        .ok_or_else(|| format!("a text without its last \": {string}"))?;
    let mut out = String::with_capacity(inner.len());
    let mut chars = inner.chars();
    while let Some(c) = chars.next() {
        out.push(match c {
            '\\' => match chars.next() {
                Some('n') => '\n',
                Some('t') => '\t',
                Some('r') => '\r',
                Some(c @ ('"' | '\\')) => c,
                other => return Err(format!("\\{} says nothing here", other.map(String::from).unwrap_or_default())),
            },
            '"' => return Err(format!("a \" inside a text wants a \\ before it: {string}")),
            c => c,
        });
    }
    Ok(out)
}

/// A header, as every file begins: `title` what it is of.
pub fn header(title: &str) -> String {
    let mut out = String::new();
    string(&mut out, "msgid", "");
    let said = [("Project-Id-Version", title), ("Language", ""), ("MIME-Version", "1.0")];
    let kind = [("Content-Type", "text/plain; charset=UTF-8"), ("Content-Transfer-Encoding", "8bit")];
    let lines: Vec<String> = said.iter().chain(&kind).map(|(k, v)| format!("{k}: {v}\n")).collect();
    string(&mut out, "msgstr", &lines.concat());
    out
}

/// An entry to be translated: notes for whoever does it, the places it is
/// at, and the text.
pub fn entry(out: &mut String, notes: &[String], places: &[String], id: &str) {
    out.push('\n');
    for note in notes {
        let _ = writeln!(out, "#. {note}");
    }
    let _ = writeln!(out, "#: {}", places.join(" "));
    string(out, "msgid", id);
    string(out, "msgstr", "");
}

/// `word "text"`, a text of lines a line each.
fn string(out: &mut String, word: &str, text: &str) {
    let _ = write!(out, "{word} ");
    if text.trim_end_matches('\n').contains('\n') {
        out.push_str("\"\"\n");
    }
    if text.is_empty() {
        out.push_str("\"\"\n");
    }
    for line in text.split_inclusive('\n') {
        out.push('"');
        for c in line.chars() {
            match c {
                '\n' => out.push_str("\\n"),
                '\t' => out.push_str("\\t"),
                '\r' => out.push_str("\\r"),
                '"' | '\\' => out.extend(['\\', c]),
                c => out.push(c),
            }
        }
        out.push_str("\"\n");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FILE: &str = r##"# A file
msgid ""
msgstr ""
"Language: xx\n"

#. a note
#: mail.mails.0.title
msgid "Hello!"
msgstr "Hallo!"

#, fuzzy, c-format
#| msgid "Hallo"
msgctxt "mail.mails"
msgid ""
"Two\n"
"lines \"here\""
msgstr "Zwei\nZeilen"
#~ msgid "gone"
#~ msgstr "weg"

msgid "one"
msgid_plural "ones"
msgstr[0] "eins"
msgstr[1] "viele"
msgid "last"
msgstr ""
"##;

    #[test]
    fn a_file_is_read() {
        let entries = read(FILE).unwrap();
        let all: Vec<_> =
            entries.iter().map(|e| (e.context.as_deref(), e.id.as_str(), e.text.as_str(), e.fuzzy, e.line)).collect();
        assert_eq!(
            all,
            [
                (None, "Hello!", "Hallo!", false, 8),
                (Some("mail.mails"), "Two\nlines \"here\"", "Zwei\nZeilen", true, 14),
                (None, "one", "eins", false, 21),
                (None, "last", "", false, 25),
            ]
        );
    }

    #[test]
    fn what_cannot_be_read_says_where() {
        for (file, want) in [
            ("msgid \"a\"\nmsgstr \"b", "line 2: a text without its last \": \"b"),
            ("msgid \"a\"b\"", "line 1: a \" inside a text wants a \\ before it: \"a\"b\""),
            ("\n\"a\"", "line 2: a text that belongs to nothing"),
            ("msgstring \"a\"", "line 1: msgstring is not a word of a translation file"),
            ("msgid a", "line 1: no \"text\" in msgid a"),
            ("msgid \"\\q\"", "line 1: \\q says nothing here"),
        ] {
            assert_eq!(read(file).unwrap_err().to_string(), want);
        }
    }

    /// What is written is read as it was, whatever is in it.
    #[test]
    fn a_text_is_written_and_read() {
        let texts = ["one", "two\nlines", "\"quoted\" \\ and\ttabbed", "ends \n", "\n", " \u{25b3} #Y%E2#W"];
        let mut file = header(".hack//INFECTION");
        for t in texts {
            entry(&mut file, &["a note".into()], &["a.0".into(), "b.1".into()], t);
        }
        let read = read(&file).unwrap();
        assert_eq!(read.iter().map(|e| e.id.as_str()).collect::<Vec<_>>(), texts);
        assert!(read.iter().all(|e| e.text.is_empty() && !e.fuzzy && e.context.is_none()));
        assert!(file.contains("msgid \"\"\n\"two\\n\"\n\"lines\"\nmsgstr \"\"\n"), "{file}");
    }
}
