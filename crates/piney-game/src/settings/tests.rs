use piney_data::save::{SaveData, offset};
use piney_data::volume::Volume;

use super::table::{Flag, Other};
use super::*;

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::current_exe().unwrap().parent().unwrap().join(name);
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

/// The table's rows are in [`Key`]'s order, each name and flag once.
#[test]
fn the_table_is_in_order() {
    for (i, s) in TABLE.iter().enumerate() {
        assert_eq!(s.key as usize, i, "{}", s.name);
        assert_eq!(s.key.setting().name, s.name);
    }
    let names: std::collections::HashSet<&str> = TABLE.iter().map(|s| s.name).collect();
    assert_eq!(names.len(), TABLE.len());
    let flags: Vec<&str> = TABLE.iter().flat_map(|s| s.flags.iter().map(|f| f.name())).collect();
    let unique: std::collections::HashSet<&&str> = flags.iter().collect();
    assert_eq!(unique.len(), flags.len());
    for s in TABLE.iter().filter(|s| s.on_page) {
        assert!(!s.label.is_empty() && !s.help.is_empty(), "{}", s.name);
        assert!(s.help.ends_with('.'), "{}: one line, a sentence", s.name);
    }
}

/// Every row's control fits what it holds: a switch for on and off, side by
/// side for up to four choices, a stepper for more, a slider for a range or
/// a volume; and its default is one of its values.
#[test]
fn every_rows_control_matches_its_type() {
    for s in &TABLE {
        let control = s.kind.control();
        match s.kind {
            Kind::Switch => {
                assert_eq!(control, Control::Switch, "{}", s.name);
                assert!(matches!(s.default, Value::Bool(_)), "{}", s.name);
            }
            Kind::Choice { picks, other } => {
                let want = if picks.len() <= 4 { Control::Segmented } else { Control::Stepper };
                assert_eq!(control, want, "{}", s.name);
                assert!(picks.len() >= 2, "{}", s.name);
                assert!(picks.iter().any(|p| p.value == s.default), "{}", s.name);
                let same = |v: Value| std::mem::discriminant(&v) == std::mem::discriminant(&s.default);
                assert!(picks.iter().all(|p| same(p.value)), "{}", s.name);
                if let Other::Number(_) = other {
                    assert!(picks.windows(2).all(|w| w[0].value.as_float() < w[1].value.as_float()), "{}", s.name);
                }
            }
            Kind::Int { .. } | Kind::Float { .. } | Kind::Volume => {
                assert_eq!(control, Control::Slider, "{}", s.name);
                assert!(s.in_range(s.default), "{}", s.name);
                let (count, at) = s.slider(s.default).unwrap();
                assert_eq!(s.slider_value(at), s.default, "{}", s.name);
                let top = s.slider_value(count - 1);
                assert_eq!(s.slider(top), Some((count, count - 1)), "{}", s.name);
                assert_eq!(s.step(top, true), top, "{}", s.name);
            }
            Kind::Key => {
                assert_eq!(control, Control::Key, "{}", s.name);
                assert!(matches!(s.default, Value::Key(_)), "{}", s.name);
                assert_eq!(s.step(s.default, true), s.default, "{}: a key is not stepped", s.name);
            }
            Kind::Button => {
                assert_eq!(control, Control::Button, "{}", s.name);
                assert!(matches!(s.default, Value::Button(_)) && s.live, "{}", s.name);
                assert_eq!(s.step(s.default, true), s.default, "{}: a button is not stepped", s.name);
            }
        }
        assert_eq!(s.fit(s.default), s.default, "{}", s.name);
        if let Some(d) = s.deck_default {
            assert_eq!(std::mem::discriminant(&d), std::mem::discriminant(&s.default));
        }
    }
}

/// The save's options default to what a new save holds.
#[test]
fn the_save_options_default_to_a_new_saves() {
    let fresh = Settings::of(&piney_desktop::SaveState::fresh().save, Volume::Inf);
    for k in Settings::save_keys(Volume::Inf) {
        assert_eq!(fresh.get(k), k.setting().default, "{}", k.setting().name);
    }
    assert_eq!(Settings::save_keys(Volume::Inf).count(), 13);
}

