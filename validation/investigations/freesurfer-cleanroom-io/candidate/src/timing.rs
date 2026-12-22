// SPDX-License-Identifier: Apache-2.0
//! `fs-io-candidate time <what> <n> <file>...`: the crate's own calls timed inside one process (no process
//! start, no text of the probe's): the best and the median of `n` runs in milliseconds, the megabytes of
//! voxels, and the notices the call gives by default.
//!
//! `header`: `MRIreadHeader`; `alone`: the same without what follows the data (`mri_read_header_alone`);
//! `volume`: `mri_read` with the voxels; `mgz`, `mgh`, `nii`, `nii.gz`: the volume
//! read once, then written `n` times under that extension beside the working folder (on `THREADS` threads, 1 by
//! default; `KEEP`: the last file stays); `label`: `LabelRead`,
//! `LabelWrite` and `LabelRemoveDuplicates` of a label file.

use std::process::ExitCode;
use std::time::Instant;

use larmorx_core::defects::UpstreamDefects;
use larmorx_fs_core::io::ftype;
use larmorx_fs_core::{Environment, Process};

pub fn run(args: &[String]) -> ExitCode {
    let [what, n, files @ ..] = args else {
        eprintln!("usage: fs-io-candidate time <what> <n> <file>...");
        return ExitCode::from(2);
    };
    let n = n.parse::<usize>().unwrap_or(5).max(1);
    let mode = UpstreamDefects::from_env().unwrap_or_default();
    let process = || Process::silent(Environment::from_process(), mode);
    for file in files {
        let mut p = process();
        if what == "label" {
            label(&mut p, n, file);
            continue;
        }
        let mut given = None;
        if !matches!(what.as_str(), "header" | "alone" | "volume") {
            given = p.mri_read(file.as_bytes(), ftype::UNKNOWN, true).ok().flatten();
        }
        let mut times = Vec::new();
        let mut size = 0;
        let mut ok = true;
        for _ in 0..n {
            p = process();
            let start = Instant::now();
            let m = match what.as_str() {
                "header" => p.mri_read_header(file.as_bytes(), ftype::UNKNOWN),
                "alone" => p.mri_read_header_alone(file.as_bytes(), ftype::UNKNOWN),
                "volume" => p.mri_read(file.as_bytes(), ftype::UNKNOWN, true),
                ext => {
                    let to = format!("time-{}.{ext}", std::process::id());
                    let threads = std::env::var("THREADS").ok().and_then(|t| t.parse().ok());
                    p.set_io_threads(threads.unwrap_or(1));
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
