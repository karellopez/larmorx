// SPDX-License-Identifier: Apache-2.0
//! `fs-io-candidate time <what> <n> <file>...`: the crate's own calls timed inside one process (no process
//! start, no text of the probe's): the best and the median of `n` runs in milliseconds, the megabytes of
//! voxels, and the notices the call gives by default.
//!
//! `header`: `MRIreadHeader`; `alone`: the same without what follows the data (`mri_read_header_alone`);
//! `volume`: `mri_read` with the voxels; `mgz`, `mgh`, `nii`, `nii.gz`: the volume
//! read once, then written `n` times under that extension beside the working folder (on `THREADS` threads, 1 by
//! default; `KEEP`: the last file stays); `label`: `LabelRead`,
//! `LabelWrite` and `LabelRemoveDuplicates` of a label file; `crop`: `MRIcropToFoV` and `MRIextractInto`; `same`: whether the volume read on 1 thread and
//! on 2, 3 and `THREADS` is the same (voxels, header, messages and notices) and, with `n` above 1, the files written from it;
//! `morph` (the files a GCA morph and a volume): the morph read, the volume taken onto the atlas (`mri_convert -at`), the
//! inverse made, the volume taken back (`-ait`), the density map, the morph written; `KEEP`: the volumes and the morph stay.

use std::process::ExitCode;
use std::time::Instant;

use larmorx_core::defects::UpstreamDefects;
use larmorx_fs_core::io::ftype;
use larmorx_fs_core::volume::VolOut;
use larmorx_fs_core::{Environment, Process};

pub fn run(args: &[String]) -> ExitCode {
    let [what, n, files @ ..] = args else {
        eprintln!("usage: fs-io-candidate time <what> <n> <file>...");
        return ExitCode::from(2);
    };
    let n = n.parse::<usize>().unwrap_or(5).max(1);
    let threads = std::env::var("THREADS")
        .ok()
        .and_then(|t| t.parse().ok())
        .unwrap_or(1);
    let mode = UpstreamDefects::from_env().unwrap_or_default();
    let process = || Process::silent(Environment::from_process(), mode);
    if what == "morph" {
        return morph(n, files, mode, threads);
    }
    for file in files {
        let mut p = process();
        if what == "label" {
            label(&mut p, n, file);
            continue;
        }
        if what == "same" {
            same(file, mode, threads, n > 1);
            continue;
        }
        let mut given = None;
        if !matches!(what.as_str(), "header" | "alone" | "volume") {
            given = p
                .mri_read(file.as_bytes(), ftype::UNKNOWN, true)
                .ok()
                .flatten();
        }
        if what == "crop" {
            crop(&mut p, n, file, given);
            continue;
        }
        let mut times = Vec::new();
        let mut size = 0;
        let mut ok = true;
        for _ in 0..n {
            p = process();
            let start = Instant::now();
            let m = match what.as_str() {
                "header" => {
                    p.set_io_threads(threads);
                    p.mri_read_header(file.as_bytes(), ftype::UNKNOWN)
                }
                "alone" => p.mri_read_header_alone(file.as_bytes(), ftype::UNKNOWN),
                "volume" => {
                    p.set_io_threads(threads);
                    p.mri_read(file.as_bytes(), ftype::UNKNOWN, true)
                }
                ext => {
                    let to = format!("time-{}.{ext}", std::process::id());
                    p.set_io_threads(threads);
                    let r = given.as_mut().map(|m| p.mri_write(m, to.as_bytes(), -1));
                    ok &= matches!(r, Some(Ok(0)));
                    times.push(start.elapsed().as_secs_f64() * 1e3);
                    size = std::fs::metadata(&to).map_or(0, |m| m.len());
                    if std::env::var_os("KEEP").is_none() {
                        let _ = std::fs::remove_file(&to);
                    }
                    continue;
                }
            };
            times.push(start.elapsed().as_secs_f64() * 1e3);
            match m {
                Ok(Some(m)) => size = m.voxels.as_ref().map_or(0, |v| v.len() as u64),
                _ => ok = false,
            }
        }
        times.sort_by(f64::total_cmp);
        println!(
            "{what} {:.3} ms (median {:.3}), {:.2} MB{}: {file}",
            times[0],
            times[times.len() / 2],
            size as f64 / 1e6,
            if ok { "" } else { ", FAILED" }
        );
        for n in p.take_notices().as_slice() {
            println!("  {}", n.line());
        }
    }
    ExitCode::SUCCESS
}

