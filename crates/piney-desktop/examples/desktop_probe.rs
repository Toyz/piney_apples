//! Answers `tools/test_desktop_rs.py` (and `tools/test_desktop_name_rs.py`):
//! runs pieces of the desktop's logic on states it is given and prints one
//! JSON line per request, so the tests can run the same states through the
//! game's own code in eemu (`desktop_probe ISO < requests`, built with the
//! `trace` feature). The requests name what they run: the main screen
//! (`select`, `logo`, `newicon`), the mailer, news, accessory and audio lists,
//! `kanji`, `dec`, the menu task (`menu`), `ccMessage` (`msg*`), the Data
//! screen (`datascen`, `data*`) and the name entry (`nerun`).

use std::collections::HashMap;
use std::io::BufRead;
use std::sync::Arc;

use piney_data::archive::Archive;
use piney_data::iso::Iso;
use piney_desktop::app::acces::Accessory;
use piney_desktop::app::audio::Audio;
use piney_desktop::app::cursor_alpha;
use piney_desktop::app::mail::{MailCtx, Mailer, Views};
use piney_desktop::app::news::News;
use piney_desktop::assets::Assets;
use piney_desktop::desktop::DesktopControl;
use piney_desktop::draw::anm::{Ctx, trace};
use piney_desktop::draw::kanji::{Kanji, Kt, Names, slots, str_len};
use piney_desktop::draw::view::{LayerView, View};
use piney_desktop::event::message::{MsgDraw, MsgWindow};
use piney_desktop::{Request, SaveState};
use piney_input::{Buttons, Pad};
use piney_probe::{Arg, Command, Error, HexBytes, Radix, Words, until_end};
use piney_render::Scissor;

/// The requests: numbers decimal (or hex after `0x`), floats their bits
/// where they are words.
#[derive(Command)]
enum Req {
    Select {
        dsel: i32,
        lr: bool,
        app: i32,
        check: i32,
        flg: i32,
        start: bool,
        draw: i32,
        lock: bool,
        operate: u64,
        push: u32,
    },
    /// The animations run forward: logo, page in, page out, title.
    Logo {
        dsel: i32,
        lr: bool,
        lock: bool,
        draw: i32,
        start: bool,
        fwd: [bool; 4],
    },
    Newicon {
        frames: i64,
        new_mail: bool,
        new_news: bool,
    },
    /// The mail list, then `pad` lines (four words) to `end`.
    List {
        list: usize,
    },
    /// A mail's body from its line, then `pad` lines to `end`.
    Body {
        line: i32,
    },
    Newscur {
        list: usize,
    },
    Webmove {
        height: i32,
    },
    Newslen {
        list: usize,
        list_no: i32,
        min_max: i32,
    },
    Weblen {
        height: i32,
        hi: i32,
    },
    /// The menu task over FRAMES; with OPEN, the title screen's menu
    /// (ccGame.status 1, no reset), openReqNum 1 at frame OPEN. Then
    /// `pad F PUSH REPEAT` lines to `end`.
    Menu {
        frames: usize,
        open: Option<usize>,
    },
    Msgchange {
        mode: i32,
        name: Text,
        lines: [Text; 3],
    },
    Msginfo([Text; 4]),
    Msghide,
    Msgclose,
    Msgframe {
        push: u32,
        repeat: u32,
        check: bool,
    },
    Audlen {
        n: i32,
        list_no: i32,
        min_max: i32,
    },
    /// The BGM list's three words, then the stream list's.
    Audadd {
        bgm: [i32; 3],
        streams: Vec<i32>,
    },
    Dec {
        n: i32,
        width: i32,
        mode: i32,
    },
    Audlist {
        n: i32,
        loading: bool,
    },
    Acclen {
        list: usize,
        min_max: i32,
    },
    Walls(Vec<i32>),
    Acclist {
        list: usize,
    },
    Length {
        list: usize,
        cur: i32,
        top: i32,
    },
    /// `PARODY ORDER... ; STATE...`.
    Inbox(Inbox),
    /// The mailer whole on such an inbox, a frame a `pad` line, to `end`.
    Appmail(Inbox),
    /// Another application whole, on a new save with bytes set: offset and
    /// value pairs. A frame a `pad` line, to `end`.
    Apprun {
        app: AppName,
        bytes: Vec<i64>,
    },
    /// The task that refuses a movie: a frame a `push` line, to `end`.
    Refusal,
    Alpha {
        count: u32,
        rate: u32,
    },
    /// The font (0-3), the layer's sx, sy, ox, oy as decimal floats, the
    /// text in hex.
    Kanji {
        font: u8,
        view: [f32; 4],
        text: Option<HexBytes>,
    },
    Datascen,
    Savemenu,
    Datapar {
        rec: HexBytes,
        slot: usize,
        no: i32,
    },
    Datacur {
        list_no: i32,
        result: u32,
        count: u32,
        rate: u32,
    },
    Datacursor {
        px: i32,
        py: i32,
        small: bool,
        alpha: i32,
        result: u32,
        count: u32,
        rate: u32,
    },
    Databtn {
        bx: i32,
        by: i32,
        count: u32,
        rate: u32,
    },
    /// The name entry: SPC's max HP and SP and the new-game flag, then
    /// `pad PUSH UNPUSH REPEAT DRAW` lines to `end`.
    Nerun {
        hp: i16,
        sp: i16,
        new_game: u8,
    },
}

/// A text: `-` none, `=` empty, else its bytes in hex.
struct Text(Option<Vec<u8>>);

impl Arg for Text {
    fn take(w: &mut Words<'_>, _: Radix) -> Result<Text, Error> {
        Ok(Text(match w.word("a text")? {
            "-" => None,
            "=" => Some(Vec::new()),
            word => Some(HexBytes::take(&mut Words::new(word), Radix::Hex)?.0),
        }))
    }
}

/// inbox's lists: the parody flag and the mails in order, then after a
/// `;` their states.
struct Inbox {
    parody: u8,
    order: Vec<i64>,
    states: Vec<i64>,
}

impl Arg for Inbox {
    fn take(w: &mut Words<'_>, radix: Radix) -> Result<Inbox, Error> {
        let rest = w.rest();
        let (a, b) = rest.split_once(';').ok_or(Error::Missing { what: "the states after ;" })?;
        let (mut a, mut b) = (Words::new(a), Words::new(b));
        Ok(Inbox { parody: a.arg(radix)?, order: a.arg(radix)?, states: b.arg(radix)? })
    }
}

enum AppName {
    Acces,
    Audio,
    News,
}

impl Arg for AppName {
    fn take(w: &mut Words<'_>, _: Radix) -> Result<AppName, Error> {
        match w.word("an application")? {
            "acces" => Ok(AppName::Acces),
            "audio" => Ok(AppName::Audio),
            "news" => Ok(AppName::News),
            _ => Err(Error::Missing { what: "acces, audio or news" }),
        }
    }
}

