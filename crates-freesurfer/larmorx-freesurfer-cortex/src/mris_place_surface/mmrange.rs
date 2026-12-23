// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The cortex's range of intensities around a place, fast (`--mmvol`; relay 80 of track D, speed):
//! [`Quick::range`], the same bits as [`super::multimodal`]'s step-by-step functions.
//!
//! Three quarters of FreeSurfer's time here go into `HISTOrobustGaussianFit`, which tries every
//! width of a Gaussian in steps of a tenth of a bin and keeps the first of the smallest errors.
//! Here all the widths are tried with a quick exponential (good to about 12 digits, made for
//! several bins at once); the widths whose errors are within a billionth of the smallest are then
//! tried with the library's own steps, and the first smallest of those is FreeSurfer's. The
//! white matter's histogram and the cumulative ones, which nobody reads, are not made.

use larmorx_core::math::Libm;
use larmorx_core::wide;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::histo::{
    Histogram, histo_abs, histo_alloc, histo_find_bin, histo_find_bin_with_count,
    histo_find_highest_peak_in_region, histo_find_next_valley, histo_linear_scale, histo_make_cdf,
    histo_smooth,
};
use larmorx_freesurfer_core::log::Fatal;
use larmorx_freesurfer_mri::mri::{MRI_FLOAT, MRI_SHORT, MRI_UCHAR, MRI_USHRT, Mri};

use super::multimodal::{Args, Range, limits};
use super::options::CONTRAST_T2;

/// `HISTOrobustGaussianFit`'s `MIN_BINS`.
const MIN_BINS: i32 = 12;
/// More bins than this are left to the library.
const MOST_BINS: f64 = 100_000.0;

/// A volume of bytes, shorts or `float`s read straight, with the cortex's voxels.
pub struct Quick<'a> {
    data: &'a [u8],
    mtype: i32,
    n: [i32; 3],
    /// Whether each voxel is cortex.
    cortex: &'a [bool],
    whalf: i32,
    a: &'a Args,
}

/// One thread's arrays.
pub struct Scratch {
    g: Globals,
    vals: Vec<f32>,
    of_cortex: Vec<f32>,
    v2: Vec<f64>,
    c: Vec<f64>,
    e: Vec<f64>,
    /// An exponential below the smallest number: glibc's `errno`.
    pub erange: bool,
    /// A count past a histogram's end read (FS-22).
    pub beyond: bool,
}

impl Scratch {
    pub fn new(g: &Globals) -> Scratch {
        let mut g = g.clone();
        g.notices = larmorx_core::defects::Notices::new(g.notices.mode());
        Scratch {
            g,
            vals: Vec::new(),
            of_cortex: Vec::new(),
            v2: Vec::new(),
            c: Vec::new(),
            e: Vec::new(),
            erange: false,
            beyond: false,
        }
    }
}

