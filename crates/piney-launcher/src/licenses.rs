//! What piney apples is built from and under which licences, as `build.rs`
//! gathers it: for the Licenses page, and as one text for the downloads
//! (`--licenses`).

use std::collections::BTreeMap;
use std::fmt::Write as _;

/// A project built into the program.
pub struct Part {
    pub name: &'static str,
    /// Empty for the font.
    pub version: &'static str,
    /// The licence it is offered under, and the one it is taken under
    /// (`spdx.rs`), as SPDX expressions.
    pub offered: &'static str,
    pub license: &'static str,
    /// The library or data inside it with a licence of its own, or empty.
    pub inside: &'static str,
    /// What it is, in its authors' words.
    pub about: &'static str,
    /// Where its source is.
    pub source: &'static str,
    pub authors: &'static str,
    /// Its licence files: each one's name, and its text's place in `TEXTS`.
    texts: &'static [(&'static str, usize)],
}

include!(concat!(env!("OUT_DIR"), "/licenses.rs"));

/// What stands over the list, on the page and in the file.
pub const INTRO: &str = "piney apples' own code is free software, under the MIT or the Apache 2.0 license, whichever you prefer. The art of its city of Lia Fail is not: it may be used only in piney apples and its forks, with credit. The projects below are built into it, each under its own license; where one offers a choice, the license that asks least is taken.";

impl Part {
    /// Its name and version.
    pub fn title(&self) -> String {
        format!("{} {}", self.name, self.version).trim_end().to_string()
    }

    pub fn texts(&self) -> impl Iterator<Item = (&'static str, &'static str)> {
        self.texts.iter().map(|&(file, k)| (file, TEXTS[k]))
    }

    /// Whether `query` is in its name, its licence or what is inside it.
    pub fn matches(&self, query: &str) -> bool {
        let q = query.trim().to_lowercase();
        [self.name, self.license, self.offered, self.inside].iter().any(|s| s.to_lowercase().contains(&q))
    }

    /// A line on the choice it offered, if it did.
    pub fn choice(&self) -> Option<String> {
        (self.offered != self.license).then(|| format!("Offered under {}, taken under {}", self.offered, self.license))
    }
}

/// A licence with the number of parts under it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Share {
    /// None: every licence without a share of its own.
    pub license: Option<&'static str>,
    pub parts: usize,
}

impl Share {
    /// Whether it asks for more than its notice kept: the MPL's changed
    /// files published, the LGPL's source on offer, the city's art used only
    /// here.
    pub fn asks_more(self) -> bool {
        self.license.is_some_and(|l| ["GPL", "MPL", "Lia Fail"].iter().any(|c| l.contains(c)))
    }
}

/// How many licences have a share of their own, those that ask for more
/// than a notice apart: they always have one.
const NAMED: usize = 4;

/// The parts by the licence they are taken under, the most used first, the
/// rest together at the end.
pub fn shares() -> Vec<Share> {
    let mut counts: BTreeMap<&'static str, usize> = BTreeMap::new();
    for p in PARTS {
        *counts.entry(p.license).or_default() += 1;
    }
    let mut all: Vec<Share> = counts.into_iter().map(|(l, parts)| Share { license: Some(l), parts }).collect();
    all.sort_by_key(|s| std::cmp::Reverse(s.parts));
    let (mut named, mut rest) = (Vec::new(), 0);
    for (k, s) in all.into_iter().enumerate() {
        if k < NAMED || s.asks_more() {
            named.push(s);
        } else {
            rest += s.parts;
        }
    }
    named.extend((rest > 0).then_some(Share { license: None, parts: rest }));
    named
}

