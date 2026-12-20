//! Where towns and event areas put their static models
//! (`piney_data::statics`, `docs/engine/statics.md`): every `MODELTABLE`
//! (`STATIC_MODEL_INFO`, 0x14 bytes) and `OBJTABLE` (`STATIC_OBJ_INFO`,
//! 0x18 bytes) object of gcmn.prg, each with the `DATA.BIN` members that
//! hold all it names, and the scene files each `ROOTTOWN` / `EVENTAREA`
//! constructor asks `ccStream::GetCCSAdrs` for.

use super::{keep, keep_rows, latin1};
use crate::context::Gen;
use crate::program::Program;
use crate::volume::Volume;
use piney_data::le::Le;
use piney_data::statics::{DrawPass, ModelTable, ObjTable, Position, SceneSet, StaticModel, StaticObj, Statics};
use piney_data::store::to_bytes;

const MODEL_ROW: u32 = 0x14;
const OBJ_ROW: u32 = 0x18;

/// A model table's row: (type, model, postype, posname, clip).
type ModelRow = (i32, String, i32, Option<String>, u32);
/// An object table's row: (type, clump, anime, postype, posname, clip).
type ObjRow = (i32, Option<String>, Option<String>, i32, Option<String>, u32);

fn words(b: &[u8]) -> Vec<u32> {
    b.le_iter::<u32>().collect()
}

fn text(p: &Program, va: u32) -> Result<Option<String>, String> {
    if va == 0 {
        return Ok(None);
    }
    Ok(Some(latin1(&p.cstr(va, 64)?)))
}

/// gcmn's object symbols whose name holds `word`, sorted by name.
fn tables_named<'a>(p: &'a Program, word: &str) -> Vec<&'a crate::elf::Symbol> {
    let gcmn = p.overlay_index.get("gcmn").copied();
    let mut out: Vec<_> = p
        .symbols
        .iter()
        .filter(|s| s.kind == 1 && s.size != 0 && s.name.contains(word) && Some(s.shndx as usize) == gcmn)
        .collect();
    out.sort_by(|a, b| a.name.cmp(&b.name).then(a.value.cmp(&b.value)));
    out
}

fn model_rows(p: &Program, va: u32, n: u32) -> Result<Vec<ModelRow>, String> {
    let mut rows = Vec::new();
    for k in 0..n {
        let w = words(&p.read(va + MODEL_ROW * k, MODEL_ROW as usize)?);
        if w[1] == 0 {
            continue;
        }
        let pos = if w[2] as i32 != 0 { text(p, w[3])? } else { None };
        rows.push((w[0] as i32, text(p, w[1])?.unwrap_or_default(), w[2] as i32, pos, w[4]));
    }
    Ok(rows)
}

fn model_tables(p: &Program) -> Result<Vec<(String, u32, Vec<ModelRow>)>, String> {
    let mut out = Vec::new();
    for s in tables_named(p, "MODELTABLE") {
        out.push((s.name.clone(), s.value, model_rows(p, s.value, s.size / MODEL_ROW)?));
    }
    for t in unnamed_towns(p)? {
        if !out.iter().any(|(n, _, _)| *n == t.table) {
            let rows = model_rows(p, t.va, t.rows)?;
            out.push((t.table, t.va, rows));
        }
    }
    Ok(out)
}

/// A Root Town whose constructor no symbol names (Quarantine's
/// `ROOTTOWN06`): its class, scene file and model table, its constructor
/// (the function the file's `GetCCSAdrs` is in, from its frame's
/// `addiu sp`) and where it reads the file, read from the code.
pub(crate) struct UnnamedTown {
    pub class: String,
    file: String,
    table: String,
    va: u32,
    rows: u32,
    pub ctor: u32,
    pub read_at: u32,
}

