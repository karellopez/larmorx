// SPDX-License-Identifier: Apache-2.0 AND BSD-3-Clause
//! vnl's singular value decomposition in single precision (`vnl_svd<float>`) and its
//! `solve`.
//!
//! ITK's B-spline filters (`BSplineControlPointImageFilter`,
//! `BSplineScatteredDataPointSetToImageFilter`) compute the coefficients that refine a
//! control-point lattice to twice its resolution with `vnl_svd<float>(R).solve(S)`, so N4's
//! bias field depends on the last bits of this float SVD. It is LINPACK's `ssvdc` as
//! translated by f2c in VXL's `v3p/netlib`, ported operation for operation with the
//! single-precision BLAS it calls. Two f2c details matter: `snrm2` and `srotg` multiply a
//! float by the **double** square root before rounding (`scale * sqrt(ssq)` with `sqrt` of
//! `doublereal`), and `sdot`/`snrm2` return `doublereal` (exact, as the float they hold). The
//! other operations are single precision, as gcc evaluates f2c's `real` arithmetic on x86-64
//! (`FLT_EVAL_METHOD` 0); a double square root of a float rounded back to float is the float
//! square root, as is a double quotient of floats rounded to float.
//!
//! Ported from VXL as bundled with ITK v5.4.5 (BSD licence; LINPACK and BLAS from netlib):
//! `core/vnl/algo/vnl_svd.hxx` (the constructor, `solve(vnl_matrix)`), `core/vnl/vnl_matrix.h`
//! (`operator*`), `v3p/netlib/linpack/ssvdc.c`, `v3p/netlib/blas/{snrm2,sdot,saxpy,sscal,srot,
//! srotg}.c` and `v3p/netlib/libf2c/r_sign.c`. The double-precision version is
//! [`crate::vnl_svd`].

// Original copyright and licence (BSD-3-Clause) notice of VXL
// (Modules/ThirdParty/VNL/src/vxl/core/vxl_copyright.h in ITK v5.4.5):
//
//   Copyright 2000-2013 VXL Contributors
//   All rights reserved.
//
//   Redistribution and use in source and binary forms, with or without
//   modification, are permitted provided that the following conditions
//   are met:
//
//   * Redistributions of source code must retain the above copyright
//     notice, this list of conditions and the following disclaimer.
//
//   * Redistributions in binary form must reproduce the above copyright
//     notice, this list of conditions and the following disclaimer in the
//     documentation and/or other materials provided with the distribution.
//
//   * Neither the names of the copyright holders nor the names of their
//     contributors may be used to endorse or promote products derived
//     from this software without specific prior written permission.
//
//   THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS
//   "AS IS" AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT
//   LIMITED TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS
//   FOR A PARTICULAR PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL THE
//   COPYRIGHT HOLDER OR CONTRIBUTORS BE LIABLE FOR ANY DIRECT,
//   INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES
//   (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR
//   SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION)
//   HOWEVER CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN CONTRACT,
//   STRICT LIABILITY, OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE)
//   ARISING IN ANY WAY OUT OF THE USE OF THIS SOFTWARE, EVEN IF ADVISED
//   OF THE POSSIBILITY OF SUCH DAMAGE.
//
// LINPACK (ssvdc) and the reference BLAS are netlib software, distributed by VXL as above.

// The loops keep LINPACK's 1-based Fortran indices, so the port can be checked line by line
// against ssvdc.c.
#![allow(clippy::needless_range_loop)]
// LINPACK's tests are kept as written where a NaN takes the other branch (`!(s >= 0.0)`).
#![allow(clippy::neg_cmp_op_on_partial_ord)]

// ------------------------------------------------------------------------------------------------
// Single-precision reference BLAS (unit stride), as f2c translated them.
//
// Every `+`, `-`, `*` and `/` below and in `ssvdc` is an `ItkReal::sse_*` operation: of two NaN
// operands x86-64 passes on the first source's, and a NaN made from numbers (`inf - inf`, `0 * inf`)
// is SSE's default NaN with the sign bit set, on every platform. GCC keeps the source's expression
// trees but chooses, per statement (and per vectorized or unrolled position in the kernels), which
// operand of a `+` or `*` comes first; the order here is the official build's (ITK 4.13.2's netlib
// as GCC 8.4.0 compiles it at `-O3`, `ssvdc.c` with `-ffloat-store`), read from its object code and,
// for the vectorized `srot`, by running it on NaNs with distinct payloads
// (validation/probes/fs-vnl/order/svd, family `svdnan`). Finite results do not depend on it.

use crate::itk_real::ItkReal;
use crate::vnl_qr::{axpy_t, dot_t, nrm2_t, scal_t};

