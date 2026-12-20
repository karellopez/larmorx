// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The inflation's stage timing (relay 69 of track D): `mris_inflate`'s default call on a surface,
//! each call of the momentum loop timed and summed per stage, as `read_bench <surface> 1 inflate`
//! (validation/probes/fs-speed/read_bench.cpp) times FreeSurfer's, with the same FNV-1a digest
//! after. A speed tool: the outputs' identity is the replays'.
//!
//!     fs_inflate_timing <surface> [threads]

use std::time::Instant;

use larmorx_core::defects::UpstreamDefects;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::run::Environment;
use larmorx_freesurfer_deform::dxyz;
use larmorx_freesurfer_deform::parms::{INTEGRATE_MOMENTUM, IntegrationParms};
use larmorx_freesurfer_deform::sse::compute_sse;
use larmorx_freesurfer_deform::timestep::momentum_time_step;
use larmorx_freesurfer_surf::aaa::SurfGlobals;
use larmorx_freesurfer_surf::coords::{self, Io};
use larmorx_freesurfer_surf::mris::Mris;
use larmorx_freesurfer_surf::views::WHITE_VERTICES;
use larmorx_freesurfer_surf::{
    metric, mp, mp_slow, nbhd, positions, props2, props4, props7, readwrite, valmarks,
};

fn fnv(h: &mut u64, b: &[u8]) {
    for &x in b {
        *h ^= u64::from(x);
        *h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
}

/// read_bench.cpp's digest.
fn digest(m: &Mris) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for vno in 0..usize::try_from(m.nvertices).unwrap_or(0) {
        let v = m.vertex(vno);
        for x in [v.x, v.y, v.z, v.nx, v.ny, v.nz, v.area, v.origarea] {
            fnv(&mut h, &x.to_bits().to_le_bytes());
        }
        let t = m.topology(vno);
        for x in [t.vnum, t.v2num, t.v3num, t.vtotal] {
            fnv(&mut h, &x.to_le_bytes());
        }
        let vtotal = usize::try_from(t.vtotal).unwrap_or(0);
        for &x in t.v.as_deref().unwrap_or(&[]).iter().take(vtotal) {
            fnv(&mut h, &x.to_le_bytes());
        }
        for &x in v.dist.as_deref().unwrap_or(&[]).iter().take(vtotal) {
            fnv(&mut h, &x.to_bits().to_le_bytes());
        }
    }
    fnv(&mut h, &m.total_area.to_bits().to_le_bytes());
    h
}

