// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! A step along the gradient that turns no triangle of a sphere over (relay 79 of track C, for
//! `mris_register -topology`): `utils/mrisurf_deform.cpp`'s
//! `mrisApplyGradientPositiveAreaPreserving` (lines 853-937) and
//! `mrisApplyGradientPositiveAreaMaximizing` (943-946, the same function):
//! [`apply_gradient_preserving_areas`].

use larmorx_freesurfer_core::cstd::format_double;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::{self, ERROR_BADPARM, Fatal};
use larmorx_freesurfer_surf::coords::Io;
use larmorx_freesurfer_surf::metric;
use larmorx_freesurfer_surf::mris::Mris;
use larmorx_freesurfer_surf::project::spherical_project_xyz;

/// The parts of a vertex's step tried, one after the other.
const PARTS: [f32; 6] = [1.0, 0.8, 0.6, 0.4, 0.2, 0.0];

/// `<when> : neg = <count> - area = <sum> ` on standard error: the triangles whose area at their
/// first corner is not above 0, ripped ones too, and the sum of those areas (`float`).
fn say_negative(io: &mut Io, mris: &Mris, when: &str) {
    let (mut count, mut sum) = (0i32, 0.0f32);
    for n in 0..usize::try_from(mris.nfaces).unwrap_or(0) {
        let a = metric::compute_area(mris, n, 0);
        if a <= 0.0 {
            count += 1;
            sum += a;
        }
    }
    let _ = writeln!(
        io.err,
        "{when} : neg = {count} - area = {} ",
        format_double("%f", f64::from(sum)).unwrap_or_default()
    );
}

/// `mrisApplyGradientPositiveAreaPreserving(mris, dt)`: the current positions kept
/// (`MRISstoreCurrentPositions`), then vertex after vertex, each seeing the ones before already
/// moved: an unripped vertex moves by `dt` times its gradient (`float`), projected onto the sphere
/// of 100 mm, or by the largest of 0.8, 0.6, 0.4, 0.2 and 0 of that step with which each of its
/// triangles in turn, if its area was above 0 where the vertex stood (projected), stays above 0. A
/// triangle found wanting only shortens the step: the ones before it are not looked at again. The
/// negative triangles counted before and after on standard error; a position or a gradient that is
/// not finite says so there.
pub fn apply_gradient_preserving_areas(
    g: &mut Globals,
    io: &mut Io,
    mris: &mut Mris,
    dt: f64,
) -> Result<(), Fatal> {
    metric::store_current_positions(g, io, mris)?;
    say_negative(io, mris, "before");
    let last = PARTS.len() - 1;
    for vno in 0..usize::try_from(mris.nvertices).unwrap_or(0) {
        let v = mris.vertex(vno);
        if v.ripflag != 0 {
            continue;
        }
        let (p, grad) = ([v.x, v.y, v.z], [v.dx, v.dy, v.dz]);
        for a in [p, grad] {
            if !a.iter().all(|c| c.is_finite()) {
                let m = format!("vertex {vno} position is not finite!\n");
                log::error_printf(g, io.err, ERROR_BADPARM, &m);
            }
        }
        let d = grad.map(|c| (dt * f64::from(c)) as f32);
        let to = |part: f32| {
            spherical_project_xyz(p[0] + part * d[0], p[1] + part * d[1], p[2] + part * d[2])
        };
        let here = spherical_project_xyz(p[0], p[1], p[2]);
        let vt = mris.topology(vno);
        let num = usize::try_from(vt.num).unwrap_or(0);
        let faces: Vec<(usize, usize)> = (0..num)
            .filter_map(|n| {
                let f = *vt.f.as_deref()?.get(n)?;
                let c = *vt.n.as_deref()?.get(n)?;
                Some((usize::try_from(f).ok()?, usize::from(c)))
            })
            .collect();
        let mut step = 0usize;
        for (f, c) in faces {
            if step >= last {
                break;
            }
            put(mris, vno, here);
            if metric::compute_area(mris, f, c) <= 0.0 {
                continue;
            }
            while step < last {
                put(mris, vno, to(PARTS[step]));
                if metric::compute_area(mris, f, c) > 0.0 {
                    break;
                }
                step += 1;
            }
        }
        put(mris, vno, to(PARTS[step]));
    }
    say_negative(io, mris, "after");
    Ok(())
}

fn put(mris: &mut Mris, vno: usize, (x, y, z): (f32, f32, f32)) {
    let v = mris.vertex_mut(vno);
    (v.x, v.y, v.z) = (x, y, z);
}
