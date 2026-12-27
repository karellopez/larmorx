// SPDX-License-Identifier: Apache-2.0
//! `-thresh` (`specs/freesurfer-surfio.md` §94, §103): which neighbours count in a fit, and the extremes of the curvatures cut by a
//! histogram, beyond what a share of all leaves out.

use larmorx_core::defects::FS_377;
use larmorx_fs_core::maths::{Output, histo::Histogram};
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::fundamental::{Ask, Curvatures};
use larmorx_fs_surf::shape::Shape;
use larmorx_fs_surf::threads::{filled, ranges};

use super::lists::Lists;
use super::text;

/// The bins of the histograms the extremes are cut by.
const BINS: i32 = 1000;

/// The mean distance to the neighbours over all lists, repeats and all.
fn mean_distance(s: &Shape, lists: &Lists, threads: usize) -> f64 {
    let far = |v: usize, w: u32| {
        let (p, q) = (&s.at[v], &s.at[w as usize]);
        let d = [q[0] - p[0], q[1] - p[1], q[2] - p[2]];
        f64::from((d[2] * d[2] + (d[0] * d[0] + d[1] * d[1])).sqrt())
    };
    let of = |v: usize| lists.of(v).iter().map(move |&w| far(v, w));
    let there = |v: &usize| !s.is_ripped(*v);
    let parts: Vec<_> = ranges(s.vertices()).collect();
    let sums = filled(threads, parts.len(), |i| {
        parts[i].clone().filter(there).flat_map(of).sum::<f64>()
    });
    let count = (0..s.vertices()).filter(there).map(|v| lists.of(v).len());
    let count = count.sum::<usize>() as f64;
    let mean = sums.iter().sum::<f64>() / count;
    // (above 4 mm nobody asks how far; below, the sum in FreeSurfer's order)
    if mean > 4.001 {
        return mean;
    }
    (0..s.vertices()).filter(there).flat_map(of).sum::<f64>() / count
}

/// The curvatures of every vertex over its list; `share`: with a number of 0 or more, only neighbours farther than a quarter of the mean
/// distance count, and beyond what this share of all leaves out the curvatures are cut.
pub(crate) fn curvatures(
    p: &mut Process,
    s: &Shape,
    lists: &Lists,
    share: f64,
) -> Result<Curvatures, Stop> {
    let mut ask = Ask::default();
    if share >= 0.0 {
        let m = mean_distance(s, lists, s.threads) * 0.25;
        let m = if m < 1.0 { m } else { 1.0 };
        ask.least = m * m;
    }
    let mut c = s.curvatures_over(p, &|v| lists.of(v), ask)?;
    if share >= 0.0 {
        cut_both(p, s, &mut c, share)?;
    }
    Ok(c)
}

/// The values between which a histogram's bins hold all but a share of what lies on each side of its peak.
fn limits(p: &mut Process, h: &mut Histogram, share: f64) -> Result<Option<[f32; 2]>, Stop> {
    p.histo_make_pdf(h, Output::First)?;
    let peak = p.histo_find_highest_peak_in_region(h, 0, BINS);
    if peak < 0 {
        return Ok(None);
    }
    let count = |b: i32| f64::from(h.count(b));
    let end = |bins: &mut dyn Iterator<Item = i32>, total: f64, last: i32| {
        let mut sum = 0.0;
        for b in bins {
            sum += count(b);
            if sum > total * share {
                return h.bin(b);
            }
        }
        h.bin(last)
    };
    let above: f64 = (peak..BINS).map(count).sum();
    let below: f64 = (1..=peak).rev().map(count).sum();
    // (where even the last bin but one leaves too many: the last one; observed)
    let high = end(&mut (peak..BINS - 1), above, BINS - 1);
    let low = end(&mut (1..=peak).rev(), below, 0);
    Ok(Some([low, high]))
}

