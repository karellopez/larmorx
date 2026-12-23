// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The best rotation of a sphere onto a template (queue items 3.5-13 and 3.5-14; relay 78 of track
//! C, for `mris_register`): `utils/MRISrigidBodyAlignGlobal.cpp`'s
//! `MRISrigidBodyAlignGlobal_findMinSSE` (lines 34-540, [`find_min_sse`]) with the two one-axis
//! rotations of `utils/vertexRotator.cpp` it uses (lines 33-60, 113-125), and
//! `utils/mrisurf_deform.cpp`'s `MRISrigidBodyAlignGlobal` (lines 4835-5078,
//! [`rigid_body_align_global`]); relay 79: its older search and `MRISrigidBodyAlignVectorGlobal`
//! (lines 5080-5185, [`rigid_body_align_vector_global`]), for several fields.
//!
//! Threads: FreeSurfer sums the errors of 16 fixed parts of the vertices on its OpenMP threads and
//! adds the parts in order; here the same 16 parts run on the run's threads, so the result is
//! FreeSurfer's at any thread count.

use std::collections::HashSet;
use std::io::Write;
use std::path::Path;

use larmorx_core::defects::{FS_1583, FS_1761, FS_1769};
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
use larmorx_freesurfer_surf::mrisp_make::{NoAngle, PairSampler, Sampler, no_angle};
use larmorx_freesurfer_surf::views::TMP_VERTICES;
use larmorx_freesurfer_surf::{mp_slow, par, positions};

use crate::corr::correlation_error;
use crate::external::external_sse;
use crate::fields::vector_correlation_error;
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
/// With an error of the caller's own (`external_sse`) each point adds it, taken of the whole
/// surface turned so. FS-1761: with `-vsmooth`'s lists FreeSurfer writes past the end of one
/// (memory); nothing is written here, in both modes, noted.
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
    parms: &mut IntegrationParms,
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
    // (taken out while the caller's own error, which has all of `parms`, is evaluated)
    let Some(map) = parms.mrisp_template.take() else {
        log::error_exit(g, io.err, ERROR_BADPARM, &format!("{what}: no template"))?;
        return Err(Fatal::Exit(1));
    };
    let radius = mris.radius as f32;
    let s = Sampler::new(g, io, what, &map.0, parms.frame_no, true, atan2f)?;
    let s = PairSampler::of(s, radius).expect("two frames");
    if parms.geometry_error.is_some() {
        g.notices.add(
            &FS_1761,
            format!("{what}: FreeSurfer writes each vertex's error into one place past the end of its list (-vsmooth)"),
        );
    }
    let external = parms.external_sse.is_some();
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
                if external {
                    // the caller's own error of the whole surface so turned
                    positions::save_vertex_positions(g, io, mris, TMP_VERTICES)?;
                    for (&alpha, sum) in alphas.iter().zip(sums.iter_mut()) {
                        coords::rotate(g, mris, alpha, angle(bi), angle(gi));
                        *sum += external_sse(g, io, mris, parms)?;
                        positions::restore_vertex_positions(g, io, mris, TMP_VERTICES)?;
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
    parms.mrisp_template = Some(map);
    positions::save_vertex_positions(g, io, mris, TMP_VERTICES)?;
    Ok(BestRotation {
        alpha: angle(best.0[0]),
        beta: angle(best.0[1]),
        gamma: angle(best.0[2]),
        sse: best.1 + 0.0,
    })
}

/// Two streams written into one text, in the order they are written.
struct Both<'a>(&'a std::cell::RefCell<Vec<u8>>);

