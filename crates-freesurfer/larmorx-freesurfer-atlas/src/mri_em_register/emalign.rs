// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The EM alignment `mri_em_register` runs after each search (`utils/mrimorph.cpp` 6255-6315 and
//! 6684-6745, `MRIemAlign` and `mriQuasiNewtonEMAlignPyramidLevel`, with the functional and its
//! gradient, 6061-6230, `computeEMAlignmentErrorFunctional` and `computeEMAlignmentGradient`; the
//! step function `dfp_em_step_func`, the user callback `showTran`, the log file `openLogFile` and
//! `logIntegration`, `MatrixPrintHires` and `mriOrthonormalizeTransform`; queue items 3.3-12 and
//! 3.3-13).
//!
//! The matrix's first three rows are minimized by `OpenDFPMin` (FreeSurfer's L-BFGS,
//! `fs.core`'s [`open_dfp_min`]) of minus the samples' mean log probability, in passes while a
//! pass improves it by more than the tolerance (at most six). FreeSurfer computes the gradient
//! on one thread; here each sample's term is computed on the run's threads and the terms are added
//! in the samples' order on one thread (the same bits for any thread count).

use std::cell::RefCell;
use std::fs::File;
use std::io::Write;

use larmorx_core::cfmt;
use larmorx_freesurfer_core::affine::{AffineMatrix, AffineVector, affine_mv, set_affine_vector};
use larmorx_freesurfer_core::fs_vnl::FsFunctions;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::{self, ERROR_NOFILE, Fatal};
use larmorx_freesurfer_core::matrix::{MATRIX_REAL, Matrix, dot_float, matrix_alloc, rows4x4};
use larmorx_freesurfer_core::matrix_ops::matrix_print;
use larmorx_freesurfer_core::numerics::open_dfp_min;
use larmorx_freesurfer_core::sse;
use larmorx_freesurfer_core::team;
use larmorx_freesurfer_gca::covar::load_inverse_covariance_matrix;
use larmorx_freesurfer_gca::gca::{Gc1d, Gca};
use larmorx_freesurfer_gca::samples::{
    GcaSample, LogProbability, VoxelReader, gca_find_source_gc, prior_to_source_matrix,
    prior_to_source_voxel_float,
};
use larmorx_freesurfer_mri::mri::Mri;
use larmorx_freesurfer_volume::deriv::sample_volume_gradient_frame;

use super::main::{Parms, Run, cf, inverse};

/// A stream shared by `OpenDFPMin` and the callbacks it runs (one standard output, in order).
pub struct Shared<'c, 'w>(pub &'c RefCell<&'w mut dyn Write>);

impl Write for Shared<'_, '_> {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        self.0.borrow_mut().write(b)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.0.borrow_mut().flush()
    }
}

/// `MatrixPrintHires(stdout, mat)` (the same output as `MatrixPrint` with 5 decimals: `% 2.5f`,
/// two spaces between, `;` after each row).
pub fn print_hires(g: &mut Globals, r: &mut Run, m: &Matrix) {
    let mut sink: Vec<u8> = Vec::new();
    let mut none = std::io::sink();
    matrix_print(g, Some(&mut sink), &mut none, r.err, Some(m), 5);
    let _ = r.out.write_all(&sink);
    // `MatrixPrintHires` ends with `fflush(stdout)`: a crash after it keeps the matrix
    let _ = r.out.flush();
}

