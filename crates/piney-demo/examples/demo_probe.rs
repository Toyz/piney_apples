//! Answers `tools/test_demo_rs.py`: runs pieces of the title's logic on states
//! it is given and prints one JSON line per request, so the test can run the
//! same states through the game's own code in eemu (`demo_probe ISO <
//! requests`, built with the `trace` feature). Every request starts from a
//! fresh `ccOpening_Control` after `SetNeutral`; numbers may be hex, floats
//! travel as their bit patterns. The requests name the function they run
//! (`movecur`, `switch`, `neutral`, `fade`, `animate`, `play*`, `newgame`,
//! `draw`, `main`, `logo`, `boot`, `thread`, `load`, `loadgame`, `lit`, ...).

use piney_data::keyed::Keyed;
use std::collections::HashMap;
use std::io::BufRead;
use std::sync::Arc;

use piney_data::archive::Archive;
use piney_data::iso::Iso;
use piney_data::volume::Volume;
use piney_demo::card::SaveSysTask;
use piney_demo::dataload::{self, DataLoad, Draw, Keys};
use piney_demo::dialog::DialogAssets;
use piney_demo::newgame::{NewGameTables, load_game, new_game};
use piney_demo::opening::{Env, Opening};
use piney_demo::seam::{MenuFrame, SystemMenu};
use piney_demo::{Control, Phase, Request, task};
use piney_desktop::assets::SceneFile;
use piney_desktop::card::FilesCard;
use piney_desktop::card::savesys::{OPERATE_TITLE, SaveSys};
use piney_desktop::draw::anm::{Ctx, trace};
use piney_desktop::draw::fade::{ScFade, colour};
use piney_desktop::draw::view::View;
use piney_input::{Buttons, Pad};
use piney_probe::{Arg, Command, Error, HexBytes, Radix, Words, until_end};

/// A system menu stuck at one `CheckMenuType`, recording the requests.
#[derive(Default)]
struct Menu {
    ty: i32,
    request: i16,
    display: Option<bool>,
}

impl SystemMenu for Menu {
    fn request(&mut self, n: i16) {
        self.request = n;
    }

    fn set_display(&mut self, on: bool) {
        self.display = Some(on);
    }

    fn menu_type(&self) -> i32 {
        self.ty
    }

    fn frame(&mut self, _x: &mut MenuFrame) {}
}

/// The probe's disc's volume, once read.
static DISC: std::sync::OnceLock<Volume> = std::sync::OnceLock::new();

/// The boot's OK and cancel buttons: the disc's region's.
fn buttons() -> (u32, u32) {
    disc().region().pick((0x40, 0x20), (0x20, 0x40))
}

fn disc() -> Volume {
    DISC.get().copied().unwrap_or(Volume::Inf)
}

/// The test's requests. Numbers are decimal (or hex after `0x`), floats
/// their bit patterns.
#[derive(Command)]
enum Req {
    Vol(i16),
    /// The state, then `pad` lines to `end`.
    Movecur {
        cur: i32,
        push_flg: i16,
        push_cnt: i16,
        repeat: i16,
        demo: i32,
        paro: bool,
    },
    Switch {
        cur: i32,
        paro: bool,
    },
    Neutral {
        nut: i32,
        cur: i32,
        push: u32,
        paro: bool,
    },
    Change {
        mode: i32,
    },
    Movecount {
        act: i32,
        demo: i32,
    },
    Fade(Vec<FadeOp>),
    Transp {
        main: i32,
        dat: i32,
        opt: i32,
        wait: i32,
        transp: u32,
        ico: u32,
        win: u32,
        menu: i32,
        paro: bool,
    },
    /// The acts, the icon's turn and the labels whose animations run forward.
    Animate {
        main: i32,
        dat: i32,
        opt: i32,
        paro: bool,
        rot: u32,
        fwd: Vec<String>,
    },
    Setn {
        lock: bool,
        cur: i32,
        paro: bool,
        transp: u32,
        ico: u32,
    },
    Setnew,
    Setparo,
    Setload {
        act: i32,
        paro: bool,
    },
    Setopt {
        mode: i32,
        paro: bool,
    },
    Setnext {
        mode: i32,
        paro: bool,
    },
    /// `result` is what Main_Control is made to return: -1 a cancel, 1 a
    /// load, 0 nothing.
    Playload {
        act: i32,
        sw: i32,
        flash: i32,
        load: bool,
        result: i64,
        paro: bool,
    },
    Playnext {
        act: i32,
        sw: i32,
        flash: i32,
        load: bool,
        result: i64,
        paro: bool,
    },
    Playopt {
        act: i32,
        sw: i32,
        request: i32,
        push: u32,
        paro: bool,
    },
    Playnew {
        nesw: i32,
    },
    Playparo {
        nesw: i32,
    },
    Main {
        main: i32,
        mask: i32,
        push: u32,
        nut: i32,
        dat: i32,
        opt: i32,
        fwd: Vec<String>,
    },
    /// ccSaveData::NewGame on that save, at its address.
    Newgame {
        sw: i32,
        #[command(hex)]
        va: u32,
        save: HexBytes,
    },
    Consts,
    Draw {
        act: i32,
        paro: bool,
    },
    Logo {
        act: i32,
        skip: bool,
    },
    /// `frame` lines to `end`.
    Boot,
    /// `RESET SKIPS BOOT MAIN FRAMES`, the lists comma-separated.
    Thread {
        reset: i64,
        skips: List,
        boot: List,
        main: List,
        frames: usize,
    },
    /// The card's directory, the port and file, then `frame` lines to `end`.
    Load {
        card: String,
        port: i32,
        file: i32,
    },
    Loadnext {
        card: String,
        port: i32,
        file: i32,
    },
    Loadgame {
        #[command(hex)]
        va: u32,
        save: HexBytes,
    },
    Lit(Vec<i64>),
}

