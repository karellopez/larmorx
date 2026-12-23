// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The best rotation of a sphere onto a template (queue items 3.5-13 and 3.5-14; relay 78 of track
//! C, for `mris_register`): `utils/MRISrigidBodyAlignGlobal.cpp`'s
//! `MRISrigidBodyAlignGlobal_findMinSSE` (lines 34-540, [`find_min_sse`]) with the two one-axis
//! rotations of `utils/vertexRotator.cpp` it uses (lines 33-60, 113-125), and
//! `utils/mrisurf_deform.cpp`'s `MRISrigidBodyAlignGlobal` (lines 4835-5078,
//! [`rigid_body_align_global`]).
//!
//! Threads: FreeSurfer sums the errors of 16 fixed parts of the vertices on its OpenMP threads and
//! adds the parts in order; here the same 16 parts run on the run's threads, so the result is
//! FreeSurfer's at any thread count.

use std::collections::HashSet;
use std::io::Write;
use std::path::Path;

use larmorx_core::defects::FS_1583;
use larmorx_core::math::Libm;
use larmorx_freesurfer_core::cstd::{fmt_f, format_double};
use larmorx_freesurfer_core::diag::{DIAG_SHOW, DIAG_WRITE};
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::{self, ERROR_BADPARM, Fatal};
use larmorx_freesurfer_core::matrix_ops::fzero;
use larmorx_freesurfer_core::timer::Timer;
use larmorx_freesurfer_core::utils::fast_approx_atan2f_choice;
use larmorx_freesurfer_surf::aaa::{MrisStatus, SurfGlobals};
use larmorx_freesurfer_surf::coords::{self, Io};
use larmorx_freesurfer_surf::mris::Mris;
use larmorx_freesurfer_surf::mrisp_make::{NoAngle, Sampler, no_angle};
use larmorx_freesurfer_surf::views::TMP_VERTICES;
use larmorx_freesurfer_surf::{mp_slow, par, positions};

use crate::inflate::write_snapshot;
use crate::integrate::log_status;
use crate::parms::IntegrationParms;

/// The parts of the vertices whose errors are summed apart.
const PARTS: usize = 16;
/// `DEFAULT_STD`.
const DEFAULT_STD: f64 = 4.0;

/// `RADIANS(deg)`, stored as `float`.
fn radians(deg: f32) -> f32 {
    ((2.0 * std::f64::consts::PI * f64::from(deg)) / 360.0) as f32
}

/// `(float)DEGREES(rad)`.
fn degrees(rad: f64) -> f64 {
    f64::from(((360.0 * rad) / (2.0 * std::f64::consts::PI)) as f32)
}

/// The best rotation found: the angles around z (`alpha`), y (`beta`) and x (`gamma`) in radians
/// (grid values, `float`), and its error.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BestRotation {
    pub alpha: f32,
    pub beta: f32,
    pub gamma: f32,
    pub sse: f64,
}

/// `rotateVertices1axis_wkr`: `(x, y)` turned by `(sin, cos)` of an angle, in `float`.
#[inline(always)]
fn turn((x, y): (f32, f32), (sa, ca): (f32, f32)) -> (f32, f32) {
    (x * ca + y * sa, -x * sa + y * ca)
}

