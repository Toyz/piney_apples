//! What the boss probes share: the owned [`Probe`] that keeps what each
//! read from the disc across requests, the [`BossProbe`] each boss's
//! module implements ([`BossReq`] its requests, [`answer`] runs them), and
//! the pieces of a case every boss's run repeats ([`Fighters`],
//! [`Members`], [`Start`], [`Menu`]).

use std::any::Any;
use std::collections::HashMap;

use piney_battle::boss::Out;
use piney_battle::tables::Tables;
use piney_data::archive::Archive;
use piney_data::ccs::Ccs;
use piney_data::iso::Iso;
use piney_data::scene::Scene;

use piney_battle::chara::Char;
use piney_battle::enemy::ai::Genrand;
use piney_battle::rand::Rand;
use piney_battle::scene::Scene as BattleScene;
use piney_probe::{Arg, Command, Counted, Error, Radix, Words};

use crate::boss::{CamSet, ProbeBlur};
use crate::{Ix, Rec, Toks};

/// A clip's name to its frames and whether it loops.
pub(crate) type Clips = HashMap<String, (u32, bool)>;

/// The probe's state across requests: the disc, and what each boss probe
/// read from it, by the probe's name, with the key it was read for.
pub(crate) struct Probe {
    iso: String,
    data: HashMap<&'static str, (String, Box<dyn Any>)>,
}

impl Probe {
    pub(crate) fn new(iso: String) -> Probe {
        Probe { iso, data: HashMap::new() }
    }
}

/// A boss's requests: `{NAME}clips` answers its clips as `{name: [frames,
/// looping]}`, and `{NAME}{suffix}` for each of [`BossProbe::RUNS`] runs a
/// case with what [`BossProbe::load`] read.
pub(crate) trait BossProbe {
    const NAME: &'static str;
    /// The suffixes that run a case (`""` the plain one).
    const RUNS: &'static [&'static str];
    /// What it reads from the disc once: its clips, and anything else its
    /// cases need.
    type Data: 'static;
    /// A run's arguments.
    type Case;

    /// The request's key to the data, read before the command's own
    /// arguments (Kyvia's fight); the data is read again when it changes.
    fn key(_t: &mut Toks) -> Result<String, Error> {
        Ok(String::new())
    }

    /// The arguments of run `suffix` on the data read for `key`.
    fn case(suffix: &str, key: &str, t: &mut Toks) -> Result<Self::Case, Error>;

    fn load(iso: &str, key: &str) -> Self::Data;

    fn clips(data: &Self::Data) -> &Clips;

    fn run(suffix: &str, tables: &Tables, data: &Self::Data, case: Self::Case) -> String;
}

/// One of `P`'s requests, parsed: its key, then its clips or a run.
pub(crate) struct BossReq<P: BossProbe> {
    key: String,
    ask: Ask<P::Case>,
}