/// Every setting given a value of its own, written and read back the same.
#[test]
fn the_file_round_trips() {
    let dir = scratch("settings-round-trip");
    let path = dir.join("settings.toml");
    let mut s = Settings::default();
    for setting in &TABLE {
        let up = setting.step(setting.default, true);
        let v = match setting.kind {
            // A key is not stepped: another one, or none.
            Kind::Key if setting.default == Value::Key(None) => Value::Key(Keycap::parse("m").unwrap()),
            Kind::Key => Value::Key(None),
            Kind::Button => Value::Button(None),
            _ if up != setting.default => up,
            _ => setting.step(setting.default, false),
        };
        assert_ne!(v, setting.default, "{}", setting.name);
        s.set(setting.key, v);
    }
    s.store(&path, Key::all()).unwrap();
    let back = Settings::load(&path).unwrap();
    assert_eq!(back, s);
    // Stored again, the text is the same.
    let text = std::fs::read_to_string(&path).unwrap();
    back.store(&path, Key::all()).unwrap();
    assert_eq!(std::fs::read_to_string(&path).unwrap(), text);
    let _ = std::fs::remove_dir_all(dir);
}

/// A file as piney-apples 0.1.0 wrote it loads as it did: each option the
/// save's number, into the save as the old reader put it, the disc's speed
/// read, and a line written by hand (a note on it) kept when other settings
/// are stored.
#[test]
fn an_old_file_loads_unchanged() {
    let old = "# piney's options, kept for all four parts.
main_volume = 200
se_volume = 96
bgm_volume = 0
sound_output = 0
screen_x = -12
screen_y = 7
vibration = 0
controller_type = 2
voice = 0
message_window = 0
data_drain_movie = 1
field_camera = 1
map_mode = 1
disc_speed = 2.5 # a slow drive
";
    let s = Settings::read(old);
    let mut save = SaveData::new();
    s.apply(&mut save, Volume::Inf);
    assert_eq!(
        [offset::MAIN_VOL, offset::SE_VOL, offset::BGM_VOL, offset::OUTPUT, offset::SCREEN_X, offset::SCREEN_Y]
            .map(|at| save.i16(at)),
        [200, 96, 0, 0, -12, 7]
    );
    assert_eq!(
        [
            offset::VIBRATION,
            offset::CAM_TYPE,
            offset::VOICE,
            offset::STR_WIN_MODE,
            offset::DRAIN_DEMO,
            offset::CAMERA_MODE,
            offset::MAP_MODE
        ]
        .map(|at| save.u8(at)),
        [0, 2, 0, 0, 1, 1, 1]
    );
    assert_eq!(s.disc_speed(), Some(2.5));
    assert_eq!(s.main_volume(), 200);
    // The port's new settings were not in it: their defaults.
    assert_eq!(s.display().render_scale, 1);
    assert_eq!(s.display().draw_distance, 1.0);
    assert!(s.display().vsync && !s.display().deflicker);
    assert!(!s.display().smooth_motion);
    assert!(Settings::read("smooth_motion = true").display().smooth_motion);
    assert!(Key::SmoothMotion.setting().flags.is_empty());
    // A menu's change stored: the hand-written line kept as it was, the
    // options written as numbers an older piney reads.
    let dir = scratch("settings-old-file");
    let path = dir.join("settings.toml");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(&path, old).unwrap();
    let mut now = Settings::of(&save, Volume::Inf);
    now.set(Key::MainVolume, Value::Int(104));
    now.store(&path, Settings::save_keys(Volume::Inf)).unwrap();
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(text.contains("disc_speed = 2.5 # a slow drive"), "{text}");
    assert!(text.contains("main_volume = 104") && text.contains("vibration = 0"), "{text}");
    let back = Settings::load(&path).unwrap();
    assert_eq!(back.main_volume(), 104);
    assert_eq!(back.disc_speed(), Some(2.5));
    let _ = std::fs::remove_dir_all(dir);
}

