// SPDX-License-Identifier: Apache-2.0
//! The registration's linear systems and their robust solution (`specs/freesurfer-robust.md` §10): Tukey's
//! biweight by least squares weighted again and again.
//!
//! A system has millions of rows and at most fourteen numbers a row. A row's numbers, its right side the
//! last, lie side by side in one array of `L`: what LINPACK does to one column after the other is done to
//! all of them in one vector. Every sum of the decomposition goes over the rows in their order, as
//! LINPACK's does, so the solution has its bits; but a reflection takes two walks through the rows, whatever
//! the number of columns: one applies the last reflection and sums the next column's norm, one sums the
//! products with all the columns after it.

use larmorx_core::wide::{self, Kernel};
use larmorx_fs_core::{Process, Stop};
use rayon::prelude::*;

use super::matrices::{complain, end, short};
use super::select::{Real, by_steps, deviation};
use larmorx_core::defects::{FS_1064, FS_1065, FS_1067};
use larmorx_core::vnl_qr::Qr;
use larmorx_core::vnl_svd_f32::vnl_svd_f32_full;

/// The scale that makes a median deviation a standard deviation.
const NORMAL: f64 = 1.4826;
/// The most steps of the reweighting.
const STEPS: usize = 20;
/// VNL's line about a matrix without its full rank, before the column.
pub const RANK_DEFICIENT: &str = "/home/rd521/4.13.2_ubuntu20/itk/4.13.2/src/ITK/Modules/ThirdParty/VNL/src/vxl/core/vnl/algo/vnl_qr.hxx: vnl_qr<T>::solve() : matrix is rank-deficient by ";

/// A system `A q = b`, its rows in slabs one after the other: `columns` numbers of `A`, then that of `b`.
pub struct System<T, const L: usize> {
    pub slabs: Vec<Vec<[T; L]>>,
    pub columns: usize,
}

/// A solution, with the square root of each row's weight.
pub struct Solution<T> {
    pub q: Vec<T>,
    pub roots: Vec<T>,
}

impl<T: Real, const L: usize> System<T, L> {
    pub fn count(&self) -> usize {
        self.slabs.iter().map(Vec::len).sum()
    }

    /// The slabs with the parts of some lists of one number a row.
    fn with<'a, U>(&self, mut list: &'a mut [U]) -> Vec<&'a mut [U]> {
        let part = |slab: &Vec<[T; L]>| {
            let (part, rest) = std::mem::take(&mut list).split_at_mut(slab.len());
            list = rest;
            part
        };
        self.slabs.iter().map(part).collect()
    }
}

/// The weights of a slab's residuals, and its rows weighted.
struct Weigh<'a, T, const L: usize> {
    rows: &'a [[T; L]],
    residuals: &'a [T],
    /// 1 / sigma; none: every weight is 1.
    by: Option<T>,
    limit: f64,
    columns: usize,
    /// The rows of the whole system that lead the decomposition stay, whatever their weight.
    lead: usize,
    roots: &'a mut [T],
    to: &'a mut Vec<[f32; L]>,
}

impl<T: Real, const L: usize> Kernel for Weigh<'_, T, L> {
    type Out = ();
    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        let limit = self.limit;
        match self.by {
            None => self.roots.fill(T::ONE),
            Some(by) => {
                for (root, r) in self.roots.iter_mut().zip(self.residuals) {
                    let r = *r * by;
                    let part = r.wide() / limit;
                    let weight = T::of(1.0 - part * part);
                    *root = if r.size().wide() >= limit {
                        T::ZERO
                    } else {
                        weight
                    };
                }
            }
        }
        self.to.clear();
        // (a row of weight 0 adds nothing to any sum)
        const FEW: usize = 64;
        for (k, (rows, roots)) in self
            .rows
            .chunks(FEW)
            .zip(self.roots.chunks(FEW))
            .enumerate()
        {
            let mut made = [[0f32; L]; FEW];
            let mut n = 0;
            for (i, (row, root)) in rows.iter().zip(roots).enumerate() {
                let to = &mut made[n];
                for j in 0..L {
                    to[j] = (row[j] * *root).narrow();
                }
                n += usize::from(root.wide() != 0.0 || k * FEW + i < self.lead);
            }
            self.to.extend_from_slice(&made[..n]);
        }
        debug_assert!(self.columns < L);
    }
}

/// LINPACK's scaled sum of squares, taken on number by number.
#[derive(Clone, Copy)]
struct Norm {
    scale: f32,
    sum: f32,
}

