// SPDX-License-Identifier: Apache-2.0
//! The matrix Gaussian smoothing (`specs/freesurfer-filter.md` §10): `MRIgaussianSmoothNI`,
//! `MRIgaussianSmooth`, `MRImaskedGaussianSmooth`.
//!
//! FreeSurfer multiplies every line of voxels by a matrix as wide as the line. A row of that matrix is one
//! Gaussian moved along, and most of it is exactly 0: a term of weight 0 adds nothing to a sum of finite numbers,
//! so the sums here run over the others alone, in the matrix's order, for many lines side by side ([`super::convolve`]'s
//! tiles). The division by the kernel's sum, an extended-precision quotient rounded once to `float`, is made in double
//! precision and checked: only a quotient too near the middle of two floats is divided again in extended precision.

use larmorx_core::defects::{FS_551, FS_552};
use larmorx_core::wide::{self, Kernel};
use larmorx_core::x87::F80;

use super::convolve::sums;
use super::{Elem, F32, each, extents, frame, frame_mut, plain};
use crate::clib::printf::sprintf_f64;
use crate::maths::matrix::Matrix;
use crate::mri::{Mri, types};
use crate::process::{Process, Stop, codes};
use crate::sse;
use crate::volume::{Dst, VolOut, Vols};

/// The rows of a slice the pass from slice to slice takes together, and with more than two threads: each holds them of every slice.
const ROWS: usize = 8;
const FEWER: usize = 4;
/// Values below this in size cannot overflow a weighted sum.
const LARGE: f32 = 1e37;

/// A row of the smoothing matrix: `weights[i]` is the weight of the voxel `i - reach` away, 0 beyond.
struct Row {
    weights: Vec<f32>,
    reach: usize,
}

impl Row {
    /// The rows of `g` (`n` x `n`), when each is the same Gaussian moved along and finite.
    fn of(g: &Matrix, n: usize) -> Option<Row> {
        let at = |r: usize, c: usize| g.at(r as i32 + 1, c as i32 + 1);
        let weight = |d: usize| at(0, d);
        let reach = (0..n).rev().find(|&d| weight(d) != 0.0)?;
        let all =
            (0..n).all(|d| weight(d).is_finite() && at(d, 0).to_bits() == weight(d).to_bits());
        all.then(|| Row {
            weights: (0..=2 * reach).map(|i| weight(i.abs_diff(reach))).collect(),
            reach,
        })
    }

    /// The voxels of an axis of `n` that voxel `p`'s sum takes: the first, the end, and the first one's weight.
    fn span(&self, p: usize, n: usize) -> (usize, usize, usize) {
        let from = p.saturating_sub(self.reach);
        (from, (p + self.reach + 1).min(n), self.reach + from - p)
    }
}

struct Sums<'a, 'b> {
    rows: &'a [&'b [[u8; 4]]],
    k: &'a [f32],
    out: &'a mut [f32],
}

impl Kernel for Sums<'_, '_> {
    type Out = ();
    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        sums::<F32, BYTES>(self.rows, self.k, self.out);
    }
}

fn put(from: &[f32], to: &mut [[u8; 4]]) {
    for (o, v) in to.iter_mut().zip(from) {
        *o = v.to_le_bytes();
    }
}

/// The smoothing of one frame of finite floats along the axes that have a row.
fn smooth(
    v: &mut [[u8; 4]],
    [w, h, d]: [usize; 3],
    [along, down, across]: [Option<&Row>; 3],
    threads: usize,
) {
    if along.is_some() || down.is_some() {
        each(
            threads,
            v.chunks_mut(w * h).collect(),
            |s: &mut [[u8; 4]]| {
                let mut t = vec![0f32; w];
                if let Some(k) = along {
                    let mut pad = vec![[0u8; 4]; w + 2 * k.reach];
                    for r in s.chunks_mut(w) {
                        pad[k.reach..k.reach + w].copy_from_slice(r);
                        let rows: Vec<&[[u8; 4]]> =
                            (0..k.weights.len()).map(|i| &pad[i..i + w]).collect();
                        wide::run(Sums {
                            rows: &rows,
                            k: &k.weights,
                            out: &mut t,
                        });
                        put(&t, r);
                    }
                }
                if let Some(k) = down {
                    let old = s.to_vec();
                    for (y, r) in s.chunks_mut(w).enumerate() {
                        let (from, to, first) = k.span(y, h);
                        let rows: Vec<&[[u8; 4]]> =
                            (from..to).map(|y| &old[y * w..][..w]).collect();
                        wide::run(Sums {
                            rows: &rows,
                            k: &k.weights[first..],
                            out: &mut t,
                        });
                        put(&t, r);
                    }
                }
            },
        );
    }
    if let Some(k) = across {
        let together = if threads > 2 { FEWER } else { ROWS };
        let mut tiles: Vec<Vec<&mut [[u8; 4]]>> = (0..h.div_ceil(together))
            .map(|_| Vec::with_capacity(d))
            .collect();
        for slice in v.chunks_mut(w * h) {
            for (t, rows) in tiles.iter_mut().zip(slice.chunks_mut(together * w)) {
                t.push(rows);
            }
        }
        each(threads, tiles, |mut rows| {
            let m = rows[0].len();
            let mut old = Vec::with_capacity(m * d);
            for r in &rows {
                old.extend_from_slice(r);
            }
            let mut t = vec![0f32; m];
            for (z, o) in rows.iter_mut().enumerate() {
                let (from, to, first) = k.span(z, d);
                let rows: Vec<&[[u8; 4]]> = (from..to).map(|z| &old[z * m..][..m]).collect();
                wide::run(Sums {
                    rows: &rows,
                    k: &k.weights[first..],
                    out: &mut t,
                });
                put(&t, o);
            }
        });
    }
}