/// A value the old reader skipped is skipped still; a save's value outside
/// its menu's list (Init's camera, a hand edit) is kept as it is.
#[test]
fn odd_values() {
    let s = Settings::read("main_volume = loud\nvoice = 70000\nfield_camera = 0\nscreen_x = -50\nrender_scale = 99\n");
    assert!(!s.is_given(Key::MainVolume) && !s.is_given(Key::Voice));
    assert_eq!(s.get(Key::FieldCamera), Value::Int(0));
    assert_eq!(Key::FieldCamera.setting().show(Value::Int(0)), "Follow");
    assert_eq!(s.get(Key::ScreenX), Value::Int(-50));
    // The port's own are put in range.
    assert_eq!(s.get(Key::RenderScale), Value::Int(8));
    // The last line of a name counts.
    assert_eq!(Settings::read("voice = 1\nvoice = 0\n").get(Key::Voice), Value::Int(0));
}

/// Flags: each gives its setting a value for the run over the file's; the
/// rest are handed back; the file is not touched.
#[test]
fn flags_override_the_file_for_the_run() {
    let args = [
        "--iso",
        "x.iso",
        "--render-scale",
        "3",
        "--fullscreen",
        "--draw-distance",
        "1.25",
        "--dvd",
        "--mute",
        "--voice",
        "jp",
    ];
    let (over, left) = cli::take(args.map(String::from)).unwrap();
    assert_eq!(left, ["--iso", "x.iso", "--mute"]);
    assert_eq!(over.get(Key::RenderScale), Value::Int(3));
    assert_eq!(over.get(Key::DrawDistance), Value::Float(1.25));
    assert_eq!(over.get(Key::Fullscreen), Value::Bool(true));
    assert_eq!(over.disc_speed(), Some(crate::extra::dvd::DEFAULT_SPEED));
    assert_eq!(over.get(Key::Voice), Value::Int(0));
    let (modern, _) = cli::take(["--renderer", "modern"].map(String::from)).unwrap();
    assert_eq!(modern.display().renderer, Renderer::Modern);
    assert_eq!(over.display().renderer, Renderer::Classic);
    let file = Settings::read("render_scale = 2\nfullscreen = false\nhud_scale = 0.75\nvsync = false\n");
    let run = file.with(&over);
    assert_eq!(run.display().render_scale, 3);
    assert_eq!(run.display().draw_distance, 1.25);
    assert!(run.display().fullscreen);
    assert_eq!(run.display().hud_scale, 0.75);
    assert!(!run.display().vsync);
    assert_eq!(file.get(Key::RenderScale), Value::Int(2), "the file's own unchanged");
    // A speed after --dvd, --windowed, --no-vsync; clamped as before.
    let (over, _) =
        cli::take(["--dvd", "1.5", "--windowed", "--no-vsync", "--hud-scale", "0.2"].map(String::from)).unwrap();
    assert_eq!(over.disc_speed(), Some(1.5));
    assert_eq!(over.get(Key::Fullscreen), Value::Bool(false));
    assert_eq!(over.get(Key::Vsync), Value::Bool(false));
    assert_eq!(over.get(Key::HudScale), Value::Float(0.5));
    // Bad values are said.
    assert!(cli::take(["--render-scale", "big"].map(String::from)).unwrap_err().contains("1 to 8"));
    assert!(cli::take(["--voice", "fr"].map(String::from)).unwrap_err().contains("en"));
    assert!(cli::take(["--dvd", "-2"].map(String::from)).is_err());
    assert!(cli::take(["--fps-cap"].map(String::from)).is_err());
    // Of the save's options only the voices have a flag, which the game
    // takes as its override (`SessionOptions::voice`), never the save's.
    let flagged: Vec<Key> = TABLE.iter().filter(|s| s.save.is_some() && !s.flags.is_empty()).map(|s| s.key).collect();
    assert_eq!(flagged, [Key::Voice]);
    assert!(cli::usage().contains("[--fullscreen | --windowed]"));
    assert!(cli::usage().contains("[--voice en|jp]"));
    assert!(cli::help().contains("--dvd [SPEED], --cdrom [SPEED]"));
    assert!(TABLE.iter().flat_map(|s| s.flags).all(|f| f.name().starts_with("--")));
    assert!(matches!(Key::Fullscreen.setting().flags[0], Flag::Set(..)));
}

