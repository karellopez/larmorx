// SPDX-License-Identifier: Apache-2.0
//! The control points a pass finds in a volume (`specs/freesurfer-filter.md` §26, §28), as sets of
//! bits.
//!
//! A search asks whether every voxel around one lies within two limits. One reading of the volume
//! gives the voxels that do themselves, for every search that needs no earlier result ([`read`]),
//! with the range of the values; the windows are then taken from the sets, 64 voxels at a time
//! ([`Bits::inner`]). A pass reads the volume three times: the sets of its first searches, the
//! histogram, the sets of what follows from the tissues' levels. The points grow from the last ones
//! found, never by a walk through the volume.

use larmorx_core::defects::FS_597;
use larmorx_core::wide::{self, Kernel};
use larmorx_fs_core::maths::histo::Histogram;
use larmorx_fs_core::maths::{Output, Returned};
use larmorx_fs_core::{Process, Stop};

use super::field::Voxels;
use crate::bits::{Bits, share};
use crate::input::to_int;
use crate::text::floats;

/// The new control points that a search has to find to be the last.
const ENOUGH: u64 = 10;
/// The most bins of a histogram made here.
const MOST_BINS: usize = 4096;
/// The first number beyond the `int` range.
const BEYOND: f32 = 2_147_483_648.0;
/// The words of a set that one task works on.
const WORDS: usize = 1024;

/// What is asked of a voxel's value.
#[derive(Clone, Copy, Debug)]
enum Test {
    /// Its whole number (cut toward 0) lies within the two, both included.
    Whole(f32, f32),
    /// It lies between the two.
    Between(f32, f32),
    /// It lies within the two, both included.
    Within(f32, f32),
}

impl Test {
    #[inline(always)]
    fn of(self, v: &[f32; 64]) -> [u8; 64] {
        use std::array::from_fn;
        match self {
            Test::Whole(low, high) => from_fn(|i| {
                let v = v[i] as i32 as f32;
                u8::from(v >= low) & u8::from(v <= high)
            }),
            Test::Between(low, high) => from_fn(|i| u8::from(v[i] > low) & u8::from(v[i] < high)),
            Test::Within(low, high) => from_fn(|i| u8::from(v[i] >= low) & u8::from(v[i] <= high)),
        }
    }
}

/// 64 bytes of 0 and 1 as bits.
#[inline(always)]
fn packed(is: &[u8; 64]) -> u64 {
    let mut bits = 0;
    for (k, b) in is.as_chunks::<8>().0.iter().enumerate() {
        let b = u64::from_le_bytes(*b).wrapping_mul(0x0102_0408_1020_4080) >> 56;
        bits |= b << (8 * k);
    }
    bits
}

/// The values of 64 voxels, asked.
struct Asked<'a, const N: usize>(&'a [f32; 64], &'a [Test; N]);

impl<const N: usize> Kernel for Asked<'_, N> {
    type Out = [u64; N];
    #[inline(always)]
    fn run<const BYTES: usize>(self) -> [u64; N] {
        let mut sets = [0; N];
        for (set, test) in sets.iter_mut().zip(self.1) {
            *set = packed(&test.of(self.0));
        }
        sets
    }
}

/// The smallest and the largest value; whether all are numbers whose whole number is an `int`.
struct Range<'a>(&'a [f32]);

impl Kernel for Range<'_> {
    type Out = ([f32; 2], bool);
    #[inline(always)]
    fn run<const BYTES: usize>(self) -> Self::Out {
        let mut low = [f32::INFINITY; 16];
        let mut high = [f32::NEG_INFINITY; 16];
        let mut odd = [0u8; 16];
        let mut take = |k: usize, v: f32| {
            low[k] = if v < low[k] { v } else { low[k] };
            high[k] = if v > high[k] { v } else { high[k] };
            odd[k] |= 1 - u8::from(v.abs() < BEYOND);
        };
        let (blocks, rest) = self.0.as_chunks::<16>();
        for v in blocks {
            for (k, v) in v.iter().enumerate() {
                take(k, *v);
            }
        }
        for v in rest {
            take(0, *v);
        }
        let low = low.iter().fold(f32::INFINITY, |a, &b| a.min(b));
        let high = high.iter().fold(f32::NEG_INFINITY, |a, &b| a.max(b));
        ([low, high], odd == [0; 16])
    }
}