/// `openLogFile(parms)`: with `DIAG_WRITE` and no log open, `<base_name>.log` created (the first
/// time step) or appended to (later ones), its header lines; then the parameters on standard
/// output.
pub fn open_log_file(g: &mut Globals, r: &mut Run, parms: &mut Parms) -> Result<(), Fatal> {
    let fz = |v: f64| v.abs() < f64::from(f32::EPSILON);
    if parms.log.is_none() {
        let fname = format!("{}.log", parms.base_name);
        let path = match r.dir {
            Some(d) => d.join(&fname),
            None => std::path::PathBuf::from(&fname),
        };
        let f = if parms.start_t == 0 {
            File::create(&path)
        } else {
            std::fs::OpenOptions::new()
                .append(true)
                .create(true)
                .open(&path)
        };
        match f {
            Ok(f) => parms.log = Some(f),
            Err(e) => {
                g.errno = larmorx_freesurfer_core::log::errno_of(&e).unwrap_or(0);
                log::error_exit(
                    g,
                    r.err,
                    ERROR_NOFILE,
                    &format!("{}: could not open log file {fname}", g.progname),
                )?;
            }
        }
        let mut s = String::new();
        s.push_str(&format!(
            "dt={}, momentum={}, tol={}, niteratons={}\n",
            cfmt::e(parms.dt, 2),
            cfmt::f(parms.momentum, 2),
            cfmt::e(parms.tol, 2),
            parms.niterations
        ));
        for (v, name) in [
            (parms.l_intensity, "l_intensity = "),
            (parms.l_priors, "l_priors = "),
            (parms.l_dist, "l_dist = "),
            (parms.l_compression, "l_compression = "),
            (parms.l_area, "l_area = "),
            (parms.l_nlarea, "l_nlarea = "),
            (parms.l_nldist, "l_nldist = "),
            (f64::from(parms.sigma), "sigma   = "),
        ] {
            if !fz(v) {
                s.push_str(&format!("{name}{}\n", cfmt::f(v, 4)));
            }
        }
        if !fz(parms.exp_k) {
            s.push_str(&format!("exp k   = {}\n", cfmt::f(parms.exp_k, 1)));
        }
        if let Some(f) = parms.log.as_mut() {
            let _ = f.write_all(s.as_bytes());
            let _ = f.flush();
        }
    }
    let _ = writeln!(
        r.out,
        "dt = {}, momentum={}, tol={}",
        cfmt::e(parms.dt, 2),
        cfmt::f(parms.momentum, 2),
        cfmt::e(parms.tol, 2)
    );
    if !fz(parms.l_intensity) {
        let _ = writeln!(r.out, "l_intensity = {}", cfmt::f(parms.l_intensity, 4));
    }
    if !fz(parms.l_dist) {
        let _ = writeln!(r.out, "l_compression = {}", cfmt::f(parms.l_compression, 4));
        let _ = writeln!(r.out, "l_dist = {}", cfmt::f(parms.l_dist, 4));
    }
    if !fz(parms.l_area) {
        let _ = writeln!(r.out, "l_area = {}", cfmt::f(parms.l_area, 4));
    }
    if !fz(parms.l_nlarea) {
        let _ = writeln!(r.out, "l_nlarea = {}", cfmt::f(parms.l_nlarea, 4));
    }
    if !fz(parms.l_nldist) {
        let _ = writeln!(r.out, "l_nldist = {}", cfmt::f(parms.l_nldist, 4));
    }
    if !fz(f64::from(parms.sigma)) {
        let _ = writeln!(r.out, "sigma   = {}", cfmt::f(f64::from(parms.sigma), 4));
    }
    let _ = r.out.flush();
    Ok(())
}

/// `logIntegration(parms, n, rms)`: `<n + 1>: rms = <rms>` (three digits, `%2.3f`) in the log.
fn log_integration(parms: &mut Parms, n: i32, rms: f64) {
    if let Some(f) = parms.log.as_mut() {
        let _ = writeln!(f, "{}: rms = {}", d3(n + 1), cfmt::f(rms, 3));
        let _ = f.flush();
    }
}

/// `%3.3d`: at least three digits (after a minus sign).
fn d3(n: i32) -> String {
    if n < 0 {
        format!("-{:03}", -i64::from(n))
    } else {
        format!("{n:03}")
    }
}

/// The matrix of `p[1..=12]` (rows 1 to 3) with the last row `0 0 0 1`.
fn matrix_of(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    p: &[f32],
) -> Result<Matrix, Fatal> {
    let mut m = matrix_alloc(g, out, err, 4, 4, MATRIX_REAL)?.expect("a 4 x 4 matrix");
    let mut i = 1;
    for row in 1..=3 {
        for col in 1..=4 {
            m.set_relt(row, col, p[i]);
            i += 1;
        }
    }
    m.set_relt(4, 4, 1.0);
    Ok(m)
}

/// `mriOrthonormalizeTransform(m_L)`: the first three columns made orthonormal (Gram-Schmidt in
/// `double`, a length below `FLT_EPSILON` taken as 1).
pub fn orthonormalize(m: &mut Matrix) {
    let col = |m: &Matrix, c: i32| -> [f64; 3] {
        std::array::from_fn(|i| f64::from(m.relt(i as i32 + 1, c)))
    };
    let dot = |a: &[f64; 3], b: &[f64; 3]| {
        sse::add64(
            sse::add64(sse::mul64(a[0], b[0]), sse::mul64(a[1], b[1])),
            sse::mul64(a[2], b[2]),
        )
    };
    let unit = |v: &mut [f64; 3]| {
        let mut len = dot(v, v).sqrt();
        if len.abs() < f64::from(f32::EPSILON) {
            len = 1.0;
        }
        for x in v.iter_mut() {
            // SCALAR_MUL(v, 1.0 / len, v) expands to v[i]*1.0 / len
            *x = sse::div64(sse::mul64(*x, 1.0), len);
        }
    };
    let (mut c1, mut c2, mut c3) = (col(m, 1), col(m, 2), col(m, 3));
    unit(&mut c1);
    let d = dot(&c1, &c2);
    for i in 0..3 {
        c2[i] = sse::sub64(c2[i], sse::mul64(d, c1[i]));
    }
    unit(&mut c2);
    let d = dot(&c1, &c3);
    for i in 0..3 {
        c3[i] = sse::sub64(c3[i], sse::mul64(d, c1[i]));
    }
    let d = dot(&c2, &c3);
    for i in 0..3 {
        c3[i] = sse::sub64(c3[i], sse::mul64(d, c2[i]));
    }
    unit(&mut c3);
    for i in 0..3 {
        m.set_relt(i as i32 + 1, 1, c1[i] as f32);
        m.set_relt(i as i32 + 1, 2, c2[i] as f32);
        m.set_relt(i as i32 + 1, 3, c3[i] as f32);
    }
}

