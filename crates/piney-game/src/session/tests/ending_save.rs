//! The ending's save: event 31 (ENDING) on the desktop - stream 15, the
//! closing lines, the staff roll - and after the roll the save menus
//! (`ccDtMenu` menus 8 and 9) writing the clear data to a memory card.

use std::path::PathBuf;

use piney_desktop::Desktop;
use piney_desktop::card::savesys::{INFO_SIZE, SaveDataInfo, code};
use piney_desktop::card::{FilesCard, MemoryCard};
use piney_input::{Buttons, Raw};

use super::*;

/// story:31 (the desktop with event 31 next) with a card in MEMORY CARD
/// slot 1 at `card`. None without the disc.
fn ending(card: PathBuf) -> Option<Session> {
    ending_on("infection", 31, card, None)
}

/// story:`n` on `disc`'s volume (its ending), the desktop's music set to
/// `dt_bgm` when given, with a card at `card`. None without the disc.
fn ending_on(disc: &str, n: i32, card: PathBuf, dt_bgm: Option<u8>) -> Option<Session> {
    let iso = crate::check_image(disc);
    if !iso.exists() {
        eprintln!("{disc}.iso not present; skipped");
        return None;
    }
    let mut d = Iso::open(&iso).unwrap();
    let archive = Arc::new(Archive::new(d.read_path("DATA/DATA.BIN").unwrap()).unwrap());
    let mut start = crate::mode::start::build(&iso, n).unwrap();
    if let Some(b) = dt_bgm {
        start.state.save.set_u8(offset::DT_BGM, b);
    }
    Some(Session::resume(iso, archive, Some(card), start.state, start.vm, start.at).unwrap())
}

fn desktop(s: &Session) -> Option<&Desktop> {
    match &s.stage {
        Stage::Desktop(d) => d.desktop(),
        _ => None,
    }
}

/// The session played a frame at a time, the last frame kept for shots.
struct Player {
    s: Session,
    pad: Pad,
    frames: u32,
    /// Vertical blanks played: each frame's `ccSystem` frame rate.
    vblanks: u32,
    last: Option<Frame>,
    /// Where [`Player::shot`] writes, when shots are asked for.
    shots: Option<(String, Option<Box<dyn piney_render::Renderer>>)>,
    /// A headless engine every frame's events go to, as `main` routes
    /// them, rendered a vertical blank's samples at a time.
    audio: Option<crate::sound::Audio>,
    /// The music's events by frame, while [`Player::hearing`].
    music: Vec<(u32, Event)>,
}

impl Player {
    fn new(s: Session) -> Self {
        Player {
            s,
            pad: Pad::default(),
            frames: 0,
            vblanks: 0,
            last: None,
            shots: None,
            audio: None,
            music: Vec::new(),
        }
    }

    /// With a headless engine hearing everything from the session's start.
    fn hearing(s: Session) -> Self {
        let audio = crate::sound::Audio::headless(&s.env.iso).unwrap();
        Player { audio: Some(audio), ..Player::new(s) }
    }

    fn step(&mut self, buttons: Buttons) {
        let still = Raw { analog: true, lx: 128, ly: 128, rx: 128, ry: 128, ..Raw::default() };
        self.pad.read(&Raw { buttons, ..still });
        let rate = Mode::frame_rate(&self.s);
        let f = self.s.step(&self.pad);
        let events = self.s.take_events();
        if let Some(a) = &self.audio {
            let music = events.iter().filter(|e| {
                matches!(
                    e,
                    Event::DesktopBgm(_)
                        | Event::Bgm(_)
                        | Event::BgmStream(_)
                        | Event::BgmStreamStop
                        | Event::SqLoad(_)
                        | Event::SqPlay(_)
                        | Event::SqStop(_)
                        | Event::BgmCtrl(_)
                        | Event::HoldBgm
                        | Event::StreamMusic { .. }
                        | Event::StreamBgm(_)
                )
            });
            self.music.extend(music.map(|e| (self.frames, e.clone())));
            crate::handle(events, Some(a));
            a.frame();
            a.render(&mut vec![0i16; 1600 * rate as usize]);
        }
        self.last = Some(f);
        self.frames += 1;
        self.vblanks += rate;
    }

    /// Whether `ccThStaffRoll` runs.
    fn rolling(&self) -> bool {
        desktop(&self.s).is_some_and(Desktop::staff_roll_running)
    }

    /// Whether Quarantine's field roll (`STFROLL_VOL4`) runs.
    fn field_rolling(&self) -> bool {
        matches!(&self.s.stage, Stage::Area(a) if !a.in_town() && a.world().fx().ending_running())
    }