/// A volume whose voxels outside `support` are 0.
#[derive(Clone, Copy)]
pub(super) struct Head<'a> {
    pub volume: &'a Voxels,
    pub support: &'a Bits,
    pub xsize: f32,
    pub threads: usize,
}

impl Head<'_> {
    /// The place of a set's word `k` in the volume, and its voxels.
    fn place(&self, k: usize) -> (usize, usize) {
        let (width, row) = (self.support.size[0] as usize, self.support.words_of_row());
        let start = k / row * width + k % row * 64;
        (start, (width - k % row * 64).min(64))
    }

    /// The values of a set's word: how many, and 0 for the others.
    fn values(&self, k: usize) -> ([f32; 64], usize) {
        let (from, n) = self.place(k);
        let mut v = [0f32; 64];
        for (v, b) in v.iter_mut().zip(&self.volume[from..from + n]) {
            *v = f32::from_le_bytes(*b);
        }
        (v, n)
    }

    pub(super) fn at(&self, i: usize) -> f32 {
        f32::from_le_bytes(self.volume[i])
    }

    /// The voxels that pass each of the tests, the values' range (of the whole volume), and whether
    /// all are sound.
    fn read<const N: usize>(&self, tests: [Test; N]) -> ([Bits; N], [f32; 2], bool) {
        struct Part<'a, const N: usize> {
            start: usize,
            support: &'a [u64],
            sets: [&'a mut [u64]; N],
            range: [f32; 2],
            sound: bool,
        }
        let mut out: [Bits; N] = std::array::from_fn(|_| Bits::none(self.support.size));
        let mut parts: Vec<Part<N>> = Vec::new();
        {
            let mut chunks = out.each_mut().map(|b| b.words_mut().chunks_mut(WORDS));
            for (k, support) in self.support.words().chunks(WORDS).enumerate() {
                parts.push(Part {
                    start: k * WORDS,
                    support,
                    sets: chunks.each_mut().map(|c| c.next().unwrap_or_default()),
                    range: [f32::INFINITY, f32::NEG_INFINITY],
                    sound: true,
                });
            }
        }
        let of_zeros = wide::run(Asked(&[0.0; 64], &tests));
        share(self.threads, parts.iter_mut().collect(), |part| {
            for (k, &word) in part.support.iter().enumerate() {
                let (found, n, range, sound) = if word == 0 {
                    let (_, n) = self.place(part.start + k);
                    (of_zeros, n, [0.0; 2], true)
                } else {
                    let (v, n) = self.values(part.start + k);
                    let (range, sound) = wide::run(Range(&v[..n]));
                    (wide::run(Asked(&v, &tests)), n, range, sound)
                };
                for (set, found) in part.sets.iter_mut().zip(found) {
                    set[k] = found & (u64::MAX >> (64 - n));
                }
                let [low, high] = part.range;
                part.range = [low.min(range[0]), high.max(range[1])];
                part.sound &= sound;
            }
        });
        let mut range = [f32::INFINITY, f32::NEG_INFINITY];
        let mut sound = true;
        for part in &parts {
            range = [range[0].min(part.range[0]), range[1].max(part.range[1])];
            sound &= part.sound;
        }
        drop(parts);
        (out, range, sound)
    }

    /// `MRIhistogram(m, 0)`: a bin for every whole number of the range.
    fn histogram(&self, p: &mut Process, range: [f32; 2]) -> Result<Histogram, Stop> {
        let mut h = bins_of(p, range, None)?;
        let (low, size, most) = (range[0], h.bin_size, h.nbins.max(1) as usize);
        let mut parts: Vec<(usize, &[u64], Vec<u32>)> = Vec::new();
        // (few tasks: each counts into bins of its own)
        let each = self.support.words().len().div_ceil(4 * self.threads.max(1));
        for (k, words) in self.support.words().chunks(each).enumerate() {
            parts.push((k * each, words, vec![0; most + 1]));
        }
        share(
            self.threads,
            parts.iter_mut().collect(),
            |(start, words, counts)| {
                for (k, _) in words.iter().enumerate().filter(|(_, w)| **w != 0) {
                    let (v, n) = self.values(*start + k);
                    for b in &wide::run(BinsOf { v: &v, low, size })[..n] {
                        counts[(*b as usize).min(most)] += 1;
                    }
                }
            },
        );
        let mut counts = vec![0u64; most + 1];
        for (.., part) in &parts {
            counts
                .iter_mut()
                .zip(part)
                .for_each(|(a, &b)| *a += u64::from(b));
        }
        let zeros: usize = (self.support.words().iter().enumerate())
            .filter(|(_, w)| **w == 0)
            .map(|(k, _)| self.place(k).1)
            .sum();
        let zero = wide::run(BinsOf {
            v: &[0.0; 64],
            low,
            size,
        })[0];
        counts[(zero as usize).min(most)] += zeros as u64;
        counts[most - 1] += counts[most];
        for (c, &n) in h.counts.iter_mut().zip(&counts[..most]) {
            *c = n as f32;
        }
        Ok(h)
    }

    /// `MRIhistogramLabel(m, set, 1, n)`: the histogram of a set's voxels, in `n` bins or in one for
    /// every whole number.
    pub(super) fn histogram_of(
        &self,
        p: &mut Process,
        set: &Bits,
        n: Option<i32>,
    ) -> Result<Histogram, Stop> {
        let values: Vec<f32> = set.places().map(|i| self.at(i)).collect();
        let (range, _) = wide::run(Range(&values));
        let mut h = bins_of(p, range, n)?;
        let (low, size, most) = (range[0], h.bin_size, h.nbins.max(1) as usize);
        for v in values.chunks(64) {
            let mut all = [low; 64];
            all[..v.len()].copy_from_slice(v);
            for b in &wide::run(BinsOf { v: &all, low, size })[..v.len()] {
                h.counts[(*b as usize).min(most - 1)] += 1.0;
            }
        }
        Ok(h)
    }
}

