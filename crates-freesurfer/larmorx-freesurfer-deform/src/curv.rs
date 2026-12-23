// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The quadratic curvature term of a surface's deformation and its SSE (`mris_inflate -curv`;
//! relay 71 of track D): `utils/mrisurf_compute_dxyz.cpp`'s `mrisComputeQuadraticCurvatureTerm`
//! (lines 1634-1741) and `utils/mrisurf_sseTerms.cpp`'s `SseTerms_MRIS::QuadraticCurvatureSSE`
//! (lines 385-520): [`quadratic_curvature_term`], [`quadratic_curvature_sse`].
//!
//! Each unripped vertex fits `h = a u² + b v² + c u + d v + e` to its neighbours' heights above its
//! tangent plane (the pseudo-inverse of FreeSurfer's `float` matrices, fs.core's
//! `MatrixPseudoInverse`); the constant `e` is how far the fitted surface passes from the vertex.
//! FreeSurfer runs both loops on OpenMP's threads (each vertex writes only its own gradient), so
//! the port computes the fits in parts on the run's threads, each part with its own copy of the
//! process state; when a part's fits printed or noted anything, every fit runs again on one
//! thread in vertex order, as FreeSurfer's one-thread run prints them.

use std::io::Write;
use std::path::Path;

use larmorx_core::defects::{FS_1309, Notices};
use larmorx_core::vnl_qr::Qr;
use larmorx_freesurfer_core::cstd::fmt_f;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::{Fatal, NO_ERROR};
use larmorx_freesurfer_core::matrix::{
    MATRIX_REAL, Matrix, dot_float, matrix_alloc, matrix_multiply,
};
use larmorx_freesurfer_core::matrix_decomp::matrix_pseudo_inverse;
use larmorx_freesurfer_core::matrix_ops::fzero;
use larmorx_freesurfer_core::ret::Ret;
use larmorx_freesurfer_core::sse::{add, add64, mul, mul64, sub};
use larmorx_freesurfer_surf::coords::Io;
use larmorx_freesurfer_surf::mris::Mris;
use larmorx_freesurfer_surf::{par, props};

/// `%2.3f`, `%2.1f`, `%2.2f`.
fn f(x: f64, p: usize) -> String {
    fmt_f(x, 2, p)
}

fn nverts(mris: &Mris) -> usize {
    usize::try_from(mris.nvertices).unwrap_or(0)
}

/// `V3_DOT(a, b)` of `float` vectors: `(a1 b1 + a2 b2) + a3 b3`.
fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    add(add(mul(a[0], b[0]), mul(a[1], b[1])), mul(a[2], b[2]))
}

/// One vertex's fit: its constant term `e` (`None` when the pseudo-inverse fails) and, for the
/// diagnostic vertex, the data lines `<nbr> <u> <v> <height>`.
struct Fit {
    e: Option<f32>,
    data: Vec<(i32, f32, f32, f32)>,
}