/// Fullscreen is off by default, on in the Deck's Game Mode, and a given
/// value holds in both.
#[test]
fn fullscreen_on_the_deck() {
    let s = Settings::default();
    assert_eq!(s.value(Key::Fullscreen, false), Value::Bool(false));
    assert_eq!(s.value(Key::Fullscreen, true), Value::Bool(true));
    let mut given = s;
    given.set(Key::Fullscreen, Value::Bool(false));
    assert_eq!(given.value(Key::Fullscreen, true), Value::Bool(false));
}

/// The page's steps: volumes in 32 steps, the screen's x by 3, a choice
/// held at its ends (A cycles it), a speed not listed to its neighbours.
#[test]
fn steps_and_shows() {
    let vol = Key::MainVolume.setting();
    assert_eq!(vol.show(Value::Int(256)), "100%");
    assert_eq!(vol.step(Value::Int(256), true), Value::Int(256));
    assert_eq!(vol.step(Value::Int(8), false), Value::Int(0));
    assert_eq!(vol.step(Value::Int(100), true), Value::Int(104));
    assert_eq!(vol.step(Value::Int(100), false), Value::Int(96));
    let x = Key::ScreenX.setting();
    assert_eq!(x.step(Value::Int(48), true), Value::Int(48));
    assert_eq!(x.show(Value::Int(-3)), "-3");
    assert_eq!(x.step(Value::Int(-3), true), Value::Int(0));
    let voice = Key::Voice.setting();
    assert_eq!(voice.show(Value::Int(1)), "English");
    assert_eq!(voice.step(Value::Int(1), true), Value::Int(0));
    assert_eq!(voice.step(Value::Int(0), true), Value::Int(0));
    assert_eq!(voice.cycle(Value::Int(0)), Value::Int(1));
    let cam = Key::FieldCamera.setting();
    assert_eq!(cam.step(Value::Int(0), true), Value::Int(3));
    let disc = Key::DiscSpeed.setting();
    assert_eq!(disc.show(Value::Float(0.0)), "Instant");
    assert_eq!(disc.show(Value::Float(2.25)), "2.25x DVD");
    assert_eq!(disc.step(Value::Float(2.25), true), Value::Float(2.5));
    assert_eq!(disc.step(Value::Float(2.25), false), Value::Float(2.0));
    assert_eq!(disc.step(Value::Float(8.0), true), Value::Float(8.0));
    let hud = Key::HudScale.setting();
    assert_eq!(hud.show(Value::Float(0.75)), "75%");
    assert_eq!(hud.step(Value::Float(0.75), false), Value::Float(0.7));
    assert_eq!(Key::RenderScale.setting().show(Value::Int(3)), "3x");
    assert_eq!(Key::Vsync.setting().cycle(Value::Bool(true)), Value::Bool(false));
    let fps = Key::FpsCap.setting();
    assert_eq!(fps.show(Value::Int(75)), "75");
    assert_eq!(fps.say(Value::Int(0)), "0 (no cap)");
    assert_eq!(fps.step(Value::Int(75), true), Value::Int(90));
}

/// The console's values: refused out of range, as its commands did; its
/// help lists the live settings with their flags.
#[test]
fn the_console() {
    let rs = Key::RenderScale.setting();
    assert_eq!(console_value(rs, "4"), Ok(Value::Int(4)));
    assert_eq!(console_value(rs, "9"), Err("render_scale N, N from 1 to 8".into()));
    assert_eq!(console_value(Key::Vsync.setting(), "off"), Ok(Value::Bool(false)));
    assert!(console_value(Key::Vsync.setting(), "maybe").is_err());
    assert_eq!(console_value(Key::FpsCap.setting(), "75"), Ok(Value::Int(75)));
    assert!(console_value(Key::HudScale.setting(), "0.4").is_err());
    let shape = Key::PictureShape.setting();
    assert_eq!(console_value(shape, "wide"), Ok(Value::Int(2)));
    assert_eq!(console_value(shape, "4:3"), console_value(shape, "0"));
    assert_eq!(console_value(shape, "tall"), Err("picture_shape 4:3, stretched, wide".into()));
    let help = console_help();
    assert!(help.lines().any(|l| l.starts_with("picture_shape [4:3|stretched|wide]  ")));
    assert!(help.lines().any(|l| l.starts_with("fullscreen [on|off]  ") && l.contains("--fullscreen")));
    assert!(help.lines().any(|l| l.starts_with("render_scale [N]  ")));
    assert!(!help.contains("main_volume"));
}