/// The `ROOTTOWN`s a later volume adds with no name to carry: each
/// `GetCCSAdrs("townNN")` outside every named function, the
/// `STATICMODEL` table its next `STATICMODEL::STATICMODEL` takes (the last
/// address built before the call) and the loop's bound (the `sltiu` after
/// it). Quarantine's town06 (gcmn 0x004ec350): `RT_MODELTABLE06`, 3 rows.
pub(crate) fn unnamed_towns(p: &Program) -> Result<Vec<UnnamedTown>, String> {
    let Some(ov) = &p.overlay else { return Ok(Vec::new()) };
    let ccs = p.symbol_named("GetCCSAdrs__8ccStreamFPCc").ok_or("no GetCCSAdrs")?.value;
    let Some(model) = p.symbol_named("__ct__11STATICMODELFP8ccStreamP17STATIC_MODEL_INFO").map(|s| s.value) else {
        return Ok(Vec::new());
    };
    let w = words(&p.read(ov.text, ov.text_size as usize)?);
    let built = crate::xfer::addresses(&w, p.gp);
    let jal_to = |x: u32, to: u32| x >> 26 == 3 && (x & 0x03ff_ffff) << 2 == to & 0x0fff_ffff;
    let named = |va: u32| p.functions().any(|f| f.value <= va && va < f.value + f.size.max(4));
    let mut out = Vec::new();
    for (i, &x) in w.iter().enumerate() {
        let at = ov.text + 4 * i as u32;
        if !jal_to(x, ccs) || named(at) {
            continue;
        }
        let file = (i.saturating_sub(5)..=(i + 1).min(w.len() - 1))
            .rev()
            .find_map(|j| built.get(&j).filter(|_| (w[j] >> 16) & 31 == 4))
            .map(|&va| p.cstr(va, 64).map(|b| latin1(&b)))
            .transpose()?;
        let Some(file) = file else { continue };
        let Some(digits) = file
            .strip_prefix("town")
            .filter(|d| d.len() == 2 && d.bytes().all(|c| c.is_ascii_digit()))
            .map(str::to_string)
        else {
            continue;
        };
        let Some(call) = (i..(i + 400).min(w.len())).find(|&j| jal_to(w[j], model)) else { continue };
        let Some(va) = (i..call)
            .rev()
            .filter_map(|j| built.get(&j).copied())
            .find(|&a| !(ov.text..ov.text + ov.text_size).contains(&a))
        else {
            continue;
        };
        let Some(rows) = (call..(call + 12).min(w.len())).find(|&j| w[j] >> 26 == 0x0B).map(|j| w[j] & 0xFFFF) else {
            continue;
        };
        // addiu sp, sp, -n: the frame the constructor opens.
        let Some(start) = (0..i).rev().find(|&j| w[j] >> 16 == 0x27BD && w[j] & 0x8000 != 0) else { continue };
        out.push(UnnamedTown {
            class: format!("ROOTTOWN{digits}"),
            file,
            table: format!("RT_MODELTABLE{digits}"),
            va,
            rows,
            ctor: ov.text + 4 * start as u32,
            read_at: at,
        });
    }
    Ok(out)
}

fn obj_tables(p: &Program) -> Result<Vec<(String, u32, Vec<ObjRow>)>, String> {
    let mut out = Vec::new();
    for s in tables_named(p, "OBJTABLE") {
        let mut rows = Vec::new();
        for k in 0..s.size / OBJ_ROW {
            let w = words(&p.read(s.value + OBJ_ROW * k, OBJ_ROW as usize)?);
            if w[1] == 0 && w[2] == 0 {
                continue;
            }
            let pos = if w[3] as i32 != 0 { text(p, w[4])? } else { None };
            rows.push((w[0] as i32, text(p, w[1])?, text(p, w[2])?, w[3] as i32, pos, w[5]));
        }
        out.push((s.name.clone(), s.value, rows));
    }
    Ok(out)
}

/// The class a constructor's symbol names (`__ct__10ROOTTOWN01Fv`), if it
/// is a `ROOTTOWN` or `EVENTAREA` one.
fn constructed(name: &str) -> Option<&str> {
    let rest = name.strip_prefix("__ct__")?;
    let rest = rest.trim_start_matches(|c: char| c.is_ascii_digit());
    let class = rest.strip_suffix("Fv")?;
    let ok = (class.starts_with("ROOTTOWN") || class.starts_with("EVENTAREA"))
        && class.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
    ok.then_some(class)
}

/// [(class, [file])]: the scene files each constructor asks for, in order:
/// the text whose address `$a0` holds at each `jal GetCCSAdrs` (its delay
/// slot, then back up to five).
fn scene_sets(p: &Program) -> Result<Vec<(String, Vec<String>)>, String> {
    let target = p.symbol_named("GetCCSAdrs__8ccStreamFPCc").ok_or("no GetCCSAdrs")?.value;
    let mut out = Vec::new();
    for f in p.functions() {
        let Some(class) = constructed(&f.name) else { continue };
        let w = words(&p.read(f.value, (f.size / 4 * 4) as usize)?);
        let built = crate::xfer::addresses(&w, p.gp);
        let mut files: Vec<String> = Vec::new();
        for (i, &x) in w.iter().enumerate() {
            if x >> 26 != 3 || (x & 0x03ff_ffff) << 2 != target & 0x0fff_ffff {
                continue;
            }
            // The delay slot, then back five.
            for j in (i.saturating_sub(5)..=(i + 1).min(w.len() - 1)).rev() {
                if let Some(&va) = built.get(&j)
                    && (w[j] >> 16) & 31 == 4
                {
                    let name = latin1(&p.cstr(va, 64)?);
                    if !files.contains(&name) {
                        files.push(name);
                    }
                    break;
                }
            }
        }
        if !files.is_empty() {
            out.push((class.to_string(), files));
        }
    }
    for t in unnamed_towns(p)? {
        if !out.iter().any(|(c, _)| *c == t.class) {
            out.push((t.class, vec![t.file]));
        }
    }
    out.sort();
    Ok(out)
}