/// One sample's gradient term: the 4 x 4 product (row by row) and the inverse covariance's
/// determinant when the class exists (`None` for the whole term: outside the volume).
type Term = Option<([f32; 16], Option<f64>)>;

/// One sample's gradient term of a volume of one input, before its product: the image's gradient and
/// `inv(C) * (A - I) * r'`, whose products are the 4 x 4 one's first three rows (its fourth is not read,
/// and `r`'s fourth coordinate is 0). A sample outside the volume has none.
#[derive(Clone, Copy)]
struct Pair {
    del: [f32; 3],
    t2: [f32; 3],
    /// The inverse covariance's determinant, when the class exists.
    det: Option<f32>,
}

/// The sums of the samples' terms in their order: `m_dL` (row by row) and the determinants with their
/// count.
#[derive(Clone, Copy, Default)]
struct Sums {
    d_l: [f32; 16],
    det_total: f64,
    ndets: i32,
}

impl Sums {
    fn det(&mut self, det: f64) {
        self.det_total = sse::add64(self.det_total, det);
        self.ndets += 1;
    }

    /// The terms of [`Em::terms_serial`].
    fn of_terms(terms: &[Term]) -> Sums {
        let mut s = Sums::default();
        for (tmp2, det) in terms.iter().flatten() {
            if let Some(det) = det {
                s.det(*det);
            }
            for (sum, x) in s.d_l.iter_mut().zip(tmp2) {
                // MatrixAdd(m_tmp2, m_dL, m_dL): m_tmp2's element + m_dL's
                *sum = sse::add(*x, *sum);
            }
        }
        s
    }

    /// The terms of [`Em::pairs`], each product `MatrixMultiply`'s `float` one and the sum `MatrixAdd`'s:
    /// plain arithmetic, which gives the same bits where every number is finite (a sum that began at 0 is
    /// never -0, so the products' zeros need no sign). `None` otherwise: a number that is not finite stays
    /// in its sum to the end.
    fn of_pairs(parts: &[Vec<Pair>]) -> Option<Sums> {
        let mut s = Sums::default();
        // (three sums side by side for each row, so that a row is one vector)
        let mut rows = [[0f32; 4]; 3];
        for p in parts.iter().flatten() {
            if let Some(det) = p.det {
                s.det(f64::from(det));
            }
            let t = [p.t2[0], p.t2[1], p.t2[2], 0.0];
            for (row, d) in rows.iter_mut().zip(p.del) {
                for (x, t) in row.iter_mut().zip(t) {
                    *x += t * d;
                }
            }
        }
        for (k, x) in rows.iter().flat_map(|r| &r[..3]).enumerate() {
            if !x.is_finite() {
                return None;
            }
            s.d_l[k / 3 * 4 + k % 3] = *x;
        }
        Some(s)
    }
}

/// What the functional, its gradient and the step function share (FreeSurfer's file statics
/// `g_gca`, `g_mri_in`, `g_parms`, `g_clamp`). The callbacks run inside `OpenDFPMin`, which holds
/// the run's state: they keep their own copy of it (`eg`, its notices merged back after) and
/// write to the shared streams.
struct Em<'a, 'c, 'w, 'p> {
    eg: Globals,
    out: Shared<'c, 'w>,
    err: Shared<'c, 'w>,
    gca: &'a Gca,
    mri: &'a Mri,
    gcas: &'a mut [GcaSample],
    lp: &'a LogProbability<'p>,
    tal: &'a AffineMatrix,
    parms: &'a mut Parms,
    clamp: f64,
    /// The first error the callbacks met (they cannot return it).
    fatal: Option<Fatal>,
    /// The environment and working folder, for `-w`'s snapshots.
    env: &'a larmorx_freesurfer_core::run::Environment,
    dir: Option<&'a std::path::Path>,
}

impl Em<'_, '_, '_, '_> {
    /// `computeEMAlignmentErrorFunctional(p)`: minus the samples' mean log probability under the
    /// matrix of `p` (a new transform array: its inverse from a fresh one).
    fn functional(&mut self, p: &[f32]) -> Result<f32, Fatal> {
        let m = matrix_of(&mut self.eg, &mut self.out, &mut self.err, p)?;
        let mut fresh = None;
        let inv = inverse(&mut self.eg, &mut self.out, &mut self.err, &mut fresh, &m)?;
        let lp = self.lp.compute(
            &mut self.eg,
            &mut self.out,
            &mut self.err,
            self.gca,
            self.gcas,
            self.mri,
            &inv,
            self.clamp,
        )?;
        Ok(-lp)
    }