/// One of `fade`'s steps: `flash:T:C`, `flash3:A:B:C:D`, `fadein:T:C:D`,
/// `send:N` (N frames drawn).
enum FadeOp {
    Flash(i16, u32),
    Flash3(i16, i16, i16, u32),
    FadeIn(i16, u32, u32),
    Send(i64),
}

impl Arg for FadeOp {
    fn take(w: &mut Words<'_>, _: Radix) -> Result<FadeOp, Error> {
        let word = w.word("a fade step")?;
        let bad = || Error::Bad { what: "a fade step", word: word.into() };
        let mut parts = word.split(':');
        let op = parts.next().ok_or_else(bad)?;
        let a: Vec<i64> = parts.map(|x| x.parse().map_err(|_| bad())).collect::<Result<_, _>>()?;
        Ok(match (op, &a[..]) {
            ("flash", &[t, c]) => FadeOp::Flash(t as i16, c as u32),
            ("flash3", &[x, y, z, c]) => FadeOp::Flash3(x as i16, y as i16, z as i16, c as u32),
            ("fadein", &[t, c, d]) => FadeOp::FadeIn(t as i16, c as u32, d as u32),
            ("send", &[n]) => FadeOp::Send(n),
            _ => return Err(bad()),
        })
    }
}

/// `-` for none, or numbers joined by commas.
struct List(Vec<i32>);

impl Arg for List {
    fn take(w: &mut Words<'_>, _: Radix) -> Result<List, Error> {
        let word = w.word("a list")?;
        if word == "-" {
            return Ok(List(Vec::new()));
        }
        word.split(',')
            .map(|x| x.parse().map_err(|_| Error::Bad { what: "a list", word: word.into() }))
            .collect::<Result<_, _>>()
            .map(List)
    }
}

/// movecur's pads.
#[derive(Command)]
enum CurStep {
    Pad { push: u32, unpush: u32, repeat: u32 },
}

/// boot's frames: the card's result (-99 to leave it), then the pad.
#[derive(Command)]
enum BootStep {
    Frame { result: i64, push: u32, unpush: u32, repeat: u32 },
}

/// load's frames: the pad, then the frame count.
#[derive(Command)]
enum LoadStep {
    Frame { push: u32, unpush: u32, repeat: u32, count: u32 },
}

/// A `set*` request on a fresh title: the call, then its state.
fn set_screen(files: &[Keyed<SceneFile>], vol: i16, paro: bool, call: impl FnOnce(&mut Opening)) {
    let mut o = fresh(files, vol, paro, HashMap::new());
    o.main_act = 0;
    o.trans_wait = 9;
    o.opt_sw = 9;
    call(&mut o);
    let c = trace::stop();
    println!("[{},{},{},{}]", o.main_act, o.trans_wait, o.opt_sw, calls(&c));
}

/// Labels kept for the run (the title's forward map keys them by
/// `&'static str`).
fn leak(labels: Vec<String>) -> HashMap<&'static str, bool> {
    labels.into_iter().map(|l| (&*Box::leak(l.into_boxed_str()), true)).collect()
}

fn calls(c: &[(&'static str, &'static str, String)]) -> String {
    let v: Vec<String> = c.iter().map(|(op, l, a)| format!("[\"{op}\",\"{l}\",\"{a}\"]")).collect();
    format!("[{}]", v.join(","))
}

fn ses(req: &[Request]) -> String {
    let v: Vec<String> = req
        .iter()
        .filter_map(|r| match r {
            Request::Se(s) => Some(s.to_string()),
            _ => None,
        })
        .collect();
    format!("[{}]", v.join(","))
}

fn fade_state(f: &ScFade) -> String {
    let v: Vec<String> = f
        .elems
        .iter()
        .map(|e| format!("[{},{},{},{},{},{},{}]", e.status, e.cnt, e.tcnt, e.tcnt_back, e.tcnt_hold, e.col0, e.col1))
        .collect();
    format!("[{}]", v.join(","))
}