impl Norm {
    const NEW: Norm = Norm {
        scale: 0.0,
        sum: 1.0,
    };

    /// Some more numbers (their magnitudes).
    #[inline(always)]
    fn add<const N: usize>(&mut self, v: &[f32; N]) {
        let largest = v.iter().fold(0f32, |m, &v| if v > m { v } else { m });
        if largest > self.scale || self.scale == 0.0 {
            return v.iter().for_each(|&v| self.one(v));
        }
        let mut part = [0f32; N];
        for (part, v) in part.iter_mut().zip(v) {
            let r = v / self.scale;
            *part = r * r;
        }
        // (0 for a 0, which LINPACK leaves out)
        self.sum = part.iter().fold(self.sum, |sum, r| sum + r);
    }

    #[inline(always)]
    fn one(&mut self, v: f32) {
        if v == 0.0 {
            return;
        }
        if self.scale < v {
            let r = self.scale / v;
            self.sum = r * r * self.sum + 1.0;
            self.scale = v;
        } else {
            let r = v / self.scale;
            self.sum += r * r;
        }
    }

    fn length(&self) -> f32 {
        (f64::from(self.sum).sqrt() * f64::from(self.scale)) as f32
    }
}

/// The reflection of column `from` applied to a slab's rows, and the norm of the column after it.
struct Reflect<'a, const L: usize> {
    rows: &'a mut [[f32; L]],
    /// The column of the reflection, what scales it, and how much of it each column takes; none before the
    /// first one.
    last: Option<(usize, f32, [f32; L])>,
    /// The column whose norm is summed.
    next: usize,
    norm: Norm,
}

impl<const L: usize> Kernel for Reflect<'_, L> {
    type Out = Norm;
    #[inline(always)]
    fn run<const BYTES: usize>(self) -> Norm {
        const FEW: usize = 32;
        let (mut norm, next) = (self.norm, self.next);
        let (parts, rest) = self.rows.as_chunks_mut::<FEW>();
        for rows in parts {
            let mut column = [0f32; FEW];
            for (row, v) in rows.iter_mut().zip(&mut column) {
                if let Some((from, by, t)) = &self.last {
                    let x = row[*from] * by;
                    for j in 0..L {
                        row[j] += t[j] * x;
                    }
                }
                *v = row[next].abs();
            }
            norm.add(&column);
        }
        for row in rest {
            if let Some((from, by, t)) = &self.last {
                let x = row[*from] * by;
                for j in 0..L {
                    row[j] += t[j] * x;
                }
            }
            norm.one(row[next].abs());
        }
        norm
    }
}

/// The sums of a slab's products with a reflection's column, all columns side by side.
struct Products<'a, const L: usize> {
    rows: &'a [[f32; L]],
    from: usize,
    by: f32,
    sums: [f32; L],
}

impl<const L: usize> Kernel for Products<'_, L> {
    type Out = [f32; L];
    #[inline(always)]
    fn run<const BYTES: usize>(self) -> [f32; L] {
        let mut sums = self.sums;
        for row in self.rows {
            let x = row[self.from] * self.by;
            for j in 0..L {
                sums[j] += x * row[j];
            }
        }
        sums
    }
}

