// SPDX-License-Identifier: Apache-2.0
//! `-renormalize_iter`, `-cross-sequence` and `-cross-sequence-new` (`specs/mri_ca_label.md` §5.17): the
//! atlas's intensities scaled by the image's histograms, label by label or by tissue.

use larmorx_core::defects::{FS_1352, FS_1353};
use larmorx_fs_core::maths::histo::Histogram;
use larmorx_fs_core::maths::{Output, Returned};
use larmorx_fs_core::{Process, Stop};
use rayon::prelude::*;

use super::field::Field;
use super::map::nint;
use crate::em::affine::single;
use crate::em::change::mode;
use crate::em::cli::{Rows, f};
use crate::em::program::{End, line};
use crate::gca::Atlas;
use crate::names::label_name;
use crate::reg::P3;
use crate::renorm::{Bins, NONE, Scales};

/// How the scales are found (`-cross-sequence-new`: by tissue).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum By {
    Label,
    Tissue,
}

/// Where a prior point lies in the image.
pub enum Forth {
    /// The nodes of a morph, one a prior point.
    Nodes(Vec<P3>),
    /// The atlas's voxels to the image's.
    Linear(Rows),
}

impl Forth {
    /// The voxel of prior point `p`, when it lies inside the image.
    fn voxel(&self, a: &Atlas, p: usize, dims: [usize; 3]) -> Option<usize> {
        let q = match self {
            Forth::Nodes(at) => *at.get(p)?,
            Forth::Linear(l) => {
                let [_, ny, nz] = a.prior_dims;
                let at = [p / (ny * nz), p / nz % ny, p % nz];
                single::place(l, at.map(|v| v as f32 * a.prior_spacing)).map(f64::from)
            }
        };
        if (0..3).any(|k| !(q[k] >= 0.0 && q[k] <= (dims[k] - 1) as f64)) {
            return None;
        }
        let v = q.map(|v| (v + 0.5) as usize);
        Some((v[2] * dims[1] + v[1]) * dims[0] + v[0])
    }
}

const CSF: [u16; 10] = [4, 43, 24, 122, 14, 15, 72, 215, 505, 555];
const GRAY: [u16; 4] = [3, 42, 11, 50];
const WHITE: [u16; 2] = [2, 41];

/// The scale of one histogram's label or tissue: from its highest smoothed bin; how many voxels it counts.
struct Peaks {
    smoothed: Histogram,
    highest: f32,
    scale: f32,
}

/// The holes filled, the counts smoothed, and the line about them (`name`: the label's or the tissue's).
fn peaks(
    p: &mut Process,
    mut h: Histogram,
    name: &str,
    most: i32,
    n: usize,
) -> Result<Peaks, Stop> {
    p.histo_fill_holes(&mut h);
    let smoothed = match p.histo_smooth(&mut h, Output::New, 1.0)? {
        Returned::New(s) => s,
        _ => h.clone(),
    };
    let mut top = |h: &Histogram| {
        let b = p.histo_find_highest_peak_in_region(h, 0, h.nbins);
        h.bin(b.max(0))
    };
    let (highest, smooth) = (top(&h), top(&smoothed));
    let scale = smooth / most as f32;
    line(
        p,
        format!(
            "{name}: peak at {}, smooth at {} ({n} voxels), scaling by {}",
            f("%2.2f", f64::from(highest)),
            f("%2.2f", f64::from(smooth)),
            f("%2.2f", f64::from(scale))
        ),
    );
    Ok(Peaks {
        smoothed,
        highest,
        scale,
    })
}

fn histogram(bins: &Bins) -> Histogram {
    let mut h = Histogram::new(256);
    h.bin_size = bins.size as f32;
    for (b, v) in h.bins.iter_mut().enumerate() {
        *v = (b + 1) as f32 * h.bin_size;
    }
    h
}

/// The labels of the atlas's classes, in increasing order.
fn labels_of(atlas: &Atlas) -> Vec<u16> {
    let mut known = vec![false; usize::from(u16::MAX) + 1];
    for &l in &atlas.class_label {
        known[usize::from(l)] = true;
    }
    (0..=u16::MAX).filter(|&l| known[usize::from(l)]).collect()
}

