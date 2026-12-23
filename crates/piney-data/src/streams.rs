//! The in-engine streams' numbers. Each disc numbers its own streams
//! (`streamTbl`), so the same scene has different numbers: the Chaos Gate's
//! `str7000` is 92 on Japan's Vol. 1, 107 on America's and 113 later. The
//! code names a stream by number; the engine asks for it by name.

use crate::tables::stream;
use crate::volume::Volume;

/// The number of the first stream whose header is `name` (`nameE` in the
/// table of English voices, which numbers them alike), if the disc has it.
pub fn numbered(volume: Volume, name: &str) -> Option<usize> {
    let t = stream::of(volume);
    let lists = if t.lists.is_empty() { t.lists_e } else { t.lists };
    lists.iter().position(|files| {
        let header = files.and_then(|f| f.first()).and_then(|h| h.name);
        header.is_some_and(|h| h == name || h.strip_suffix('E') == Some(name))
    })
}

/// The Chaos Gate's own stream (`str7000`: `str7200`, then `str7300`
/// looping), which `ccSetupGameCtrl` starts with `setupMode` set.
pub fn gate(volume: Volume) -> usize {
    numbered(volume, "str7000").expect("every disc has the Chaos Gate's stream")
}

/// The covers of Ryu's eight books (`str8801` - `str8808`).
pub fn book_covers(volume: Volume) -> std::ops::Range<usize> {
    let first = crate::tables::book::of(volume).cover_stream as usize;
    first..first + 8
}
