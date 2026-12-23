// SPDX-License-Identifier: LicenseRef-FreeSurfer AND BSD-3-Clause
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! Gaussian smoothing through a Fourier transform (`mri_volsynth --fft`; wave 3.5's track F),
//! translated from FreeSurfer 8.2.0's `utils/fftutils.cpp` and, of `utils/mrifilter.cpp`,
//! `MRI_Gaussian` (6027), `MRI_fft` (6054), `MRI_ifft` (6209) and `MRI_fft_gaussian` (6328).
//!
//! `fftutils.cpp`'s one-dimensional transforms (`FFT`, `RFFT`, their bit reversal and rotation
//! tables) are a C translation of Exocortex.DSP's `Fourier` class (found by this port; FreeSurfer's
//! file does not say so), so its notice comes with this file:
//!
//! > BSD Licence: Copyright (c) 2001, 2002 Ben Houston `[ ben@exocortex.org ]`, Exocortex
//! > Technologies `[ www.exocortex.org ]`. All rights reserved.
//! >
//! > Redistribution and use in source and binary forms, with or without modification, are permitted
//! > provided that the following conditions are met: 1. Redistributions of source code must retain
//! > the above copyright notice, this list of conditions and the following disclaimer. 2.
//! > Redistributions in binary form must reproduce the above copyright notice, this list of
//! > conditions and the following disclaimer in the documentation and/or other materials provided
//! > with the distribution. 3. Neither the name of the \<ORGANIZATION\> nor the names of its
//! > contributors may be used to endorse or promote products derived from this software without
//! > specific prior written permission.
//! >
//! > THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS" AND ANY EXPRESS OR
//! > IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND
//! > FITNESS FOR A PARTICULAR PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL THE REGENTS OR CONTRIBUTORS
//! > BE LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES
//! > (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES; LOSS OF USE, DATA,
//! > OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN
//! > CONTRACT, STRICT LIABILITY, OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT
//! > OF THE USE OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.
//!
//! The volume is transformed in a cube whose edge is the power of two that holds its largest extent
//! (zeros beside it; the smoothing wraps around the cube). The transform is taken in `float`; the
//! kernel's modulus multiplies the volume's, the kernel's phase is not used.
//!
//! Defects (`larmorx_core::defects`; `docs/findings/freesurfer-mri-volsynth.md`): **FS-2006** (the
//! kernel is not normalised and its deviation is taken in voxels, not in mm; corrected by default),
//! **FS-2007** (a volume whose extents are different powers of two is not put into a cube: memory
//! that is not the volume's; padded in both modes).

use std::io::Write;

use larmorx_core::defects::{FS_2006, FS_2007};
use larmorx_core::math::{self, Libm};
use larmorx_freesurfer_core::cstd::note_glibc07;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::Fatal;
use larmorx_freesurfer_mri::mri::Mri;
use larmorx_freesurfer_mri::voxel::{mri_get_vox_val, mri_set_vox_val};

/// The direction of a transform.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Way {
    Forward,
    Backward,
}

/// The tables of the transforms of `n` real numbers (complex ones of `n / 2`): the bit reversal, the
/// rotations of each level (their real and imaginary parts, forward and backward), and the packing's
/// first rotation.
struct Plan {
    n: usize,
    reversed: Vec<usize>,
    forward: Vec<Vec<[f32; 2]>>,
    backward: Vec<Vec<[f32; 2]>>,
    /// `wtemp` and `wpi` of `RFFT`, forward (backward: negative).
    pack: [f32; 2],
}

