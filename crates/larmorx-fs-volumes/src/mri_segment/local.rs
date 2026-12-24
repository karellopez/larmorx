// SPDX-License-Identifier: Apache-2.0
//! The undecided voxels labelled by the histogram around them: FreeSurfer's `MRIhistoSegment`
//! (`specs/freesurfer-volume.md` §52) on volumes of bytes.
//!
//! FreeSurfer makes a histogram of the window around every undecided voxel, smooths it and looks for
//! the two tissues' peaks and the valley between them. Undecided voxels lie side by side, so here the
//! window slides along a row: the columns that leave it and those that enter are counted. The
//! smoothing sums many bins side by side, each in FreeSurfer's order. A window's result depends on
//! nothing else, so slices are shared among the threads.

use larmorx_core::wide::{self, Kernel};
use larmorx_fs_core::mri::Mri;
use larmorx_fs_core::{Process, Stop};

use super::{bytes, bytes_mut, extents};
use crate::bits::share;

/// The labels of the undecided voxels, of the white matter and of what is none.
const UNDECIDED: u8 = 128;
const WHITE: u8 = 255;
const OTHER: u8 = 1;
/// The values of a byte.
const VALUES: usize = 256;
/// The kernel's most weights here.
const TAPS: usize = 25;
/// The smoothing's deviation.
const SIGMA: f32 = 3.0;
/// The least intensity of the grey matter's peak.
const GREY: i32 = 72;
/// A peak's window, and the least of its height that its mean is.
const PEAK: usize = 11;
const PART: f32 = 0.15;

/// The limits of the white matter's intensities and the grey matter's highest.
#[derive(Clone, Copy)]
pub(super) struct Limits {
    pub wm_low: i32,
    pub wm_hi: i32,
    pub gray_hi: i32,
}

/// `MRIhistoSegment(m, labels, wm_low, wm_hi, gray_hi, window, 3)`; false (nothing changed) where it
/// does not serve: diagnostics, a window of one value, a search that never ends.
pub(super) fn relabel(
    p: &mut Process,
    m: &Mri,
    labels: &mut Mri,
    limits: Limits,
    window: i32,
    threads: usize,
) -> Result<bool, Stop> {
    if p.gdiag != 0 || !(1..=501).contains(&window) {
        return Ok(false);
    }
    let kernel = p.mri_gaussian_1d(SIGMA, -1)?;
    let kernel = kernel
        .voxels
        .as_deref()
        .unwrap_or_default()
        .as_chunks::<4>()
        .0;
    let kernel: Vec<f32> = kernel.iter().map(|b| f32::from_le_bytes(*b)).collect();
    let Ok(kernel) = <[f32; TAPS]>::try_from(kernel) else {
        return Ok(false);
    };
    let [w, h, _] = extents(m).map(|n| n.max(0) as usize);
    let from = bytes(m);
    let slices = bytes(labels).chunks((w * h).max(1)).enumerate();
    let mut slices: Vec<_> = slices.map(|(z, s)| (z, s, Some(Vec::new()))).collect();
    share(threads, slices.iter_mut().collect(), |(z, labels, out)| {
        *out = wide::run(Slice {
            from,
            size: extents(m).map(|n| n as usize),
            z: *z,
            labels,
            limits,
            window: window as usize,
            kernel: &kernel,
        });
    });
    let found: Option<Vec<_>> = slices.into_iter().map(|(.., out)| out).collect();
    let Some(found) = found else {
        return Ok(false);
    };
    let to = bytes_mut(labels);
    for (i, label) in found.into_iter().flatten() {
        to[i as usize] = label;
    }
    Ok(true)
}

/// The undecided voxels of a slice: their places and labels, none where one window is not served.
struct Slice<'a> {
    from: &'a [u8],
    size: [usize; 3],
    z: usize,
    labels: &'a [u8],
    limits: Limits,
    window: usize,
    kernel: &'a [f32; TAPS],
}

impl Kernel for Slice<'_> {
    type Out = Option<Vec<(u32, u8)>>;
    #[inline(always)]
    fn run<const BYTES: usize>(self) -> Self::Out {
        let [w, h, d] = self.size;
        let mut out = Vec::new();
        let mut histogram = Smoothed::new(self.kernel);
        let half = self.window / 2;
        // the window: from `half` places before the voxel, so many that lie in the volume
        let span = |c: usize, n: usize| {
            let from = c.saturating_sub(half);
            from..(c + self.window).saturating_sub(half).clamp(from, n)
        };
        let slices = span(self.z, d);
        for (y, row) in self.labels.chunks(w).enumerate() {
            let rows = span(y, h);
            let mut counts = [0u32; VALUES];
            let mut last = 0..0;
            for x in (0..w).filter(|&x| row[x] == UNDECIDED) {
                let columns = span(x, w);
                let fresh = last.is_empty() || columns.start - last.start > last.len() / 3;
                if fresh {
                    counts = [0; VALUES];
                }
                for z in slices.clone() {
                    for y in rows.clone() {
                        let line = &self.from[(z * h + y) * w..][..w];
                        if fresh {
                            for &v in &line[columns.clone()] {
                                counts[usize::from(v)] += 1;
                            }
                            continue;
                        }
                        for &v in &line[last.start..columns.start] {
                            counts[usize::from(v)] -= 1;
                        }
                        for &v in &line[last.end..columns.end] {
                            counts[usize::from(v)] += 1;
                        }
                    }
                }
                last = columns;
                let i = (self.z * h + y) * w + x;
                let label = histogram.label(&counts, self.from[i].into(), self.limits)?;
                out.push((i as u32, label));
            }
        }
        Some(out)
    }
}