fn pad(push: u32, unpush: u32, repeat: u32) -> Pad {
    Pad { push: Buttons(push), unpush: Buttons(unpush), repeat: Buttons(repeat), ..Pad::default() }
}

fn tps(o: &Opening) -> String {
    let mut v: Vec<String> = o.a_ico.iter().map(|a| a.localtp.to_bits().to_string()).collect();
    v.extend(o.a_app.iter().map(|a| a.localtp.to_bits().to_string()));
    v.push(o.a_win.localtp.to_bits().to_string());
    format!("[{}]", v.join(","))
}

/// A fresh control of volume `vol` (its `title<vol>`) with SetNeutral
/// run, and the trace started.
fn fresh(files: &[Keyed<SceneFile>], vol: i16, paro: bool, fwd: HashMap<&'static str, bool>) -> Opening {
    let mut o = Opening::new(files[(vol.clamp(1, 4) - 1) as usize].clone());
    o.now_vol = vol;
    o.paro_flg = paro;
    trace::start(HashMap::new());
    o.set_neutral();
    trace::stop();
    trace::start(fwd);
    o
}

/// The world `Env` points into.
struct World {
    ctx: Ctx,
    req: Vec<Request>,
    fade: ScFade,
    menu: Menu,
    sys: SaveSys,
    parody: bool,
}

impl World {
    fn new(menu_type: i32) -> Self {
        World {
            ctx: Ctx::new(View::default()),
            req: Vec::new(),
            fade: ScFade::default(),
            menu: Menu { ty: menu_type, ..Menu::default() },
            // The disc's own ccSaveSys (its volumeNum).
            sys: SaveSys::new(disc()),
            parody: false,
        }
    }

    fn env<'a>(&'a mut self, pad: &'a Pad) -> Env<'a> {
        Env {
            ctx: &mut self.ctx,
            pad,
            ok: buttons().0,
            cancel: buttons().1,
            count: 0,
            main_vol: 0x3fff,
            req: &mut self.req,
            fade: &mut self.fade,
            menu: &mut self.menu,
            sys: &mut self.sys,
            parody_flag: &mut self.parody,
            dialog: None,
        }
    }
}

/// `ccThDemo`'s control with `PlayBootMemCard` and `Main` scripted.
struct Script {
    boot: Vec<i32>,
    main: Vec<i32>,
    logo_act: i32,
    events: Vec<String>,
    /// `m_NowVol`: the volume the requests run as (`vol N`).
    vol: i16,
}

impl Control for Script {
    fn play_boot_mem_card(&mut self, _env: &mut Env) -> i32 {
        self.events.push("[\"boot\"]".into());
        if self.boot.is_empty() { 1 } else { self.boot.remove(0) }
    }

    fn main(&mut self, _env: &mut Env) -> i32 {
        self.events.push("[\"main\"]".into());
        if self.main.is_empty() { 0 } else { self.main.remove(0) }
    }

    fn logo_act(&self) -> i32 {
        self.logo_act
    }

    fn set_logo_act(&mut self, act: i32) {
        self.logo_act = act;
    }

    fn parody_item(&self) -> bool {
        false
    }

    fn volume(&self) -> i16 {
        self.vol
    }
}