/// The fit of vertex `vno` (unripped): `v_p` is the thread's reused 5-vector of coefficients.
fn fit(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    mris: &Mris,
    vno: usize,
    v_p: &mut Option<Matrix>,
    keep_data: bool,
) -> Result<Fit, Fatal> {
    let vt = mris.topology(vno);
    let v = mris.vertex(vno);
    let vtotal = i32::from(vt.vtotal);
    if v_p.is_none() {
        *v_p = matrix_alloc(g, out, err, 5, 1, MATRIX_REAL)?;
    }
    let mut v_y =
        matrix_alloc(g, out, err, vtotal, 1, MATRIX_REAL)?.expect("VectorAlloc of the heights");
    let n_ = [v.nx, v.ny, v.nz];
    let e1 = [v.e1x, v.e1y, v.e1z];
    let e2 = [v.e2x, v.e2y, v.e2z];
    let mut m_x =
        matrix_alloc(g, out, err, vtotal, 5, MATRIX_REAL)?.expect("MatrixAlloc of the fit");
    let mut data = Vec::new();
    let list: &[i32] = match vt.v.as_deref() {
        Some(l) => &l[..usize::try_from(vtotal).unwrap_or(0)],
        None => &[],
    };
    for (n, &vn_no) in list.iter().enumerate() {
        let vn = mris.vertex(usize::try_from(vn_no).expect("a neighbour outside the surface"));
        // VERTEX_EDGE: the neighbour's position less the vertex's, in `float`
        let nbr = [sub(vn.x, v.x), sub(vn.y, v.y), sub(vn.z, v.z)];
        let h = dot(nbr, n_);
        let ui = dot(e1, nbr);
        let vi = dot(e2, nbr);
        let r = n as i32 + 1;
        v_y.set_relt(r, 1, h);
        m_x.set_relt(r, 1, mul(ui, ui));
        m_x.set_relt(r, 2, mul(vi, vi));
        m_x.set_relt(r, 3, ui);
        m_x.set_relt(r, 4, vi);
        m_x.set_relt(r, 5, 1.0);
        if keep_data {
            data.push((vn_no, ui, vi, h));
        }
    }
    let Some(m_x_inv) = matrix_pseudo_inverse(g, out, err, &m_x, None)?.into_new() else {
        return Ok(Fit { e: None, data });
    };
    let p = v_p.as_mut().expect("the reused coefficients");
    match matrix_multiply(g, out, err, Some(&m_x_inv), Some(&v_y), Some(p))? {
        Ret::Given => {}
        Ret::New(m) => *p = m,
        Ret::Null => panic!("MatrixMultiply of the fit gave NULL (FreeSurfer reads through it)"),
    }
    Ok(Fit {
        e: Some(p.relt(5, 1)),
        data,
    })
}

/// The arrays [`fit_fast`] reuses from vertex to vertex.
#[derive(Default)]
struct FastBuf {
    cols: [Vec<f32>; 5],
    h: Vec<f32>,
    pinv5: Vec<f32>,
}

/// The fit of vertex `vno` (unripped) by plain arrays (relay 71 of track D, speed): the same
/// operations and the same `float` sums as [`fit`]'s matrices (the transpose, the products' sums
/// as [`dot_float`] takes them, `vnl_qr<float>`'s inverse of the 5 x 5 product) for a vertex with at
/// least 5 neighbours whose product inverts with finite numbers and no rank-deficient column, of
/// which the matrices print or note nothing; only the coefficient `e` (the inverse's 5th row) is
/// carried through. `None` otherwise: the caller takes [`fit`].
fn fit_fast(mris: &Mris, vno: usize, b: &mut FastBuf) -> Option<f32> {
    let vt = mris.topology(vno);
    let v = mris.vertex(vno);
    let m = usize::try_from(vt.vtotal).unwrap_or(0);
    if m < 5 {
        return None;
    }
    let list = &vt.v.as_deref()?[..m];
    let n_ = [v.nx, v.ny, v.nz];
    let e1 = [v.e1x, v.e1y, v.e1z];
    let e2 = [v.e2x, v.e2y, v.e2z];
    for c in b.cols.iter_mut() {
        c.clear();
    }
    b.h.clear();
    for &vn_no in list {
        let vn = mris.vertex(usize::try_from(vn_no).ok()?);
        let nbr = [sub(vn.x, v.x), sub(vn.y, v.y), sub(vn.z, v.z)];
        let ui = dot(e1, nbr);
        let vi = dot(e2, nbr);
        b.h.push(dot(nbr, n_));
        b.cols[0].push(mul(ui, ui));
        b.cols[1].push(mul(vi, vi));
        b.cols[2].push(ui);
        b.cols[3].push(vi);
        b.cols[4].push(1.0);
    }
    // XᵀX: row r of Xᵀ (column r of X) by column c of X
    let mut xtx = [0f32; 25];
    for r in 0..5 {
        for c in 0..5 {
            xtx[r * 5 + c] = dot_float(&b.cols[r], &b.cols[c]);
        }
    }
    let qr = Qr::<f32>::new(&xtx, 5, 5);
    if qr.determinant() == 0.0 {
        return None;
    }
    let (inv, infos) = qr.inverse();
    if infos.iter().any(|&i| i > 0) || inv.iter().any(|x| !x.is_finite()) {
        return None;
    }
    // the pseudo-inverse's 5th row: the inverse's 5th row by each column of Xᵀ (row of X)
    let row5 = &inv[20..25];
    b.pinv5.clear();
    for j in 0..m {
        let xrow = [
            b.cols[0][j],
            b.cols[1][j],
            b.cols[2][j],
            b.cols[3][j],
            b.cols[4][j],
        ];
        b.pinv5.push(dot_float(row5, &xrow));
    }
    Some(dot_float(&b.pinv5, &b.h))
}