impl Write for Both<'_> {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        self.0.borrow_mut().extend_from_slice(b);
        Ok(b.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// `mrisLogStatus` on standard output.
fn log_status_out(
    g: &mut Globals,
    sg: &SurfGlobals,
    io: &mut Io,
    mris: &mut Mris,
    parms: &mut IntegrationParms,
) -> Result<(), Fatal> {
    let text = std::cell::RefCell::new(Vec::new());
    let r = log_status(
        g,
        sg,
        &mut Io {
            out: &mut Both(&text),
            err: &mut Both(&text),
            env: io.env,
        },
        mris,
        parms,
        false,
        0.0,
        -1.0,
    );
    let _ = io.out.write_all(&text.into_inner());
    r
}

/// The status after a level of a search: a snapshot and the log with `DIAG_WRITE`, then on
/// standard output with `DIAG_SHOW`.
fn level_status(
    g: &mut Globals,
    sg: &SurfGlobals,
    io: &mut Io,
    dir: Option<&Path>,
    mris: &mut Mris,
    parms: &mut IntegrationParms,
) -> Result<(), Fatal> {
    if g.gdiag & DIAG_WRITE != 0 {
        if parms.write_iterations > 0 {
            write_snapshot(g, io, dir, mris, parms, parms.start_t)?;
        }
        log_status(g, sg, io, mris, parms, true, 0.0, -1.0)?;
    }
    if g.gdiag & DIAG_SHOW != 0 {
        log_status_out(g, sg, io, mris, parms)?;
    }
    Ok(())
}

/// `MRISrigidBodyAlignGlobal`'s earlier search (`utils/mrisurf_deform.cpp` lines 4912-5031;
/// `FREESURFER_MRISrigidBodyAlignGlobal_useOld` in the environment): from `max_radians` down by
/// halves to `min_radians`, `nangles + 1` angles a side around the best so far (all `double`; x's
/// outside, then y's, then z's), the surface turned by each and put back, its correlation error
/// (and the caller's own) the lower the better, the first of equals kept. On standard output each
/// level's settings, its first turn's trace (`<file>:4962 rotated ...`, `<file>:4974 sse:<e>`), its
/// best with the minutes, then the status; `start_t` and `t` one on a level.
///
/// FS-1769: the centre is added twice (the angles already run around it), so from the second
/// level on the grid lies around twice the centre; kept in both modes (FreeSurfer's own variable
/// for looking for errors), noted.
#[allow(clippy::too_many_arguments)]
fn find_min_sse_old(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    dir: Option<&Path>,
    mris: &mut Mris,
    parms: &mut IntegrationParms,
    (min_radians, max_radians): (f32, f32),
    nangles: i32,
) -> Result<([f64; 3], f64), Fatal> {
    let what = "MRISrigidBodyAlignGlobal";
    let file = format!(
        "{}/utils/mrisurf_deform.cpp",
        larmorx_freesurfer_core::diag::BUILD_ROOT
    );
    let show = g.gdiag & DIAG_SHOW != 0;
    let _ = writeln!(io.out, "Starting old MRISrigidBodyAlignGlobal_findMinSSE()");
    let timer = Timer::new();
    g.notices.add(
        &FS_1769,
        format!("{what}: the old search adds the centre of its grid twice"),
    );
    // (FreeSurfer's loops never end, or never begin, on steps that are not above 0)
    if nangles < 1 || min_radians.is_nan() || max_radians.is_nan() || min_radians <= 0.0 {
        let msg = format!("{what}: no angles to search ({nangles} a level)");
        log::error_exit(g, io.err, ERROR_BADPARM, &msg)?;
    }
    positions::save_vertex_positions(g, io, mris, TMP_VERTICES)?;
    let f2 = |x: f64| fmt_f(degrees(x), 2, 2);
    let gf = |x: f64| format_double("%g", x).unwrap_or_default();
    let mut centre = [0.0f64; 3];
    let mut best: Option<f64> = None;
    let mut radians = f64::from(max_radians);
    while radians >= f64::from(min_radians) {
        let mut trace = show;
        if show {
            let _ = writeln!(
                io.out,
                "scanning {} degree nbhd of ({}, {}, {}), min sse = {}",
                f2(radians),
                f2(centre[0]),
                f2(centre[1]),
                f2(centre[2]),
                fmt_f(best.map_or(-666.0, |s| f64::from(s as f32)), 2, 2)
            );
        }
        let delta = 2.0 * radians / f64::from(nangles as f32);
        let mut min = (centre, best);
        let mut gamma = centre[2] - radians;
        while gamma <= centre[2] + radians {
            let mut beta = centre[1] - radians;
            while beta <= centre[1] + radians {
                let mut alpha = centre[0] - radians;
                while alpha <= centre[0] + radians {
                    let turn = [centre[0] + alpha, centre[1] + beta, centre[2] + gamma];
                    let place = |m: &Mris| {
                        let v = m.vertex(0);
                        [v.x, v.y, v.z].map(|c| gf(f64::from(c))).join(",")
                    };
                    let before = if trace { place(mris) } else { String::new() };
                    coords::rotate(g, mris, turn[0] as f32, turn[1] as f32, turn[2] as f32);
                    if trace {
                        let _ = writeln!(
                            io.out,
                            "{file}:4962 rotated ({before}) by (a:{}, b:{}, g:{}) to ({})",
                            gf(turn[0]),
                            gf(turn[1]),
                            gf(turn[2]),
                            place(mris)
                        );
                    }
                    let mut sse = correlation_error(g, io, mris, parms)?;
                    if parms.external_sse.is_some() {
                        sse += external_sse(g, io, mris, parms)?;
                    }
                    if trace {
                        let _ = writeln!(io.out, "{file}:4974 sse:{}", gf(sse));
                    }
                    positions::restore_vertex_positions(g, io, mris, TMP_VERTICES)?;
                    if min.1.is_none_or(|m| sse < m) {
                        min = (turn, Some(sse));
                    }
                    trace = false;
                    alpha += delta;
                }
                beta += delta;
            }
            gamma += delta;
        }
        let _ = writeln!(
            io.out,
            "  d={} min @ ({}, {}, {}) sse = {}, elapsed since starting={} min",
            fmt_f(degrees(radians), 4, 2),
            f2(min.0[0]),
            f2(min.0[1]),
            f2(min.0[2]),
            fmt_f(f64::from(min.1.unwrap_or(-1.0) as f32), 2, 1),
            fmt_f(timer.milliseconds() as f64 / (1000.0 * 60.0), 6, 4)
        );
        let _ = io.out.flush();
        (centre, best) = min;
        parms.start_t += 1;
        parms.t += 1;
        level_status(g, sg, io, dir, mris, parms)?;
        radians /= 2.0;
    }
    let sse = best.unwrap_or(-1.0);
    let _ = writeln!(
        io.out,
        "  old MRISrigidBodyAlignGlobal_findMinSSE min @ ({}, {}, {}) sse = {}, elapsed since starting={} min",
        f2(centre[0]),
        f2(centre[1]),
        f2(centre[2]),
        fmt_f(sse, 2, 1),
        fmt_f(timer.milliseconds() as f64 / (1000.0 * 60.0), 6, 4)
    );
    Ok((centre, sse))
}

/// `MRISrigidBodyAlignGlobal(mris, parms, min_degrees, max_degrees, nangles)`: the surface
/// oriented, then turned by the best rotation on a grid of angles up to `max_degrees`
/// ([`find_min_sse`], with magnitudes for squares), `start_t` and `t` one step on. On standard
/// output `Starting MRISrigidBodyAlignGlobal()`, `Starting new
/// MRISrigidBodyAlignGlobal_findMinSSE()`, the angles in degrees with the error and the minutes
/// taken, and `MRISrigidBodyAlignGlobal() done <minutes> min`; with `DIAG_SHOW` the status first
/// (at `start_t` 0) and `rotating brain by (...)`, also in the log with `DIAG_WRITE`.
///
/// With `FREESURFER_MRISrigidBodyAlignGlobal_useOld` in the environment FreeSurfer's earlier
/// search instead ([`find_min_sse_old`]), after the new one when
/// `FREESURFER_MRISrigidBodyAlignGlobal_useNew` is there too.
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
    let asked = |name: &str| io.env.get(name).is_some();
    let old = asked("FREESURFER_MRISrigidBodyAlignGlobal_useOld");
    let new = asked("FREESURFER_MRISrigidBodyAlignGlobal_useNew") || !old;
    let (min, max) = (radians(min_degrees), radians(max_degrees));
    let minutes = |t: &Timer| t.milliseconds() as f64 / (1000.0 * 60.0);
    let named = |a: [f64; 3]| {
        let f2 = |x: f64| fmt_f(degrees(x), 2, 2);
        format!("({}, {}, {})", f2(a[0]), f2(a[1]), f2(a[2]))
    };
    let mut best = ([666.0f64; 3], 666.0f64);
    if new {
        let _ = writeln!(io.out, "Starting new MRISrigidBodyAlignGlobal_findMinSSE()");
        let timer = Timer::new();
        let b = find_min_sse(g, io, mris, parms, min, max, nangles)?;
        best = ([b.alpha, b.beta, b.gamma].map(f64::from), b.sse);
        parms.start_t += 1;
        parms.t += 1;
        let _ = writeln!(
            io.out,
            "  new MRISrigidBodyAlignGlobal_findMinSSE min @ {} sse = {}, elapsed since starting={} min",
            named(best.0),
            fmt_f(best.1, 2, 1),
            fmt_f(minutes(&timer), 6, 4)
        );
    }
    if old {
        best = find_min_sse_old(g, sg, io, dir, mris, parms, (min, max), nangles)?;
    }
    let angles = named(best.0);
    if show {
        let line = format!(
            "rotating brain by {angles}, final sse: {}\n",
            fmt_f(f64::from(best.1 as f32), 2, 2)
        );
        let _ = io.out.write_all(line.as_bytes());
        if snapshots && let Some(fp) = parms.fp.as_mut() {
            let _ = fp.write_all(line.as_bytes());
        }
    }
    let [alpha, beta, gamma] = best.0.map(|a| a as f32);
    coords::rotate(g, mris, alpha, beta, gamma);
    mris.status = old_status;
    parms.abs_norm = old_norm;
    let _ = writeln!(
        io.out,
        "MRISrigidBodyAlignGlobal() done {} min",
        fmt_f(minutes(&whole), 6, 2)
    );
    Ok(())
}

