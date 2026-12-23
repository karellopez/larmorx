// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The compact forms of an integration's steps (`trial`, `averages`) against the functions they
//! stand for, bit for bit, on an icosahedron divided four or five times with moved vertices: the
//! averaging of the gradients for several counts of passes and threads; whole integrations with
//! folded triangles, once as `mris_register` runs them and once with `FREESURFER_logSSE` in the
//! environment, with which every step goes through the surface itself.

use std::collections::HashMap;
use std::path::Path;

use larmorx_core::defects::UpstreamDefects;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::run::Environment;
use larmorx_freesurfer_deform::averages::{Averager, Lane};
use larmorx_freesurfer_deform::integrate::integration_epoch;
use larmorx_freesurfer_deform::parms::IntegrationParms;
use larmorx_freesurfer_deform::timestep::remove_overlap_with_smoothing;
use larmorx_freesurfer_deform::{overlap, trial};
use larmorx_freesurfer_surf::aaa::{MrisStatus, SurfGlobals};
use larmorx_freesurfer_surf::coords::Io;
use larmorx_freesurfer_surf::mris::Mris;
use larmorx_freesurfer_surf::mrisp_make::{Map, mrisp_alloc, set_frame_val, to_parameterization};
use larmorx_freesurfer_surf::{metric, mp, nbhd, project, props7, readwrite, vpos};

/// Values of -1 to 1 in steps of 1/64.
struct Lcg(u64);

impl Lcg {
    fn next(&mut self) -> f64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        ((self.0 >> 33) % 129) as f64 / 64.0 - 1.0
    }
}

fn icosahedron(times: usize) -> (Vec<[f64; 3]>, Vec<[i32; 3]>) {
    let unit = |p: [f64; 3]| {
        let n = (p[0] * p[0] + p[1] * p[1] + p[2] * p[2]).sqrt();
        p.map(|c| c / n)
    };
    let g = (1.0 + 5.0f64.sqrt()) / 2.0;
    let mut v = Vec::new();
    for (a, b) in [(-1.0, g), (1.0, g), (-1.0, -g), (1.0, -g)] {
        v.push(unit([a, b, 0.0]));
    }
    for (a, b) in [(-1.0, g), (1.0, g), (-1.0, -g), (1.0, -g)] {
        v.push(unit([0.0, a, b]));
    }
    for (a, b) in [(g, -1.0), (g, 1.0), (-g, -1.0), (-g, 1.0)] {
        v.push(unit([a, 0.0, b]));
    }
    #[rustfmt::skip]
    let mut f: Vec<[i32; 3]> = vec![
        [0, 11, 5], [0, 5, 1], [0, 1, 7], [0, 7, 10], [0, 10, 11], [1, 5, 9], [5, 11, 4],
        [11, 10, 2], [10, 7, 6], [7, 1, 8], [3, 9, 4], [3, 4, 2], [3, 2, 6], [3, 6, 8], [3, 8, 9],
        [4, 9, 5], [2, 4, 11], [6, 2, 10], [8, 6, 7], [9, 8, 1],
    ];
    for _ in 0..times {
        let mut mid: HashMap<(i32, i32), i32> = HashMap::new();
        let mut half = |a: i32, b: i32| {
            *mid.entry((a.min(b), a.max(b))).or_insert_with(|| {
                let (p, q) = (v[a as usize], v[b as usize]);
                v.push(unit([p[0] + q[0], p[1] + q[1], p[2] + q[2]]));
                v.len() as i32 - 1
            })
        };
        f = f
            .iter()
            .flat_map(|&[a, b, c]| {
                let (ab, bc, ca) = (half(a, b), half(b, c), half(c, a));
                [[a, ab, ca], [b, bc, ab], [c, ca, bc], [ab, bc, ca]]
            })
            .collect();
    }
    (v, f)
}

fn write_surface(path: &Path, p: &[[f32; 3]], f: &[[i32; 3]]) {
    let mut b = vec![0xff, 0xff, 0xfe];
    b.extend_from_slice(b"created by steps on Tue Dec 22 10:00:00 2026\n\n");
    b.extend_from_slice(&(p.len() as i32).to_be_bytes());
    b.extend_from_slice(&(f.len() as i32).to_be_bytes());
    b.extend(p.iter().flatten().flat_map(|x| x.to_be_bytes()));
    b.extend(f.iter().flatten().flat_map(|x| x.to_be_bytes()));
    std::fs::write(path, b).expect("a surface");
}