/// `snrm2`: the scaled sum of squares in float; the norm is `sqrt(ssq) * scale` with the square
/// root in double, rounded to float once ([`crate::vnl_qr`]'s kernel: the same netlib function).
fn snrm2(x: &[f32]) -> f32 {
    nrm2_t(x)
}

/// `sdot` with its unrolling by five (float accumulation, left to right).
fn sdot(x: &[f32], y: &[f32]) -> f32 {
    dot_t(x, y)
}

/// `y += a·x`; nothing when `a == 0`.
fn saxpy(a: f32, x: &[f32], y: &mut [f32]) {
    axpy_t(a, x, y);
}

/// `x = a·x`.
fn sscal(a: f32, x: &mut [f32]) {
    scal_t(a, x);
}

/// f2c's `abs(x)`: `x >= 0 ? x : -x` (a NaN's sign is flipped, as C's negation flips it).
#[inline]
fn abs_m(x: f32) -> f32 {
    if x >= 0.0 { x } else { -x }
}

/// `srot`'s operand orders: for element `i`, `x' = A(M1(c, x), M2(s, y))` and
/// `y' = M3(c, y) - M4(s, x)`, the letters giving `M1 M2 A M3 M4` (`N`: the source's left operand
/// first, `c` or `c·x`; `S`: the right one). Fewer than four elements: a scalar loop; otherwise
/// blocks of four (vectorized), then the remaining one to three elements, each in its own code.
const SROT_SHORT: &[u8; 5] = b"SSSSN";
const SROT_BLOCK: &[u8; 5] = b"SSNNS";
const SROT_REST: [&[u8; 5]; 3] = [b"NNSNN", b"NNNNS", b"NSSNN"];

/// `srot`: the plane rotation `x' = c·x + s·y`, `y' = c·y - s·x` of two vectors.
#[doc(hidden)]
pub fn srot(x: &mut [f32], y: &mut [f32], c: f32, s: f32) {
    let n = x.len();
    let blocks = if n < 4 { 0 } else { n - n % 4 };
    let mul = |first: u8, a: f32, b: f32| {
        if first == b'N' {
            a.sse_mul(b)
        } else {
            b.sse_mul(a)
        }
    };
    for (i, (xi, yi)) in x.iter_mut().zip(y.iter_mut()).enumerate() {
        let o = if n < 4 {
            SROT_SHORT
        } else if i < blocks {
            SROT_BLOCK
        } else {
            SROT_REST[i - blocks]
        };
        let (xv, yv) = (*xi, *yi);
        let (m1, m2) = (mul(o[0], c, xv), mul(o[1], s, yv));
        let t = if o[2] == b'N' {
            m1.sse_add(m2)
        } else {
            m2.sse_add(m1)
        };
        *yi = mul(o[3], c, yv).sse_sub(mul(o[4], s, xv));
        *xi = t;
    }
}

/// `srotg`: the Givens rotation zeroing `b`; returns `(r, z, c, s)` (`sa` and `sb` on exit,
/// and `c`, `s`). `r = r_sign(1, roe) * (scale * sqrt(...))` in double: a NaN `r` keeps its sign
/// whatever `roe`'s.
#[doc(hidden)]
pub fn srotg(sa: f32, sb: f32) -> (f32, f32, f32, f32) {
    let roe = if abs_m(sa) > abs_m(sb) { sa } else { sb };
    let scale = abs_m(sa).sse_add(abs_m(sb));
    if scale == 0.0 {
        return (0.0, 0.0, 1.0, 0.0);
    }
    let r1 = sa.sse_div(scale);
    let r2 = sb.sse_div(scale);
    let ssq = f64::from(r1.sse_mul(r1).sse_add(r2.sse_mul(r2)));
    let r = f64::from(scale).sse_mul(ssq.sqrt()) as f32;
    let sign = if roe >= 0.0 { 1.0f64 } else { -1.0 };
    let r = sign.sse_mul(f64::from(r)) as f32;
    let c = sa.sse_div(r);
    let s = sb.sse_div(r);
    let mut z = 1.0f32;
    if abs_m(sa) > abs_m(sb) {
        z = s;
    }
    if abs_m(sb) >= abs_m(sa) && c != 0.0 {
        z = 1.0f32.sse_div(c);
    }
    (r, z, c, s)
}

/// f2c's `r_sign(a, b)`: |a| with the sign of b (b ≥ 0 counts as positive).
fn r_sign(a: f32, b: f32) -> f32 {
    let x = if a >= 0.0 { a } else { -a };
    if b >= 0.0 { x } else { -x }
}

/// LINPACK's `t = -sdot(...) / x(l, l)`: `sdot` returns a double, so the quotient is the double
/// `-dot / (double)x` rounded to float (the float quotient, NaNs as SSE passes them on).
fn neg_dot_over(dot: f32, x: f32) -> f32 {
    (-f64::from(dot)).sse_div(f64::from(x)) as f32
}