fn request_event(r: &Request) -> Option<String> {
    Some(match r {
        Request::SqStop(n) => format!("[\"sqstop\",{n}]"),
        Request::SqPlay(n) => format!("[\"sq\",{n}]"),
        Request::MainVolume(v) => format!("[\"vol\",{v}]"),
        Request::Movie { path, audio } => format!("[\"mpeg\",\"{path}\",{}]", *audio as i32),
        Request::Stream { num, .. } => format!("[\"stream\",{num}]"),
        Request::NewGame { .. } => "[\"newgame\",0]".into(),
        Request::LoadGame => "[\"loadgame\"]".into(),
        Request::ConvGame => "[\"convgame\"]".into(),
        Request::SqFade { seq, volume, time, mode } => format!("[\"sqfade\",{seq},{volume},{time},{mode}]"),
        Request::ChangeMode { num, sf } => format!("[\"change\",{num},{sf}]"),
        _ => return None,
    })
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let iso_path = std::env::args().nth(1).unwrap_or_else(|| "work/infection/infection.iso".into());
    let mut iso = Iso::open(&iso_path)?;
    let disc = iso.volume()?;
    let _ = DISC.set(disc);
    let archive = Arc::new(Archive::new(iso.read_path("DATA/DATA.BIN")?)?);
    let file = SceneFile::read(&archive, piney_demo::names::TITLE_FILE)?;
    // Each volume's title (Infection's archive has all four), and the
    // volume the requests after a `vol N` line run as.
    let mut files = vec![file];
    for v in [Volume::Mut, Volume::Out, Volume::Qua] {
        files.push(SceneFile::read(&archive, piney_demo::names::title_file(v))?);
    }
    let mut vol = disc.number() as i16;
    let tables = NewGameTables::of(disc);
    // The load screens' texts and fonts: the disc's own.
    let fonts = piney_desktop::assets::read_fonts(disc, &archive)?;
    let assets = DialogAssets::read(disc, fonts, &files[(disc.number() - 1) as usize])?;
    let stdin = std::io::stdin();
    let mut lines = stdin.lock().lines();
    while let Some(line) = lines.next() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        match Req::parse(&line)? {
            Req::Vol(v) => vol = v,
            Req::Movecur { cur, push_flg, push_cnt, repeat, demo, paro } => {
                let mut o = fresh(&files, vol, paro, HashMap::new());
                (o.nut_cur_no, o.rep.push_flg, o.rep.push_cnt, o.rep.repeat_count, o.demo_count) =
                    (cur, push_flg, push_cnt, repeat, demo);
                trace::stop();
                let mut out = Vec::new();
                for CurStep::Pad { push, unpush, repeat } in until_end(&mut lines)? {
                    trace::start(HashMap::new());
                    let mut req = Vec::new();
                    o.move_cur_nut(&pad(push, unpush, repeat), &mut req);
                    let c = trace::stop();
                    out.push(format!(
                        "[{},{},{},{},{},{},{}]",
                        o.nut_cur_no,
                        o.rep.push_flg,
                        o.rep.push_cnt,
                        o.rep.repeat_count,
                        o.demo_count,
                        ses(&req),
                        calls(&c)
                    ));
                }
                println!("[{}]", out.join(","));
            }
            Req::Switch { cur, paro } => {
                let mut o = fresh(&files, vol, paro, HashMap::new());
                o.switch_cur(cur);
                println!("{}", calls(&trace::stop()));
            }
            Req::Neutral { nut, cur, push, paro } => {
                let mut o = fresh(&files, vol, paro, HashMap::new());
                o.nut_act = nut;
                o.nut_cur_no = cur;
                let p = pad(push, 0, 0);
                let mut w = World::new(-1);
                o.play_neutral(&mut w.env(&p));
                let c = trace::stop();
                println!(
                    "[{},{},{},{},{},{}]",
                    o.nut_act,
                    o.main_act,
                    o.nut_cur_no,
                    o.flash_flg as i32,
                    ses(&w.req),
                    calls(&c)
                );
            }
            Req::Change { mode } => {
                let mut o = fresh(&files, vol, false, HashMap::new());
                trace::stop();
                o.main_act = 0;
                o.change_main_act(mode);
                println!("[{},{}]", o.main_act, o.flash_flg as i32);
            }
            Req::Movecount { act, demo } => {
                let mut o = fresh(&files, vol, false, HashMap::new());
                trace::stop();
                (o.main_act, o.demo_count) = (act, demo);
                let mut f = ScFade::default();
                o.move_count(&mut f);
                println!("[{},{},{},{}]", o.main_act, o.demo_count, o.start_mode, fade_state(&f));
            }
            Req::Fade(ops) => {
                let mut f = ScFade::default();
                let mut out = Vec::new();
                for op in ops {
                    match op {
                        FadeOp::Flash(t, c) => {
                            f.flash(t, c);
                        }
                        FadeOp::Flash3(x, y, z, c) => {
                            f.flash3(x, y, z, c);
                        }
                        FadeOp::FadeIn(t, c, d) => {
                            f.entry(t, c, d);
                        }
                        FadeOp::Send(n) => {
                            for _ in 0..n {
                                let drawn: Vec<String> = f
                                    .advance()
                                    .iter()
                                    .map(|&(c0, c1, cnt, t)| {
                                        let c = colour(c0, c1, cnt as u32, t as u32);
                                        format!("[{},{},{},{}]", c[0], c[1], c[2], c[3])
                                    })
                                    .collect();
                                out.push(format!("[[{}],{}]", drawn.join(","), fade_state(&f)));
                            }
                        }
                    }
                }
                println!("[{}]", out.join(","));
            }
            Req::Transp { main, dat, opt, wait, transp, ico, win, menu, paro } => {
                let mut o = fresh(&files, vol, paro, HashMap::new());
                trace::stop();
                (o.main_act, o.dat_act, o.opt_act, o.trans_wait) = (main, dat, opt, wait);
                o.transp = f32::from_bits(transp);
                o.transp_ico = f32::from_bits(ico);
                o.transp_win = f32::from_bits(win);
                for a in o.a_ico.iter_mut().chain(o.a_app.iter_mut()) {
                    a.localtp = 1.0;
                }
                o.a_win.localtp = 1.0;
                let menu = Menu { ty: menu, ..Menu::default() };
                o.all_transparency(&menu);
                println!(
                    "[{},{},{},{},{}]",
                    o.transp.to_bits(),
                    o.transp_ico.to_bits(),
                    o.transp_win.to_bits(),
                    o.trans_wait,
                    tps(&o)
                );
            }
            Req::Animate { main, dat, opt, paro, rot, fwd } => {
                let mut o = fresh(&files, vol, paro, leak(fwd));
                (o.main_act, o.dat_act, o.opt_act) = (main, dat, opt);
                o.rot_ico = [0.0, f32::from_bits(rot), 0.0];
                (o.ne_sw, o.dat_sw, o.opt_sw) = (7, 7, 7);
                o.all_animate();
                let c = trace::stop();
                println!("[{},{},{},{},{}]", o.ne_sw, o.dat_sw, o.opt_sw, o.rot_ico[1].to_bits(), calls(&c));
            }
            Req::Setn { lock, cur, paro, transp, ico } => {
                let mut o = fresh(&files, vol, paro, HashMap::new());
                o.nut_lock = lock;
                o.nut_cur_no = cur;
                o.transp = f32::from_bits(transp);
                o.transp_ico = f32::from_bits(ico);
                o.main_act = 0;
                o.demo_count = 99;
                o.set_neutral();
                let c = trace::stop();
                println!("[{},{},{},{},{}]", o.main_act, o.demo_count, o.nut_lock as i32, tps(&o), calls(&c));
            }
            r @ (Req::Setnew | Req::Setparo) => {
                let mut o = fresh(&files, vol, false, HashMap::new());
                o.main_act = 0;
                if matches!(r, Req::Setnew) {
                    o.set_new_game();
                } else {
                    o.set_parody_game();
                }
                println!("[{},{}]", o.main_act, calls(&trace::stop()));
            }
            Req::Setload { act, paro } => set_screen(&files, vol, paro, |o| {
                o.dat_act = act;
                o.set_data_load();
            }),
            Req::Setnext { mode, paro } => set_screen(&files, vol, paro, |o| o.set_next_data(mode)),
            Req::Setopt { mode, paro } => set_screen(&files, vol, paro, |o| o.set_option(mode)),
            Req::Playload { act, sw, flash, load, result, paro } => {
                let mut o = fresh(&files, vol, paro, HashMap::new());
                (o.dat_act, o.dat_sw, o.flash_count, o.load_sw) = (act, sw, flash, load);
                (o.main_act, o.start_mode, o.mask, o.transp, o.transp_ico) = (7, 0, 0, 0.5, 0.25);
                // DataLoad_Control::Main_Control made to return RESULT: a
                // cancel push on the slot choice (-1), a load flagged in
                // LoadData (1), nothing (0).
                let p = if result == -1 { pad(buttons().1, 0, buttons().1) } else { Pad::default() };
                if result == 1 {
                    o.data_load.data.slot_proc = 3;
                    o.data_load.data.load_flg = true;
                }
                let mut w = World::new(-1);
                o.play_data_load(&mut w.env(&p));
                let c = trace::stop();
                println!(
                    "[{},{},{},{},{},{},{},{},{},{},{}]",
                    o.dat_act,
                    o.dat_sw,
                    o.flash_count,
                    o.load_sw as i32,
                    o.main_act,
                    o.start_mode,
                    o.mask,
                    o.transp.to_bits(),
                    o.transp_ico.to_bits(),
                    fade_state(&w.fade),
                    calls(&c)
                );
            }
            Req::Playnext { act, sw, flash, load, result, paro } => {
                let mut o = fresh(&files, vol, paro, HashMap::new());
                (o.next_act, o.next_sw, o.flash_count, o.load_sw) = (act, sw, flash, load);
                (o.main_act, o.start_mode, o.mask, o.transp, o.transp_ico) = (11, 0, 0, 0.5, 0.25);
                // NextDataLoad_Control::Main_Control made to return RESULT,
                // as for playload.
                let p = if result == -1 { pad(buttons().1, 0, buttons().1) } else { Pad::default() };
                if result == 1 {
                    o.next_load.data.slot_proc = 3;
                    o.next_load.data.load_flg = true;
                }
                let mut w = World::new(-1);
                o.play_next_data(&mut w.env(&p));
                let c = trace::stop();
                println!(
                    "[{},{},{},{},{},{},{},{},{},{},{}]",
                    o.next_act,
                    o.next_sw,
                    o.flash_count,
                    o.load_sw as i32,
                    o.main_act,
                    o.start_mode,
                    o.mask,
                    o.transp.to_bits(),
                    o.transp_ico.to_bits(),
                    fade_state(&w.fade),
                    calls(&c)
                );
            }
            Req::Playopt { act, sw, request, push, paro } => {
                let mut o = fresh(&files, vol, paro, HashMap::new());
                (o.opt_act, o.opt_sw) = (act, sw);
                (o.main_act, o.mask, o.transp, o.transp_ico, o.trans_wait) = (9, 0, 0.5, 0.25, 5);
                let p = pad(push, 0, 0);
                let mut w = World::new(request);
                o.play_option(&mut w.env(&p));
                let c = trace::stop();
                println!(
                    "[{},{},{},{},{},{},{},{},{}]",
                    o.opt_act,
                    o.opt_sw,
                    o.main_act,
                    o.mask,
                    o.transp.to_bits(),
                    o.transp_ico.to_bits(),
                    o.trans_wait,
                    w.menu.request,
                    calls(&c)
                );
            }
            r @ (Req::Playnew { nesw } | Req::Playparo { nesw }) => {
                let mut o = fresh(&files, vol, false, HashMap::new());
                trace::stop();
                (o.ne_sw, o.main_act, o.new_game_sw, o.start_mode) = (nesw, 99, 9, 9);
                let p = Pad::default();
                let mut w = World::new(-1);
                if matches!(r, Req::Playnew { .. }) {
                    o.play_new_game();
                } else {
                    o.play_parody_game(&mut w.env(&p));
                }
                println!("[{},{},{},{}]", o.main_act, o.new_game_sw, o.start_mode, w.parody as i32);
            }
            Req::Main { main, mask, push, nut, dat, opt, fwd } => {
                let mut o = fresh(&files, vol, false, leak(fwd));
                (o.main_act, o.mask, o.nut_act, o.dat_act, o.opt_act) = (main, mask, nut, dat, opt);
                o.start_mode = 9;
                let p = pad(push, 0, 0);
                let mut w = World::new(1);
                let r = o.main(&mut w.env(&p));
                let c = trace::stop();
                println!(
                    "[{r},{},{},{},{},{},{},{},{},{}]",
                    o.main_act,
                    o.mask,
                    o.nut_act,
                    o.dat_act,
                    o.opt_act,
                    o.demo_count,
                    o.nut_cur_no,
                    ses(&w.req),
                    calls(&c)
                );
            }
            Req::Newgame { sw, va, save } => {
                let mut save = piney_data::save::SaveData::from_bytes(&save.0)?;
                let names = new_game(&mut save, sw, &tables, va);
                let hex = |b: &[u8]| b.iter().map(|x| format!("{x:02x}")).collect::<String>();
                let list = |l: &[Vec<u8>]| l.iter().map(|n| format!("\"{}\"", hex(n))).collect::<Vec<_>>().join(",");
                println!("[\"{}\",[{}],[{}]]", hex(save.bytes()), list(&names.spc), list(&names.ccs));
            }
            Req::Consts => {
                // The boot questions' texts, the disc's (the harness's).
                use piney_data::tables::{sjis::encode, title};
                let hex = |s: &str| encode(s).iter().map(|x| format!("{x:02x}")).collect::<String>();
                let msg = |n: usize| {
                    let lines = piney_data::card_message::all(disc).nth(n).flatten().unwrap_or_default();
                    lines.iter().map(|s| format!("\"{}\"", hex(s))).collect::<Vec<_>>().join(",")
                };
                println!(
                    "[[{}],[{}],\"{}\",\"{}\",\"{}\"]",
                    msg(0x28),
                    msg(0x29),
                    hex(title::of(disc).yes),
                    hex(title::of(disc).no),
                    hex(title::of(disc).highlight)
                );
            }
            Req::Draw { act, paro } => {
                let mut o = fresh(&files, vol, paro, HashMap::new());
                o.main_act = act;
                let mut ctx = Ctx::new(View::default());
                o.all_draw(&mut ctx);
                println!("{}", calls(&trace::stop()));
            }
            Req::Logo { act, skip } => {
                let mut s = Script { boot: Vec::new(), main: Vec::new(), logo_act: act, events: Vec::new(), vol };
                let p = Pad::default();
                let mut w = World::new(-1);
                let mut skipped = skip;
                let mut phase = task(&mut s, Phase::Logo, &mut w.env(&p), &mut skipped, true);
                let mut breaths = 0;
                let mut ret = 0;
                if phase == Phase::Movie {
                    phase = task(&mut s, Phase::Movie, &mut w.env(&p), &mut skipped, true);
                    while let Phase::LogoWait(_) = phase {
                        breaths += 1;
                        phase = task(&mut s, phase, &mut w.env(&p), &mut skipped, true);
                    }
                } else if phase == Phase::LogoDone {
                    ret = 1;
                }
                let ev: Vec<String> = w.req.iter().filter_map(request_event).collect();
                println!("[{},{},{},[{}]]", s.logo_act, ret, breaths, ev.join(","));
            }
            Req::Boot => {
                let mut o = fresh(&files, vol, false, HashMap::new());
                trace::stop();
                let mut w = World::new(-1);
                // The test starts saveSys->result at 0.
                w.sys.result = 0;
                let mut out = Vec::new();
                for BootStep::Frame { result, push, unpush, repeat } in until_end(&mut lines)? {
                    if result != -99 {
                        w.sys.result = result as u32;
                    }
                    trace::start(HashMap::new());
                    let pd = pad(push, unpush, repeat);
                    w.req.clear();
                    let r = o.play_boot_mem_card(&mut w.env(&pd));
                    let c = trace::stop();
                    out.push(format!(
                        "[{r},{},{},{},{},{},{},{},{},{}]",
                        o.boot_act,
                        o.err_flg,
                        o.boot_mem.state,
                        o.boot_mem.result,
                        o.boot_mem.data.dialog,
                        w.sys.result as i32,
                        o.boot_mem.shown.map_or(-1, i64::from),
                        ses(&w.req),
                        calls(&c)
                    ));
                }
                println!("[{}]", out.join(","));
            }
            Req::Thread { reset, skips, boot, main, frames } => {
                let first_boot = reset == 0;
                let mut skips = skips.0;
                let mut s = Script { boot: boot.0, main: main.0, logo_act: 0, events: Vec::new(), vol };
                let p = Pad::default();
                let mut w = World::new(-1);
                let mut phase = Phase::Start;
                let mut skipped = false;
                let mut out: Vec<String> = Vec::new();
                for _ in 0..frames {
                    phase = task(&mut s, phase, &mut w.env(&p), &mut skipped, first_boot);
                    for e in s.events.drain(..) {
                        out.push(e);
                    }
                    for r in w.req.drain(..) {
                        if let Some(e) = request_event(&r) {
                            out.push(e);
                        }
                        if matches!(r, Request::Movie { .. }) && !skips.is_empty() {
                            skipped = skips.remove(0) != 0;
                        }
                    }
                    let d = w.menu.display.map_or(-1, |b| b as i32);
                    out.push(format!("[\"breath\",{d}]"));
                }
                println!("[{}]", out.join(","));
            }
            r @ (Req::Load { .. } | Req::Loadnext { .. }) => {
                // The disc's own LOAD, or its CONVERT (NextDataLoad_Control
                // over the card's saves of the volume before); the save
                // after it as the disc's slot file.
                let next = matches!(r, Req::Loadnext { .. });
                let (Req::Load { card, port, file } | Req::Loadnext { card, port, file }) = r else { unreachable!() };
                let mut card = FilesCard::slot1(disc, &card);
                let mut sys = SaveSys::new(disc);
                (sys.port, sys.file_num) = (port, file);
                let mut dl = if next { DataLoad::new_next() } else { DataLoad::new() };
                if next {
                    dl.init_next(&mut sys);
                } else {
                    dl.init(&mut sys);
                }
                // The title's save before the load: the port's fresh one.
                let mut state = piney_desktop::SaveState::fresh_with(&piney_desktop::InitText::of(disc));
                let out = load_frames(&until_end(&mut lines)?, &mut dl, &mut card, &mut sys, &mut state, &assets);
                let hex: String = state.save.slot_bytes(disc).iter().map(|b| format!("{b:02x}")).collect();
                println!("{{\"frames\":[{}],\"save\":\"{hex}\"}}", out.join(","));
            }
            Req::Loadgame { va, save } => {
                let mut save = piney_data::save::SaveData::from_bytes(&save.0)?;
                let names = load_game(&mut save, &tables, va);
                let hex = |b: &[u8]| b.iter().map(|x| format!("{x:02x}")).collect::<String>();
                let ccs: Vec<String> = names.ccs.iter().map(|n| format!("\"{}\"", hex(n))).collect();
                println!("[\"{}\",[{}]]", hex(save.bytes()), ccs.join(","));
            }
            Req::Lit(frames) => println!("{}", lit(&iso_path, &archive, &frames)?),
        }
    }
    Ok(())
}

