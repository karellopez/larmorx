// SPDX-License-Identifier: Apache-2.0
//! What cortex looks like around a vertex: the histogram of its intensities and the robust Gaussian fit to it
//! (`specs/freesurfer-maths.md` §5.7), the library's numbers made fast.
//!
//! The fit tries some 1,500 widths, each a sum of exponentials over the middle of the histogram, and keeps the best. Here every width's error is
//! reckoned first to about twelve digits, many at once, and only those that may be the smallest are computed as FreeSurfer computes them.

use larmorx_core::wide::{self, Kernel};
use larmorx_fs_core::maths::histo::Histogram;
use larmorx_fs_core::maths::{Output, Returned};
use larmorx_fs_core::mri::{Mri, Region, types};
use larmorx_fs_core::{Process, Stop};

use super::grid::{Grid, gauss};

/// The histogram of a volume in a cube, over the voxels the labels number 3 or 42 (`MRIhistogramLabelRegion` of each, added up). `grid` and
/// `labels` hold the voxels of `m` and of the segmentation `of`.
pub(crate) fn histogram(
    p: &mut Process,
    (m, grid): (&Mri, &Grid<f32>),
    (of, labels): (&Mri, &Grid<f32>),
    r: &Region,
) -> Result<Histogram, Stop> {
    let span = |from: i32, d: i32, n: usize| {
        let to = i64::from(from) + i64::from(d);
        from.max(0) as usize..to.clamp(0, n as i64) as usize
    };
    let [nx, ny, nz] = grid.size;
    let (x, y, z) = (
        span(r.x, r.dx, nx),
        span(r.y, r.dy, ny),
        span(r.z, r.dz, nz),
    );
    let rows = || {
        let x = &x;
        let y = &y;
        z.clone().flat_map(move |z| {
            y.clone().map(move |y| {
                let first = (z * ny + y) * nx;
                first + x.start..first + x.end.max(x.start)
            })
        })
    };
    let (mut low, mut high) = (10_000f32, -10_000f32);
    for row in rows() {
        for &v in &grid.voxels[row] {
            low = if v < low { v } else { low };
            high = if v > high { v } else { high };
        }
    }
    let plain = low.is_finite() && high.is_finite() && high - low > 1e-3 && high - low < 1e5;
    if !plain {
        let mut side = |label: i32| {
            p.mri_histogram_label_region(m, of, r, label, 0)?
                .ok_or(Stop::Exit(1))
        };
        let (mut h, other) = (side(3)?, side(42)?);
        for (c, o) in h.counts.iter_mut().zip(&other.counts) {
            *c += o;
        }
        return Ok(h);
    }
    let bins = (f64::from(high - low) + 1.0 + 0.5) as i32;
    let Returned::New(mut h) = p.histo_init(None, bins, low.into(), high.into())? else {
        return Err(Stop::Exit(1));
    };
    let (whole, first, size) = (m.kind != types::FLOAT, low as i32, h.bin_size);
    for row in rows() {
        for (v, l) in grid.voxels[row.clone()].iter().zip(&labels.voxels[row]) {
            if *l != 3.0 && *l != 42.0 {
                continue;
            }
            let q = if whole {
                (*v as i32 - first) as f32 / size
            } else {
                (v - low) / size
            };
            let b = (f64::from(q) + 0.5) as usize;
            if let Some(c) = h.counts.get_mut(b).filter(|_| b < bins as usize) {
                *c += 1.0;
            }
        }
    }
    Ok(h)
}

/// The most bins the fit's middle may have here; more go the library's way.
const MOST: usize = 512;

