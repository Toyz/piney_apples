//! Moving around the window without a mouse: a gamepad (the game's own
//! reading, `piney_game::input`, so a DualSense, an Xbox pad and the Steam
//! Deck's controls read alike) or the keyboard. The D-pad or the left
//! stick moves the focus, Cross (A on a Deck or Xbox pad) chooses, Circle
//! (B) goes back, L1 and R1 turn the pages. A direction held repeats.

use std::time::{Duration, Instant};

use piney_controls::{Keyboard, Pads as Source, Tuning};
use piney_input::{Buttons, Raw};

/// What the player asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Up,
    Down,
    Left,
    Right,
    Choose,
    Back,
    PrevPage,
    NextPage,
}

impl Action {
    /// The four that move the focus, and repeat while held.
    fn repeats(self) -> bool {
        matches!(self, Action::Up | Action::Down | Action::Left | Action::Right)
    }

    /// A key, by GPUI's name for it.
    pub fn of_key(key: &str) -> Option<Action> {
        Some(match key {
            "up" => Action::Up,
            "down" => Action::Down,
            "left" => Action::Left,
            "right" => Action::Right,
            "enter" | "space" => Action::Choose,
            "escape" | "backspace" => Action::Back,
            "pageup" => Action::PrevPage,
            "pagedown" => Action::NextPage,
            _ => return None,
        })
    }
}

/// A pad's report as the window reads it: the buttons it holds, the left
/// stick pushed past half way counting as the D-pad. The game's own stick
/// reading has quirks the window does not want (a stick with y exactly
/// centred points down), so the stick is read here by its larger axis.
pub fn held(raw: &Raw) -> Vec<Action> {
    let b = raw.buttons;
    let (x, y) = (i32::from(raw.lx) - 128, i32::from(raw.ly) - 128);
    let stick = (x.abs().max(y.abs()) > 64).then(|| match (x.abs() >= y.abs(), x < 0, y < 0) {
        (true, true, _) => Action::Left,
        (true, false, _) => Action::Right,
        (false, _, true) => Action::Up,
        (false, _, false) => Action::Down,
    });
    [
        (Buttons::UP, Action::Up),
        (Buttons::DOWN, Action::Down),
        (Buttons::LEFT, Action::Left),
        (Buttons::RIGHT, Action::Right),
        (Buttons::CROSS, Action::Choose),
        (Buttons::CIRCLE, Action::Back),
        (Buttons::L1, Action::PrevPage),
        (Buttons::R1, Action::NextPage),
    ]
    .into_iter()
    .filter(|&(bits, _)| b.contains(bits))
    .map(|(_, a)| a)
    .chain(stick)
    .fold(Vec::new(), |mut v, a| {
        if !v.contains(&a) {
            v.push(a);
        }
        v
    })
}

/// The first repeat of a held direction, then the pace after it.
const FIRST_REPEAT: Duration = Duration::from_millis(400);
const REPEAT: Duration = Duration::from_millis(110);

/// Presses from what is held, frame by frame: a new press at once, a held
/// direction again after [`FIRST_REPEAT`] and then every [`REPEAT`].
#[derive(Debug, Default)]
pub struct Repeater {
    /// What was held last time, and when each held direction fires next.
    held: Vec<(Action, Option<Instant>)>,
}

impl Repeater {
    pub fn feed(&mut self, now_held: &[Action], now: Instant) -> Vec<Action> {
        let mut fired = Vec::new();
        let mut next = Vec::with_capacity(now_held.len());
        for &a in now_held {
            let due = match self.held.iter().find(|(h, _)| *h == a) {
                None => {
                    fired.push(a);
                    a.repeats().then_some(now + FIRST_REPEAT)
                }
                Some(&(_, Some(at))) if now >= at => {
                    fired.push(a);
                    Some(now + REPEAT)
                }
                Some(&(_, due)) => due,
            };
            next.push((a, due));
        }
        self.held = next;
        fired
    }