/// The load screen's frames, one a `frame` line (`LoadStep`): `ccSaveSys`'s task (started by the title,
/// as the boot check leaves it), then `Main_Control`; each frame's state,
/// texts, packets and sounds as JSON.
fn load_frames(
    steps: &[LoadStep],
    dl: &mut DataLoad,
    card: &mut FilesCard,
    sys: &mut SaveSys,
    state: &mut piney_desktop::SaveState,
    assets: &DialogAssets,
) -> Vec<String> {
    sys.start_req(OPERATE_TITLE);
    (sys.result, sys.proccess) = (1, 1);
    let mut task = SaveSysTask::default();
    let mut out = Vec::new();
    for &LoadStep::Frame { push, unpush, repeat, count } in steps {
        task.frame(sys, card, state);
        let save = &state.save;
        let (ok, cancel) = (u32::from(save.assign_pad_ok()), u32::from(save.assign_pad_cancel()));
        let pd = pad(push, unpush, repeat);
        let mut ctx = Ctx::new(View::default());
        let mut req = Vec::new();
        dataload::trace::start();
        let mut d = Draw { ctx: &mut ctx, assets: Some(assets), count, frame_rate: 1 };
        let r = dl.main_control(&mut d, Keys { pad: &pd, ok, cancel }, sys, &mut req);
        let ev = dataload::trace::stop();
        let c = &dl.data;
        out.push(format!(
            "[{r},{},{},{},{},{},{},{},{},{},{},{},[{}]]",
            c.slot_proc,
            c.cur_no,
            c.dialog,
            c.load_flg as i32,
            c.sw,
            c.mask,
            c.temp_pn,
            sys.result as i32,
            sys.proccess,
            sys.port,
            sys.file_num,
            ev.join(",")
        ));
    }
    out
}