/// A window's histogram, smoothed: a bin for every value from the window's least to its largest.
struct Smoothed<'a> {
    kernel: &'a [f32; TAPS],
    /// The sums of the weights that lie in a histogram of so many bins, for each of its bins.
    weights: Vec<Vec<f32>>,
    low: i32,
    /// The bins, and room for whole vectors.
    bins: [f32; VALUES + 16],
    n: usize,
}

impl<'a> Smoothed<'a> {
    fn new(kernel: &'a [f32; TAPS]) -> Self {
        Smoothed {
            kernel,
            weights: vec![Vec::new(); VALUES + 1],
            low: 0,
            bins: [0.0; VALUES + 16],
            n: 0,
        }
    }

    /// `HISTOsmooth` of the counts.
    #[inline(always)]
    fn smooth(&mut self, counts: &[u32; VALUES]) {
        const HALF: usize = TAPS / 2;
        let low = counts.iter().position(|&c| c != 0).unwrap_or(0);
        let high = counts.iter().rposition(|&c| c != 0).unwrap_or(0);
        let n = high - low + 1;
        (self.low, self.n) = (low as i32, n);
        // (bins outside the histogram count nothing)
        let mut padded = [0f32; VALUES + 2 * TAPS + 16];
        for (to, &c) in padded[HALF..].iter_mut().zip(&counts[low..=high]) {
            *to = c as f32;
        }
        let weights = &mut self.weights[n];
        if weights.is_empty() {
            weights.extend((0..n + 16).map(|b| {
                let inside = |x: &usize| b + x >= HALF && b + x - HALF < n;
                let taps = (0..TAPS).filter(inside);
                taps.fold(0f32, |sum, x| sum + self.kernel[x])
            }));
        }
        for b in (0..n).step_by(16) {
            let mut sum = [0f32; 16];
            for (x, &k) in self.kernel.iter().enumerate() {
                let c: &[f32; 16] = padded[b + x..b + x + 16].try_into().expect("16 bins");
                for i in 0..16 {
                    sum[i] += k * c[i];
                }
            }
            let of: &[f32; 16] = weights[b..b + 16].try_into().expect("16 bins");
            for i in 0..16 {
                self.bins[b + i] = sum[i] / of[i];
            }
        }
    }

    /// The first and the last bin of a search between two intensities: one more on both sides; none
    /// for a first intensity above the histogram's.
    #[inline(always)]
    fn region(&self, from: i32, to: i32) -> (usize, usize) {
        let last = self.n as i32 - 1;
        let first = from.saturating_sub(self.low);
        let first = match first {
            first if first > last => 0,
            first => first.saturating_sub(1).max(0),
        };
        let end = to.saturating_sub(self.low).max(0);
        let end = if end >= last { last } else { end + 1 };
        (first as usize, end as usize)
    }

    /// `HISTOfindLastPeakInRegion`: the intensity of the last bin that none of the five on either side
    /// exceeds and that rises from their mean.
    #[inline(always)]
    fn last_peak(&self, largest: f32, from: i32, to: i32) -> Option<i32> {
        let least = PART * largest;
        let (first, last) = self.region(from, to);
        let bins = &self.bins[..self.n];
        for b in (first..=last).rev() {
            let c = bins[b];
            let around = &bins[b.saturating_sub(PEAK / 2)..(b + PEAK / 2 + 1).min(self.n)];
            if around.iter().any(|&v| v > c) {
                continue;
            }
            let mean = around.iter().fold(0f32, |sum, v| sum + v) / PEAK as f32;
            if mean >= least && f64::from(c - mean) >= 1.9 {
                return Some(self.low + b as i32);
            }
        }
        None
    }

    /// `HISTOfindValley`: the intensity of the first bin whose whole count neither of its neighbours is
    /// below.
    #[inline(always)]
    fn valley(&self, largest: f32, from: i32, to: i32) -> Option<i32> {
        if largest < 1.0 {
            return None;
        }
        let (first, last) = self.region(from, to);
        let bins = &self.bins[..self.n];
        let whole = |b: usize| bins[b] as i32;
        (first..=last)
            .find(|&b| {
                let c = whole(b);
                (b == 0 || whole(b - 1) >= c) && (b + 1 == self.n || whole(b + 1) >= c)
            })
            .map(|b| self.low + b as i32)
    }

    /// The label of a voxel of the window whose counts these are; none for a window of one value and
    /// for a search that comes back to a peak.
    #[inline(always)]
    fn label(&mut self, counts: &[u32; VALUES], own: i32, limits: Limits) -> Option<u8> {
        self.smooth(counts);
        if self.n < 2 {
            return None;
        }
        let bins = &self.bins[..self.n];
        let largest = bins.iter().fold(0f32, |m, &v| if v > m { v } else { m });
        let Limits {
            wm_low,
            wm_hi,
            gray_hi,
        } = limits;
        let Some(mut white) = self.last_peak(largest, wm_low, wm_hi.wrapping_sub(7)) else {
            return Some(UNDECIDED);
        };
        let mut grey = self.last_peak(largest, GREY, white - 10);
        // (a grey peak that is too bright is the white one)
        while let Some(peak) = grey.filter(|&g| g > gray_hi) {
            if peak >= white {
                return None;
            }
            white = peak;
            grey = self.last_peak(largest, GREY, white - 10);
        }
        let valley = match grey {
            Some(grey) => self.valley(largest, grey + 2, white - 2),
            None => None,
        };
        Some(match valley {
            Some(v) if v < gray_hi && (own - v).abs() > 2 => {
                if own >= v {
                    WHITE
                } else {
                    OTHER
                }
            }
            _ => UNDECIDED,
        })
    }
}