/// A list's or a mail's pads: direct, push, unpush, repeat.
#[derive(Command)]
enum PadStep {
    Pad([u32; 4]),
}

/// A frame of an application: its pad, and whether `CheckMenuType` is -1.
#[derive(Command)]
enum AppStep {
    Pad { keys: [u32; 4], free: bool },
}

/// A frame of the movie's refusal: the buttons pushed.
#[derive(Command)]
enum PushStep {
    Push(u32),
}

/// The menu's pads by frame.
#[derive(Command)]
enum MenuStep {
    Pad { frame: usize, push: u32, repeat: u32 },
}

/// An application's main over `pads`: a line a frame, what it returned, its
/// members, and its sounds and draws in call order.
fn run_app(
    assets: &Assets,
    save: &mut SaveState,
    pads: Vec<AppStep>,
    mut main: impl FnMut(&mut MailCtx, &Pad) -> (i32, Vec<i32>),
) {
    let mut views = Views::default();
    for (f, AppStep::Pad { keys, free }) in pads.into_iter().enumerate() {
        let [direct, push, unpush, repeat] = keys.map(Buttons);
        let pad = Pad { direct, push, unpush, repeat, ..Pad::default() };
        let mut req = Vec::new();
        let mut ctx = Ctx::new(View::default());
        let mut x = MailCtx {
            ctx: &mut ctx,
            fonts: &assets.fonts,
            names: save.names(),
            save: &mut *save,
            req: &mut req,
            views: &mut views,
            count: f as u32,
            frame_rate: 1,
            menu_free: piney_desktop::keys::menu_free(assets.volume, free),
        };
        piney_desktop::draw::trace::start();
        let (r, st) = main(&mut x, &pad);
        let mut draws = piney_desktop::draw::trace::stop();
        draws.extend(req.iter().filter_map(|r| match r {
            Request::Se(s) => Some(format!("[\"se\",{}]", s.0)),
            Request::Movie { stream, bgm } => Some(format!("[\"movie\",{stream},{bgm}]")),
            _ => None,
        }));
        println!("{{\"r\":{r},\"st\":{st:?},\"draws\":[{}]}}", draws.join(","));
    }
}

fn ses(req: &[Request]) -> String {
    let v: Vec<String> = req
        .iter()
        .filter_map(|r| match r {
            Request::Se(s) => Some(s.0.to_string()),
            _ => None,
        })
        .collect();
    format!("[{}]", v.join(","))
}

fn calls(c: &[(&'static str, &'static str, String)]) -> String {
    let v: Vec<String> = c.iter().map(|(op, l, a)| format!("[\"{op}\",\"{l}\",\"{}\"]", a.replace('"', "'"))).collect();
    format!("[{}]", v.join(","))
}