    /// What is held now counts as already pressed: after the game, a
    /// button still down from it does not act in the window.
    pub fn settle(&mut self, now_held: &[Action]) {
        self.held = now_held.iter().map(|&a| (a, None)).collect();
    }
}

/// The pad's buttons newly pressed at each poll: down now and not at the
/// last, or pressed and let go between the two (the pads' tapped). A
/// button held from before is not pressed again.
#[derive(Debug, Default)]
pub struct Presses {
    was: Buttons,
}

impl Presses {
    pub fn feed(&mut self, held: Buttons, tapped: Buttons) -> Buttons {
        let pressed = (held & !self.was) | tapped;
        self.was = held;
        pressed
    }
}

/// The gamepads, read as the game reads them ([`piney_controls::read`],
/// without the player's sensitivity: the pages want the pad as it is),
/// with one difference: a press let go between two polls still counts, so
/// a quick tap is never lost.
pub struct Pads {
    source: Source,
    repeater: Repeater,
    keyboard: Keyboard,
    presses: Presses,
    /// The buttons pressed at the last poll ([`Presses`]).
    pressed: Buttons,
}

impl Pads {
    pub fn new() -> Pads {
        Pads {
            source: Source::new(),
            repeater: Repeater::default(),
            keyboard: Keyboard::default(),
            presses: Presses::default(),
            pressed: Buttons::NONE,
        }
    }

    fn held(&mut self) -> Vec<Action> {
        let mut raw = piney_controls::read(&self.keyboard, Some(&mut self.source), None, &Tuning::default(), None);
        let tapped = self.source.tapped();
        self.pressed = self.presses.feed(raw.buttons, tapped);
        raw.buttons |= tapped;
        held(&raw)
    }

    /// The buttons newly pressed at the last poll, for a row waiting for
    /// one (the press that started the wait is not among them).
    pub fn pressed(&self) -> Buttons {
        self.pressed
    }

    /// This frame's presses.
    pub fn poll(&mut self, now: Instant) -> Vec<Action> {
        let held = self.held();
        self.repeater.feed(&held, now)
    }

    /// Read and dropped: while the game has the pad, the window ignores it.
    pub fn ignore(&mut self) {
        let held = self.held();
        self.repeater.settle(&held);
    }

    /// What the pads have to say for the log: connections, rests learnt.
    pub fn take_notes(&mut self) -> Vec<String> {
        self.source.take_notes()
    }

    /// Every pad, one per line.
    pub fn describe(&self) -> String {
        self.source.describe()
    }
}

/// A page's focus places as rows of items: `rows[i]` items in row `i`.
/// The focus is (row, item). Up and down keep the item where the next row
/// has it, else its last; left from a row's first item leaves the page
/// (None), as does any move on an empty page.
pub fn step(rows: &[usize], at: (usize, usize), a: Action) -> Option<(usize, usize)> {
    let (r, i) = clamp(rows, at)?;
    let in_row = |r: usize| (r, i.min(rows[r].saturating_sub(1)));
    let filled = |r: &usize| rows[*r] > 0;
    match a {
        Action::Up => (0..r).rev().find(filled).map(in_row).or(Some((r, i))),
        Action::Down => (r + 1..rows.len()).find(filled).map(in_row).or(Some((r, i))),
        Action::Left if i == 0 => None,
        Action::Left => Some((r, i - 1)),
        Action::Right => Some((r, (i + 1).min(rows[r] - 1))),
        _ => Some((r, i)),
    }
}

