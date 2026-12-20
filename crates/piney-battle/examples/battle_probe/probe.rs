//! What the boss probes share: the owned [`Probe`] that keeps what each
//! read from the disc across requests, the [`BossProbe`] each boss's
//! module implements ([`answer`] runs it), and the pieces of a case every
//! boss's run repeats ([`Menu`], [`v4`]).

use std::any::Any;
use std::collections::HashMap;

use piney_battle::boss::Out;
use piney_battle::tables::Tables;
use piney_data::archive::Archive;
use piney_data::ccs::Ccs;
use piney_data::iso::Iso;
use piney_data::scene::Scene;

use crate::Toks;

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

    /// The request's key to the data, read before the command's own
    /// arguments (Kyvia's fight); the data is read again when it changes.
    fn key(_t: &mut Toks) -> String {
        String::new()
    }

    fn load(iso: &str, key: &str) -> Self::Data;

    fn clips(data: &Self::Data) -> &Clips;

    fn run(suffix: &str, tables: &Tables, data: &Self::Data, t: &mut Toks) -> String;
}

/// `cmd` answered by `P`; None when it is not one of `P`'s.
pub(crate) fn answer<P: BossProbe>(probe: &mut Probe, cmd: &str, t: &mut Toks, tables: &Tables) -> Option<String> {
    let suffix = cmd.strip_prefix(P::NAME)?;
    if suffix != "clips" && !P::RUNS.contains(&suffix) {
        return None;
    }
    let key = P::key(t);
    if probe.data.get(P::NAME).is_none_or(|(k, _)| *k != key) {
        let data = P::load(&probe.iso, &key);
        probe.data.insert(P::NAME, (key, Box::new(data)));
    }
    let data = probe.data[P::NAME].1.downcast_ref::<P::Data>().expect("a probe's own data");
    Some(if suffix == "clips" { clips_json(P::clips(data)) } else { P::run(suffix, tables, data, t) })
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

/// Four words of the request.
pub(crate) fn v4(t: &mut Toks) -> [u32; 4] {
    std::array::from_fn(|_| t.u32())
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
