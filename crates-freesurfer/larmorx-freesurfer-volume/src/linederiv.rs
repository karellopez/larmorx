// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `MRIsampleVolumeDerivativeScale` (`utils/mri.cpp`) at one scale over many points, faster
//! (relay 78 of track D: the surface placement takes it tens of millions of times): the smoothed
//! derivative of [`crate::deriv::sample_volume_derivative_scale`], the same bits, with the scale's
//! distances and weights made once and a volume of bytes read straight where the whole line of
//! samples lies inside it.

use larmorx_core::math::Libm;
use larmorx_freesurfer_mri::mri::{MRI_UCHAR, Mri};

use crate::sample::VolumeSampler;

/// The derivative of one volume at one scale. No state is touched: threads share it.
pub struct LineDerivative<'a> {
    mri: &'a Mri,
    sampler: VolumeSampler<'a>,
    /// the bytes and the row's length, for a volume of bytes laid out as its rows step
    bytes: Option<(&'a [u8], usize)>,
    /// (distance, weight) per step
    steps: Vec<(f64, f64)>,
    /// the last step's distance
    reach: f64,
    ktotal: f64,
    /// twice `len / ktotal`
    len2: f64,
    sigma: f64,
}

/// `(double)(int)x` within `FLT_EPSILON` of `x`, for `x` in the `int` range, whose fraction is
/// `frac`.
#[inline(always)]
fn whole(frac: f64) -> bool {
    frac < f64::from(f32::EPSILON)
}

impl<'a> LineDerivative<'a> {
    /// The derivative of `mri` at the scale `sigma`; `None` where the general function must decide
    /// (a volume [`VolumeSampler`] does not read, a scale whose weights are not numbers).
    pub fn new(libm: &Libm, mri: &'a Mri, sigma: f64) -> Option<LineDerivative<'a>> {
        let sampler = VolumeSampler::new(mri)?;
        // macros.h's `MAX(a, b)`: `a >= b ? a : b`
        let max = |a: f64, b: f64| if a >= b { a } else { b };
        let step = max(0.25, sigma / 5.0);
        let last = max(2.0 * sigma, step);
        if !last.is_finite() || last / step > 1e6 {
            return None;
        }
        let zero = sigma.abs() < f64::from(f32::EPSILON);
        let (mut ktotal, mut len) = (0.0f64, 0.0f64);
        let mut steps = Vec::new();
        let mut dist = step;
        while dist <= last {
            let k = if zero {
                1.0
            } else {
                libm.exp((-dist * dist) / (2.0 * sigma * sigma))
            };
            if !k.is_finite() {
                return None;
            }
            ktotal += k;
            len += dist;
            steps.push((dist, k));
            dist += step;
        }
        let bytes = (mri.mtype == MRI_UCHAR)
            .then(|| {
                let row = usize::try_from(mri.vox_per_row).ok()?;
                Some((mri.chunk.as_deref()?, row))
            })
            .flatten();
        Some(LineDerivative {
            mri,
            sampler,
            bytes,
            reach: steps.last().map_or(0.0, |s| s.0),
            steps,
            ktotal,
            len2: 2.0 * (len / ktotal),
            sigma,
        })
    }

    /// The scale.
    pub fn sigma(&self) -> f64 {
        self.sigma
    }

    /// `MRIsampleVolumeDerivativeScale(mri, p[0], p[1], p[2], n[0], n[1], n[2], &mag, sigma)`
    /// before its sign (`MRIsampleVolumeDerivativeSign`); `None` where a sample must be read by
    /// the general function.
    #[inline]
    pub fn at(&self, p: [f64; 3], n: [f64; 3]) -> Option<f64> {
        let mri = self.mri;
        // the point clamped into the volume
        let c = |v: f64, n: i32| {
            let v = if v >= f64::from(n) {
                f64::from(n) - 1.0
            } else {
                v
            };
            if v < 0.0 { 0.0 } else { v }
        };
        let dims = [mri.vg.width, mri.vg.height, mri.vg.depth];
        let p = [c(p[0], dims[0]), c(p[1], dims[1]), c(p[2], dims[2])];
        // the line's ends: with both inside, every sample's eight voxels are
        let inside = (0..3).all(|i| {
            let r = self.reach * n[i].abs();
            p[i] - r >= 0.0 && p[i] + r < f64::from(dims[i] - 1)
        });
        let (mut vp, mut vm) = (0.0f64, 0.0f64);
        if let Some((b, row)) = self.bytes
            && inside
        {
            let slice = row * dims[1] as usize;
            for &(d, k) in &self.steps {
                let e = [d * n[0], d * n[1], d * n[2]];
                vp += k * bytes_at(b, row, slice, [p[0] + e[0], p[1] + e[1], p[2] + e[2]]);
                vm += k * bytes_at(b, row, slice, [p[0] - e[0], p[1] - e[1], p[2] - e[2]]);
            }
        } else {
            for &(d, k) in &self.steps {
                let e = [d * n[0], d * n[1], d * n[2]];
                let s = |x, y, z| self.sampler.try_sample(mri, x, y, z, 0);
                vp += k * s(p[0] + e[0], p[1] + e[1], p[2] + e[2])?;
                vm += k * s(p[0] - e[0], p[1] - e[1], p[2] - e[2])?;
            }
        }
        vm /= self.ktotal;
        vp /= self.ktotal;
        Some((vp - vm) / self.len2)
    }
}

/// [`VolumeSampler`]'s sample of a volume of bytes at a point whose eight voxels are inside it.
#[inline(always)]
fn bytes_at(b: &[u8], row: usize, slice: usize, p: [f64; 3]) -> f64 {
    let i = [p[0] as i32, p[1] as i32, p[2] as i32];
    let f = [
        p[0] - f64::from(i[0]),
        p[1] - f64::from(i[1]),
        p[2] - f64::from(i[2]),
    ];
    let o = i[2] as usize * slice + i[1] as usize * row + i[0] as usize;
    if whole(f[0]) && whole(f[1]) && whole(f[2]) {
        return f64::from(b[o]);
    }
    let g = [1.0 - f[0], 1.0 - f[1], 1.0 - f[2]];
    let pair = |o: usize| -> [f64; 2] {
        let v: [u8; 2] = b[o..o + 2].try_into().expect("two bytes");
        [f64::from(v[0]), f64::from(v[1])]
    };
    let (mm, mp, pm, pp) = (
        pair(o),
        pair(o + slice),
        pair(o + row),
        pair(o + row + slice),
    );
    let (gg, gf, fg, ff) = (g[0] * g[1], g[0] * f[1], f[0] * g[1], f[0] * f[1]);
    let t1 = gg * g[2] * mm[0];
    let t2 = gg * f[2] * mp[0];
    let t3 = gf * g[2] * pm[0];
    let t4 = gf * f[2] * pp[0];
    let t5 = fg * g[2] * mm[1];
    let t6 = fg * f[2] * mp[1];
    let t7 = ff * g[2] * pm[1];
    let t8 = ff * f[2] * pp[1];
    t1 + t2 + t3 + t4 + t5 + t6 + t7 + t8
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::deriv::sample_volume_derivative_scale;
    use larmorx_core::defects::UpstreamDefects;
    use larmorx_freesurfer_core::globals::Globals;
    use larmorx_freesurfer_mri::mri::{MRI_FLOAT, mri_alloc};
    use larmorx_freesurfer_mri::voxel::mri_set_vox_val;

    /// A small generator (xorshift): the test's numbers.
    struct Rng(u64);

    impl Rng {
        fn next(&mut self) -> u64 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            self.0
        }
        fn unit(&mut self) -> f64 {
            (self.next() >> 11) as f64 / (1u64 << 53) as f64
        }
    }

