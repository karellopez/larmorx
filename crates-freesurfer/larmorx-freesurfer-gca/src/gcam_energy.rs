// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The energies `mri_ca_register` minimises (track A's relay 64; wave 3.3): from gcamorph.cpp
//! `gcamLogLikelihoodEnergy` (2201), `gcamJacobianEnergy` (3713), `gcamSmoothnessEnergy` in its
//! compiled form (6231 and 6386, `FASTER_gcamSmoothnessEnergy` defined: `gcamSmoothnessEnergy_new`), `gcamLabelEnergy`
//! (8294), `different_neighbor_labels` (1759); from gca.cpp `GCAmahDist` (12848).
//!
//! Threads. FreeSurfer runs the log-likelihood and Jacobian sums as reproducible ROMP loops over
//! the morph's `x` (at most 128 consecutive ranges, each summed from 0, then the ranges' sums in
//! order: fs.surf's [`romp_partials`]), so their values do not depend on the thread count; here
//! the ranges run on the call's threads. The smoothness sum is a reproducible ROMP loop over groups
//! of `x` whose width depends on FreeSurfer's thread count (FS-1402): the port keeps one thread's
//! sum for any count; the label loop is serial.

use std::io::Write;
use std::sync::atomic::{AtomicBool, Ordering};

use larmorx_core::defects::{FS_1346, FS_1351};
use larmorx_core::math::Libm;
use larmorx_freesurfer_core::cscan::ERANGE;
use larmorx_freesurfer_core::cstd::fmt_f;
use larmorx_freesurfer_core::diag::{BUILD_ROOT, DIAG_SHOW};
use larmorx_freesurfer_core::globals::{Globals, gcam_call};
use larmorx_freesurfer_core::log::{self, ERROR_BADPARM, Fatal};
use larmorx_freesurfer_core::matrix::{MATRIX_REAL, matrix_alloc, matrix_multiply};
use larmorx_freesurfer_core::matrix_decomp::matrix_svd_inverse;
use larmorx_freesurfer_core::matrix_ops::{matrix_inverse, vector_dot};
use larmorx_freesurfer_core::ret::Ret;
use larmorx_freesurfer_core::sse;
use larmorx_freesurfer_core::team;
use larmorx_freesurfer_mri::mri::Mri;
use larmorx_freesurfer_surf::mp::{romp_partials, romp_total};
use larmorx_freesurfer_volume::cma::is_unknown;
use larmorx_freesurfer_volume::sample::{VolumeSampler, sample_volume_frame};

use crate::covar::{covariance_determinant, load_covariance_matrix};
use crate::gca::{Gc1d, Gca};
use crate::gcam::{GCAM_POSITION_INVALID, Gcam, gcam_compute_metric_properties};
use crate::gcam_init::gc_of;
use crate::gcam_option_terms::{gcam_area_energy, gcam_distance_energy, gcam_map_energy};
use crate::gcam_parms::GcamParms;
use crate::gcam_slabs::{Window, parts, parts_mut, slab_rounds};

/// `GCAM_IGNORE_LIKELIHOOD`, `GCAM_LABEL_NODE`, `GCAM_NEVER_USE_LIKELIHOOD` (`include/gcamorph.h`).
pub const GCAM_USE_LIKELIHOOD: i32 = 0x0000;
pub const GCAM_IGNORE_LIKELIHOOD: i32 = 0x0001;
pub const GCAM_LABEL_NODE: i32 = 0x0002;
pub const GCAM_BINARY_ZERO: i32 = 0x0004;
pub const GCAM_NEVER_USE_LIKELIHOOD: i32 = 0x0008;
pub const GCAM_IGNORE_DISTANCES: i32 = 0x0020;
pub const GCAM_DISCOUNT_LIKELIHOOD: i32 = 0x0040;

/// `MAX_EXP` (gcamorph.cpp 234).
pub const MAX_EXP: f64 = 200.0;

/// gcamorph.cpp's own `MIN_VAR` (`MIN_STD * MIN_STD`, `MIN_STD` 2.0: a `double`; gca.cpp's is 25).
pub const GCAM_MIN_VAR: f64 = 4.0;

/// `FZERO(x)`: `|x| < FLT_EPSILON` (`x` a `float` widened).
fn fzero(x: f64) -> bool {
    x.abs() < f64::from(f32::EPSILON)
}

/// A reproducible ROMP sum over `x` in `0..width` (FreeSurfer's `ROMP_for` at
/// `ROMP_level_assume_reproducible`): each of the ranges [`romp_partials`] gives is summed from 0
/// by `fast(x, &mut partial, &mut text)` for its `x` in order (on `threads` threads, a range per
/// task); a range where `fast` answers `false` (a value it cannot take without the program's
/// state) is summed again from 0 by `slow`, in order, on the calling thread. Then the ranges'
/// sums are added in order to 0, and the text each range printed is written in range order.
pub(crate) fn romp_sum_try(
    threads: usize,
    out: &mut dyn Write,
    width: i32,
    fast: impl Fn(i32, &mut f64, &mut String) -> bool + Sync,
    mut slow: impl FnMut(i32, &mut f64, &mut String) -> Result<(), Fatal>,
) -> Result<f64, Fatal> {
    let ranges = romp_partials(0, width);
    let run = |&(lo, hi): &(i32, i32)| {
        let (mut s, mut t) = (0.0f64, String::new());
        for x in lo..hi {
            if !fast(x, &mut s, &mut t) {
                return None;
            }
        }
        Some((s, t))
    };
    let nt = threads.clamp(1, 64).min(ranges.len().max(1));
    let parts: Vec<Option<(f64, String)>> = if nt <= 1 {
        ranges.iter().map(run).collect()
    } else {
        let per = ranges.len().div_ceil(nt);
        let run = &run;
        team::map(nt, ranges.chunks(per).collect(), |c| {
            c.iter().map(run).collect::<Vec<_>>()
        })
        .into_iter()
        .flatten()
        .collect()
    };
    let mut sums = Vec::with_capacity(parts.len());
    for (part, &(lo, hi)) in parts.into_iter().zip(&ranges) {
        let (s, t) = match part {
            Some(p) => p,
            None => {
                let (mut s, mut t) = (0.0f64, String::new());
                for x in lo..hi {
                    slow(x, &mut s, &mut t)?;
                }
                (s, t)
            }
        };
        if !t.is_empty() {
            let _ = out.write_all(t.as_bytes());
        }
        sums.push(s);
    }
    Ok(romp_total(0.0, &sums))
}

