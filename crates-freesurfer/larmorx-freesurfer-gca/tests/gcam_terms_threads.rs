// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The smoothness energy and the smoothness and Jacobian gradient terms computed in chunks of
//! columns on the run's threads (track A's relay 65, speed only): on a morph wider than three
//! chunks, with nodes on the faces, folded nodes and position-invalid ones, every bit is that of
//! one thread for 2 to 8 threads, and the smoothness values are those of FreeSurfer's loops over
//! clamped neighbours written out plainly here.

use larmorx_core::defects::UpstreamDefects;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::run::Environment;
use larmorx_freesurfer_gca::gcam::{
    GCAM_POSITION_INVALID, Gcam, GcamNode, gcam_alloc, gcam_compute_metric_properties,
};
use larmorx_freesurfer_gca::gcam_energy::gcam_smoothness_energy;
use larmorx_freesurfer_gca::gcam_terms::{gcam_jacobian_term, gcam_smoothness_term};

/// A seeded generator of plain arithmetic (no transcendental functions).
struct Lcg(u64);

impl Lcg {
    fn next(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        self.0 >> 33
    }
    /// A number in [-0.5, 0.5) in steps of 1/1024.
    fn small(&mut self) -> f64 {
        (self.next() % 1024) as f64 / 1024.0 - 0.5
    }
}

/// A morph of 37 x 6 x 5 nodes (spacing 2, three chunks of columns and a part): each node near its
/// grid point, some folded, some position-invalid, each with a gradient already.
fn morph(g: &mut Globals) -> Gcam {
    let mut gc = gcam_alloc(g, &mut Vec::new(), 37, 6, 5).unwrap();
    gc.spacing = 2;
    gc.det = 1.0;
    gc.exp_k = 20.0;
    let mut r = Lcg(0x0007_e2a5);
    let (w, h, d) = (gc.width, gc.height, gc.depth);
    for x in 0..w {
        for y in 0..h {
            for z in 0..d {
                let fold = r.next().is_multiple_of(13);
                let invalid = r.next().is_multiple_of(11);
                let n = gc.node_mut(x, y, z);
                n.origx = f64::from(2 * x);
                n.origy = f64::from(2 * y);
                n.origz = f64::from(2 * z);
                n.x = n.origx + r.small() * if fold { 5.0 } else { 0.7 };
                n.y = n.origy + r.small() * 0.7;
                n.z = n.origz + r.small() * 0.7;
                n.dx = r.small() as f32;
                n.dy = r.small() as f32;
                n.dz = r.small() as f32;
                if invalid {
                    *n = GcamNode {
                        invalid: GCAM_POSITION_INVALID,
                        dx: 0.25,
                        ..GcamNode::default()
                    };
                }
            }
        }
    }
    gc
}

fn prepared(threads: usize) -> (Globals, Gcam) {
    let mut g = Globals::new(UpstreamDefects::Fix);
    g.threads = threads;
    let env = Environment::default();
    let mut gc = morph(&mut g);
    let (mut out, mut err) = (Vec::new(), Vec::new());
    gcam_compute_metric_properties(&mut g, &mut out, &mut err, &env, &mut gc).unwrap();
    for n in &mut gc.nodes {
        n.orig_area1 = 8.0;
        n.orig_area2 = 8.0;
        n.orig_area = 8.0;
    }
    (g, gc)
}

fn grads(gc: &Gcam) -> Vec<[u32; 3]> {
    gc.nodes
        .iter()
        .map(|n| [n.dx.to_bits(), n.dy.to_bits(), n.dz.to_bits()])
        .collect()
}

