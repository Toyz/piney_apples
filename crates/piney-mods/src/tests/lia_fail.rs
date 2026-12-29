//! "Back to Lia Fail" (issue #103), a mod the program brings.

use piney_rules::ground::{Ground, Kind};
use piney_rules::hook::{Draw, Music, MusicChosen, PlaceMade, Stage, TownsListed};
use piney_rules::put::{Point, Put, Site, Solid, Spot, Thing, What};

use super::*;
use crate::{Shape, models, shipped};

const LIA_FAIL: i32 = 5;

fn on(lines: &[&str]) -> Book {
    book("lia_fail", &lines.iter().map(|l| l.to_string()).collect::<Vec<_>>())
}

fn asked(b: &mut Book, hook: &Hook) -> Vec<Action> {
    b.hook(Volume::Qua, hook, &mut SaveData::new())
}

#[test]
fn the_gates_go_there_once_the_story_is_over() {
    let listed = |b: &mut Book, here, on_disc, ended| {
        asked(b, &Hook::TownsListed(TownsListed { here, towns: vec![1, 4], on_disc, ended }))
    };
    let there = [Action::Towns(vec![1, 4, LIA_FAIL])];
    let mut b = on(&[]);
    assert_eq!(listed(&mut b, 0, 6, true), there);
    for (here, on_disc, ended) in [(0, 6, false), (LIA_FAIL, 6, true), (0, 5, true)] {
        assert_eq!(listed(&mut b, here, on_disc, ended), [], "{here} {on_disc} {ended}");
    }
    assert_eq!(listed(&mut on(&["when always"]), 0, 6, false), there);
}

/// CC Corporation writes once it is open, on Quarantine alone, and in the
/// language of the disc; what they write is in letters the game has.
#[test]
fn a_mail_says_that_it_is_open() {
    let mails = |lines: &[&str], v, ended| {
        let mut b = on(lines);
        for _ in 0..2 {
            let hook = Hook::DesktopEntered(DesktopEntered { first: true, areas: 9, ended });
            assert_eq!(b.hook(v, &hook, &mut SaveData::new()), []);
        }
        b.mails().map(|(_, m)| (m.title.clone(), m.photo)).collect::<Vec<_>>()
    };
    for (v, title) in [(Volume::Qua, "Ω Server Restored"), (Volume::QuaJp, "Ωサーバー復旧のお知らせ")] {
        assert_eq!(mails(&[], v, false), [], "{v}: not over");
        assert_eq!(mails(&[], v, true), [(title.to_string(), 23)], "{v}");
        assert_eq!(mails(&["when always"], v, false).len(), 1, "{v}: open from the start");
    }
    assert_eq!(mails(&["when always"], Volume::Out, true), []);
}

#[test]
fn it_borrows_a_towns_music() {
    let of = |town, crisis| Music::Town { town, crisis };
    let chosen = |b: &mut Book, music, silent| asked(b, &Hook::MusicChosen(MusicChosen { music, silent }));
    let mut b = on(&[]);
    assert_eq!(chosen(&mut b, of(LIA_FAIL, true), true), [Action::Music(of(4, true))]);
    // A town with its own, and what is no town.
    for (music, silent) in [(of(4, true), false), (of(LIA_FAIL, true), false), (Music::Story(3), true)] {
        assert_eq!(chosen(&mut b, music, silent), [], "{music:?}");
    }
    let mut b = on(&["music mac_anu"]);
    assert_eq!(chosen(&mut b, of(LIA_FAIL, false), true), [Action::Music(of(0, false))]);
    assert_eq!(chosen(&mut on(&["music none"]), of(LIA_FAIL, true), true), []);
}

/// What the rule puts there as the party comes to `at`.
fn put_at(b: &mut Book, v: Volume, at: Place) -> Vec<Put> {
    assert_eq!(b.hook(v, &Hook::PlaceMade(PlaceMade { at }), &mut SaveData::new()), []);
    b.take_puts().into_iter().map(|(_, put)| put).collect()
}

/// Its ground as the disc has it is the town's own plaza and hill where they
/// are drawn, but not in the story's scene, and nobody goes off it.
#[test]
fn it_has_a_ground() {
    let come = |lines: &[&str], server, town| put_at(&mut on(lines), Volume::Qua, Place::Town { server, town });
    let thing = Thing { model: "lia-fail".into(), turn: Some(0), unseen: true, ..Thing::default() };
    let site = Site { who: "ground".into(), solid: Some(Solid::Shaped), thing: Some(thing), ..Site::default() };
    let at = Spot::At(Point { x: 0, y: 0, z: Some(0) });
    assert_eq!(come(&["town disc"], 4, LIA_FAIL), [Put { what: What::Spot(site), at }]);
    assert_eq!([come(&[], LIA_FAIL, LIA_FAIL), come(&[], 4, 4)], [[], []]);

    let (_, given) = shipped::ALL.into_iter().find(|(id, _)| *id == "lia-fail").unwrap();
    let recipe = &models::given(given).unwrap()["lia-fail"];
    assert!(recipe.fenced && recipe.in_place);
    assert!(matches!(&recipe.shape, Shape::Disc { file, .. } if file == "town06"));
    let grass = Ground { kind: Kind::Grass, ..Ground::default() };
    assert_eq!(recipe.ground["TEX_sr6obj_4"], Some(grass));
    assert_eq!(recipe.ground["TEX_sr6obj_7"], None, "the leaves");
}

/// The city has a model in the program for each that it stands, a keeper at each
/// of its counters, and the disc's hill, trees and moon are left out of it, for as
/// long as it stands.
#[test]
fn it_is_a_city() {
    let (_, given) = shipped::ALL.into_iter().find(|(id, _)| *id == "lia-fail").unwrap();
    let models = models::given(given).unwrap();
    let at = Place::Town { server: 4, town: LIA_FAIL };
    for v in [Volume::Qua, Volume::QuaJp].into_iter().filter(|v| has_tables(*v)) {
        let mut b = on(&[]);
        let puts = put_at(&mut b, v, at);
        let things = puts.iter().filter_map(|p| match &p.what {
            What::Spot(site) => Some(&site.thing.as_ref()?.model),
            _ => None,
        });
        assert!(things.clone().all(|name| models.contains_key(name)) && things.count() == 7, "{v}");
        let keeps = |p: &&Put| matches!(&p.what, What::Person(site) if site.who.starts_with("stall-"));
        assert_eq!(puts.iter().filter(keeps).count(), 8, "{v}");
        let mut config = Config::none_on();
        for line in ["rule lia_fail on", "rule lia_fail town disc"] {
            config.apply_line(line).unwrap();
        }
        b.configure(&config);
        let mut out = |at| {
            let draw = Hook::Draw(Draw { stage: Stage::Area, at: Some(at) });
            b.hook(v, &draw, &mut SaveData::new()).len()
        };
        assert_eq!([out(at), out(Place::Town { server: 4, town: 4 })], [3, 0], "{v}");
    }
}
