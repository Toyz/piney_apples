//! A mod's `models` folder (docs/port/models.md), and the mod the program
//! brings that has one.

use super::*;
use crate::{Models, models, shipped};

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
            "fine/models/w011+MDL_w011.toml",
            "file = \"w012\"\nmodels = [\"MDL_w012\"]\n[pictures]\nTEX_a = \"w013+TEX_b\"\n",
        )
        .put("fine/models/notes.txt", "none of the port's");
    let models = of(&f);
    assert_eq!(models.keys().collect::<Vec<_>>(), ["ctu1body", "w011+MDL_w011"]);
    let kite = &models["ctu1body"];
    assert_eq!((kite.file.as_str(), kite.models.join(" ").as_str()), ("str0610e", "MDL_a MDL_b"));
    assert!(kite.pictures.is_empty());
    assert_eq!(models["w011+MDL_w011"].pictures["TEX_a"], "w013+TEX_b");
    assert!(all_of(&f.0)[0].to_string().ends_with(", models"), "{}", all_of(&f.0)[0]);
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
    assert!(!rule.on_by_default);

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