/// FreeSurfer's smoothness loops over clamped neighbours, plainly: the energy (each node's mean
/// squared difference of `float` displacements over its valid block nodes, itself included) and
/// the term (the mean difference of `double` displacements over its 26 neighbours, times the
/// weight, added to the gradient).
fn plain(gc: &Gcam, l: f64) -> (f64, Vec<[u32; 3]>) {
    let (w, h, d) = (gc.width, gc.height, gc.depth);
    let at =
        |x: i32, y: i32, z: i32| gc.node(x.clamp(0, w - 1), y.clamp(0, h - 1), z.clamp(0, d - 1));
    let disp = |n: &GcamNode| [n.x - n.origx, n.y - n.origy, n.z - n.origz];
    let mut sse = 0.0f64;
    let mut grads = Vec::new();
    for x in 0..w {
        for y in 0..h {
            for z in 0..d {
                let n = gc.node(x, y, z);
                if n.invalid == GCAM_POSITION_INVALID {
                    grads.push([n.dx.to_bits(), n.dy.to_bits(), n.dz.to_bits()]);
                    continue;
                }
                let v = disp(n);
                let vf = v.map(|c| c as f32);
                let (mut num, mut node_sse) = (-1i32, 0.0f64);
                let (mut t, mut nt) = ([0.0f64; 3], 0i32);
                for xk in -1..=1 {
                    for yk in -1..=1 {
                        for zk in -1..=1 {
                            let nb = at(x + xk, y + yk, z + zk);
                            if nb.invalid == GCAM_POSITION_INVALID {
                                continue;
                            }
                            let vn = disp(nb);
                            let vnf = vn.map(|c| c as f32);
                            let e: f64 = (0..3)
                                .map(|k| {
                                    let dk = f64::from(vnf[k] - vf[k]);
                                    dk * dk
                                })
                                .sum();
                            num += 1;
                            node_sse += e;
                            if (xk, yk, zk) != (0, 0, 0) {
                                for (tk, (a, b)) in t.iter_mut().zip(vn.iter().zip(v.iter())) {
                                    *tk += a - b;
                                }
                                nt += 1;
                            }
                        }
                    }
                }
                if num > 0 {
                    sse += node_sse / f64::from(num);
                }
                if nt != 0 {
                    t = t.map(|c| c * l / f64::from(nt));
                }
                grads.push([
                    ((f64::from(n.dx) + t[0]) as f32).to_bits(),
                    ((f64::from(n.dy) + t[1]) as f32).to_bits(),
                    ((f64::from(n.dz) + t[2]) as f32).to_bits(),
                ]);
            }
        }
    }
    (sse, grads)
}

#[test]
fn smoothness_and_jacobian_in_chunks_are_one_threads_and_freesurfers() {
    let (mut g1, base) = prepared(1);
    let (want_e, want_g) = plain(&base, 2.0);
    let e1 = gcam_smoothness_energy(&mut g1, &mut Vec::new(), &mut Vec::new(), &base);
    assert_eq!(
        e1.to_bits(),
        want_e.to_bits(),
        "the energy against the plain loops"
    );
    let mut s1 = base_clone(&base);
    gcam_smoothness_term(&g1, &mut Vec::new(), &mut s1, 2.0);
    assert_eq!(
        grads(&s1),
        want_g,
        "the smoothness term against the plain loops"
    );
    let mut j1 = base_clone(&base);
    gcam_jacobian_term(&mut g1, &mut Vec::new(), &mut Vec::new(), &mut j1, 1.0, 0.1);
    for threads in [2, 3, 5, 8] {
        let (mut g, gc) = prepared(threads);
        let e = gcam_smoothness_energy(&mut g, &mut Vec::new(), &mut Vec::new(), &gc);
        assert_eq!(e.to_bits(), e1.to_bits(), "the energy at {threads} threads");
        let mut s = base_clone(&gc);
        gcam_smoothness_term(&g, &mut Vec::new(), &mut s, 2.0);
        assert_eq!(
            grads(&s),
            grads(&s1),
            "the smoothness term at {threads} threads"
        );
        let mut j = base_clone(&gc);
        gcam_jacobian_term(&mut g, &mut Vec::new(), &mut Vec::new(), &mut j, 1.0, 0.1);
        assert_eq!(
            grads(&j),
            grads(&j1),
            "the Jacobian term at {threads} threads"
        );
    }
}

fn base_clone(gc: &Gcam) -> Gcam {
    let mut g = Globals::new(UpstreamDefects::Fix);
    let mut c = gcam_alloc(&mut g, &mut Vec::new(), gc.width, gc.height, gc.depth).unwrap();
    c.spacing = gc.spacing;
    c.det = gc.det;
    c.exp_k = gc.exp_k;
    c.nodes = gc.nodes.clone();
    c
}