impl Plan {
    /// The tables for `n`, a power of two of at least 2 (`InitializeReverseBits`,
    /// `InitializeComplexRotations`: each rotation the previous one turned, in `double`, kept in
    /// `float`).
    fn new(libm: &Libm, n: usize) -> Plan {
        let half = n / 2;
        let levels = half.trailing_zeros();
        let reversed = (0..half)
            .map(|i| {
                if levels == 0 {
                    i
                } else {
                    i.reverse_bits() >> (usize::BITS - levels)
                }
            })
            .collect();
        let table = |sign: f64| -> Vec<Vec<[f32; 2]>> {
            (0..levels)
                .map(|level| {
                    let m = 1usize << level;
                    let angle = std::f64::consts::PI / m as f64 * sign;
                    let (wr, wi) = (libm.cos(angle), libm.sin(angle));
                    let (mut ur, mut ui) = (1.0f64, 0.0f64);
                    (0..m)
                        .map(|_| {
                            let u = [ur as f32, ui as f32];
                            let turned = ur * wi + ui * wr;
                            ur = ur * wr - ui * wi;
                            ui = turned;
                            u
                        })
                        .collect()
                })
                .collect()
        };
        let theta = std::f64::consts::PI as f32 / half as f32;
        Plan {
            n,
            reversed,
            forward: table(1.0),
            backward: table(-1.0),
            pack: [libm.sin(0.5 * f64::from(theta)) as f32, libm.sinf(theta)],
        }
    }

    /// `FFT(data, n, n / 2, direction)`: the complex transform of `n / 2` pairs in place.
    fn complex(&self, data: &mut [f32], way: Way) {
        for (i, &j) in self.reversed.iter().enumerate() {
            if j > i {
                data.swap(2 * i, 2 * j);
                data.swap(2 * i + 1, 2 * j + 1);
            }
        }
        let tables = match way {
            Way::Forward => &self.forward,
            Way::Backward => &self.backward,
        };
        for u in tables {
            let m = u.len();
            for block in data[..self.n].chunks_exact_mut(4 * m) {
                let (even, odd) = block.split_at_mut(2 * m);
                for ((e, o), &[ur, ui]) in even
                    .as_chunks_mut::<2>()
                    .0
                    .iter_mut()
                    .zip(odd.as_chunks_mut::<2>().0)
                    .zip(u)
                {
                    let [r, i] = *o;
                    let turned = [r * ur - i * ui, r * ui + i * ur];
                    let [r, i] = *e;
                    *e = [r + turned[0], i + turned[1]];
                    *o = [r - turned[0], i - turned[1]];
                }
            }
        }
    }

    /// `RFFT(data, n, n, direction)`: the transform of `n` real numbers, packed (the first and the
    /// middle one's real parts first), and back.
    fn real(&self, data: &mut [f32], way: Way) {
        let n = self.n;
        let c1 = 0.5f32;
        let [mut wtemp, mut wpi] = self.pack;
        let c2 = if way == Way::Forward {
            self.complex(data, way);
            -0.5f32
        } else {
            (wtemp, wpi) = (-wtemp, -wpi);
            0.5
        };
        let wpr = -2.0 * wtemp * wtemp;
        let (mut wr, mut wi) = (1.0 + wpr, wpi);
        for i in 1..n / 4 {
            let (a, b) = (2 * i, n - 2 * i);
            let h1r = c1 * (data[a] + data[b]);
            let h1i = c1 * (data[a + 1] - data[b + 1]);
            let h2r = -c2 * (data[a + 1] + data[b + 1]);
            let h2i = c2 * (data[a] - data[b]);
            data[a] = h1r + wr * h2r - wi * h2i;
            data[a + 1] = h1i + wr * h2i + wi * h2r;
            data[b] = h1r - wr * h2r + wi * h2i;
            data[b + 1] = -h1i + wr * h2i + wi * h2r;
            wtemp = wr;
            wr = wr * wpr - wi * wpi + wr;
            wi = wi * wpr + wtemp * wpi + wi;
        }
        let first = data[0];
        if way == Way::Forward {
            data[0] = first + data[1];
            data[1] = first - data[1];
        } else {
            data[0] = c1 * (first + data[1]);
            data[1] = c1 * (first - data[1]);
            self.complex(data, way);
        }
    }

    /// `RFFTforward(data, n, re, im)`: the whole transform of real numbers.
    fn real_forward(&self, data: &mut [f32], re: &mut [f32], im: &mut [f32]) {
        let n = self.n;
        self.real(data, Way::Forward);
        re[0] = data[0];
        im[0] = 0.0;
        re[n / 2] = data[1];
        im[n / 2] = 0.0;
        for j in (n / 2 + 1..n).rev() {
            let k = n - j;
            re[j] = data[2 * k];
            im[j] = data[2 * k + 1];
            re[k] = re[j];
            im[k] = -im[j];
        }
    }