/// f2c's `max`/`dmax` macro: `a >= b ? a : b`.
fn fmax(a: f32, b: f32) -> f32 {
    if a >= b { a } else { b }
}

/// Column-major matrix with LINPACK's 1-based indexing.
struct Fortran {
    data: Vec<f32>,
    ld: usize,
}

impl Fortran {
    fn new(rows: usize, cols: usize) -> Self {
        Fortran {
            data: vec![0.0; rows * cols],
            ld: rows,
        }
    }

    #[inline]
    fn idx(&self, i: usize, j: usize) -> usize {
        (i - 1) + (j - 1) * self.ld
    }

    #[inline]
    fn at(&self, i: usize, j: usize) -> f32 {
        self.data[self.idx(i, j)]
    }

    #[inline]
    fn set(&mut self, i: usize, j: usize, v: f32) {
        let k = self.idx(i, j);
        self.data[k] = v;
    }

    fn col(&self, i: usize, j: usize, len: usize) -> &[f32] {
        let k = self.idx(i, j);
        &self.data[k..k + len]
    }

    fn col_mut(&mut self, i: usize, j: usize, len: usize) -> &mut [f32] {
        let k = self.idx(i, j);
        &mut self.data[k..k + len]
    }

    /// Two disjoint column segments: (rows i.. of column ja, rows i.. of column jb), ja ≠ jb.
    fn two_cols(&mut self, i: usize, ja: usize, jb: usize, len: usize) -> (&mut [f32], &mut [f32]) {
        let (ka, kb) = (self.idx(i, ja), self.idx(i, jb));
        if ka < kb {
            let (lo, hi) = self.data.split_at_mut(kb);
            (&mut lo[ka..ka + len], &mut hi[..len])
        } else {
            let (lo, hi) = self.data.split_at_mut(ka);
            (&mut hi[..len], &mut lo[kb..kb + len])
        }
    }
}

/// The SVD of a `rows × cols` float matrix (row-major input), as `vnl_svd<float>` computes
/// it: `(U (rows × cols, column-major), w (singular values, ≥ 0), V (cols × cols,
/// column-major))`, or `None` if LINPACK fails to converge ([`SvdF32::info`] not 0). Requires
/// `rows ≥ cols` (economy size, `job = 21`).
pub fn vnl_svd_f32(m: &[f32], rows: usize, cols: usize) -> Option<(Vec<f32>, Vec<f32>, Vec<f32>)> {
    let svd = vnl_svd_f32_full(m, rows, cols);
    (svd.info == 0).then_some((svd.u, svd.w, svd.v))
}

/// What `vnl_svd<float>` holds after LINPACK's `ssvdc`: `U`, `W` and `V` (as
/// [`vnl_svd_f32`] returns them), whether or not it converged, and `ssvdc`'s `info`.
#[derive(Clone, Debug, PartialEq)]
pub struct SvdF32 {
    /// `U` (rows × cols, column-major).
    pub u: Vec<f32>,
    /// The singular values' magnitudes (`W`'s diagonal; 0 beyond `min(rows + 1, cols)`).
    pub w: Vec<f32>,
    /// `V` (cols × cols, column-major).
    pub v: Vec<f32>,
    /// LINPACK's `info`: 0, or the `m` of its main loop when it stopped (the singular values
    /// `info + 1 ..` and their vectors are correct): after 1,000 QR steps on one value (VNL then
    /// prints its "suspicious return value" lines and marks the decomposition invalid), or where
    /// VNL would never return (ITK-116: the port stops there with this `info`).
    pub info: usize,
    /// larmorx's own: ITK-116 when VNL would never return.
    pub notices: Vec<crate::defects::Notice>,
}

impl SvdF32 {
    /// Whether VNL's SVD would never return on this matrix (ITK-116).
    pub fn never_returns(&self) -> bool {
        self.notices.iter().any(|n| n.defect.id == "ITK-116")
    }
}