/// A section's reset takes its settings back to their defaults (out of the
/// file); the window's size, not on the page, stays.
#[test]
fn a_sections_reset() {
    let mut s = Settings::read("render_scale = 4\nwindow_width = 1200\nmain_volume = 8\n");
    let keys = s.reset(Section::Display);
    assert!(keys.contains(&Key::RenderScale) && !keys.contains(&Key::WindowWidth));
    assert_eq!(s.get(Key::RenderScale), Value::Int(1));
    assert_eq!(s.get(Key::WindowWidth), Value::Int(1200));
    assert_eq!(s.main_volume(), 8);
    let t = text("render_scale = 4\nmain_volume = 8\nsomething_else = 1\n", &[(Key::RenderScale, None)], &[]);
    assert!(!t.contains("render_scale") && t.contains("# Sound\nmain_volume = 8\n"), "{t}");
    assert!(t.ends_with("# Not piney's, kept as they were.\nsomething_else = 1\n"), "{t}");
}

/// The rules' lines: the two old rows read as their rules' switches and
/// rewritten as `rule.` lines, one line a name (the last), a rule line set
/// and taken out by the launcher's writer, the other lines kept.
#[test]
fn rule_lines_and_the_old_rows() {
    let old = "no_cheese_dungeons = true\nold_worlds_mail = false\nrule.old_worlds = on\nmain_volume = 8\n";
    let c = rule_lines(old);
    let (dr, ow) = (&piney_rules::bundled::dungeons_remember::MANIFEST, &piney_rules::bundled::old_worlds::MANIFEST);
    assert!(c.is_on(dr) && c.is_on(ow), "the old row read, the later rule line winning");
    let t = text(old, &[], &[]);
    assert!(t.contains("# Sound\nmain_volume = 8\n"), "{t}");
    assert!(t.ends_with("rule.dungeons_remember = on\nrule.old_worlds = on\n"), "{t}");
    assert!(!t.contains("no_cheese") && !t.contains("old_worlds_mail"), "{t}");
    let dir = scratch("rule_lines");
    let path = dir.join("settings.toml");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(&path, old).unwrap();
    store_rules(&path, &[("rule.fortune_wire".into(), Some("on".into())), ("rule.old_worlds".into(), None)]).unwrap();
    let c = rule_lines(&std::fs::read_to_string(&path).unwrap());
    assert!(c.is_on(&piney_rules::bundled::fortune_wire::MANIFEST) && c.is_on(dr));
    assert_eq!(c.on.get("old_worlds"), None, "taken out: its default");
    // A rule's own setting: a choice's name, kept as it was written.
    store_rules(&path, &[("rule.upgrade_hints.by".into(), Some("stats".into()))]).unwrap();
    store_rules(&path, &[("rule.upgrade_hints.lists".into(), Some("off".into()))]).unwrap();
    let t = std::fs::read_to_string(&path).unwrap();
    assert!(t.contains("\nrule.upgrade_hints.by = stats\nrule.upgrade_hints.lists = off\n"), "{t}");
    let c = rule_lines(&t);
    assert_eq!(c.lines_since(Some(&rule_lines(""))).len(), 4, "two switches, two settings: {c:?}");
    assert_eq!(rule_lines("rule.upgrade_hints.by = luck\n"), rule_lines(""), "not one it takes");
    assert_eq!(Settings::load(&path).unwrap().main_volume(), 8);
}

/// The game's own options from one save to another through the file, the
/// port's settings beside them (the old `options_round_trip`).
#[test]
fn options_through_the_file() {
    let mut a = SaveData::new();
    a.set_i16(offset::MAIN_VOL, 200);
    a.set_i16(offset::SCREEN_X, -3);
    a.set_u8(offset::VOICE, 1);
    a.set_u8(offset::STR_WIN_MODE, 1);
    let dir = scratch("settings-test");
    let path = dir.join("settings.toml");
    Settings::of(&a, Volume::Inf).store(&path, Settings::save_keys(Volume::Inf)).unwrap();
    let mut port = Settings::load(&path).unwrap();
    port.set(Key::DiscSpeed, Value::Float(3.0));
    port.store(&path, [Key::DiscSpeed]).unwrap();
    let got = Settings::load(&path).unwrap();
    let mut b = SaveData::new();
    got.apply(&mut b, Volume::Inf);
    assert_eq!(Settings::of(&b, Volume::Inf), Settings::of(&a, Volume::Inf));
    assert_eq!(b.i16(offset::SCREEN_X), -3);
    assert_eq!(got.disc_speed(), Some(3.0));
    let _ = std::fs::remove_dir_all(dir);
}