/// `v / scale` for every value, rounded from extended precision to float.
struct Quotients<'a> {
    v: &'a mut [[u8; 4]],
    scale: F80,
}

/// [`Quotients`] for one value.
fn quotient(v: f64, scale: F80) -> f32 {
    (F80::from_f64(v) / scale).to_f32()
}

impl Kernel for Quotients<'_> {
    type Out = ();
    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        let by = self.scale.to_f64();
        // the double quotient is within a few units of its last place of the exact one: the floats of its two sides agree unless
        // the middle of two floats lies between them
        const NEAR: f64 = 1.0 / (1u64 << 49) as f64;
        for t in self.v.chunks_mut(32) {
            let mut same = true;
            let mut out = [0f32; 32];
            for (o, b) in out.iter_mut().zip(t.iter()) {
                let q = f64::from(f32::from_le_bytes(*b)) / by;
                let (a, b) = ((q * (1.0 - NEAR)) as f32, (q * (1.0 + NEAR)) as f32);
                *o = a;
                // (a NaN or a result below float's normal numbers is divided again too)
                same &= a.to_bits() == b.to_bits() && (a == 0.0) == (q == 0.0) && !q.is_nan();
            }
            if same {
                put(&out[..t.len()], t);
            } else {
                for b in t {
                    *b = quotient(f64::from(f32::from_le_bytes(*b)), self.scale).to_le_bytes();
                }
            }
        }
    }
}