/// The port's fresh save as the runtime starts it: `ccSaveData::Init` for
/// the disc's volume.
fn fresh(assets: &Assets) -> SaveState {
    SaveState::fresh_with(&piney_desktop::InitText::of(assets.volume))
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let iso_path = std::env::args().nth(1).unwrap_or_else(|| "work/infection/infection.iso".into());
    let mut iso = Iso::open(&iso_path)?;
    let archive = Arc::new(Archive::new(iso.read_path("DATA/DATA.BIN")?)?);
    let mut assets = Assets::read(&mut iso, archive)?;
    let mut save = fresh(&assets);
    let mut ctl = DesktopControl::new(&mut assets, &save)?;
    let mut mailer = Mailer::new(&assets, &save)?;
    let mut news = News::new(&assets)?;
    let mut acces = Accessory::new(&assets)?;
    let mut audio = Audio::new(&assets, &save)?;
    let mut msg = MsgWindow::of(assets.volume);
    let msg_names = Names { name: b"Kite".to_vec(), real: Vec::new(), ..Names::default() };
    let stdin = std::io::stdin();
    let mut lines = stdin.lock().lines();
    while let Some(line) = lines.next() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        match Req::parse(&line)? {
            Req::Select { dsel, lr, app, check, flg, start, draw, lock, operate, push } => {
                ctl.dsel = dsel;
                ctl.lr_flg = lr;
                ctl.app = app;
                ctl.check = check;
                ctl.flg = flg;
                ctl.start_flg = start;
                ctl.draw_flg = draw;
                ctl.lock = lock;
                save.operate = operate;
                save.operate_set = -1;
                ctl.new_mail = 5;
                let mut req = Vec::new();
                ctl.select_mode(&mut save, push, &mut req);
                println!(
                    "{{\"dsel\":{},\"lr\":{},\"app\":{},\"check\":{},\"flg\":{},\"drawflg\":{},\"lock\":{},\"newmail\":{},\"operate_set\":{},\"se\":{},\"reset\":{}}}",
                    ctl.dsel,
                    ctl.lr_flg as i32,
                    ctl.app,
                    ctl.check,
                    ctl.flg,
                    ctl.draw_flg,
                    ctl.lock as i32,
                    ctl.new_mail,
                    save.operate_set,
                    ses(&req),
                    req.contains(&Request::EnableReset(false)) as i32
                );
            }
            Req::Logo { dsel, lr, lock, draw, start, fwd: [logo, page_in, page_out, title] } => {
                ctl.dsel = dsel;
                ctl.lr_flg = lr;
                ctl.lock = lock;
                ctl.draw_flg = draw;
                ctl.start_flg = start;
                for a in [&mut ctl.logo, &mut ctl.page_in, &mut ctl.page_out, &mut ctl.title] {
                    a.frame_spd = 256;
                }
                let fwd = HashMap::from([("logo", logo), ("in", page_in), ("out", page_out), ("title", title)]);
                trace::start(fwd);
                let mut ctx = Ctx::new(View::default());
                let r = ctl.draw_logo(&mut ctx);
                let c = trace::stop();
                println!(
                    "{{\"ret\":{r},\"dsel\":{},\"start\":{},\"lock\":{},\"spd\":[{},{},{}],\"calls\":{}}}",
                    ctl.dsel,
                    ctl.start_flg as i32,
                    ctl.lock as i32,
                    ctl.page_in.frame_spd,
                    ctl.page_out.frame_spd,
                    ctl.title.frame_spd,
                    calls(&c)
                );
            }
            Req::Newicon { frames, new_mail, new_news } => {
                ctl.tmp_cou = 126;
                ctl.fl = 0;
                ctl.icon_y = 0.0;
                ctl.tmp_irot = 0.0;
                let mut out = Vec::new();
                for _ in 0..frames {
                    trace::start(HashMap::new());
                    let mut ctx = Ctx::new(View::default());
                    ctl.new_icon_draw(&mut ctx, new_mail, new_news);
                    let c = trace::stop();
                    out.push(format!(
                        "[{},{},{},{},{}]",
                        ctl.fl,
                        ctl.tmp_cou,
                        ctl.icon_y.to_bits(),
                        ctl.tmp_irot.to_bits(),
                        calls(&c)
                    ));
                }
                println!("[{}]", out.join(","));
            }
            r @ (Req::List { .. } | Req::Body { .. }) => {
                let mut req = Vec::new();
                let mut views = Views::default();
                let mut ctx = Ctx::new(View::default());
                let mut x = MailCtx {
                    ctx: &mut ctx,
                    fonts: &assets.fonts,
                    names: Names::default(),
                    save: &mut save,
                    req: &mut req,
                    views: &mut views,
                    count: 0,
                    frame_rate: 1,
                    menu_free: true,
                };
                if let Req::List { list } = r {
                    mailer.probe_list(list);
                }
                mailer.probe_set((0, 0, 0, 0, 0, 30));
                mailer.probe_set_pre_pos(0);
                let mut out = Vec::new();
                for PadStep::Pad(pad) in until_end(&mut lines)? {
                    x.req.clear();
                    match r {
                        Req::Body { line } => mailer.probe_move_body(&mut x, pad, line),
                        _ => mailer.probe_move_list(&mut x, pad),
                    }
                    let s = mailer.probe_state();
                    out.push(format!(
                        "[{},{},{},{},{},{},{},{}]",
                        s.0,
                        s.1,
                        s.2,
                        s.3,
                        s.4,
                        s.5,
                        mailer.probe_pre_pos(),
                        ses(x.req)
                    ));
                }
                println!("[{}]", out.join(","));
            }
            r @ (Req::Newscur { .. } | Req::Webmove { .. } | Req::Newslen { .. } | Req::Weblen { .. }) => {
                let mut req = Vec::new();
                let mut views = Views::default();
                let mut ctx = Ctx::new(View::default());
                let mut x = MailCtx {
                    ctx: &mut ctx,
                    fonts: &assets.fonts,
                    names: Names::default(),
                    save: &mut save,
                    req: &mut req,
                    views: &mut views,
                    count: 0,
                    frame_rate: 1,
                    menu_free: true,
                };
                match r {
                    Req::Newslen { list, list_no, min_max } => {
                        news.probe_list(list);
                        let (dy, sy) = news.probe_length(&mut x, list_no, min_max);
                        println!("[{},{}]", dy.to_bits(), sy.to_bits());
                        continue;
                    }
                    Req::Weblen { height, hi } => {
                        news.probe_page(height, hi);
                        let (dy, sy) = news.probe_web_length(&mut x);
                        println!("[{},{}]", dy.to_bits(), sy.to_bits());
                        continue;
                    }
                    Req::Newscur { list } => news.probe_list(list),
                    Req::Webmove { height } => news.probe_page(height, 0),
                    _ => unreachable!("one of the four"),
                }
                let mut out = Vec::new();
                for PadStep::Pad(pad) in until_end(&mut lines)? {
                    x.req.clear();
                    if matches!(r, Req::Newscur { .. }) {
                        news.probe_move_cur(&mut x, pad);
                        let s = news.probe_state();
                        out.push(format!("[{},{},{},{},{},{}]", s.0, s.1, s.2, s.3, s.4, ses(x.req)));
                    } else {
                        let s = news.probe_web_move(&mut x, pad);
                        out.push(format!("[{},{},{}]", s.0, s.1, s.2));
                    }
                }
                println!("[{}]", out.join(","));
            }
            Req::Menu { frames: n, open: title_open } => {
                let script: HashMap<usize, (u32, u32)> = until_end(&mut lines)?
                    .into_iter()
                    .map(|MenuStep::Pad { frame, push, repeat }| (frame, (push, repeat)))
                    .collect();
                let mut menu = piney_desktop::event::dtmenu::DtMenu::new(assets.volume, Default::default());
                menu.title = title_open.is_some();
                let mut state = fresh(&assets);
                let names = state.names();
                for f in 1..n {
                    if title_open == Some(f) {
                        menu.open_req = 1;
                    }
                    let (push, repeat) = script.get(&f).copied().unwrap_or((0, 0));
                    let pad = piney_input::Pad {
                        push: piney_input::Buttons(push),
                        repeat: piney_input::Buttons(repeat),
                        ..Default::default()
                    };
                    let mut req = Vec::new();
                    let mut x = piney_desktop::event::dtmenu::MenuCtx {
                        save: &mut state,
                        req: &mut req,
                        pad: &pad,
                        enable_reset: title_open.is_none(),
                        names: names.clone(),
                        save_sys: None,
                    };
                    menu.trace.clear();
                    menu.frame(&mut x);
                    let mut ctx = Ctx::new(View::default());
                    menu.disp(&mut ctx, &assets.fonts, &names, 1);
                    let r: Vec<String> = req
                        .iter()
                        .map(|q| match q {
                            Request::Se(s) => format!("[\"se\",{}]", s.0),
                            Request::DisplayOffset { x, y } => format!("[\"display_offset\",{x},{y}]"),
                            Request::SoundEnv { main, bgm, se, output } => {
                                format!("[\"sound_env\",{main},{se},{bgm},{output}]")
                            }
                            Request::Vibration { on } => format!("[\"vibration\",{}]", u8::from(*on)),
                            Request::CameraType(t) => format!("[\"camera\",{t}]"),
                            Request::ChangeMode { num, sf } => format!("[\"change_request\",{num},{sf}]"),
                            other => format!("[\"other\",\"{other:?}\"]"),
                        })
                        .collect();
                    println!(
                        "{{\"f\":{f},\"st\":[{},{},{},{},{},{}],\"ev\":[{}],\"req\":[{}]}}",
                        menu.menu,
                        menu.menu_next,
                        menu.menu_status,
                        menu.proccess,
                        menu.alpha,
                        menu.check_menu_type(),
                        menu.trace.join(","),
                        r.join(",")
                    );
                }
            }
            Req::Msgchange { mode, name, lines: [l0, l1, l2] } => {
                msg.change(mode, name.0.as_deref(), [l0.0.as_deref(), l1.0.as_deref(), l2.0.as_deref()], &msg_names);
            }
            Req::Msginfo([l0, l1, l2, l3]) => {
                msg.change_info([l0.0.as_deref(), l1.0.as_deref(), l2.0.as_deref(), l3.0.as_deref()], &msg_names);
            }
            Req::Msghide => msg.hide_frame(),
            Req::Msgclose => msg.close(),
            Req::Msgframe { push, repeat, check } => {
                let mut req = Vec::new();
                let r =
                    if check { msg.check(push, repeat, save.ok(), &mut req).to_string() } else { "null".to_string() };
                let draws: Vec<String> = msg
                    .disp(1)
                    .iter()
                    .map(|d| match d {
                        MsgDraw::Cell { code, dx, dy, sx, sy, grid, alpha } => format!(
                            "[\"pkt\",{code},{},{},{},{},{},{},{},{},{},{alpha}]",
                            dx.to_bits(),
                            dy.to_bits(),
                            sx.to_bits(),
                            sy.to_bits(),
                            grid.2,
                            grid.3,
                            grid.0,
                            grid.1,
                            grid.4
                        ),
                        MsgDraw::Text { text, kt, count, dx, dy, rgba, centred, .. } => {
                            let dx = piney_desktop::event::message::text_dx(
                                *dx,
                                text,
                                *kt,
                                *centred,
                                &assets.fonts,
                                &msg_names,
                            );
                            let h: String = text.iter().map(|b| format!("{b:02x}")).collect();
                            format!(
                                "[\"kanji\",\"{h}\",{count},{},{},[{},{},{},{}]]",
                                dx.to_bits(),
                                dy.to_bits(),
                                rgba[0],
                                rgba[1],
                                rgba[2],
                                rgba[3]
                            )
                        }
                        MsgDraw::Send => "[\"send\"]".to_string(),
                    })
                    .collect();
                let voice = req.iter().filter(|q| matches!(q, Request::VoiceStop)).count();
                let m = &msg;
                println!(
                    "{{\"r\":{r},\"st\":[{},{},{},{},{},{},{},{},{},{},{},{},{},{}],\"draws\":[{}],\"se\":{},\"stop\":{voice}}}",
                    m.window_status,
                    m.window_alpha,
                    m.kanji_status,
                    m.kanji_alpha,
                    m.str_line,
                    m.str_clm[0],
                    m.str_clm[1],
                    m.str_clm[2],
                    m.str_clm[3],
                    m.cursol,
                    m.wait_cnt,
                    m.wait_close_cnt,
                    m.mode,
                    m.select,
                    draws.join(","),
                    ses(&req)
                );
            }
            Req::Audlen { n, list_no, min_max } => {
                let q = audio.probe_length(list_no, min_max, n);
                println!("[{},{},{},{}]", q[0].to_bits(), q[1].to_bits(), q[2].to_bits(), q[3].to_bits());
            }
            Req::Audadd { bgm, streams } => {
                let mut s = fresh(&assets);
                for (w, &bits) in bgm.iter().enumerate() {
                    s.save.set_i32(piney_desktop::save::offset::DT_BGM_LIST + 4 * w, bits);
                }
                for (w, &bits) in streams.iter().enumerate() {
                    s.save.set_i32(piney_desktop::save::offset::DT_STR_LIST + 4 * w, bits);
                }
                let (waves, strs) = audio.probe_add(&s);
                let w: Vec<String> = waves.iter().map(|i| i.to_string()).collect();
                let st: Vec<String> = strs.iter().map(|(i, v)| format!("[{i},{v}]")).collect();
                println!("[[{}],[{}]]", w.join(","), st.join(","));
            }
            Req::Dec { n, width, mode } => {
                let s = piney_desktop::draw::kanji::dec2sjis(assets.volume, n, width, mode);
                let h: String = s.iter().map(|b| format!("{b:02x}")).collect();
                println!("\"{h}\"");
            }
            Req::Audlist { n, loading } => {
                let mut req = Vec::new();
                let mut views = Views::default();
                let mut ctx = Ctx::new(View::default());
                let mut x = MailCtx {
                    ctx: &mut ctx,
                    fonts: &assets.fonts,
                    names: Names::default(),
                    save: &mut save,
                    req: &mut req,
                    views: &mut views,
                    count: 0,
                    frame_rate: 1,
                    menu_free: true,
                };
                audio.probe_reset(loading);
                let mut out = Vec::new();
                for PadStep::Pad(pad) in until_end(&mut lines)? {
                    x.req.clear();
                    let s = audio.probe_move(&mut x, pad, n);
                    out.push(format!("[{},{},{},{},{},{}]", s.0, s.1, s.2, s.3, s.4, ses(x.req)));
                }
                println!("[{}]", out.join(","));
            }
            Req::Acclen { list, min_max } => {
                acces.probe_list(list);
                let p = acces.probe_length(min_max);
                let b: Vec<String> = p
                    .iter()
                    .map(|q| format!("[{},{},{},{}]", q[0].to_bits(), q[1].to_bits(), q[2].to_bits(), q[3].to_bits()))
                    .collect();
                println!("[{}]", b.join(","));
            }
            Req::Walls(words) => {
                let mut s = fresh(&assets);
                for (w, &bits) in words.iter().enumerate() {
                    s.save.set_i32(piney_desktop::save::offset::DT_WALLPAPER_LIST + 4 * w, bits);
                }
                let l: Vec<String> = acces.probe_add(&s).iter().map(|i| i.to_string()).collect();
                println!("[{}]", l.join(","));
            }
            Req::Acclist { list } => {
                let mut req = Vec::new();
                let mut views = Views::default();
                let mut ctx = Ctx::new(View::default());
                let mut x = MailCtx {
                    ctx: &mut ctx,
                    fonts: &assets.fonts,
                    names: Names::default(),
                    save: &mut save,
                    req: &mut req,
                    views: &mut views,
                    count: 0,
                    frame_rate: 1,
                    menu_free: true,
                };
                acces.probe_list(list);
                let mut out = Vec::new();
                for PadStep::Pad(pad) in until_end(&mut lines)? {
                    x.req.clear();
                    let s = acces.probe_move(&mut x, pad);
                    out.push(format!("[{},{},{},{},{},{}]", s.0, s.1, s.2, s.3, s.4, ses(x.req)));
                }
                println!("[{}]", out.join(","));
            }
            Req::Length { list, cur, top } => {
                mailer.probe_list(list);
                let mut st = mailer.probe_state();
                st.0 = cur;
                mailer.probe_set(st);
                let mut req = Vec::new();
                let mut views = Views::default();
                let mut ctx = Ctx::new(View::default());
                let mut x = MailCtx {
                    ctx: &mut ctx,
                    fonts: &assets.fonts,
                    names: Names::default(),
                    save: &mut save,
                    req: &mut req,
                    views: &mut views,
                    count: 0,
                    frame_rate: 1,
                    menu_free: true,
                };
                let (dy, sy) = mailer.probe_length(&mut x, top);
                println!("[{},{}]", dy.to_bits(), sy.to_bits());
            }
            Req::Inbox(Inbox { parody, order, states }) => {
                let mut st = fresh(&assets);
                st.save.set_u8(piney_data::save::offset::PARODY_FLAG, parody);
                for (i, (&m, &s)) in order.iter().zip(&states).enumerate() {
                    st.save.set_mail_order(i, m as i16);
                    st.save.set_mail(m as usize, s as u8);
                }
                let mut m = Mailer::new(&assets, &st).unwrap();
                m.probe_reset_inbox();
                let ret = m.add_mail_list(&mut st);
                let after: Vec<String> = order.iter().map(|&n| st.save.mail(n as usize).to_string()).collect();
                let flags: Vec<String> = order
                    .iter()
                    .map(|&n| {
                        let (r, f) = m.probe_flags(n as usize);
                        format!("[{r},{f}]")
                    })
                    .collect();
                let list: Vec<String> = m.list.iter().map(|x| x.to_string()).collect();
                println!(
                    "{{\"ret\":{ret},\"list\":[{}],\"new\":{},\"after\":[{}],\"flags\":[{}]}}",
                    list.join(","),
                    m.new_mail_num,
                    after.join(","),
                    flags.join(",")
                );
            }
            Req::Appmail(Inbox { parody, order, states }) => {
                let mut st = fresh(&assets);
                st.save.set_u8(piney_data::save::offset::PARODY_FLAG, parody);
                for (i, (&m, &s)) in order.iter().zip(&states).enumerate() {
                    st.save.set_mail_order(i, m as i16);
                    st.save.set_mail(m as usize, s as u8);
                }
                let mut m = Mailer::new(&assets, &st)?;
                m.probe_reset_inbox();
                m.add_mail_list(&mut st);
                run_app(&assets, &mut st, until_end(&mut lines)?, |x, pad| (m.main(x, pad), m.probe_all()));
            }
            Req::Apprun { app, bytes } => {
                let mut st = fresh(&assets);
                for at in bytes.as_chunks::<2>().0 {
                    st.save.set_u8(at[0] as usize, at[1] as u8);
                }
                let pads = until_end(&mut lines)?;
                // What entering it does, at the first frame.
                let mut entered = false;
                match app {
                    AppName::Acces => {
                        let mut a = Accessory::new(&assets)?;
                        a.add_wall_list(&st);
                        run_app(&assets, &mut st, pads, |x, pad| {
                            if !std::mem::replace(&mut entered, true) {
                                a.control_data_set(x);
                            }
                            (a.main(x, pad), a.probe_all(x.save))
                        });
                    }
                    AppName::Audio => {
                        let mut a = Audio::new(&assets, &st)?;
                        a.add_lists(&st);
                        run_app(&assets, &mut st, pads, |x, pad| {
                            if !std::mem::replace(&mut entered, true) {
                                a.control_data_set(x);
                            }
                            let r = a.main(x, pad);
                            let mut st = a.probe_all(x.save);
                            st.push(a.take_refusal().into());
                            (r, st)
                        });
                    }
                    AppName::News => {
                        let mut a = News::new(&assets)?;
                        a.add_html_list(&st);
                        run_app(&assets, &mut st, pads, |x, pad| {
                            if !std::mem::replace(&mut entered, true) {
                                a.set_data(x);
                            }
                            (a.main(x, pad), a.probe_all(x.save))
                        });
                    }
                }
            }
            Req::Refusal => {
                let st = fresh(&assets);
                let mut menu = piney_desktop::event::dtmenu::DtMenu::new(assets.volume, Default::default());
                let mut task = piney_desktop::app::refusal::Refusal::new(assets.volume);
                let mut out = Vec::new();
                for PushStep::Push(push) in until_end(&mut lines)? {
                    let mut req = Vec::new();
                    let pad = Pad { push: Buttons(push), ..Pad::default() };
                    let on = task.frame(&mut menu, &st, &pad, &mut req);
                    let line = |l: &Option<Vec<u8>>| match l {
                        Some(l) => format!("\"{}\"", l.iter().map(|b| format!("{b:02x}")).collect::<String>()),
                        None => "null".into(),
                    };
                    let text: Vec<String> = menu.msg.lines().iter().map(line).collect();
                    out.push(format!("[{on},{},[{}],{}]", menu.extern_flag, text.join(","), ses(&req)));
                    if !on {
                        break;
                    }
                }
                println!("[{}]", out.join(","));
            }
            Req::Alpha { count, rate } => println!("{}", cursor_alpha(count, rate)),
            Req::Kanji { font, view: [sx, sy, ox, oy], text } => {
                let kt = match font {
                    0 => Kt::SmallProportional,
                    1 => Kt::SmallFixed,
                    2 => Kt::LargeProportional,
                    _ => Kt::LargeFixed,
                };
                let bytes = text.map(|t| t.0).unwrap_or_default();
                let view = LayerView { sx, sy, ox, oy, scissor: Scissor::FULL, margin: 0 };
                let mut k = Kanji::new(kt, 128, 16);
                let quads = k.disp(&assets.fonts, &bytes, -1, &view, &Names::default());
                let q: Vec<String> = quads
                    .iter()
                    .map(|q| {
                        format!(
                            "[[{},{},{},{}],[{},{}],[{},{}],[{},{}],[{},{}],{}]",
                            q.rgba[0],
                            q.rgba[1],
                            q.rgba[2],
                            q.rgba[3],
                            q.uv0.0,
                            q.uv0.1,
                            q.xy0.0,
                            q.xy0.1,
                            q.uv1.0,
                            q.uv1.1,
                            q.xy1.0,
                            q.xy1.1,
                            q.shadow as i32
                        )
                    })
                    .collect();
                let hexs: String = k.tex.iter().map(|b| format!("{b:02x}")).collect();
                let volume = assets.fonts.volume();
                let mut slot = Vec::new();
                slots::push_slot(volume, &mut slot, &bytes);
                println!(
                    "{{\"clm\":{},\"tex\":\"{hexs}\",\"quads\":[{}],\"len\":{},\"slot\":\"{}\"}}",
                    k.letters.len(),
                    q.join(","),
                    str_len(volume, &bytes, &Names::default()),
                    slot.iter().map(|b| format!("{b:02x}")).collect::<String>()
                );
            }
            Req::Datascen => println!("{}", data_probe::scenario(&assets, &mut lines)?),
            Req::Savemenu => data_probe::save_menu(&assets, &mut lines)?,
            Req::Datapar { rec, slot, no } => {
                println!("{}", data_probe::piece(&assets, data_probe::Piece::Par(rec, slot, no))?)
            }
            Req::Datacur { list_no, result, count, rate } => {
                println!("{}", data_probe::piece(&assets, data_probe::Piece::Cur { list_no, result, count, rate })?)
            }
            Req::Datacursor { px, py, small, alpha, result, count, rate } => println!(
                "{}",
                data_probe::piece(&assets, data_probe::Piece::Cursor { px, py, small, alpha, result, count, rate })?
            ),
            Req::Databtn { bx, by, count, rate } => {
                println!("{}", data_probe::piece(&assets, data_probe::Piece::Button { bx, by, count, rate })?)
            }
            Req::Nerun { hp, sp, new_game } => println!("{}", name_probe::run(&assets, hp, sp, new_game, &mut lines)?),
        }
    }
    Ok(())
}

