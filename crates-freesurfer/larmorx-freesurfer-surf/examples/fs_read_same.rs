// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `MRISread`'s two ways on whole surface files (relay 82 of track D): all at once
//! (`readfast`) and over the surface's records as FreeSurfer's does (`SurfGlobals::read_by_records`).
//!
//!     fs_read_same [--rounds N] [--threads 1,4,8] [--mult M] <surface> ...
//!
//! For each surface and thread count: whether the two whole structures are equal (every field of
//! every record, every list, the messages), and the median seconds of each way over the rounds,
//! the two in turns. `--mult M` reads with `MRISreadOverAlloc(name, M)` instead of `MRISread`.
//! Ends with `ALL SAME`, or with exit status 1 when a surface differs or could not be read.

use std::time::Instant;

use larmorx_core::defects::UpstreamDefects;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::run::Environment;
use larmorx_freesurfer_surf::aaa::SurfGlobals;
use larmorx_freesurfer_surf::coords::Io;
use larmorx_freesurfer_surf::mris::Mris;
use larmorx_freesurfer_surf::readwrite;

/// One read: the surface, what it printed, the seconds.
fn once(
    name: &str,
    threads: usize,
    mult: Option<f64>,
    records: bool,
) -> (Option<Mris>, Vec<u8>, f64) {
    let mut g = Globals::new(UpstreamDefects::Reproduce);
    g.threads = threads;
    let mut sg = SurfGlobals {
        read_by_records: records,
        ..SurfGlobals::default()
    };
    let env = Environment::default();
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let mut io = Io {
        out: &mut out,
        err: &mut err,
        env: &env,
    };
    let t = Instant::now();
    let m = match mult {
        Some(x) => readwrite::read_over_alloc(&mut g, &mut sg, &mut io, None, name, x),
        None => readwrite::read(&mut g, &mut sg, &mut io, None, name, true),
    };
    let s = t.elapsed().as_secs_f64();
    let m = m.unwrap_or_else(|e| panic!("{name}: {e:?}"));
    out.extend_from_slice(&err);
    out.extend_from_slice(
        format!(
            "{} {} {} {} {:?}",
            g.errno, sg.max_vnum_seen, sg.mp_calls, sg.find_nbrs_calls, sg.find_nbrs_use
        )
        .as_bytes(),
    );
    (m, out, s)
}

fn median(mut t: Vec<f64>) -> f64 {
    t.sort_by(f64::total_cmp);
    t[t.len() / 2]
}

fn main() {
    let (mut rounds, mut threads, mut mult) = (1usize, vec![1usize, 4], None);
    let mut names = Vec::new();
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        let mut next = || args.next().expect("a value");
        match a.as_str() {
            "--rounds" => rounds = next().parse().expect("a number"),
            "--threads" => {
                threads = next()
                    .split(',')
                    .map(|x| x.parse().expect("a number"))
                    .collect();
            }
            "--mult" => mult = Some(next().parse().expect("a number")),
            _ => names.push(a),
        }
    }
    let mut bad = 0;
    for name in &names {
        for &t in &threads {
            let (mut fast, mut slow) = (Vec::new(), Vec::new());
            let mut same = true;
            for _ in 0..rounds {
                let (a, wa, s) = once(name, t, mult, false);
                fast.push(s);
                let (b, wb, s) = once(name, t, mult, true);
                slow.push(s);
                same &= a.is_some() && a == b && wa == wb;
            }
            bad += i32::from(!same);
            println!(
                "{} {name} threads {t}: {:.4} s, by records {:.4} s ({rounds} rounds)",
                if same { "SAME" } else { "DIFFERENT" },
                median(fast),
                median(slow)
            );
        }
    }
    if bad == 0 && !names.is_empty() {
        println!("ALL SAME");
    } else {
        std::process::exit(1);
    }
}