/// `MRISrigidBodyAlignVectorGlobal(mris, parms, min_degrees, max_degrees, nangles)`
/// (`utils/mrisurf_deform.cpp` lines 5080-5185): the surface oriented, then from `max_degrees` down
/// by halves to `min_degrees` (`double` radians) turned by each of `nangles + 1` angles a side
/// (z's outside, then y's, then x's) and put back; the turn whose several fields' error
/// ([`vector_correlation_error`]) is the lowest, when below the surface's own, taken before the
/// next level (`start_t` and `t` one on). With `DIAG_SHOW` on standard output the status at the
/// start, each level's `scanning <d> degree nbhd, min sse = <e>`, a line begun anew (`\r`) for each
/// of z's and y's angles, the best turn and the status; with `DIAG_WRITE` the log and snapshots.
#[allow(clippy::too_many_arguments)]
pub fn rigid_body_align_vector_global(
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
    let dwrite = g.gdiag & DIAG_WRITE != 0;
    let (min, max) = (radians(min_degrees), radians(max_degrees));
    // (FreeSurfer's loops never end, or never begin, on steps that are not above 0)
    if nangles < 1 || min.is_nan() || max.is_nan() || min <= 0.0 {
        let msg =
            format!("MRISrigidBodyAlignVectorGlobal: no angles to search ({nangles} a level)");
        log::error_exit(g, io.err, ERROR_BADPARM, &msg)?;
    }
    mp_slow::orient_surface(sg, mris);
    let old_status = mris.status;
    mris.status = MrisStatus::RIGID_BODY;
    if parms.start_t == 0 {
        log_status_out(g, sg, io, mris, parms)?;
        if dwrite {
            log_status(g, sg, io, mris, parms, true, 0.0, -1.0)?;
            if parms.write_iterations > 0 {
                write_snapshot(g, io, dir, mris, parms, 0)?;
            }
        }
    }
    let f2 = |x: f64| fmt_f(degrees(x), 2, 2);
    let plus2 = |x: f64| format_double("%+2.2f", degrees(x)).unwrap_or_default();
    let mut d = f64::from(max);
    while d >= f64::from(min) {
        let mut best = [0.0f64; 3];
        let mut min_sse = vector_correlation_error(g, io, mris, parms)?;
        let delta = 2.0 * d / f64::from(nangles as f32);
        if show {
            let _ = writeln!(
                io.out,
                "scanning {} degree nbhd, min sse = {}",
                f2(d),
                fmt_f(f64::from(min_sse as f32), 2, 2)
            );
        }
        let mut alpha = -d;
        while alpha <= d {
            let mut beta = -d;
            while beta <= d {
                if show {
                    let _ = write!(
                        io.out,
                        "\r({}, {}, {}), min @ ({}, {}, {}) = {}   ",
                        plus2(alpha),
                        plus2(beta),
                        plus2(-d),
                        f2(best[0]),
                        f2(best[1]),
                        f2(best[2]),
                        fmt_f(f64::from(min_sse as f32), 2, 1)
                    );
                }
                let mut gamma = -d;
                while gamma <= d {
                    positions::save_vertex_positions(g, io, mris, TMP_VERTICES)?;
                    coords::rotate(g, mris, alpha as f32, beta as f32, gamma as f32);
                    let sse = vector_correlation_error(g, io, mris, parms)?;
                    positions::restore_vertex_positions(g, io, mris, TMP_VERTICES)?;
                    if sse < min_sse {
                        best = [alpha, beta, gamma];
                        min_sse = sse;
                    }
                    gamma += delta;
                }
                beta += delta;
            }
            alpha += delta;
        }
        if show {
            let _ = writeln!(io.out);
        }
        if best.iter().any(|&a| !fzero(a)) {
            coords::rotate(g, mris, best[0] as f32, best[1] as f32, best[2] as f32);
            let sse = vector_correlation_error(g, io, mris, parms)?;
            let at = format!("({}, {}, {})", f2(best[0]), f2(best[1]), f2(best[2]));
            if show {
                let _ = writeln!(io.out, "min sse = {} at {at}", fmt_f(sse, 2, 2));
            }
            if dwrite && let Some(fp) = parms.fp.as_mut() {
                let sse = fmt_f(f64::from(sse as f32), 2, 2);
                let _ = writeln!(fp, "rotating brain by {at}, sse: {sse}");
            }
            parms.start_t += 1;
            parms.t += 1;
            level_status(g, sg, io, dir, mris, parms)?;
        }
        d /= 2.0;
    }
    mris.status = old_status;
    Ok(())
}