/// A morph's calls, each one's best time of `n`.
fn morph(n: usize, files: &[String], mode: UpstreamDefects, threads: usize) -> ExitCode {
    let [morph, volume] = files else {
        eprintln!("usage: fs-io-candidate time morph <n> <morph> <volume>");
        return ExitCode::from(2);
    };
    let mut p = Process::silent(Environment::from_process(), mode);
    p.set_io_threads(threads);
    let Ok(Some(mut src)) = p.mri_read(volume.as_bytes(), ftype::UNKNOWN, true) else {
        return ExitCode::from(1);
    };
    let keep = std::env::var_os("KEEP").is_some();
    let mut best = [f64::INFINITY; 6];
    for round in 0..n {
        let mut clock = Instant::now();
        let mut lap = |k: usize| {
            best[k] = best[k].min(clock.elapsed().as_secs_f64() * 1e3);
            clock = Instant::now();
        };
        let Ok(Some(mut t)) = p.transform_read(morph.as_bytes()) else {
            return ExitCode::from(1);
        };
        lap(0);
        let Ok(at) = p.transform_apply(&mut t, &mut src) else {
            return ExitCode::from(1);
        };
        lap(1);
        let like = p.transform_src_geometry(&t).ok().and_then(|g| {
            let mut m = p.mri_alloc_header(g.width, g.height, g.depth, 0, 1).ok()?;
            p.copy_vol_geom_to_mri(&mut m, &g);
            Some(m)
        });
        let _ = p.transform_invert(&mut t, like.as_ref());
        lap(2);
        let Ok(back) = p.transform_apply_inverse_type(&mut t, &mut src, None, 1) else {
            return ExitCode::from(1);
        };
        lap(3);
        let _ = p.transform_density_map(&mut t, &mut src);
        lap(4);
        let _ = p.transform_write(&mut t, b"time-morph.m3z");
        lap(5);
        if round > 0 || !keep {
            continue;
        }
        for (name, v) in [("at", at), ("ait", back)] {
            if let VolOut::New(mut m) = v {
                let _ = p.mri_write(&mut m, format!("time-{name}.mgz").as_bytes(), -1);
            }
        }
    }
    if !keep {
        let _ = std::fs::remove_file("time-morph.m3z");
    }
    let names = ["read", "onto the atlas", "inverse", "back", "density", "write"];
    for (name, t) in names.iter().zip(best) {
        println!("{name:<16} {t:9.1} ms");
    }
    for n in p.take_notices().as_slice() {
        println!("  {}", n.line());
    }
    ExitCode::SUCCESS
}

fn same(file: &str, mode: UpstreamDefects, threads: usize, write: bool) {
    let read = |name: &[u8], threads: usize| {
        let mut p = Process::silent(Environment::from_process(), mode);
        p.set_io_threads(threads);
        let mut m = p.mri_read(name, ftype::UNKNOWN, true);
        let voxels = m.as_mut().ok().and_then(|m| m.as_mut()?.voxels.take());
        let notices = p.take_notices();
        let text = format!("{m:?}, errno {}, {notices:?}", p.errno);
        (voxels, text, m)
    };
    let one = read(file.as_bytes(), 1);
    let mut words = String::new();
    for t in [2, 3, threads] {
        let many = read(file.as_bytes(), t);
        words += if many.0 == one.0 && many.1 == one.1 {
            "same "
        } else {
            "DIFFERENT "
        };
    }
    if let Ok(Some(mut m)) = one.2
        && write
    {
        m.voxels = one.0;
        for ext in ["mgz", "nii.gz", "mgh", "nii"] {
            let mut files = Vec::new();
            for t in [1, 2, 3, threads] {
                let to = format!("same-{}.{ext}", std::process::id());
                let mut p = Process::silent(Environment::from_process(), mode);
                p.set_io_threads(t);
                let r = p.mri_write(&mut m, to.as_bytes(), -1);
                files.push((r.ok(), std::fs::read(&to).ok()));
                if t == threads {
                    // read back
                    let back = read(to.as_bytes(), t);
                    words += if back.0 == m.voxels {
                        "back "
                    } else {
                        "NOT BACK "
                    };
                }
                let _ = std::fs::remove_file(&to);
            }
            words += if files.iter().all(|f| *f == files[0]) {
                "same "
            } else {
                "DIFFERENT "
            };
        }
    }
    println!("{words}: {file}");
}

/// `MRIcropToFoV` of the whole volume, then the box it gives taken out with a border of 2 (`MRIextractInto`).
fn crop(p: &mut Process, n: usize, file: &str, given: Option<larmorx_fs_core::mri::Mri>) {
    use larmorx_fs_core::volume::Dst;
    let Some(mut m) = given else {
        println!("crop FAILED: {file}");
        return;
    };
    let mut best = [f64::MAX; 2];
    for _ in 0..n {
        let start = Instant::now();
        let r = p.mri_crop_to_fov(&m, [200; 3], 0.5).expect("no end");
        best[0] = f64::min(best[0], start.elapsed().as_secs_f64() * 1e3);
        let start = Instant::now();
        let out = p.mri_extract_into(
            &mut m,
            Dst::New,
            [r.x, r.y, r.z],
            [r.dx, r.dy, r.dz],
            [0; 3],
        );
        best[1] = f64::min(best[1], start.elapsed().as_secs_f64() * 1e3);
        std::hint::black_box(&out);
    }
    println!(
        "crop {:.3} ms, extraction {:.3} ms: {file}",
        best[0], best[1]
    );
}

fn label(p: &mut Process, n: usize, file: &str) {
    let to = format!("time-{}.label", std::process::id());
    let mut best = [f64::MAX; 3];
    for _ in 0..n {
        let mut lap = Instant::now();
        let mut take = |k: usize| {
            best[k] = f64::min(best[k], lap.elapsed().as_secs_f64() * 1e3);
            lap = Instant::now();
        };
        let Ok(Some(mut a)) = p.label_read(None, file.as_bytes()) else {
            println!("label FAILED: {file}");
            return;
        };
        take(0);
        let _ = p.label_write(&a, to.as_bytes());
        take(1);
        p.label_remove_duplicates(&mut a);
        take(2);
    }
    let _ = std::fs::remove_file(&to);
    println!(
        "label read {:.3} ms, written {:.3} ms, duplicates {:.3} ms: {file}",
        best[0], best[1], best[2]
    );
}