impl Process {
    /// `MRIgaussianSmoothNI(src, cstd, rstd, sstd, targ)`.
    pub fn mri_gaussian_smooth_ni(
        &mut self,
        src: &mut Mri,
        std: [f64; 3],
        targ: Dst,
        threads: usize,
    ) -> Result<VolOut, Stop> {
        let mut v = Vols::new(src, None, targ);
        if !v.has_dst() {
            let g = &v.a().geom;
            let (w, h, d) = (g.width, g.height, g.depth);
            let mut m = self.mri_alloc_sequence(w, h, d, types::FLOAT, v.a().nframes)?;
            self.mri_copy(v.a(), Some(&mut m))?;
            v.set_dst(m);
        } else if !v.d_is_a() {
            let (a, d) = (v.a(), v.d());
            let pairs = [
                ("width", a.geom.width, d.geom.width),
                ("height", a.geom.height, d.geom.height),
                ("depth", a.geom.depth, d.geom.depth),
                ("frames", a.nframes, d.nframes),
            ];
            if let Some((what, ..)) = pairs.iter().find(|(_, a, d)| a != d) {
                self.put_out(
                    format!("ERROR: MRIgaussianSmoothNI: {what} dimension mismatch\n").as_bytes(),
                );
                return Ok(VolOut::Nothing);
            }
            let (a, d) = v.a_and_d();
            self.mri_copy(a, Some(d))?;
        }
        let shown = self.gdiag_no > 0;
        if shown {
            self.put_out(
                format!(
                    "MRIgaussianSmoothNI(): {} avail. processors, running in {threads} threads\n",
                    larmorx_core::parallel::resolve_threads(0)
                )
                .as_bytes(),
            );
        }
        let n = extents(v.d());
        let sizes = [v.d().geom.xsize, v.d().geom.ysize, v.d().geom.zsize];
        let frames = v.d().nframes;
        // each axis' middle row, for the kernel's sum, and its matrix
        let mut middle: [Vec<f32>; 3] = std::array::from_fn(|_| vec![1.0]);
        let mut matrices: [Option<Matrix>; 3] = Default::default();
        for k in 0..3 {
            if !(std[k] > 0.0) {
                continue;
            }
            if n[k] == 0 {
                self.note(&FS_551, "a smoothing along an axis of 0 voxels: refused (FreeSurfer writes outside its matrix)");
                return Ok(VolOut::Nothing);
            }
            let s = sse::narrow(sse::div64(std[k], sse::widen(sizes[k])));
            let Some(g) = self.gaussian_matrix(n[k] as i32, s, 1, None)?.new_object() else {
                return Ok(VolOut::Nothing);
            };
            middle[k] = if n[k] == 1 {
                vec![1.0]
            } else {
                (0..n[k] as i32)
                    .map(|c| g.at(n[k] as i32 / 2, c + 1))
                    .collect()
            };
            matrices[k] = Some(g);
        }
        let mut fast = v.d().kind == types::FLOAT
            && !n.contains(&0)
            && (0..frames).all(|f| plain(v.d(), f))
            && !shown;
        let rows: [Option<Row>; 3] =
            std::array::from_fn(|k| matrices[k].as_ref().and_then(|g| Row::of(g, n[k])));
        fast &= (0..3).all(|k| matrices[k].is_some() == rows[k].is_some());
        fast = fast
            && (0..frames).all(|f| {
                F32::all(frame(v.d(), f))
                    .iter()
                    .fold(true, |a, &b| a & (f32::from_le_bytes(b).abs() <= LARGE))
            });
        if fast {
            for f in 0..frames {
                let v = F32::all_mut(frame_mut(v.d_mut(), f));
                smooth(v, n, std::array::from_fn(|k| rows[k].as_ref()), threads);
            }
        } else {
            for (k, g) in matrices.iter().enumerate() {
                if let Some(g) = g {
                    self.smooth_lines(v.d_mut(), k, g)?;
                }
            }
        }
        // the kernel's sum in extended precision, its products in double
        let mut scale = F80::from_f64(0.0);
        let mut squares = F80::from_f64(0.0);
        for &a in &middle[0] {
            for &b in &middle[1] {
                let ab = sse::mul64(sse::widen(a), sse::widen(b));
                if ab == 0.0 {
                    continue;
                }
                for &c in &middle[2] {
                    let p = sse::mul64(ab, sse::widen(c));
                    if p != 0.0 {
                        scale += F80::from_f64(p);
                        if shown {
                            squares += F80::from_f64(p) * F80::from_f64(p);
                        }
                    }
                }
            }
        }
        if shown {
            let g = |v: F80| String::from_utf8_lossy(&sprintf_f64(b"%g", v.to_f64())).into_owned();
            let (vrf, s, q) = (g(F80::from_f64(1.0) / squares), g(scale), g(squares));
            self.put_out(format!("MRIguassianSmoothNI(): scale = {s}\nMRIguassianSmoothNI(): VMF = {q}, VRF = {vrf}\n").as_bytes());
        }
        if fast && scale.is_finite() {
            for f in 0..frames {
                let jobs = F32::all_mut(frame_mut(v.d_mut(), f))
                    .chunks_mut(n[0] * n[1])
                    .collect();
                each(threads, jobs, |s| wide::run(Quotients { v: s, scale }));
            }
        } else {
            for f in 0..frames {
                for z in 0..n[2] as i32 {
                    for y in 0..n[1] as i32 {
                        for x in 0..n[0] as i32 {
                            let old = self.mri_get_vox_val(v.d(), x, y, z, f, 0)?;
                            self.mri_set_vox_val(
                                v.d_mut(),
                                x,
                                y,
                                z,
                                f,
                                quotient(sse::widen(old), scale),
                                0,
                            )?;
                        }
                    }
                }
            }
        }
        Ok(v.out())
    }

    /// Every line of voxels along axis `k` multiplied by the matrix, by FreeSurfer's rules for any type and value.
    fn smooth_lines(&mut self, m: &mut Mri, k: usize, g: &Matrix) -> Result<(), Stop> {
        let n = extents(m);
        let Some(mut line) = self.matrix_zero(n[k] as i32, 1, None)?.new_object() else {
            return Ok(());
        };
        let (a, b) = match k {
            0 => (1, 2),
            1 => (0, 2),
            _ => (0, 1),
        };
        for i in 0..n[a] as i32 {
            for j in 0..n[b] as i32 {
                for f in 0..m.nframes {
                    let at = |c: i32| {
                        let mut p = [0; 3];
                        (p[k], p[a], p[b]) = (c, i, j);
                        p
                    };
                    for c in 0..n[k] as i32 {
                        let p = at(c);
                        let v = self.mri_get_vox_val(m, p[0], p[1], p[2], f, 0)?;
                        line.set(c + 1, 1, v);
                    }
                    let Some(r) = self
                        .matrix_multiply(Some(g), Some(&line), None)?
                        .new_object()
                    else {
                        return Ok(());
                    };
                    for c in 0..n[k] as i32 {
                        let p = at(c);
                        self.mri_set_vox_val(m, p[0], p[1], p[2], f, r.at(c + 1, 1), 0)?;
                    }
                }
            }
        }
        Ok(())
    }