    /// The sequencers playing.
    fn sequences(&self) -> [bool; 3] {
        self.audio.as_ref().map_or([false; 3], |a| a.with_engine(|e| e.seq.each_ref().map(|q| q.playing())))
    }

    /// The ending played, cross every 30 frames for its lines, to the
    /// staff roll's first frame.
    fn play_to_staff_roll(&mut self) {
        for i in 0..20_000u32 {
            if self.rolling() {
                println!("the staff roll at frame {}", self.frames);
                return;
            }
            self.step(if i % 30 == 0 { Buttons::CROSS } else { Buttons::NONE });
        }
        panic!("no staff roll: {}", Mode::title(&self.s));
    }

    /// `n` frames with nothing held.
    fn wait(&mut self, n: u32) {
        for _ in 0..n {
            self.step(Buttons::NONE);
        }
    }

    /// One push, then let go.
    fn tap(&mut self, b: Buttons) {
        self.step(b);
        self.step(Buttons::NONE);
    }

    fn desktop(&self) -> &Desktop {
        desktop(&self.s).expect("not on the desktop")
    }

    fn result(&self) -> u32 {
        self.desktop().data().save_sys.result
    }

    /// Frames with nothing held until ccSaveSys's result is `r`, then 30
    /// more for the menu's wait and the message to come up.
    fn until_result(&mut self, r: u32) {
        for _ in 0..600 {
            if self.result() == r {
                self.wait(30);
                return;
            }
            self.step(Buttons::NONE);
        }
        panic!("no result {r:#x}: {:#x} at frame {}", self.result(), self.frames);
    }

    /// The last frame to `<dir>/<name>.png`, when shots are asked for.
    fn shot(&mut self, name: &str) {
        let (Some((dir, gs)), Some(frame)) = (self.shots.as_mut(), self.last.as_ref()) else { return };
        let g = gs.get_or_insert_with(|| crate::render::headless(self.s.env.archive.clone()).unwrap());
        g.set_overlay(Mode::archive(&self.s));
        g.render(frame);
        let (w, h) = g.target_size();
        let path = format!("{dir}/{name}.png");
        std::fs::write(&path, piney_data::png::encode(w, h, &g.read_back())).unwrap();
        println!("{path}");
    }

    /// The ending played to its save menu: cross every 30 frames (the
    /// closing lines) until menu 8 is up.
    fn play_to_save_menu(&mut self) {
        for i in 0..40_000u32 {
            if desktop(&self.s).is_some_and(|d| d.menu().menu == 8) {
                println!("menu 8 at frame {}", self.frames);
                return;
            }
            self.step(if i % 30 == 0 { Buttons::CROSS } else { Buttons::NONE });
        }
        panic!("no save menu after the staff roll: {}", Mode::title(&self.s));
    }

    /// Menu 8's OK, card slot 1 (no save directory on it: made), the
    /// first file (empty: "Create new data?" YES), "Data saved.", then
    /// cancel back out of the files and the slots.
    fn save_to_first_file(&mut self) {
        self.wait(40);
        self.shot("menu8");
        self.tap(Buttons::CROSS);
        self.until_result(code::SLOT_SELECT);
        self.shot("menu9-slots");
        self.tap(Buttons::CROSS);
        // "There is no saved data for .hack//INFECTION ..." then "Create
        // new save data ...?" YES (NO is chosen first).
        self.until_result(0x1032);
        self.tap(Buttons::CROSS);
        self.until_result(0x8033);
        self.shot("menu9-create");
        self.tap(Buttons::UP);
        self.wait(4);
        self.tap(Buttons::CROSS);
        self.until_result(0x1026);
        self.tap(Buttons::CROSS);
        self.until_result(code::SAVE_SELECT);
        self.shot("menu9-files");
        self.tap(Buttons::CROSS);
        self.until_result(0x801e);
        self.tap(Buttons::UP);
        self.wait(4);
        self.tap(Buttons::CROSS);
        self.until_result(0x101c);
        self.shot("menu9-saved");
        self.tap(Buttons::CROSS);
        self.until_result(code::SAVE_SELECT);
        self.shot("menu9-files-saved");
        self.tap(Buttons::CIRCLE);
        self.until_result(code::SLOT_SELECT);
        self.tap(Buttons::CIRCLE);
        for _ in 0..120 {
            if self.desktop().menu().menu == -1 {
                return;
            }
            self.step(Buttons::NONE);
        }
        panic!("the save menu did not close");
    }
}

