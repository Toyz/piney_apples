//! "Unlisted areas" (issue #87): sixteen story areas have an address that
//! no mail, no post and no scene of the games ever gives, so players had
//! theirs from outside. Once the player has been through a Chaos Gate a mail
//! from Helba is on the desktop, and reading it puts those the volume's
//! servers can reach on the Word List.

use piney_data::volume::{Game, Region};

use crate::action::{Action, Order};
use crate::book::State;
use crate::hook::{DesktopEntered, Hook, HookKind, MailRead};
use crate::mail::{MailId, MailText};
use crate::{Cx, Manifest, Rule};

pub const ID: &str = "unlisted_areas";

/// Helba's photo in `PhotName`.
const HELBA_PHOTO: i32 = 17;

pub static MANIFEST: Manifest = Manifest {
    id: ID,
    name: "Unlisted areas",
    about: "a mail from Helba that puts the areas no mail or post ever names on the Chaos Gate's Word List",
    on_by_default: false,
    cheat: false,
    carries: true,
    hooks: &[HookKind::DesktopEntered, HookKind::MailRead],
    settings: &[],
};

/// The areas no script of any disc lists, by the volume whose servers first
/// reach them: the Delta and Theta servers', then Lambda's, Sigma's and
/// Omega's. The games know them for what they are: the Word List has a line
/// for each ("There might be a hidden item."), and the gate's New Keyword
/// keeps them, alone of the story's, in the Warp History.
pub const AREAS: [(Game, &[i32]); 4] = [
    (Game::Infection, &[36, 37, 38]),
    (Game::Mutation, &[68, 69, 70]),
    (Game::Outbreak, &[92, 93, 94, 95, 96, 97, 98, 99]),
    (Game::Quarantine, &[118, 119]),
];

const LINES: &[&str] = &[
    "",
    "Your Word List holds what others",
    "chose to tell you. A mail, a post,",
    "a rumor in town.",
    "",
    "Some areas were never mentioned.",
    "No one was going to send you their",
    "words.",
    "",
    "So I have added them. Look under",
    "#YWord List#W at any Chaos Gate, on",
    "each server you can reach.",
    "",
    "They were always there. The gate",
    "only asks that you know the name.",
    "",
];

/// The same for a Japanese disc, whose lines take 20 characters.
const LINES_JP: &[&str] = &[
    "",
    "あなたのワードリストにあるのは",
    "誰かが教えてくれた言葉だけ。",
    "メール、掲示板、街の噂。",
    "",
    "一度も語られなかった",
    "エリアがある。",
    "その言葉をあなたに送る者は",
    "いなかったでしょう。",
    "",
    "だから、加えておいたわ。",
    "あなたが行けるサーバーの",
    "カオスゲートで、",
    "#Yワードリスト#Wを見てごらんなさい。",
    "",
    "それはずっとそこにあった。",
    "ゲートが求めるのは",
    "その名を知っていることだけ。",
    "",
];

/// The mail's key: one for each volume, as each opens servers of its own.
fn key(game: Game) -> &'static str {
    match game {
        Game::Infection => "infection",
        Game::Mutation => "mutation",
        Game::Outbreak => "outbreak",
        Game::Quarantine => "quarantine",
    }
}

/// The mail.
pub fn mail(region: Region) -> MailText {
    MailText {
        title: region.pick("Unlisted", "語られぬエリア").into(),
        from: region.pick("Helba", "ヘルバ").into(),
        photo: HELBA_PHOTO,
        picture: None,
        lines: region.pick(LINES, LINES_JP).iter().map(|l| l.to_string()).collect(),
        replies: Vec::new(),
    }
}

/// Those of `game` and the ones before it, the last to be listed first: each
/// goes on top of the list.
fn areas(game: Game) -> impl Iterator<Item = i32> {
    let upto = AREAS.iter().position(|a| a.0 == game).map_or(0, |n| n + 1);
    AREAS[..upto].iter().flat_map(|a| a.1).copied().rev()
}

pub struct UnlistedAreas;