    #[test]
    fn the_general_functions_bits() {
        for mode in [UpstreamDefects::Reproduce, UpstreamDefects::Fix] {
            let mut g = Globals::new(mode);
            let (mut out, mut err) = (Vec::new(), Vec::new());
            let mut rng = Rng(0x9e37_79b9_7f4a_7c15);
            for ty in [MRI_UCHAR, MRI_FLOAT] {
                let mut m = mri_alloc(&mut g, &mut out, &mut err, 21, 18, 16, ty).unwrap();
                for c in 0..21 {
                    for r in 0..18 {
                        for s in 0..16 {
                            let v = (rng.next() % 256) as f32;
                            mri_set_vox_val(&mut g, &mut err, &mut m, c, r, s, 0, v, 0).unwrap();
                        }
                    }
                }
                let libm = Libm::quiet(g.mode());
                for sigma in [0.0, 0.25, 0.5, 1.0, 2.0, 4.0] {
                    let l = LineDerivative::new(&libm, &m, sigma).unwrap();
                    assert_eq!(l.sigma(), sigma);
                    for k in 0..400 {
                        let mut p = [0.0; 3];
                        for (x, n) in p.iter_mut().zip([21.0, 18.0, 16.0]) {
                            *x = rng.unit() * (n + 6.0) - 3.0;
                        }
                        let mut n = [rng.unit() - 0.5, rng.unit() - 0.5, rng.unit() - 0.5];
                        if k % 5 == 0 {
                            // whole coordinates along an axis
                            p = p.map(f64::round);
                            n = [0.0, 0.0, 1.0];
                        }
                        let mut want = 0.0;
                        sample_volume_derivative_scale(
                            &mut g, &mut err, &m, p[0], p[1], p[2], n[0], n[1], n[2], &mut want,
                            sigma,
                        )
                        .unwrap();
                        let got = l.at(p, n).unwrap();
                        assert_eq!(got.to_bits(), want.to_bits(), "{ty} {sigma} {p:?} {n:?}");
                    }
                }
            }
        }
    }
}