/// Event 31 to the end of its staff roll; then the save menus (at the
/// staff roll's frame rate 2) save the clear data to the empty card in
/// slot 1: its directory made, the first file written. Read back: the
/// index's first record used, with the clear flag (1, from the ending's
/// `clear_count`) and the level; the slot file the save, its clear flag
/// set. The menu closed, the staff roll ends and wakes the desktop.
#[test]
fn ending_saves_the_clear_data() {
    let card = empty_card();
    let Some(s) = ending(card.clone()) else { return };
    let mut p = Player::new(s);
    p.play_to_save_menu();
    assert_eq!(p.desktop().frame_rate(), 2, "the staff roll's SetFrameRate(2)");
    let level = p.desktop().state().save.level();
    assert_eq!(p.desktop().state().save.clear_flag(), 1, "clear_count before the roll");
    p.save_to_first_file();
    // The instruction's end: bgm_control, a frame, staff_roll_done.
    p.wait(10);
    assert!(!p.desktop().slept(), "the desktop was not woken");

    let mut c = FilesCard::slot1(piney_data::volume::Volume::Inf, &card);
    let index = c.read_index(0, 1).expect("no index on the card");
    let rec = SaveDataInfo::from_bytes(&index[..INFO_SIZE]);
    assert_eq!((rec.status, rec.clear_flag, rec.level), (1, 1, level), "{rec:?}");
    for i in 1..12 {
        assert_eq!(SaveDataInfo::from_bytes(&index[INFO_SIZE * i..INFO_SIZE * (i + 1)]).status, 0, "record {i}");
    }
    let slot = c
        .read_slot(0, 0, 1, piney_desktop::card::savesys::slot_size(piney_data::volume::Volume::Inf))
        .expect("no first file");
    let saved = piney_data::save::SaveData::from_bytes(&slot).unwrap();
    assert_eq!(saved.clear_flag(), 1);
    assert_eq!(saved.cstr(offset::PL_NAME, 24), p.desktop().state().save.cstr(offset::PL_NAME, 24));
    let _ = std::fs::remove_dir_all(&card);
}

/// Issue #55, from end to end: Infection's clear data as its ending saves
/// it, then Mutation's title on the same card. CONVERT lists the save as
/// "Vol.1 CLEAR" and carries it: the desktop starts on the player's name,
/// level and play time, event 100 done; its setup runs with the scripts,
/// and the desktop plays on the carried name.
#[test]
fn the_ending_s_save_converts_into_mutation() {
    let card = empty_card();
    let Some(s) = ending(card.clone()) else { return };
    let mut p = Player::new(s);
    p.play_to_save_menu();
    p.save_to_first_file();
    let ended = p.desktop().state().save.clone();
    let Some((mut s, mut pad)) = super::convert::convert_list(&card, piney_data::volume::Volume::Mut, true) else {
        return;
    };
    let rec = title(&s).unwrap().demo.save_sys().record_prev(0);
    assert_eq!((rec.status, rec.clear_flag, rec.level), (1, 1, ended.level()));
    let save = super::convert::convert_chosen(&mut s, &mut pad);
    assert_eq!(save.cstr(offset::PL_NAME, 24), ended.cstr(offset::PL_NAME, 24));
    assert_eq!((save.clear_flag(), save.level()), (1, ended.level()));
    assert!((rec.playtime..rec.playtime + 120).contains(&save.play_time()), "the saved play time");
    assert_ne!(save.event_flag(100) & piney_data::save::EVENT_DONE, 0, "ccStartEventConvert");
    // Mutation's setup (no name entry: newGameFlag is not 0) to its
    // desktop, which keeps the carried name.
    settle(&mut s, &mut pad);
    run(&mut s, &mut pad, 0..300, &[]);
    assert!(matches!(s.stage, Stage::Desktop(_)), "{}", Mode::title(&s));
    let now = s.save_mut().expect("the desktop's save");
    assert_eq!(now.cstr(offset::PL_NAME, 24), ended.cstr(offset::PL_NAME, 24));
    let _ = std::fs::remove_dir_all(&card);
}

/// `VOICE/BGM.BIN` track 1, the staff roll's music: 46,073,124 bytes of
/// 16-bit stereo at 48 kHz.
const ROLL_MUSIC_SECONDS: f64 = 46_073_124.0 / 4.0 / 48_000.0;

