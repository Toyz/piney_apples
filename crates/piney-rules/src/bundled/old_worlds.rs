//! "Old Worlds": the port's mail from Helba (docs/engine/desktop.md, "The
//! port's own mail"). On Infection it arrives new with the new game's
//! first mails, straight after Yasuhiko's (mail 4), so the mailer lists it
//! below CC Corporation's two; on the later volumes a new game finds it in
//! the box already read, as carried from the game before, and a save
//! carried in has it read if the game before never sent it (a save from
//! the PS2). On by default.

use crate::action::{Action, Order};
use crate::book::{Book, Legacy, State};
use crate::hook::{Hook, HookKind};
use crate::mail::MailText;
use crate::{Cx, Manifest, Rule};
use piney_data::volume::{Game, Region};

pub const ID: &str = "old_worlds";

/// The mail's key.
pub const HELBA: &str = "helba";

/// The slot 0.1.13 and before put it in, the save's last.
pub const LEGACY_SLOT: u16 = 511;

/// Yasuhiko's mail, which Infection's event 1 sends first.
const YASUHIKO: i16 = 4;

/// Helba's photo in `PhotName` (her mails' `fromNo`).
const HELBA_PHOTO: i32 = 17;

pub static MANIFEST: Manifest = Manifest {
    id: ID,
    name: "Helba's mail",
    about: "a new game gets one more mail, from Helba, about this port (Old Worlds); off, none arrives, and one already in the box stays",
    on_by_default: true,
    cheat: false,
    carries: true,
    hooks: &[HookKind::GameStarted, HookKind::MailSent],
    settings: &[],
};

pub struct OldWorlds;

/// The body, as the game's mails are laid out.
const LINES: &[&str] = &[
    "",
    "So, you have logged in again.",
    "Not through a plugin this time.",
    "",
    "I remember the old way. A world",
    "held together by #YBIOS dumps#W,",
    "#YGS plugins#W and #Yspeedhacks#W.",
    "A world that went black at every",
    "Chaos Gate and called it",
    "\"a known issue.\"",
    "",
    "They turned the #YEE Cyclerate#W up",
    "until the sky itself flickered,",
    "then told the Board it was",
    "\"perfect, 60 fps, no bugs.\"",
    "",
    "They were emulating a dream of",
    "\"The World.\" Badly.",
    "",
    "This one is not emulated.",
    "It was rewritten, line by line,",
    "by someone who read all of it.",
    "",
    "Try not to break it.",
    "",
    "Press #YF#W to pay respects to the",
    "GS plugin.",
    "",
    "...I will be watching.",
    "",
];

/// The same for a Japanese disc, whose lines take 20 characters.
const LINES_JP: &[&str] = &[
    "",
    "またログインしたのね。",
    "今度はプラグインを通さずに。",
    "",
    "昔のやり方は覚えているわ。",
    "#YBIOSの吸い出し#Wと#YGSプラグイン#W、",
    "#Yスピードハック#Wで",
    "つなぎとめられた世界。",
    "カオスゲートをくぐるたびに",
    "真っ暗になり、それを",
    "「既知の問題」と呼んだ世界。",
    "",
    "空がちらつくまで",
    "#YEEサイクルレート#Wを上げて、",
    "掲示板にはこう書いてあった。",
    "「完璧。60fps。バグなし」",
    "",
    "彼らがエミュレートしたのは",
    "『The World』の夢。",
    "それも、下手にね。",
    "",
    "この世界は",
    "エミュレーションではない。",
    "一行ずつ、書き直されたもの。",
    "そのすべてを読んだ者の手で。",
    "",
    "壊さないようにね。",
    "",
    "GSプラグインを弔うなら",
    "#YF#Wを押して。",
    "",
    "……見ているわ。",
    "",
];

/// The slot Helba's mail was given in this save, if it has one.
pub fn slot(book: &Book) -> Option<u16> {
    book.state(ID).and_then(|s| s.mail_slot(HELBA))
}

/// The mail.
pub fn mail(region: Region) -> MailText {
    MailText {
        title: region.pick("Old Worlds", "古い世界").into(),
        from: region.pick("Helba", "ヘルバ").into(),
        photo: HELBA_PHOTO,
        picture: None,
        lines: region.pick(LINES, LINES_JP).iter().map(|l| l.to_string()).collect(),
        replies: Vec::new(),
    }
}