impl Rule for UnlistedAreas {
    fn manifest(&self) -> &'static Manifest {
        &MANIFEST
    }

    fn hook(&self, cx: &Cx<'_>, hook: &Hook, _state: &mut State) -> Vec<Action> {
        let game = cx.volume.game();
        match hook {
            Hook::DesktopEntered(DesktopEntered { areas: 1.., .. }) => {
                vec![Action::Deliver {
                    key: key(game).into(),
                    mail: mail(cx.volume.region()),
                    read: false,
                    order: Order::Last,
                }]
            }
            Hook::MailRead(MailRead { port: Some(MailId { rule, key: k }), .. }) if rule == ID && k == key(game) => {
                areas(game).map(Action::ListArea).collect()
            }
            _ => Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Book, Config, Volume};
    use piney_data::area::AreaTables;
    use piney_data::save::{MAIL_SLOTS, SaveData, offset};
    use piney_data::store::{self, Table};

    fn book() -> (Book, SaveData) {
        let (mut book, mut config, mut save) = (Book::default(), Config::default(), SaveData::new());
        config.apply_line("rule unlisted_areas on").unwrap();
        assert!(!book.listening(HookKind::DesktopEntered), "off by default");
        book.configure(&config);
        (0..MAIL_SLOTS).for_each(|i| save.set_mail_order(i, -1));
        (0..5 * 64).for_each(|k| save.set_i16(offset::GATE_ORDER_LIST + 2 * k, -1));
        (book, save)
    }

    /// After the first visit to an area, once for each volume, and new.
    #[test]
    fn the_mail_comes_once_a_volume() {
        let (mut book, mut save) = book();
        let mut desktop = |v, areas, save: &mut SaveData| {
            book.tell(v, &Hook::DesktopEntered(DesktopEntered { first: false, areas, ended: false }), save);
            (0..MAIL_SLOTS).filter(|&i| save.mail_order(i) >= 0).count()
        };
        assert_eq!(desktop(Volume::Inf, 0, &mut save), 0, "a new game's first desktop");
        assert_eq!(desktop(Volume::Inf, 1, &mut save), 1);
        assert_eq!(desktop(Volume::Inf, 5, &mut save), 1);
        assert_eq!(desktop(Volume::Mut, 5, &mut save), 2, "carried");
    }

    #[test]
    fn each_volume_lists_what_its_servers_reach() {
        let n = |g| areas(g).count();
        assert_eq!([Game::Infection, Game::Mutation, Game::Outbreak, Game::Quarantine].map(n), [3, 6, 14, 16]);
        assert_eq!(areas(Game::Infection).collect::<Vec<_>>(), [38, 37, 36]);
    }

    /// Read, the mail puts them on the list, its words held; read again it
    /// leaves the list as the player has it. Another mail does nothing.
    #[test]
    fn reading_it_lists_them() {
        for v in Volume::PLAYED.into_iter().filter(|&v| store::has_tables(v)) {
            let (mut book, mut save) = book();
            save.set_gate_list(0, 14);
            let game = v.game();
            let read = |rule: &str, key: &str| {
                let port = Some(MailId { rule: rule.into(), key: key.into() });
                Hook::MailRead(MailRead { mail: 511, port })
            };
            book.tell(v, &read("old_worlds", "helba"), &mut save);
            let listed = |save: &SaveData| (0..5).map(|s| save.listed_areas(s).collect()).collect::<Vec<Vec<i16>>>();
            assert_eq!(listed(&save)[0], [14], "{v}");
            book.tell(v, &read(ID, key(game)), &mut save);
            let now = listed(&save);
            assert_eq!((&now[0][..], &now[1][..]), (&[36, 37, 14][..], &[38][..]), "{v}");
            assert_eq!(now.iter().map(Vec::len).sum::<usize>(), 1 + areas(game).count(), "{v}");
            let tables = AreaTables::of(v);
            let words = areas(game).flat_map(|n| tables.word_ids(tables.addressed(n).unwrap()));
            assert!(words.flatten().all(|w| save.word(w as usize)), "{v}");
            save.set_gate_list(0, 14);
            book.tell(v, &read(ID, key(game)), &mut save);
            assert_eq!(listed(&save)[0], [14, 36, 37], "{v}");
        }
    }

    #[test]
    fn lines_fit_the_mail_window() {
        for l in LINES {
            assert!(l.replace("#Y", "").replace("#W", "").len() <= 34, "{l:?}");
        }
    }
}
