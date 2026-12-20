// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The metric properties' parts timed (relay 70 of track D): a surface read, its neighbourhood
//! set to 2 (as `mris_inflate`), then `rounds` computations of the metric properties, each part
//! (`MRISfreeDistsButNotOrig`, the copy's load, its computation, its unload, its release) timed
//! and summed; a digest of the surface after. A speed tool: the outputs' identity is the
//! replays'.
//!
//!     fs_mp_timing <surface> [threads] [rounds]

use std::time::Instant;

use larmorx_core::defects::UpstreamDefects;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::run::Environment;
use larmorx_freesurfer_surf::aaa::SurfGlobals;
use larmorx_freesurfer_surf::coords::Io;
use larmorx_freesurfer_surf::{dist, mp, nbhd, readwrite};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    assert!(
        (2..=4).contains(&args.len()),
        "usage: fs_mp_timing <surface> [threads] [rounds]"
    );
    let mut g = Globals::new(UpstreamDefects::Reproduce);
    g.threads = args.get(2).map_or(1, |t| t.parse().expect("threads"));
    let rounds: usize = args.get(3).map_or(60, |t| t.parse().expect("rounds"));
    let mut sg = SurfGlobals::default();
    let env = Environment::from_pairs(vec![("SURFER_SIDEDOOR".to_owned(), "1".to_owned())]);
    let (mut out, mut err) = (std::io::sink(), std::io::stderr());
    let mut io = Io {
        out: &mut out,
        err: &mut err,
        env: &env,
    };
    let mut s = readwrite::read(&mut g, &mut sg, &mut io, None, &args[1], true)
        .expect("read")
        .expect("a surface");
    nbhd::set_neighborhood_size_and_dist(&mut g, &mut sg, &mut io, &mut s, 2).expect("nbhd");
    mp::compute_metric_properties(&mut g, &mut sg, &mut io, &mut s).expect("mp");
    let names = ["free", "load", "compute", "unload", "release"];
    let mut acc = [0.0f64; 5];
    // KEEP=1: one copy for every round (as `compute_metric_properties` keeps it while
    // `SurfGlobals::mp_keep` is set)
    let keep = std::env::var_os("KEEP").is_some();
    // LEAN=1: the default computation's lean copy
    let lean = std::env::var_os("LEAN").is_some();
    let mut spare = mp::mp_ctr();
    let t_all = Instant::now();
    for _ in 0..rounds {
        let mut m = if keep {
            std::mem::take(&mut spare)
        } else {
            mp::mp_ctr()
        };
        let t = Instant::now();
        dist::free_dists_but_not_orig(&mut s);
        acc[0] += t.elapsed().as_secs_f64();
        let t = Instant::now();
        mp::mp_load_with(&mut m, &mut s, false, None, g.threads, lean);
        acc[1] += t.elapsed().as_secs_f64();
        let t = Instant::now();
        mp::compute_metric_properties_mp(&mut g, &sg, &mut io, &mut m, &mut s).expect("mp");
        acc[2] += t.elapsed().as_secs_f64();
        let t = Instant::now();
        mp::mp_unload(&mut g, &mut sg, &mut io, &mut s, &mut m, false).expect("unload");
        acc[3] += t.elapsed().as_secs_f64();
        let t = Instant::now();
        if keep {
            spare = m;
        } else {
            mp::mp_dtr(&mut m);
            drop(m);
        }
        acc[4] += t.elapsed().as_secs_f64();
    }
    for (n, a) in names.iter().zip(acc) {
        println!("part {n:<8} {a:.6} s");
    }
    println!(
        "mp rounds {rounds} total {:.6} s",
        t_all.elapsed().as_secs_f64()
    );
    // a digest of what the metric properties leave in the surface
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    let mut fnv = |b: &[u8]| {
        for &x in b {
            h ^= u64::from(x);
            h = h.wrapping_mul(0x0000_0100_0000_01b3);
        }
    };
    for vno in 0..usize::try_from(s.nvertices).unwrap_or(0) {
        let v = s.vertex(vno);
        for x in [v.x, v.y, v.z, v.nx, v.ny, v.nz, v.area, v.origarea] {
            fnv(&x.to_bits().to_le_bytes());
        }
        for &x in v.dist.as_deref().unwrap_or(&[]) {
            fnv(&x.to_bits().to_le_bytes());
        }
    }
    for fno in 0..usize::try_from(s.nfaces).unwrap_or(0) {
        let f = s.face(fno);
        fnv(&f.area.to_bits().to_le_bytes());
        for a in f.angle.iter().chain(f.orig_angle.iter()) {
            fnv(&a.to_bits().to_le_bytes());
        }
    }
    for x in [s.total_area, s.neg_area, s.neg_orig_area] {
        fnv(&x.to_bits().to_le_bytes());
    }
    for x in [s.avg_vertex_dist, s.std_vertex_dist, s.avg_vertex_area] {
        fnv(&x.to_bits().to_le_bytes());
    }
    println!("digest mp {h:016x}");
}
