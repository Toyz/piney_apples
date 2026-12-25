//! Every stream's effect tasks as the port runs them, for
//! `tools/test_stream_tasks_rs.py` to run the game's beside: each scene file
//! that has a task played once in its stream, its cues and what each pass did
//! printed. The tasks with parts of their own run alone over the scene's cues,
//! the objects their tables name standing in by name; a task with texts runs
//! a second time in Parody Mode. The gate hack's town gate plays too.
//!
//! ```text
//! cargo run --release -p piney-stream --example task_probe -- ISO [--only STEM,..] [--full]
//! ```
//!
//! `scene STREAM STEM END KIND`, KIND `played`, `followed` (another scene
//! follows at once; a task that outlives its own goes on over it), `alone` or
//! `parody`; then `fogoff NAME
//! FOUND`, `banner FILE TEX LINE`, `cue STEP PARAM OBJ`, and per pass `step K
//! FRAME RAND N FNV [PARTS FNV]` with, after it, what else it did.

use std::collections::{BTreeMap, HashSet};

use piney_data::iso::Iso;
use piney_data::volume::Volume;
use piney_desktop::draw::fade::ScFade;
use piney_input::Pad;
use piney_render::Cmd;
use piney_stream::effect::{Cue, Now, Rand, Tables, Task, find_entry, listed, task_name};
use piney_stream::ending::{self, NoWorld, PartDraw, StandIns, Str0580, Str0581, World};
use piney_stream::opening::{Str0710, TextDraw};
use piney_stream::script::{Script, Scripted};
use piney_stream::{Options, Request, SkillNames, Stream, circling, opening, table};

#[path = "../tests/canon/mod.rs"]
mod canon;
use canon::{fnv, lines, part_line};

/// One scene's record.
struct Record {
    stream: usize,
    stem: String,
    end: u32,
    kind: &'static str,
    head: Vec<String>,
    cues: BTreeMap<u32, Vec<Cue>>,
    steps: Vec<String>,
}

/// What a pass did, but for what the stream's requests tell.
struct Pass<'a> {
    frame: u32,
    rand: u64,
    draws: &'a [(i16, Vec<Cmd>)],
    parts: &'a [PartDraw],
    texts: &'a [TextDraw],
    screen: ScFade,
    extra: Vec<String>,
}

struct Probe {
    full: bool,
    /// Japan's disc: its two kinds of letter are two sizes.
    japan: bool,
}

impl Probe {
    fn pass(&self, r: &mut Record, k: u32, p: Pass) {
        let drawn = lines(p.draws);
        let mut line = format!("step {k} {} {} {} {:016x}", p.frame, p.rand, drawn.len(), fnv(&drawn));
        let parts: Vec<String> = p.parts.iter().map(part_line).collect();
        if !parts.is_empty() {
            line += &format!(" {} {:016x}", parts.len(), fnv(&parts));
        }
        r.steps.push(line);
        if self.full {
            r.steps.extend(drawn.iter().chain(&parts).map(|l| format!("| {l}")));
        }
        r.steps.extend(p.extra);
        for t in p.texts {
            let hex: String = t.text.iter().map(|b| format!("{b:02x}")).collect();
            let k = t.kanji();
            let [red, green, blue, alpha] = k.colour;
            let kind = if self.japan { k.kt as i32 / 2 } else { k.kt as i32 };
            r.steps.push(format!("text {} {} {kind} {red} {green} {blue} {alpha} {hex}", k.dx, k.dy));
        }
        for (i, e) in p.screen.elems.iter().enumerate().filter(|(_, e)| e.status & 1 != 0) {
            r.steps.push(format!("screen {i} {} {} {} {:08x} {:08x}", e.status, e.cnt, e.tcnt, e.col0, e.col1));
        }
    }