/// The least squares solution of the weighted rows by LINPACK's QR decomposition, and the column (from 1)
/// where the solution stops on a 0, or 0. The first `c` rows are the first of the system.
fn least_squares<const L: usize>(slabs: &mut [Vec<[f32; L]>], c: usize) -> (Vec<f32>, usize) {
    // the rows that become the triangle, taken out of the slabs
    let mut head: Vec<[f32; L]> = Vec::with_capacity(c);
    let mut tails: Vec<&mut [[f32; L]]> = Vec::with_capacity(slabs.len());
    for slab in slabs {
        let n = (c - head.len()).min(slab.len());
        head.extend_from_slice(&slab[..n]);
        tails.push(&mut slab[n..]);
    }
    let mut last: Option<(usize, f32, [f32; L])> = None;
    for l in 0..c {
        // the reflection before this one, applied, and this column's norm
        let mut norm = Norm::NEW;
        if let Some((from, by, t)) = &last {
            for row in &mut head[l..] {
                let x = row[*from] * by;
                for j in l..=c {
                    row[j] += t[j] * x;
                }
            }
        }
        head[l..].iter().for_each(|row| norm.one(row[l].abs()));
        for rows in &mut tails {
            norm = wide::run(Reflect {
                rows,
                last,
                next: l,
                norm,
            });
        }
        let mut length = norm.length();
        last = None;
        if length == 0.0 {
            continue;
        }
        let first = head[l][l];
        if first != 0.0 {
            length = length.copysign(first);
        }
        let by = 1.0 / length;
        let corner = first * by + 1.0;
        // the products with every column after it
        let mut sums = [0f32; L];
        for j in l + 1..=c {
            sums[j] += corner * head[l][j];
        }
        for row in &head[l + 1..] {
            let x = row[l] * by;
            for j in l + 1..=c {
                sums[j] += x * row[j];
            }
        }
        for rows in &tails {
            sums = wide::run(Products {
                rows,
                from: l,
                by,
                sums,
            });
        }
        let mut t = [0f32; L];
        for j in l + 1..=c {
            t[j] = -sums[j] / corner;
            head[l][j] += t[j] * corner;
        }
        head[l][l] = -length;
        last = Some((l, by, t));
    }
    // back from the last parameter
    let mut q: Vec<f32> = head.iter().map(|row| row[c]).collect();
    for j in (0..c).rev() {
        let corner = head[j][j];
        if corner == 0.0 {
            return (q, j + 1);
        }
        q[j] /= corner;
        let t = -q[j];
        for i in 0..j {
            q[i] += t * head[i][j];
        }
    }
    (q, 0)
}

/// The rows' residuals `b - A q`, and FreeSurfer's two sums taken on.
struct Rest<'a, T, const L: usize> {
    rows: &'a [[T; L]],
    q: &'a [T; L],
    columns: usize,
    to: &'a mut [T],
}

impl<T: Real, const L: usize> Kernel for Rest<'_, T, L> {
    type Out = ();
    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        const FEW: usize = 16;
        for (rows, to) in self.rows.chunks(FEW).zip(self.to.chunks_mut(FEW)) {
            let mut sums = [T::ZERO; FEW];
            for j in 0..self.columns {
                for (sum, row) in sums.iter_mut().zip(rows) {
                    *sum = *sum + row[j] * self.q[j];
                }
            }
            for ((to, sum), row) in to.iter_mut().zip(sums).zip(rows) {
                *to = row[self.columns] - sum;
            }
        }
    }
}

/// `sum(r^2 w^2)` and `sum(w^2)`, both in the rows' order.
struct Errors<'a, T> {
    residuals: &'a [T],
    roots: &'a [T],
}

impl<T: Real> Kernel for Errors<'_, T> {
    type Out = (T, T);
    #[inline(always)]
    fn run<const BYTES: usize>(self) -> (T, T) {
        const FEW: usize = 64;
        let (mut errors, mut weights) = (T::ZERO, T::ZERO);
        for (r, w) in self.residuals.chunks(FEW).zip(self.roots.chunks(FEW)) {
            let mut parts = [(T::ZERO, T::ZERO); FEW];
            for ((part, r), w) in parts.iter_mut().zip(r).zip(w) {
                let w = *w * *w;
                *part = (*r * *r * w, w);
            }
            for (e, w) in &parts[..r.len()] {
                errors = errors + *e;
                weights = weights + *w;
            }
        }
        (errors, weights)
    }
}