/// `different_neighbor_labels(ctx, label, gcam, x, y, z)`: how many nodes of the 3 x 3 x 3 block
/// around `(x, y, z)` (cut at the grid's faces; the centre included) have a label other than
/// `label`.
pub fn different_neighbor_labels(gcam: &Gcam, label: i32, x: i32, y: i32, z: i32) -> i32 {
    let (xlo, xhi) = ((x - 1).max(0), (x + 2).min(gcam.width));
    let (ylo, yhi) = ((y - 1).max(0), (y + 2).min(gcam.height));
    let (zlo, zhi) = ((z - 1).max(0), (z + 2).min(gcam.depth));
    let mut num = 0;
    for i in xlo..xhi {
        for j in ylo..yhi {
            for k in zlo..zhi {
                if gcam.node(i, j, k).label != label {
                    num += 1;
                }
            }
        }
    }
    num
}

/// The morph's node labels in one array (`x` slowest), read once per energy or term call (the
/// labels do not change inside one), for [`different_neighbor_labels`]'s test against 0 (relay 66:
/// speed only; a node's 264 bytes are not read 27 times).
pub(crate) struct NodeLabels {
    labels: Vec<i32>,
    w: i32,
    h: i32,
    d: i32,
}

impl NodeLabels {
    /// The labels of `gcam`'s nodes.
    pub(crate) fn new(gcam: &Gcam, threads: usize) -> NodeLabels {
        let mut labels = vec![0i32; gcam.nodes.len()];
        // the nodes read on the run's threads (relay 70; speed only)
        parts_mut(threads, &mut labels, 1, |first, part| {
            for (l, n) in part.iter_mut().zip(&gcam.nodes[first..]) {
                *l = n.label;
            }
        });
        NodeLabels {
            labels,
            w: gcam.width,
            h: gcam.height,
            d: gcam.depth,
        }
    }

    /// `different_neighbor_labels(gcam, label, x, y, z) == 0`: every node of the 3 x 3 x 3 block
    /// around `(x, y, z)` (cut at the grid's faces) has `label`.
    #[inline]
    pub(crate) fn uniform(&self, label: i32, x: i32, y: i32, z: i32) -> bool {
        let (xlo, xhi) = ((x - 1).max(0), (x + 2).min(self.w));
        let (ylo, yhi) = ((y - 1).max(0), (y + 2).min(self.h));
        let (zlo, zhi) = ((z - 1).max(0), (z + 2).min(self.d));
        if zhi <= zlo {
            return true;
        }
        let (h, d) = (self.h as usize, self.d as usize);
        for i in xlo..xhi {
            for j in ylo..yhi {
                let row = (i as usize * h + j as usize) * d;
                if self.labels[row + zlo as usize..row + zhi as usize]
                    .iter()
                    .any(|&l| l != label)
                {
                    return false;
                }
            }
        }
        true
    }
}

/// `GCAmahDist(gc, vals, ninputs)`: the squared Mahalanobis distance of `vals` from the class's
/// means. One input: `(v - mean)^2 / variance` in `float`; more: the covariance's `MatrixInverse`
/// (`singular covariance matrix!` ends the program), replaced by its `MatrixSVDInverse` (relay 71:
/// FreeSurfer computes both and keeps the second), then `VectorDot` of `means - vals` with the
/// inverse times it. FreeSurfer keeps these matrices in statics that its threads share (FS-1346:
/// several inputs on several threads race); here each call has its own.
pub fn gca_mah_dist(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    gc: &Gc1d,
    vals: &[f32],
    ninputs: i32,
) -> Result<f64, Fatal> {
    if ninputs == 1 {
        let v = sse::sub(vals[0], gc.means[0]);
        return Ok(f64::from(sse::div(sse::mul(v, v), gc.covars[0])));
    }
    let Some(m_cov) = load_covariance_matrix(g, out, err, &gc.covars, ninputs)? else {
        return Ok(0.0);
    };
    let mut v_vals =
        matrix_alloc(g, out, err, ninputs, 1, MATRIX_REAL)?.expect("a vector of the inputs");
    for (i, &v) in vals.iter().enumerate().take(ninputs as usize) {
        v_vals.set_relt(i as i32 + 1, 1, sse::sub(gc.means[i], v));
    }
    let Ret::New(mut inv) = matrix_inverse(g, out, err, Some(&m_cov), None)? else {
        log::error_exit(g, err, ERROR_BADPARM, "singular covariance matrix!")?;
        return Ok(0.0);
    };
    // then the inverse again from the singular value decomposition, over MatrixInverse's (where
    // the decomposition fails, MatrixInverse's stays)
    matrix_svd_inverse(g, out, err, &m_cov, Some(&mut inv))?;
    let prod = matrix_multiply(g, out, err, Some(&inv), Some(&v_vals), None)?
        .into_new()
        .expect("the product of a square matrix and a vector");
    Ok(f64::from(vector_dot(g, err, &v_vals, &prod)))
}

