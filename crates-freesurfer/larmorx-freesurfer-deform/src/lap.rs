// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The Laplacian of a surface's displacement (relay 79 of track C, for `mris_register -lap`):
//! `utils/mrisurf_compute_dxyz.cpp`'s `mrisComputeLaplacianTerm` (lines 1101-1171,
//! [`laplacian_term`]) and `utils/mrisurf_sseTerms.cpp`'s `LaplacianEnergy` (lines 145-173,
//! [`laplacian_energy`]). A vertex's displacement is its position less the one kept as the second
//! temporary positions (`TMP2_VERTICES`: in a registration the sphere after its rigid alignment).
//!
//! Threads: FreeSurfer's loops run on one thread; here each vertex's value is computed on the
//! run's threads and the sum made on one, in vertex order.

use std::io::Write;

use larmorx_freesurfer_core::cstd::fmt_f;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::matrix_ops::fzero;
use larmorx_freesurfer_surf::mris::{Mris, Vertex};
use larmorx_freesurfer_surf::par;

fn nverts(mris: &Mris) -> usize {
    usize::try_from(mris.nvertices).unwrap_or(0)
}

/// A vertex's displacement from its second temporary position (`float`).
fn moved(v: &Vertex) -> [f32; 3] {
    [v.x - v.t2x, v.y - v.t2y, v.z - v.t2z]
}

/// The one-ring neighbours of a vertex.
fn ring(mris: &Mris, vno: usize) -> impl Iterator<Item = &Vertex> {
    let vt = mris.topology(vno);
    let n = usize::try_from(vt.vnum).unwrap_or(0);
    let list = vt.v.as_deref().unwrap_or(&[]);
    list[..n.min(list.len())]
        .iter()
        .map(|&j| mris.vertex(usize::try_from(j).expect("a neighbour outside the surface")))
}

/// `mrisComputeLaplacianTerm(mris, l_lap)`: nothing for a weight of 0 (`FZERO`); to each unripped
/// vertex's gradient (a border vertex only when it is negative) `l_lap` times the mean over its
/// unripped one-ring neighbours of the difference of their displacements from its own (`float`
/// sums, the product and the quotient in `double`). The vertex `Gdiag_no` prints `l_lap: v <n>:
/// DX=(<x>,<y>,<z>)`.
pub fn laplacian_term(g: &Globals, out: &mut dyn Write, mris: &mut Mris, l_lap: f64) {
    if fzero(l_lap) {
        return;
    }
    let value = |m: &Mris, vno: usize| -> Option<[f32; 3]> {
        let v = m.vertex(vno);
        if v.ripflag != 0 || (v.border != 0 && v.neg == 0) {
            return None;
        }
        let own = moved(v);
        let (mut d, mut n) = ([0.0f32; 3], 0i32);
        for vn in ring(m, vno) {
            if vn.ripflag == 0 {
                let other = moved(vn);
                for k in 0..3 {
                    d[k] += other[k] - own[k];
                }
                n += 1;
            }
        }
        if n > 0 {
            d = d.map(|x| (f64::from(x) * l_lap / f64::from(n)) as f32);
        }
        Some(d)
    };
    let gdiag_no = g.gdiag_no;
    par::map_store(g.threads.max(1), nverts(mris), mris, value, |m, vno, d| {
        let Some(d) = d else { return };
        let v = m.vertex_mut(vno);
        v.dx += d[0];
        v.dy += d[1];
        v.dz += d[2];
        if vno as i32 == gdiag_no {
            let f = |x: f32| fmt_f(f64::from(x), 2, 2);
            let _ = writeln!(
                out,
                "l_lap: v {vno}: DX=({},{},{})",
                f(d[0]),
                f(d[1]),
                f(d[2])
            );
        }
    });
}

/// `mrisComputeLaplacianEnergy(mris)`: over the unripped vertices, `area_scale` times the sum over
/// the one-ring neighbours (ripped ones too) of the squared length of the difference of the two
/// displacements (each displacement in `float`, the rest in `double`).
pub fn laplacian_energy(mris: &Mris, area_scale: f64, threads: usize) -> f64 {
    const B: usize = 1024;
    let n = nverts(mris);
    let block = |b: usize| -> Vec<f64> {
        (b * B..n.min((b + 1) * B))
            .filter(|&vno| mris.vertex(vno).ripflag == 0)
            .map(|vno| {
                let own = moved(mris.vertex(vno)).map(f64::from);
                let mut v_sse = 0.0f64;
                for vn in ring(mris, vno) {
                    let other = moved(vn).map(f64::from);
                    let d: [f64; 3] = std::array::from_fn(|k| other[k] - own[k]);
                    v_sse += d[0] * d[0] + d[1] * d[1] + d[2] * d[2];
                }
                area_scale * v_sse
            })
            .collect()
    };
    let mut sse = 0.0f64;
    par::map_blocks_ordered(threads.max(1), n.div_ceil(B), block, |ts| {
        for t in ts {
            sse += t;
        }
    });
    sse
}