/// The robust solution (`getRobustEstW`) with the saturation `limit`; `verbose` 2 tells of it.
pub fn robust<T: Real, const L: usize>(
    p: &mut Process,
    system: &System<T, L>,
    limit: f64,
    verbose: i32,
    threads: usize,
) -> Result<Solution<T>, Stop> {
    let c = system.columns;
    let n = system.count();
    if verbose > 1 {
        let (limit, normal) = (short(limit), short(NORMAL));
        super::matrices::say(
            p,
            &format!("  Regression<T>::getRobustEstWAB( {limit} , {normal} )   FLOAT version "),
        );
    }
    enough(p, n, c)?;
    let slabs = &system.slabs;
    let mut residuals: Vec<T> = Vec::with_capacity(n);
    slabs
        .iter()
        .for_each(|s| residuals.extend(s.iter().map(|row| row[c])));
    let mut roots = vec![T::ONE; n];
    let mut before = Vec::new();
    let mut weighted: Vec<Vec<[f32; L]>> =
        slabs.iter().map(|s| Vec::with_capacity(s.len())).collect();
    // the rows before each slab
    let starts: Vec<usize> = slabs
        .iter()
        .scan(0, |at, s| Some(std::mem::replace(at, *at + s.len())))
        .collect();
    let (mut q, mut old) = (Vec::new(), Vec::new());
    let mut errors = [T::of(f64::INFINITY), T::of(1e20)];
    let mut count = 0;
    loop {
        count += 1;
        if count > 1 {
            old = std::mem::take(&mut q);
            if before.is_empty() {
                before = vec![T::ONE; n];
            }
            std::mem::swap(&mut roots, &mut before);
        }
        let sigma = deviation(&residuals, T::of(NORMAL), threads).wide();
        let by = if sigma < 2e-12 {
            let what = format!("  Sigma too small: {} (identical images?)", short(sigma));
            super::matrices::say(p, &what);
            None
        } else {
            Some(T::of(1.0 / sigma))
        };
        // the weights, the weighted rows
        let mut left = &residuals[..];
        let mut jobs = Vec::with_capacity(slabs.len());
        for (((rows, roots), to), start) in slabs
            .iter()
            .zip(system.with(&mut roots))
            .zip(&mut weighted)
            .zip(&starts)
        {
            let (part, rest) = left.split_at(rows.len());
            left = rest;
            jobs.push(Weigh {
                rows,
                residuals: part,
                by,
                limit,
                columns: c,
                lead: c.saturating_sub(*start),
                roots,
                to,
            });
        }
        each(threads, jobs, wide::run);
        let (found, stopped) = if n < 64 {
            whole(&weighted, c)
        } else {
            least_squares(&mut weighted, c)
        };
        if stopped > 0 {
            complain(p, &format!("{RANK_DEFICIENT}{stopped}"));
        }
        q = found.iter().map(|&v| T::of(f64::from(v))).collect();
        let mut by = [T::ZERO; L];
        by[..c].copy_from_slice(&q);
        let jobs: Vec<_> = slabs
            .iter()
            .zip(system.with(&mut residuals))
            .map(|(rows, to)| Rest {
                rows,
                q: &by,
                columns: c,
                to,
            })
            .collect();
        each(threads, jobs, wide::run);
        let (sum, weights) = wide::run(Errors {
            residuals: &residuals,
            roots: &roots,
        });
        let error = sum / weights;
        let last = if count == 1 { errors[0] } else { errors[1] };
        errors = [last, error];
        if last <= error || count == STEPS || error.wide().is_nan() || error.wide() <= 2e-12 {
            break;
        }
    }
    let [last, error] = errors;
    let back = error > last;
    if back {
        (q, roots) = (old, before);
    }
    if verbose > 1 {
        let (step, error) = if back {
            (count - 2, last)
        } else {
            (count - 1, error)
        };
        let what = format!("     Step: {step} ERR: {}", short(error.wide()));
        super::matrices::say(p, &what);
        let (mut sum, mut all, mut zeros) = (0f64, 0f64, 0f64);
        let sides = slabs.iter().flatten().map(|row| row[c]);
        for (_, root) in sides.zip(&roots).filter(|(b, _)| b.size().wide() > 0.00001) {
            sum += root.wide();
            all += 1.0;
            zeros += f64::from(u8::from(root.wide() < 0.1));
        }
        let what = format!(
            "          weights average: {}  zero: {}",
            short(sum / all),
            short(zeros / all)
        );
        p.put_out(what.as_bytes());
    }
    Ok(Solution { q, roots })
}

/// `work` on every job, on `threads` threads.
fn each<J: Send>(threads: usize, jobs: Vec<J>, work: impl Fn(J) + Sync + Send) {
    if threads <= 1 {
        jobs.into_iter().for_each(work);
    } else {
        jobs.into_par_iter().for_each(work);
    }
}

/// Few rows: VNL's decomposition as it is.
fn whole<const L: usize>(slabs: &[Vec<[f32; L]>], c: usize) -> (Vec<f32>, usize) {
    let rows: Vec<&[f32; L]> = slabs.iter().flatten().collect();
    let a: Vec<f32> = rows.iter().flat_map(|row| row[..c].to_vec()).collect();
    let b: Vec<f32> = rows.iter().map(|row| row[c]).collect();
    Qr::new(&a, rows.len(), c).solve(&b)
}

/// Fewer rows than parameters (FS-1067).
fn enough(p: &mut Process, rows: usize, columns: usize) -> Result<(), Stop> {
    if rows >= columns {
        return Ok(());
    }
    p.note(&FS_1067, "an error");
    let what = format!(
        "Regression: {rows} equations for {columns} parameters: too few usable voxels for the transformation (FS-1067)"
    );
    Err(end(p, &what))
}