/// The smoothness energy's node terms of the columns `lo..hi` (and the debugging line of the node
/// at `gxyz`): each node's sum over its valid block nodes in FreeSurfer's order with SSE's NaNs, or
/// with `plain` and a window without position-invalid nodes, the plain operations first: each
/// gives the helpers' value unless it is a NaN, and a NaN anywhere reaches the node's sum, which is
/// then taken again with SSE's NaNs (relay 66: speed only; the unit test compares the two).
fn smoothness_chunk(
    gcam: &Gcam,
    lo: i32,
    hi: i32,
    (gx, gy, gz): (i32, i32, i32),
    plain: bool,
    fs1351: bool,
) -> (Vec<f64>, String, bool) {
    let (h, d) = (gcam.height, gcam.depth);
    let mut win = Window::new(gcam, lo, hi, |n| {
        [
            sse::sub64(n.x, n.origx) as f32,
            sse::sub64(n.y, n.origy) as f32,
            sse::sub64(n.z, n.origz) as f32,
        ]
    });
    // FS-1351: FreeSurfer leaves out the columns whose first node is position-invalid
    let dropped = win.rows_with_invalid_first(gcam, fs1351);
    let block = win.block();
    let rows = win.block_rows();
    let all = if plain { win.values() } else { None };
    let mut terms = Vec::with_capacity(((hi - lo) * h * d).max(0) as usize);
    let mut text = String::new();
    for x in lo..hi {
        for y in 0..h {
            for z in 0..d {
                let i = win.index(x, y, z);
                let Some(v) = win.get(i) else {
                    continue;
                };
                let fast = all.map(|vals| smoothness_sse_plain(vals, i, v, &rows));
                let (num, node_sse) = match fast {
                    Some(s) if !s.is_nan() => (26i32, s),
                    _ => {
                        let mut num = -1i32;
                        let mut node_sse = 0.0f64;
                        for &o in &block {
                            let Some(vn) = win.get(i.wrapping_add_signed(o)) else {
                                continue;
                            };
                            let dx = f64::from(sse::sub(vn[0], v[0]));
                            let dy = f64::from(sse::sub(vn[1], v[1]));
                            let dz = f64::from(sse::sub(vn[2], v[2]));
                            let error = sse::add64(
                                sse::add64(sse::mul64(dx, dx), sse::mul64(dy, dy)),
                                sse::mul64(dz, dz),
                            );
                            num += 1;
                            node_sse = sse::add64(node_sse, error);
                        }
                        (num, node_sse)
                    }
                };
                if num > 0 {
                    terms.push(sse::div64(node_sse, f64::from(num)));
                }
                if x == gx && y == gy && z == gz {
                    text.push_str(&format!(
                        "E_smoo: node({x},{y},{z}) smoothness sse {} ({num} nbrs)\n",
                        fmt_f(sse::div64(node_sse, f64::from(num)), 2, 3)
                    ));
                }
            }
        }
    }
    (terms, text, dropped)
}

/// `gcamSmoothnessEnergy`: the work below with its call counted, as gcamorph.h's `gcamSmoothnessEnergy_nCalls` and
/// `gcamSmoothnessEnergy_tsec` count it (`mri_ca_register` prints them; relay 68 of track A).
pub fn gcam_smoothness_energy(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    gcam: &Gcam,
) -> f64 {
    let calls_t = std::time::Instant::now();
    let r = gcam_smoothness_energy_work(g, out, err, gcam);
    g.gcam_calls.add(gcam_call::SMOOTHNESS_ENERGY, calls_t);
    r
}

/// `gcamSmoothnessEnergy(gcam, mri)` (`FASTER_gcamSmoothnessEnergy`, defined in
/// `faster_variants.h`: `gcamSmoothnessEnergy_new`): each node's displacement (current minus
/// original position, in `double`) stored as `float`; for each node not position-invalid, the
/// mean over its 26 neighbours (indices clamped to the grid, so a node on a face counts itself
/// for the missing ones; position-invalid ones skipped) of the squared difference of the `float`
/// displacements (each difference in `float`, widened, squared and summed in `double`), summed
/// over the nodes in `x`, `y`, `z` order (one thread's sum, FS-1402: FreeSurfer splits the sum
/// in groups of `x` that depend on its thread count). A grid narrower than 4 prints
/// `<file>:6437 width:<w> too small for parallelism` on standard error once per process. With
/// `Gx`, `Gy`, `Gz` at a node, `E_smoo: node(<x>,<y>,<z>) smoothness sse <s> (<n> nbrs)` on
/// standard output.
fn gcam_smoothness_energy_work(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    gcam: &Gcam,
) -> f64 {
    let w = gcam.width;
    if w < 4 && !g.gcam_smooth_width_reported {
        g.gcam_smooth_width_reported = true;
        let _ = writeln!(
            err,
            "{BUILD_ROOT}/utils/gcamorph.cpp:6437 width:{w} too small for parallelism"
        );
    }
    // FreeSurfer's buffer: the displacements in `float` of a chunk's columns, padded with the
    // clamped neighbours' (gcam_slabs::Window); each node's term from its 27 block nodes
    let (gx, gy, gz) = (g.gx, g.gy, g.gz);
    let reproduce = g.notices.reproduce();
    let work = |gcam: &&Gcam, lo: i32, hi: i32| -> (Vec<f64>, String, bool) {
        smoothness_chunk(gcam, lo, hi, (gx, gy, gz), true, reproduce)
    };
    // one stride of every x: one ROMP range summed from 0, then added to 0
    let mut partial = 0.0f64;
    let mut dropped = false;
    let mut view: &Gcam = gcam;
    slab_rounds(
        g.threads,
        w,
        &mut view,
        work,
        |_, _, _, (terms, text, d)| {
            if !text.is_empty() {
                let _ = out.write_all(text.as_bytes());
            }
            for t in terms {
                partial = sse::add64(partial, t);
            }
            dropped |= d;
        },
    );
    if dropped {
        g.notices.add(
            &FS_1351,
            "the smoothness energy: FreeSurfer leaves out every node of a column whose first node (z = 0) has an invalid position",
        );
    }
    romp_total(0.0, &[partial])
}