/// The fits of every unripped vertex (`None` for a ripped one), on the run's threads; on one thread
/// in vertex order when a part printed or noted anything (then `out` and `err` get the messages in
/// FreeSurfer's one-thread order).
fn fits(g: &mut Globals, io: &mut Io, mris: &Mris) -> Result<Vec<Option<Fit>>, Fatal> {
    let n = nverts(mris);
    let gdiag_no = g.gdiag_no;
    let serial = |g: &mut Globals, io: &mut Io| -> Result<Vec<Option<Fit>>, Fatal> {
        let mut v_p = None;
        let mut fb = FastBuf::default();
        let mut all = Vec::with_capacity(n);
        for vno in 0..n {
            if mris.vertex(vno).ripflag != 0 {
                all.push(None);
                continue;
            }
            let keep = vno as i32 == gdiag_no;
            if !keep && let Some(e) = fit_fast(mris, vno, &mut fb) {
                all.push(Some(Fit {
                    e: Some(e),
                    data: Vec::new(),
                }));
                continue;
            }
            all.push(Some(fit(g, io.out, io.err, mris, vno, &mut v_p, keep)?));
        }
        Ok(all)
    };
    let ps = par::parts(g.threads, n);
    if ps.len() <= 1 {
        return serial(g, io);
    }
    let gerror = g.gerror;
    let items: Vec<Globals> = ps
        .iter()
        .map(|_| {
            let mut gl = g.clone();
            gl.notices = Notices::new(g.notices.mode());
            gl
        })
        .collect();
    type Part = (Result<Vec<Option<Fit>>, Fatal>, bool);
    let done: Vec<Part> = par::run_parts(&ps, items, |lo, hi, mut gl| {
        let (mut o, mut e) = (Vec::new(), Vec::new());
        let mut v_p = None;
        let mut fb = FastBuf::default();
        let mut all = Vec::with_capacity(hi - lo);
        for vno in lo..hi {
            if mris.vertex(vno).ripflag != 0 {
                all.push(None);
                continue;
            }
            let keep = vno as i32 == gdiag_no;
            if !keep && let Some(x) = fit_fast(mris, vno, &mut fb) {
                all.push(Some(Fit {
                    e: Some(x),
                    data: Vec::new(),
                }));
                continue;
            }
            match fit(&mut gl, &mut o, &mut e, mris, vno, &mut v_p, keep) {
                Ok(x) => all.push(Some(x)),
                Err(f) => return (Err(f), false),
            }
        }
        let quiet = o.is_empty() && e.is_empty() && gl.notices.is_empty() && gl.gerror == gerror;
        (Ok(all), quiet)
    });
    if done.iter().all(|(r, q)| r.is_ok() && *q) {
        let mut all = Vec::with_capacity(n);
        for (r, _) in done {
            all.extend(r.unwrap_or_default());
        }
        return Ok(all);
    }
    serial(g, io)
}

