//! A mod's `models` folder (docs/port/models.md), and the mod the program
//! brings that has one.

use super::*;
use crate::{Models, Picture, Recipe, Shape, models, shipped};

/// The models of the only mod of `f`.
fn of(f: &Folder) -> Models {
    f.sound().remove(0).models
}

#[test]
fn a_folder_of_models_is_read() {
    let f = Folder::new();
    f.put("fine/mod.toml", "api = 1\nname = \"fine\"\n")
        .put("fine/models/ctu1body.toml", "file = \"str0610e\"\nmodels = [\"MDL_a\", \"MDL_b\"]\n")
        .put(
            "fine/models/cw1hsw00+MDL_cw1hsw00.toml",
            "file = \"cw1hsw01\"\nmodels = [\"MDL_cw1hsw01\"]\n[pictures]\nTEX_a = \"cw1hsw02+TEX_b\"\n",
        )
        .put("fine/models/notes.txt", "none of the port's");
    let models = of(&f);
    assert_eq!(models.keys().collect::<Vec<_>>(), ["ctu1body", "cw1hsw00+MDL_cw1hsw00"]);
    let shape = Shape::Disc { file: "str0610e".into(), models: vec!["MDL_a".into(), "MDL_b".into()] };
    assert_eq!(models["ctu1body"], Recipe { shape, pictures: [].into(), on: Vec::new() });
    assert_eq!(models["cw1hsw00+MDL_cw1hsw00"].pictures["TEX_a"], Picture::Named("cw1hsw02+TEX_b".into()));
    assert!(all_of(&f.0, false)[0].to_string().ends_with(", models"), "{}", all_of(&f.0, false)[0]);
}

/// A model of the author's own is a shape as it is, or by a recipe that says
/// more of it; the recipe holds where both have the name.
#[test]
fn a_model_made_elsewhere_is_a_shape() {
    let f = Folder::new();
    f.put("own/mod.toml", "api = 1\nname = \"own\"\n")
        .put("own/models/cbu4body.glb", "glb")
        .put("own/models/ctu1body.glb", "glb")
        .put("own/models/red.png", "png")
        .put(
            "own/models/ctu1body.toml",
            "file = \"ctu1body.glb\"\n[pictures]\nTEX_a = \"red.png\"\nTEX_b = \"TEX_c\"\n",
        );
    let models = of(&f);
    let at = |name: &str| f.0.join("own/models").join(name);
    assert_eq!(models.keys().collect::<Vec<_>>(), ["cbu4body", "ctu1body"]);
    assert_eq!(
        models["cbu4body"],
        Recipe { shape: Shape::Own(at("cbu4body.glb")), pictures: [].into(), on: Vec::new() }
    );
    let pictures = [("TEX_a", Picture::Own(at("red.png"))), ("TEX_b", Picture::Named("TEX_c".into()))];
    let pictures = pictures.map(|(of, p)| (of.to_string(), p)).into();
    assert_eq!(models["ctu1body"], Recipe { shape: Shape::Own(at("ctu1body.glb")), pictures, on: Vec::new() });
}

/// One that says what it is worn by stands in nobody's place.
#[test]
fn a_hat_is_on_those_it_names() {
    let f = Folder::new();
    f.put("hat/mod.toml", "api = 1\nname = \"hat\"\n")
        .put("hat/models/straw.glb", "glb")
        .put("hat/models/straw.toml", "file = \"straw.glb\"\non = [\"ctu1body\", \"chb1body\"]\n");
    let models = of(&f);
    let shape = Shape::Own(f.0.join("hat/models/straw.glb"));
    let on = vec!["ctu1body".to_string(), "chb1body".to_string()];
    assert_eq!(models, [("straw".to_string(), Recipe { shape, pictures: [].into(), on })].into());
}