/// [`vnl_svd_f32`] with `ssvdc`'s `info`, the decomposition as VNL keeps it when `info` is not 0,
/// and the notices.
#[allow(clippy::many_single_char_names)]
pub fn vnl_svd_f32_full(m: &[f32], rows: usize, cols: usize) -> SvdF32 {
    let (n, p) = (rows, cols);
    assert!(n >= p && p > 0 && m.len() == n * p);
    let mut x = Fortran::new(n, p);
    for i in 0..n {
        for j in 0..p {
            x.set(i + 1, j + 1, m[i * p + j]);
        }
    }
    let mm_len = (n + 1).min(p);
    let mut s = vec![0.0f32; mm_len + 1]; // 1-based
    let mut e = vec![0.0f32; p + 1];
    let mut u = Fortran::new(n, p);
    let mut v = Fortran::new(p, p);
    let mut work = vec![0.0f32; n + 1];
    let ncu = n.min(p); // job = 21: jobu = 2
    let (wantu, wantv) = (true, true);

    // Householder reduction to bidiagonal form.
    let nct = (n - 1).min(p);
    let nrt = 0.max((p as isize - 2).min(n as isize)) as usize;
    let lu = nct.max(nrt);
    for l in 1..=lu {
        let lp1 = l + 1;
        if l <= nct {
            s[l] = snrm2(x.col(l, l, n - l + 1));
            if s[l] != 0.0 {
                if x.at(l, l) != 0.0 {
                    s[l] = r_sign(s[l], x.at(l, l));
                }
                let scale = 1.0f32.sse_div(s[l]);
                sscal(scale, x.col_mut(l, l, n - l + 1));
                x.set(l, l, 1.0f32.sse_add(x.at(l, l)));
            }
            s[l] = -s[l];
        }
        if p >= lp1 {
            for j in lp1..=p {
                if l <= nct && s[l] != 0.0 {
                    let t = neg_dot_over(
                        sdot(x.col(l, l, n - l + 1), x.col(l, j, n - l + 1)),
                        x.at(l, l),
                    );
                    let (xl, xj) = x.two_cols(l, l, j, n - l + 1);
                    saxpy(t, xl, xj);
                }
                e[j] = x.at(l, j);
            }
        }
        if wantu && l <= nct {
            for i in l..=n {
                u.set(i, l, x.at(i, l));
            }
        }
        if l <= nrt {
            e[l] = snrm2(&e[lp1..=p]);
            if e[l] != 0.0 {
                if e[lp1] != 0.0 {
                    e[l] = r_sign(e[l], e[lp1]);
                }
                let scale = 1.0f32.sse_div(e[l]);
                sscal(scale, &mut e[lp1..=p]);
                e[lp1] = 1.0f32.sse_add(e[lp1]);
            }
            e[l] = -e[l];
            if lp1 <= n && e[l] != 0.0 {
                for w in work.iter_mut().take(n + 1).skip(lp1) {
                    *w = 0.0;
                }
                for j in lp1..=p {
                    saxpy(e[j], x.col(lp1, j, n - l), &mut work[lp1..=n]);
                }
                for j in lp1..=p {
                    let a = (-e[j]).sse_div(e[lp1]);
                    saxpy(a, &work[lp1..=n], x.col_mut(lp1, j, n - l));
                }
            }
            if wantv {
                for i in lp1..=p {
                    v.set(i, l, e[i]);
                }
            }
        }
    }

    // The final bidiagonal matrix of order m.
    let mut m_ = p.min(n + 1);
    let nctp1 = nct + 1;
    let nrtp1 = nrt + 1;
    if nct < p {
        s[nctp1] = x.at(nctp1, nctp1);
    }
    if n < m_ {
        s[m_] = 0.0;
    }
    if nrtp1 < m_ {
        e[nrtp1] = x.at(nrtp1, m_);
    }
    e[m_] = 0.0;

    // Generate U.
    if wantu {
        if ncu >= nctp1 {
            for j in nctp1..=ncu {
                for i in 1..=n {
                    u.set(i, j, 0.0);
                }
                u.set(j, j, 1.0);
            }
        }
        for ll in 1..=nct {
            let l = nct - ll + 1;
            if s[l] != 0.0 {
                let lp1 = l + 1;
                if ncu >= lp1 {
                    for j in lp1..=ncu {
                        let t = neg_dot_over(
                            sdot(u.col(l, l, n - l + 1), u.col(l, j, n - l + 1)),
                            u.at(l, l),
                        );
                        let (ul, uj) = u.two_cols(l, l, j, n - l + 1);
                        saxpy(t, ul, uj);
                    }
                }
                sscal(-1.0, u.col_mut(l, l, n - l + 1));
                u.set(l, l, 1.0f32.sse_add(u.at(l, l)));
                for i in 1..l {
                    u.set(i, l, 0.0);
                }
            } else {
                for i in 1..=n {
                    u.set(i, l, 0.0);
                }
                u.set(l, l, 1.0);
            }
        }
    }

    // Generate V.
    if wantv {
        for ll in 1..=p {
            let l = p - ll + 1;
            let lp1 = l + 1;
            if l <= nrt && e[l] != 0.0 {
                for j in lp1..=p {
                    let t = neg_dot_over(
                        sdot(v.col(lp1, l, p - l), v.col(lp1, j, p - l)),
                        v.at(lp1, l),
                    );
                    let (vl, vj) = v.two_cols(lp1, l, j, p - l);
                    saxpy(t, vl, vj);
                }
            }
            for i in 1..=p {
                v.set(i, l, 0.0);
            }
            v.set(l, l, 1.0);
        }
    }

    // Main iteration loop for the singular values.
    let mm = m_;
    let mut iter = 0;
    let maxit = 1000;
    let mut info = 0usize;
    let mut notices = Vec::new();
    // The deflation and splitting steps (kases 1 and 2) do not count as iterations: on an
    // infinite or NaN entry they can come back to the same singular values and superdiagonal for
    // ever (ITK-116). The state the next pass reads (s, e, m, iter; a NaN counted as one, as its
    // bits decide nothing) is compared with one saved at the powers of two (Brent's cycle
    // detection); U and V never feed back.
    // (the state compared in place with the saved one, which is rewritten in place: no
    // allocation per pass; speed, relay 67 of FreeSurfer's track D)
    let bits = |y: &f32| if y.is_nan() { u32::MAX } else { y.to_bits() };
    let save = |saved: &mut Vec<u32>, s: &[f32], e: &[f32], m: usize, iter: usize| {
        saved.clear();
        saved.extend(s.iter().chain(e.iter()).map(bits));
        saved.push(m as u32);
        saved.push(iter as u32);
    };
    let same = |saved: &[u32], s: &[f32], e: &[f32], m: usize, iter: usize| -> bool {
        let k = s.len() + e.len();
        saved.len() == k + 2
            && saved[k] == m as u32
            && saved[k + 1] == iter as u32
            && s.iter()
                .chain(e.iter())
                .map(bits)
                .eq(saved[..k].iter().copied())
    };
    let mut saved = Vec::with_capacity(s.len() + e.len() + 2);
    save(&mut saved, &s, &e, m_, iter);
    let (mut power, mut steps) = (1u64, 0u64);
    while m_ != 0 {
        if iter >= maxit {
            info = m_;
            break;
        }
        let mut l = 0usize;
        for ll in 1..=m_ {
            l = m_ - ll;
            if l == 0 {
                break;
            }
            let test = s[l].abs() + s[l + 1].abs();
            let ztest = test + e[l].abs();
            if ztest == test {
                e[l] = 0.0;
                break;
            }
        }
        let kase;
        if l == m_ - 1 {
            kase = 4;
        } else {
            let lp1 = l + 1;
            let mp1 = m_ + 1;
            let mut ls = 0usize;
            for lls in lp1..=mp1 {
                ls = m_ + lp1 - lls;
                if ls == l {
                    break;
                }
                let mut test = 0.0f32;
                if ls != m_ {
                    test += e[ls].abs();
                }
                if ls != l + 1 {
                    test += e[ls - 1].abs();
                }
                let ztest = test + s[ls].abs();
                if ztest == test {
                    s[ls] = 0.0;
                    break;
                }
            }
            if ls == l {
                kase = 3;
            } else if ls == m_ {
                kase = 1;
            } else {
                kase = 2;
                l = ls;
            }
        }
        l += 1;
        match kase {
            1 => {
                // Deflate negligible s[m].
                let mm1 = m_ - 1;
                let mut f = e[m_ - 1];
                e[m_ - 1] = 0.0;
                for kk in l..=mm1 {
                    let k = mm1 - kk + l;
                    let (r, _, cs, sn) = srotg(s[k], f);
                    s[k] = r;
                    if k != l {
                        f = (-sn).sse_mul(e[k - 1]);
                        e[k - 1] = e[k - 1].sse_mul(cs);
                    }
                    if wantv {
                        let (vk, vm) = v.two_cols(1, k, m_, p);
                        srot(vk, vm, cs, sn);
                    }
                }
            }
            2 => {
                // Split at negligible s[l].
                let mut f = e[l - 1];
                e[l - 1] = 0.0;
                for k in l..=m_ {
                    let (r, _, cs, sn) = srotg(s[k], f);
                    s[k] = r;
                    f = (-sn).sse_mul(e[k]);
                    e[k] = e[k].sse_mul(cs);
                    if wantu {
                        let (uk, ul) = u.two_cols(1, k, l - 1, n);
                        srot(uk, ul, cs, sn);
                    }
                }
            }
            3 => {
                // One QR step: the shift.
                let scale = fmax(
                    fmax(
                        fmax(fmax(abs_m(s[m_]), abs_m(s[m_ - 1])), abs_m(e[m_ - 1])),
                        abs_m(s[l]),
                    ),
                    abs_m(e[l]),
                );
                let sm = s[m_].sse_div(scale);
                let smm1 = s[m_ - 1].sse_div(scale);
                let emm1 = e[m_ - 1].sse_div(scale);
                let sl = s[l].sse_div(scale);
                let el = e[l].sse_div(scale);
                // `/ 2` is `0.5 *` in the official build (the same value).
                let b = 0.5f32.sse_mul(
                    smm1.sse_add(sm)
                        .sse_mul(smm1.sse_sub(sm))
                        .sse_add(emm1.sse_mul(emm1)),
                );
                let smemm1 = emm1.sse_mul(sm);
                let c = smemm1.sse_mul(smemm1);
                let mut shift = 0.0f32;
                if !(b == 0.0 && c == 0.0) {
                    shift = b.sse_mul(b).sse_add(c).sqrt();
                    if b < 0.0 {
                        shift = -shift;
                    }
                    shift = c.sse_div(shift.sse_add(b));
                }
                let mut f = sm.sse_add(sl).sse_mul(sl.sse_sub(sm)).sse_add(shift);
                let mut g = sl.sse_mul(el);
                // Chase zeros.
                let mm1 = m_ - 1;
                for k in l..=mm1 {
                    let (r, _, cs, sn) = srotg(f, g);
                    f = r;
                    if k != l {
                        e[k - 1] = f;
                    }
                    f = cs.sse_mul(s[k]).sse_add(e[k].sse_mul(sn));
                    e[k] = e[k].sse_mul(cs).sse_sub(s[k].sse_mul(sn));
                    g = sn.sse_mul(s[k + 1]);
                    s[k + 1] = cs.sse_mul(s[k + 1]);
                    if wantv {
                        let (vk, vk1) = v.two_cols(1, k, k + 1, p);
                        srot(vk, vk1, cs, sn);
                    }
                    let (r, _, cs, sn) = srotg(f, g);
                    f = r;
                    s[k] = f;
                    f = cs.sse_mul(e[k]).sse_add(s[k + 1].sse_mul(sn));
                    s[k + 1] = e[k].sse_mul(-sn).sse_add(s[k + 1].sse_mul(cs));
                    g = sn.sse_mul(e[k + 1]);
                    e[k + 1] = cs.sse_mul(e[k + 1]);
                    if wantu && k < n {
                        let (uk, uk1) = u.two_cols(1, k, k + 1, n);
                        srot(uk, uk1, cs, sn);
                    }
                }
                e[m_ - 1] = f;
                iter += 1;
            }
            _ => {
                // Convergence: make the singular value positive, then order them. The tests are
                // LINPACK's (`if (s(l) .ge. 0.0e0) go to 590`, `if (s(l) .ge. s(l+1)) go to 600`),
                // negated: a NaN singular value is negated with its vector, and moved down.
                if !(s[l] >= 0.0) {
                    s[l] = -s[l];
                    if wantv {
                        sscal(-1.0, v.col_mut(1, l, p));
                    }
                }
                while l != mm && !(s[l] >= s[l + 1]) {
                    s.swap(l, l + 1);
                    if wantv && l < p {
                        let (a, b) = v.two_cols(1, l, l + 1, p);
                        a.swap_with_slice(b);
                    }
                    if wantu && l < n {
                        let (a, b) = u.two_cols(1, l, l + 1, n);
                        a.swap_with_slice(b);
                    }
                    l += 1;
                }
                iter = 0;
                m_ -= 1;
            }
        }
        if same(&saved, &s, &e, m_, iter) {
            info = m_;
            notices.push(crate::defects::Notice::new(
                &crate::defects::ITK_116,
                crate::defects::UpstreamDefects::Fix,
                format!(
                    "LINPACK's ssvdc came back to a state it had been in ({rows} x {cols} matrix, singular value {m_}): VNL never returns; stopped with info {m_}"
                ),
            ));
            break;
        }
        steps += 1;
        if steps == power {
            save(&mut saved, &s, &e, m_, iter);
            power = power.saturating_mul(2);
            steps = 0;
        }
    }
    let w = (0..p)
        .map(|j| if j < mm_len { s[j + 1].abs() } else { 0.0 })
        .collect();
    SvdF32 {
        u: u.data,
        w,
        v: v.data,
        info,
        notices,
    }
}