/// The `lit` request: see the module docs.
fn lit(iso_path: &str, archive: &Arc<Archive>, frames: &[i64]) -> Result<String, Box<dyn std::error::Error>> {
    use glam::Mat4;
    use piney_demo::opening::act;
    use piney_demo::{Config, Demo};
    use piney_render::canvas::pixel::Carried;
    use piney_render::{Cmd, Frame};
    use piney_render_classic::convert::Screen;

    let mut iso = Iso::open(iso_path)?;
    let mut d = Demo::new(&mut iso, archive, Config::default())?;
    let pad = Pad::default();
    for _ in 0..2000 {
        if d.phase() == Phase::Title && d.opening().main_act == act::NEUTRAL {
            break;
        }
        d.step(&pad);
        d.take_requests();
    }
    let mut assets = piney_render::Assets::new(archive.clone());
    let title = piney_demo::names::title_file(iso.volume()?);
    let gfile = assets.file(title).ok_or(title)?;
    let screen = Screen { width: 512.0, height: 448.0, scale: 1.0 };
    let (mut at, mut out) = (0i64, Vec::new());
    for &want in frames {
        let mut frame = Frame::new();
        while at <= want {
            frame = d.step(&pad);
            d.take_requests();
            at += 1;
        }
        let draws: Vec<_> = frame
            .cmds
            .iter()
            .filter_map(|c| match c {
                Cmd::Model(m) if m.lights.is_some() => Some(m),
                _ => None,
            })
            .collect();
        let o = d.opening();
        let mut anms: Vec<&piney_desktop::draw::anm::Anm> = vec![&o.camera, &o.a_win];
        for group in [&o.a_ico, &o.a_ico_d, &o.a_app, &o.a_app_d] {
            anms.extend(group.iter());
        }
        anms.extend(o.a_back.iter());
        for anm in anms {
            if !anm.is_set() {
                continue;
            }
            for inst in anm.instances() {
                let Some(info) = o.file.models.get(&inst.model) else { continue };
                if info.mtype & piney_demo::draw::MTYPE_LIT == 0 {
                    continue;
                }
                let lights = piney_demo::draw::omni_lights(inst.world);
                // The ModelDraw the frame holds for this object.
                let Some(m) = draws.iter().find(|m| m.model == inst.model && m.lights == Some(lights)) else {
                    continue;
                };
                let model = gfile.models.get(&inst.model).ok_or("model")?;
                let l = m.lights.as_ref().unwrap();
                let mut mmats = Vec::new();
                for md in &m.mmats {
                    // Only the lit colours are wanted, and they come from
                    // the normals and the lights: the positions are shrunk
                    // and put 100 off, so that every triangle lies inside
                    // the view and comes back (the lit program keeps whole
                    // triangles).
                    let v = piney_render_classic::convert::mmat(
                        model,
                        md,
                        piney_render_classic::convert::MmatInput {
                            morphed: None,
                            colours: None,
                            uvs: None,
                            to_screen: Mat4::from_diagonal(glam::Vec3::splat(100.0 / 4096.0).extend(100.0)),
                            nodes: &[],
                            lights: Some(l),
                            edge: piney_render::near::Edge::Drop,
                            screen,
                            carried: Carried::default(),
                            depth_fog: None,
                        },
                    );
                    let mm = &model.mmats[md.index as usize];
                    let mut cols = vec![[0.0f32; 4]; mm.positions.len()];
                    for (t, tri) in mm.triangles.iter().enumerate() {
                        for (k, &i) in tri.iter().enumerate() {
                            cols[i as usize] = v[3 * t + k].colour;
                        }
                    }
                    let cols: Vec<String> =
                        cols.iter().map(|c| format!("[{},{},{},{}]", c[0], c[1], c[2], c[3])).collect();
                    mmats.push(format!(
                        "{{\"index\":{},\"alpha\":{},\"colours\":[{}]}}",
                        md.index,
                        md.alpha,
                        cols.join(",")
                    ));
                }
                let f = |a: &[f32]| a.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(",");
                let v3 = |a: &[[f32; 3]; 3]| a.iter().map(|x| format!("[{}]", f(x))).collect::<Vec<_>>().join(",");
                out.push(format!(
                    "{{\"frame\":{want},\"label\":\"{}\",\"model\":{},\"world\":[{}],\"dirs\":[{}],\"colours\":[{}],\"ambient\":[{}],\"mmats\":[{}]}}",
                    anm.label,
                    inst.model,
                    f(&inst.world.to_cols_array()),
                    v3(&l.dirs),
                    v3(&l.colours),
                    f(&l.ambient),
                    mmats.join(",")
                ));
            }
        }
    }
    Ok(format!("[{}]", out.join(",")))
}