    /// `task` run on its own over the record's cues, as the harness runs the
    /// game's: the frames of [`Record::end`], and two more.
    fn alone(&self, from: &Record, kind: &'static str, mut task: Task, world: &dyn World, mut run: Alone) -> Record {
        let head = from.head.clone();
        let mut r = Record { stem: from.stem.clone(), kind, head, cues: from.cues.clone(), steps: Vec::new(), ..*from };
        let mut div_z = match &task {
            Task::Str0580(_) => Some(ending::DIV_Z_0580),
            Task::Str0581(_) => Some(ending::DIV_Z_0581),
            Task::Str0710(_) => Some(opening::DIV_Z),
            _ => None,
        };
        let last = if matches!(task, Task::Str0580(_) | Task::Str0581(_)) { r.end + 5 } else { r.end + 1 };
        let fog = match &task {
            Task::Str0581(_) => Some(ending::fog_0581()),
            _ => Script::of(&task_name(&r.stem)).and_then(|s| s.fog).map(|f| f.by_depth()),
        };
        for k in 0..=last {
            let gone = k > r.end + 1;
            match &mut task {
                Task::Str0580(t) if k > r.end => t.set_param(if gone { 2 } else { 1 }),
                Task::Str0581(t) if gone => {
                    t.set_param(1);
                    t.scene_gone();
                }
                _ => {}
            }
            if matches!(&task, Task::Str0580(t) if t.done()) || matches!(&task, Task::Str0581(t) if t.done()) {
                break;
            }
            // A step's cues are queued after the pass before it.
            let cues = if k > 0 { r.cues.get(&k).cloned().unwrap_or_default() } else { Vec::new() };
            let now = Now { cues: &cues, frame: (k + 1).min(r.end), end: r.end, paused: false };
            let draws = task.step(world, &now, &mut run.screen, &mut run.rand);
            run.screen.count();
            let mut extra: Vec<String> =
                task.take_transfers().iter().map(|t| format!("transfer {} {:08x}", t.obj, t.height)).collect();
            extra.extend(task.take_marks().iter().map(|m| mark(m.obj, m.rot)));
            extra.extend(div_z.take().map(|z| format!("divz {z:08x}")));
            extra.extend(task.take_fog().or(fog.filter(|_| k == 0)).iter().map(fog_line));
            let (parts, texts) = (task.part_draws().to_vec(), task.text_draws().to_vec());
            let (rand, screen) = (run.rand.0, run.screen);
            let p = Pass { frame: now.frame, rand, draws: &draws, parts: &parts, texts: &texts, screen, extra };
            self.pass(&mut r, k, p);
        }
        r
    }
}

/// What a task run alone draws from.
struct Alone {
    rand: Rand,
    screen: ScFade,
}

impl Alone {
    fn new() -> Alone {
        Alone { rand: Rand::default(), screen: ScFade::default() }
    }
}

fn mark(obj: u32, rot: [u32; 3]) -> String {
    format!("mark {obj} {:08x} {:08x} {:08x}", rot[0], rot[1], rot[2])
}

/// Where the harness stands an object in.
fn stand_in_pos(name: &str) -> [u32; 4] {
    let x = name.bytes().map(u32::from).sum::<u32>() * 10;
    [(x as f32).to_bits(), ((name.len() * 100) as f32).to_bits(), 50f32.to_bits(), 1f32.to_bits()]
}

/// The record of the scene the stream has just started.
fn record(s: &Stream, volume: Volume) -> Option<Record> {
    let (scene, l) = (s.scene()?, s.loaded());
    let stem = l.files[scene.file].stem.clone();
    let name = task_name(&stem);
    let has = s.effect().is_some();
    assert_eq!(has, listed(volume, &name), "{stem}: the port's task and the disc's list");
    has.then_some(())?;
    let script = Script::of(&name);
    let mut head = Vec::new();
    let off: &[&str] = match script {
        Some(s) => s.fog_off,
        None if name == ending::STR0581 => &ending::FOG_OFF_0581,
        None => &[],
    };
    let found = |n: &str| find_entry(l, scene.file, n).is_some_and(|o| scene.by_obj.contains_key(&o));
    head.extend(off.iter().map(|n| format!("fogoff {n} {}", u8::from(found(n)))));
    assert_eq!(off.iter().filter(|n| found(n)).count(), scene.fog_off.len(), "{stem}: objects out of the fog");
    if let Some(row) = script.and_then(|s| piney_data::tables::stream::of(volume).skill_names.get(s.banner?)) {
        head.push(format!("banner {} {} {}", row.file.unwrap_or("-"), row.tex.unwrap_or("-"), row.row));
    }
    let stream = s.def().num;
    Some(Record { stream, stem, end: scene.frame_end, kind: "played", head, cues: BTreeMap::new(), steps: Vec::new() })
}

fn fog_line(f: &piney_render::DepthFog) -> String {
    let [r, g, b] = f.colour;
    let bits = [f.a, f.b, f.min, f.max].map(f32::to_bits);
    format!(
        "fog {:08x} {:08x} {:08x} {:08x} {:06x}",
        bits[0],
        bits[1],
        bits[2],
        bits[3],
        u32::from_le_bytes([r, g, b, 0])
    )
}