/// A sphere (its vertices moved by up to `noise` edges: some triangles turned over; with `cap` the
/// part above that height mirrored, all its triangles turned over) and the surface its distances
/// and areas are measured on, in `dir`.
fn write_subject(dir: &Path, times: usize, noise: f64, cap: f64) {
    let (v, f) = icosahedron(times);
    let mut rng = Lcg(99);
    let edge = 1.2 / f64::from(1 << times);
    let sphere: Vec<[f32; 3]> = v
        .iter()
        .map(|&[x, y, z]| if z > cap { [y, x, z] } else { [x, y, z] })
        .map(|p| p.map(|c| (100.0 * (c + noise * edge * rng.next())) as f32))
        .collect();
    let white: Vec<[f32; 3]> = v
        .iter()
        .map(|&[x, y, z]| {
            let s = 1.0 + 0.3 * (3.0 * x * y - y * z) + 0.1 * (2.0 * z * z - 1.0) * x;
            [30.0 * s * x, 60.0 * s * y, 40.0 * s * z].map(|c| c as f32)
        })
        .collect();
    write_surface(&dir.join("lh.sphere"), &sphere, &f);
    write_surface(&dir.join("lh.smoothwm"), &white, &f);
}

/// The surface as `mris_register` has it before a round.
fn load(g: &mut Globals, sg: &mut SurfGlobals, io: &mut Io, dir: &Path) -> Mris {
    let mut mris = readwrite::read(g, sg, io, Some(dir), "lh.sphere", true)
        .ok()
        .flatten()
        .expect("a sphere");
    let m = &mut mris;
    let mut ok = || -> Result<(), larmorx_freesurfer_core::log::Fatal> {
        nbhd::reset_neighborhood_size(g, io, m, 1)?;
        project::project_onto_sphere_src_dst(g, io, m, true, 100.0)?;
        m.status = MrisStatus::PARAMETERIZED_SPHERE;
        mp::compute_metric_properties(g, sg, io, m)?;
        vpos::read_original_properties(g, sg, io, Some(dir), m, Some("smoothwm"))?;
        metric::compute_original_vertex_distances(g, io, m)?;
        Ok(())
    };
    assert!(ok().is_ok(), "the surface's preparation");
    mris
}

fn curvature(k: usize) -> f32 {
    ((k * 7919) % 257) as f32 / 128.0 - 1.0
}

/// The averaged gradients: the averager's and the library's.
#[test]
fn averages_give_the_library_s_bits() {
    let dir = tempfile::tempdir().expect("a folder");
    write_subject(dir.path(), 5, 0.1, 2.0);
    for (threads, ripped) in [(1usize, false), (3, false), (4, true), (1, true)] {
        let mut g = Globals::new(UpstreamDefects::Reproduce);
        g.threads = threads;
        let env = Environment::default();
        let (mut out, mut err) = (std::io::sink(), std::io::sink());
        let mut io = Io {
            out: &mut out,
            err: &mut err,
            env: &env,
        };
        let mut sg = SurfGlobals::default();
        let mut mris = load(&mut g, &mut sg, &mut io, dir.path());
        let n = mris.nvertices as usize;
        for v in 0..n {
            let x = mris.vertex_mut(v);
            (x.dx, x.dy, x.dz) = (curvature(v), curvature(v + 5), curvature(3 * v + 1));
            // (a cap ripped: some vertices have fewer neighbours)
            x.ripflag = i8::from(ripped && x.z > 80.0);
        }
        let a = Averager::of(&mris).expect("a numbering");
        for num in [0, 1, 2, 3, 4, 5, 16, 17, 40, 151] {
            let mut grad: Vec<Lane> = (0..n)
                .map(|v| mris.vertex(v))
                .map(|v| Lane([v.dx, v.dy, v.dz, 0.0]))
                .collect();
            assert!(a.average(&g, &mut sg, &io, &mut grad, num));
            props7::average_gradients(&mut g, &mut sg, &mut io, &mut mris, num);
            for (v, d) in grad.iter().enumerate() {
                let x = mris.vertex(v);
                assert_eq!(
                    [x.dx, x.dy, x.dz].map(f32::to_bits),
                    [d.0[0], d.0[1], d.0[2]].map(f32::to_bits),
                    "vertex {v}, {num} passes, {threads} threads"
                );
            }
        }
    }
}