/// The Data screen's requests (`tools/test_desktop_data_rs.py`).
mod data_probe {
    use std::cell::RefCell;
    use std::collections::BTreeMap;
    use std::rc::Rc;

    use piney_data::volume::Volume;
    use piney_desktop::app::data::{Data, trace};
    use piney_desktop::app::mail::{MailCtx, Views};
    use piney_desktop::assets::Assets;
    use piney_desktop::card::savesys::{INDEX_SIZE, INFO_SIZE};
    use piney_desktop::card::{self, MakeDirFault, MemoryCard, PortState};
    use piney_desktop::draw::anm::Ctx;
    use piney_desktop::draw::view::View;
    use piney_input::{Buttons, Pad};
    use piney_probe::{Command, HexBytes, until_end};

    type Res<T> = Result<T, Box<dyn std::error::Error>>;

    /// One port of the in-memory card: what the scenario set, and the files
    /// by the game's paths.
    #[derive(Clone, Default)]
    struct SimPort {
        present: bool,
        ps2: bool,
        formatted: bool,
        full: bool,
        fail_write: bool,
        fail_sys: bool,
        fail_fmt: bool,
        fail_dir: bool,
        dir: bool,
        files: BTreeMap<String, Vec<u8>>,
    }

    /// The card the test's Python side keeps too: ccMcard::CheckPort's
    /// answer from the flags, writes to slot files failing with FAILWRITE,
    /// to the index with FAILSYS.
    #[derive(Clone)]
    struct SimCard(Rc<RefCell<[SimPort; 2]>>, Volume);