enum Ask<C> {
    Clips,
    Run(&'static str, C),
}

impl<P: BossProbe> Command for BossReq<P> {
    fn parse_named(name: &str, w: &mut Words<'_>) -> Option<Result<Self, Error>> {
        let suffix = name.strip_prefix(P::NAME)?;
        let run = P::RUNS.iter().copied().find(|&r| r == suffix);
        if suffix != "clips" && run.is_none() {
            return None;
        }
        let mut t = Toks(w);
        let read = |t: &mut Toks| {
            let key = P::key(t)?;
            let ask = match run {
                Some(r) => Ask::Run(r, P::case(r, &key, t)?),
                None => Ask::Clips,
            };
            Ok(BossReq { key, ask })
        };
        Some(read(&mut t))
    }
}

/// A request of `P`'s answered, reading its data first if its key changed.
pub(crate) fn answer<P: BossProbe>(probe: &mut Probe, req: BossReq<P>, tables: &Tables) -> String {
    let BossReq { key, ask } = req;
    if probe.data.get(P::NAME).is_none_or(|(k, _)| *k != key) {
        let data = P::load(&probe.iso, &key);
        probe.data.insert(P::NAME, (key, Box::new(data)));
    }
    let data = probe.data[P::NAME].1.downcast_ref::<P::Data>().expect("a probe's own data");
    match ask {
        Ask::Clips => clips_json(P::clips(data)),
        Ask::Run(suffix, case) => P::run(suffix, tables, data, case),
    }
}

/// A boss's case: the fighters, the party, the start, what the boss's own
/// run reads before its script (`X`), the scripted affects (`S` each, on
/// their frames), the menu types by frame, what it reads after them (`Y`),
/// the blur and the cameras.
#[derive(Arg)]
pub(crate) struct Fight<X, S, Y = ()> {
    pub(crate) fighters: Fighters,
    pub(crate) party: Members,
    pub(crate) start: Start,
    pub(crate) own: X,
    pub(crate) script: Counted<S>,
    pub(crate) menus: Counted<(usize, i32)>,
    pub(crate) after: Y,
    pub(crate) blur: ProbeBlur,
    pub(crate) cams: CamSet,
}

/// A place: three words, w 1.0.
#[derive(Clone, Copy)]
pub(crate) struct Point(pub(crate) [u32; 4]);

impl Arg for Point {
    fn take(w: &mut Words<'_>, radix: Radix) -> Result<Point, Error> {
        let [x, y, z] = w.arg(radix)?;
        Ok(Point([x, y, z, 0x3f80_0000]))
    }
}

/// A fight's characters: `N CHAR...` then the party list `K i...` (a
/// boss's scene has no enemy list).
pub(crate) struct Fighters(pub(crate) BattleScene);

impl Arg for Fighters {
    fn take(w: &mut Words<'_>, radix: Radix) -> Result<Fighters, Error> {
        let chars: Counted<Rec<Char>> = w.arg(radix)?;
        let pcs: Counted<usize> = w.arg(radix)?;
        Ok(Fighters(BattleScene {
            chars: chars.0.into_iter().map(|c| c.0).collect(),
            pc_list: pcs.0,
            ..BattleScene::default()
        }))
    }
}

/// The party: its members' indices (-1 for none) and their ids.
#[derive(Arg)]
pub(crate) struct Members {
    members: [Ix; 3],
    pub(crate) ids: [i32; 3],
}

impl Members {
    pub(crate) fn members(&self) -> [Option<usize>; 3] {
        self.members.map(|m| m.0)
    }
}

/// The start of a boss's run: `ME CENTER[3] KPOS[4] KDIRC[4] RAND GENRAND
/// MTI COUNT FRAMES`, the boss's index, its center, Kite's place and turn,
/// the generators' states, the frame count at the start and the frames to
/// run.
pub(crate) struct Start {
    pub(crate) me: usize,
    pub(crate) center: [u32; 4],
    pub(crate) kpos: [u32; 4],
    pub(crate) kdirc: [u32; 4],
    pub(crate) rand: Rand,
    pub(crate) cc: Genrand,
    pub(crate) count0: u32,
    pub(crate) frames: usize,
}

impl Arg for Start {
    fn take(w: &mut Words<'_>, radix: Radix) -> Result<Start, Error> {
        let me = w.arg(radix)?;
        let Point(center) = w.arg(radix)?;
        let (kpos, kdirc) = w.arg(radix)?;
        let rand = Rand(w.arg(radix)?);
        let mut cc = Genrand::seeded(w.arg(radix)?);
        cc.mti = w.arg(radix)?;
        let (count0, frames) = w.arg(radix)?;
        Ok(Start { me, center, kpos, kdirc, rand, cc, count0, frames })
    }
}

/// Every clip of the CCS files `stems` in `DATA.BIN` (a later file's clip
/// over an earlier's of the same name); `each` sees every file read, for a
/// probe that wants more of it.
pub(crate) fn load_clips(iso: &str, stems: &[&str], mut each: impl FnMut(&str, &Ccs, &Scene)) -> Clips {
    let mut iso = Iso::open(iso).expect("the ISO");
    let arc = Archive::new(iso.read_path("DATA/DATA.BIN").expect("DATA.BIN")).expect("DATA.BIN");
    let mut clips = Clips::new();
    for &stem in stems {
        let Ok(raw) = arc.inflate_named(stem) else { continue };
        let ccs = Ccs::parse(raw).expect("a CCSF");
        let scene = Scene::read(&ccs).expect("its scene");
        each(stem, &ccs, &scene);
        for a in piney_data::anim::Animation::all(&ccs, &scene).expect("its animations") {
            if let Some(name) = ccs.object_name(a.object) {
                clips.insert(name.to_string(), (a.frames, a.looping));
            }
        }
    }
    clips
}

/// The clips by name, as `{name: [frames, looping]}`.
fn clips_json(clips: &Clips) -> String {
    let mut v: Vec<_> = clips.iter().collect();
    v.sort();
    let body: Vec<String> = v.iter().map(|(k, (f, l))| format!("\"{k}\":[{f},{}]", u8::from(*l))).collect();
    format!("{{{}}}", body.join(","))
}

/// What a boss's outs leave of the battle menu, as the harness reads it
/// back: `MenuForbid` the forbid the next frame's `Env` carries and words 0
/// and 1, `CursorOff` word 2, `StreamMenu` words 3 to 5. A boss with more
/// to show keeps it past them (`N` 7: Corbenik's panel, Kyvia's dummy
/// target).
pub(crate) struct Menu<const N: usize = 6> {
    pub(crate) forbid: i16,
    pub(crate) words: [i32; N],
}

impl<const N: usize> Default for Menu<N> {
    fn default() -> Self {
        Menu { forbid: 0, words: [0; N] }
    }
}

impl<const N: usize> Menu<N> {
    /// `o` taken in; false when it is none of the menu's.
    pub(crate) fn take(&mut self, o: &Out) -> bool {
        match o {
            Out::MenuForbid { on, chat_except } => {
                self.forbid = i16::from(*on);
                self.words[0] = i32::from(*on);
                if *on {
                    if *chat_except {
                        self.words[1] = 1;
                    }
                } else {
                    self.words[1] = 0;
                }
            }
            Out::CursorOff(on) => self.words[2] = i32::from(*on),
            Out::StreamMenu { stream, mask } => {
                self.words[3] = 0x104a;
                self.words[4] = *mask;
                self.words[5] = *stream;
            }
            _ => return false,
        }
        true
    }
}