/// The mean and the width of the Gaussian fitted to the middle of a histogram (`HISTOrobustGaussianFit`).
pub(crate) fn robust_fit(p: &mut Process, h: &Histogram, share: f64) -> Result<(f64, f64), Stop> {
    let slow = |p: &mut Process| {
        let fit = p.histo_robust_gaussian_fit(&mut h.clone(), share)?;
        Ok((fit.offset.unwrap_or(0.0), fit.sigma.unwrap_or(0.0)))
    };
    let n = h.nbins;
    if !(h.bin_size > 0.0 && h.bin_size < 1e6) || n < 2 || h.counts.len() < n as usize {
        return slow(p);
    }
    let used = n as usize;
    let sigma = (2.0 / f64::from(h.bin_size)) as f32;
    let Returned::New(s) = p.histo_smooth(&mut h.clone(), Output::New, sigma)? else {
        return slow(p);
    };
    let peak = p.histo_find_highest_peak_in_region(&s, 0, n);
    if peak < 0 {
        return slow(p);
    }
    let top = peak as usize;
    let mean = s.bins[top];
    let Returned::New(z) = p.histo_linear_scale(&mut h.clone(), Output::New, 1.0, -mean)? else {
        return slow(p);
    };
    // the middle: as far as the counts are above a share of the peak's
    let start = (peak as f32 + 10.0 / s.bin_size) as i32;
    if start >= n {
        return slow(p);
    }
    let mut v = p.histo_find_next_valley(&s, start);
    let reach = if v < 0 {
        let Returned::New(c) = p.histo_make_cdf(&mut z.clone(), Output::New)? else {
            return slow(p);
        };
        v = p.histo_find_bin_with_count(&c, share as f32);
        let Some(&reach) = usize::try_from(v).ok().and_then(|v| c.bins.get(v)) else {
            return slow(p);
        };
        reach
    } else {
        let least = f64::from(h.counts[top]) * share;
        while f64::from(h.counts[v as usize]) < least && v > peak + 1 {
            v -= 1;
        }
        h.bins[v as usize] - h.bins[top]
    };
    let mut low = p.histo_find_bin(&z, -reach);
    let mut high = p.histo_find_bin(&z, reach);
    while low >= high {
        let wider = ((low - 1).max(0), (high + 1).min(n - 1));
        if wider == (low, high) {
            return slow(p);
        }
        (low, high) = wider;
    }
    if high - low < 12 {
        high += (12 - (high - low)) / 2;
        low -= (12 - (high - low)) / 2;
    }
    // (kept within the bins whatever its width: observed where the peak lies closer to an end than the reach; the library's function
    // takes the bins that are not there for empty ones)
    (low, high) = (low.max(0), high.min(n - 1));
    if (high - low) as usize >= MOST {
        return slow(p);
    }
    let middle = low as usize..high as usize + 1;
    let step = f64::from(h.bin_size / 10.0);
    let most = f64::from(used as f32 * h.bin_size / 2.0);
    let mut widths = Vec::new();
    let mut w = step;
    while w <= most {
        widths.push(w);
        w += step;
    }
    let (at, counts) = (&z.bins[middle.clone()], &z.counts[middle]);
    let mut errors = vec![(0f64, false); widths.len()];
    wide::run(Errors {
        at,
        counts,
        widths: &widths,
        errors: &mut errors,
    });
    let least = errors
        .iter()
        .filter(|e| !e.1)
        .fold(f64::INFINITY, |a, e| a.min(e.0));
    let whole: f64 = counts.iter().map(|c| f64::from(*c) * f64::from(*c)).sum();
    // (the errors above hold to better than a part in 10^10 of the numbers they are made of)
    let near = least + 1e-9 * (least + whole);
    let mut best: Option<(f64, f64)> = None;
    for (&w, (error, open)) in widths.iter().zip(&errors) {
        // (an error that is no number is open)
        if best.is_some() && !open && *error > near {
            continue;
        }
        let e = exact(p, at, counts, w);
        if best.is_none_or(|b| e < b.0) {
            best = Some((e, w));
        }
    }
    Ok((mean.into(), best.map_or(0.0, |b| b.1)))
}

