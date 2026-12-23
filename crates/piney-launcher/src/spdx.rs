//! A licence expression's choices made, as notesy makes them: of what a
//! project offers (`MIT OR Apache-2.0`), the option that asks least is
//! taken; what is joined by `AND` all applies. `build.rs` reads this file
//! too, and is what uses it; it is in the program for its tests.

/// From the one that asks least: any of these asks for its notice at most.
const PERMISSIVE: [&str; 14] = [
    "MIT",
    "Apache-2.0",
    "BSD-2-Clause",
    "BSD-3-Clause",
    "ISC",
    "Zlib",
    "0BSD",
    "MIT-0",
    "Unlicense",
    "BSL-1.0",
    "CC0-1.0",
    "Unicode-3.0",
    "FTL",
    "OFL-1.1",
];

enum Expr {
    /// A licence, with its exception if it has one.
    One(String),
    All(Vec<Expr>),
    Any(Vec<Expr>),
}

impl Expr {
    /// How much it asks: a choice as its least, licences together as their
    /// most.
    fn asks(&self) -> usize {
        match self {
            Expr::One(id) => {
                let id = id.split(' ').next().unwrap_or_default();
                let copyleft = ["MPL", "LGPL", "GPL", "AGPL"].iter().position(|c| id.starts_with(c));
                match (PERMISSIVE.iter().position(|p| *p == id), copyleft) {
                    (Some(k), _) => k,
                    (None, None) => PERMISSIVE.len(),
                    (None, Some(k)) => PERMISSIVE.len() + 1 + k,
                }
            }
            Expr::All(parts) => parts.iter().map(Expr::asks).max().unwrap_or_default(),
            Expr::Any(parts) => parts.iter().map(Expr::asks).min().unwrap_or_default(),
        }
    }

    /// The licences taken, every choice made.
    fn taken(&self) -> Vec<&str> {
        match self {
            Expr::One(id) => vec![id],
            Expr::All(parts) => parts.iter().flat_map(Expr::taken).collect(),
            Expr::Any(parts) => parts.iter().min_by_key(|e| e.asks()).map(Expr::taken).unwrap_or_default(),
        }
    }
}

/// `any := all (OR all)*`, `all := one (AND one)*`, `one := ( any ) | id [WITH id]`.
struct Reader<'a> {
    words: std::iter::Peekable<std::vec::IntoIter<&'a str>>,
}

impl Reader<'_> {
    fn any(&mut self) -> Option<Expr> {
        let mut parts = vec![self.all()?];
        while self.words.next_if(|w| matches!(*w, "OR" | "/")).is_some() {
            parts.push(self.all()?);
        }
        Some(Expr::Any(parts))
    }

    fn all(&mut self) -> Option<Expr> {
        let mut parts = vec![self.one()?];
        while self.words.next_if_eq(&"AND").is_some() {
            parts.push(self.one()?);
        }
        Some(Expr::All(parts))
    }

    fn one(&mut self) -> Option<Expr> {
        match self.words.next()? {
            "(" => {
                let inner = self.any()?;
                self.words.next_if_eq(&")").map(|_| inner)
            }
            ")" | "OR" | "AND" | "WITH" | "/" => None,
            id if self.words.next_if_eq(&"WITH").is_some() => {
                Some(Expr::One(format!("{id} WITH {}", self.words.next()?)))
            }
            id => Some(Expr::One(id.to_string())),
        }
    }
}

/// The licence `offered` is taken under; `offered` itself when it does not
/// read as an expression. `/` is an old spelling of `OR`.
pub fn taken(offered: &str) -> String {
    let spaced = ["(", ")", "/"].iter().fold(offered.to_string(), |s, c| s.replace(c, &format!(" {c} ")));
    let mut r = Reader { words: spaced.split_whitespace().collect::<Vec<_>>().into_iter().peekable() };
    match r.any() {
        Some(e) if r.words.next().is_none() => e.taken().join(" AND "),
        _ => offered.trim().to_string(),
    }
}

/// Whether a licence file is named for a licence that `offered` has and
/// `taken` left (`LICENSE-APACHE`, MIT taken). One named for neither is not
/// (`encoding_rs`'s `LICENSE-WHATWG` is its BSD notice).
pub fn left(file: &str, offered: &str, taken: &str) -> bool {
    let file = file.to_uppercase();
    let names = |expr: &str| {
        let ids = expr
            .split(|c: char| c.is_whitespace() || "()/".contains(c))
            .filter(|w| !matches!(*w, "OR" | "AND" | "WITH" | ""));
        // Boost's is `BSL-1.0` and its file often LICENSE-BOOST.
        let stems = ids.map(|id| if id == "BSL-1.0" { "BOOST" } else { id.split(['-', '.']).next().unwrap_or(id) });
        stems.map(str::to_uppercase).any(|stem| file.contains(&stem))
    };
    names(offered) && !names(taken)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_choice_takes_what_asks_least() {
        for (offered, is) in [
            ("MIT OR Apache-2.0", "MIT"),
            ("Apache-2.0/MIT", "MIT"),
            ("Apache-2.0 / MIT", "MIT"),
            ("Unlicense OR MIT", "MIT"),
            ("Apache-2.0 OR GPL-2.0-only", "Apache-2.0"),
            ("LGPL-2.1-or-later OR MPL-2.0", "MPL-2.0"),
            ("Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT", "MIT"),
            ("Apache-2.0 WITH LLVM-exception", "Apache-2.0 WITH LLVM-exception"),
            ("(MIT OR Apache-2.0) AND Unicode-3.0", "MIT AND Unicode-3.0"),
            ("MIT AND LGPL-2.1-or-later", "MIT AND LGPL-2.1-or-later"),
            ("(broken", "(broken"),
        ] {
            assert_eq!(taken(offered), is);
        }
    }

    #[test]
    fn the_files_of_what_was_left() {
        let whatwg = "(Apache-2.0 OR MIT) AND BSD-3-Clause";
        assert!(left("LICENSE-APACHE", whatwg, &taken(whatwg)));
        assert!(!left("LICENSE-WHATWG", whatwg, &taken(whatwg)));
        assert!(!left("LICENSE-MIT", whatwg, &taken(whatwg)));
        assert!(left("LICENSE-GPLv2", "Apache-2.0 OR GPL-2.0-only", "Apache-2.0"));
        assert!(left("UNLICENSE", "Unlicense OR MIT", "MIT"));
        assert!(!left("LICENSE", "MIT OR Apache-2.0", "MIT"));
    }
}