/// The staff roll's two generators as the game starts them: `srand` of
/// `ccSys.count` (+0x358, the frames since power-on, as for every mode),
/// and `ccRand` where the last scene left it, not a fresh boot's.
#[test]
fn the_staff_roll_draws_from_the_frames_and_the_last_scenes_ccrand() {
    use piney_data::rand::{Genrand, Rand, Rng};
    let iso = crate::check_image("infection");
    if !iso.exists() {
        return;
    }
    let mut disc = Iso::open(&iso).unwrap();
    let archive = Arc::new(Archive::new(disc.read_path("DATA/DATA.BIN").unwrap()).unwrap());
    let mut start = crate::mode::start::build(&iso, 31).unwrap();
    // As a field's set-up would leave it, some draws on.
    let mut left = Genrand::seeded(4352);
    (0..1000).for_each(|_| _ = left.rand());
    start.state.main.gens.cc = left.clone();
    let s = Session::resume(iso, archive, Some(empty_card()), start.state, start.vm, start.at).unwrap();
    let mut p = Player::new(s);
    p.play_to_staff_roll();
    // The roll's first frame is still to come: main's memory holds the
    // srand and ccRand as the last scene left it.
    let main = &p.desktop().state().main;
    assert_eq!(main.gens.rand, Rand::new(u64::from(p.s.sys_frames)), "srand(ccSys.count)");
    assert_eq!(main.gens.cc, left, "ccRand as the last scene left it");
}

/// Issue #46. Event 31's `frame_rate 2` just before `staff_roll` holds for
/// the whole roll. After the frame it starts in, `ccThStaffRoll` runs two
/// frames of `Breath` and its 7,230 `Main`s (the game's own, in
/// `staffroll_fixture.txt`), two vertical blanks each: as long as its
/// music (239.96 s), not half of it.
#[test]
fn the_staff_roll_runs_at_the_music_s_pace() {
    let Some(s) = ending(empty_card()) else { return };
    let mut p = Player::new(s);
    p.play_to_staff_roll();
    let (frames, vblanks) = (p.frames, p.vblanks);
    let mut rates = std::collections::BTreeSet::new();
    while p.rolling() {
        rates.insert(Mode::frame_rate(&p.s));
        p.step(Buttons::NONE);
        assert!(p.frames - frames < 20_000, "the staff roll does not end");
    }
    let (frames, vblanks) = (p.frames - frames, p.vblanks - vblanks);
    let seconds = f64::from(vblanks) / 60.0;
    println!("the staff roll: {frames} frames, {vblanks} vertical blanks, {seconds:.2} s, rates {rates:?}");
    assert_eq!(rates.into_iter().collect::<Vec<_>>(), [2], "the roll's frame rate");
    assert_eq!(frames, 2 + 7230, "the roll's frames after its first");
    assert!((ROLL_MUSIC_SECONDS..ROLL_MUSIC_SECONDS + 2.0).contains(&seconds), "{seconds:.2} s");
}

/// Issue #45. Event 31's `sound 10` (block 0, at phase 2) holds the
/// desktop's `ccSndBgmCtrl`: its theme is loaded (`ccSndChangeData`) but
/// never started, so only `BGM.BIN` track 1 sounds through the roll. The
/// `ccSndBgmCtrl` after the save menus starts the theme (sequence 0, or 1
/// for rows 27 and 7). Every frame's events go to the engine from the
/// session's start.
#[test]
fn the_staff_roll_plays_over_no_desktop_theme() {
    let Some(s) = ending(empty_card()) else { return };
    let mut p = Player::hearing(s);
    p.play_to_staff_roll();
    assert_eq!(p.sequences(), [false; 3], "the desktop's theme before the roll");
    let mut streamed = 0u32;
    while p.rolling() {
        p.step(Buttons::NONE);
        assert_eq!(p.sequences(), [false; 3], "a sequence under the roll at its frame {}", p.frames);
        streamed += u32::from(p.audio.as_ref().unwrap().bgm_streaming());
    }
    assert!(streamed > 7000, "BGM.BIN track 1 streamed {streamed} frames");
    // Menu 8's cancel; then the instruction's ccSndBgmCtrl and wake.
    for _ in 0..600 {
        if p.desktop().menu().menu == 8 {
            break;
        }
        p.step(Buttons::NONE);
    }
    p.wait(40);
    p.tap(Buttons::CIRCLE);
    for _ in 0..120 {
        if !p.desktop().slept() {
            break;
        }
        p.step(Buttons::NONE);
    }
    assert!(!p.desktop().slept(), "the desktop was not woken");
    p.wait(10);
    let sq = if matches!(p.desktop().state().dt_bgm(), 27 | 7) { 1 } else { 0 };
    assert!(p.sequences()[sq], "the desktop's theme after the roll: {:?}", p.sequences());
}