    /// `computeEMAlignmentGradient(p, g)`: for each sample whose prior point maps inside the
    /// volume, `delI * inv(C) * (A - I) * r'` (the image's gradient there, the class's inverse
    /// covariance, the means minus the values, the voxel's coordinates with a 0 last), the
    /// products in `float` as `MatrixMultiply` gives them, summed in the samples' order
    /// (`MatrixAdd`); scaled by `dt * l_intensity / (mean determinant * ninputs * nsamples)`.
    fn gradient(&mut self, p: &[f32], grad: &mut [f32]) -> Result<(), Fatal> {
        let m_l = matrix_of(&mut self.eg, &mut self.out, &mut self.err, p)?;
        let mut fresh = None;
        let inv = inverse(&mut self.eg, &mut self.out, &mut self.err, &mut fresh, &m_l)?;
        let m = prior_to_source_matrix(
            &mut self.eg,
            &mut self.out,
            &mut self.err,
            &inv,
            &self.lp.p2t,
        )?;
        let rows = rows4x4(&m).expect("a 4 x 4 real matrix");
        let ni = self.gca.ninputs;
        let sums = match VoxelReader::new(self.mri) {
            Some(reader) if ni == 1 => self
                .pairs(&rows, &m_l, &reader)
                .and_then(|parts| Sums::of_pairs(&parts)),
            _ => None,
        };
        let sums = match sums {
            Some(s) => s,
            None => Sums::of_terms(&self.terms_serial(&rows, &m_l)?),
        };
        let Sums {
            d_l,
            mut det_total,
            ndets,
        } = sums;
        if ndets > 0 {
            det_total = sse::div64(det_total, f64::from(ndets));
        } else {
            det_total = 0.0;
        }
        let denom = sse::mul64(
            sse::mul64(det_total, f64::from(ni)),
            f64::from(self.parms.nsamples),
        );
        let scale = sse::div64(sse::mul64(self.parms.dt, self.parms.l_intensity), denom) as f32;
        let mut i = 1;
        for row in 0..3 {
            for col in 0..4 {
                grad[i] = sse::mul(d_l[row * 4 + col], scale);
                i += 1;
            }
        }
        Ok(())
    }

    /// Every sample's term with FreeSurfer's own functions, in order (the inverse covariance
    /// matrix kept from one sample to the next, as FreeSurfer's: a class whose covariance
    /// `MatrixInverse` refuses uses the previous one's).
    fn terms_serial(&mut self, rows: &[[f32; 4]; 4], m_l: &Matrix) -> Result<Vec<Term>, Fatal> {
        let n = (self.parms.nsamples.max(0) as usize).min(self.gcas.len());
        let ni = self.gca.ninputs;
        let nu = ni.max(1) as usize;
        let mut inv_cov = vec![0f32; nu * nu];
        let mut out = Vec::with_capacity(n);
        let g = &mut self.eg;
        for i in 0..n {
            let (xp, yp, zp, label) = {
                let s = &self.gcas[i];
                (s.xp, s.yp, s.zp, s.label)
            };
            let (code, f) = prior_to_source_voxel_float(rows, self.mri, [xp, yp, zp]);
            if code != 0 {
                out.push(None);
                continue;
            }
            let xv = larmorx_freesurfer_core::utils::nint(g, f64::from(f[0]));
            let yv = larmorx_freesurfer_core::utils::nint(g, f64::from(f[1]));
            let zv = larmorx_freesurfer_core::utils::nint(g, f64::from(f[2]));
            let gc = gca_find_source_gc(g, self.gca, self.tal, m_l, [xv, yv, zv], label);
            let mut means = vec![0f32; nu];
            let mut det = None;
            match gc {
                Some(gc) => {
                    means[..nu].copy_from_slice(&gc.means[..nu]);
                    if let Some(inv) = load_inverse_covariance_matrix(
                        g,
                        &mut self.out,
                        &mut self.err,
                        &gc.covars,
                        ni,
                    )? {
                        for a in 0..nu {
                            for b in 0..nu {
                                inv_cov[a * nu + b] = inv.relt(a as i32 + 1, b as i32 + 1);
                            }
                        }
                    }
                    let mut m = matrix_alloc(g, &mut self.out, &mut self.err, ni, ni, MATRIX_REAL)?
                        .expect("a square matrix");
                    for a in 0..nu {
                        for b in 0..nu {
                            m.set_relt(a as i32 + 1, b as i32 + 1, inv_cov[a * nu + b]);
                        }
                    }
                    let d = larmorx_freesurfer_core::matrix_ops::matrix_determinant(
                        g,
                        &mut self.err,
                        &m,
                    );
                    det = Some(f64::from(d));
                }
                None => {
                    inv_cov.fill(0.0);
                    for a in 0..nu {
                        inv_cov[a * nu + a] = 1.0;
                    }
                }
            }
            let mut vals = vec![0f32; nu];
            larmorx_freesurfer_gca::samples::load_vals(
                g,
                &mut self.err,
                self.mri,
                xv as f32,
                yv as f32,
                zv as f32,
                &mut vals,
                ni,
            );
            let mut del = vec![[0f32; 4]; nu];
            for k in 0..nu {
                let (mut dx, mut dy, mut dz) = (0.0, 0.0, 0.0);
                sample_volume_gradient_frame(
                    g,
                    &mut self.err,
                    self.mri,
                    f64::from(xv),
                    f64::from(yv),
                    f64::from(zv),
                    &mut dx,
                    &mut dy,
                    &mut dz,
                    k as i32,
                );
                del[k] = [dx as f32, dy as f32, dz as f32, 1.0];
                means[k] = sse::sub(means[k], vals[k]);
            }
            out.push(Some((
                term(&means, &inv_cov, &del, [xv as f32, yv as f32, zv as f32]),
                det,
            )));
        }
        Ok(out)
    }