/// Stream `num` played through, its scenes that `wanted` asks for recorded.
fn play(
    probe: &Probe,
    path: &str,
    num: usize,
    wanted: &dyn Fn(&str) -> bool,
) -> Result<Vec<Record>, Box<dyn std::error::Error + Send + Sync>> {
    let mut iso = Iso::open(path)?;
    let volume = iso.volume()?;
    let gate = num == piney_data::streams::gate(volume);
    let english = !volume.japan();
    let version = if english { table::Version::English } else { table::Version::Japanese };
    let def = table::Def::read(volume, num, version)?;
    // The banner's texture as the harness hooks it, 128 texels high.
    let skill = def.entries.iter().find_map(|e| Script::of(&task_name(&e.name))?.banner);
    let skill_names = skill.map(|skill| SkillNames { skill, texture: 0, clut: 0, tex_h: 128 });
    let opts = Options { english, skill_names, ..Options::default() };
    let mut rand = Rand::default();
    let mut s = if gate {
        Stream::gate_hack(&mut iso, 0, 0, false, opts, &mut rand)?
    } else {
        Stream::with_options(&mut iso, num, opts, &mut rand)?
    };
    let pad = Pad::default();
    let at = |s: &Stream| s.entry().map(|e| (e.name.clone(), e.ofs));
    let (mut scene, mut rec, mut k) = (at(&s), record(&s, volume), 0u32);
    let (mut fog, mut reqs, mut out) = (None, s.take_requests(), Vec::new());
    // The followed scene whose task still passes, and its next step.
    let mut over: Option<(Record, u32)> = None;
    loop {
        if let Some(r) = rec.as_mut() {
            let mut extra = Vec::new();
            for q in std::mem::take(&mut reqs) {
                match q {
                    Request::Effect { param, obj, .. } if k > 0 => {
                        r.cues.entry(k).or_default().push(Cue { param, obj })
                    }
                    Request::HitMark { obj, rot, .. } if k > 0 => extra.push(mark(obj, rot)),
                    Request::Transfer { obj, height, .. } if k > 0 => {
                        extra.push(format!("transfer {obj} {height:08x}"))
                    }
                    Request::DivZ(z) => extra.push(format!("divz {z:08x}")),
                    _ => {}
                }
            }
            let now = s.scene().and_then(|sc| sc.fog);
            if now != fog {
                extra.extend(now.iter().map(fog_line));
                fog = now;
            }
            let (parts, texts) = s.effect().map_or((&[][..], &[][..]), |t| (t.part_draws(), t.text_draws()));
            let frame = s.scene().map_or(0, |sc| sc.frame_now);
            // The frame after a followed scene has the task that goes on.
            let draws = if s.effect().is_none() { s.tail_draws() } else { s.effect_draws() };
            let p = Pass { frame, rand: rand.0, draws, parts, texts, screen: s.screen(), extra };
            probe.pass(r, k, p);
        }
        // The gate hack is its first scene; the rest have no task.
        if s.done() || gate && rec.is_none() && over.is_none() {
            out.extend(over.take().map(|(r, _)| r));
            out.extend(rec.take());
            out.retain(|r: &Record| wanted(&r.stem));
            return Ok(out);
        }
        s.step(&pad, &mut rand);
        reqs = s.take_requests();
        k += 1;
        if !s.done() && at(&s) != scene {
            let step = k;
            (scene, k, fog) = (at(&s), 0, None);
            let next = record(&s, volume);
            if let Some(mut r) = std::mem::replace(&mut rec, next) {
                r.kind = "followed";
                over = Some((r, step));
            }
        }
        // A task after its scene: its packets alone.
        if let Some((mut r, k)) = over.take() {
            if s.tail_draws().is_empty() {
                out.push(r);
            } else {
                let draws = s.tail_draws();
                let screen = ScFade::default();
                let p = Pass { frame: r.end, rand: rand.0, draws, parts: &[], texts: &[], screen, extra: Vec::new() };
                probe.pass(&mut r, k, p);
                over = Some((r, k + 1));
            }
        }
    }
}