/// The save menus after the staff roll to `PINEY_SHOTS` (default
/// /mnt/data/claude/scratch/savemenus/shots): menu 8's question, menu 9's
/// card slots, the question, the files before and after the save.
#[test]
#[ignore]
fn save_menu_shots() {
    let dir = std::env::var("PINEY_SHOTS").unwrap_or_else(|_| "/mnt/data/claude/scratch/savemenus/shots".into());
    std::fs::create_dir_all(&dir).unwrap();
    let card = empty_card();
    let Some(s) = ending(card.clone()) else { return };
    let mut p = Player::new(s);
    p.shots = Some((dir, None));
    p.play_to_save_menu();
    p.save_to_first_file();
    let _ = std::fs::remove_dir_all(&card);
}

/// Issues #73 and #75: each ending (Infection's 31, Mutation's 116,
/// Outbreak's 219, Quarantine's 314) from its first frame to menu 8, under
/// the desktop music rows a player picks (15 the reporter's, 47, 27): no
/// sequence plays. Outbreak's `sound 10` comes in the frame its set-up
/// pass settles; Quarantine's pass at phase 2 plays its streams at rate 2
/// to their end, its roll is the field's, and its `staff_roll` grants
/// wallpapers 77-86 (Outbreak's after its roll 57-66). After menu 8's
/// cancel the theme plays: on Quarantine once `mode 3`'s desktop is set up.
/// Japan's endings under the first of the rows.
#[test]
fn every_ending_plays_over_no_desktop_theme() {
    use piney_data::volume::Volume;
    let rows = [15u8, 47, 27];
    let endings = [
        (31, Volume::Inf, None, &rows[..]),
        (116, Volume::Mut, None, &rows[..]),
        (219, Volume::Out, Some(57..=66), &rows[..]),
        (314, Volume::Qua, Some(77..=86), &rows[..]),
        (31, Volume::InfJp, None, &rows[..1]),
        (116, Volume::MutJp, None, &rows[..1]),
        (219, Volume::OutJp, Some(57..=66), &rows[..1]),
    ];
    for (n, volume, wallpapers, rows) in endings {
        let (disc, ok) = (volume.dir(), confirm(volume));
        let back = if ok == Buttons::CROSS { Buttons::CIRCLE } else { Buttons::CROSS };
        for &dt in rows {
            let Some(s) = ending_on(disc, n, empty_card(), Some(dt)) else { continue };
            let mut p = Player::hearing(s);
            let (mut first, mut rolled, mut early) = (None, 0u32, None);
            for i in 0..60_000u32 {
                if desktop(&p.s).is_some_and(|d| d.menu().menu == 8) {
                    break;
                }
                let rolling = p.rolling() || p.field_rolling();
                rolled += u32::from(rolling);
                // Quarantine's pass at phase 2 plays its streams to their
                // end and leaves for field 126: no desktop before the roll.
                if volume == Volume::Qua && rolled == 0 && early.is_none() && desktop(&p.s).is_some() {
                    early = Some((p.frames, Mode::title(&p.s)));
                }
                p.step(if !rolling && i % 30 == 0 { ok } else { Buttons::NONE });
                if first.is_none() && p.sequences() != [false; 3] {
                    first = Some((p.frames, p.sequences(), Mode::title(&p.s)));
                }
            }
            println!("{disc} {n} dtBgm {dt}: rolled {rolled} frames, first sequence {first:?}");
            assert!(rolled > 7000, "{disc}: no staff roll");
            assert!(first.is_none(), "{disc} dtBgm {dt}: a sequence under the ending: {first:?}");
            assert!(early.is_none(), "{disc}: the desktop before the roll: {early:?}");
            assert!(p.desktop().menu().menu == 8, "{disc}: no menu 8: {}", Mode::title(&p.s));
            assert!(p.desktop().staff_roll().is_none() || volume != Volume::Qua, "Quarantine's desktop rolled");
            if let Some(ids) = wallpapers.clone() {
                let save = &p.desktop().state().save;
                let got: Vec<i16> = ids
                    .clone()
                    .filter(|&k| save.dt_wallpaper_list(((k - 1) / 32) as usize) >> ((k - 1) % 32) & 1 != 0)
                    .collect();
                assert_eq!(got, ids.collect::<Vec<_>>(), "{disc}: the staff roll's wallpapers");
            }
            p.wait(40);
            p.tap(back);
            let sq = usize::from(piney_sound::driver::desktop_second(volume, i32::from(dt)));
            let mut after = None;
            for k in 0..900u32 {
                if p.sequences()[sq] {
                    after = Some(k);
                    break;
                }
                p.step(Buttons::NONE);
            }
            println!("{disc} dtBgm {dt}: the theme {after:?} frames after the cancel");
            assert!(after.is_some(), "{disc} dtBgm {dt}: the theme after the roll: {:?}", p.sequences());
        }
    }
}
