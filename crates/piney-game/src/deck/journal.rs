//! A session-only transcript. Listen where Toyz prepares LineSaid, even when
//! there are no script listeners. Never poll text boxes or consume a hook.
use crate::{
    extra::console,
    sound::{Audio, Hold},
};
use piney_desktop::draw::kanji::Fonts;
use piney_input::Buttons as B;
use piney_render::Overlay;
use std::{cell::RefCell, collections::VecDeque};
use winit::keyboard::KeyCode;

const KEEP: usize = 512;
const MINT: [u8; 3] = [100, 234, 203];
const GOLD: [u8; 3] = [255, 202, 119];
const WHITE: [u8; 3] = [241, 246, 254];
const MUTED: [u8; 3] = [159, 184, 210];

struct Entry {
    when: u64,
    balloon: bool,
    speaker: String,
    body: String,
}
#[derive(Default)]
struct History {
    blanks: u64,
    lines: VecDeque<Entry>,
}
thread_local! {static ACTIVE: RefCell<Option<History>> = const {RefCell::new(None)};}

// The small overlay font is ASCII. Fold common typographic punctuation.
// This preview is for US Infection. Source strings stay intact in the game.
fn plain(s: &str) -> String {
    s.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .map(|c| match c {
            '’' | '‘' => '\'',
            '“' | '”' => '"',
            '–' | '—' => '-',
            '…' => '.',
            ' '..='~' => c,
            _ => '?',
        })
        .collect()
}
pub(crate) fn said(speaker: Option<&str>, text: &str, balloon: bool) {
    ACTIVE.with_borrow_mut(|h| {
        let Some(h) = h else { return };
        let body = plain(text);
        if body.is_empty() {
            return;
        }
        let mut speaker = plain(speaker.unwrap_or_default());
        if speaker.is_empty() {
            speaker = if balloon { "Nearby" } else { "Dialogue" }.into();
        }
        if h.lines.len() == KEEP {
            h.lines.pop_front();
        }
        h.lines.push_back(Entry { when: h.blanks * 1001 / 60000, balloon, speaker, body });
    });
}
fn clock(t: u64) -> String {
    format!("{:02}:{:02}:{:02}", t / 3600, t / 60 % 60, t % 60)
}
#[derive(Default)]
pub(crate) struct Journal {
    pub enabled: bool,
    pub open: bool,
    history: History,
    sound: Option<Hold>,
    last: B,
    pending: B,
    grace: u8,
    releasing: bool,
    filter: usize,
    offset: usize,
    limit: usize,
    page: usize,
    size: (u32, u32),
    rows: Vec<(String, Vec<u8>, [u8; 3])>,
    image: Option<Overlay>,
}
impl Journal {
    pub fn capture<R>(&mut self, blanks: u32, step: impl FnOnce() -> R) -> R {
        if !self.enabled {
            return step();
        }
        struct Reset;
        impl Drop for Reset {
            fn drop(&mut self) {
                ACTIVE.set(None)
            }
        }
        let _reset = Reset;
        ACTIVE.set(Some(std::mem::take(&mut self.history)));
        let r = step();
        self.history = ACTIVE.take().unwrap_or_default();
        self.history.blanks += u64::from(blanks);
        r
    }
    pub fn toggle(&mut self, audio: Option<&Audio>) {
        self.pending = B::NONE;
        self.open = !self.open;
        self.sound = if self.open { audio.map(Audio::hold) } else { None };
        self.offset = 0;
        self.limit = 0;
        self.image = None;
        self.rows.clear();
        self.releasing = true;
    }
    fn scroll(&mut self, by: isize) {
        self.offset = self.offset.saturating_add_signed(by).min(self.limit);
        self.image = None;
    }
    fn tab(&mut self, by: usize) {
        self.filter = (self.filter + by) % 3;
        self.offset = 0;
        self.rows.clear();
        self.image = None;
    }
    pub fn key(&mut self, key: KeyCode) {
        match key {
            KeyCode::ArrowUp => self.scroll(1),
            KeyCode::ArrowDown => self.scroll(-1),
            KeyCode::PageUp => self.scroll(self.page as isize),
            KeyCode::PageDown => self.scroll(-(self.page as isize)),
            KeyCode::ArrowLeft => self.tab(2),
            KeyCode::ArrowRight => self.tab(1),
            KeyCode::Home => self.scroll(self.limit as isize),
            KeyCode::End => self.scroll(-(self.limit as isize)),
            _ => {}
        }
    }
    // Give the second thumb two input samples. A quick solo tap must
    // still reach the game once. Do not delay other buttons or pause play.
    pub fn controls(&mut self, buttons: &mut B, can_open: bool, audio: Option<&Audio>) -> bool {
        let now = *buttons;
        let pair = B::START | B::SELECT;
        let single = now & pair;
        let held = self.last & pair;
        let normal = can_open && !self.open && !self.releasing;
        let eaten = self.pad(now, can_open, audio);
        if eaten || !normal {
            self.pending = B::NONE;
            return eaten;
        }
        if !self.pending.is_empty() {
            if single != self.pending {
                *buttons |= self.pending;
                self.pending = B::NONE;
            } else if self.grace > 0 {
                self.grace -= 1;
                *buttons = now & !pair;
            } else {
                self.pending = B::NONE;
            }
        } else if held.is_empty() && !single.is_empty() && single != pair {
            self.pending = single;
            self.grace = 1;
            *buttons = now & !pair;
        }
        false
    }
    // Run before state/fast-forward mapping. Never pass a closing B press,
    // a page button, or the opening D-pad press through to the game.
    pub fn pad(&mut self, now: B, can_open: bool, audio: Option<&Audio>) -> bool {
        let chord = B::L3 | B::UP;
        let pressed = now & !self.last;
        let pair = B::START | B::SELECT;
        let toggle = (now.contains(chord) && !self.last.contains(chord))
            || (now.contains(pair)
                && !self.last.contains(pair)
                && (self.open || (self.last & pair).is_empty() || !self.pending.is_empty()));
        self.last = now;
        if self.releasing {
            self.releasing = !now.is_empty();
            return true;
        }
        if toggle && (can_open || self.open) {
            self.toggle(audio);
            return true;
        }
        if !self.open {
            return false;
        }
        if pressed.contains(B::CIRCLE) {
            self.toggle(audio)
        } else if pressed.contains(B::LEFT) {
            self.tab(2)
        } else if pressed.contains(B::RIGHT) {
            self.tab(1)
        } else if pressed.contains(B::L1) {
            self.scroll(self.page as isize)
        } else if pressed.contains(B::R1) {
            self.scroll(-(self.page as isize))
        } else if pressed.contains(B::UP) {
            self.scroll(1)
        } else if pressed.contains(B::DOWN) {
            self.scroll(-1)
        }
        true
    }
    pub fn overlay(&mut self, fonts: &Fonts, w: u32, h: u32) -> Option<&Overlay> {
        if !self.open || w < 320 || h < 180 {
            return None;
        }
        if self.size != (w, h) {
            self.size = (w, h);
            self.rows.clear();
            self.image = None
        }
        if self.image.is_some() {
            return self.image.as_ref();
        }
        let scale = (w / 560).min(h / 350).clamp(1, 4);
        let lh = console::PX_LINE * scale;
        let left = 12 * scale;
        let col = left + 84 * scale;
        let shown = ((h - 3 * lh) / lh) as usize;
        self.page = shown.saturating_sub(1).max(1);
        if self.rows.is_empty() {
            for entry in &self.history.lines {
                if (self.filter == 1 && entry.balloon) || (self.filter == 2 && !entry.balloon) {
                    continue;
                }
                let color = if entry.balloon { MINT } else { GOLD };
                let line = format!("{}  >  {}", entry.speaker, entry.body);
                for (i, part) in console::wrap(fonts, line.as_bytes(), w - col - left, scale).into_iter().enumerate() {
                    let stamp = if i == 0 { clock(entry.when) } else { String::new() };
                    self.rows.push((stamp, part, color));
                }
            }
        }
        let total = self.rows.len();
        self.limit = total.saturating_sub(shown);
        self.offset = self.offset.min(self.limit);
        let end = total - self.offset;
        let start = end.saturating_sub(shown);
        let mut panel = Overlay { width: w, height: h, rgba: vec![0; (w as usize) * (h as usize) * 4] };
        for (y, row) in panel.rgba.chunks_exact_mut(w as usize * 4).enumerate() {
            let px = if y as u32 == lh + scale {
                [61, 185, 176, 255]
            } else if y as u32 <= lh || y as u32 >= h - lh {
                [20, 50, 69, 255]
            } else {
                [7, 20, 35, 241]
            };
            for pixel in row.chunks_exact_mut(4) {
                pixel.copy_from_slice(&px);
            }
        }
        let tab = ["ALL", "DIALOGUE", "BUBBLES"][self.filter];
        let count = if total == 0 { String::new() } else { format!("{}-{} / {}", start + 1, end, total) };
        let title = format!("JOURNAL    < {} >    {}    PAUSED", tab, count);
        console::text(fonts, &mut panel, left, scale, title.as_bytes(), WHITE, scale);
        if total == 0 {
            console::text(fonts, &mut panel, left, 2 * lh, b"No lines yet in this view.", MUTED, scale);
        }
        for (i, (stamp, line, color)) in self.rows[start..end].iter().enumerate() {
            let y = lh + lh / 2 + (i as u32) * lh;
            console::text(fonts, &mut panel, left, y, stamp.as_bytes(), MUTED, scale);
            console::text(fonts, &mut panel, col, y, line, *color, scale);
        }
        let help = if w >= 500 * scale {
            b"Up/down: scroll   Left/right: filter   LB/RB: page   B: close".as_slice()
        } else {
            b"Up/down: scroll   B: close".as_slice()
        };
        console::text(fonts, &mut panel, left, h - lh + scale, help, MUTED, scale);
        self.image = Some(panel);
        self.image.as_ref()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn on() -> Journal {
        Journal { enabled: true, ..Default::default() }
    }
    #[test]
    fn lines_are_ordered_timed_and_never_pulled_from_other_sessions() {
        let mut j = on();
        said(None, "unobserved", false);
        let ret = j.capture(60, || {
            said(Some("Alice"), "First\nline", false);
            said(None, "Hi!", true);
            17
        });
        assert_eq!(ret, 17);
        j.capture(1, || {
            said(None, "Hi!", true);
            said(None, "  ", false)
        });
        let v = &j.history.lines;
        assert_eq!(v.len(), 3);
        assert_eq!((v[0].when, v[0].speaker.as_str(), v[0].body.as_str()), (0, "Alice", "First line"));
        assert_eq!((v[1].when, v[1].speaker.as_str(), v[1].balloon), (0, "Nearby", true));
        assert_eq!(v[2].when, 1);
        assert_eq!(clock(3661), "01:01:01");
        let mut off = Journal::default();
        off.capture(2, || said(None, "disabled", false));
        assert!(off.history.lines.is_empty());
        assert!(ACTIVE.with_borrow(Option::is_none));
    }
    #[test]
    fn log_drops_oldest_and_keeps_repeated_real_events() {
        let mut j = on();
        for n in 0..KEEP + 2 {
            j.capture(2, || said(None, &n.to_string(), false))
        }
        assert_eq!(j.history.lines.len(), KEEP);
        assert_eq!(j.history.lines[0].body, "2");
        assert_eq!(j.history.lines[KEEP - 1].body, (KEEP + 1).to_string());
    }
    #[test]
    fn menu_chord_eats_both_buttons_and_preserves_short_solo_taps() {
        for first in [B::START, B::SELECT] {
            let mut j = on();
            let mut b = first;
            assert!(!j.controls(&mut b, true, None));
            assert_eq!(b, B::NONE);
            b = B::START | B::SELECT;
            assert!(j.controls(&mut b, true, None));
            assert!(j.open);
            let mut j = on();
            b = first;
            j.controls(&mut b, true, None);
            b = B::NONE;
            assert!(!j.controls(&mut b, true, None));
            assert_eq!(b, first);
            b = B::NONE;
            assert!(!j.controls(&mut b, true, None));
            assert_eq!(b, B::NONE);
            for (i, expected) in [B::NONE, B::NONE, first, first].into_iter().enumerate() {
                b = first;
                assert!(!j.controls(&mut b, true, None));
                assert_eq!(b, expected, "tick {i}");
            }
        }
    }
    #[test]
    fn open_release_scroll_filter_close_does_not_send_cancel_to_game() {
        let mut j = on();
        let combo = B::L3 | B::UP;
        assert!(!j.pad(B::L3, true, None));
        assert!(j.pad(combo, true, None));
        assert!(j.open);
        assert!(j.pad(combo, true, None));
        assert!(j.pad(B::NONE, true, None));
        j.page = 6;
        j.limit = 7;
        assert!(j.pad(B::L1, true, None));
        assert_eq!(j.offset, 6);
        j.key(KeyCode::PageUp);
        assert_eq!(j.offset, 7);
        assert!(j.pad(B::RIGHT, true, None));
        assert_eq!((j.filter, j.offset), (1, 0));
        assert!(j.pad(B::RIGHT, true, None));
        assert_eq!(j.filter, 1);
        assert!(j.pad(B::CIRCLE, true, None));
        assert!(!j.open);
        assert!(j.pad(B::CIRCLE, true, None));
        assert!(j.pad(B::NONE, true, None));
        assert!(!j.pad(B::CROSS, true, None));
        assert!(!j.pad(combo, false, None));
        assert!(!j.open);
    }
}