    /// `CFFTforward(re, im, n)`: the transform of complex numbers in place.
    fn complex_forward(&self, re: &mut [f32], im: &mut [f32], work: &mut [Vec<f32>; 2]) {
        let n = self.n;
        self.real(re, Way::Forward);
        self.real(im, Way::Forward);
        let [a, b] = work;
        a.copy_from_slice(re);
        b.copy_from_slice(im);
        re[0] = a[0];
        im[0] = b[0];
        re[n / 2] = a[1];
        im[n / 2] = b[1];
        for j in (n / 2 + 1..n).rev() {
            let k = n - j;
            re[j] = a[2 * k] - b[2 * k + 1];
            im[j] = a[2 * k + 1] + b[2 * k];
            re[k] = a[2 * k] + b[2 * k + 1];
            im[k] = -a[2 * k + 1] + b[2 * k];
        }
    }

    /// `CFFTbackward(re, im, n)`: the inverse transform in place.
    fn complex_backward(&self, re: &mut [f32], im: &mut [f32], work: &mut [Vec<f32>; 2]) {
        let n = self.n;
        let [a, b] = work;
        a[0] = re[0];
        b[0] = im[0];
        a[1] = re[n / 2];
        b[1] = im[n / 2];
        for j in (n / 2 + 1..n).rev() {
            let k = n - j;
            a[2 * k] = 0.5 * (re[j] + re[k]);
            a[2 * k + 1] = 0.5 * (im[j] - im[k]);
            b[2 * k] = 0.5 * (im[j] + im[k]);
            b[2 * k + 1] = 0.5 * (-re[j] + re[k]);
        }
        self.real(a, Way::Backward);
        self.real(b, Way::Backward);
        for j in 0..n {
            re[j] = a[j] / n as f32 * 2.0;
            im[j] = b[j] / n as f32 * 2.0;
        }
    }
}

/// A cube of `n` edges, the last coordinate innermost.
struct Cube {
    n: usize,
    v: Vec<f32>,
}

impl Cube {
    fn new(n: usize) -> Cube {
        Cube {
            n,
            v: vec![0.0; n * n * n],
        }
    }

    fn at(&self, x: usize, y: usize, z: usize) -> usize {
        (x * self.n + y) * self.n + z
    }

    /// `FFTswitch_with_z(vect, n, is_y)`: the last coordinate exchanged with the second, or the
    /// first.
    fn switch_with_z(&mut self, second: bool) {
        let n = self.n;
        for a in 0..n {
            for b in 0..n {
                for c in b + 1..n {
                    let (p, q) = if second {
                        (self.at(a, b, c), self.at(a, c, b))
                    } else {
                        (self.at(b, a, c), self.at(c, a, b))
                    };
                    self.v.swap(p, q);
                }
            }
        }
    }

    /// `FFTinv_quarter(vect, n)`: each half of each axis exchanged with the other.
    fn exchange_halves(&mut self) {
        let (n, h) = (self.n, self.n / 2);
        for x in 0..h {
            for y in 0..n {
                for z in 0..n {
                    let p = self.at(x, y, z);
                    let q = self.at(x + h, (y + h) % n, (z + h) % n);
                    self.v.swap(p, q);
                }
            }
        }
    }
}

/// Every line of the last coordinate of the two cubes through `f`.
fn each_line(re: &mut Cube, im: &mut Cube, mut f: impl FnMut(&mut [f32], &mut [f32])) {
    let n = re.n;
    for (a, b) in re.v.chunks_exact_mut(n).zip(im.v.chunks_exact_mut(n)) {
        f(a, b);
    }
}

/// The transform of the real cube `re` (its imaginary part `im` made): the modulus, its halves
/// exchanged, and the argument (one frame of `MRI_fft`).
fn forward(plan: &Plan, libm: &Libm, re: &mut Cube, im: &mut Cube, work: &mut [Vec<f32>; 2]) {
    let mut line = vec![0.0f32; plan.n];
    each_line(re, im, |a, b| {
        line.copy_from_slice(a);
        plan.real_forward(&mut line, a, b);
    });
    for second in [false, true] {
        re.switch_with_z(second);
        im.switch_with_z(second);
        each_line(re, im, |a, b| plan.complex_forward(a, b, work));
        re.switch_with_z(second);
        im.switch_with_z(second);
    }
    for (a, b) in re.v.iter_mut().zip(im.v.iter_mut()) {
        let (x, y) = (*a, *b);
        *a = (x * x + y * y).sqrt();
        *b = argument(libm, x, y);
    }
    re.exchange_halves();
}