    /// [`Em::terms_serial`]'s terms before their last product, on the run's threads (one input, a
    /// volume read straight), in parts that hold the samples in their order: `None` when a sample needs
    /// FreeSurfer's own functions (a coordinate past `int`, a variance whose inverse `MatrixInverse`
    /// refuses), the caller then taking the serial path.
    fn pairs(
        &self,
        rows: &[[f32; 4]; 4],
        m_l: &Matrix,
        reader: &VoxelReader,
    ) -> Option<Vec<Vec<Pair>>> {
        let n = (self.parms.nsamples.max(0) as usize).min(self.gcas.len());
        let gcas = &self.gcas[..n];
        let (gca, mri, tal) = (self.gca, self.mri, self.tal);
        let threads = self.lp.threads.max(1);
        let chunk = n.div_ceil(threads * 8).max(1024);
        let parts: Vec<&[GcaSample]> = gcas.chunks(chunk).collect();
        let run = |part: &[GcaSample]| -> Option<Vec<Pair>> {
            let mut out = Vec::with_capacity(part.len());
            for s in part {
                out.extend(pair(gca, mri, tal, m_l, rows, reader, s)?);
            }
            Some(out)
        };
        team::map(threads, parts, run).into_iter().collect()
    }
}

/// `nint(f)` where it is an `int` (`None` otherwise).
#[inline(always)]
fn nint_pure(f: f64) -> Option<i32> {
    let v = if f < 0.0 { f - 0.5 } else { f + 0.5 };
    (v > -2147483649.0 && v < 2147483648.0).then_some(v as i32)
}

/// [`gca_find_source_gc`] without the run's state (`None` where a rounding leaves `int`).
fn find_source_gc_pure<'g>(
    gca: &'g Gca,
    tal: &AffineMatrix,
    m_l: &Matrix,
    v: [i32; 3],
    label: i32,
) -> Option<Option<&'g Gc1d>> {
    let t = larmorx_freesurfer_volume::talairachex::transform_with_matrix(
        m_l,
        f64::from(v[0]),
        f64::from(v[1]),
        f64::from(v[2]),
    );
    let mut vv = AffineVector::default();
    set_affine_vector(&mut vv, t[0] as f32, t[1] as f32, t[2] as f32);
    let pv = affine_mv(tal, &vv);
    let dims = [gca.prior_width, gca.prior_height, gca.prior_depth];
    let mut p = [0i32; 3];
    for k in 0..3 {
        let c = nint_pure(f64::from(pv.vec[k]))?;
        p[k] = c.clamp(0, (dims[k] - 1).max(0));
        if dims[k] <= 0 {
            return None;
        }
    }
    let ratio = |c: i32| -> Option<i32> {
        let v = f64::from(c) * f64::from(gca.prior_spacing) / f64::from(gca.node_spacing);
        (v > -2147483649.0 && v < 2147483648.0).then_some(v as i32)
    };
    let n = [ratio(p[0])?, ratio(p[1])?, ratio(p[2])?];
    Some(larmorx_freesurfer_gca::samples::gca_find_gc(
        gca, n[0], n[1], n[2], label,
    ))
}

/// One sample's term without the run's state (one input), before its last product (`Some(None)`: outside
/// the volume).
#[inline]
fn pair(
    gca: &Gca,
    mri: &Mri,
    tal: &AffineMatrix,
    m_l: &Matrix,
    rows: &[[f32; 4]; 4],
    reader: &VoxelReader,
    s: &GcaSample,
) -> Option<Option<Pair>> {
    let (code, f) = prior_to_source_voxel_float(rows, mri, [s.xp, s.yp, s.zp]);
    if code != 0 {
        return Some(None);
    }
    let (xv, yv, zv) = (
        nint_pure(f64::from(f[0]))?,
        nint_pure(f64::from(f[1]))?,
        nint_pure(f64::from(f[2]))?,
    );
    let gc = find_source_gc_pure(gca, tal, m_l, [xv, yv, zv], s.label)?;
    let (mut mean, inv, det) = match gc {
        Some(gc) => {
            let c = gc.covars[0];
            if c == 0.0 {
                return None;
            }
            let inv = (1.0f64 / f64::from(c)) as f32;
            if !inv.is_finite() {
                return None;
            }
            (gc.means[0], inv, Some(inv))
        }
        None => (0.0f32, 1.0f32, None),
    };
    let (w, h, d) = (mri.vg.width, mri.vg.height, mri.vg.depth);
    let val = reader.at(xv, yv, zv, 0);
    let outside = mri.outside_val;
    let at = |x: i32, y: i32, z: i32| -> f64 {
        if x < 0 || y < 0 || z < 0 || x >= w || y >= h || z >= d {
            outside
        } else {
            f64::from(reader.at(x, y, z, 0))
        }
    };
    let grad = |a: f64, b: f64, size: f32| -> f32 {
        sse::div64(sse::sub64(a, b), sse::mul64(2.0, f64::from(size))) as f32
    };
    let dx = grad(at(xv + 1, yv, zv), at(xv - 1, yv, zv), mri.vg.xsize);
    let dy = grad(at(xv, yv + 1, zv), at(xv, yv - 1, zv), mri.vg.ysize);
    let dz = grad(at(xv, yv, zv + 1), at(xv, yv, zv - 1), mri.vg.zsize);
    mean = sse::sub(mean, val);
    let t2 = [xv, yv, zv].map(|x| x as f32 * mean * inv);
    Some(Some(Pair {
        del: [dx, dy, dz],
        t2,
        det,
    }))
}