/// The error of one width, as FreeSurfer computes it.
fn exact(p: &mut Process, at: &[f32], counts: &[f32], w: f64) -> f64 {
    let root = (2.0 * std::f64::consts::PI).sqrt();
    let (r, square) = (w * root, (2.0 * w) * w);
    let g: Vec<f64> = at
        .iter()
        .map(|z| {
            let z = f64::from(*z);
            gauss(p, -z * z / square)
        })
        .collect();
    let (mut sum, mut n) = (0f64, 0i32);
    for (g, c) in g.iter().zip(counts) {
        let g = 1.0 / r * g;
        if g > LEAST {
            sum += f64::from(*c) / g;
            n += 1;
        }
    }
    let scale = sum / f64::from(n);
    let mut error = 0f64;
    for (g, c) in g.iter().zip(counts) {
        let d = scale / r * g - f64::from(*c);
        error += d * d;
    }
    error
}

/// The least height of the curve at which a bin says something of its scale.
const LEAST: f64 = 1e-3;

/// The errors of all the widths, nearly; `true` beside one that hangs on a last digit.
struct Errors<'a> {
    at: &'a [f32],
    counts: &'a [f32],
    widths: &'a [f64],
    errors: &'a mut [(f64, bool)],
}

impl Kernel for Errors<'_> {
    type Out = ();
    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        let n = self.at.len().min(MOST);
        let mut square = vec![0f64; n];
        for (s, z) in square.iter_mut().zip(self.at) {
            *s = -f64::from(*z) * f64::from(*z);
        }
        let mut count = vec![0f64; n];
        for (to, c) in count.iter_mut().zip(self.counts) {
            *to = f64::from(*c);
        }
        let mut g = vec![0f64; n];
        for (&w, to) in self.widths.iter().zip(self.errors) {
            let by = 1.0 / (2.0 * w * w);
            let high = 1.0 / (w * (2.0 * std::f64::consts::PI).sqrt());
            for (g, s) in g.iter_mut().zip(&square) {
                *g = high * exp(s * by);
            }
            const LANES: usize = 8;
            let (mut sum, mut many, mut close) = ([0f64; LANES], [0f64; LANES], [0f64; LANES]);
            for (g, c) in g.chunks(LANES).zip(count.chunks(LANES)) {
                for (l, (g, c)) in g.iter().zip(c).enumerate() {
                    let on = if *g > LEAST { 1.0 } else { 0.0 };
                    sum[l] += on * c / if *g > LEAST { *g } else { 1.0 };
                    many[l] += on;
                    close[l] += if (g - LEAST).abs() < 1e-12 { 1.0 } else { 0.0 };
                }
            }
            let scale = sum.iter().sum::<f64>() / many.iter().sum::<f64>();
            let mut error = [0f64; LANES];
            for (g, c) in g.chunks(LANES).zip(count.chunks(LANES)) {
                for (l, (g, c)) in g.iter().zip(c).enumerate() {
                    let d = scale * g - c;
                    error[l] += d * d;
                }
            }
            let error = error.iter().sum::<f64>();
            *to = (error, close.iter().sum::<f64>() > 0.0 || error.is_nan());
        }
    }
}

/// The exponential of a number not above 0, to about fifteen digits.
#[inline(always)]
fn exp(x: f64) -> f64 {
    // (the sum rounds to a whole number and leaves it in the last bits)
    const ROUND: f64 = 6_755_399_441_055_744.0;
    const HIGH: f64 = 0.693_147_180_369_123_8;
    const LOW: f64 = 1.908_214_929_270_587_7e-10;
    let x = if x < -700.0 { -700.0 } else { x };
    let shifted = x * std::f64::consts::LOG2_E + ROUND;
    let k = shifted - ROUND;
    let r = (x - k * HIGH) - k * LOW;
    let mut sum = 1.0 / 6_227_020_800.0;
    for c in [
        1.0 / 479_001_600.0,
        1.0 / 39_916_800.0,
        1.0 / 3_628_800.0,
        1.0 / 362_880.0,
        1.0 / 40_320.0,
        1.0 / 5_040.0,
        1.0 / 720.0,
        1.0 / 120.0,
        1.0 / 24.0,
        1.0 / 6.0,
        0.5,
        1.0,
        1.0,
    ] {
        sum = sum * r + c;
    }
    let power = f64::from_bits((shifted.to_bits() << 52).wrapping_add(1.0f64.to_bits()));
    sum * power
}