#[test]
fn what_is_wrong_with_a_model_is_said() {
    let one = |text: &str| {
        let f = Folder::new();
        f.put("bad/mod.toml", "api = 1\nname = \"bad\"\n").put("bad/models/ctu1body.toml", text);
        f.fault()
    };
    let none = one("file = \"str0610e\"\nmodels = []\n");
    assert_eq!(none, "models/ctu1body.toml:1: it has no models");
    let other = one("file = \"str0610e\"\nmodels = [\"MDL_a\"]\nsize = 2\n");
    assert!(other.starts_with("models/ctu1body.toml:3: unknown field `size`"), "{other}");
    let without = one("models = [\"MDL_a\"]\n");
    assert!(without.contains("missing field `file`"), "{without}");
    let parts = one("file = \"a.glb\"\nmodels = [\"MDL_a\"]\n");
    assert_eq!(parts, "models/ctu1body.toml:1: a .glb is drawn whole, and has no models to name");
    let gone = one("file = \"a.glb\"\n");
    assert_eq!(gone, "it has no models/a.glb");
    let out = one("file = \"../a.glb\"\n");
    assert_eq!(out, "models/../a.glb is not beside its recipe");
}

/// The six of Cut scene models: each switch is a recipe's name, and the rule
/// asks for those that are on.
#[test]
fn the_cut_scenes_models_have_a_switch_each() {
    examples();
    let (_, given) = shipped::ALL.into_iter().find(|(id, _)| *id == "cutscene-models").unwrap();
    let recipes = models::given(given).unwrap();
    let rule = piney_rules::find("cutscene_models").unwrap().manifest();
    let mut switches: Vec<_> = rule.settings.iter().map(|s| s.name).collect();
    switches.sort_unstable();
    assert_eq!(switches, recipes.keys().collect::<Vec<_>>());

    let asked = |lines: &[&str]| -> Vec<(String, String)> {
        let lines: Vec<_> = lines.iter().map(|l| l.to_string()).collect();
        let mut b = book("cutscene_models", &lines);
        let hook = Hook::Draw(Draw { stage: Stage::Area });
        let of = |a| match a {
            Action::Look(piney_rules::Look::Model { name, instead }) => (name, instead),
            a => panic!("{a:?}"),
        };
        let mut asked: Vec<_> = b.hook(Volume::Inf, &hook, &mut SaveData::new()).into_iter().map(of).collect();
        asked.sort();
        asked
    };
    let all = [
        ("cbu1body", "balmung"),
        ("cbu3body", "mia"),
        ("chb1body", "blackrose"),
        ("ctu1body", "kite"),
        ("cwm1body", "elk"),
        ("cwm2body", "helba"),
    ]
    .map(|(a, b)| (a.to_string(), b.to_string()));
    assert_eq!(asked(&[]), all);
    assert_eq!(asked(&["kite off", "elk off"]), [&all[..3], &all[5..]].concat());
}

/// The example with models of its own: with its switch on, both hands of every
/// pair. Its own weapon is in no table here.
#[test]
fn the_wooden_swords_are_for_both_hands() {
    if !piney_data::store::has_tables(Volume::Inf) {
        return;
    }
    let mut b = book("wooden_swords", &["every_pair on".into()]);
    let hook = Hook::Draw(Draw { stage: Stage::Area });
    let of = |a| match a {
        Action::Look(piney_rules::Look::Model { name, instead }) => (name, instead),
        a => panic!("{a:?}"),
    };
    let asked: Vec<_> = b.hook(Volume::Inf, &hook, &mut SaveData::new()).into_iter().map(of).collect();
    assert_eq!(asked.len(), 2 * 9 * 7 * 2);
    let first = ("cwdhsw00+MDL_cwdhsw00l".to_string(), "left".to_string());
    let last = ("cwdhkn08_6+MDL_cwdhkn08_6r".to_string(), "knife".to_string());
    assert_eq!((asked.first(), asked.last()), (Some(&first), Some(&last)));
}