/// The inverse of [`forward`]: the real part in `re` (one frame of `MRI_ifft`).
fn backward(plan: &Plan, libm: &Libm, re: &mut Cube, im: &mut Cube, work: &mut [Vec<f32>; 2]) {
    re.exchange_halves();
    for (a, b) in re.v.iter_mut().zip(im.v.iter_mut()) {
        let (m, arg) = (*a, *b);
        *a = m * libm.cosf(arg);
        *b = m * libm.sinf(arg);
    }
    each_line(re, im, |a, b| plan.complex_backward(a, b, work));
    for second in [false, true] {
        re.switch_with_z(second);
        im.switch_with_z(second);
        each_line(re, im, |a, b| plan.complex_backward(a, b, work));
        re.switch_with_z(second);
        im.switch_with_z(second);
    }
}

/// `argument(re, im)`: the angle of a complex number (0 for 0).
fn argument(libm: &Libm, re: f32, im: f32) -> f32 {
    let pi = std::f64::consts::PI;
    let atanf = |x: f32| {
        libm.choose32(
            || math::atan2(f64::from(x), 1.0) as f32,
            || math::atanf_glibc(x),
        )
    };
    if re == 0.0 && im == 0.0 {
        return 0.0;
    }
    if re > 0.0 {
        return atanf(im / re);
    }
    if re < 0.0 {
        let a = f64::from(atanf(im / re));
        return (if im >= 0.0 { a + pi } else { a - pi }) as f32;
    }
    // (a NaN real part too)
    (if im > 0.0 { pi / 2.0 } else { -pi / 2.0 }) as f32
}

/// `MRI_Gaussian(n, std, norm, ...)`: the kernel in the cube, its centre in the middle: FreeSurfer's
/// `exp((2 - d²) / (2 std²)) / (sqrt(2 pi) std)`, `d` in voxels; by default `d` in mm (`size` a
/// voxel's edges) and, with `norm`, the values divided by their sum (FS-2006).
fn kernel(libm: &Libm, k: &mut Cube, std: f32, norm: i32, size: [f32; 3], reproduce: bool) {
    let n = k.n;
    let var = std * std;
    let f = ((2.0 * std::f64::consts::PI).sqrt() * f64::from(std)) as f32;
    let middle = n as f32 / 2.0;
    let off = |x: usize| x as f32 - middle;
    let mut i = 0;
    for x in 0..n {
        for y in 0..n {
            for z in 0..n {
                k.v[i] = if reproduce {
                    let (a, b, c) = (off(x), off(y), off(z));
                    let d2 = a * a + b * b + c * c;
                    libm.expf((2.0 - d2) / (2.0 * var)) / f
                } else {
                    let p = [x, y, z];
                    let d2: f64 = (0..3)
                        .map(|a| (f64::from(off(p[a])) * f64::from(size[a])).powi(2))
                        .sum();
                    let e = if norm != 0 { -d2 } else { 2.0 - d2 };
                    (libm.exp(e / (2.0 * f64::from(var))) / f64::from(f)) as f32
                };
                i += 1;
            }
        }
    }
    if !reproduce && norm != 0 {
        let sum: f64 = k.v.iter().map(|&v| f64::from(v)).sum();
        for v in &mut k.v {
            *v = (f64::from(*v) / sum) as f32;
        }
    }
}