/// `vnl_matrix<float>::operator*`: `a (l × m) · b (m × n)`, row-major, each entry summed from
/// 0 in index order in float.
pub fn matmul_f32(a: &[f32], l: usize, m: usize, b: &[f32], n: usize) -> Vec<f32> {
    let mut out = vec![0.0f32; l * n];
    for i in 0..l {
        for k in 0..n {
            let mut sum = 0.0f32;
            for j in 0..m {
                sum += a[i * m + j] * b[j * n + k];
            }
            out[i * n + k] = sum;
        }
    }
    out
}

/// `vnl_svd<float>(M).solve(B)` for a square `n × n` matrix `M` and an `n × k` right-hand
/// side (both row-major): `V · diag(1/w) · (Uᵀ · B)`, zero singular values skipped
/// (`zero_out_absolute(0)`). `None` if the SVD fails to converge.
pub fn vnl_svd_solve_f32(m: &[f32], n: usize, b: &[f32], k: usize) -> Option<Vec<f32>> {
    let (u, w, v) = vnl_svd_f32(m, n, n)?;
    // Uᵀ and V as row-major matrices (both are column-major n × n).
    let mut ut = vec![0.0f32; n * n];
    let mut vr = vec![0.0f32; n * n];
    for i in 0..n {
        for j in 0..n {
            ut[i * n + j] = u[i * n + j]; // Uᵀ(i, j) = U(j, i) = u[j + i·n]
            vr[i * n + j] = v[i + j * n];
        }
    }
    let mut x = matmul_f32(&ut, n, n, b, k);
    for (i, row) in x.chunks_mut(k).enumerate() {
        let mut weight = w[i];
        if weight != 0.0 {
            weight = 1.0 / weight;
        }
        for xij in row {
            *xij *= weight;
        }
    }
    Some(matmul_f32(&vr, n, n, &x, k))
}