    fn index_path(v: Volume) -> String {
        format!("/{0}/{0}", card::own_dir_name(v))
    }

    fn slot_path(v: Volume, slot: usize) -> String {
        format!("/{}/{}", card::own_dir_name(v), card::slot_file_name(slot))
    }

    impl SimCard {
        fn new(v: Volume) -> Self {
            SimCard(Rc::default(), v)
        }

        fn port(&self, port: i32) -> std::cell::RefMut<'_, SimPort> {
            std::cell::RefMut::map(self.0.borrow_mut(), |p| &mut p[port.clamp(0, 1) as usize])
        }
    }

    impl MemoryCard for SimCard {
        fn check_port(&mut self, port: i32) -> PortState {
            let p = self.port(port);
            if !p.present {
                PortState::NoCard
            } else if !p.ps2 {
                PortState::NotPs2
            } else if !p.formatted {
                PortState::Unformatted
            } else if p.dir {
                PortState::Ready
            } else if p.full {
                PortState::Full
            } else {
                PortState::NoDirectory
            }
        }

        fn read_index(&mut self, port: i32, _vol: i32) -> Option<Vec<u8>> {
            let p = self.port(port);
            p.files.get(&index_path(self.1)).map(|b| b[..b.len().min(INDEX_SIZE)].to_vec())
        }

        fn write_index(&mut self, port: i32, index: &[u8; INDEX_SIZE]) -> bool {
            let mut p = self.port(port);
            if p.fail_sys {
                // sceMcOpen created the file; the write failed.
                p.files.entry(index_path(self.1)).or_default();
                return false;
            }
            p.files.insert(index_path(self.1), index.to_vec());
            true
        }

        fn write_slot(&mut self, port: i32, slot: usize, data: &[u8]) -> bool {
            let mut p = self.port(port);
            if p.fail_write {
                p.files.entry(slot_path(self.1, slot)).or_default();
                return false;
            }
            p.files.insert(slot_path(self.1, slot), data.to_vec());
            true
        }

        fn format(&mut self, port: i32) -> bool {
            let mut p = self.port(port);
            if p.fail_fmt {
                return false;
            }
            p.formatted = true;
            p.dir = false;
            p.files.clear();
            true
        }

        fn make_dir(&mut self, port: i32) -> Result<(), MakeDirFault> {
            let v = self.1;
            p_make_dir(&mut self.port(port), v)
        }
    }

    /// ccMcard::MakeDir: the directory, twelve slot files, the index.
    fn p_make_dir(p: &mut SimPort, v: Volume) -> Result<(), MakeDirFault> {
        if p.fail_dir {
            return Err(MakeDirFault::NoDirectory);
        }
        p.dir = true;
        if p.fail_write {
            p.files.entry(slot_path(v, 0)).or_default();
            return Err(MakeDirFault::NotWritten);
        }
        for s in 0..12 {
            p.files.insert(slot_path(v, s), vec![0; piney_desktop::card::savesys::slot_size(v)]);
        }
        if p.fail_sys {
            p.files.entry(index_path(v)).or_default();
            return Err(MakeDirFault::NotWritten);
        }
        p.files.insert(index_path(v), vec![0; INDEX_SIZE]);
        Ok(())
    }

    /// A card port's flags: present, PS2, formatted, full, then the
    /// failures of writes, the index, formatting and the directory.
    fn set_port(p: &mut SimPort, flags: [bool; 8]) {
        let [present, ps2, formatted, full, fail_write, fail_sys, fail_fmt, fail_dir] = flags;
        (p.present, p.ps2, p.formatted, p.full) = (present, ps2, formatted, full);
        (p.fail_write, p.fail_sys, p.fail_fmt, p.fail_dir) = (fail_write, fail_sys, fail_fmt, fail_dir);
    }

    /// The card and save lines both scripts share.
    #[derive(Command)]
    pub enum CardLine {
        Card {
            port: i32,
            flags: [bool; 8],
        },
        Dir(i32),
        /// A file in the volume's directory (the directory made too).
        File {
            port: i32,
            name: String,
            bytes: Option<HexBytes>,
        },
        /// Bytes into the save at a decimal offset.
        Save {
            at: usize,
            bytes: Option<HexBytes>,
        },
        /// The card position: port and file.
        Sys(i32, i32),
    }

    /// One of `datascen`'s lines.
    #[derive(Command)]
    pub enum ScenLine {
        #[command(flatten)]
        Card(CardLine),
        Rate(u32),
        Frame {
            direct: u32,
            push: u32,
            unpush: u32,
            repeat: u32,
            count: u32,
        },
    }

    /// One of `savemenu`'s lines.
    #[derive(Command)]
    pub enum MenuLine {
        #[command(flatten)]
        Card(CardLine),
        Frames(usize),
        /// openReqNum 8 at frame F.
        Open(usize),
        Rate(u32),
        /// No controller in port 1 (`ccPad.status` 0).
        Unplugged,
        Pad {
            frame: usize,
            push: u32,
            repeat: u32,
        },
    }

    impl SimCard {
        /// A card or save line: the card's state, or the save's bytes; the
        /// position it names.
        fn apply(&self, line: CardLine, volume: Volume, save: &mut piney_desktop::SaveState) -> Option<(i32, i32)> {
            match line {
                CardLine::Card { port, flags } => set_port(&mut self.port(port), flags),
                CardLine::Dir(port) => self.port(port).dir = true,
                CardLine::File { port, name, bytes } => {
                    let mut p = self.port(port);
                    p.dir = true;
                    p.files.insert(
                        format!("/{}/{name}", card::own_dir_name(volume)),
                        bytes.map(|b| b.0).unwrap_or_default(),
                    );
                }
                CardLine::Save { at, bytes } => {
                    let b = bytes.map(|b| b.0).unwrap_or_default();
                    save.save.bytes_mut()[at..at + b.len()].copy_from_slice(&b);
                }
                CardLine::Sys(port, file) => return Some((port, file)),
            }
            None
        }
    }

    fn hex(b: &[u8]) -> String {
        b.iter().map(|c| format!("{c:02x}")).collect()
    }

    /// `datascen`: the frames' states and events, then the card's files.
    pub fn scenario<I: Iterator<Item = std::io::Result<String>>>(assets: &Assets, lines: &mut I) -> Res<String> {
        let card = SimCard::new(assets.volume);
        let mut data = Data::new(assets)?;
        data.set_card(Box::new(card.clone()));
        let mut save = super::fresh(assets);
        let mut views = Views::default();
        let mut rate = 1;
        let mut entered = false;
        let mut frames = Vec::new();
        for line in until_end(lines)? {
            match line {
                ScenLine::Card(c) => {
                    if let Some((port, file)) = card.apply(c, assets.volume, &mut save) {
                        data.set_card_position(port, file);
                    }
                }
                ScenLine::Rate(r) => rate = r,
                ScenLine::Frame { direct, push, unpush, repeat, count } => {
                    let b = Buttons;
                    let pad = Pad {
                        direct: b(direct),
                        push: b(push),
                        unpush: b(unpush),
                        repeat: b(repeat),
                        ..Pad::default()
                    };
                    let mut req = Vec::new();
                    let mut ctx = Ctx::new(View::default());
                    let names = save.names();
                    let mut x = MailCtx {
                        ctx: &mut ctx,
                        fonts: &assets.fonts,
                        names,
                        save: &mut save,
                        req: &mut req,
                        views: &mut views,
                        count,
                        frame_rate: rate,
                        menu_free: true,
                    };
                    trace::start();
                    if !entered {
                        data.enter(&mut x);
                        entered = true;
                    }
                    let r = data.main(&mut x, &pad);
                    if r == -1 {
                        // Left: the next frame opens the screen again.
                        data.end_req();
                        entered = false;
                    } else {
                        data.draw_back(&mut x);
                    }
                    let ev = trace::stop();
                    let s = &data.save_sys;
                    let st = data.probe_state();
                    frames.push(format!(
                        "{{\"state\":[{},{},{},{},{},{},{},{},{},{}],\"ret\":{r},\"ev\":[{}]}}",
                        st[0],
                        st[1],
                        st[2],
                        st[3],
                        st[4],
                        st[5],
                        s.result,
                        s.proccess,
                        s.file_num,
                        s.port,
                        ev.join(",")
                    ));
                }
            }
        }
        let mut files = Vec::new();
        for (port, p) in card.0.borrow().iter().enumerate() {
            for (path, b) in &p.files {
                let v = if b.iter().all(|&c| c == 0) { format!("zeros:{}", b.len()) } else { hex(b) };
                files.push(format!("\"{port}:{path}\":\"{v}\""));
            }
        }
        Ok(format!("{{\"frames\":[{}],\"files\":{{{}}}}}", frames.join(","), files.join(",")))
    }

    /// `savemenu`: the save menus after the staff roll (dtmenu.rs, menus 8
    /// and 9) over the card, frame by frame (`tools/test_desktop_savemenu_rs.py`).
    /// Lines: `frames N`, `open F` (openReqNum 8 at frame F), the card, save
    /// and `sys` lines of `datascen`, `pad F PUSH REPEAT`, `end`. Prints a
    /// line a frame (state, the menu's events, its requests), then the
    /// card's files.
    pub fn save_menu<I: Iterator<Item = std::io::Result<String>>>(assets: &Assets, lines: &mut I) -> Res<()> {
        use std::collections::HashMap;

        use piney_desktop::Request;
        use piney_desktop::card::savesys::SaveSys;
        use piney_desktop::event::dtmenu::{DtMenu, MenuCtx};

        let mut card = SimCard::new(assets.volume);
        let mut sys = SaveSys::new(assets.volume);
        let mut save = super::fresh(assets);
        let (mut n, mut open, mut rate) = (0usize, 0usize, 1u32);
        // No controller in port 1 (`ccPad.status` 0).
        let mut unplugged = false;
        let mut script: HashMap<usize, (u32, u32)> = HashMap::new();
        for line in until_end(lines)? {
            match line {
                MenuLine::Card(c) => {
                    if let Some(at) = card.apply(c, assets.volume, &mut save) {
                        (sys.port, sys.file_num) = at;
                    }
                }
                MenuLine::Frames(f) => n = f,
                MenuLine::Open(f) => open = f,
                MenuLine::Rate(r) => rate = r,
                MenuLine::Unplugged => unplugged = true,
                MenuLine::Pad { frame, push, repeat } => {
                    script.insert(frame, (push, repeat));
                }
            }
        }
        let mut menu = DtMenu::new(assets.volume, Default::default());
        let names = save.names();
        for f in 1..n {
            if f == open {
                menu.open_req = 8;
            }
            // ccThSaveSys (priority 20) before the menu task; its first
            // frame only breathes.
            match menu.save_task {
                1 => menu.save_task = 2,
                2 if sys.running => sys.main_proccess(&mut card, &save),
                _ => {}
            }
            let (push, repeat) = script.get(&f).copied().unwrap_or((0, 0));
            let pad = Pad { push: Buttons(push), repeat: Buttons(repeat), unplugged, ..Pad::default() };
            let mut req = Vec::new();
            let mut x = MenuCtx {
                save: &mut save,
                req: &mut req,
                pad: &pad,
                enable_reset: true,
                names: names.clone(),
                save_sys: Some(&mut sys),
            };
            menu.trace.clear();
            menu.frame(&mut x);
            let mut ctx = Ctx::new(View::default());
            menu.disp(&mut ctx, &assets.fonts, &names, rate);
            let r: Vec<String> = req
                .iter()
                .map(|q| match q {
                    Request::Se(s) => format!("[\"se\",{}]", s.0),
                    other => format!("[\"other\",\"{other:?}\"]"),
                })
                .collect();
            let ss = menu.save_state();
            let ss: Vec<String> = ss.iter().map(|v| v.to_string()).collect();
            println!(
                "{{\"f\":{f},\"st\":[{},{},{},{},{},{}],\"save\":[{}],\"sys\":[{},{},{},{},{}],\"ev\":[{}],\"req\":[{}]}}",
                menu.menu,
                menu.menu_next,
                menu.menu_status,
                menu.proccess,
                menu.alpha,
                menu.check_menu_type(),
                ss.join(","),
                sys.result,
                sys.proccess,
                sys.port,
                sys.file_num,
                i32::from(sys.running),
                menu.trace.join(","),
                r.join(",")
            );
        }
        let mut files = Vec::new();
        for (port, p) in card.0.borrow().iter().enumerate() {
            for (path, b) in &p.files {
                let v = if b.iter().all(|&c| c == 0) { format!("zeros:{}", b.len()) } else { hex(b) };
                files.push(format!("\"{port}:{path}\":\"{v}\""));
            }
        }
        println!("{{\"files\":{{{}}}}}", files.join(","));
        Ok(())
    }

    /// `datapar`, `datacur`, `datacursor`, `databtn`: one call.
    pub enum Piece {
        Par(HexBytes, usize, i32),
        Cur { list_no: i32, result: u32, count: u32, rate: u32 },
        Cursor { px: i32, py: i32, small: bool, alpha: i32, result: u32, count: u32, rate: u32 },
        Button { bx: i32, by: i32, count: u32, rate: u32 },
    }

    /// One call's events.
    pub fn piece(assets: &Assets, piece: Piece) -> Res<String> {
        let mut data = Data::new(assets)?;
        let mut save = super::fresh(assets);
        let mut views = Views::default();
        let mut req = Vec::new();
        let mut ctx = Ctx::new(View::default());
        let (count, rate) = match piece {
            Piece::Cur { count, rate, .. } | Piece::Cursor { count, rate, .. } | Piece::Button { count, rate, .. } => {
                (count, rate)
            }
            Piece::Par(..) => (0, 1),
        };
        let names = save.names();
        let mut x = MailCtx {
            ctx: &mut ctx,
            fonts: &assets.fonts,
            names,
            save: &mut save,
            req: &mut req,
            views: &mut views,
            count,
            frame_rate: rate,
            menu_free: true,
        };
        data.probe_set_data(&mut x);
        trace::start();
        match piece {
            Piece::Par(rec, slot, no) => {
                let rec: [u8; INFO_SIZE] = rec.0.try_into().map_err(|_| "a record of INFO_SIZE bytes")?;
                data.probe_set_save_par(&mut x, &rec, slot, no);
            }
            Piece::Cur { list_no, result, .. } => data.probe_draw_cur(&mut x, list_no, result),
            Piece::Cursor { px, py, small, alpha, result, .. } => {
                data.probe_cursor(&mut x, px, py, small, alpha, result)
            }
            Piece::Button { bx, by, .. } => data.probe_button(&mut x, bx, by),
        }
        Ok(format!("[{}]", trace::stop().join(",")))
    }
}

