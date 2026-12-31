//! "Reply hints": where the mailer asks for a reply, the one of the two that
//! keeps the character's mails coming has a colour. Off, both are the game's
//! white.

use crate::action::Action;
use crate::book::State;
use crate::hook::{Answer, Hook, HookKind, ReplyNamed};
use crate::{Choice, Cx, Kind, Manifest, Rule, Setting};

pub const ID: &str = "reply_hints";

pub static MANIFEST: Manifest = Manifest {
    id: ID,
    name: "Reply hints",
    about: "where a mail asks for a reply, the one that keeps that character's mails coming has a colour",
    on_by_default: false,
    cheat: false,
    carries: false,
    hooks: &[HookKind::ReplyNamed],
    settings: &[
        Setting {
            name: "colour",
            label: "Its colour",
            help: "the colour of the reply that goes on",
            kind: Kind::Choice(&[
                Choice { name: "blue", label: "Blue" },
                Choice { name: "green", label: "Green" },
                Choice { name: "gold", label: "Gold" },
                Choice { name: "red", label: "Red" },
                Choice { name: "violet", label: "Violet" },
            ]),
        },
        Setting {
            name: "friendship",
            label: "The friendlier one too",
            help: "where both replies go on, or neither does, only the one that makes the character like Kite more has the colour; off, both have it or neither",
            kind: Kind::Switch(true),
        },
    ],
};

pub struct ReplyHints;

impl Rule for ReplyHints {
    fn manifest(&self) -> &'static Manifest {
        &MANIFEST
    }

    fn hook(&self, cx: &Cx<'_>, hook: &Hook, _state: &mut State) -> Vec<Action> {
        match hook {
            Hook::ReplyNamed(named) if cx.on && marked(named, cx.switch("friendship")) => {
                vec![Action::Colour(colour(&cx.choice("colour")))]
            }
            _ => Vec::new(),
        }
    }
}

/// Whether the reply is the one to give.
fn marked(named: &ReplyNamed, friendship: bool) -> bool {
    let [first, second] = &named.answers;
    let (this, other) = if named.answer == 0 { (first, second) } else { (second, first) };
    let goes_on = |answer: &Answer| !answer.mails.is_empty();
    match (goes_on(this), goes_on(other)) {
        (goes, others) if goes != others => goes,
        (goes, _) if !friendship || this.friendship == other.friendship => goes,
        _ => this.friendship > other.friendship,
    }
}

fn colour(name: &str) -> [u8; 3] {
    match name {
        "green" => super::upgrade_hints::GREEN,
        "gold" => [128, 104, 32],
        "red" => [128, 56, 48],
        "violet" => [112, 72, 128],
        _ => [48, 96, 128],
    }
}

#[cfg(test)]
mod tests {
    use piney_data::save::SaveData;
    use piney_data::volume::Volume;

    use super::*;
    use crate::{Book, Config};

    fn answer(mails: &[u16], friendship: i32) -> Answer {
        Answer { mails: mails.to_vec(), friendship, ends: mails.is_empty() }
    }

    /// Which of the two replies have a colour, with these lines of settings.
    fn coloured(lines: &[&str], answers: &[Answer; 2]) -> [Option<[u8; 3]>; 2] {
        let (mut book, mut config) = (Book::default(), Config::default());
        for line in lines {
            config.apply_line(&format!("rule reply_hints {line}")).unwrap();
        }
        book.configure(&config);
        [0, 1].map(|answer| {
            let named = ReplyNamed { mail: 86, port: None, answer, answers: answers.clone() };
            let said = book.hook(Volume::Inf, &Hook::ReplyNamed(named), &mut SaveData::new());
            said.into_iter().find_map(|a| if let Action::Colour(rgb) = a { Some(rgb) } else { None })
        })
    }

    #[test]
    fn the_reply_that_goes_on_has_the_colour() {
        let on = "on";
        let blue = Some(colour("blue"));
        assert_eq!(coloured(&[], &[answer(&[], 0), answer(&[87], 0)]), [None, None], "off by default");
        assert_eq!(coloured(&[on], &[answer(&[], 0), answer(&[87], 0)]), [None, blue]);
        assert_eq!(coloured(&[on], &[answer(&[87], 0), answer(&[], 30)]), [blue, None], "however much it is liked");
        let green = [on, "colour green"];
        assert_eq!(coloured(&green, &[answer(&[], 0), answer(&[87], 0)]), [None, Some(colour("green"))]);
    }

    #[test]
    fn of_two_alike_the_friendlier_has_it() {
        let on = "on";
        let alone = [on, "friendship off"];
        let blue = Some(colour("blue"));
        let both = || [answer(&[132], 0), answer(&[131], 10)];
        assert_eq!(coloured(&[on], &both()), [None, blue]);
        assert_eq!(coloured(&alone, &both()), [blue, blue]);
        let neither = || [answer(&[], 20), answer(&[], 0)];
        assert_eq!(coloured(&[on], &neither()), [blue, None]);
        assert_eq!(coloured(&alone, &neither()), [None, None]);
        assert_eq!(coloured(&[on], &[answer(&[99], 10), answer(&[99], 10)]), [blue, blue], "no wrong one");
        assert_eq!(coloured(&[on], &Default::default()), [None, None], "a mod's mail");
    }
}