/// `vnl_matrix_inverse<float>(m).as_matrix()` of a square `n × n` matrix (row-major): `V · W⁻¹ ·
/// Uᵀ` from [`vnl_svd_f32`], `W⁻¹(k, k) = 1.0f / w[k]` and zero singular values dropped
/// (`zero_out_absolute(0)`), each product summed from 0 in index order in float
/// (`vnl_matrix<float>::operator*`). `None` if the SVD fails to converge.
pub fn vnl_inverse_f32(m: &[f32], n: usize) -> Option<Vec<f32>> {
    let (u, w, v) = vnl_svd_f32(m, n, n)?;
    // Row-major V and Uᵀ (both are column-major), and the full diagonal W⁻¹.
    let mut vr = vec![0.0f32; n * n];
    let mut ut = vec![0.0f32; n * n];
    let mut winv = vec![0.0f32; n * n];
    for i in 0..n {
        for j in 0..n {
            vr[i * n + j] = v[i + n * j];
            ut[i * n + j] = u[j + n * i];
        }
        winv[i * (n + 1)] = if w[i].abs() <= 0.0 { 0.0 } else { 1.0 / w[i] };
    }
    let vw = matmul_f32(&vr, n, n, &winv, n);
    Some(matmul_f32(&vw, n, n, &ut, n))
}