/// The gradient, the step and the curvature too (read_bench.cpp's `digest_grad`).
fn digest_grad(m: &Mris) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for vno in 0..usize::try_from(m.nvertices).unwrap_or(0) {
        let v = m.vertex(vno);
        for x in [v.x, v.y, v.z, v.dx, v.dy, v.dz, v.odx, v.ody, v.odz, v.curv] {
            fnv(&mut h, &x.to_bits().to_le_bytes());
        }
    }
    h
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    assert!(
        (2..=3).contains(&args.len()),
        "usage: fs_inflate_timing <surface> [threads]"
    );
    let mut g = Globals::new(UpstreamDefects::Reproduce);
    g.threads = args.get(2).map_or(1, |t| t.parse().expect("threads"));
    let mut sg = SurfGlobals::default();
    let env = Environment::from_pairs(vec![("SURFER_SIDEDOOR".to_owned(), "1".to_owned())]);
    let (mut out, mut err) = (std::io::sink(), std::io::stderr());
    let mut io = Io {
        out: &mut out,
        err: &mut err,
        env: &env,
    };
    let t0 = Instant::now();
    let mut s = readwrite::read(&mut g, &mut sg, &mut io, None, &args[1], true)
        .expect("read")
        .expect("a surface");
    println!("MRISread {:.6} s", t0.elapsed().as_secs_f64());
    let mut p = IntegrationParms {
        desired_rms_height: 0.015,
        tol: 1e-4,
        dt: 0.9,
        base_dt: 0.9,
        n_averages: 16,
        l_dist: 0.1,
        l_spring_norm: 1.0,
        niterations: 10,
        integration_type: INTEGRATE_MOMENTUM,
        momentum: 0.9,
        dt_increase: 1.0,
        dt_decrease: 1.0,
        error_ratio: 50.0,
        ..IntegrationParms::default()
    };
    let xsize = s.vg.xsize;
    if xsize < 0.8 && xsize > 0.0 {
        let q = larmorx_freesurfer_core::sse::div(p.niterations as f32, xsize);
        p.niterations = larmorx_freesurfer_core::utils::nint(&mut g, f64::from(q));
    }
    let names = [
        "prep",
        "tear",
        "clear",
        "dist",
        "avg",
        "springs",
        "normspring",
        "step",
        "track",
        "mp",
        "sse",
        "rms",
        "start",
    ];
    let mut acc = [0.0f64; 13];
    let mut lap = |k: usize, t: Instant| acc[k] += t.elapsed().as_secs_f64();
    let t = Instant::now();
    nbhd::set_neighborhood_size_and_dist(&mut g, &mut sg, &mut io, &mut s, 2).expect("nbhd");
    positions::save_vertex_positions(&mut g, &mut io, &mut s, WHITE_VERTICES).expect("save");
    mp_slow::compute_normals(&mut g, &sg, &mut io, &mut s);
    positions::save_normals(&mut g, &mut io, &mut s, WHITE_VERTICES).expect("normals");
    metric::store_metric_properties(&mut s);
    metric::average_vertex_positions(&mut g, &mut io, &mut s, 0).expect("avg");
    mp::scale_brain_area(&mut g, &mut sg, &mut io, &mut s).expect("scale");
    lap(0, t);
    let t = Instant::now();
    sg.mp_retain();
    mp::compute_metric_properties(&mut g, &mut sg, &mut io, &mut s).expect("mp");
    coords::set_original_xyz_from_xyz(&mut s);
    metric::compute_original_vertex_distances(&mut g, &mut io, &mut s).expect("orig");
    compute_sse(&mut g, &sg, &mut io, &mut s, &mut p).expect("sse");
    let mut rms = props2::rms_tp_height(&mut g, &mut io, &mut s);
    metric::clear_curvature(&mut s);
    lap(12, t);
    let l_dist0 = f64::from(p.l_dist);
    let mut steps = 0;
    // INFLATE_TRACE=k: the digests after every call of the first k steps (read_bench's trace)
    let trace: i32 = std::env::var("INFLATE_TRACE")
        .ok()
        .and_then(|t| t.parse().ok())
        .unwrap_or(0);
    let tr = |steps: i32, what: &str, s: &Mris| {
        if steps < trace {
            println!(
                "trace {steps} {what} {:016x} {:016x}",
                digest(s),
                digest_grad(s)
            );
        }
    };
    tr(steps, "start", &s);
    let mut na = p.n_averages;
    while na >= 0 {
        p.l_dist = (l_dist0 * f64::from(na).sqrt()) as f32;
        let mut n = p.start_t;
        while n < p.start_t + p.niterations {
            let t = Instant::now();
            dxyz::tear_stressed_regions(&mut g, &mut sg, &mut io, &mut s, &mut p).expect("tear");
            lap(1, t);
            tr(steps, "tear", &s);
            let t = Instant::now();
            valmarks::clear_gradient(&mut s);
            lap(2, t);
            tr(steps, "clear", &s);
            let t = Instant::now();
            dxyz::distance_term(&mut g, &mut sg, &mut io, None, &mut s, &mut p).expect("dist");
            lap(3, t);
            tr(steps, "dist", &s);
            let t = Instant::now();
            props7::average_gradients(&mut g, &mut sg, &mut io, &mut s, na);
            lap(4, t);
            tr(steps, "avg", &s);
            let t = Instant::now();
            dxyz::normal_spring_term(&mut s, f64::from(p.l_nspring));
            dxyz::tangential_spring_term(&mut s, f64::from(p.l_tspring));
            dxyz::spring_term(&g, io.out, &mut s, f64::from(p.l_spring));
            lap(5, t);
            tr(steps, "springs", &s);
            let t = Instant::now();
            dxyz::normalized_spring_term(&g, io.out, &mut s, f64::from(p.l_spring_norm));
            lap(6, t);
            tr(steps, "normspring", &s);
            let t = Instant::now();
            momentum_time_step(
                &mut g,
                &mut sg,
                &mut io,
                &mut s,
                p.momentum as f32,
                p.dt as f32,
                p.tol as f32,
                0.0,
            )
            .expect("step");
            lap(7, t);
            tr(steps, "step", &s);
            let t = Instant::now();
            props4::track_total_distance(&mut s, true);
            lap(8, t);
            tr(steps, "track", &s);
            let t = Instant::now();
            mp::compute_metric_properties(&mut g, &mut sg, &mut io, &mut s).expect("mp");
            lap(9, t);
            tr(steps, "mp", &s);
            let t = Instant::now();
            compute_sse(&mut g, &sg, &mut io, &mut s, &mut p).expect("sse");
            lap(10, t);
            tr(steps, "sse", &s);
            let t = Instant::now();
            rms = props2::rms_tp_height(&mut g, &mut io, &mut s);
            lap(11, t);
            tr(steps, "rms", &s);
            steps += 1;
            if rms < p.desired_rms_height {
                break;
            }
            n += 1;
        }
        p.start_t = n;
        if na == 0 || rms < p.desired_rms_height {
            break;
        }
        na /= 2;
    }
    let mut total = 0.0;
    for (k, name) in names.iter().enumerate() {
        println!("stage {name:<10} {:.6} s", acc[k]);
        total += acc[k];
    }
    println!("inflate steps {steps} rms {rms:.6} total {total:.6} s");
    println!("digest inflate {:016x}", digest(&s));
}