/// Every unripped vertex's constant term `e` (`None` for a ripped vertex or a fit that failed) with
/// the surface's tangent planes computed first, and whether nothing was printed or noted by the
/// fits: the placement's gradient then takes the ones its error computed at the same positions
/// (relay 79 of track D, [`crate::position`]).
pub(crate) fn constants(
    g: &mut Globals,
    io: &mut Io,
    mris: &mut Mris,
) -> Result<Vec<Option<f32>>, Fatal> {
    props::compute_tangent_planes(g, io, mris);
    Ok(fits(g, io, mris)?
        .into_iter()
        .map(|f| f.and_then(|f| f.e))
        .collect())
}

/// One vertex's constant term from columns of positions, `x` its own, `n` its normal (relay 79 of
/// track D, speed): [`fit_fast`]'s operations in one pass over the neighbours, the 5 x 5 product
/// factored in place and only the last row of its inverse solved for. `None` where a number is out
/// of the ordinary (a diagonal of the factor below 1e-3, an entry above 1e3: with those bounds the
/// whole inverse is finite and nothing is printed); the caller then takes the general fits.
#[inline]
pub(crate) fn constant(
    x: [f32; 3],
    n: [f32; 3],
    nbrs: impl Iterator<Item = [f32; 3]> + Clone,
) -> Option<f32> {
    let (e1, e2) = props::tangent_plane(n[0], n[1], n[2]).0;
    let dot = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let row = |y: [f32; 3]| -> ([f32; 5], f32) {
        let d = [y[0] - x[0], y[1] - x[1], y[2] - x[2]];
        let (u, v) = (dot(e1, d), dot(e2, d));
        ([u * u, v * v, u, v, 1.0], dot(d, n))
    };
    // the product's upper half, each entry summed neighbour by neighbour
    let mut m = [[0f32; 5]; 5];
    let mut count = 0;
    for y in nbrs.clone() {
        let (r, _) = row(y);
        for i in 0..5 {
            for j in 0..5 {
                m[i][j] += r[i] * r[j];
            }
        }
        count += 1;
    }
    if count < 5 {
        return None;
    }
    let last = last_row(m)?;
    // the pseudo-inverse's last row by the heights
    let mut e = 0f32;
    for y in nbrs {
        let (r, h) = row(y);
        let p = last[0] * r[0] + last[1] * r[1] + last[2] * r[2] + last[3] * r[3] + last[4] * r[4];
        e += h * p;
    }
    e.is_finite().then_some(e)
}

/// One unripped vertex's constant term by [`fit_fast`], its tangent plane made first.
pub(crate) fn constant_general(mris: &mut Mris, vno: usize) -> Option<f32> {
    let v = mris.vertex_mut(vno);
    let (e1, e2) = props::tangent_plane(v.nx, v.ny, v.nz).0;
    (v.e1x, v.e1y, v.e1z) = (e1[0], e1[1], e1[2]);
    (v.e2x, v.e2y, v.e2z) = (e2[0], e2[1], e2[2]);
    fit_fast(mris, vno, &mut FastBuf::default())
}