/// The Keyboard section: every binding written and read back, `none`
/// for a key taken away; no key used twice by default; a reset puts back
/// the keys the game always had.
#[test]
fn key_bindings_round_trip() {
    let keys: Vec<Key> = Section::Keyboard.settings().filter(|s| matches!(s.kind, Kind::Key)).map(|s| s.key).collect();
    assert_eq!(keys.len(), 24);
    let defaults: Vec<Keycap> = keys.iter().filter_map(|k| k.setting().default.as_key()).collect();
    let unique: std::collections::HashSet<&Keycap> = defaults.iter().collect();
    assert_eq!(unique.len(), defaults.len(), "a key bound twice by default");
    let dir = scratch("settings-keys-test");
    let path = dir.join("settings.toml");
    let mut s = Settings::default();
    s.set(Key::KeyCross, Value::Key(Keycap::parse("space").unwrap()));
    s.set(Key::KeySquare, Value::Key(None));
    s.set(Key::KeyLeftStickUp, Value::Key(Keycap::parse("/").unwrap()));
    s.store(&path, keys.iter().copied()).unwrap();
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(text.contains("# Keyboard\n"), "{text}");
    assert!(text.contains("key_cross = \"space\"\n"), "{text}");
    assert!(text.contains("key_square = \"none\"\n"), "{text}");
    assert!(text.contains("key_left_stick_up = \"slash\"\n"), "{text}");
    let back = Settings::load(&path).unwrap();
    assert_eq!(back.get(Key::KeyCross), Value::Key(Some(Keycap::Named(piney_controls::keyboard::Named::Space))));
    assert_eq!(back.get(Key::KeySquare), Value::Key(None));
    assert_eq!(back.get(Key::KeyLeftStickUp), Value::Key(Some(Keycap::Char('/'))));
    assert_eq!(back.get(Key::KeyCircle), Key::KeyCircle.setting().default);
    assert_eq!(Key::KeyCross.setting().show(back.get(Key::KeyCross)), "Space");
    assert_eq!(Key::KeySquare.setting().show(back.get(Key::KeySquare)), "Not set");
    // A word it cannot read keeps the default.
    assert_eq!(Settings::read("key_cross = \"escape\"").get(Key::KeyCross), Key::KeyCross.setting().default);
    let mut back = back;
    back.reset(Section::Keyboard);
    assert_eq!(back.get(Key::KeyCross), Value::Key(Some(Keycap::Named(piney_controls::keyboard::Named::Enter))));
    let _ = std::fs::remove_dir_all(&dir);
}

/// Settings go into every save state and rewind state through postcard,
/// which needs each sequence's length up front: none given, some given.
#[test]
fn settings_go_through_postcard() {
    let mut s = Settings::default();
    for _ in 0..2 {
        let bytes = postcard::to_allocvec(&s).expect("postcard takes the settings");
        let back: Settings = postcard::from_bytes(&bytes).unwrap();
        assert_eq!(postcard::to_allocvec(&back).unwrap(), bytes);
        s.set(Key::RenderScale, Value::Int(3));
    }
}

/// The minimap's size is its own setting, a share of the HUD's: the
/// default leaves it at the HUD's, as before it was a setting.
#[test]
fn the_minimap_takes_a_share_of_the_hud() {
    let mut s = Settings::default();
    let wide = (1920, 1080);
    assert_eq!(s.display().hud(wide), crate::mode::Hud { scale: 1.0, minimap: 1.0, margin: 0, draw_distance: 1.0 });
    s.set(Key::HudScale, Value::Float(0.8));
    s.set(Key::MinimapScale, Value::Float(0.5));
    assert_eq!(s.display().hud(wide), crate::mode::Hud { scale: 0.8, minimap: 0.5, margin: 0, draw_distance: 1.0 });
    assert_eq!(Key::MinimapScale.setting().section, Section::Display);
}