/// A node's smoothness sum over its 27 block nodes (all valid: the centre gives 0, so 26 count)
/// in plain operations: the `float` differences widened, `(dx^2 + dy^2) + dz^2` added in the
/// block's order. Not a NaN: the bits of the helpers' sum.
#[inline]
fn smoothness_sse_plain(vals: &[[f32; 3]], i: usize, v: [f32; 3], rows: &[isize; 9]) -> f64 {
    let mut s = 0.0f64;
    for &r in rows {
        for vn in &vals[i.wrapping_add_signed(r)..][..3] {
            let dx = f64::from(vn[0] - v[0]);
            let dy = f64::from(vn[1] - v[1]);
            let dz = f64::from(vn[2] - v[2]);
            s += (dx * dx + dy * dy) + dz * dz;
        }
    }
    s
}

/// One area's term of the Jacobian energy: `log(1 + exp(-exp_k * area / orig_area))`, or
/// `over` when the exponent passes `MAX_EXP` (0 for the first area, `MAX_EXP` for the second:
/// FreeSurfer's two branches differ).
fn jacobian_term(
    libm: &Libm,
    area: f32,
    orig: f32,
    exp_k: f64,
    over: f64,
    uflow: &AtomicBool,
) -> f64 {
    // `gcamn->area1 / gcamn->orig_area1`: a `float` division (`divss` in the official build),
    // then widened (relay 66: the port divided in `double`; the probe's checks before it did not
    // reveal it, GCAMregister's small case did)
    let ratio = f64::from(sse::div(area, orig));
    let exponent = sse::mul64(-exp_k, ratio);
    if exponent > MAX_EXP {
        over
    } else {
        libm.log(sse::add64(1.0, exp_errno(libm, exponent, uflow)))
    }
}

/// `exp(x)`, noting in `uflow` when the C library would set `errno` to `ERANGE` (glibc's `exp`
/// does when a finite argument gives 0 or infinity; relay 71: FreeSurfer's later error messages
/// print it).
pub fn exp_errno(libm: &Libm, x: f64, uflow: &AtomicBool) -> f64 {
    let e = libm.exp(x);
    if x.is_finite() && (e == 0.0 || e.is_infinite()) {
        uflow.store(true, Ordering::Relaxed);
    }
    e
}

/// `gcamJacobianEnergy`: the work below with its call counted, as gcamorph.h's `gcamJacobianEnergy_nCalls` and
/// `gcamJacobianEnergy_tsec` count it (`mri_ca_register` prints them; relay 68 of track A).
pub fn gcam_jacobian_energy(
    g: &Globals,
    out: &mut dyn Write,
    gcam: &Gcam,
    mri: Option<&Mri>,
) -> f64 {
    gcam_jacobian_energy_flag(g, out, gcam, mri).0
}

/// [`gcam_jacobian_energy`], then `errno` set to `ERANGE` when one of its `exp`s would have set it
/// (relay 71: on several threads FreeSurfer's `errno` is the main thread's, set only when an
/// underflow fell in its columns; here the one-thread answer for any thread count).
pub fn gcam_jacobian_energy_errno(
    g: &mut Globals,
    out: &mut dyn Write,
    gcam: &Gcam,
    mri: Option<&Mri>,
) -> f64 {
    let (r, uflow) = gcam_jacobian_energy_flag(g, out, gcam, mri);
    if uflow {
        g.errno = ERANGE;
    }
    r
}

fn gcam_jacobian_energy_flag(
    g: &Globals,
    out: &mut dyn Write,
    gcam: &Gcam,
    mri: Option<&Mri>,
) -> (f64, bool) {
    let calls_t = std::time::Instant::now();
    let uflow = AtomicBool::new(false);
    let r = gcam_jacobian_energy_work(g, out, gcam, mri, &uflow);
    g.gcam_calls.add(gcam_call::JACOBIAN_ENERGY, calls_t);
    (r, uflow.into_inner())
}