/// The scales of the atlas's labels, each by the values of `image` where the atlas is sure of it
/// (`priors`: [`crate::renorm::class_priors`]).
pub(crate) fn by_label(
    p: &mut Process,
    atlas: &Atlas,
    (input, image, dims): (usize, &[f32], [usize; 3]),
    bins: &Bins,
    forth: &Forth,
    priors: &[f32],
) -> Result<Scales, End> {
    let labels = labels_of(atlas);
    let own = atlas.variance_of(input);
    let mut sc = Scales::ones(usize::from(*labels.last().unwrap_or(&0)).max(255) + 1);
    // the prior points' voxels, and each label's points with a prior of a half or more
    let sure: Vec<(u16, f32, f32)> = (0..atlas.priors())
        .into_par_iter()
        .with_min_len(4096)
        .flat_map_iter(|q| {
            // (two labels of a half each: both)
            let of = atlas.prior_start[q] as usize..atlas.prior_start[q + 1] as usize;
            let sure = of.filter(|&e| atlas.prior_value[e] >= 0.5);
            let mut sure = sure.peekable();
            let at = sure.peek().and_then(|_| forth.voxel(atlas, q, dims));
            let v = at.map_or(0.0, |o| image[o]);
            sure.filter(move |_| v != 0.0)
                .map(move |e| (atlas.prior_label[e], atlas.prior_value[e], v))
        })
        .collect();
    let mut ended = false;
    for &l in &labels {
        if matches!(l, 0 | 190 | 191 | 255 | 5 | 44) {
            continue;
        }
        let name = format!("{} ({l})", label_name(i32::from(l)));
        let most = mode(p, atlas, &|v| v == l);
        let (mut spread, mut weight) = (0.0f64, 0.0f64);
        for (c, _) in atlas.class_label.iter().enumerate().filter(|v| *v.1 == l) {
            spread += f64::from(priors[c]) * f64::from(atlas.class_cov[c * atlas.ncov() + own]);
            weight += f64::from(priors[c]);
        }
        line(
            p,
            format!(
                "{name}: mode = {} +- {}",
                f("%2.2f", f64::from(most)),
                f("%2.1f", 4.0 * (spread / weight).sqrt())
            ),
        );
        if most == 0 {
            continue;
        }
        let mut h = histogram(bins);
        let mut n = 0;
        for &(_, prior, v) in sure.iter().filter(|v| v.0 == l) {
            h.counts[bins.of(v)] += prior;
            n += 1;
        }
        if n <= 50 {
            continue;
        }
        let Peaks {
            smoothed: h,
            highest,
            scale,
        } = peaks(p, h, &name, most, n)?;
        sc.scale[usize::from(l)] = f64::from(scale);
        let start = nint(((f64::from(most) - bins.least) / bins.size) as f32);
        let at = p.histo_find_current_peak(&h, start, 11, 0.2);
        if at < 0 {
            continue;
        }
        if n < 200 && h.count(at) < 5.0 {
            let around = [
                p.histo_find_previous_peak(&h, at, 5),
                p.histo_find_next_peak(&h, at, 5),
            ];
            let other = around
                .into_iter()
                .find(|&b| b >= 0 && f64::from(h.count(b)) > 0.9 * f64::from(h.count(at)));
            if let Some(b) = other {
                line(
                    p,
                    format!(
                        "!!!!!!!!!additional peak detected at {} (was {}) - unreliable estimate...",
                        f("%2.1f", f64::from(h.bin(b))),
                        f("%2.1f", f64::from(h.bin(at)))
                    ),
                );
                sc.scale[usize::from(l)] = 1.0;
                continue;
            }
        }
        let mut scale = h.bin(at) / most as f32;
        if !(0.5..=1.5).contains(&scale) && !matches!(l, 4 | 43 | 5 | 44) {
            let text = format!(
                "!!!!!!! rejecting excessive scaling {}",
                f("%2.2f", f64::from(scale))
            );
            line(p, text);
            scale = 1.0;
        }
        line(
            p,
            format!(
                "{name}: AFTER PRIOR: peak at {}, smooth at {} ({n} voxels), scaling by {}",
                f("%2.2f", f64::from(highest)),
                f("%2.2f", f64::from(h.bin(at))),
                f("%2.2f", f64::from(scale))
            ),
        );
        sc.scale[usize::from(l)] = f64::from(scale);
        if l > 100 && !ended {
            // (FreeSurfer's loop ends here: the scales of the labels after it are memory, 1 here)
            ended = true;
            if labels.last().is_some_and(|&last| last > l) {
                p.note(
                    &FS_1353,
                    if p.mode().reproduce() {
                        "a label the loop over the labels never reached: scaled by 1"
                    } else {
                        "the labels after the first above 100 have their own scales"
                    },
                );
            }
            if p.mode().reproduce() {
                break;
            }
        }
    }
    if !ended {
        p.note(
            &FS_1352,
            "the labels' scales by the image's histograms: every label of the atlas is looked at",
        );
        if p.mode().reproduce() {
            p.flush();
            return Err(End::Status(139));
        }
    }
    for (l, by) in [(5usize, 4usize), (44, 43)] {
        // (a single-precision number, and so its product: a printed tie shows it)
        let scale = f64::from((0.25 + 0.75 * sc.scale[by]) as f32);
        sc.scale[l] = scale;
        let most = mode(p, atlas, &|v| usize::from(v) == l);
        line(
            p,
            format!(
                "{} ({l}): scaling by {} = {} (based on {} for lateral ventricle)",
                label_name(l as i32),
                f("%2.2f", scale),
                f("%2.1f", f64::from((scale * f64::from(most)) as f32)),
                f("%2.2f", sc.scale[by])
            ),
        );
    }
    Ok(sc)
}