impl<'a> Quick<'a> {
    /// `None` for a volume laid out otherwise.
    pub fn new(t2: &'a Mri, cortex: &'a [bool], whalf: i32, a: &'a Args) -> Option<Quick<'a>> {
        let size = match t2.mtype {
            MRI_UCHAR => 1,
            MRI_SHORT | MRI_USHRT => 2,
            MRI_FLOAT => 4,
            _ => return None,
        };
        let n = [t2.vg.width, t2.vg.height, t2.vg.depth];
        let all = n.iter().try_fold(1usize, |p, &x| {
            p.checked_mul(usize::try_from(x).ok().filter(|&x| x > 0)?)
        })?;
        let data = t2.chunk.as_deref()?.get(..all.checked_mul(size)?)?;
        let plain =
            t2.bytes_per_vox == size && usize::try_from(t2.vox_per_row) == usize::try_from(n[0]);
        (plain && cortex.len() == all && whalf >= 0).then_some(Quick {
            data,
            mtype: t2.mtype,
            n,
            cortex,
            whalf,
            a,
        })
    }

    /// The region's values, and those of its cortex.
    fn gather(&self, s: &mut Scratch, at: [i32; 3]) -> Option<()> {
        let cut = |k: usize| {
            let lo = at[k].checked_sub(self.whalf)?.max(0);
            let hi = at[k]
                .checked_add(self.whalf)?
                .checked_add(1)?
                .min(self.n[k]);
            (lo < hi).then_some((lo as usize, hi as usize))
        };
        let ((x0, x1), (y0, y1), (z0, z1)) = (cut(0)?, cut(1)?, cut(2)?);
        s.vals.clear();
        s.of_cortex.clear();
        for z in z0..z1 {
            for y in y0..y1 {
                let row = (z * self.n[1] as usize + y) * self.n[0] as usize;
                let (a, b) = (row + x0, row + x1);
                let from = s.vals.len();
                match self.mtype {
                    MRI_UCHAR => s.vals.extend(self.data[a..b].iter().map(|&v| f32::from(v))),
                    MRI_SHORT => s.vals.extend(
                        self.data[2 * a..2 * b]
                            .as_chunks::<2>()
                            .0
                            .iter()
                            .map(|&v| f32::from(i16::from_le_bytes(v))),
                    ),
                    MRI_USHRT => s.vals.extend(
                        self.data[2 * a..2 * b]
                            .as_chunks::<2>()
                            .0
                            .iter()
                            .map(|&v| f32::from(u16::from_le_bytes(v))),
                    ),
                    _ => s.vals.extend(
                        self.data[4 * a..4 * b]
                            .as_chunks::<4>()
                            .0
                            .iter()
                            .map(|&v| f32::from_le_bytes(v)),
                    ),
                }
                for (&v, &c) in s.vals[from..].iter().zip(&self.cortex[a..b]) {
                    if c {
                        s.of_cortex.push(v);
                    }
                }
            }
        }
        Some(())
    }

    /// The cortex's histogram (`MRIhistogramLabelRegion` of both hemispheres, added), smoothed.
    fn histogram(&self, s: &mut Scratch) -> Option<Histogram> {
        let (mut lo, mut hi) = (f32::INFINITY, f32::NEG_INFINITY);
        let mut whole = true;
        for &v in &s.vals {
            whole &= v.is_finite();
            lo = lo.min(v);
            hi = hi.max(v);
        }
        let span = f64::from(hi - lo) + 1.0;
        if !whole || !(1.5..MOST_BINS).contains(&span) {
            return None;
        }
        let nbins = (span + 0.5) as i32;
        let mut h = histo_alloc(&mut s.g, &mut std::io::sink(), nbins).ok()?;
        let mn = f64::from(lo);
        (h.min, h.max) = (lo, hi);
        h.bin_size = ((f64::from(hi) - mn) / f64::from(nbins - 1)) as f32;
        for (b, x) in h.bins.iter_mut().enumerate() {
            *x = (f64::from(h.bin_size * b as f32) + mn) as f32;
        }
        let whole_numbers = self.mtype != MRI_FLOAT;
        let bmin = lo as i32;
        for &v in &s.of_cortex {
            let q = if whole_numbers {
                (v as i32 - bmin) as f32 / h.bin_size
            } else {
                (v - lo) / h.bin_size
            };
            *h.counts.get_mut((f64::from(q) + 0.5) as usize)? += 1.0;
        }
        Some(histo_smooth(&mut s.g, &h, None, 4.0).unwrap_new())
    }

    /// The ranges around the voxel `at` away from the cerebellum's cortex and near it; `None`
    /// where the library must make them.
    pub fn range(&self, s: &mut Scratch, at: [i32; 3]) -> Option<[Range; 2]> {
        self.gather(s, at)?;
        let hs = self.histogram(s)?;
        if histo_find_highest_peak_in_region(&hs, 0, hs.nbins - 1) < 0 {
            return None;
        }
        let (mean, sigma) = if self.a.contrast == CONTRAST_T2 {
            fit(s, &hs, 0.2).ok()??
        } else {
            (0.0, 0.0)
        };
        Some([false, true].map(|near| limits(&hs, self.a, mean, sigma, near)))
    }
}

/// `exp(x)` for `x` not above 0, to about 12 digits; 0 below -700.
#[inline(always)]
fn quick_exp(x: f64) -> f64 {
    const MAGIC: f64 = 6_755_399_441_055_744.0;
    const LN2_HI: f64 = 6.931_471_803_691_238e-1;
    const LN2_LO: f64 = 1.908_214_929_270_587_7e-10;
    let t = x * std::f64::consts::LOG2_E + MAGIC;
    let k = t - MAGIC;
    let r = (x - k * LN2_HI) - k * LN2_LO;
    let mut p = 1.0 / 479_001_600.0;
    for c in [
        1.0 / 39_916_800.0,
        1.0 / 3_628_800.0,
        1.0 / 362_880.0,
        1.0 / 40_320.0,
        1.0 / 5040.0,
        1.0 / 720.0,
        1.0 / 120.0,
        1.0 / 24.0,
        1.0 / 6.0,
        0.5,
        1.0,
        1.0,
    ] {
        p = p * r + c;
    }
    let y = f64::from_bits(p.to_bits().wrapping_add(t.to_bits() << 52));
    if x > -700.0 { y } else { 0.0 }
}

/// One width tried quickly: the counts' fit with a Gaussian of it, whose height is the mean of what
/// the bins of more than a thousandth give; `None` without such a bin, -1 where one lies on that
/// limit (only the exact numbers tell).
struct Try<'a> {
    /// The bins' values squared, their signs changed; their counts.
    v2: &'a [f64],
    c: &'a [f64],
    e: &'a mut [f64],
    norm: f64,
    inv: f64,
}

