//! A mod's own music and sounds (docs/port/music.md) over a field's bank:
//! recordings whose samples say which of them is heard, and where in it.
//! Skipped without the disc image; set PINEY_ISO to point at it elsewhere.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use piney_data::sound::tables_of;
use piney_data::volume::Volume;
use piney_sound::brought::{Order, Voice};
use piney_sound::own::Recordings;
use piney_sound::{BgmWorld, Share, SqContext, flac};
use piney_sound_classic::Audio;

const FIELD: SqContext = SqContext::Field { field_type: 0, bg: 0, piros: false };

fn iso_path() -> Option<PathBuf> {
    let p = std::env::var_os("PINEY_ISO")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../work/infection/infection.iso"));
    if !p.exists() {
        eprintln!("skipped: no disc image");
    }
    p.exists().then_some(p)
}

/// `seconds` of frames whose left side counts on from `from` and whose right
/// side is `right` all through.
fn counting(seconds: usize, from: i16, right: i16) -> Vec<i16> {
    (0..seconds * 48_000).flat_map(|n| [from + (n / 48) as i16, right]).collect()
}

/// Cave, 10 s, and drums, 5 s, are music; a bell rings for half a second, a
/// hum for one.
fn recordings(name: &str) -> Arc<Recordings> {
    let dir = std::env::temp_dir().join(format!("piney-brought-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let bell = vec![8000; 48_000];
    let of = [("cave", counting(10, 2000, 6000)), ("Drums", counting(5, 2000, -6000)), ("bell", bell)];
    for (name, pcm) in of.into_iter().chain([("hum", vec![4000; 96_000])]) {
        std::fs::write(dir.join(format!("{name}.flac")), flac::encode(&pcm, 2, &[])).unwrap();
    }
    let mut from = Recordings::of([&dir]);
    from.waits = true;
    assert_eq!(from.len(), 4);
    Arc::new(from)
}

/// The place whose bank `ctx` is, once the fade in is over, its wind unheard.
fn place(iso: &Path, ctx: SqContext, from: &Arc<Recordings>) -> Audio {
    let audio = Audio::headless(iso).unwrap();
    audio.set_shares(Share::ALL, Share::NONE);
    audio.set_recordings(from.clone());
    audio.sq_load(ctx);
    audio.game_start();
    audio.bgm_ctrl(BgmWorld { scene_replaced: true, ..BgmWorld::default() });
    audio.with_engine(|e| e.spu.reverb_on = false);
    audio
}

/// `seconds`, a game frame every 1600 samples.
fn run(audio: &Audio, seconds: f64) -> Vec<i16> {
    let mut pcm = vec![0i16; (seconds * 48_000.0) as usize * 2];
    for chunk in pcm.chunks_mut(3200) {
        audio.frame();
        audio.render(chunk);
    }
    pcm
}

fn music(place: Option<&str>, battle: Option<&str>) -> Order {
    Order::Music([place, battle].map(|n| n.map(Into::into)))
}

/// Which recording the last tenth of a second is, by its right side, how loud
/// and how many milliseconds into it.
fn heard(audio: &Audio, volume: f32) -> (i32, f32) {
    let pcm = run(audio, 0.1);
    let [left, right] = [pcm[pcm.len() - 2], pcm[pcm.len() - 1]].map(f32::from);
    assert!(pcm[pcm.len() - 1000..].iter().skip(1).step_by(2).all(|&r| f32::from(r) == right), "something else too");
    let at = (left / volume - 2000.0) / 1000.0;
    ((right / volume / 1000.0).round() as i32, at)
}

fn port(audio: &Audio, n: usize) -> f32 {
    audio.with_engine(|e| e.synth.volume(n) as f32 / 256.0)
}

#[test]
fn the_place_and_its_battles() {
    let Some(iso) = iso_path() else { return };
    let from = recordings("music");
    let audio = place(&iso, FIELD, &from);
    run(&audio, 1.0);
    let game = run(&audio, 0.5);
    audio.order(music(Some("cave"), Some("drums.ogg")));
    run(&audio, 1.9);
    let (is, at) = heard(&audio, port(&audio, 1));
    assert!(is == 6 && (at - 2.0).abs() < 0.02, "{is} at {at}");

    // The battle's comes in from its start as the place's goes out.
    audio.set_in_battle(true);
    run(&audio, 1.9);
    let (is, at) = heard(&audio, port(&audio, 2));
    assert!(is == -6 && (at - 2.0).abs() < 0.06, "{is} at {at}");
    audio.set_in_battle(false);
    run(&audio, 1.9);
    // The place's waited for as long as the game's own stood still.
    let (is, at) = heard(&audio, port(&audio, 1));
    assert!(is == 6 && (4.9..5.2).contains(&at), "{is} at {at}");

    // Over a state, and again and again.
    let state = audio.snapshot();
    let after = run(&audio, 1.0);
    audio.restore(state).unwrap();
    assert!(run(&audio, 1.0) == after);
    run(&audio, 8.0);
    assert_eq!(heard(&audio, port(&audio, 1)).0, 6);

    // One of them the game's, or both.
    audio.order(music(None, Some("drums")));
    assert!(run(&audio, 0.5) != game && run(&audio, 0.5).iter().any(|&s| s != 0));
    audio.set_in_battle(true);
    run(&audio, 1.5);
    assert_eq!(heard(&audio, port(&audio, 2)).0, -6);
    audio.order(music(None, None));
    let pcm = run(&audio, 1.0);
    assert!(pcm.iter().skip(1).step_by(2).any(|&r| r > 0));
}

/// One recording for both plays on through a battle.
#[test]
fn through_the_battles() {
    let Some(iso) = iso_path() else { return };
    let audio = place(&iso, FIELD, &recordings("through"));
    audio.order(music(Some("cave"), Some("cave")));
    for fight in [true, false, true] {
        run(&audio, 1.0);
        audio.set_in_battle(fight);
    }
    run(&audio, 1.9);
    let (is, at) = heard(&audio, port(&audio, 2));
    assert!(is == 6 && (at - 5.0).abs() < 0.02, "{is} at {at}");
}

/// Where a place has nothing but its wind a mod's music is heard all the same,
/// as loud as the player has music, and makes way for the game's battle.
#[test]
fn where_the_game_has_none() {
    let Some(iso) = iso_path() else { return };
    let quiet = |ctx: &SqContext| ctx.pick(tables_of(Volume::Inf), Volume::Inf).play_type == 2;
    let mut fields =
        (0..11).flat_map(|field_type| (0..10).map(move |bg| SqContext::Field { field_type, bg, piros: false }));
    let ctx = fields.rfind(quiet).expect("a field with no music");
    let audio = place(&iso, ctx, &recordings("quiet"));
    run(&audio, 1.0);
    assert!(run(&audio, 0.5).iter().all(|&s| s == 0), "{ctx:?} has music");
    audio.set_volumes(256, 256, 128);
    audio.order(music(Some("cave"), None));
    run(&audio, 0.9);
    let (is, at) = heard(&audio, 0.5);
    assert!(is == 6 && (at - 1.0).abs() < 0.02, "{is} at {at}");
    audio.set_in_battle(true);
    run(&audio, 2.0);
    assert!(run(&audio, 1.0).iter().skip(1).step_by(2).any(|&r| r < 0));
    audio.set_in_battle(false);
    run(&audio, 3.0);
    assert_eq!(heard(&audio, 0.5).0, 6);
    // Left for another place it is gone.
    audio.game_interrupt(true);
    run(&audio, 1.0);
    assert!(run(&audio, 0.2).iter().all(|&s| s == 0));
}

/// Each place is silent of the last one's, one the game has no music for too,
/// and has it again when it is asked for again.
#[test]
fn asked_for_in_each_place() {
    let Some(iso) = iso_path() else { return };
    let tables = tables_of(Volume::Inf);
    let bankless = |ctx: &SqContext| ctx.pick(tables, Volume::Inf).row.is_none_or(|(row, _)| !row.is_used());
    let mut stories = (0..100).map(|field| SqContext::Event { field, area_prev: 1 });
    let silent = stories.find(bankless).expect("a story area with no music");
    let audio = place(&iso, FIELD, &recordings("places"));
    for ctx in [silent, FIELD, FIELD] {
        audio.order(music(Some("cave"), None));
        audio.order(Order::Lasting(vec![("hum".into(), [256; 2])]));
        run(&audio, 0.5);
        audio.sq_load(ctx);
        audio.game_start();
        audio.bgm_ctrl(BgmWorld { scene_replaced: true, ..BgmWorld::default() });
        run(&audio, 1.0);
        // A mod's here would be one number all through.
        let right: Vec<i16> = run(&audio, 0.5).into_iter().skip(1).step_by(2).collect();
        let (silence, one) = (right.iter().all(|&r| r == 0), right.iter().all(|&r| r == right[0]));
        assert_eq!((silence, one), (ctx == silent, ctx == silent), "{ctx:?}: the last place's");
    }
    audio.order(music(Some("cave"), None));
    run(&audio, 0.9);
    let (is, at) = heard(&audio, port(&audio, 1));
    assert!(is == 6 && (at - 1.0).abs() < 0.02, "{is} at {at}");
}

/// A field with its music and its wind unheard, and the effects half as loud.
fn quiet(iso: &Path, from: &Arc<Recordings>) -> Audio {
    let audio = place(iso, FIELD, from);
    audio.set_volumes(256, 128, 0);
    run(&audio, 1.0);
    assert!(run(&audio, 0.1).iter().all(|&s| s == 0));
    audio
}

/// Both sides after so many `seconds`.
fn last(audio: &Audio, seconds: f64) -> [i16; 2] {
    let pcm = run(audio, seconds);
    [pcm[pcm.len() - 2], pcm[pcm.len() - 1]]
}

#[track_caller]
fn near([l, r]: [i16; 2], [a, b]: [i16; 2]) {
    assert!((l - a).abs() < 8 && (r - b).abs() < 8, "{l}, {r}");
}

#[test]
fn over_the_rest() {
    let Some(iso) = iso_path() else { return };
    let from = recordings("sounds");
    let audio = quiet(&iso, &from);
    let bell = |sides| Order::Once("Bell".into(), sides);
    audio.order(bell([256, 64]));
    near(last(&audio, 0.2), [4000, 1000]);
    // Two at once, and both stopped.
    audio.order(bell([128, 0]));
    near(last(&audio, 0.2), [6000, 1000]);
    audio.order(Order::Stop("bell".into()));
    near(last(&audio, 0.1), [0, 0]);
    audio.order(bell([256, 256]));
    near(last(&audio, 0.6), [0, 0]);

    // One that goes on, louder to one side and to the other.
    let hum = |sides| Order::Lasting(vec![("hum".into(), sides)]);
    audio.order(hum([256, 0]));
    near(last(&audio, 2.5), [2000, 0]);
    audio.order(hum([64, 512]));
    near(last(&audio, 0.2), [500, 4000]);
    let state = audio.snapshot();
    audio.order(Order::Lasting(Vec::new()));
    near(last(&audio, 0.2), [0, 0]);
    audio.restore(state).unwrap();
    near(last(&audio, 0.1), [500, 4000]);
    // Not while the next place is loaded.
    audio.game_interrupt(true);
    near(last(&audio, 0.2), [0, 0]);

    // One no mod has is silence.
    let audio = quiet(&iso, &from);
    audio.order(Order::Once("nothing".into(), [256; 2]));
    audio.order(music(Some("nothing"), None));
    near(last(&audio, 0.2), [0, 0]);
}

/// Who speaks in the window is heard as loud as the game's voices, one at a
/// time, until it goes on; who speaks elsewhere is not cut short by them.
#[test]
fn a_voice_at_a_time() {
    let Some(iso) = iso_path() else { return };
    let dir = std::env::temp_dir().join(format!("piney-brought-voices-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let of = [("Keeper.0000002a", 4000, 2.0), ("0000002b", -4000, 2.0), ("chime", 2000, 0.5)];
    for (name, level, seconds) in of {
        let pcm = vec![level; (seconds * 96_000.0) as usize];
        std::fs::write(dir.join(format!("{name}.flac")), flac::encode(&pcm, 2, &[])).unwrap();
    }
    let mut from = Recordings::of([&dir]);
    from.waits = true;
    let audio = quiet(&iso, &Arc::new(from));
    let line = |sums, window| Order::Voice { what: Voice::Line(sums), sides: [256, 128], window };
    // `VOICE_VOL`, whatever the effects are at.
    let loud = |n: f32| [n, n / 2.0].map(|n| (n * 0x6fff as f32 / 32768.0) as i16);
    let silence = [0, 0];

    // The first of the two there is; the next takes its place, though no mod
    // has one for it.
    audio.order(line([0x2a, 0x2b], true));
    near(last(&audio, 0.2), loud(4000.0));
    audio.order(line([1, 0x2b], true));
    near(last(&audio, 0.2), loud(-4000.0));
    audio.order(line([1, 2], true));
    near(last(&audio, 0.2), silence);

    // A rule's own, and one from somewhere, which goes on.
    let state = audio.snapshot();
    audio.order(line([0x2a, 1], false));
    let chime = Voice::Named("Chime.ogg".into());
    audio.order(Order::Voice { what: chime, sides: [256, 128], window: true });
    near(last(&audio, 0.2), loud(6000.0));
    let both = audio.snapshot();
    audio.order(Order::Quiet);
    near(last(&audio, 0.2), loud(4000.0));
    audio.restore(both).unwrap();
    near(last(&audio, 0.1), loud(6000.0));
    audio.order(Order::Stop("chime.ogg".into()));
    near(last(&audio, 0.2), loud(4000.0));
    // The player wants no voices.
    audio.set_shares(Share::NONE, Share::NONE);
    near(last(&audio, 0.2), silence);
    audio.restore(state).unwrap();
    near(last(&audio, 0.1), silence);

    // The game asks for a voice of its own, or for none any more.
    audio.set_shares(Share::ALL, Share::NONE);
    for stop in [true, false] {
        audio.order(line([0x2a, 1], true));
        near(last(&audio, 0.2), loud(4000.0));
        if stop {
            audio.voice_stop();
            near(last(&audio, 0.2), silence);
        } else {
            assert!(audio.voice(1, 0), "event 1 has a voice");
            let pcm = run(&audio, 0.2);
            assert!(pcm[pcm.len() - 200..].iter().any(|&s| s != pcm[pcm.len() - 1]), "the recording goes on");
        }
    }
}
