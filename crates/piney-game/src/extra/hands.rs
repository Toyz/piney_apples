//! The player's controls as the rules' button signs want them
//! (docs/port/buttons.md): the key on each button, and whether a pad or the
//! keyboard is played with.

use piney_controls::keyboard::{Bindings, Bound};
use piney_controls::{Keyboard, Pads};
use piney_input::Buttons;
use piney_rules::hook::Button;
use piney_rules::sign::{Hands, Used};

fn bits(b: Button) -> Buttons {
    match b {
        Button::L1 => Buttons::L1,
        Button::R1 => Buttons::R1,
        Button::L2 => Buttons::L2,
        Button::R2 => Buttons::R2,
        Button::Triangle => Buttons::TRIANGLE,
        Button::Circle => Buttons::CIRCLE,
        Button::Cross => Buttons::CROSS,
        Button::Square => Buttons::SQUARE,
    }
}

/// The keys `binds` has, at the keyboard until a pad is used.
pub fn of(binds: &Bindings) -> Hands {
    Hands { used: Used::Keyboard, keys: Button::ALL.map(|b| binds.key(Bound::Button(bits(b))).map(|k| k.label())) }
}

/// What was pressed this frame is what is played with from here on; with
/// both, or neither, it stays. Before anything is, a pad that is there is.
pub fn see(hands: &mut Hands, begun: &mut bool, keyboard: &Keyboard, pads: &Pads) {
    let (typed, pushed) = (keyboard.in_use(), pads.in_use());
    match (typed, pushed) {
        (true, false) => hands.used = Used::Keyboard,
        (false, true) => hands.used = Used::Pad,
        (false, false) if !*begun => hands.used = if pads.any() { Used::Pad } else { Used::Keyboard },
        _ => {}
    }
    *begun |= typed || pushed;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_button_has_its_own_key() {
        let hands = of(&Bindings::DEFAULT);
        let keys = Button::ALL.map(|b| hands.key(b).expect("a key"));
        assert_eq!(keys, ["Q", "W", "1", "2", "S", "X", "Enter", "A"]);
        let none = of(&Bindings::from_fn(|_| None));
        assert!(none.keys.iter().all(Option::is_none));
    }
}