/// The histogram of a range, empty: `n` bins, or one for every whole number.
fn bins_of(p: &mut Process, [low, high]: [f32; 2], n: Option<i32>) -> Result<Histogram, Stop> {
    let n = n.unwrap_or_else(|| p.nint(f64::from(high - low) + 1.0));
    match p.histo_init(None, n, low.into(), high.into())? {
        Returned::New(h) => Ok(h),
        _ => Ok(Histogram::new(0)),
    }
}

/// The bins of values at or above `low`: the nearest one of each.
struct BinsOf<'a> {
    v: &'a [f32; 64],
    low: f32,
    size: f32,
}

impl Kernel for BinsOf<'_> {
    type Out = [i32; 64];
    #[inline(always)]
    fn run<const BYTES: usize>(self) -> [i32; 64] {
        std::array::from_fn(|i| {
            let q = (f64::from(self.v[i]) - f64::from(self.low)) as f32 / self.size;
            (f64::from(q) + 0.5) as i32
        })
    }
}

/// The half-width of a window in voxels: `nint`, and rounded up.
fn half(p: &mut Process, mm: f32, xsize: f32) -> usize {
    p.nint((mm / xsize).into()).max(0) as usize
}

fn half_up(mm: f32, xsize: f32) -> usize {
    (mm / xsize).ceil() as usize
}

/// The control points of the gentle search (§26), without the file's; none where this path does not
/// serve.
pub(super) fn gently(head: Head, wm: f32, above: f32, below: f32) -> Option<Bits> {
    let (a, b, t) = (f64::from(above), f64::from(below), f64::from(wm));
    let limits = [
        [t - 1.5 * b, t + 1.5 * a],
        [f64::from(wm - below), f64::from(wm + above)],
    ];
    // (whole numbers that a byte holds)
    let limits = limits.map(|l| l.map(f64::trunc));
    if !limits.iter().flatten().all(|v| (0.0..=255.0).contains(v)) {
        return None;
    }
    let tests = limits.map(|[low, high]| Test::Whole(low as f32, high as f32));
    let ([wide, narrow], _, sound) = head.read(tests);
    if !sound {
        return None;
    }
    let mut found = wide.inner(half_up(3.0, head.xsize), head.threads);
    found.join(&narrow.inner(half_up(2.0, head.xsize), head.threads));
    remove_outliers(&mut found);
    Some(found)
}