/// The last row of the inverse of the symmetric matrix `m` as `vnl_qr<float>` solves for it
/// ([`Qr`]'s operations on fixed arrays): LINPACK's reflections, each applied to the identity's
/// columns, whose last elements the factor's last diagonal divides. `None` as [`constant`] says.
#[inline]
#[allow(clippy::needless_range_loop)] // LINPACK's indices
fn last_row(m: [[f32; 5]; 5]) -> Option<[f32; 5]> {
    // (column by column; symmetric)
    let mut x = m;
    // the identity's columns, transformed: `q[row][column]`
    let mut q = [[0f32; 5]; 5];
    for (i, r) in q.iter_mut().enumerate() {
        r[i] = 1.0;
    }
    let mut det = 0f32;
    let ordinary = |r: f32| r.abs() >= 1e-3 && r.abs() <= 1e3;
    for l in 0..4 {
        // `snrm2`
        let (mut scale, mut ssq) = (0f32, 1f32);
        for &v in &x[l][l..] {
            if v != 0.0 {
                let a = v.abs();
                if scale < a {
                    let r = scale / a;
                    ssq = r * r * ssq + 1.0;
                    scale = a;
                } else {
                    let r = a / scale;
                    ssq += r * r;
                }
            }
        }
        let mut norm = (f64::from(ssq).sqrt() * f64::from(scale)) as f32;
        if x[l][l] != 0.0 && x[l][l] < 0.0 {
            norm = -norm;
        }
        if !ordinary(norm) {
            return None;
        }
        let k = 1.0 / norm;
        let mut v = x[l];
        for c in &mut v[l..] {
            *c *= k;
        }
        v[l] += 1.0;
        for j in l + 1..5 {
            let mut t = 0f32;
            for i in l..5 {
                t += v[i] * x[j][i];
            }
            let t = -t / v[l];
            if t != 0.0 {
                for i in l..5 {
                    x[j][i] += t * v[i];
                }
            }
            if x[j][l].abs() > 1e3 {
                return None;
            }
        }
        // (`qraux` is not 0: at least 1 here)
        let mut t = [0f32; 5];
        for i in l..5 {
            for c in 0..5 {
                t[c] += v[i] * q[i][c];
            }
        }
        for c in &mut t {
            *c = -*c / v[l];
        }
        for i in l..5 {
            for c in 0..5 {
                let y = t[c] * v[i] + q[i][c];
                q[i][c] = if t[c] == 0.0 { q[i][c] } else { y };
            }
        }
        det = if l == 0 { -norm } else { det * norm };
    }
    let last = x[4][4];
    if !ordinary(last) || det * -last == 0.0 {
        return None;
    }
    Some(q[4].map(|v| v / last))
}

/// The diagnostic vertex's data file `qcurv.dat` (`fopen(.., "w")` in the current folder): one
/// line `<nbr %d> <u %f> <v %f> <height %f>` per neighbour. FS-1309: FreeSurfer writes without
/// checking the file was created and crashes where it was not; larmorx writes nothing then
/// (`reproduce`: the crash's status 139).
fn write_qcurv(
    g: &mut Globals,
    dir: Option<&Path>,
    data: &[(i32, f32, f32, f32)],
) -> Result<(), Fatal> {
    let mut s = String::new();
    for &(n, u, v, h) in data {
        s.push_str(&format!(
            "{n} {:.6} {:.6} {:.6}\n",
            f64::from(u),
            f64::from(v),
            f64::from(h)
        ));
    }
    let path = match dir {
        Some(d) => d.join("qcurv.dat"),
        None => Path::new("qcurv.dat").to_path_buf(),
    };
    if std::fs::write(&path, s).is_err() {
        g.notices.add(
            &FS_1309,
            "mris_inflate -curv: qcurv.dat cannot be created: nothing written (FreeSurfer writes through the missing file and crashes)",
        );
        if g.notices.reproduce() {
            return Err(Fatal::Exit(139));
        }
    }
    Ok(())
}