/// [`vnl_inverse_f32`] of a 3×3 matrix, as `itk::Matrix<float, 3, 3>::GetInverse` computes it. The
/// float counterpart of [`crate::vnl_svd::vnl_inverse3`].
pub fn vnl_inverse3_f32(m: &[[f32; 3]; 3]) -> Option<[[f32; 3]; 3]> {
    let flat: Vec<f32> = m.iter().flatten().copied().collect();
    let out = vnl_inverse_f32(&flat, 3)?;
    Some(std::array::from_fn(|i| {
        std::array::from_fn(|j| out[i * 3 + j])
    }))
}

/// vnl's 3×3 determinant (`vnl_determinant(row0, row1, row2)`, `vnl_determinant.hxx`), in
/// float: the six products summed in vnl's order. ITK only compares it with 0 before
/// inverting a matrix.
pub fn vnl_determinant3_f32(m: &[[f32; 3]; 3]) -> f32 {
    let (r0, r1, r2) = (&m[0], &m[1], &m[2]);
    r0[0] * r1[1] * r2[2] - r0[0] * r2[1] * r1[2] - r1[0] * r0[1] * r2[2]
        + r1[0] * r2[1] * r0[2]
        + r2[0] * r0[1] * r1[2]
        - r2[0] * r1[1] * r0[2]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// ITK-116: on these matrices LINPACK's deflation steps come back to the same state for ever
    /// (ITK 4.13.2's own `ssvdc` confirmed still computing by the probe's `nonfinite` family);
    /// the port stops with `info` = m, as at the iteration limit, and a notice.
    #[test]
    fn ssvdc_stops_where_vnl_never_returns() {
        let a = [-1.0, -1.0, -5.0, -1.0, 1.0, f32::INFINITY];
        let s = vnl_svd_f32_full(&a, 3, 2);
        assert!(s.never_returns(), "{s:?}");
        assert_eq!(s.info, 2);
        assert!(vnl_svd_f32(&a, 3, 2).is_none());
        let a = [1.0, -5.0, 5.0, 1.0, f32::NEG_INFINITY, -5.0, -4.0, 2.0, 5.0];
        let s = vnl_svd_f32_full(&a, 3, 3);
        assert!(s.never_returns(), "{s:?}");
        assert_eq!(s.info, 3);
        let s = vnl_svd_f32_full(&[3.0, 1.0, 1.0, 2.0, 0.5, -1.0], 3, 2);
        assert!(s.info == 0 && s.notices.is_empty());
    }

    /// The NaNs' bits (signs and payloads) of `srot` on NaNs with distinct payloads (every subset
    /// of `c`, `s`, `x`, `y`, lengths 1 to 40), of `srotg` on special pairs and of the decompositions
    /// of seeded matrices with NaNs, infinities and extreme entries, recorded on Linux x86-64 where
    /// the probe (validation/probes/fs-vnl, family `svdnan`) matched ITK 4.13.2's own build bit for
    /// bit.
    #[test]
    fn nan_bits_are_x86_64s() {
        use crate::vnl_fixed::cases;
        use crate::x87::cases::SplitMix64;
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        let mut word = |w: u32| {
            for b in w.to_le_bytes() {
                h = (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3);
            }
        };
        let nan = |t: u32| f32::from_bits(0x7fc0_0000 | t);
        for n in 1..=40usize {
            for sub in 1u32..16 {
                let c = if sub & 1 != 0 { nan(200_000) } else { 2.0 };
                let s = if sub & 2 != 0 { nan(300_000) } else { 3.0 };
                let mut x: Vec<f32> = (0..n)
                    .map(|i| if sub & 4 != 0 { nan(1 + i as u32) } else { 5.0 })
                    .collect();
                let mut y: Vec<f32> = (0..n)
                    .map(|i| {
                        if sub & 8 != 0 {
                            nan(1000 + i as u32)
                        } else {
                            7.0
                        }
                    })
                    .collect();
                srot(&mut x, &mut y, c, s);
                x.iter().chain(&y).for_each(|v| word(v.to_bits()));
            }
        }
        let mut rng = SplitMix64::new(0x5fd0_a7a0_0001);
        for _ in 0..2000 {
            let (a, b) = (cases::special_f32(&mut rng), cases::special_f32(&mut rng));
            let (r, z, c, s) = srotg(a, b);
            [r, z, c, s].iter().for_each(|v| word(v.to_bits()));
        }
        for _ in 0..1500 {
            let c = 1 + rng.below(6) as usize;
            let r = c + rng.below(3) as usize;
            let mut m: Vec<f32> = (0..r * c)
                .map(|_| rng.range(-4096, 4096) as f32 / 256.0)
                .collect();
            for _ in 0..rng.below(4) {
                let i = rng.below((r * c) as u64) as usize;
                m[i] = cases::special_f32(&mut rng);
            }
            let svd = vnl_svd_f32_full(&m, r, c);
            word(svd.info as u32);
            svd.u
                .iter()
                .chain(&svd.w)
                .chain(&svd.v)
                .for_each(|v| word(v.to_bits()));
        }
        if std::env::var_os("LARMORX_PRINT_DIGESTS").is_some() {
            println!("SVD_NAN_BITS = {h:#018x}");
        }
        assert_eq!(h, SVD_NAN_BITS);
    }

    const SVD_NAN_BITS: u64 = 0x1296_4f59_3207_544e;

    #[test]
    fn solves_well_conditioned_systems() {
        // M · X = B with a known X.
        let m = [4.0f32, 1.0, 0.5, 2.0, 5.0, 1.0, 0.5, 1.0, 3.0];
        let x = [1.0f32, -2.0, 0.5, 3.0, 2.0, -1.0];
        let b = matmul_f32(&m, 3, 3, &x, 2);
        let got = vnl_svd_solve_f32(&m, 3, &b, 2).unwrap();
        for (g, e) in got.iter().zip(x) {
            assert!((g - e).abs() < 1e-5, "{g} vs {e}");
        }
    }

    #[test]
    fn singular_values_are_ordered_and_positive() {
        let m = [0.0f32, 2.0, 0.0, -3.0, 0.0, 0.0, 0.0, 0.0, 1.0];
        let (_, w, _) = vnl_svd_f32(&m, 3, 3).unwrap();
        assert_eq!(w, [3.0, 2.0, 1.0]);
    }

    #[test]
    fn the_float_inverse_inverts() {
        let m = [[1.4f32, 0.3, -0.12], [-0.25, 1.1, 0.4], [0.05, -0.2, 2.1]];
        let inv = vnl_inverse3_f32(&m).unwrap();
        for r in 0..3 {
            for c in 0..3 {
                let x: f32 = (0..3).map(|k| m[r][k] * inv[k][c]).sum();
                assert!((x - if r == c { 1.0 } else { 0.0 }).abs() < 1e-6, "{x}");
            }
        }
        let id = [[1.0f32, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
        assert_eq!(vnl_inverse3_f32(&id).unwrap(), id);
        assert_eq!(
            vnl_determinant3_f32(&m),
            1.4 * 1.1 * 2.1 - 1.4 * -0.2 * 0.4 - -0.25 * 0.3 * 2.1
                + -0.25 * -0.2 * -0.12
                + 0.05 * 0.3 * 0.4
                - 0.05 * 1.1 * -0.12
        );
    }
}
