//! The mods folder of this crate's tests, read as a run's is: the example
//! mods of `mods/`, a test's rule in each language, and a mod that hands the
//! game whatever it can. One folder for them all, since a process reads its
//! mods once and any of the tests may be the first.

use std::path::Path;
use std::sync::Once;

/// Every box of a dungeon taken away as it is set up and the entries counted:
/// `session::tests::rules`' rule in Rust, written as mods.
pub(crate) const NO_BOXES: [&str; 2] = ["no_boxes_lua", "no_boxes_rhai"];

const NO_BOXES_LUA: &str = r#"
function dungeon_entered(e)
    if not e.fresh then return end
    this.saved = (this.saved or 0) + 1
    for _, p in e.fresh.placed do
        if p.thing.object == "Gimmick" and p.thing.row == 0 then remove(p.handle) end
    end
end"#;

const NO_BOXES_RHAI: &str = r#"
fn dungeon_entered(e) {
    if e.fresh == () { return; }
    this.saved = if this.saved == () { 1 } else { this.saved + 1 };
    for p in e.fresh.placed {
        if p.thing.object == "Gimmick" && p.thing.row == 0 { remove(p.handle); }
    }
}"#;

/// Numbers no game has and mails no mailer expects, at every hook with an
/// action of its own. Its setting `row` is the first breakable's row.
pub(crate) const WILD: &str = "wild";

const WILD_LUA: &str = r##"
function dungeon_entered(e)
    remove(4000000000)
    local rows = {}
    for i = 1, e.breakables do rows[i] = this.settings.row + i - 1 end
    rows[#rows + 1] = "broken"
    breakables(rows)
    this.saved = e.breakables
end
function desktop_entered()
    local words = {}
    for i = 1, 200 do words[i] = string.rep("W", i) end
    local answer = { title = string.rep("Answer ", 50), from = "", text = "" }
    deliver("far", {
        title = string.rep("Title ", 60), from = "\u{1F600}\u{F1234}\u{10FFFF}\t#",
        text = "\u{1F600}\u{F1234}\0\r#Q#0#1 " .. table.concat(words, " ") .. "#Y#",
        photo = 29, order = { before = 65535 }, replies = { answer, answer },
    })
    deliver("", { title = "", from = "", text = "", photo = 0 })
    mark_read("none")
end
function map_drawn() reveal(4000000000) reveal(1) reveal(1) end
function arrived() use_item(-5, 2147483647) use_item(15, 1) use_item(13, -1) use_item(1, 99999) end
function operate() use_item(-1, -1) use_item(2147483647, 2147483647) end
function item_named() colour({ 255, 255, 255 }) end
function infection_moved() infection(-2147483648) end
function draw() fade("Opaque", { 255, 255, 255 }) end"##;

const WILD_SETTING: &str = "[[rule.setting]]\nname = \"row\"\nlabel = \"row\"\nhelp = \"row\"\nnumber = { default = 0, from = -8, to = 2000 }\n";

/// Those of the examples that the program brings itself: they are used as the
/// program has them.
const SHIPPED: [&str; 3] = ["cheats", "cutscene-models", "lia-fail"];

/// The example mods, where they are kept.
pub(crate) const EXAMPLES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../mods");

/// The model `name` of one of the examples.
pub(crate) fn shape(name: &str) -> piney_mods::Shape {
    let file = format!("models/{name}.glb");
    let mods = std::fs::read_dir(EXAMPLES).unwrap().map(|e| e.unwrap().path().join(&file));
    let path = mods.into_iter().find(|path| path.exists()).unwrap_or_else(|| panic!("no {file}"));
    piney_mods::Shape::Own(path.into())
}

pub(crate) fn copy(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for e in std::fs::read_dir(from)? {
        let e = e?.path();
        let to = to.join(e.file_name().unwrap());
        if e.is_dir() { copy(&e, &to)? } else { std::fs::copy(&e, &to).map(drop)? }
    }
    Ok(())
}

/// The mods read and their rules registered, once for every test of the run.
/// Their folder is gone after it. What a script does wrong and what is not to
/// be put where it asks is a warning, and shown with the test.
pub(crate) fn load() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        let warnings = tracing_subscriber::fmt().with_max_level(tracing::Level::WARN).with_ansi(false);
        let _ = warnings.with_test_writer().try_init();
        let dir = std::env::temp_dir().join(format!("piney-game-mods-{}", std::process::id()));
        copy(Path::new(EXAMPLES), &dir).unwrap();
        SHIPPED.iter().for_each(|id| std::fs::remove_dir_all(dir.join(id)).unwrap());
        // Off, as the bundled rules are, until a test switches one on.
        for e in std::fs::read_dir(&dir).unwrap() {
            let path = e.unwrap().path().join("mod.toml");
            let text = std::fs::read_to_string(&path).unwrap();
            std::fs::write(&path, text.replace("[[rule]]\n", "[[rule]]\non = false\n")).unwrap();
        }
        let mods = [
            (NO_BOXES[0], "lua", NO_BOXES_LUA, ""),
            (NO_BOXES[1], "rhai", NO_BOXES_RHAI, ""),
            (WILD, "lua", WILD_LUA, WILD_SETTING),
        ];
        for (id, ending, script, settings) in mods {
            let manifest = format!(
                "api = 1\nname = \"{id}\"\n[[rule]]\nid = \"{id}\"\nname = \"{id}\"\nabout = \"a test's\"\non = false\nscript = \"s.{ending}\"\n{settings}"
            );
            std::fs::create_dir_all(dir.join(id)).unwrap();
            std::fs::write(dir.join(id).join("mod.toml"), manifest).unwrap();
            std::fs::write(dir.join(id).join(format!("s.{ending}")), script).unwrap();
        }
        let folders = std::fs::read_dir(&dir).unwrap().count();
        let read = piney_mods::load(&dir);
        assert_eq!(read.len(), folders);
        for m in read {
            assert!(m.fault.is_none(), "{}: {}", m.folder, m.fault.as_ref().unwrap());
        }
        assert_eq!(piney_mods::load_shipped().len(), SHIPPED.len());
        let _ = std::fs::remove_dir_all(&dir);
    });
}
