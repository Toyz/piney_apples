//! "Back to Lia Fail" (issue #103): Quarantine has a sixth Root Town that its
//! story shows for one scene and never opens again: Lia Fail as it was before
//! Net Slum came in its place. With this rule the Chaos Gates go there too,
//! and the areas can be reached from its own gate. The disc has no music for
//! it, so it borrows a town's.

use crate::action::Action;
use crate::book::State;
use crate::hook::{Hook, HookKind, Music, MusicChosen, TownsListed};
use crate::{Choice, Cx, Kind, Manifest, Rule, Setting};

pub const ID: &str = "lia_fail";

pub static MANIFEST: Manifest = Manifest {
    id: ID,
    name: "Back to Lia Fail",
    about: "on Quarantine the Chaos Gates go to the Lia Fail its story shows only once",
    on_by_default: false,
    cheat: false,
    carries: true,
    hooks: &[HookKind::TownsListed, HookKind::MusicChosen],
    settings: &[
        Setting {
            name: "when",
            label: "When",
            help: "once the story is over, or from the start",
            kind: Kind::Choice(&[
                Choice { name: "after_the_end", label: "After the end" },
                Choice { name: "always", label: "Always" },
            ]),
        },
        Setting {
            name: "music",
            label: "Music",
            help: "the disc has none for Lia Fail; the music of this town plays there",
            kind: Kind::Choice(&[
                Choice { name: "net_slum", label: "Net Slum" },
                Choice { name: "fort_ouph", label: "Fort Ouph" },
                Choice { name: "carmina_gadelica", label: "Carmina Gadelica" },
                Choice { name: "dun_loireag", label: "Dun Loireag" },
                Choice { name: "mac_anu", label: "Mac Anu" },
                Choice { name: "none", label: "None" },
            ]),
        },
    ],
};

/// The town, as the gate numbers it.
const LIA_FAIL: i32 = 5;

pub struct LiaFail;

impl Rule for LiaFail {
    fn manifest(&self) -> &'static Manifest {
        &MANIFEST
    }

    fn hook(&self, cx: &Cx<'_>, hook: &Hook, _: &mut State) -> Vec<Action> {
        if !cx.on {
            return Vec::new();
        }
        match hook {
            Hook::TownsListed(TownsListed { here, towns, on_disc, ended }) => {
                let open = *ended || cx.choice("when") == "always";
                if !open || *on_disc <= LIA_FAIL || *here == LIA_FAIL || towns.contains(&LIA_FAIL) {
                    return Vec::new();
                }
                vec![Action::Towns(towns.iter().copied().chain([LIA_FAIL]).collect())]
            }
            Hook::MusicChosen(MusicChosen { music: Music::Town { town: LIA_FAIL, crisis }, silent: true }) => {
                let town = match cx.choice("music").as_str() {
                    "mac_anu" => 0,
                    "dun_loireag" => 1,
                    "carmina_gadelica" => 2,
                    "fort_ouph" => 3,
                    "net_slum" => 4,
                    _ => return Vec::new(),
                };
                vec![Action::Music(Music::Town { town, crisis: *crisis })]
            }
            _ => Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use piney_data::save::SaveData;
    use piney_data::volume::Volume;

    use super::*;
    use crate::{Book, Config};

    fn book(lines: &[&str]) -> Book {
        let (mut book, mut config) = (Book::default(), Config::default());
        for line in lines {
            config.apply_line(line).unwrap();
        }
        book.configure(&config);
        book
    }

    #[test]
    fn the_gates_go_there_once_the_story_is_over() {
        let asked = |book: &mut Book, here, on_disc, ended| {
            let hook = Hook::TownsListed(TownsListed { here, towns: vec![1, 4], on_disc, ended });
            book.hook(Volume::Qua, &hook, &mut SaveData::new())
        };
        let there = [Action::Towns(vec![1, 4, 5])];
        let mut b = book(&["rule lia_fail on"]);
        assert_eq!(asked(&mut b, 0, 6, true), there);
        for (here, on_disc, ended) in [(0, 6, false), (5, 6, true), (0, 5, true)] {
            assert_eq!(asked(&mut b, here, on_disc, ended), [], "{here} {on_disc} {ended}");
        }
        let mut b = book(&["rule lia_fail on", "rule lia_fail when always"]);
        assert_eq!(asked(&mut b, 0, 6, false), there);
        assert!(!book(&[]).listening(HookKind::TownsListed));
    }

    #[test]
    fn it_borrows_a_towns_music() {
        let asked = |book: &mut Book, town, silent| {
            let hook = Hook::MusicChosen(MusicChosen { music: Music::Town { town, crisis: true }, silent });
            book.hook(Volume::Qua, &hook, &mut SaveData::new())
        };
        let of = |town| [Action::Music(Music::Town { town, crisis: true })];
        let mut b = book(&["rule lia_fail on"]);
        assert_eq!(asked(&mut b, 5, true), of(4));
        assert_eq!((asked(&mut b, 4, false), asked(&mut b, 5, false)), (vec![], vec![]), "a town with its own");
        let mut b = book(&["rule lia_fail on", "rule lia_fail music mac_anu"]);
        assert_eq!(asked(&mut b, 5, true), of(0));
        let mut b = book(&["rule lia_fail on", "rule lia_fail music none"]);
        assert_eq!(asked(&mut b, 5, true), []);
    }
}