/// One sample's `m_tmp2` (row by row): `m_tmp1 = v_means * v_X_T` (`ninputs` x 4), then
/// `inv(C) * m_tmp1`, then `m_delI * m_tmp1` (4 x 4), each element `MatrixMultiply`'s `float`
/// sum.
fn term(means: &[f32], inv_cov: &[f32], del: &[[f32; 4]], x: [f32; 3]) -> [f32; 16] {
    let nu = means.len();
    let xt = [x[0], x[1], x[2], 0.0f32];
    let mut t1 = vec![[0f32; 4]; nu];
    for a in 0..nu {
        for c in 0..4 {
            t1[a][c] = dot_float(&[means[a]], &[xt[c]]);
        }
    }
    let mut t2 = vec![[0f32; 4]; nu];
    for a in 0..nu {
        for c in 0..4 {
            let row: Vec<f32> = (0..nu).map(|b| inv_cov[a * nu + b]).collect();
            let column: Vec<f32> = (0..nu).map(|b| t1[b][c]).collect();
            t2[a][c] = dot_float(&row, &column);
        }
    }
    let mut out = [0f32; 16];
    for r in 0..4 {
        for c in 0..4 {
            let row: Vec<f32> = (0..nu).map(|k| del[k][r]).collect();
            let column: Vec<f32> = (0..nu).map(|k| t2[k][c]).collect();
            out[r * 4 + c] = dot_float(&row, &column);
        }
    }
    out
}

impl Em<'_, '_, '_, '_> {
    /// `dfp_em_step_func`'s snapshot (`-w`): the transform through world coordinates and back
    /// (`MRIvoxelXformToRasXform`, `MRIrasXformToVoxelXform`, the input both times), then
    /// `writeSnapshot(mri_in, parms, n)`: the input resampled through it (`LTAtransform`; the
    /// atlas's extent and voxel sizes when the input's voxels are smaller), its views
    /// `<base>NNN`, the volume `<base>NNN.mgz` (and with `DIAG_VERBOSE` every 50th `.mgh`), and
    /// the samples' labels `<base>NNN_fsamples.mgz`.
    fn snapshot(&mut self, n: i32) -> Result<(), Fatal> {
        use larmorx_freesurfer_core::ret::Ret;
        use larmorx_freesurfer_gca::gca::gca_copy_dc_to_mri;
        use larmorx_freesurfer_gca::samplesio::gca_transform_and_write_samples;
        use larmorx_freesurfer_gca::transform::{Transform, Xform};
        use larmorx_freesurfer_mri::lta::{LINEAR_VOX_TO_VOX, lta_alloc, lta_copy};
        use larmorx_freesurfer_volume::orient::mri_voxel_xform_to_ras_xform;
        use larmorx_freesurfer_volume::xform::mri_ras_xform_to_voxel_xform;
        let g = &mut self.eg;
        let (out, err) = (&mut self.out, &mut self.err);
        let mri = self.mri;
        let m_save = self.parms.m_l.clone();
        let m_tmp =
            mri_voxel_xform_to_ras_xform(g, out, err, mri, None, Some(&m_save), None)?.into_new();
        let m_voxel = mri_ras_xform_to_voxel_xform(g, out, err, mri, None, m_tmp.as_ref())?;
        let mut l = match self.parms.lta0.as_ref() {
            Some(l0) => match lta_copy(g, out, err, l0, None)? {
                Ret::New(l) => l,
                _ => unreachable!("LTAcopy without a destination makes one"),
            },
            None => {
                let mut l = lta_alloc(g, out, err, 1, None)?;
                l.ltype = LINEAR_VOX_TO_VOX;
                l
            }
        };
        l.xforms[0].m_l = m_voxel;
        let gca = self.gca;
        let Ret::New(mut snap) = larmorx_freesurfer_volume::ltaapply::lta_transform(
            g, out, err, self.env, mri, None, &mut l,
        )?
        else {
            unreachable!("LTAtransform without a destination makes one")
        };
        if mri.vg.xsize < gca.xsize || mri.vg.ysize < gca.ysize || mri.vg.zsize < gca.zsize {
            let Ret::New(mut t) = larmorx_freesurfer_volume::arith::mri_extract(
                g, out, err, &mut snap, None, 0, 0, 0, gca.width, gca.height, gca.depth,
            )?
            else {
                unreachable!("MRIextract without a destination makes one")
            };
            gca_copy_dc_to_mri(g, out, err, gca, &mut t)?;
            t.vg.xsize = gca.xsize;
            t.vg.ysize = gca.ysize;
            t.vg.zsize = gca.zsize;
            snap = t;
        }
        let base = self.parms.base_name.clone();
        let d33 = super::snap::d33(n);
        let wi = self.parms.write_iterations;
        if (n % 50) * wi == 0 && larmorx_freesurfer_core::diag::verbose_on(g) {
            let fname = format!("{base}{d33}.mgh");
            if g.gdiag & larmorx_freesurfer_core::diag::DIAG_SHOW != 0 {
                let _ = writeln!(out, "writing snapshot to {fname}...");
            }
            larmorx_freesurfer_io::mriio::mri_write(
                g,
                out,
                err,
                self.env,
                self.dir,
                &mut snap,
                &fname,
                None,
                larmorx_freesurfer_mri::mri::MGZ_INTENT_UNKNOWN,
            )?;
        }
        let size = g.image_size;
        crate::views::mri_write_image_views(
            g,
            out,
            err,
            self.dir,
            &snap,
            &format!("{base}{d33}"),
            size,
        )?;
        let fname = format!("{base}{d33}.mgz");
        larmorx_freesurfer_io::mriio::mri_write(
            g,
            out,
            err,
            self.env,
            self.dir,
            &mut snap,
            &fname,
            None,
            larmorx_freesurfer_mri::mri::MGZ_INTENT_UNKNOWN,
        )?;
        drop(snap);
        let fname = format!("{base}{d33}_fsamples.mgz");
        let _ = writeln!(out, "writing transformed samples to {fname}....");
        let mut t = Transform::new(LINEAR_VOX_TO_VOX, Xform::Lta(l));
        let ns = (self.parms.nsamples.max(0) as usize).min(self.gcas.len());
        gca_transform_and_write_samples(
            g,
            out,
            err,
            self.env,
            self.dir,
            gca,
            mri,
            &mut self.gcas[..ns],
            &fname,
            &mut t,
            &self.lp.p2t,
        )?;
        if let Xform::Lta(l) = t.xform {
            self.parms.inv = Some(l);
        }
        let _ = out.flush();
        Ok(())
    }
}