/// The sums' lanes, the same in every copy.
const LANES: usize = 8;

impl wide::Kernel for Try<'_> {
    type Out = Option<f64>;

    #[inline(always)]
    fn run<const BYTES: usize>(self) -> Option<f64> {
        let (norm, inv) = (self.norm, self.inv);
        let (v8, c8) = (
            self.v2.as_chunks::<LANES>().0,
            self.c.as_chunks::<LANES>().0,
        );
        let e8 = self.e.as_chunks_mut::<LANES>().0;
        let (mut scale, mut n, mut close) = ([0.0f64; LANES], [0.0f64; LANES], [0.0f64; LANES]);
        for ((v, c), e) in v8.iter().zip(c8).zip(e8.iter_mut()) {
            for k in 0..LANES {
                let p = norm * quick_exp(v[k] * inv);
                e[k] = p;
                let on = p > 1e-3;
                close[k] += if (p - 1e-3).abs() < 1e-11 { 1.0 } else { 0.0 };
                scale[k] += if on { c[k] / p } else { 0.0 };
                n[k] += if on { 1.0 } else { 0.0 };
            }
        }
        let n: f64 = n.iter().sum();
        if n == 0.0 {
            return None;
        }
        if close.iter().any(|&x| x > 0.0) {
            return Some(-1.0);
        }
        let scale = scale.iter().sum::<f64>() / n;
        let mut error = [0.0f64; LANES];
        for (e, c) in e8.iter().zip(c8) {
            for k in 0..LANES {
                let d = scale * e[k] - c[k];
                error[k] += d * d;
            }
        }
        Some(error.iter().sum())
    }
}