/// `gcamJacobianEnergy(gcam, mri)`: for each valid node, for each of its two areas whose original
/// area is not 0 (`FZERO`), `log(1 + exp(-exp_k * area / orig_area))` times the volume's slice
/// thickness (1 without a volume); an exponent above `MAX_EXP` gives 0 for the first area and
/// `MAX_EXP` for the second. A reproducible sum over `x` ([`romp_sum`]). With `Gx`, `Gy`, `Gz` at
/// a node, `E_jaco: node(<x>,<y>,<z>): area1=<a>, error=<e>` (and `area2=`) on standard output.
fn gcam_jacobian_energy_work(
    g: &Globals,
    out: &mut dyn Write,
    gcam: &Gcam,
    mri: Option<&Mri>,
    uflow: &AtomicBool,
) -> f64 {
    let thick = mri.map_or(1.0, |m| f64::from(m.thick));
    let libm = Libm::quiet(g.mode());
    let (gx, gy, gz) = (g.gx, g.gy, g.gz);
    let column = |i: i32, s: &mut f64, text: &mut String| {
        for j in 0..gcam.height {
            for k in 0..gcam.depth {
                let n = gcam.node(i, j, k);
                if n.invalid != 0 {
                    continue;
                }
                for (area, orig, over, name) in [
                    (n.area1, n.orig_area1, 0.0, "area1"),
                    (n.area2, n.orig_area2, MAX_EXP, "area2"),
                ] {
                    if fzero(f64::from(orig)) {
                        continue;
                    }
                    let delta = jacobian_term(&libm, area, orig, gcam.exp_k, over, uflow);
                    *s = sse::add64(*s, sse::mul64(delta, thick));
                    if i == gx && j == gy && k == gz {
                        text.push_str(&format!(
                            "E_jaco: node({i},{j},{k}): {name}={}, error={}\n",
                            fmt_f(f64::from(area), 2, 4),
                            fmt_f(delta, 2, 3)
                        ));
                    }
                }
            }
        }
    };
    let fast = |i: i32, s: &mut f64, t: &mut String| {
        column(i, s, t);
        true
    };
    romp_sum_try(g.threads, out, gcam.width, fast, |_, _, _| Ok(()))
        .expect("the Jacobian energy takes every value itself")
}

/// `gcamLabelEnergy(gcam, mri, label_dist)`: the sum in `float` of `|label_dist|` over the nodes
/// with `GCAM_LABEL_NODE` set that are not position-invalid (serial).
pub fn gcam_label_energy(gcam: &Gcam) -> f64 {
    gcam_label_energy_threads(gcam, 1)
}

/// [`gcam_label_energy`] with the nodes scanned on `threads` threads, each part keeping its label
/// nodes' terms in order, then summed in node order on one thread (relay 70; the same `float` sum).
pub fn gcam_label_energy_threads(gcam: &Gcam, threads: usize) -> f64 {
    let terms = parts(threads, &gcam.nodes, 1, |_, part| {
        part.iter()
            .filter(|n| n.status & GCAM_LABEL_NODE != 0 && n.invalid != GCAM_POSITION_INVALID)
            .map(|n| n.label_dist.abs())
            .collect::<Vec<f32>>()
    });
    let mut s = 0.0f32;
    for t in terms.iter().flatten() {
        s = sse::add(s, *t);
    }
    f64::from(s)
}

/// One node's log-likelihood term (`None` for a node the energy skips): the input's value `v`
/// at the node's position, then with a class `(v - mean)^2 / variance` (`float`) plus the log of
/// the variance, without one `v^2` (`float`) over gcamorph.cpp's `MIN_VAR` (4, in `double`). The
/// value comes from `sample`
/// (`load_vals`: the position narrowed to `float`, `MRIsampleVolumeFrame`, narrowed to `float`).
#[allow(clippy::too_many_arguments)]
#[inline]
fn ll_node(
    libm: &Libm,
    gcam: &Gcam,
    labels: &NodeLabels,
    gca: &Gca,
    x: i32,
    y: i32,
    z: i32,
    mut sample: impl FnMut(f64, f64, f64) -> Option<f64>,
) -> Option<Option<(f64, f32)>> {
    let n = gcam.node(x, y, z);
    if n.invalid == GCAM_POSITION_INVALID
        || n.status & (GCAM_IGNORE_LIKELIHOOD | GCAM_NEVER_USE_LIKELIHOOD) != 0
        || (is_unknown(n.label) && labels.uniform(n.label, x, y, z))
    {
        return Some(None);
    }
    let (px, py, pz) = (n.x as f32, n.y as f32, n.z as f32);
    let v = sample(f64::from(px), f64::from(py), f64::from(pz))? as f32;
    let error = match n.gc {
        Some(r) => {
            let gc = gc_of(gca, r);
            let d = sse::sub(v, gc.means[0]);
            let dist = f64::from(sse::div(sse::mul(d, d), gc.covars[0]));
            sse::add64(dist, libm.log(f64::from(gc.covars[0])))
        }
        None => sse::div64(f64::from(sse::mul(v, v)), GCAM_MIN_VAR),
    };
    Some(Some((error, v)))
}

/// `E_like: ...`, the debugging line of the node at `Gx`, `Gy`, `Gz`.
fn ll_text(gcam: &Gcam, gca: &Gca, x: i32, y: i32, z: i32, v: f32) -> String {
    let n = gcam.node(x, y, z);
    let (m, sd) = n.gc.map_or((0.0, 0.0), |r| {
        let gc = gc_of(gca, r);
        (f64::from(gc.means[0]), f64::from(gc.covars[0]).sqrt())
    });
    format!(
        "E_like: node({x},{y},{z}) -> ({},{},{}), target={}+-{}, val={}\n",
        fmt_f(n.x, 2, 1),
        fmt_f(n.y, 2, 1),
        fmt_f(n.z, 2, 1),
        fmt_f(m, 2, 1),
        fmt_f(sd, 2, 1),
        fmt_f(f64::from(v), 2, 1)
    )
}