/// The first searches of the three-dimensional normalisation (`MRInormFindControlPoints` with every
/// step), which need no level.
pub(super) struct Start {
    wm: f32,
    above: f32,
    below: f32,
    range: [f32; 2],
    /// The points of the first two searches, from which the levels are taken.
    found: Bits,
    /// Those of the next one, with which the others begin.
    control: Bits,
    /// Two millimetres in voxels.
    two: usize,
}

impl Start {
    /// None where this path does not serve: a search that has to look again (`others` the control
    /// points it finds that are none of its own), a histogram of an unusual size.
    pub(super) fn of(
        p: &mut Process,
        head: Head,
        wm: f32,
        above: f32,
        below: f32,
        others: u64,
    ) -> Option<Start> {
        let (a, b) = (1.5 * f64::from(above), 1.5 * f64::from(below));
        let tests = [
            around(wm, b as f32, a as f32),
            around(wm, below, above),
            around(wm, b.ceil() as f32, a.ceil() as f32),
        ];
        let ([first, second, third], range, sound) = head.read(tests);
        let [three, two] = [3.0, 2.0].map(|mm| half(p, mm, head.xsize));
        let mut found = first.inner(three, head.threads);
        let control = third.inner(three, head.threads);
        let bins = f64::from(range[1] - range[0]) + 2.0;
        let enough = found.count() >= ENOUGH + others && control.count() >= ENOUGH;
        if !sound || !enough || bins > MOST_BINS as f64 {
            return None;
        }
        found.join(&second.inner(two, head.threads));
        Some(Start {
            wm,
            above,
            below,
            range,
            found,
            control,
            two,
        })
    }

    /// The control points, without the file's (`filed`, which the levels are taken from too).
    pub(super) fn control_points(
        self,
        p: &mut Process,
        head: Head,
        filed: Option<&Bits>,
    ) -> Result<Bits, Stop> {
        let Start {
            wm,
            above,
            below,
            range,
            mut found,
            mut control,
            two,
        } = self;
        if let Some(filed) = filed {
            found.join(filed);
        }
        let [white, grey] = levels(p, head, &found, range)?;
        drop(found);
        let low = (f64::from(wm) - (f64::from(white - grey) / 3.0).floor()) as f32;
        let widest = f64::from(wm) - 1.5 * f64::from(below);
        let low = if widest >= f64::from(low) {
            widest as f32
        } else {
            low
        };
        let q = (white - grey) / 4.0;
        let (least, high) = (wm - q, above + wm);
        let lower = if least >= wm - below {
            least
        } else {
            wm - below
        };
        let ([near, between, within], ..) = head.read([
            around(wm, (wm - low).ceil(), above.ceil()),
            Test::Between(least, high),
            Test::Within(lower, high),
        ]);
        control.join(&near.inner(two, head.threads));
        let grow = Grow {
            head,
            wm,
            slack: q / 2.0,
        };
        let open = between.inner(half_up(1.0, head.xsize), head.threads);
        grow.faces(&mut control, &open);
        grow.around(&mut control, &within.with_faces());
        remove_outliers(&mut control);
        Ok(control)
    }
}

/// The limits of a window search.
fn around(wm: f32, below: f32, above: f32) -> Test {
    Test::Whole((wm - below).floor(), (wm + above).floor())
}