impl FsFunctions for Em<'_, '_, '_, '_> {
    fn function(&mut self, p: &[f32]) -> f32 {
        if self.fatal.is_some() {
            return 0.0;
        }
        match self.functional(p) {
            Ok(v) => v,
            Err(f) => {
                self.fatal = Some(f);
                0.0
            }
        }
    }

    fn gradient(&mut self, p: &[f32], g: &mut [f32]) {
        if self.fatal.is_some() {
            return;
        }
        if let Err(f) = Em::gradient(self, p, g) {
            self.fatal = Some(f);
        }
    }

    fn ended(&self) -> bool {
        self.fatal.is_some()
    }

    /// `dfp_em_step_func(itno, sse, parms, p)`.
    fn step(&mut self, itno: i32, sse: f32, p: &[f32]) {
        let n = self.parms.start_t + itno;
        let _ = writeln!(
            self.out,
            "dfp_em_step_func: {n:03}: -log(p) = {}",
            cfmt::f(f64::from(sse), 1)
        );
        let _ = self.out.flush();
        let mut i = 1;
        for row in 1..=3 {
            for col in 1..=4 {
                self.parms.m_l.set_relt(row, col, p[i]);
                i += 1;
            }
        }
        let wi = self.parms.write_iterations;
        if wi > 0
            && self.eg.gdiag & larmorx_freesurfer_core::diag::DIAG_WRITE != 0
            && (itno + 1) % wi == 0
            && self.fatal.is_none()
            && let Err(f) = self.snapshot(n)
        {
            self.fatal = Some(f);
        }
        log_integration(self.parms, n, f64::from(sse));
        let _ = self.out.flush();
    }

    /// `showTran(p)`.
    fn user_callback(&mut self, p: &[f32]) {
        let f = |v: f32| cfmt::f(f64::from(v), 2);
        let _ = writeln!(
            self.out,
            "after pass:transform: ( {}, {}, {}, {})",
            f(p[1]),
            f(p[2]),
            f(p[3]),
            f(p[4])
        );
        let _ = writeln!(
            self.out,
            "                      ( {}, {}, {}, {})",
            f(p[5]),
            f(p[6]),
            f(p[7]),
            f(p[8])
        );
        let _ = writeln!(
            self.out,
            "                      ( {}, {}, {}, {})",
            f(p[9]),
            f(p[10]),
            f(p[11]),
            f(p[12])
        );
    }
}