/// The histogram of some numbers over their own range; none of its bins for one that has no place there, which FreeSurfer writes far
/// outside.
fn histogram(
    p: &mut Process,
    values: impl Iterator<Item = f32> + Clone,
    crash: &'static larmorx_core::defects::Defect,
) -> Result<Histogram, Stop> {
    let (mut low, mut high) = (1000f64, -1000f64);
    for v in values.clone().map(f64::from) {
        low = if v < low { v } else { low };
        high = if v > high { v } else { high };
    }
    let scale = f64::from(BINS - 1) / (high - low);
    let mut h = Histogram::new(BINS);
    h.bin_size = (1.0 / scale) as f32;
    let mut lost = false;
    for v in values.map(f64::from) {
        let b = (v - low) * scale;
        let b = if b < 0.0 { b - 0.5 } else { b + 0.5 };
        if b > -1.0 && b < f64::from(BINS) {
            h.counts[b as usize] += 1.0;
        } else {
            lost = true;
        }
    }
    if lost {
        if p.mode().reproduce() {
            p.note(crash, "FreeSurfer's crash");
            return Err(Stop::Exit(139));
        }
        p.note(crash, "such values left out of the histogram");
    }
    for (b, to) in h.bins.iter_mut().enumerate() {
        *to = (b as f64 / scale + low) as f32;
    }
    Ok(h)
}

/// The extremes of the two principal curvatures cut (§103.6).
fn cut_both(p: &mut Process, s: &Shape, c: &mut Curvatures, share: f64) -> Result<(), Stop> {
    let there: Vec<usize> = (0..s.vertices()).filter(|&v| !s.is_ripped(v)).collect();
    if there.is_empty() {
        return Ok(());
    }
    let mut ends = [[0f32; 2]; 2];
    for (values, to) in [&c.first, &c.second].into_iter().zip(&mut ends) {
        let mut h = histogram(p, there.iter().map(|&v| values[v]), &FS_377)?;
        let Some(l) = limits(p, &mut h, share)? else {
            return Ok(());
        };
        *to = l;
    }
    let [[low1, high1], [low2, high2]] = ends;
    let mut cut = 0;
    for &v in &there {
        let (mut k1, mut k2) = (c.first[v], c.second[v]);
        for (k, low, high) in [(&mut k1, low1, high1), (&mut k2, low2, high2)] {
            if *k > high {
                *k = high;
                cut += 1;
            }
            if *k < low {
                *k = low;
                cut += 1;
            }
        }
        c.set(v, [k1, k2]);
    }
    if cut > 0 {
        let [a, b, c, d] = [low1, high1, low2, high2].map(|v| text("%2.2f", v.into()));
        p.put_err(
            format!("{cut} vertices thresholded to be in k1 ~ [{a} {b}], k2 ~ [{c} {d}]\n")
                .as_bytes(),
        );
    }
    Ok(())
}

/// A number a vertex without its extremes (`MRIShistoThresholdCurvature`, §94).
pub(crate) fn cut(p: &mut Process, s: &Shape, v: &mut [f32], share: f64) -> Result<(), Stop> {
    let there: Vec<usize> = (0..v.len()).filter(|&i| !s.is_ripped(i)).collect();
    let mut h = histogram(
        p,
        there.iter().map(|&i| v[i]),
        &larmorx_core::defects::FS_364,
    )?;
    // (the share in single precision here, unlike the principal curvatures': observed where a sum meets it exactly)
    let share = f64::from(share as f32);
    let Some([low, high]) = limits(p, &mut h, share)? else {
        p.note(&larmorx_core::defects::FS_365, "nothing cut");
        return Ok(());
    };
    let mut cut = 0;
    for i in there {
        if v[i] > high {
            v[i] = high;
            cut += 1;
        }
        if v[i] < low {
            v[i] = low;
            cut += 1;
        }
    }
    if cut > 0 {
        let [a, b] = [low, high].map(|v| text("%2.2f", v.into()));
        p.put_err(format!("{cut} vertices thresholded to be in [{a} {b}]\n").as_bytes());
    }
    Ok(())
}