/// The name entry's requests (`tools/test_desktop_name_rs.py`).
mod name_probe {
    use piney_desktop::assets::Assets;
    use piney_desktop::event::name_entry::{NameEntry, SPC_MAX_HP, SPC_MAX_SP, trace};
    use piney_desktop::save::offset;
    use piney_desktop::{Request, Se};
    use piney_input::{Buttons, Pad};
    use piney_probe::{Command, until_end};

    type Res<T> = Result<T, Box<dyn std::error::Error>>;

    /// A frame: the pad, and whether to trace its draws.
    #[derive(Command)]
    enum Step {
        Pad { push: u32, unpush: u32, repeat: u32, draw: bool },
    }

    fn cstr(b: &[u8]) -> String {
        b.iter().take_while(|&&c| c != 0).map(|c| format!("{c:02x}")).collect()
    }

    /// `nerun`: each frame's state, sounds, return and (where asked) draw
    /// calls, then the names in the save.
    pub fn run<I: Iterator<Item = std::io::Result<String>>>(
        assets: &Assets,
        hp: i16,
        sp: i16,
        new_game: u8,
        lines: &mut I,
    ) -> Res<String> {
        let mut state = super::fresh(assets);
        state.save.set_i16(offset::SPC_PARAM + SPC_MAX_HP, hp);
        state.save.set_i16(offset::SPC_PARAM + SPC_MAX_SP, sp);
        state.save.set_u8(offset::NEW_GAME_FLAG, new_game);
        let mut ne = NameEntry::of(assets.volume, &assets.archive, &state)?;
        let mut frames = Vec::new();
        for (count, Step::Pad { push, unpush, repeat, draw }) in (0..).zip(until_end(lines)?) {
            let pad = Pad { push: Buttons(push), unpush: Buttons(unpush), repeat: Buttons(repeat), ..Pad::default() };
            let was = ne.done();
            if draw {
                trace::start();
            }
            ne.step(&pad, &mut state, count);
            let ev = if draw { format!(",\"ev\":[{}]", trace::stop().join(",")) } else { String::new() };
            let se: Vec<String> = ne
                .take_requests()
                .iter()
                .filter_map(|r| match r {
                    Request::Se(Se(n)) => Some(n.to_string()),
                    _ => None,
                })
                .collect();
            let g = ne.logic();
            let st = [
                i32::from(g.main_act),
                i32::from(g.cur_act),
                g.x,
                g.y,
                i32::from(g.name_act),
                i32::from(g.name_num),
                i32::from(g.sw),
                i32::from(g.tlans),
                g.trans,
                g.err,
                i32::from(g.dialog),
                i32::from(g.win_act),
                g.info_count,
                i32::from(g.all_lock),
                g.play_lock,
                g.move_lock,
                i32::from(g.str_max),
                i32::from(g.q),
                i32::from(g.now_mode),
                g.win_trans,
                g.no,
                g.disp_cur.0,
                g.disp_cur.1,
                i32::from(g.rep.push_cnt),
                i32::from(g.rep.repeat_count),
                g.time_count,
                g.switch,
                i32::from(g.name_flg),
                i32::from(g.temp_main_act),
                i32::from(g.tmp_win_act),
            ];
            let st: Vec<String> = st.iter().map(|x| x.to_string()).collect();
            let strs = [
                &g.names[0][..],
                &g.names[1],
                &g.names[2],
                &g.temp_name,
                &g.cbuf,
                &g.blockbuf,
                &g.true_names[0],
                &g.true_names[1],
                &g.entry_name,
                &g.entry_game_name,
            ]
            .map(|b| format!("\"{}\"", cstr(b)));
            frames.push(format!(
                "{{\"st\":[{}],\"str\":[{}],\"se\":[{}],\"ret\":{}{ev}}}",
                st.join(","),
                strs.join(","),
                se.join(","),
                i32::from(ne.done() && !was)
            ));
        }
        Ok(format!(
            "{{\"frames\":[{}],\"names\":[\"{}\",\"{}\"]}}",
            frames.join(","),
            cstr(state.save.name()),
            cstr(state.save.real_name())
        ))
    }
}
