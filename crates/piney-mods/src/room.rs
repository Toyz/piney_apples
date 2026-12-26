//! How much a call may hand over, in its actions and in what `this` keeps
//! together: the same in both languages. A language's own bounds are on what
//! it holds, and a list that is in itself twice, and that one again, is
//! small there and without end written out.

/// The most values: each of a list's or a table's is one, and it itself.
pub(crate) const VALUES: usize = 10_000;

/// The most text, in bytes.
pub(crate) const TEXT: usize = 1 << 20;

/// How deep in lists and tables a value may be.
const DEEP: usize = 32;

/// What is left of it in the call under way.
pub(crate) struct Room {
    values: usize,
    text: usize,
}

impl Default for Room {
    fn default() -> Room {
        Room { values: VALUES, text: TEXT }
    }
}

impl Room {
    /// Room for a value, `deep` lists and tables down.
    pub fn value(&mut self, deep: usize) -> Result<(), String> {
        if deep > DEEP {
            return Err("tables too deep, or one in itself".into());
        }
        self.values = self.values.checked_sub(1).ok_or_else(|| format!("more than {VALUES} values"))?;
        Ok(())
    }

    /// `s`, if there is room for it.
    pub fn text(&mut self, s: &str) -> Result<String, String> {
        self.text = self.text.checked_sub(s.len()).ok_or_else(|| format!("more than {TEXT} bytes of text"))?;
        Ok(s.to_string())
    }
}