/// `MRISrigidBodyAlignGlobal_findMinSSE`: the rotation, on a grid of angles, with the lowest
/// correlation error between the unripped vertices' curvatures and the template's frame
/// `parms.frame_no`.
///
/// The positions are put on the sphere of the surface's radius. The grid: the smallest power of
/// two `n` with `max / n <= min` cells of `max / n` radians, its centre `n / 2`. From the centre,
/// the points `nangles + 1` to a side at a stride of `(n + nangles - 1) / nangles - 1` cells
/// around the best point so far are evaluated once each (x's angle outside, then y's, then z's);
/// each point's error is the sum over the vertices of `|curv - mean| / sd` (squared without
/// `abs_norm`), the template turned instead of the surface around z. A point near the best one
/// (within a third of the side) replaces it unless the best is known and lower; a point farther
/// away only when it is lower than it (an error not known counts as -1). When a round changes
/// nothing the stride is halved, and at 1 the search ends.
///
/// FS-1583: with `max` at most `nangles` times `min` the stride starts at 0 and FreeSurfer's
/// search never ends; here it is 1, in both modes, with a notice. Angles or counts a grid cannot
/// be made from (`min` not above 0, `nangles` below 1) end with an error (FreeSurfer: a division
/// by zero, or a grid of memory it does not own).
#[allow(clippy::too_many_lines)]
pub fn find_min_sse(
    g: &mut Globals,
    io: &mut Io,
    mris: &mut Mris,
    parms: &IntegrationParms,
    min_radians: f32,
    max_radians: f32,
    nangles: i32,
) -> Result<BestRotation, Fatal> {
    let what = "MRISrigidBodyAlignGlobal_findMinSSE";
    if min_radians <= 0.0 || !min_radians.is_finite() || !max_radians.is_finite() || nangles < 1 {
        let msg = format!(
            "{what}: no grid of angles from {} to {} degrees with {nangles} angles",
            format_double("%g", degrees(f64::from(min_radians))).unwrap_or_default(),
            format_double("%g", degrees(f64::from(max_radians))).unwrap_or_default()
        );
        log::error_exit(g, io.err, ERROR_BADPARM, &msg)?;
    }
    let atan2f = fast_approx_atan2f_choice(g, io.env, io.out);
    let Some(map) = &parms.mrisp_template else {
        log::error_exit(g, io.err, ERROR_BADPARM, &format!("{what}: no template"))?;
        return Err(Fatal::Exit(1));
    };
    let s = Sampler::new(g, io, what, &map.0, parms.frame_no, true, atan2f)?;
    // the unripped vertices, on the sphere, with their curvatures
    let n = usize::try_from(mris.nvertices).unwrap_or(0);
    let mut xyz: Vec<[f32; 4]> = Vec::with_capacity(n);
    let mut names: Vec<usize> = Vec::with_capacity(n);
    for vno in 0..n {
        let v = mris.vertex(vno);
        if v.ripflag != 0 {
            continue;
        }
        let len = (v.x * v.x + v.y * v.y + v.z * v.z).sqrt();
        let inv = (mris.radius / f64::from(len)) as f32;
        xyz.push([v.x * inv, v.y * inv, v.z * inv, v.curv]);
        names.push(vno);
    }
    let radius = mris.radius as f32;
    let mut size = 1i32;
    while max_radians / size as f32 > min_radians {
        size = size.checked_mul(2).filter(|&s| s < 1 << 24).unwrap_or(0);
        if size == 0 {
            let msg = format!("{what}: the smallest angle is too small a part of the largest");
            log::error_exit(g, io.err, ERROR_BADPARM, &msg)?;
        }
    }
    let centre = size / 2;
    let cell = max_radians / size as f32;
    let angle = |i: i32| (i - centre) as f32 * cell;
    let mut stride = (size + nangles - 1) / nangles - 1;
    if stride < 1 {
        g.notices.add(
            &FS_1583,
            format!("{what}: a grid of {size} points searched with {nangles} angles: FreeSurfer's step is 0 and its search never ends; a step of 1 here"),
        );
        stride = 1;
    }
    let libm = Libm::quiet(g.mode());
    let sincos = |a: f32| (libm.sinf(a), libm.cosf(a));
    let abs = parms.abs_norm != 0;
    let per = xyz.len().div_ceil(PARTS);
    let ranges: Vec<(i32, i32)> = (0..PARTS)
        .map(|p| {
            let (lo, hi) = ((p * per).min(xyz.len()), ((p + 1) * per).min(xyz.len()));
            (lo as i32, hi as i32)
        })
        .collect();
    let threads = g.threads.max(1);
    let mut done: HashSet<(i32, i32, i32)> = HashSet::new();
    // the best point: its indices along alpha, beta, gamma and its error (-1 before one is known)
    let mut best = ([centre; 3], -1.0f64, false);
    let mut changed = true;
    loop {
        if !changed {
            if stride == 1 {
                break;
            }
            stride /= 2;
        }
        changed = false;
        let around = best.0;
        // `radius` of what counts as near, in cells
        let near = stride.wrapping_mul(nangles) as f32 / 3.0;
        let points = |c: i32| {
            (0..=nangles).filter_map(move |j| {
                let i = c + stride * (j - nangles / 2);
                (i >= 0 && i < size).then_some(i)
            })
        };
        for gi in points(around[2]) {
            let turn_x = sincos(-angle(gi));
            for bi in points(around[1]) {
                let turn_y = sincos(-angle(bi));
                let ais: Vec<i32> = points(around[0])
                    .filter(|&ai| done.insert((gi, bi, ai)))
                    .collect();
                if ais.is_empty() {
                    continue;
                }
                let alphas: Vec<f32> = ais.iter().map(|&ai| angle(ai)).collect();
                let parts = par::map_ranges(threads, &ranges, &xyz, |xyz, lo, hi| {
                    let mut sums = vec![0.0f64; alphas.len()];
                    let mut vals = vec![(0.0f64, 0.0f64); alphas.len()];
                    for (i, &[x, y, z, curv]) in xyz[lo..hi].iter().enumerate() {
                        let (y, z) = turn((y, z), turn_x);
                        let (x, z) = turn((x, z), turn_y);
                        s.radius_r(radius, [x, y, z], &alphas, &mut vals)
                            .map_err(|NoAngle| lo + i)?;
                        for (sum, &(target, var)) in sums.iter_mut().zip(&vals) {
                            let mut sd = var.sqrt();
                            if fzero(sd) {
                                sd = DEFAULT_STD;
                            }
                            let delta = (f64::from(curv) - target) / sd;
                            *sum += if abs { delta.abs() } else { delta * delta };
                        }
                    }
                    Ok::<_, usize>(sums)
                });
                let mut sums = vec![0.0f64; alphas.len()];
                for (k, p) in parts.into_iter().enumerate() {
                    match p {
                        Ok(p) if k == 0 => sums = p,
                        Ok(p) => {
                            for (a, b) in sums.iter_mut().zip(p) {
                                *a += b;
                            }
                        }
                        Err(i) => return Err(no_angle(g, io, what, names[i])),
                    }
                }
                for (&ai, &sse) in ais.iter().zip(&sums) {
                    let at = [ai, bi, gi];
                    let is_near = best
                        .0
                        .iter()
                        .zip(at)
                        .all(|(&c, i)| (c - i).abs() as f32 <= near);
                    let keep = if is_near {
                        !(best.2 && best.1 < sse)
                    } else {
                        // (FreeSurfer asks `best <= sse` to drop it: a NaN is kept)
                        !matches!(
                            best.1.partial_cmp(&sse),
                            Some(std::cmp::Ordering::Less | std::cmp::Ordering::Equal)
                        )
                    };
                    if keep {
                        changed = true;
                        best = (at, sse, true);
                    }
                }
            }
        }
    }
    positions::save_vertex_positions(g, io, mris, TMP_VERTICES)?;
    Ok(BestRotation {
        alpha: angle(best.0[0]),
        beta: angle(best.0[1]),
        gamma: angle(best.0[2]),
        sse: best.1 + 0.0,
    })
}

