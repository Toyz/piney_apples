use std::time::Instant;

use piney_audio::Audio;
use piney_data::volume::Volume;
use piney_input::Raw;
use zstd::zstd_safe::{CCtx, CParameter, DCtx, DParameter};

use crate::states::tests::{self as st, Run};

fn ms(t: Instant) -> f64 {
    t.elapsed().as_secs_f64() * 1e3
}

/// The mean and the largest of `v`.
fn spread(v: &[f64]) -> (f64, f64) {
    (v.iter().sum::<f64>() / v.len().max(1) as f64, v.iter().copied().fold(0.0, f64::max))
}

/// `data` compressed at `level`, against `base` as the window's start when
/// there is one: the bytes and the time.
fn squeeze(base: Option<&[u8]>, data: &[u8], level: i32) -> (Vec<u8>, f64) {
    squeeze_with(base, data, level, &[])
}

/// [`squeeze`] with more of zstd's parameters.
fn squeeze_with(base: Option<&[u8]>, data: &[u8], level: i32, more: &[CParameter]) -> (Vec<u8>, f64) {
    let t = Instant::now();
    let mut c = CCtx::create();
    c.set_parameter(CParameter::CompressionLevel(level)).unwrap();
    c.set_parameter(CParameter::WindowLog(25)).unwrap();
    for &p in more {
        c.set_parameter(p).unwrap();
    }
    if let Some(b) = base {
        c.ref_prefix(b).unwrap();
    }
    let mut out = Vec::with_capacity(zstd::zstd_safe::compress_bound(data.len()));
    c.compress2(&mut out, data).unwrap();
    (out, ms(t))
}

/// [`squeeze`]'s bytes back: the time.
fn unsqueeze(base: Option<&[u8]>, z: &[u8], len: usize) -> f64 {
    let t = Instant::now();
    let mut d = DCtx::create();
    d.set_parameter(DParameter::WindowLogMax(25)).unwrap();
    if let Some(b) = base {
        d.ref_prefix(b).unwrap();
    }
    let mut out = Vec::with_capacity(len);
    d.decompress(&mut out, z).unwrap();
    assert_eq!(out.len(), len);
    ms(t)
}

