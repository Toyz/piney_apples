//! A keyboard key a pad's button can be put on: a letter, a digit, a mark
//! or one of the named keys, by what is printed on it (the layout's, so a
//! player presses the key they read). The file and the launcher name it
//! as GPUI does (`z`, `1`, `enter`, `up`), a mark by a word (`minus`);
//! the game finds it from winit's key ([`super::events`]).

/// The named keys that can be bound.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Named {
    Space,
    Enter,
    Backspace,
    Tab,
    Up,
    Down,
    Left,
    Right,
    Home,
    End,
    PageUp,
    PageDown,
    Insert,
    Delete,
    Shift,
    Control,
    /// The function keys but F1 (the console's) and F11 (fullscreen).
    F2,
    F3,
    F4,
    F5,
    F6,
    F7,
    F8,
    F9,
    F10,
    F12,
}

impl Named {
    const ALL: [(Named, &'static str, &'static str); 26] = [
        (Named::Space, "space", "Space"),
        (Named::Enter, "enter", "Enter"),
        (Named::Backspace, "backspace", "Backspace"),
        (Named::Tab, "tab", "Tab"),
        (Named::Up, "up", "Up arrow"),
        (Named::Down, "down", "Down arrow"),
        (Named::Left, "left", "Left arrow"),
        (Named::Right, "right", "Right arrow"),
        (Named::Home, "home", "Home"),
        (Named::End, "end", "End"),
        (Named::PageUp, "pageup", "Page Up"),
        (Named::PageDown, "pagedown", "Page Down"),
        (Named::Insert, "insert", "Insert"),
        (Named::Delete, "delete", "Delete"),
        (Named::Shift, "shift", "Shift"),
        (Named::Control, "control", "Ctrl"),
        (Named::F2, "f2", "F2"),
        (Named::F3, "f3", "F3"),
        (Named::F4, "f4", "F4"),
        (Named::F5, "f5", "F5"),
        (Named::F6, "f6", "F6"),
        (Named::F7, "f7", "F7"),
        (Named::F8, "f8", "F8"),
        (Named::F9, "f9", "F9"),
        (Named::F10, "f10", "F10"),
        (Named::F12, "f12", "F12"),
    ];
}

/// The marks that can be bound, and their words in the file.
const MARKS: [(char, &str); 10] = [
    ('-', "minus"),
    ('=', "equal"),
    ('[', "bracketleft"),
    (']', "bracketright"),
    ('\\', "backslash"),
    (';', "semicolon"),
    ('\'', "quote"),
    (',', "comma"),
    ('.', "period"),
    ('/', "slash"),
];

/// A bindable key.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Keycap {
    /// A lower-case letter, a digit or one of the marks.
    Char(char),
    Named(Named),
}

impl Keycap {
    /// The key a character names, if it can be bound (a capital is its
    /// letter).
    pub fn of_char(c: char) -> Option<Keycap> {
        let c = c.to_ascii_lowercase();
        (c.is_ascii_lowercase() || c.is_ascii_digit() || MARKS.iter().any(|&(m, _)| m == c)).then_some(Keycap::Char(c))
    }

    /// A key by its name in the file or GPUI's for it; `none` and the
    /// empty name are no key.
    pub fn parse(name: &str) -> Option<Option<Keycap>> {
        let name = name.trim();
        if name.is_empty() || name.eq_ignore_ascii_case("none") {
            return Some(None);
        }
        let lower = name.to_ascii_lowercase();
        if let Some(&(n, ..)) = Named::ALL.iter().find(|(_, word, _)| *word == lower) {
            return Some(Some(Keycap::Named(n)));
        }
        if let Some(&(c, _)) = MARKS.iter().find(|(_, word)| *word == lower) {
            return Some(Some(Keycap::Char(c)));
        }
        let mut chars = name.chars();
        match (chars.next(), chars.next()) {
            (Some(c), None) => Keycap::of_char(c).map(Some),
            _ => None,
        }
    }

    /// Its name in the file.
    pub fn name(self) -> String {
        match self {
            Keycap::Named(n) => Named::ALL.iter().find(|(k, ..)| *k == n).map_or("", |(_, w, _)| w).to_string(),
            Keycap::Char(c) => {
                MARKS.iter().find(|(m, _)| *m == c).map_or_else(|| c.to_string(), |(_, w)| w.to_string())
            }
        }
    }

    /// As a player reads it: `Z`, `1`, `-`, `Enter`, `Up arrow`.
    pub fn label(self) -> String {
        match self {
            Keycap::Named(n) => Named::ALL.iter().find(|(k, ..)| *k == n).map_or("", |(.., l)| l).to_string(),
            Keycap::Char(c) => c.to_ascii_uppercase().to_string(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_round_trip() {
        for name in ["z", "1", "minus", "backslash", "enter", "up", "pagedown", "shift", "control", "f5", "f12"] {
            let k = Keycap::parse(name).unwrap().unwrap();
            assert_eq!(k.name(), name);
        }
        // GPUI's keys: a mark as itself, a capital as its letter.
        assert_eq!(Keycap::parse("-"), Some(Some(Keycap::Char('-'))));
        assert_eq!(Keycap::parse("Z"), Some(Some(Keycap::Char('z'))));
        assert_eq!(Keycap::parse("none"), Some(None));
        assert_eq!(Keycap::parse("escape"), None);
        assert_eq!(Keycap::parse("`"), None, "the console's key");
        assert_eq!(Keycap::parse("f11"), None);
        assert_eq!(Keycap::parse("f1"), None, "the console's key");
        assert_eq!(Keycap::parse("F5"), Some(Some(Keycap::Named(Named::F5))));
        assert_eq!(Keycap::Char('z').label(), "Z");
        assert_eq!(Keycap::Named(Named::Up).label(), "Up arrow");
    }
}