/// `mrisLogStatus` on standard output.
fn log_status_out(
    g: &mut Globals,
    sg: &SurfGlobals,
    io: &mut Io,
    mris: &mut Mris,
    parms: &mut IntegrationParms,
) -> Result<(), Fatal> {
    let mut line: Vec<u8> = Vec::new();
    let r = log_status(
        g,
        sg,
        &mut Io {
            out: &mut *io.out,
            err: &mut line,
            env: io.env,
        },
        mris,
        parms,
        false,
        0.0,
        -1.0,
    );
    let _ = io.out.write_all(&line);
    r
}

/// `MRISrigidBodyAlignGlobal(mris, parms, min_degrees, max_degrees, nangles)`: the surface
/// oriented, then turned by the best rotation on a grid of angles up to `max_degrees`
/// ([`find_min_sse`], with magnitudes for squares), `start_t` and `t` one step on. On standard
/// output `Starting MRISrigidBodyAlignGlobal()`, `Starting new
/// MRISrigidBodyAlignGlobal_findMinSSE()`, the angles in degrees with the error and the minutes
/// taken, and `MRISrigidBodyAlignGlobal() done <minutes> min`; with `DIAG_SHOW` the status first
/// (at `start_t` 0) and `rotating brain by (...)`, also in the log with `DIAG_WRITE`.
///
/// `FREESURFER_MRISrigidBodyAlignGlobal_useOld` in the environment (FreeSurfer's earlier search)
/// is not ported yet: an error says so.
#[allow(clippy::too_many_arguments)]
pub fn rigid_body_align_global(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    dir: Option<&Path>,
    mris: &mut Mris,
    parms: &mut IntegrationParms,
    min_degrees: f32,
    max_degrees: f32,
    nangles: i32,
) -> Result<(), Fatal> {
    let show = g.gdiag & DIAG_SHOW != 0;
    let snapshots = show && g.gdiag & DIAG_WRITE != 0;
    let _ = writeln!(io.out, "Starting MRISrigidBodyAlignGlobal()");
    let whole = Timer::new();
    let old_norm = parms.abs_norm;
    parms.abs_norm = 1;
    mp_slow::orient_surface(sg, mris);
    let old_status = mris.status;
    mris.status = MrisStatus::RIGID_BODY;
    if parms.start_t == 0 {
        log_status_out(g, sg, io, mris, parms)?;
        if snapshots {
            if parms.fp.is_some() {
                log_status(g, sg, io, mris, parms, true, 0.0, -1.0)?;
            }
            if parms.write_iterations > 0 {
                write_snapshot(g, io, dir, mris, parms, 0)?;
            }
        }
    }
    if io
        .env
        .get("FREESURFER_MRISrigidBodyAlignGlobal_useOld")
        .is_some()
    {
        let msg = "MRISrigidBodyAlignGlobal: the old search (FREESURFER_MRISrigidBodyAlignGlobal_useOld) is not ported yet (larmorx)";
        log::error_exit(g, io.err, ERROR_BADPARM, msg)?;
    }
    let _ = writeln!(io.out, "Starting new MRISrigidBodyAlignGlobal_findMinSSE()");
    let timer = Timer::new();
    let best = find_min_sse(
        g,
        io,
        mris,
        parms,
        radians(min_degrees),
        radians(max_degrees),
        nangles,
    )?;
    parms.start_t += 1;
    parms.t += 1;
    let minutes = |t: &Timer| t.milliseconds() as f64 / (1000.0 * 60.0);
    let f2 = |x: f32| fmt_f(degrees(f64::from(x)), 2, 2);
    let angles = format!(
        "({}, {}, {})",
        f2(best.alpha),
        f2(best.beta),
        f2(best.gamma)
    );
    let _ = writeln!(
        io.out,
        "  new MRISrigidBodyAlignGlobal_findMinSSE min @ {angles} sse = {}, elapsed since starting={} min",
        fmt_f(best.sse, 2, 1),
        fmt_f(minutes(&timer), 6, 4)
    );
    if show {
        let line = format!(
            "rotating brain by {angles}, final sse: {}\n",
            fmt_f(f64::from(best.sse as f32), 2, 2)
        );
        let _ = io.out.write_all(line.as_bytes());
        if snapshots && let Some(fp) = parms.fp.as_mut() {
            let _ = fp.write_all(line.as_bytes());
        }
    }
    coords::rotate(g, mris, best.alpha, best.beta, best.gamma);
    mris.status = old_status;
    parms.abs_norm = old_norm;
    let _ = writeln!(
        io.out,
        "MRISrigidBodyAlignGlobal() done {} min",
        fmt_f(minutes(&whole), 6, 2)
    );
    Ok(())
}