/// §28's tissue levels of a volume under a set of control points: the white matter's and the grey
/// matter's.
fn levels(p: &mut Process, head: Head, found: &Bits, range: [f32; 2]) -> Result<[f32; 2], Stop> {
    let h = head.histogram_of(p, found, None)?;
    let mut top = (-1, 0f32);
    for (k, &n) in h.counts.iter().enumerate() {
        if n > top.1 {
            top = (k as i32, n);
        }
    }
    let peak = "white matter peak found at %2.0f\n";
    let mut wm = value_of(p, &h, top.0);
    p.put_out(&floats(peak, &[wm]));
    let mut h = head.histogram(p, range)?;
    p.histo_clear_zero_bin(&mut h);
    for (n, bin) in h.counts.iter_mut().zip(&h.bins) {
        if (0.0..=5.0).contains(bin) {
            *n = 0.0;
        }
    }
    let Returned::New(h) = p.histo_smooth(&mut h, Output::New, 2.0)? else {
        return Ok([wm, 0.0]);
    };
    let [from, to] = [wm - 20.0, wm + 20.0].map(|v| to_int(p, v.into()));
    let white = p.histo_find_highest_peak_in_region(&h, from, to);
    wm = value_of(p, &h, white);
    p.put_out(&floats(peak, &[wm]));
    // `k` bins of 1 below another
    let below = |b: i32, k: f32| f64::from(b as f32 - k * h.bin_size);
    let at = p.nint(below(white, 5.0));
    p.histo_find_previous_valley(&h, at);
    let peak_below = |p: &mut Process, b: i32| {
        let from = to_int(p, below(b, 10.0));
        if from == i32::MIN {
            p.note(
                &FS_597,
                "a peak search from below the int range: none (FreeSurfer crashes)",
            );
            return -1;
        }
        p.histo_find_previous_peak(&h, from, 10)
    };
    let mut grey = peak_below(p, white);
    if grey < 0 {
        grey = p.histo_find_bin(&h, 0.75 * wm);
    }
    let from = to_int(p, below(grey, 10.0));
    let valley = p.histo_find_previous_valley(&h, from);
    let mut fluid = peak_below(p, valley);
    if fluid < 0 {
        fluid = p.histo_find_bin(&h, (f64::from(grey) * 0.5) as f32);
    }
    let part = |of: i32, by: f64| by * f64::from(of);
    if f64::from(grey) > part(white, 0.8) {
        grey = part(white, 0.8) as i32;
    }
    if f64::from(fluid) > part(grey, 0.75) {
        fluid = part(grey, 0.75) as i32;
    }
    if value_of(p, &h, grey) < 40.0 {
        grey = part(white, 0.7) as i32;
    }
    if fluid <= 0 || valley <= 0 {
        fluid = part(grey, 0.5) as i32;
    }
    let gm = value_of(p, &h, grey);
    let line = format!("gm peak at %2.0f ({grey}), valley at %2.0f ({valley})\n");
    let low = value_of(p, &h, valley);
    p.put_out(&floats(&line, &[gm, low]));
    let threshold = grey.wrapping_mul(2).wrapping_add(fluid) / 3;
    let of = [value_of(p, &h, fluid), value_of(p, &h, threshold)];
    p.put_out(&floats(
        "csf peak at %2.0f, setting threshold to %2.0f\n",
        &of,
    ));
    Ok([wm, gm])
}

/// The value of a histogram's bin; 0 outside it (FS-597).
fn value_of(p: &mut Process, h: &Histogram, k: i32) -> f32 {
    let bin = usize::try_from(k).ok().and_then(|k| h.bins.get(k));
    if bin.is_none() {
        p.note(
            &FS_597,
            "a tissue level's bin outside the smoothed histogram: 0 (FreeSurfer reads memory it does not own)",
        );
    }
    bin.copied().unwrap_or(0.0)
}

/// The outlier removal (§26): a control point with fewer than two others around it goes, in the
/// order of the scan. A place past the volume's sides is the nearest one in it.
fn remove_outliers(control: &mut Bits) {
    let [_, h, d] = control.size;
    let row = control.words_of_row();
    for k in 0..control.words().len() {
        let mut left = control.words()[k];
        if left == 0 {
            continue;
        }
        let (y, z) = ((k / row) as i32 % h, (k / row) as i32 / h);
        while left != 0 {
            let x = (k % row * 64) as i32 + left.trailing_zeros() as i32;
            left &= left - 1;
            let mut n = control.three(x, y, z).count_ones();
            for (y, z) in (0..9)
                .filter(|&i| i != 4)
                .map(|i| (y + i % 3 - 1, z + i / 3 - 1))
            {
                if n >= 3 {
                    break;
                }
                let (y, z) = (y.clamp(0, h - 1), z.clamp(0, d - 1));
                n += control.three(x, y, z).count_ones();
            }
            if n < 3 {
                control.clear([x, y, z]);
            }
        }
    }
}

