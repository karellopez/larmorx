// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `MRISsmoothOnSphere` (`utils/mrisurf_deform.cpp` 95-138; relay 72 of track C, for
//! `mris_fix_topology`, a new file in track D's crate).

use larmorx_freesurfer_core::sse::{add, div};
use larmorx_freesurfer_surf::mris::Mris;
use larmorx_freesurfer_surf::project::spherical_project_xyz;

/// `MRISsmoothOnSphere(mris, niters)`: `niters` rounds (none when `niters` is 0 or negative: C's
/// `while (niters--)` with a negative count runs until the count wraps, see below); in each, every
/// vertex's temporary position is the mean of its 1-hop neighbours' current positions (the sums in
/// `float`, in the neighbours' order, divided by their count as a `float`; a vertex without
/// neighbours keeps its own position), then every vertex's current position is its temporary one
/// projected onto the sphere of radius 100 (`mrisSphericalProjectXYZ`). Ripped vertices are
/// smoothed too. Returns `NO_ERROR`.
///
/// A negative `niters` makes FreeSurfer's loop run about 2^32 rounds (until the `int` wraps to 0
/// after passing `INT_MIN`); the caller decides what to do with such a count (the one caller,
/// `mris_fix_topology -sphere_smooth`, takes `atoi`'s value).
pub fn smooth_on_sphere(mris: &mut Mris, niters: i64) -> i32 {
    let nv = usize::try_from(mris.nvertices).unwrap_or(0);
    let mut left = niters;
    while left != 0 {
        left -= 1;
        for n in 0..nv {
            let (mut x, mut y, mut z) = (0.0f32, 0.0f32, 0.0f32);
            let vt = mris.topology(n);
            let vnum = usize::try_from(vt.vnum).unwrap_or(0);
            let nb = vt.v.as_deref().unwrap_or(&[]);
            for &p in &nb[..vnum.min(nb.len())] {
                let vp = mris.vertex(p as usize);
                x = add(x, vp.x);
                y = add(y, vp.y);
                z = add(z, vp.z);
            }
            let v = mris.vertex_mut(n);
            if vnum == 0 {
                (v.tx, v.ty, v.tz) = (v.x, v.y, v.z);
            } else {
                let c = vnum as f32;
                (v.tx, v.ty, v.tz) = (div(x, c), div(y, c), div(z, c));
            }
        }
        for n in 0..nv {
            let v = mris.vertex_mut(n);
            (v.x, v.y, v.z) = spherical_project_xyz(v.tx, v.ty, v.tz);
        }
    }
    0
}