/// `HISTOrobustGaussianFit(h, max_percentile, &mean, &sigma)`: `None` where the library must do it.
fn fit(s: &mut Scratch, h: &Histogram, max_percentile: f64) -> Result<Option<(f64, f64)>, Fatal> {
    let err = &mut std::io::sink();
    let g = &mut s.g;
    if h.bin_size <= 0.0 {
        return Ok(None);
    }
    let sqrt_2pi = (2.0 * std::f64::consts::PI).sqrt();
    let hs = histo_smooth(g, h, None, (2.0 / f64::from(h.bin_size)) as f32).unwrap_new();
    let peak = histo_find_highest_peak_in_region(&hs, 0, hs.nbins);
    let Ok(top) = usize::try_from(peak) else {
        return Ok(None);
    };
    let mean = f64::from(hs.bins[top]);
    let hz = histo_linear_scale(g, h, None, 1.0, (-mean) as f32).unwrap_new();
    let habs = histo_abs(g, err, &hz, None)?.unwrap_new();
    let start = f64::from(peak as f32 + 10.0f32 / hs.bin_size);
    if !(0.0..2e9).contains(&start) {
        return Ok(None);
    }
    let mut bin = histo_find_next_valley(g, &hs, start as i32);
    let thresh = if bin < 0 {
        let hcdf = histo_make_cdf(g, err, &hz, None)?.unwrap_new();
        bin = histo_find_bin_with_count(g, &hcdf, max_percentile as f32);
        f64::from(hcdf.bins[bin as usize])
    } else {
        // (past the end: 0)
        let count = |bin: i32| h.counts.get(bin as usize).map_or(0.0, |&c| f64::from(c));
        s.beyond |= bin >= h.nbins;
        while count(bin) < f64::from(h.counts[top]) * max_percentile && bin > peak + 1 {
            bin -= 1;
        }
        if bin >= h.nbins {
            return Ok(None);
        }
        f64::from(h.bins[bin as usize] - h.bins[top])
    };
    let mut lo = histo_find_bin(g, &hz, (-thresh) as f32);
    let mut hi = histo_find_bin(g, &hz, thresh as f32);
    while lo >= hi {
        let next = ((lo - 1).max(0), (hi + 1).min(hz.nbins - 1));
        if next == (lo, hi) {
            return Ok(None);
        }
        (lo, hi) = next;
    }
    if hi - lo < MIN_BINS {
        hi += (MIN_BINS - (hi - lo)) / 2;
        lo -= (MIN_BINS - (hi - lo)) / 2;
        lo = lo.max(0);
        hi = hi.min(hz.nbins - 1);
    }
    let window = usize::try_from(lo).ok().zip(usize::try_from(hi).ok());
    let Some((lo, hi)) = window.filter(|&(lo, hi)| lo <= hi && hi < hz.bins.len()) else {
        return Ok(None);
    };
    let step = f64::from(h.bin_size / 10.0f32);
    let most = f64::from(habs.nbins as f32 * habs.bin_size / 2.0f32);
    if !(step > 0.0 && most / step < 1e6) {
        return Ok(None);
    }

    // every width, quickly
    let (vals, counts) = (&hz.bins[lo..=hi], &hz.counts[lo..=hi]);
    s.v2.clear();
    s.v2.extend(vals.iter().map(|&v| -(f64::from(v) * f64::from(v))));
    s.c.clear();
    s.c.extend(counts.iter().map(|&c| f64::from(c)));
    let far = s.v2.iter().fold(0.0f64, |a, &b| a.min(b));
    s.erange |= far / (2.0 * step * step) < -745.133;
    let total: f64 = s.c.iter().map(|c| c * c).sum();
    // (whole lanes: bins too far away to give anything, without a count)
    let whole = s.v2.len().next_multiple_of(LANES);
    s.v2.resize(whole, -1e300);
    s.c.resize(whole, 0.0);
    s.e.resize(whole, 0.0);
    let mut tried: Vec<(f64, f64)> = Vec::with_capacity((most / step) as usize + 2);
    let mut least = f64::INFINITY;
    let mut sigma = step;
    while sigma <= most {
        let (norm, inv) = (1.0 / (sigma * sqrt_2pi), 1.0 / (2.0 * sigma * sigma));
        let Some(error) = wide::run(Try {
            v2: &s.v2,
            c: &s.c,
            e: &mut s.e,
            norm,
            inv,
        }) else {
            // (0 / 0: the errors are no numbers)
            return Ok(None);
        };
        tried.push((sigma, error));
        if error >= 0.0 {
            least = least.min(error);
        }
        sigma += step;
    }
    let within = least + 1e-9 * (least + total);
    let mut near = tried.iter().filter(|t| t.1 <= within);
    let Some(&(first, _)) = near.next() else {
        return Ok(None);
    };
    let mut rest = near.peekable();
    if rest.peek().is_none() {
        return Ok(Some((mean, first)));
    }

    // the nearest ones, exactly
    let libm = Libm::new(g.mode());
    let (mut best, mut best_sigma) = (-1.0f64, 0.0f64);
    for sigma in std::iter::once(first).chain(rest.map(|t| t.0)) {
        let (mut scale, mut n) = (0.0f64, 0i32);
        for (&v, &c) in vals.iter().zip(counts) {
            let v = f64::from(v);
            let p = 1.0 / (sigma * sqrt_2pi) * libm.exp(-v * v / (2.0 * sigma * sigma));
            if p > 1e-3 {
                scale += f64::from(c) / p;
                n += 1;
            }
        }
        scale /= f64::from(n);
        let mut sse = 0.0f64;
        for (&v, &c) in vals.iter().zip(counts) {
            let v = f64::from(v);
            let p = scale / (sigma * sqrt_2pi) * libm.exp(-v * v / (2.0 * sigma * sigma));
            let e = p - f64::from(c);
            sse += e * e;
        }
        if sse < best || best < 0.0 {
            (best, best_sigma) = (sse, sigma);
        }
    }
    Ok(Some((mean, best_sigma)))
}