/// The growth of the control points where the intensities go on slowly (§28, steps 8 and 9).
struct Grow<'a> {
    head: Head<'a>,
    wm: f32,
    /// How far below its control points' mean a voxel may lie.
    slack: f32,
}

impl Grow<'_> {
    /// Step 8: a voxel of `open` with a control point beside it.
    fn faces(&self, control: &mut Bits, open: &Bits) {
        let beside = |of: &Bits, k: usize, y: i32, z: i32| {
            of.word(k, [-1, y, z])
                | of.word(k, [1, y, z])
                | of.word(k, [0, y - 1, z])
                | of.word(k, [0, y + 1, z])
                | of.word(k, [0, y, z - 1])
                | of.word(k, [0, y, z + 1])
        };
        // (the voxel and the six beside it, of the 27 around it)
        self.grow(control, open, beside, 0o020_272_020, 1);
    }

    /// Step 9: a voxel of `open` with four control points around it.
    fn around(&self, control: &mut Bits, open: &Bits) {
        let beside = |of: &Bits, k: usize, y: i32, z: i32| {
            let rows = (0..9).map(|i| [y + i % 3 - 1, z + i / 3 - 1]);
            rows.fold(0, |any, [y, z]| {
                any | of.word(k, [-1, y, z]) | of.word(k, [0, y, z]) | of.word(k, [1, y, z])
            })
        };
        self.grow(control, open, beside, 0o777_777_777, 4);
    }

    /// Passes over the voxels beside the points of the last one, until one adds nothing: `beside`
    /// gives them for a word of a row, `places` those of the 27 around a voxel that count.
    fn grow(
        &self,
        control: &mut Bits,
        open: &Bits,
        beside: impl Fn(&Bits, usize, i32, i32) -> u64,
        places: u32,
        least: u32,
    ) {
        let h = control.size[1];
        let row = control.words_of_row();
        let mut last = control.clone();
        loop {
            let mut added = Vec::new();
            for (k, (&open, &is)) in open.words().iter().zip(control.words()).enumerate() {
                let candidates = open & !is;
                if candidates == 0 {
                    continue;
                }
                let (y, z) = ((k / row) as i32 % h, (k / row) as i32 / h);
                let mut left = candidates & beside(&last, k % row, y, z);
                let mut takes = 0;
                while left != 0 {
                    let b = left.trailing_zeros();
                    left &= left - 1;
                    let x = (k % row * 64) as i32 + b as i32;
                    if self.takes(control, [x, y, z], places, least) {
                        takes |= 1 << b;
                    }
                }
                if takes != 0 {
                    added.push((k, takes));
                }
            }
            if added.is_empty() {
                return;
            }
            last.words_mut().fill(0);
            for (k, bits) in added {
                last.words_mut()[k] = bits;
                control.words_mut()[k] |= bits;
            }
        }
    }

    /// Whether a voxel becomes a control point: the mean of those around it, in FreeSurfer's order.
    fn takes(&self, control: &Bits, [x, y, z]: [i32; 3], places: u32, least: u32) -> bool {
        let [w, h, d] = control.size;
        let mut around = 0;
        for i in 0..9 {
            let (y, z) = (
                (y + i % 3 - 1).clamp(0, h - 1),
                (z + i / 3 - 1).clamp(0, d - 1),
            );
            around |= control.three(x, y, z) << (3 * i);
        }
        let mut left = around & places;
        let n = left.count_ones();
        if n < least {
            return false;
        }
        let own = self.head.at(((z * h + y) * w + x) as usize);
        if own >= self.wm {
            return true;
        }
        let mut sum = 0f32;
        while left != 0 {
            let i = left.trailing_zeros() as i32;
            left &= left - 1;
            let x = (x + i % 3 - 1).clamp(0, w - 1);
            let y = (y + i / 3 % 3 - 1).clamp(0, h - 1);
            let z = (z + i / 9 - 1).clamp(0, d - 1);
            sum += self.head.at(((z * h + y) * w + x) as usize);
        }
        sum / n as f32 - own < self.slack
    }
}