/// `gcamLogLikelihoodEnergy`: the work below with its call counted, as gcamorph.h's `gcamLogLikelihoodEnergy_nCalls` and
/// `gcamLogLikelihoodEnergy_tsec` count it (`mri_ca_register` prints them; relay 68 of track A).
pub fn gcam_log_likelihood_energy(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    gcam: &Gcam,
    gca: &Gca,
    mri: &Mri,
) -> Result<f64, Fatal> {
    let calls_t = std::time::Instant::now();
    let r = gcam_log_likelihood_energy_work(g, out, err, gcam, gca, mri)?;
    g.gcam_calls.add(gcam_call::LL_ENERGY, calls_t);
    Ok(r)
}

/// `gcamLogLikelihoodEnergy(gcam, mri)`: for each node not position-invalid, not ignoring the
/// likelihood (`GCAM_IGNORE_LIKELIHOOD`, `GCAM_NEVER_USE_LIKELIHOOD`), and not an unknown label
/// whose whole 3 x 3 x 3 block shares its label: [`ll_node`]'s term. A reproducible sum over `x`
/// ([`romp_sum_try`]; an input of bytes, shorts, ints or floats is read straight from its buffer on
/// the threads, fs.volume's [`VolumeSampler`]). With `Gx`, `Gy`, `Gz` at a node, `E_like: node(<x>,<y>,<z>) ->
/// (<x>,<y>,<z>), target=<m>+-<s>, val=<v>` on standard output. One input only (FreeSurfer's
/// `GCAmahDist` of several inputs keeps its matrices in statics shared by the threads: not ported
/// yet).
fn gcam_log_likelihood_energy_work(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    gcam: &Gcam,
    gca: &Gca,
    mri: &Mri,
) -> Result<f64, Fatal> {
    if gcam.ninputs != 1 {
        return ll_energy_inputs(g, out, err, gcam, gca, mri);
    }
    let libm = Libm::quiet(g.mode());
    let (gx, gy, gz) = (g.gx, g.gy, g.gz);
    let bytes = VolumeSampler::new(mri);
    let labels = NodeLabels::new(gcam, g.threads);
    let labels = &labels;
    let fast = |x: i32, s: &mut f64, t: &mut String| -> bool {
        let Some(b) = bytes else {
            return false;
        };
        let sample = |px: f64, py: f64, pz: f64| b.try_sample(mri, px, py, pz, 0);
        for y in 0..gcam.height {
            for z in 0..gcam.depth {
                match ll_node(&libm, gcam, labels, gca, x, y, z, sample) {
                    None => return false,
                    Some(None) => {}
                    Some(Some((e, v))) => {
                        if x == gx && y == gy && z == gz {
                            t.push_str(&ll_text(gcam, gca, x, y, z, v));
                        }
                        *s = sse::add64(*s, e);
                    }
                }
            }
        }
        true
    };
    let threads = g.threads;
    let slow = |x: i32, s: &mut f64, t: &mut String| -> Result<(), Fatal> {
        for y in 0..gcam.height {
            for z in 0..gcam.depth {
                let sample = |px: f64, py: f64, pz: f64| {
                    let mut v = 0.0f64;
                    sample_volume_frame(g, err, mri, px, py, pz, 0, &mut v);
                    Some(v)
                };
                if let Some(Some((e, v))) = ll_node(&libm, gcam, labels, gca, x, y, z, sample) {
                    if x == gx && y == gy && z == gz {
                        t.push_str(&ll_text(gcam, gca, x, y, z, v));
                    }
                    *s = sse::add64(*s, e);
                }
            }
        }
        Ok(())
    };
    romp_sum_try(threads, out, gcam.width, fast, slow)
}

/// [`gcam_log_likelihood_energy_work`] of several inputs (relay 71): each node's inputs sampled
/// (`load_vals`: each frame's trilinear value at the node's position as `float`s), its error
/// `GCAmahDist` plus the log of its class's covariance determinant (without a class, each input's
/// square over `MIN_VAR` summed from 0), summed as the one-input sum is, on the calling thread
/// (FreeSurfer's statics in `GCAmahDist` race on several threads, FS-1346: one answer here, its
/// one-thread one). The debugging line shows the first input's mean and value and the square root
/// of the determinant.
fn ll_energy_inputs(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    gcam: &Gcam,
    gca: &Gca,
    mri: &Mri,
) -> Result<f64, Fatal> {
    let libm = Libm::quiet(g.mode());
    let (gx, gy, gz) = (g.gx, g.gy, g.gz);
    let ninputs = gcam.ninputs;
    if g.threads > 1 {
        g.notices.add(
            &FS_1346,
            format!(
                "the log-likelihood energy of {ninputs} inputs on {} threads: FreeSurfer's distances share their matrices between the threads (its result varies from run to run); the one-thread result",
                g.threads
            ),
        );
    }
    let labels = NodeLabels::new(gcam, g.threads);
    let labels = &labels;
    let threads = g.threads;
    let fast = |_: i32, _: &mut f64, _: &mut String| -> bool { false };
    let slow = |x: i32, s: &mut f64, t: &mut String| -> Result<(), Fatal> {
        let mut vals = vec![0f32; ninputs.max(0) as usize];
        for y in 0..gcam.height {
            for z in 0..gcam.depth {
                let n = gcam.node(x, y, z);
                if n.invalid == GCAM_POSITION_INVALID
                    || n.status & (GCAM_IGNORE_LIKELIHOOD | GCAM_NEVER_USE_LIKELIHOOD) != 0
                    || (is_unknown(n.label) && labels.uniform(n.label, x, y, z))
                {
                    continue;
                }
                let (px, py, pz) = (n.x as f32, n.y as f32, n.z as f32);
                for (k, v) in vals.iter_mut().enumerate() {
                    let mut d = 0.0f64;
                    sample_volume_frame(
                        g,
                        err,
                        mri,
                        f64::from(px),
                        f64::from(py),
                        f64::from(pz),
                        k as i32,
                        &mut d,
                    );
                    *v = d as f32;
                }
                let mut said = Vec::new();
                let error = match n.gc {
                    Some(r) => {
                        let gc = gc_of(gca, r);
                        let dist = gca_mah_dist(g, &mut said, err, gc, &vals, ninputs)?;
                        let det = covariance_determinant(g, &mut said, err, &gc.covars, ninputs)?;
                        sse::add64(dist, libm.log(det))
                    }
                    None => {
                        let mut e = 0.0f64;
                        for &v in &vals {
                            e = sse::add64(e, sse::div64(f64::from(sse::mul(v, v)), GCAM_MIN_VAR));
                        }
                        e
                    }
                };
                t.push_str(&String::from_utf8_lossy(&said));
                if x == gx && y == gy && z == gz {
                    let (m, sd) = match n.gc {
                        Some(r) => {
                            let mut said = Vec::new();
                            let d = covariance_determinant(
                                g,
                                &mut said,
                                err,
                                &gc_of(gca, r).covars,
                                ninputs,
                            )?;
                            t.push_str(&String::from_utf8_lossy(&said));
                            (f64::from(gc_of(gca, r).means[0]), d.sqrt())
                        }
                        None => (0.0, 0.0),
                    };
                    t.push_str(&format!(
                        "E_like: node({x},{y},{z}) -> ({},{},{}), target={}+-{}, val={}\n",
                        fmt_f(n.x, 2, 1),
                        fmt_f(n.y, 2, 1),
                        fmt_f(n.z, 2, 1),
                        fmt_f(m, 2, 1),
                        fmt_f(sd, 2, 1),
                        fmt_f(f64::from(vals[0]), 2, 1)
                    ));
                }
                *s = sse::add64(*s, error);
            }
        }
        Ok(())
    };
    romp_sum_try(threads, out, gcam.width, fast, slow)
}

