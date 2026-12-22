// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! A smoothness that varies over the surface and with the steps (relay 79 of track C, for
//! `mris_register -vsmooth`): `utils/mrisurf_integrate.cpp`'s
//! `mrisComputeVariableSmoothnessCoefficients` (lines 352-396, [`coefficients`]) and the part of
//! `utils/mrisurf_sseTerms.cpp`'s `DistanceError` that weighs each vertex by it (lines 1705-1717,
//! [`weighted_distances`]).
//!
//! Each vertex has a coefficient from 0 to 1, 0 at first: where the distance error is larger than
//! the correlation's (each with its weight, averaged 64 times over the neighbours) it grows by
//! 0.005 a step, else it shrinks. The distance error of a vertex counts `1 - coefficient`, the
//! correlation's pull `1 + coefficient` ([`crate::corr::correlation_term`]).
//!
//! FS-1762: the distance term's gradient is not weighed (FreeSurfer computes the weight and does
//! not use it), so the step follows the unweighted distances while the error it lowers is the
//! weighted one; kept in both modes, noted.

use larmorx_core::defects::FS_1762;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_surf::mris::Mris;
use larmorx_freesurfer_surf::{par, valfilter};

use crate::parms::IntegrationParms;

/// `VDELTA`: the coefficients' step.
const VDELTA: f64 = 0.005;
/// The steps of averaging of the errors' difference.
const AVERAGES: i32 = 64;

/// `mrisComputeVariableSmoothnessCoefficients(mris, parms)`: nothing without the coefficients
/// (`vsmoothness`); each unripped vertex's `l_dist dist_error - l_corr geometry_error` (`float`,
/// left in its `val`) averaged 64 times, then its coefficient 0.005 up where that is above 0, else
/// down, kept within 0 and 1.
pub fn coefficients(g: &mut Globals, mris: &mut Mris, parms: &mut IntegrationParms) {
    let (Some(smooth), Some(dist), Some(geometry)) = (
        parms.vsmoothness.as_mut(),
        parms.dist_error.as_ref(),
        parms.geometry_error.as_ref(),
    ) else {
        return;
    };
    g.notices.add(
        &FS_1762,
        "mrisComputeDistanceTerm: the distances' pull is not weighed by the smoothness that varies (-vsmooth), only their error is",
    );
    let n = usize::try_from(mris.nvertices).unwrap_or(0);
    for vno in 0..n {
        let v = mris.vertex_mut(vno);
        if v.ripflag == 0 {
            v.val = parms.l_dist * dist[vno] - parms.l_corr * geometry[vno];
        }
    }
    valfilter::average_vals(mris, AVERAGES);
    for (vno, s) in smooth.iter_mut().enumerate().take(n) {
        let v = mris.vertex(vno);
        if v.ripflag != 0 {
            continue;
        }
        let step = if v.val > 0.0 { VDELTA } else { -VDELTA };
        let x = (f64::from(*s) + step) as f32;
        // (`MAX(0, x)`, `MIN(1, x)`: a NaN stays)
        let x = if 0.0 > x { 0.0 } else { x };
        *s = if 1.0 < x { 1.0 } else { x };
    }
}

/// `mrisComputeDistanceError`'s sums over its fixed ranges of vertices with each squared
/// difference weighed by `1 - coefficient` (`double`), each vertex's own sum kept in `dist_error`
/// (`float`); with whether a range met an original distance of 0. `rip`, `dist_scale` and `ranges`
/// the caller's; `unfound` its bound of an original distance never found.
pub fn weighted_distances(
    mris: &Mris,
    parms: &mut IntegrationParms,
    rip: &[i8],
    dist_scale: f64,
    unfound: f32,
    ranges: &[(i32, i32)],
    threads: usize,
) -> Vec<(f64, bool)> {
    let smooth = parms.vsmoothness.as_deref().unwrap_or(&[]);
    let parts = par::map_ranges(threads.max(1), ranges, mris, |m, lo, hi| {
        let (mut sum, mut zero) = (0.0f64, false);
        let mut own: Vec<(usize, f32)> = Vec::with_capacity(hi - lo);
        for vno in lo..hi {
            if rip[vno] != 0 {
                continue;
            }
            let (v, vt) = (m.vertex(vno), m.topology(vno));
            let total = usize::try_from(vt.vtotal).unwrap_or(0);
            let list = &vt.v.as_deref().unwrap_or(&[]);
            let weight = 1.0 - f64::from(smooth[vno]);
            let mut v_sse = 0.0f64;
            for (n, &j) in list.iter().enumerate().take(total) {
                if rip[usize::try_from(j).expect("a neighbour outside the surface")] != 0 {
                    continue;
                }
                let o = v.dist_orig.as_deref().map_or(0.0f32, |o| o[n]);
                if o >= unfound {
                    continue;
                }
                zero |= f64::from(o).abs() < 1e-15;
                let d = v.dist.as_deref().expect("VERTEX::dist is NULL")[n];
                let delta = dist_scale * f64::from(d) - f64::from(o);
                v_sse += weight * (delta * delta);
            }
            own.push((vno, v_sse as f32));
            sum += v_sse;
        }
        (sum, zero, own)
    });
    let mut out = Vec::with_capacity(parts.len());
    for (sum, zero, own) in parts {
        if let Some(e) = parms.dist_error.as_mut() {
            for (vno, x) in own {
                e[vno] = x;
            }
        }
        out.push((sum, zero));
    }
    out
}