/// {table: [member stems holding every object it names]}, for `named`
/// ([(table, [object])]).
fn scenes_for(cx: &Gen, named: &[(String, Vec<String>)], v: Volume) -> Result<Vec<Vec<String>>, String> {
    let data = cx.read(v, "DATA/DATA.BIN")?;
    let archive = piney_data::archive::Archive::new(data).map_err(|e| e.to_string())?;
    let mut found = vec![Vec::new(); named.len()];
    for m in archive.members() {
        let Ok(bytes) = archive.inflate(m) else { continue };
        let Ok(c) = piney_data::ccs::Ccs::parse(bytes) else { continue };
        let names: std::collections::HashSet<&str> = c.objects.iter().map(|o| o.name.as_str()).collect();
        let stem = m.name.to_lowercase();
        let stem = stem.rsplit_once('.').map_or(stem.as_str(), |(s, _)| s).to_string();
        for (k, (_, wanted)) in named.iter().enumerate() {
            if !wanted.is_empty() && wanted.iter().all(|w| names.contains(w.as_str())) {
                found[k].push(stem.clone());
            }
        }
    }
    Ok(found)
}

/// `DrawPass` from a row's type.
fn pass(kind: i32, where_: &str) -> Result<DrawPass, String> {
    match kind {
        0 => Ok(DrawPass::Other),
        1 => Ok(DrawPass::Floor),
        2 => Ok(DrawPass::Obj),
        3 => Ok(DrawPass::Obj2),
        _ => Err(format!("{where_}: unknown draw pass {kind}")),
    }
}

/// `Position` from a row's postype and posname.
fn position(postype: i32, posname: &Option<String>, where_: &str) -> Result<Position, String> {
    match (postype, posname) {
        (0, _) => Ok(Position::None),
        (1, Some(n)) if !n.is_empty() => Ok(Position::Dummy(keep(n.clone()))),
        (2, Some(n)) if !n.is_empty() => Ok(Position::DummyRot(keep(n.clone()))),
        _ => Err(format!("{where_}: postype {postype} with posname {posname:?}")),
    }
}

fn texts(v: &[String]) -> &'static [&'static str] {
    keep_rows(v.iter().map(|s| keep(s.clone())).collect())
}

/// The volume's statics: model tables, object tables, scene sets.
pub fn bytes(cx: &Gen, v: Volume) -> Result<Vec<u8>, String> {
    let ctx = cx.ctx(v, Some("gcmn"));
    let p = &ctx.p;
    let models = model_tables(p)?;
    let objs = obj_tables(p)?;
    let mut named: Vec<(String, Vec<String>)> =
        models.iter().map(|(n, _, rows)| (n.clone(), rows.iter().map(|r| r.1.clone()).collect())).collect();
    named.extend(
        objs.iter()
            .map(|(n, _, rows)| (n.clone(), rows.iter().flat_map(|r| [r.1.clone(), r.2.clone()]).flatten().collect())),
    );
    let scenes = scenes_for(cx, &named, v)?;
    let (model_scenes, obj_scenes) = scenes.split_at(models.len());
    let models = models
        .iter()
        .zip(model_scenes)
        .map(|((name, va, rows), scenes)| {
            let rows = rows
                .iter()
                .map(|(kind, model, postype, posname, clip)| {
                    let where_ = format!("{name} {model}");
                    Ok(StaticModel {
                        pass: pass(*kind, &where_)?,
                        model: keep(model.clone()),
                        position: position(*postype, posname, &where_)?,
                        clip: f32::from_bits(*clip),
                    })
                })
                .collect::<Result<Vec<_>, String>>()?;
            Ok(ModelTable { name: keep(name.clone()), va: *va, scenes: texts(scenes), rows: keep_rows(rows) })
        })
        .collect::<Result<Vec<_>, String>>()?;
    let objs = objs
        .iter()
        .zip(obj_scenes)
        .map(|((name, va, rows), scenes)| {
            let rows = rows
                .iter()
                .map(|(kind, clump, anime, postype, posname, clip)| {
                    let where_ = format!("{name} {}", clump.as_deref().or(anime.as_deref()).unwrap_or(""));
                    Ok(StaticObj {
                        pass: pass(*kind, &where_)?,
                        clump: clump.clone().map(keep),
                        anime: anime.clone().map(keep),
                        position: position(*postype, posname, &where_)?,
                        clip: f32::from_bits(*clip),
                    })
                })
                .collect::<Result<Vec<_>, String>>()?;
            Ok(ObjTable { name: keep(name.clone()), va: *va, scenes: texts(scenes), rows: keep_rows(rows) })
        })
        .collect::<Result<Vec<_>, String>>()?;
    let sets = scene_sets(p)?
        .iter()
        .map(|(class, files)| SceneSet { class: keep(class.clone()), files: texts(files) })
        .collect();
    let statics = Statics { models: keep_rows(models), objs: keep_rows(objs), sets: keep_rows(sets) };
    Ok(to_bytes(&statics))
}