#[cfg(test)]
mod tests {
    use super::*;
    use larmorx_core::defects::UpstreamDefects::{Fix, Reproduce};
    use larmorx_fs_core::Environment;

    fn draws(mut state: u64) -> impl FnMut(u32) -> u32 {
        move |n| {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            ((state >> 33) as u32) % n
        }
    }

    #[test]
    fn the_exponential_is_near() {
        for i in 0..200_000 {
            let x = -f64::from(i) * 3.3e-3;
            let (a, b) = (exp(x), x.exp());
            assert!((a - b).abs() <= 4e-15 * b, "{x}: {a} {b}");
        }
    }

    /// Beside the library's fit and histogram on cubes of random cortex.
    #[test]
    fn beside_the_library() {
        let mut draw = draws(9);
        for case in 0..60 {
            let mut p = Process::silent(
                Environment::default(),
                if case % 2 == 0 { Reproduce } else { Fix },
            );
            let kind = [types::SHORT, types::UCHAR, types::FLOAT][case % 3];
            let mut m = p.mri_alloc(20, 19, 18, kind, 1, true).unwrap();
            let mut l = p.mri_alloc(20, 19, 18, types::INT, 1, true).unwrap();
            let (centre, spread) = (60 + draw(120), 5 + draw(40));
            for z in 0..18 {
                for y in 0..19 {
                    for x in 0..20 {
                        let noise = (0..4).map(|_| draw(2 * spread)).sum::<u32>() / 4;
                        let v = if draw(5) == 0 {
                            draw(250)
                        } else {
                            centre + noise
                        };
                        let v = v.min(255) as f32
                            + if kind == types::FLOAT {
                                draw(100) as f32 / 100.0
                            } else {
                                0.0
                            };
                        p.mri_set_vox_val(&mut m, x, y, z, 0, v, 0).unwrap();
                        let label = [3, 42, 2, 0][draw(4) as usize];
                        p.mri_set_vox_val(&mut l, x, y, z, 0, label as f32, 0)
                            .unwrap();
                    }
                }
            }
            let region = Region {
                x: draw(12) as i32 - 6,
                y: draw(12) as i32 - 4,
                z: draw(9) as i32 - 2,
                dx: 15,
                dy: 15,
                dz: 15,
            };
            let mut side = |label| {
                p.mri_histogram_label_region(&m, &l, &region, label, 0)
                    .unwrap()
                    .unwrap()
            };
            let (mut want, other) = (side(3), side(42));
            want.counts
                .iter_mut()
                .zip(&other.counts)
                .for_each(|(a, b)| *a += b);
            let (g, k) = (
                Grid::new(&mut p, &m, |v| v).unwrap(),
                Grid::new(&mut p, &l, |v| v).unwrap(),
            );
            let got = histogram(&mut p, (&m, &g), (&l, &k), &region).unwrap();
            assert_eq!(got, want, "{case}");
            let Returned::New(h) = p.histo_smooth(&mut want, Output::New, 4.0).unwrap() else {
                panic!("a histogram");
            };
            let fit = p.histo_robust_gaussian_fit(&mut h.clone(), 0.2).unwrap();
            let got = robust_fit(&mut p, &h, 0.2).unwrap();
            assert_eq!(
                (Some(got.0), Some(got.1)),
                (fit.offset, fit.sigma),
                "{case}"
            );
        }
    }
}
