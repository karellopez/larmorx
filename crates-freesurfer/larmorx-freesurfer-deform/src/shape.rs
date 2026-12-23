// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The two metric properties the surface placement's loop reads, from columns (relay 79 of track D,
//! speed): the vertices' normals and the surface's area as `MRIScomputeMetricProperties` leaves them
//! ([`larmorx_freesurfer_surf::mp`]: `MRIScomputeNormals`, `MRIScomputeTriangleProperties`), without
//! the distances, angles and areas nobody reads before the next step. The same operations in the
//! same order; the surface's own function runs once more when the positioning ends.

use larmorx_freesurfer_surf::mp::{romp_partials, romp_total};
use larmorx_freesurfer_surf::par;

use crate::layout::Layout;
use crate::placeterms::P;

#[inline]
fn less(a: P, b: P) -> P {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

/// `mrisNormalize`: the length; the vector divided by it when it has one.
#[inline]
fn normalize(v: &mut P) -> f32 {
    let d = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    if d > 0.0 {
        *v = [v[0] / d, v[1] / d, v[2] / d];
    }
    d
}

/// The normals of the unripped vertices at the positions `pos` into `nrm`: the sum, over a
/// vertex's unripped faces, of the unit cross products of the unit edges at its corner, made unit
/// length (`unitize`: `UnitizeNormalFace`). `false`, with some written, when a vertex has no
/// normal: the surface's own function must then move it.
pub(crate) fn normals(
    lay: &Layout,
    pos: &[P],
    rip: &[bool],
    unitize: bool,
    nrm: &mut [P],
    threads: usize,
) -> bool {
    let ps = par::parts(threads, lay.len());
    let fine = par::run_parts(&ps, par::cut(nrm, &ps), |lo, _, out| {
        for (i, n) in out.iter_mut().enumerate() {
            let i = lo + i;
            if rip[i] {
                continue;
            }
            let mut s = [0f32; 3];
            let mut count = 0;
            for &f in lay.faces_of(i) {
                if lay.face_rip[f as usize] {
                    continue;
                }
                count += 1;
                let c = lay.corners[f as usize];
                let me = i as u32;
                // (the corner before, the one after)
                let (a, b) = if c[0] == me {
                    (c[2], c[1])
                } else if c[1] == me {
                    (c[0], c[2])
                } else {
                    (c[1], c[0])
                };
                let (p0, p1, p2) = (pos[a as usize], pos[b as usize], pos[i]);
                let mut a = less(p2, p0);
                let mut b = less(p1, p2);
                normalize(&mut a);
                normalize(&mut b);
                let mut m = [
                    a[1] * b[2] - b[1] * a[2],
                    b[0] * a[2] - a[0] * b[2],
                    a[0] * b[1] - b[0] * a[1],
                ];
                if unitize {
                    normalize(&mut m);
                }
                s = [s[0] + m[0], s[1] + m[1], s[2] + m[2]];
            }
            // (a NaN is not above 0)
            let long = normalize(&mut s) > 0.0;
            if count > 0 && !long {
                return false;
            }
            *n = s;
        }
        true
    });
    fine.iter().all(|&f| f)
}

/// `total_area`: the unripped faces' areas in `float`, summed in `double` over FreeSurfer's fixed
/// ranges of the faces' numbers; `None` when it is not a number.
pub(crate) fn total_area(lay: &Layout, pos: &[P], threads: usize) -> Option<f32> {
    let mut area = vec![0f32; lay.corners.len()];
    let ps = par::parts(threads, area.len());
    par::run_parts(&ps, par::cut(&mut area, &ps), |lo, _, out| {
        for (a, c) in out.iter_mut().zip(&lay.corners[lo..]) {
            let [p0, p1, p2] = c.map(|i| pos[i as usize]);
            let (a1, b) = (less(p1, p0), less(p2, p0));
            let n = [
                a1[1] * b[2] - a1[2] * b[1],
                a1[2] * b[0] - a1[0] * b[2],
                a1[0] * b[1] - a1[1] * b[0],
            ];
            *a = (n[2] * n[2] + (n[0] * n[0] + n[1] * n[1])).sqrt() * 0.5;
        }
    });
    let sums: Vec<f64> = romp_partials(0, area.len() as i32)
        .into_iter()
        .map(|(lo, hi)| {
            lay.face_at[lo as usize..hi as usize]
                .iter()
                .filter(|&&f| !lay.face_rip[f as usize])
                .fold(0.0, |s, &f| s + f64::from(area[f as usize]))
        })
        .collect();
    let total = romp_total(0.0, &sums) as f32;
    (!total.is_nan()).then_some(total)
}
