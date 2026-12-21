//! The one recorder behind the harnesses' traces (the desktop's `ccAnm`
//! calls, the data screen, the name entry, the demo's data load, the top
//! page): kept in a `thread_local!`, it records only between `start` and
//! `stop`, and builds an entry only while it records.

use std::cell::RefCell;

pub struct Recorder<T>(RefCell<Option<Vec<T>>>);

impl<T> Default for Recorder<T> {
    fn default() -> Self {
        Recorder::new()
    }
}

impl<T> Recorder<T> {
    pub const fn new() -> Self {
        Recorder(RefCell::new(None))
    }

    /// Start recording, dropping anything recorded before.
    pub fn start(&self) {
        *self.0.borrow_mut() = Some(Vec::new());
    }

    /// Stop recording and return the entries.
    pub fn stop(&self) -> Vec<T> {
        self.0.borrow_mut().take().unwrap_or_default()
    }

    /// The entries so far, still recording.
    pub fn take(&self) -> Vec<T> {
        self.0.borrow_mut().as_mut().map(std::mem::take).unwrap_or_default()
    }

    pub fn is_on(&self) -> bool {
        self.0.borrow().is_some()
    }

    /// Record `entry()` while recording.
    pub fn record(&self, entry: impl FnOnce() -> T) {
        if let Some(v) = self.0.borrow_mut().as_mut() {
            v.push(entry());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn records_only_between_start_and_stop() {
        let r = Recorder::new();
        r.record(|| 1);
        r.start();
        r.record(|| 2);
        assert_eq!(r.take(), [2]);
        r.record(|| 3);
        assert_eq!(r.stop(), [3]);
        r.record(|| 4);
        assert!(!r.is_on() && r.stop().is_empty());
    }
}