/// `mrisComputeQuadraticCurvatureTerm(mris, l_curv)`: nothing when `l_curv` is 0. The tangent
/// planes ([`props::compute_tangent_planes`]); then each unripped vertex's fit (a vertex whose
/// pseudo-inverse fails is skipped): `e` times `l_curv` (in double, stored as `float`) times the
/// normal added to the gradient (in `float`). The diagnostic vertex (`Gdiag_no`) writes its fit's
/// data to `qcurv.dat` and prints `v <vno> curvature term:      (<%2.3f>, <%2.3f>, <%2.3f>),
/// e=<%2.1f>`.
pub fn quadratic_curvature_term(
    g: &mut Globals,
    io: &mut Io,
    dir: Option<&Path>,
    mris: &mut Mris,
    l_curv: f64,
) -> Result<i32, Fatal> {
    if fzero(l_curv) {
        return Ok(NO_ERROR);
    }
    props::compute_tangent_planes(g, io, mris);
    let all = fits(g, io, mris)?;
    for (vno, fit) in all.into_iter().enumerate() {
        let Some(fit) = fit else { continue };
        if vno as i32 == g.gdiag_no {
            write_qcurv(g, dir, &fit.data)?;
        }
        let Some(e) = fit.e else { continue };
        let e = mul64(f64::from(e), l_curv) as f32;
        let v = mris.vertex_mut(vno);
        let d = [mul(e, v.nx), mul(e, v.ny), mul(e, v.nz)];
        v.dx = add(v.dx, d[0]);
        v.dy = add(v.dy, d[1]);
        v.dz = add(v.dz, d[2]);
        if vno as i32 == g.gdiag_no {
            let _ = writeln!(
                io.out,
                "v {vno} curvature term:      ({}, {}, {}), e={}",
                f(f64::from(d[0]), 3),
                f(f64::from(d[1]), 3),
                f(f64::from(d[2]), 3),
                f(f64::from(e), 1)
            );
        }
    }
    Ok(NO_ERROR)
}

/// `mrisComputeQuadraticCurvatureSSE(mris, l_curv)`: 0 when `l_curv` is 0. Otherwise the tangent
/// planes and each unripped vertex's fit as in [`quadratic_curvature_term`]; the squares of the
/// constant terms are summed (the diagnostic vertex prints `v <vno>: e=<%2.2f>, curvature sse
/// <%2.2f>`), but FreeSurfer returns 0 (FS-1306: the sum is dropped, so the curvature never weighs
/// in the SSE; kept, rule D).
pub fn quadratic_curvature_sse(
    g: &mut Globals,
    io: &mut Io,
    mris: &mut Mris,
    l_curv: f64,
) -> Result<f64, Fatal> {
    if fzero(l_curv) {
        return Ok(f64::from(NO_ERROR));
    }
    props::compute_tangent_planes(g, io, mris);
    let all = fits(g, io, mris)?;
    let mut sse = 0.0f64;
    for (vno, fit) in all.into_iter().enumerate() {
        let Some(Fit { e: Some(e), .. }) = fit else {
            continue;
        };
        let e2 = mul(e, e);
        sse = add64(sse, f64::from(e2));
        if vno as i32 == g.gdiag_no {
            let _ = writeln!(
                io.out,
                "v {vno}: e={}, curvature sse {}",
                f(f64::from(e), 2),
                f(f64::from(e2), 2)
            );
        }
    }
    let _ = sse;
    Ok(f64::from(NO_ERROR))
}

/// For the tests (relay 71 of track D): each unripped vertex's fit by both paths ([`fit_fast`] and
/// [`fit`], the tangent planes as they stand): the count of vertices the plain arrays took, of those
/// whose two `e` have the same bits with nothing printed or noted by the matrices, and of those the
/// plain arrays left to the matrices.
pub fn compare_fit_paths(g: &mut Globals, mris: &Mris) -> Result<(usize, usize, usize), Fatal> {
    let (mut fast, mut same, mut slow) = (0, 0, 0);
    let mut fb = FastBuf::default();
    let mut v_p = None;
    for vno in 0..nverts(mris) {
        if mris.vertex(vno).ripflag != 0 {
            continue;
        }
        let quick = fit_fast(mris, vno, &mut fb);
        let mut gl = g.clone();
        gl.notices = Notices::new(g.notices.mode());
        let (mut o, mut e) = (Vec::new(), Vec::new());
        let full = fit(&mut gl, &mut o, &mut e, mris, vno, &mut v_p, false)?;
        match quick {
            Some(q) => {
                fast += 1;
                let quiet = o.is_empty() && e.is_empty() && gl.notices.is_empty();
                if quiet && full.e.map(f32::to_bits) == Some(q.to_bits()) {
                    same += 1;
                }
            }
            None => slow += 1,
        }
    }
    Ok((fast, same, slow))
}