/// The plain least squares solution (`getLSEst`) by VNL's singular value decomposition.
pub fn plain<T: Real, const L: usize>(
    p: &mut Process,
    system: &System<T, L>,
) -> Result<Vec<T>, Stop> {
    let c = system.columns;
    let n = system.count();
    if n < c && p.mode().reproduce() {
        p.note(&FS_1067, "an error");
        let what = "Regression<T>::getLSEst of fewer rows than columns is not ported yet";
        return Err(end(p, what));
    }
    enough(p, n, c)?;
    let rows = || system.slabs.iter().flatten();
    // (the decomposition in the system's precision)
    let (u, w, v, info, endless) = if T::SIZE == 4 {
        let a: Vec<f32> = rows()
            .flat_map(|r| r[..c].iter().map(|v| v.narrow()))
            .collect();
        let s = vnl_svd_f32_full(&a, n, c);
        let of = |v: &[f32]| v.iter().map(|&v| T::of(f64::from(v))).collect::<Vec<T>>();
        (of(&s.u), of(&s.w), of(&s.v), s.info, s.never_returns())
    } else {
        let a: Vec<f64> = rows()
            .flat_map(|r| r[..c].iter().map(|v| v.wide()))
            .collect();
        let s = larmorx_core::vnl_svd::vnl_svd_full(&a, n, c);
        let of = |v: &[f64]| v.iter().map(|&v| T::of(v)).collect::<Vec<T>>();
        (of(&s.u), of(&s.w), of(&s.v), s.info, s.never_returns())
    };
    if endless {
        let what = "Regression<T>::getLSEst: VNL's singular value decomposition never returns on this matrix (an infinite or NaN entry)";
        return Err(end(p, what));
    }
    if info != 0 {
        let what = "    Regression<T>::getLSEst could not compute pseudo inverse!";
        return Err(end(p, what));
    }
    let size = |w: T| w.size();
    let rank = w.iter().filter(|w| size(**w) > T::ZERO).count();
    let back: Vec<T> = (0..c)
        .map(|k| {
            if k < rank {
                T::ONE / size(w[k])
            } else {
                T::ZERO
            }
        })
        .collect();
    // V W^+, then that times U^T, then times b: a sum over the rows in their order
    let mut by = vec![T::ZERO; c * c];
    for i in 0..c {
        for k in 0..c {
            by[i * c + k] = (0..c).fold(T::ZERO, |sum, j| {
                let d = if j == k { back[j] } else { T::ZERO };
                sum + v[i + c * j] * d
            });
        }
    }
    let mut q = vec![T::ZERO; c];
    for (r, row) in rows().enumerate() {
        for (i, q) in q.iter_mut().enumerate() {
            let one = (0..c).fold(T::ZERO, |sum, j| sum + by[i * c + j] * u[r + n * j]);
            *q = *q + one * row[c];
        }
    }
    Ok(q)
}

/// The robust location of a list (`getRobustEstW` without a matrix), with the saturation `limit`.
pub fn location<T: Real>(p: &mut Process, b: &mut [T], limit: f64) -> T {
    const SMALL: f64 = 2e-6;
    if b.is_empty() {
        p.note(&FS_1064, "NaN");
        return T::of(f64::NAN);
    }
    // (which leaves the list in another order: the sums below go by it)
    let mut mu = by_steps(b);
    let mut old = mu + T::of(100.0);
    let mut count = 0;
    while (old - mu).size().wide() > SMALL && count < STEPS {
        count += 1;
        old = mu;
        let residuals: Vec<T> = b.iter().map(|&b| -b + old).collect();
        let sigma = deviation(&residuals, T::of(NORMAL), 1).wide();
        if sigma < SMALL {
            return old;
        }
        p.note(&FS_1065, "the weights have a place of their own");
        let by = T::of(1.0 / sigma);
        let (mut sum, mut weights) = (0f64, 0f64);
        for (b, r) in b.iter().zip(&residuals) {
            let t = *r * by;
            let part = t.wide() / limit;
            let root = if t.size().wide() >= limit {
                T::ZERO
            } else {
                T::of(1.0 - part * part)
            };
            let w = (root * root).wide();
            sum += b.wide() * w;
            weights += w;
        }
        mu = T::of(old.wide() - T::of(sum).wide() / weights);
    }
    mu
}