/// The scales of the atlas's labels, each by its tissue's in the image `values` of those `field` lies on.
pub(crate) fn by_tissue(
    p: &mut Process,
    field: &Field<'_>,
    values: &[f32],
    bins: &Bins,
) -> Result<Scales, End> {
    let atlas = field.atlas;
    let labels = labels_of(atlas);
    let mut sc = Scales::ones(usize::from(*labels.last().unwrap_or(&0)).max(255) + 1);
    let tissue = |l: u16| {
        [&CSF[..], &GRAY[..], &WHITE[..]]
            .iter()
            .position(|t| t.contains(&l))
    };
    // each voxel's tissue by its likeliest class, where the atlas is sure of it
    let found: Vec<(u8, f32, f32)> = (0..field.point.len())
        .into_par_iter()
        .with_min_len(4096)
        .filter_map(|o| {
            let (v, point) = (values[o], field.point[o]);
            if v == 0.0 || point == NONE {
                return None;
            }
            let n = field.table.node[point as usize] as usize;
            let of = atlas.class_start[n] as usize..atlas.class_start[n + 1] as usize;
            if of.is_empty() || (of.len() == 1 && atlas.class_label[of.start] == 0) {
                return None;
            }
            let mut best = (-1.0f64, 0u16, 0.0f32);
            for c in of {
                let l = atlas.class_label[c];
                let prior = atlas.prior_weight(point as usize, l);
                let likely = field.density(c, o) * f64::from(prior);
                if likely > best.0 {
                    best = (likely, l, prior);
                }
            }
            let k = tissue(best.1).filter(|_| best.2 >= 0.5)?;
            Some((k as u8, best.2, v))
        })
        .collect();
    let mut scales = [1.0f32; 3];
    let sets = [&CSF[..], &GRAY[..], &WHITE[..]];
    for (k, name) in ["CSF", "GM", "WM"].into_iter().enumerate() {
        let name = format!("{name} ({k})");
        let most = mode(p, atlas, &|l| sets[k].contains(&l));
        line(p, format!("{name}: mode = {}", f("%2.2f", f64::from(most))));
        let mut h = histogram(bins);
        let mut n = 0;
        for &(_, prior, v) in found.iter().filter(|v| usize::from(v.0) == k) {
            h.counts[bins.of(v)] += prior;
            n += 1;
        }
        if n > 50 {
            scales[k] = peaks(p, h, &name, most, n)?.scale;
        }
    }
    let [csf, gray, white] = scales;
    // (in double precision, kept in single: the means' last bits show it)
    let between = |a: f64| (a * f64::from(gray) + (1.0 - a) * f64::from(white)) as f32;
    for &l in &labels {
        let most = mode(p, atlas, &|v| v == l);
        if most <= 0 {
            continue;
        }
        let scale = match l {
            1 | 6 | 40 | 45 | 17 | 53 | 18 | 54 | 26 | 58 | 8 | 47 => gray,
            5 | 44 => csf,
            7 | 46 | 16 => white,
            28 | 60 => between(0.2),
            10 | 49 | 13 | 52 => between(0.6),
            12 | 51 => between(0.8),
            _ => tissue(l).map_or(1.0, |k| scales[k]),
        };
        sc.scale[usize::from(l)] = f64::from(scale);
        line(
            p,
            format!(
                "{} ({l}): scaling by {} = {} (was {})",
                label_name(i32::from(l)),
                f("%2.2f", f64::from(scale)),
                // (a single-precision product: 0.85 x 25 is told as 21.2)
                f("%2.1f", f64::from(scale * most as f32)),
                f("%2.1f", f64::from(most))
            ),
        );
    }
    Ok(sc)
}