/// The record of a scene played, run again alone where the harness can only
/// run the game's so, and in Parody Mode where the task has texts.
fn again(probe: &Probe, tables: &Tables, r: Record) -> Vec<Record> {
    let name = task_name(&r.stem);
    let mut run = Alone::new();
    let ending_objs = StandIns { names: ending::names(&tables.ending), pos: stand_in_pos };
    let opening_objs = StandIns { names: ending::names(&tables.opening.events), pos: stand_in_pos };
    let made: Option<(Task, &dyn World)> = match name.as_str() {
        ending::STR0580 => {
            let t = Str0580::new(&tables.ending, &ending_objs, &mut run.rand);
            Some((Task::Str0580(Box::new(t)), &ending_objs))
        }
        ending::STR0581 => {
            let t = Str0581::new(&tables.ending, &ending_objs, &mut run.rand);
            Some((Task::Str0581(Box::new(t)), &ending_objs))
        }
        opening::STR0710 => {
            let t = Str0710::new(&tables.opening, &opening_objs, false, &mut run.rand);
            Some((Task::Str0710(Box::new(t)), &opening_objs))
        }
        circling::STR1070 => {
            let t = circling::Str1070::new(&tables.parts_1070, &mut run.rand);
            Some((Task::Str1070(Box::new(t)), &NoWorld))
        }
        _ => None,
    };
    let texts = piney_data::tables::stream::of(tables.volume).task_texts;
    match (made, Script::of(&name)) {
        (Some((task, world)), _) => vec![probe.alone(&r, "alone", task, world, run)],
        (None, Some(script)) if texts.iter().any(|t| t.scene == name) => {
            let parody = Tables { parody: true, ..tables.clone() };
            let t = Scripted::alone(script, &parody, r.end, &mut run.screen, &mut run.rand);
            let second = probe.alone(&r, "parody", Task::Scripted(Box::new(t)), &NoWorld, run);
            vec![r, second]
        }
        _ => vec![r],
    }
}

/// The streams to play for one record of every scene file with a task; one
/// whose archive the disc lacks (Infection's 21 to 105) is left out.
fn plan(iso: &mut Iso, volume: Volume, wanted: &dyn Fn(&str) -> bool) -> Vec<(usize, Vec<String>)> {
    let version = if volume.japan() { table::Version::Japanese } else { table::Version::English };
    let gate = piney_data::streams::gate(volume);
    let mut seen: HashSet<String> = HashSet::new();
    let mut out = Vec::new();
    for num in 0..table::count(volume) {
        let Ok(def) = table::Def::read(volume, num, version) else { continue };
        if def.archive().is_some_and(|a| iso.find(a).is_err()) {
            continue;
        }
        let names = def.files(0).scenes.into_iter().map(|e| e.name);
        let has_task = |n: &String| listed(volume, &task_name(n));
        let new: Vec<String> = names.filter(|n| has_task(n) && wanted(n) && seen.insert(n.clone())).collect();
        if !new.is_empty() || num == gate {
            out.push((num, new));
        }
    }
    out
}

/// Streams played at once.
const WORKERS: usize = 4;

fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let mut args = std::env::args().skip(1);
    let path = args.next().ok_or("ISO")?;
    let (mut only, mut full) = (Vec::new(), false);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--only" => only = args.next().ok_or("--only STEM,..")?.split(',').map(String::from).collect(),
            "--full" => full = true,
            _ => return Err(format!("unknown argument {a}").into()),
        }
    }
    let mut iso = Iso::open(&path)?;
    let volume = iso.volume()?;
    let probe = Probe { full, japan: volume.japan() };
    let gate = piney_data::streams::gate(volume);
    let plan = plan(&mut iso, volume, &|stem| only.is_empty() || only.iter().any(|o| o == stem));
    let tables = Tables::read(volume);
    let next = std::sync::atomic::AtomicUsize::new(0);
    let done = std::sync::Mutex::new(BTreeMap::new());
    std::thread::scope(|sc| -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let work = || -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
            while let Some((num, stems)) = plan.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
                let wanted = |stem: &str| if *num == gate { only.is_empty() } else { stems.iter().any(|s| s == stem) };
                let records = play(&probe, &path, *num, &wanted).unwrap_or_else(|e| {
                    eprintln!("stream {num} ({}): {e}", stems.join(" "));
                    Vec::new()
                });
                let all: Vec<Record> = records.into_iter().flat_map(|r| again(&probe, &tables, r)).collect();
                done.lock().unwrap().insert(*num, all);
            }
            Ok(())
        };
        let running: Vec<_> = (0..WORKERS).map(|_| sc.spawn(work)).collect();
        running.into_iter().try_for_each(|t| t.join().unwrap())
    })?;
    let mut text = String::new();
    for r in done.into_inner().unwrap().values().flatten() {
        text += &format!("scene {} {} {} {}\n", r.stream, r.stem, r.end, r.kind);
        for h in &r.head {
            text += &format!("{h}\n");
        }
        for (k, c) in r.cues.iter().flat_map(|(k, c)| c.iter().map(move |c| (k, c))) {
            text += &format!("cue {k} {} {}\n", c.param, c.obj);
        }
        for l in &r.steps {
            text += &format!("{l}\n");
        }
    }
    print!("{text}");
    Ok(())
}