#[cfg(test)]
mod tests {
    use super::{Scratch, fit, quick_exp};
    use larmorx_core::defects::UpstreamDefects;
    use larmorx_freesurfer_core::globals::Globals;
    use larmorx_freesurfer_core::histo::{histo_alloc, histo_robust_gaussian_fit, histo_smooth};

    #[test]
    fn quick_exp_is_near() {
        for k in 0..70_000 {
            let x = -f64::from(k) / 100.03;
            let (a, b) = (quick_exp(x), larmorx_core::math::exp(x));
            assert!((a - b).abs() <= 2e-13 * b, "{x} {a} {b}");
        }
        assert_eq!(quick_exp(-701.0), 0.0);
    }

    /// The same mean and width as the library's fit, on histograms of one or two humps.
    #[test]
    fn the_fit_is_the_librarys() {
        let mut x = 0x9e37_79b9_7f4a_7c15u64;
        let mut next = move || {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            x
        };
        let mut done = 0;
        for k in 0..400 {
            let mode = [UpstreamDefects::Reproduce, UpstreamDefects::Fix][k % 2];
            let mut g = Globals::new(mode);
            let nbins = 20 + (next() % 230) as i32;
            let mut h = histo_alloc(&mut g, &mut std::io::sink(), nbins).expect("a histogram");
            h.bin_size = [1.0, 1.0, 1.0, 0.731, 1.004_2][k % 5];
            let lo = (next() % 90) as f32;
            for b in 0..nbins as usize {
                h.bins[b] = lo + h.bin_size * b as f32;
            }
            let (m1, m2) = (next() % nbins as u64, next() % nbins as u64);
            for i in 0..600 {
                let m = if i % 3 == 0 { m1 } else { m2 };
                let spread = (next() % 12) as i64 + (next() % 12) as i64 - 11;
                let b = m as i64 + spread;
                if let Some(c) = usize::try_from(b).ok().and_then(|b| h.counts.get_mut(b)) {
                    *c += 1.0;
                }
            }
            let mut hs = histo_smooth(&mut g, &h, None, 4.0).unwrap_new();
            let mut s = Scratch::new(&g);
            let quick = fit(&mut s, &hs, 0.2).ok().flatten();
            let r = histo_robust_gaussian_fit(&mut g, &mut std::io::sink(), None, &mut hs, 0.2);
            let (_, mean, sigma) = r.ok().expect("a fit");
            if let Some((m, w)) = quick {
                done += 1;
                assert_eq!((Some(m), Some(w)), (mean, sigma), "case {k}");
            }
        }
        assert!(done > 350, "{done}");
    }
}