fn deliver(cx: &Cx<'_>, read: bool, order: Order) -> Vec<Action> {
    vec![Action::Deliver { key: HELBA.into(), mail: mail(cx.volume.region()), read, order }]
}

impl Rule for OldWorlds {
    fn manifest(&self) -> &'static Manifest {
        &MANIFEST
    }

    fn hook(&self, cx: &Cx<'_>, hook: &Hook, _state: &mut State) -> Vec<Action> {
        match (hook, cx.volume) {
            // Event 1's mails: hers right after Yasuhiko's, as it sends it.
            (Hook::MailSent(m), v) if v.game() == Game::Infection && m.mail == YASUHIKO => {
                deliver(cx, !m.play, Order::Last)
            }
            // A later volume's new game: in the box already read, where
            // `ReadNewMail` puts it (the first empty place).
            (Hook::GameStarted(g), v) if v.game() != Game::Infection && !g.carried => deliver(cx, true, Order::Last),
            // A carried save that never had it: read, with the oldest.
            (Hook::GameStarted(_), v) if v.game() != Game::Infection => deliver(cx, true, Order::First),
            _ => Vec::new(),
        }
    }

    /// A save of 0.1.13 or before holds the mail in slot 511 with no
    /// sidecar to say so: it is hers.
    fn migrate(&self, legacy: &Legacy, state: &mut State) -> Vec<Action> {
        if state.mail_slot(HELBA).is_none() && legacy.unclaimed.contains(&LEGACY_SLOT) {
            return vec![Action::Claim { slot: LEGACY_SLOT, key: HELBA.into(), mail: mail(Region::America) }];
        }
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::book::Book;
    use crate::hook::{GameStarted, MailSent};
    use piney_data::save::{MAIL_SLOTS, SaveData};
    use piney_data::volume::Volume;

    /// No line is wider than the game's widest (34 characters once the
    /// colour codes are left out).
    #[test]
    fn lines_fit_the_mail_window() {
        for l in LINES {
            let shown = l.replace("#Y", "").replace("#W", "");
            assert!(shown.len() <= 34, "{shown:?} is {} wide", shown.len());
            assert!(!l.contains('%'), "a % would be read as a format");
        }
    }

    fn order(s: &SaveData) -> Vec<i16> {
        (0..MAIL_SLOTS).map(|i| s.mail_order(i)).take_while(|&m| m >= 0).collect()
    }

    fn save() -> SaveData {
        let mut s = SaveData::new();
        (0..MAIL_SLOTS).for_each(|i| s.set_mail_order(i, -1));
        s
    }

    /// Infection: after mail 4, new, in slot 511; the later volumes' new
    /// game: read; a carried save: read, the oldest, unless it is there.
    #[test]
    fn where_it_arrives() {
        let (mut b, mut s) = (Book::default(), save());
        for m in [4, 5, 320] {
            s.new_mail(m);
            b.hook(Volume::Inf, &Hook::MailSent(MailSent { mail: m as i16, play: true }), &mut s);
        }
        assert_eq!((order(&s), s.mail(511)), (vec![4, 511, 5, 320], 1));
        let started = |carried| Hook::GameStarted(GameStarted { carried });
        assert!(b.hook(Volume::Inf, &started(false), &mut s).is_empty());
        for v in [Volume::Mut, Volume::MutJp, Volume::OutJp, Volume::QuaJp] {
            let (mut b, mut s) = (Book::default(), save());
            b.hook(v, &started(false), &mut s);
            assert_eq!((order(&s), s.mail(511)), (vec![511], 4), "{v}");
        }
        let (mut b, mut s) = (Book::default(), save());
        s.new_mail(7);
        b.hook(Volume::Qua, &started(true), &mut s);
        assert_eq!((order(&s), s.mail(511)), (vec![511, 7], 4));
        let mut kept = save();
        kept.new_mail(511);
        let mut b = Book::default();
        b.loaded(Volume::Out, Default::default(), &mut kept);
        b.hook(Volume::Out, &started(true), &mut kept);
        assert_eq!((order(&kept), kept.mail(511)), (vec![511], 1), "carried as it was");
    }
}