/// An integration's result: every vertex's position and normal, the last error.
fn integrated(dir: &Path, threads: usize, log: bool, noise_step: usize) -> (Vec<[u32; 6]>, u64) {
    let mut g = Globals::new(UpstreamDefects::Reproduce);
    g.threads = threads;
    let env = if log {
        Environment::from_pairs([("FREESURFER_logSSE", "1")])
    } else {
        Environment::default()
    };
    let (mut out, mut err) = (std::io::sink(), std::io::sink());
    let mut io = Io {
        out: &mut out,
        err: &mut err,
        env: &env,
    };
    let io = &mut io;
    let mut sg = SurfGlobals::default();
    let mut mris = load(&mut g, &mut sg, io, dir);
    let n = mris.nvertices as usize;
    let mut work = || -> Result<f64, larmorx_freesurfer_core::log::Fatal> {
        let g = &mut g;
        // the template: a map of other curvatures, its variance 0.25
        for v in 0..n {
            mris.vertex_mut(v).curv = curvature(v / 3 + 11);
        }
        let mut map = mrisp_alloc(g, io, 0.25, 2)?;
        to_parameterization(g, io, &mut mris, &mut map, 0)?;
        set_frame_val(g, io, &mut map, 1, 0.25)?;
        for v in 0..n {
            mris.vertex_mut(v).curv = curvature(v);
        }
        let mut p = IntegrationParms {
            mrisp_template: Some(Map(map)),
            tol: 0.5,
            l_corr: 1.0,
            l_dist: 5.0,
            l_parea: 0.2,
            l_nlarea: 1.0,
            l_area: if noise_step == 1 { 0.3 } else { 0.0 },
            l_spring: if noise_step == 1 { 0.5 } else { 0.0 },
            projection: 3,
            niterations: 3,
            dt: 0.9,
            base_name: "steps".to_owned(),
            ..IntegrationParms::default()
        };
        // the compact form serves this surface, or the comparison would show nothing
        trial::begin(g, &mut sg, io, &mut mris, &mut p)?;
        let served = trial::gradient(g, &mut sg, io, &mut mris, &mut p, 0)?;
        assert_eq!(served, !log, "the compact steps");
        trial::end(g, &mut sg, io, &mut mris, &mut p)?;
        integration_epoch(g, &mut sg, io, Some(dir), &mut mris, &mut p, 16)?;
        assert!(p.start_t > 3, "{} steps", p.start_t);
        Ok(p.ending_sse)
    };
    let Ok(sse) = work() else {
        panic!("the integration ended the program")
    };
    let v = (0..n)
        .map(|v| mris.vertex(v))
        .map(|v| [v.x, v.y, v.z, v.nx, v.ny, v.nz].map(f32::to_bits))
        .collect();
    (v, sse.to_bits())
}

/// Whole rounds of an integration, compact and through the surface, with and without folded
/// triangles; at several thread counts in release builds.
#[test]
fn integrations_give_the_surface_s_bits() {
    for (k, noise) in [0.05, 0.6].into_iter().enumerate() {
        let dir = tempfile::tempdir().expect("a folder");
        let times = if cfg!(debug_assertions) { 3 } else { 5 };
        write_subject(dir.path(), times, noise, 2.0);
        let slow = integrated(dir.path(), 1, true, k);
        assert!(
            integrated(dir.path(), 1, false, k) == slow,
            "one thread, noise {noise}"
        );
        if !cfg!(debug_assertions) {
            assert!(
                integrated(dir.path(), 4, false, k) == slow,
                "four threads, noise {noise}"
            );
        }
    }
}

/// The negative faces smoothed away on the few vertices that move and on the whole surface (with
/// a diagnostic vertex every step goes through it): the messages but the vertex's own, the
/// positions, the normals and the gradients.
#[test]
fn overlap_removal_gives_the_surface_s_bits() {
    let dir = tempfile::tempdir().expect("a folder");
    write_subject(dir.path(), 4, 0.5, 0.5);
    let run = |diag: bool| {
        let mut g = Globals::new(UpstreamDefects::Reproduce);
        g.threads = 1;
        let env = Environment::default();
        let (mut out, mut err) = (Vec::new(), std::io::sink());
        let mut io = Io {
            out: &mut out,
            err: &mut err,
            env: &env,
        };
        let mut sg = SurfGlobals::default();
        let mut mris = load(&mut g, &mut sg, &mut io, dir.path());
        assert!(overlap::Patch::of(&g, &sg, &io, &mris).is_some_and(|p| p.count() > 20));
        if diag {
            g.gdiag_no = 5;
        }
        let mut p = IntegrationParms {
            niterations: 200,
            projection: 3,
            ..IntegrationParms::default()
        };
        let r = remove_overlap_with_smoothing(
            &mut g,
            &mut sg,
            &mut io,
            Some(dir.path()),
            &mut mris,
            &mut p,
        );
        assert!(r.is_ok(), "the removal");
        let v: Vec<[u32; 9]> = (0..mris.nvertices as usize)
            .map(|v| mris.vertex(v))
            .map(|v| [v.x, v.y, v.z, v.nx, v.ny, v.nz, v.dx, v.dy, v.dz].map(f32::to_bits))
            .collect();
        let text: Vec<String> = String::from_utf8_lossy(&out)
            .lines()
            .filter(|l| l.contains("negative triangles") || l.contains("nbhd"))
            .map(|l| l.split("VmPeak").next().unwrap_or("").to_owned())
            .collect();
        (v, text, p.t)
    };
    let (quick, slow) = (run(false), run(true));
    assert!(slow.2 > 40, "{} steps", slow.2);
    assert_eq!(quick.1, slow.1);
    assert!(quick == slow);
}