    /// `MRIgaussianSmooth(src, std, norm, targ)`.
    pub fn mri_gaussian_smooth(
        &mut self,
        src: &mut Mri,
        std: f64,
        norm: i32,
        targ: Dst,
        threads: usize,
    ) -> Result<VolOut, Stop> {
        if norm == 0 {
            self.put_out(b"ERROR: MRIgaussianSmooth: norm must be non-zero\n");
            return Ok(VolOut::Nothing);
        }
        self.mri_gaussian_smooth_ni(src, [std; 3], targ, threads)
    }

    /// `MRImaskedGaussianSmooth(src, mask, std, targ)`: the smoothing within a mask (0 outside it).
    pub fn mri_masked_gaussian_smooth(
        &mut self,
        src: &mut Mri,
        mask: Option<&mut Mri>,
        std: f64,
        targ: Dst,
        threads: usize,
    ) -> Result<VolOut, Stop> {
        let Some(mask) = mask else {
            return self.mri_gaussian_smooth(src, std, 1, targ, threads);
        };
        let Some(mut inside) = self.mri_copy(src, None)?.new_object() else {
            return Ok(VolOut::Nothing);
        };
        let [w, h, d] = extents(src).map(|e| e as i32);
        let frames = src.nframes;
        let within = self.frame_values(mask)?;
        let same = extents(mask) == extents(src);
        let at = |p: &mut Process, x: i32, y: i32, z: i32| -> Result<f32, Stop> {
            if same {
                Ok(within[((z * h + y) * w + x) as usize])
            } else {
                p.mri_get_vox_val(mask, x, y, z, 0, 0)
            }
        };
        let mut left_out = Vec::new();
        for z in 0..d {
            for y in 0..h {
                for x in 0..w {
                    if at(self, x, y, z)? < 0.5 {
                        left_out.push([x, y, z]);
                    }
                }
            }
        }
        for &[x, y, z] in &left_out {
            for f in 0..frames {
                self.mri_set_vox_val(&mut inside, x, y, z, f, 0.0, 0)?;
            }
        }
        // the smoothed copy goes into the target itself
        let mut made = None;
        let (out, how): (&mut Mri, fn() -> VolOut) = match targ {
            Dst::Src => (src, || VolOut::Src),
            Dst::Given(m) => (m, || VolOut::Given),
            Dst::New | Dst::Other => {
                let VolOut::New(m) =
                    self.mri_gaussian_smooth(&mut inside, std, 1, Dst::New, threads)?
                else {
                    return Ok(VolOut::Nothing);
                };
                (made.insert(m), || VolOut::Nothing)
            }
        };
        if !matches!(how(), VolOut::Nothing)
            && let VolOut::Nothing =
                self.mri_gaussian_smooth(&mut inside, std, 1, Dst::Given(out), threads)?
        {
            self.note(
                &FS_552,
                "the masked smoothing of a target of another size: refused (FreeSurfer crashes)",
            );
            self.error_exit(
                codes::BAD_PARM,
                b"MRImaskedGaussianSmooth: the target's size differs from the source's",
            )?;
            return Ok(VolOut::Nothing);
        }
        let VolOut::New(smoothed) = self.mri_gaussian_smooth(mask, std, 1, Dst::New, threads)?
        else {
            return Ok(VolOut::Nothing);
        };
        let mut zeros = left_out.iter().peekable();
        for z in 0..d {
            for y in 0..h {
                for x in 0..w {
                    let masked = zeros.next_if(|p| **p == [x, y, z]).is_some();
                    let by = if masked {
                        1.0
                    } else {
                        self.mri_get_vox_val(&smoothed, x, y, z, 0, 0)?
                    };
                    for f in 0..frames {
                        let new = if masked {
                            0.0
                        } else {
                            let old = self.mri_get_vox_val(out, x, y, z, f, 0)?;
                            sse::narrow(sse::div64(sse::widen(old), sse::widen(by)))
                        };
                        self.mri_set_vox_val(out, x, y, z, f, new, 0)?;
                    }
                }
            }
        }
        Ok(match made {
            Some(m) => VolOut::New(m),
            None => how(),
        })
    }
}