/// `at` moved onto the page's nearest item, None on an empty page.
pub fn clamp(rows: &[usize], at: (usize, usize)) -> Option<(usize, usize)> {
    let r = at.0.min(rows.len().checked_sub(1)?);
    let r = (r..rows.len()).chain((0..r).rev()).find(|&r| rows[r] > 0)?;
    Some((r, at.1.min(rows[r] - 1)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn raw(buttons: Buttons, lx: u8, ly: u8) -> Raw {
        Raw { buttons, lx, ly, ..Raw::default() }
    }

    #[test]
    fn buttons_and_the_stick() {
        assert_eq!(held(&raw(Buttons::CROSS, 128, 128)), [Action::Choose]);
        assert_eq!(held(&raw(Buttons::CIRCLE | Buttons::R1, 128, 128)), [Action::Back, Action::NextPage]);
        // The stick by its larger axis, past half; y centred is not down.
        assert_eq!(held(&raw(Buttons::NONE, 255, 128)), [Action::Right]);
        assert_eq!(held(&raw(Buttons::NONE, 0, 100)), [Action::Left]);
        assert_eq!(held(&raw(Buttons::NONE, 150, 0)), [Action::Up]);
        assert_eq!(held(&raw(Buttons::NONE, 128, 255)), [Action::Down]);
        assert_eq!(held(&raw(Buttons::NONE, 180, 70)), []);
        // The D-pad and the stick the same way count once.
        assert_eq!(held(&raw(Buttons::DOWN, 128, 255)), [Action::Down]);
    }

    #[test]
    fn a_held_direction_repeats() {
        let t0 = Instant::now();
        let at = |ms| t0 + Duration::from_millis(ms);
        let mut r = Repeater::default();
        assert_eq!(r.feed(&[Action::Down], at(0)), [Action::Down]);
        assert_eq!(r.feed(&[Action::Down], at(200)), []);
        assert_eq!(r.feed(&[Action::Down], at(400)), [Action::Down]);
        assert_eq!(r.feed(&[Action::Down], at(450)), []);
        assert_eq!(r.feed(&[Action::Down], at(510)), [Action::Down]);
        // Choose does not repeat; a release and a press is a new press.
        assert_eq!(r.feed(&[Action::Choose], at(600)), [Action::Choose]);
        assert_eq!(r.feed(&[Action::Choose], at(2000)), []);
        assert_eq!(r.feed(&[], at(2010)), []);
        assert_eq!(r.feed(&[Action::Choose], at(2020)), [Action::Choose]);
        // Held through the game: nothing until it is let go and pressed.
        r.settle(&[Action::Choose, Action::Up]);
        assert_eq!(r.feed(&[Action::Choose, Action::Up], at(5000)), []);
        assert_eq!(r.feed(&[], at(5010)), []);
        assert_eq!(r.feed(&[Action::Up], at(5020)), [Action::Up]);
    }

    #[test]
    fn moving_on_a_page() {
        // A button row, an empty row (no banner), four volume rows.
        let rows = [2, 0, 1, 1, 1, 1];
        assert_eq!(step(&rows, (0, 1), Action::Down), Some((2, 0)));
        assert_eq!(step(&rows, (2, 0), Action::Up), Some((0, 0)));
        assert_eq!(step(&rows, (5, 0), Action::Down), Some((5, 0)));
        assert_eq!(step(&rows, (0, 0), Action::Up), Some((0, 0)));
        assert_eq!(step(&rows, (0, 0), Action::Right), Some((0, 1)));
        assert_eq!(step(&rows, (0, 1), Action::Right), Some((0, 1)));
        assert_eq!(step(&rows, (0, 1), Action::Left), Some((0, 0)));
        // Left from a row's first item leaves for the page list.
        assert_eq!(step(&rows, (3, 0), Action::Left), None);
        // A focus left on a row that went away lands on the nearest.
        assert_eq!(clamp(&rows, (1, 0)), Some((2, 0)));
        assert_eq!(clamp(&rows, (9, 3)), Some((5, 0)));
        assert_eq!(clamp(&[0, 0], (0, 0)), None);
        assert_eq!(step(&[], (0, 0), Action::Down), None);
    }

    #[test]
    fn the_keys() {
        assert_eq!(Action::of_key("enter"), Some(Action::Choose));
        assert_eq!(Action::of_key("escape"), Some(Action::Back));
        assert_eq!(Action::of_key("a"), None);
    }
}