/// All of it as one text: the list, then each licence text once under the
/// names of those it covers.
pub fn whole() -> String {
    let mut s = format!("{INTRO}\n\nThe source of piney apples: {}\n\n", crate::report::REPO);
    for p in PARTS {
        let _ = writeln!(s, "{}\n    License: {}\n    Source: {}", p.title(), p.license, p.source);
        if let Some(choice) = p.choice() {
            let _ = writeln!(s, "    {choice}");
        }
        if !p.inside.is_empty() {
            let _ = writeln!(s, "    Has inside it: {}", p.inside);
        }
        if !p.authors.is_empty() {
            let _ = writeln!(s, "    By: {}", p.authors);
        }
    }
    for (k, text) in TEXTS.iter().enumerate() {
        let of: Vec<String> = PARTS.iter().filter(|p| p.texts.iter().any(|t| t.1 == k)).map(Part::title).collect();
        let _ = write!(s, "\n{}\n{}\n\n{text}\n", "=".repeat(78), of.join(", "));
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    fn part(name: &str) -> &'static Part {
        PARTS.iter().find(|p| p.name == name).unwrap_or_else(|| panic!("{name} is not listed"))
    }

    #[test]
    fn everything_built_in_has_its_text_and_its_source() {
        assert!(PARTS.len() > 200, "{}", PARTS.len());
        for p in PARTS {
            assert!(!p.license.is_empty() && p.source.starts_with("http"), "{}", p.title());
            assert!(p.texts().next().is_some() && p.texts().all(|(_, t)| t.len() > 100), "{}", p.title());
        }
        assert!(PARTS.iter().all(|p| !p.name.starts_with("piney")), "the workspace's own crates are not listed");
        assert!(part("gpui").license.contains("Apache-2.0"));
        assert!(part("The city of Lia Fail").texts().any(|(_, t)| t.contains("may not be used anywhere else")));
        assert!(part("Fira Sans").texts().any(|(_, t)| t.contains("SIL OPEN FONT LICENSE")));
        assert!(part("libwebp-sys2").texts().any(|(_, t)| t.contains("Google")), "libwebp's own notice");
        // Offered MIT or Apache-2.0: MIT's file alone.
        assert_eq!(part("serde").texts().map(|(f, _)| f).collect::<Vec<_>>(), ["LICENSE-MIT"]);
        assert_eq!((part("serde").offered, part("serde").license), ("MIT OR Apache-2.0", "MIT"));
        assert!(part("encoding_rs").texts().any(|(f, _)| f == "LICENSE-WHATWG"), "a notice its name does not say");
    }

    /// A GPL or LGPL text belongs to a part that says so: one that comes in
    /// with an update is named here before it is on the page unremarked.
    #[test]
    fn copyleft_is_named() {
        for p in PARTS {
            let gnu =
                p.texts().any(|(_, t)| t.trim_start().starts_with("GNU ") || t.contains("GENERAL PUBLIC LICENSE\n"));
            assert!(!gnu || p.license.contains("GPL"), "{} has a GNU licence", p.title());
        }
        // KDE's protocol files, compiled in on Linux: the LGPL's own text.
        if cfg!(target_os = "linux") {
            assert!(
                part("wayland-protocols-plasma").texts().any(|(_, t)| t.contains("GNU LESSER GENERAL PUBLIC LICENSE"))
            );
        }
    }

    #[test]
    fn the_shares_are_all_of_it() {
        let shares = shares();
        assert_eq!(shares.iter().map(|s| s.parts).sum::<usize>(), PARTS.len());
        assert_eq!(shares[0].license, Some("MIT"));
        // However few are under it, a licence that asks for more is named.
        let mut more = PARTS.iter().filter(|p| p.license.contains("GPL") || p.license.contains("MPL"));
        assert!(more.all(|p| shares.iter().any(|s| s.license == Some(p.license) && s.asks_more())));
    }

    #[test]
    fn the_file_has_every_part_and_every_text() {
        let all = whole();
        assert!(PARTS.iter().all(|p| all.contains(&p.title()) && all.contains(p.source)));
        assert!(TEXTS.iter().all(|t| all.contains(t)));
    }
}