/// `mriQuasiNewtonEMAlignPyramidLevel(mri_in, gca, parms)`.
#[allow(clippy::too_many_arguments)]
fn quasi_newton_level(
    g: &mut Globals,
    r: &mut Run,
    gca: &Gca,
    mri: &Mri,
    gcas: &mut [GcaSample],
    lp: &LogProbability,
    tal: &AffineMatrix,
    parms: &mut Parms,
) -> Result<(), Fatal> {
    let _ = writeln!(r.out, "Quasinewton: input matrix");
    let m = parms.m_l.clone();
    print_hires(g, r, &m);
    let mut p = vec![0f32; 25];
    let mut i = 1;
    for row in 1..=4 {
        for col in 1..=4 {
            p[i] = m.relt(row, col);
            i += 1;
        }
    }
    let clamp = parms.clamp;
    let tol = parms.tol;
    let rigid = parms.rigid;
    let out_cell: RefCell<&mut dyn Write> = RefCell::new(&mut *r.out);
    let err_cell: RefCell<&mut dyn Write> = RefCell::new(&mut *r.err);
    let known = g.notices.as_slice().len();
    let mut em = Em {
        eg: g.clone(),
        out: Shared(&out_cell),
        err: Shared(&err_cell),
        gca,
        mri,
        gcas,
        lp,
        tal,
        parms,
        clamp,
        fatal: None,
        env: r.env,
        dir: r.dir,
    };
    let result = (|| -> Result<(), Fatal> {
        let mut fnew = em.functional(&p)?;
        let mut steps = 0;
        loop {
            let s = steps;
            steps += 1;
            if s > 5 {
                break;
            }
            if steps > 1 {
                let _ = writeln!(em.out, "pass {steps} through quasi-newton minimization...");
            }
            let fold = fnew;
            let mut iter = 0i32;
            let mut out = Shared(&out_cell);
            let mut err = Shared(&err_cell);
            open_dfp_min(
                g, &mut out, &mut err, &mut p, 12, tol as f32, &mut iter, &mut fnew, &mut em,
            )?;
            if let Some(f) = em.fatal.take() {
                return Err(f);
            }
            if iter == 0 {
                break;
            }
            if rigid {
                orthonormalize(&mut em.parms.m_l);
            }
            em.parms.start_t += iter;
            let mut i = 1;
            for row in 1..=3 {
                for col in 1..=4 {
                    em.parms.m_l.set_relt(row, col, p[i]);
                    i += 1;
                }
            }
            for col in 1..=3 {
                em.parms.m_l.set_relt(4, col, 0.0);
            }
            em.parms.m_l.set_relt(4, 4, 1.0);
            // the C loop's condition (a NaN improvement stops it)
            let go_on = f64::from(sse::div(sse::sub(fold, fnew), fold)) > tol;
            if !go_on {
                break;
            }
        }
        if rigid {
            orthonormalize(&mut em.parms.m_l);
        }
        Ok(())
    })();
    // the callbacks' notices after the run's own
    let extra: Vec<_> = em.eg.notices.as_slice()[known..].to_vec();
    g.notices.extend(extra);
    g.errno = em.eg.errno;
    result
}

/// `MRIemAlign(mri_in, gca, parms, m_L)`: `m_L` copied into the transform, the log opened, the
/// samples' starting value, then quasi-Newton levels while the relative improvement is above the
/// tolerance; `outof QuasiNewtonEMA: <t>: -log(p) = <v>  tol <tol>` after each. The log is closed
/// at the end.
#[allow(clippy::too_many_arguments)]
pub fn mri_em_align(
    g: &mut Globals,
    r: &mut Run,
    gca: &Gca,
    mri: &Mri,
    gcas: &mut [GcaSample],
    lp: &LogProbability,
    tal: &AffineMatrix,
    parms: &mut Parms,
    m_l: &Matrix,
) -> Result<(), Fatal> {
    parms.m_l = m_l.clone();
    if parms.dt.abs() < 1e-15 {
        parms.dt = 1e-6;
    }
    open_log_file(g, r, parms)?;
    let _ = writeln!(r.out, "Aligning input volume to GCA...");
    if let Some(f) = parms.log.as_mut() {
        let _ = writeln!(f, "aligning input volume to GCA.");
    }
    let _ = writeln!(r.out, "Transform matrix");
    let m = parms.m_l.clone();
    print_hires(g, r, &m);
    let _ = writeln!(r.out, "nsamples {}", parms.nsamples);
    let clamp = parms.clamp;
    let n = (parms.nsamples.max(0) as usize).min(gcas.len());
    let current = |g: &mut Globals, r: &mut Run, gcas: &mut [GcaSample], parms: &mut Parms| {
        let m = parms.m_l.clone();
        let inv = inverse(g, r.out, r.err, &mut parms.inv, &m)?;
        let v = lp.compute(g, r.out, r.err, gca, &mut gcas[..n], mri, &inv, clamp)?;
        Ok::<f32, Fatal>(-v)
    };
    let mut pcurrent = current(g, r, gcas, parms)?;
    let mut i = 0;
    loop {
        let pold = pcurrent;
        quasi_newton_level(g, r, gca, mri, &mut gcas[..n], lp, tal, parms)?;
        pcurrent = current(g, r, gcas, parms)?;
        i += 1;
        let _ = writeln!(
            r.out,
            "outof QuasiNewtonEMA: {:03}: -log(p) = {}  tol {}",
            parms.start_t + i,
            cf("%6.1f", f64::from(pcurrent)),
            cfmt::f(parms.tol, 6)
        );
        let go_on = f64::from(sse::div(sse::sub(pcurrent, pold), pold)) > parms.tol;
        if !go_on {
            break;
        }
    }
    parms.log = None;
    Ok(())
}