/// `check_gcam(gcam)`: `gcam dimensions invalid - (<w>, <h>, <d>)` on standard output when an
/// extent's magnitude passes 10000.
pub fn check_gcam(out: &mut dyn Write, gcam: &Gcam) {
    if gcam.width.unsigned_abs() > 10000
        || gcam.height.unsigned_abs() > 10000
        || gcam.depth.unsigned_abs() > 10000
    {
        let _ = writeln!(
            out,
            "gcam dimensions invalid - ({}, {}, {})",
            gcam.width, gcam.height, gcam.depth
        );
    }
}

/// `DZERO(x)` (`include/macros.h`): `|x| < 1e-15`.
fn dzero(x: f64) -> bool {
    x.abs() < 1e-15
}

/// `gcamComputeSSE(gcam, mri, parms)`: the metric properties first, then the weighted energies
/// whose coefficients are not 0 (`DZERO`): the log likelihood (the larger of `l_log_likelihood`
/// and `l_likelihood`), the label energy, those of `-map` and `-dist`, the Jacobian energy, that of
/// `-area` ([`crate::gcam_option_terms`]), the smoothness energy; their sum in FreeSurfer's order. With
/// `DIAG_SHOW`, the terms' line on standard output. The terms no option of `mri_ca_register` weighs
/// (multiscale, distance transform, binary, area intensity, expansion, area smoothness, local
/// smoothness, spring, elastic) end the program as not ported.
#[allow(clippy::too_many_arguments)]
pub fn gcam_compute_sse(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    env: &larmorx_freesurfer_core::run::Environment,
    gcam: &mut Gcam,
    gca: &Gca,
    mri: &Mri,
    parms: &GcamParms,
) -> Result<f64, Fatal> {
    for (c, name) in [
        (parms.l_area_intensity, "l_area_intensity"),
        (parms.l_multiscale, "l_multiscale"),
        (parms.l_dtrans, "l_dtrans"),
        (parms.l_binary, "l_binary"),
        (parms.l_expansion, "l_expansion"),
        (parms.l_area_smoothness, "l_area_smoothness"),
        (parms.l_lsmoothness, "l_lsmoothness"),
        (parms.l_spring, "l_spring"),
        (parms.l_elastic, "l_elastic"),
    ] {
        if !dzero(c) {
            let msg = format!("gcamComputeSSE: the {name} term is not ported yet (larmorx)");
            log::error_exit(g, err, ERROR_BADPARM, &msg)?;
        }
    }
    let nvox = f64::from(gcam.width * gcam.height * gcam.depth);
    check_gcam(out, gcam);
    gcam_compute_metric_properties(g, out, err, env, gcam)?;
    check_gcam(out, gcam);
    let mut l_sse = 0.0;
    if !dzero(parms.l_log_likelihood) || !dzero(parms.l_likelihood) {
        let e = gcam_log_likelihood_energy(g, out, err, gcam, gca, mri)?;
        l_sse = sse::mul64(parms.l_log_likelihood.max(parms.l_likelihood), e);
    }
    check_gcam(out, gcam);
    let mut label_sse = 0.0;
    if !dzero(parms.l_label) {
        // gcamLabelEnergy counts its calls (gcamorph.h's gcamLabelEnergy_nCalls; relay 68)
        let calls_t = std::time::Instant::now();
        let e = gcam_label_energy_threads(gcam, g.threads);
        g.gcam_calls.add(gcam_call::LABEL_ENERGY, calls_t);
        label_sse = sse::mul64(parms.l_label, e);
    }
    check_gcam(out, gcam);
    let mut map_sse = 0.0;
    if !dzero(parms.l_map) {
        let e = gcam_map_energy(g, out, err, gcam, gca, mri)?;
        map_sse = sse::mul64(parms.l_map, e);
    }
    let mut d_sse = 0.0;
    if !dzero(parms.l_distance) {
        d_sse = sse::mul64(parms.l_distance, gcam_distance_energy(g, out, gcam));
    }
    let mut j_sse = 0.0;
    if !dzero(parms.l_jacobian) {
        j_sse = sse::mul64(
            parms.l_jacobian,
            gcam_jacobian_energy_errno(g, out, gcam, Some(mri)),
        );
    }
    let mut a_sse = 0.0;
    if !dzero(parms.l_area) {
        a_sse = sse::mul64(parms.l_area, gcam_area_energy(g, out, gcam));
    }
    let mut s_sse = 0.0;
    if !dzero(parms.l_smoothness) {
        s_sse = sse::mul64(
            parms.l_smoothness,
            gcam_smoothness_energy(g, out, err, gcam),
        );
    }
    if g.gdiag & DIAG_SHOW != 0 {
        let mut line = String::from("\t");
        if !dzero(parms.l_map) {
            line += &format!("map_sse = {} ", fmt_f(sse::div64(map_sse, nvox), 2, 2));
        }
        if !dzero(parms.l_log_likelihood) {
            line += &format!("l_rms = {} ", fmt_f(sse::div64(l_sse, nvox).sqrt(), 2, 2));
        }
        if !dzero(parms.l_distance) {
            line += &format!("d_sse = {} ", fmt_f(sse::div64(d_sse, nvox), 2, 2));
        }
        if !dzero(parms.l_jacobian) {
            line += &format!("j_rms = {} ", fmt_f(sse::div64(j_sse, nvox).sqrt(), 2, 4));
        }
        if !dzero(parms.l_smoothness) {
            line += &format!("s_rms = {} ", fmt_f(sse::div64(s_sse, nvox).sqrt(), 2, 4));
        }
        if !dzero(parms.l_area) {
            line += &format!("a_sse = {} ", fmt_f(sse::div64(a_sse, nvox), 2, 2));
        }
        let _ = writeln!(out, "{line}");
    }
    // spring + area_intensity + binary + l + ms + s + j + d + a + label + map + exp + dtrans +
    // elastic, from the left (the terms not ported are 0)
    let mut total = sse::add64(0.0, 0.0);
    total = sse::add64(total, 0.0);
    total = sse::add64(total, l_sse);
    total = sse::add64(total, 0.0);
    total = sse::add64(total, s_sse);
    total = sse::add64(total, j_sse);
    total = sse::add64(total, d_sse);
    total = sse::add64(total, a_sse);
    total = sse::add64(total, label_sse);
    total = sse::add64(total, map_sse);
    total = sse::add64(total, 0.0);
    total = sse::add64(total, 0.0);
    total = sse::add64(total, 0.0);
    Ok(total)
}