/// `MRI_fft_gaussian(copy of mri, mri, std, norm)`: every frame of the volume smoothed in place by a
/// Gaussian of standard deviation `std`, its report on standard output. A volume of one voxel:
/// FreeSurfer's `FFT Error: length < cMinLength` and status 1.
pub fn mri_fft_gaussian(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    mri: &mut Mri,
    std: f32,
    norm: i32,
) -> Result<(), Fatal> {
    let dims = [mri.vg.width, mri.vg.height, mri.vg.depth].map(|d| d.max(0) as usize);
    let largest = dims.iter().copied().max().unwrap_or(0);
    let n = largest.next_power_of_two();
    let powers = dims.iter().all(|&d| d == 0 || d.is_power_of_two());
    let cube = dims.iter().all(|&d| d == n);
    if powers && !cube {
        g.notices.add(
            &FS_2007,
            format!(
                "MRI_fft: a volume of {} x {} x {} voxels put into a cube of {n}",
                dims[0], dims[1], dims[2]
            ),
        );
    }
    if !cube {
        let _ = writeln!(
            out,
            "The dimension is not a power of 2. Build a new image (size : {n})"
        );
    }
    if n < 2 {
        let _ = write!(out, "FFT : 1D -\nFFT Error: length < cMinLength\n");
        return Err(Fatal::Exit(1));
    }
    let libm = Libm::new(g.mode());
    let plan = Plan::new(&libm, n);
    let mut work = [vec![0.0f32; n], vec![0.0f32; n]];
    let reproduce = g.notices.reproduce();
    let size = [mri.vg.xsize, mri.vg.ysize, mri.vg.zsize];
    g.notices.add(
        &FS_2006,
        "MRI_fft_gaussian: the kernel is not normalised, its deviation is in voxels",
    );
    let mut im = Cube::new(n);
    let mut weight = Cube::new(n);
    kernel(&libm, &mut weight, std, norm, size, reproduce);
    forward(&plan, &libm, &mut weight, &mut im, &mut work);
    let _ = out.write_all(
        b"FFT : 1D - 2D - 3D\nGaussian FFT : 1D - 2D - 3D\ninverse FFT : 1D - 2D - 3D\n",
    );
    for f in 0..mri.nframes {
        let mut re = Cube::new(n);
        for x in 0..dims[0] {
            for y in 0..dims[1] {
                for z in 0..dims[2] {
                    let i = re.at(x, y, z);
                    re.v[i] = mri_get_vox_val(g, err, mri, x as i32, y as i32, z as i32, f, 0)?;
                }
            }
        }
        forward(&plan, &libm, &mut re, &mut im, &mut work);
        for (a, w) in re.v.iter_mut().zip(&weight.v) {
            *a *= w;
        }
        backward(&plan, &libm, &mut re, &mut im, &mut work);
        for x in 0..dims[0] {
            for y in 0..dims[1] {
                for z in 0..dims[2] {
                    let v = re.v[re.at(x, y, z)];
                    mri_set_vox_val(g, err, mri, x as i32, y as i32, z as i32, f, v, 0)?;
                }
            }
        }
    }
    note_glibc07(g, &libm, "expf, atanf, cosf, sinf, cos and sin");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The transform and back give the numbers, and the forward transform is the published sum.
    #[test]
    fn there_and_back() {
        let libm = Libm::default();
        for n in [2usize, 4, 8, 32] {
            let plan = Plan::new(&libm, n);
            let mut work = [vec![0.0f32; n], vec![0.0f32; n]];
            let x: Vec<f32> = (0..n)
                .map(|k| ((k * k * 7 + 3) % 11) as f32 - 4.0)
                .collect();
            let (mut re, mut im) = (vec![0.0; n], vec![0.0; n]);
            plan.real_forward(&mut x.clone(), &mut re, &mut im);
            for (k, (a, b)) in re.iter().zip(&im).enumerate() {
                let w = -2.0 * std::f64::consts::PI * k as f64 / n as f64;
                let sum = x.iter().enumerate().fold([0.0f64; 2], |s, (j, &v)| {
                    let t = w * j as f64;
                    [s[0] + f64::from(v) * t.cos(), s[1] - f64::from(v) * t.sin()]
                });
                assert!(
                    (f64::from(*a) - sum[0]).abs() < 1e-3,
                    "{n} {k}: {a} {sum:?}"
                );
                assert!((f64::from(*b).abs() - sum[1].abs()).abs() < 1e-3, "{n} {k}");
            }
            plan.complex_backward(&mut re, &mut im, &mut work);
            for (a, b) in re.iter().zip(&x) {
                assert!((a - b).abs() < 1e-4, "{n}: {a} {b}");
            }
        }
    }
}