/// Not the game's: with the minimap alone, Minimap size is its own, whatever
/// HUD size is; off, it stays a share of it.
#[test]
fn the_minimap_alone_is_sized_apart_from_the_hud() {
    let mut s = Settings::default();
    let wide = (1920, 1080);
    s.set(Key::HudScale, Value::Float(0.6));
    s.set(Key::MinimapScale, Value::Float(0.5));
    assert_eq!(s.display().hud(wide), crate::mode::Hud { scale: 0.6, minimap: 0.5, margin: 0, draw_distance: 1.0 });
    s.set(Key::MinimapAlone, Value::Bool(true));
    // The map is drawn at the HUD's size times its share: 0.6 * (0.5 / 0.6).
    let hud = s.display().hud(wide);
    assert_eq!(hud.scale, 0.6);
    assert!((hud.scale * hud.minimap - 0.5).abs() < 1e-6, "{}", hud.minimap);
    assert_eq!(Key::MinimapAlone.setting().section, Section::Display);
}

/// Only the wide shape takes more of the scene, as much as the window has
/// room for; the stretched one is the presenter's alone.
#[test]
fn the_picture_s_shape() {
    use piney_render::Shape::{Kept, Stretched};
    let of = |text: &str, window| {
        let d = Settings::read(text).display();
        (d.hud(window).margin, d.fit())
    };
    assert_eq!(of("", (1920, 1080)), (0, Kept));
    assert_eq!(of("picture_shape = 1\n", (1920, 1080)), (0, Stretched));
    assert_eq!(of("picture_shape = 2\n", (1920, 1080)), (85, Kept));
    assert_eq!(of("picture_shape = 2\n", (1280, 960)), (0, Kept));
}

/// Japan's Vol. 1 has no byte for the voice, the towns' map, the movies' text
/// or the field's camera: its save's bytes there stay as they are, and the
/// file keeps those four lines for the discs that have them.
#[test]
fn japans_vol_1_leaves_the_four_options_it_has_not() {
    const MISSING: [Key; 4] = [Key::Voice, Key::MovieText, Key::FieldCamera, Key::TownMap];
    let lines = "main_volume = 200\nvoice = 1\nmessage_window = 1\nfield_camera = 1\nmap_mode = 1\n";
    let mut save = SaveData::new();
    Settings::read(lines).apply(&mut save, Volume::InfJp);
    assert_eq!(save.i16(offset::MAIN_VOL), 200);
    assert_eq!(
        [offset::VOICE, offset::STR_WIN_MODE, offset::CAMERA_MODE, offset::MAP_MODE].map(|at| save.u8(at)),
        [0; 4]
    );
    let mut now = Settings::of(&save, Volume::InfJp);
    assert!(MISSING.iter().all(|&k| !now.is_given(k)));
    assert_eq!(Settings::save_keys(Volume::InfJp).count(), 13 - MISSING.len());
    let dir = scratch("settings-japan");
    let path = dir.join("settings.toml");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(&path, lines).unwrap();
    now.set(Key::MainVolume, Value::Int(104));
    now.store(&path, Settings::save_keys(Volume::InfJp)).unwrap();
    let back = Settings::load(&path).unwrap();
    assert_eq!(back.main_volume(), 104);
    assert!(MISSING.iter().all(|&k| back.get(k).as_int() == 1), "the file's other lines are kept");
    let _ = std::fs::remove_dir_all(dir);
}

/// Japan's Vol. 2 keeps the towns' map where America's discs keep the voice,
/// and Vols. 3 and 4 the field's camera after it.
#[test]
fn japans_later_volumes_keep_two_options_at_their_own_places() {
    let kept = |volume| {
        let mut save = SaveData::new();
        Settings::read("voice = 1\nmessage_window = 1\nfield_camera = 1\nmap_mode = 1\n").apply(&mut save, volume);
        save.bytes()[0x842c..0x8432].to_vec()
    };
    assert_eq!(kept(Volume::MutJp), [1, 0, 0, 0, 0, 0]);
    assert_eq!(kept(Volume::OutJp), [1, 0, 0, 1, 0, 0]);
    assert_eq!(kept(Volume::QuaJp), [1, 0, 0, 1, 0, 0]);
}