#[cfg(test)]
mod tests {
    use super::*;
    use larmorx_core::defects::UpstreamDefects;

    use crate::gcam::gcam_alloc;

    /// The smoothness energy's plain path (relay 66) gives the bits of FreeSurfer's loop with
    /// SSE's NaNs on every node: finite displacements, a quiet and a signalling NaN with payloads
    /// and both infinities (built from their bits), on the faces and inside, and a debugging node.
    #[test]
    fn smoothness_plain_path_gives_the_sse_bits() {
        let mut g = Globals::new(UpstreamDefects::Reproduce);
        let mut gc = gcam_alloc(&mut g, &mut Vec::new(), 9, 6, 5).unwrap();
        let mut k = 7u64;
        for (i, n) in gc.nodes.iter_mut().enumerate() {
            k = k
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            let r = |s: u32| ((k >> s) % 2048) as f64 / 1024.0 - 1.0;
            n.origx = (i % 7) as f64;
            n.origy = (i % 5) as f64;
            n.origz = (i % 3) as f64;
            n.x = n.origx + r(33);
            n.y = n.origy + r(44);
            n.z = n.origz + r(52);
        }
        let specials = [
            (3usize, f64::from_bits(0x7ff8_0000_0000_1234)),
            (40, f64::from_bits(0xfff4_0000_0000_0042)),
            (77, f64::from_bits(0x7ff0_0000_0000_0000)),
            (78, f64::from_bits(0xfff0_0000_0000_0000)),
            (200, f64::from_bits(0x7ff0_0000_0000_0000)),
        ];
        for (i, v) in specials {
            gc.nodes[i].y = v;
        }
        let gxyz = (4, 2, 1);
        let (want, want_text, _) = smoothness_chunk(&gc, 0, gc.width, gxyz, false, false);
        for (lo, hi) in [(0, 9), (0, 4), (4, 9), (2, 7)] {
            let (got, got_text, _) = smoothness_chunk(&gc, lo, hi, gxyz, true, false);
            let (want, want_text) = if (lo, hi) == (0, 9) {
                (want.clone(), want_text.clone())
            } else {
                let (w, t, _) = smoothness_chunk(&gc, lo, hi, gxyz, false, false);
                (w, t)
            };
            let bits = |v: &[f64]| v.iter().map(|x| x.to_bits()).collect::<Vec<_>>();
            assert_eq!(bits(&got), bits(&want), "columns {lo}..{hi}");
            assert_eq!(got_text, want_text, "columns {lo}..{hi}");
        }
        assert!(want.iter().any(|x| x.is_nan()) && want.iter().any(|x| x.is_finite()));
        assert!(want_text.starts_with("E_smoo: node(4,2,1)"));
    }
}