/// What a ring of states would cost, at the save states' moments: per
/// frame, a state taken (the copy) and written as a state file's body
/// (the keys); its picture alone; the body compressed whole, and against
/// the body `d` frames later (a ring that keeps the newest whole and each
/// older one as its difference from the next); those read back; a body
/// read into a state against the running game's archive (its disc data
/// built again). Printed, not asserted, one moment a process:
/// `PINEY_REWIND_MOMENT=N cargo test -p piney-game a_ring_costs --
/// --ignored --nocapture`.
#[test]
#[ignore]
fn a_ring_costs() {
    let Some((iso, archive)) = st::disc() else { return };
    let still = |_: u64| Raw::default();
    let moments: [(&str, st::Make, u64, bool, &dyn Fn(u64) -> Raw); 7] = [
        ("town", &|iso, a| st::mode(iso, a, "world", false), 200, false, &st::walker),
        ("field", &|iso, a| st::mode(iso, a, "field:14", false), 300, false, &st::walker),
        ("event 3 in the field", &|iso, a| st::story(iso.to_path_buf(), a.clone(), 3), 300, true, &st::walker),
        ("dungeon", &|iso, a| st::story(iso.to_path_buf(), a.clone(), 4), 300, true, &st::walker),
        ("desktop", &|iso, a| st::story(iso.to_path_buf(), a.clone(), 10), 900, true, &st::menus),
        ("movie", &st::at_opening, 400, true, &still),
        ("cutscene", &|iso, a| st::story(iso.to_path_buf(), a.clone(), 11), 300, true, &still),
    ];
    let only = std::env::var("PINEY_REWIND_MOMENT").ok().and_then(|n| n.parse::<usize>().ok());
    const K: usize = 240;
    for (k, (name, make, n, sound, player)) in moments.into_iter().enumerate() {
        if only.is_some_and(|o| o != k) {
            continue;
        }
        let audio = sound.then(|| Audio::headless(&iso).unwrap());
        let mut run = Run::new(make(&iso, &archive), audio);
        let _ = run.play(0, n, player);
        let (mut step, mut take, mut write, mut restore) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        let (mut bodies, mut pictures) = (Vec::with_capacity(K), Vec::with_capacity(K));
        let mut pool = piney_data::keyed::Pool::default();
        for f in n..n + K as u64 {
            let t = Instant::now();
            let _ = run.frame(&player(f));
            step.push(ms(t));
            let t = Instant::now();
            let s = run.snapshot();
            take.push(ms(t));
            let t = Instant::now();
            let body = piney_data::keyed::write_pooled(&s, Volume::Inf, &mut pool, f).unwrap();
            write.push(ms(t));
            pictures.push(postcard::to_allocvec(&s.picture).unwrap());
            bodies.push(body);
            if f % 30 == 0 {
                let t = Instant::now();
                run.restore(s);
                restore.push(ms(t));
            }
        }
        let kib = |v: &[usize]| v.iter().sum::<usize>() as f64 / v.len().max(1) as f64 / 1024.0;
        let body = kib(&bodies.iter().map(Vec::len).collect::<Vec<_>>());
        let picture = kib(&pictures.iter().map(Vec::len).collect::<Vec<_>>());
        eprintln!("{name}: frame {n}, {}{}", run.mode.title(), if sound { ", with the sound" } else { "" });
        let (s, sm) = spread(&step);
        let (t, tm) = spread(&take);
        let (w, wm) = spread(&write);
        let (r, rm) = spread(&restore);
        eprintln!(
            "  a frame stepped {s:.2} ms (max {sm:.2}); a state taken {t:.2} ({tm:.2}), written {w:.2} ({wm:.2}), restored {r:.2} ({rm:.2})"
        );
        eprintln!("  a body {body:.0} KiB, its picture {picture:.0} KiB");
        for level in [1, 3] {
            let (mut size, mut c, mut d) = (Vec::new(), Vec::new(), Vec::new());
            for b in bodies.iter().step_by(20) {
                let (z, t) = squeeze(None, b, level);
                d.push(unsqueeze(None, &z, b.len()));
                size.push(z.len());
                c.push(t);
            }
            let p: Vec<usize> = pictures.iter().step_by(20).map(|p| squeeze(None, p, level).0.len()).collect();
            eprintln!(
                "  whole, level {level}: {:.0} KiB ({:.2} ms, read {:.2} ms); the picture alone {:.0} KiB",
                kib(&size),
                spread(&c).0,
                spread(&d).0,
                kib(&p)
            );
        }
        // What changes from one frame's body to the next, and other ways
        // of writing the difference.
        let (mut same_len, mut differ, mut chunks) = (0, Vec::new(), Vec::new());
        for at in 0..K - 1 {
            let (a, b) = (&bodies[at], &bodies[at + 1]);
            if a.len() == b.len() {
                same_len += 1;
                differ.push(a.iter().zip(b).filter(|(x, y)| x != y).count());
                chunks.push(a.chunks(4096).zip(b.chunks(4096)).filter(|(x, y)| x != y).count());
            }
        }
        eprintln!(
            "  next frame's body: the same length {same_len} of {}; {:.1} KiB of bytes differ, {:.1} of {} 4 KiB chunks",
            K - 1,
            differ.iter().sum::<usize>() as f64 / differ.len().max(1) as f64 / 1024.0,
            chunks.iter().sum::<usize>() as f64 / chunks.len().max(1) as f64,
            bodies[0].len().div_ceil(4096)
        );
        for d in [1usize, 4, 15] {
            let variants: [(&str, i32, Vec<CParameter>); 4] = [
                ("level 1, long matches", 1, vec![CParameter::EnableLongDistanceMatching(true)]),
                ("level 3, long matches", 3, vec![CParameter::EnableLongDistanceMatching(true)]),
                ("level 1, hash 2^20", 1, vec![CParameter::HashLog(20)]),
                ("level 1, hash 2^22 chain 2^22", 1, vec![CParameter::HashLog(22), CParameter::ChainLog(22)]),
            ];
            for (what, level, more) in &variants {
                let (mut size, mut c, mut r) = (Vec::new(), Vec::new(), Vec::new());
                for at in (0..K - d).step_by(7) {
                    let (old, new) = (&bodies[at], &bodies[at + d]);
                    let (z, t) = squeeze_with(Some(new), old, *level, more);
                    r.push(unsqueeze(Some(new), &z, old.len()));
                    size.push(z.len());
                    c.push(t);
                }
                let (cm, cx) = spread(&c);
                eprintln!(
                    "  every {d:>2} frames, {what}: {:.1} KiB ({cm:.2} ms, max {cx:.2}; read {:.2} ms)",
                    kib(&size),
                    spread(&r).0
                );
            }
            let (mut size, mut c) = (Vec::new(), Vec::new());
            for at in (0..K - d).step_by(7) {
                let (old, new) = (&bodies[at], &bodies[at + d]);
                if old.len() != new.len() {
                    continue;
                }
                let t = Instant::now();
                let x: Vec<u8> = old.iter().zip(new).map(|(a, b)| a ^ b).collect();
                let (z, _) = squeeze(None, &x, 1);
                c.push(ms(t));
                size.push(z.len());
            }
            eprintln!(
                "  every {d:>2} frames, xor then level 1 ({} of the same length): {:.1} KiB ({:.2} ms)",
                size.len(),
                kib(&size),
                spread(&c).0
            );
        }
        for d in [1usize, 2, 4, 8, 15, 30, 60] {
            for level in [1, 3] {
                let (mut size, mut c, mut r) = (Vec::new(), Vec::new(), Vec::new());
                for at in (0..K - d).step_by(7) {
                    let (old, new) = (&bodies[at], &bodies[at + d]);
                    let (z, t) = squeeze(Some(new), old, level);
                    r.push(unsqueeze(Some(new), &z, old.len()));
                    size.push(z.len());
                    c.push(t);
                }
                let pd: Vec<usize> = (0..K - d)
                    .step_by(7)
                    .map(|at| squeeze(Some(&pictures[at + d]), &pictures[at], level).0.len())
                    .collect();
                let (cm, cx) = spread(&c);
                eprintln!(
                    "  every {d:>2} frames, level {level}: a state {:.1} KiB against the next ({cm:.2} ms, max {cx:.2}; read {:.2} ms); its picture {:.1} KiB",
                    kib(&size),
                    spread(&r).0,
                    kib(&pd)
                );
            }
        }
        let against = || piney_data::keyed::Against {
            archive: archive.clone(),
            volume: Volume::Inf,
            disc: Some(iso.clone()),
            card: None,
        };
        let plain = piney_data::keyed::write(&run.snapshot(), Volume::Inf).unwrap();
        let t = Instant::now();
        let back: crate::states::Snapshot = piney_data::keyed::read(&plain, against()).unwrap();
        let built = ms(t);
        drop(back);
        let mut read = Vec::new();
        for b in bodies.iter().rev().step_by(40) {
            let t = Instant::now();
            let back: crate::states::Snapshot = piney_data::keyed::read_pooled(b, against(), &mut pool).unwrap();
            read.push(ms(t));
            drop(back);
        }
        let (r, rm) = spread(&read);
        eprintln!(
            "  a body read into a state: its disc data built again {built:.1} ms; from the pool ({} values) {r:.2} ms (max {rm:.2})",
            pool.len()
        );
    }
}
