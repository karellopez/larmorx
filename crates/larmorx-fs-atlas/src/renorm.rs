// SPDX-License-Identifier: Apache-2.0
//! The morph's inverse (spec §4.10) and the renormalisation by structure alignment (§4.9,
//! `-align-after`): the atlas's class means fitted to the input's intensities structure by
//! structure, written as the label intensities (§3.6).

use std::time::Instant;

use larmorx_fs_core::Process;
use larmorx_fs_core::clib::printf::sprintf_f64;
use rayon::prelude::*;

use crate::gca::Atlas;
use crate::image::Image;
use crate::mgh::Place;
use crate::names::label_name;

fn f(fmt: &str, v: f64) -> String {
    String::from_utf8_lossy(&sprintf_f64(fmt.as_bytes(), v)).into_owned()
}

fn line(p: &mut Process, text: impl AsRef<[u8]>) {
    p.put_out(text.as_ref());
    p.put_out(b"\n");
}

/// C's `nint`: rounded half away from zero.
/// FreeSurfer's rounding (`specs/freesurfer-core.md` §11): `x + 0.5` (`x - 0.5` below 0) in
/// double, truncated toward zero.
fn nint(v: f64) -> i64 {
    if v >= 0.0 {
        (v + 0.5) as i64
    } else {
        (v - 0.5) as i64
    }
}

/// "No prior point" in the inverse map.
pub const NONE: u32 = u32::MAX;

/// The affine's map (§4.9 "The map", FS-1482): each input voxel `v` (x fastest) goes to the atlas
/// voxel `L v` and to the prior point `nint((L v - c) / s_p + c_p)` per axis (`c` the atlas
/// volume's centre voxel, `c_p` the prior grid's: `nint(L v / s_p)` with recon-all's atlas),
/// [`NONE`] where that point lies outside the prior grid.
pub fn affine_prior_points(atlas: &Atlas, l: &[[f64; 4]; 4], img: [usize; 3]) -> Vec<u32> {
    let [w, h, d] = img;
    let dims = atlas.prior_dims;
    let [_, ny, nz] = dims;
    let g = &atlas.geometry;
    let half = [g.width, g.height, g.depth].map(|v| v as f64 / 2.0);
    let phalf = dims.map(|v| v as f64 / 2.0);
    let sp = f64::from(atlas.prior_spacing);
    (0..w * h * d)
        .into_par_iter()
        .with_min_len(4096)
        .map(|o| {
            let v = [(o % w) as f64, ((o / w) % h) as f64, (o / (w * h)) as f64];
            let mut q = [0i64; 3];
            for (r, qr) in q.iter_mut().enumerate() {
                let a = l[r][0] * v[0] + l[r][1] * v[1] + l[r][2] * v[2] + l[r][3];
                *qr = nint((a - half[r]) / sp + phalf[r]);
            }
            if (0..3).any(|a| q[a] < 0 || q[a] >= dims[a] as i64) {
                NONE
            } else {
                ((q[0] as usize * ny + q[1] as usize) * nz + q[2] as usize) as u32
            }
        })
        .collect()
}

/// A 256-bin histogram: counts and bin positions.
#[derive(Clone)]
struct Histo {
    counts: Vec<f32>,
    pos: Vec<f64>,
}

impl Histo {
    /// The first bin of the largest count above 0.
    fn peak(&self) -> Option<usize> {
        let mut best: Option<usize> = None;
        for (i, &c) in self.counts.iter().enumerate() {
            if c > 0.0 && best.is_none_or(|b| c > self.counts[b]) {
                best = Some(i);
            }
        }
        best
    }

    /// Normalised to a density (`specs/freesurfer-maths.md` §5.3).
    fn density(&mut self) {
        let t: f32 = self.counts.iter().sum();
        if t > 0.0 {
            let tiny = (1.0 / (10.0f32 * t) as f64) as f32;
            for c in self.counts.iter_mut() {
                *c /= t;
                if (c.abs() as f64) < 1e-15 {
                    *c = tiny;
                }
            }
        }
    }

    /// Holes filled (`specs/freesurfer-maths.md` §5.3).
    fn fill_holes(&mut self) {
        let n = self.counts.len();
        if n < 3 {
            return;
        }
        let filled: Vec<bool> = (0..n)
            .map(|b| b >= 1 && b + 1 < n && self.counts[b] > 0.0)
            .collect();
        let first = filled.iter().position(|&v| v);
        let last = filled.iter().rposition(|&v| v);
        if let (Some(a), Some(b)) = (first, last) {
            for _ in 0..101 {
                let mut change = 0.0f64;
                for i in a + 1..b {
                    if filled[i] {
                        continue;
                    }
                    let old = self.counts[i];
                    let new = (self.counts[i - 1] + self.counts[i + 1]) / 2.0;
                    self.counts[i] = new;
                    let ch = if old == 0.0 {
                        1.0
                    } else {
                        // (in double: whether one more pass is made depends on it)
                        (f64::from(new) - f64::from(old)).abs() / f64::from(old).abs()
                    };
                    change = change.max(ch);
                }
                if change <= 0.01 {
                    break;
                }
            }
        }
        if self.counts[0] == 0.0 {
            self.counts[0] = self.counts[1];
        }
        if self.counts[n - 1] == 0.0 {
            self.counts[n - 1] = self.counts[n - 2];
        }
    }
}

/// The alignment list (§4.9 step 3) and its windows.
pub(crate) const ALIGN: [i32; 27] = [
    4, 43, 52, 13, 53, 17, 41, 2, 3, 42, 50, 11, 8, 47, 7, 46, 18, 54, 10, 49, 12, 51, 16, 60, 28,
    14, 15,
];

fn window(l: i32) -> (f64, f64) {
    match l {
        16 | 28 | 60 => (80.0, 110.0),
        11 | 50 => (50.0, 100.0),
        3 | 42 => (40.0, 95.0),
        13 | 52 => (75.0, 135.0),
        10 | 49 => (75.0, 120.0),
        17 | 53 | 18 | 54 => (50.0, 90.0),
        2 | 41 => (90.0, 130.0),
        12 | 51 => (60.0, 107.0),
        4 | 43 | 14 | 15 => (0.0, 55.0),
        _ => (0.0, 256.0),
    }
}

/// The renormalisation's result: per label its scale, offset, peak and whether it was computed.
pub struct Scales {
    pub scale: Vec<f64>,
    pub offset: Vec<f64>,
    pub peak: Vec<f64>,
    pub computed: Vec<bool>,
}

impl Scales {
    /// No scales at all: 0 for every label, which leaves its classes as they are.
    pub fn none() -> Scales {
        let n = usize::from(u16::MAX) + 1;
        Scales {
            scale: vec![0.0; n],
            offset: vec![0.0; n],
            peak: vec![0.0; n],
            computed: vec![false; n],
        }
    }

    /// The scale 1 for `n` labels.
    pub fn ones(n: usize) -> Scales {
        Scales {
            scale: vec![1.0; n],
            offset: vec![0.0; n],
            peak: vec![0.0; n],
            computed: vec![false; n],
        }
    }

    /// The scales of a few labels (`-lscale`), 1 for every other; a scale of 0 is 1.
    pub fn of_labels(given: &[(i32, f64)]) -> Scales {
        let n = usize::from(u16::MAX) + 1;
        let mut scale = vec![1.0; n];
        for &(l, by) in given {
            if let Some(s) = usize::try_from(l).ok().and_then(|l| scale.get_mut(l)) {
                *s = if by == 0.0 { 1.0 } else { by };
            }
        }
        Scales {
            scale,
            offset: vec![0.0; n],
            peak: vec![0.0; n],
            computed: vec![false; n],
        }
    }
}

/// The image's part of the renormalisation (§4.9 steps 1 to 3.2): the histogram of each aligned
/// structure.
///
/// A voxel belongs to one structure at most, so all of them are found in one pass, and so are their
/// erosions: a voxel stays where the 27 around it are of its own structure.
pub struct Structures {
    /// Per prior point the structure of its voxels (its place in [`ALIGN`] from 1, 0 for none).
    of_point: Vec<u8>,
    bins: Bins,
    /// Per aligned structure the histogram's counts and their sum.
    counts: Vec<(Vec<f32>, usize)>,
}

/// The bins of an image's histograms (§4.9 step 2).
#[derive(Clone, Copy)]
pub(crate) struct Bins {
    pub least: f64,
    /// (held in single precision)
    pub size: f64,
}

impl Bins {
    pub fn new(data: &[f32], stores: Stores) -> Bins {
        let (vmin, vmax) = data
            .par_chunks(4096)
            .map(|c| {
                c.iter()
                    .fold((f32::INFINITY, f32::NEG_INFINITY), |(a, b), &v| {
                        (a.min(v), b.max(v))
                    })
            })
            .reduce(
                || (f32::INFINITY, f32::NEG_INFINITY),
                |a, b| (a.0.min(b.0), a.1.max(b.1)),
            );
        let (least, most) = (f64::from(vmin), f64::from(vmax));
        let mut size = ((most - least) / 255.0) as f32 as f64;
        if stores.whole_bins() && size < 1.0 {
            size = 1.0;
        }
        Bins { least, size }
    }

    pub fn of(&self, v: f32) -> usize {
        nint((f64::from(v) - self.least) / self.size).clamp(0, 255) as usize
    }
}

/// A border voxel (§4.9 step 1): a face neighbour differs by 15 or more.
pub(crate) fn is_border(data: &[f32], [w, h, d]: [usize; 3], o: usize) -> bool {
    let wh = w * h;
    let (x, y, z) = (o % w, (o / w) % h, o / wh);
    let v = data[o];
    [
        if x > 0 { o - 1 } else { o },
        if x + 1 < w { o + 1 } else { o },
        if y > 0 { o - w } else { o },
        if y + 1 < h { o + w } else { o },
        if z > 0 { o - wh } else { o },
        if z + 1 < d { o + wh } else { o },
    ]
    .into_iter()
    .any(|q| (data[q] - v).abs() >= 15.0)
}

/// Where the renormalisation finds each structure's voxels: through a map of the image to the atlas
/// ([`Structures`]), or by moving each one onto the image ([`crate::ca::moved`]).
pub trait Find {
    /// The size of the histograms' bins.
    fn bin(&self) -> f64;
    /// A histogram whose peak holds less of it is no structure's (step 3.5).
    fn least_share(&self) -> f64 {
        0.01
    }
    /// What the histograms of the atlas and of the image share at least (step 3.6).
    fn least_overlap(&self) -> Option<f64> {
        None
    }
    /// The fit of `label` was kept.
    fn fitted(&mut self, _label: i32) {}
    /// The histogram of structure `k` of the alignment list, with how many voxels it counts; `sc`: the
    /// scales of the structures before it. `Err`: the program's status.
    fn counts(&mut self, p: &mut Process, k: usize, sc: &Scales) -> Result<(Vec<f32>, usize), i32>;
}

impl Find for Structures {
    fn bin(&self) -> f64 {
        self.bins.size
    }

    fn counts(&mut self, _: &mut Process, k: usize, _: &Scales) -> Result<(Vec<f32>, usize), i32> {
        Ok(self.counts[k].clone())
    }
}

/// The voxel type of the input, as far as the renormalisation asks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stores {
    Bytes,
    Shorts,
    Integers,
    /// Single-precision numbers.
    Values,
}

impl Stores {
    /// By an MGH file's voxel type.
    pub fn of(kind: i32) -> Stores {
        match kind {
            crate::mgh::kind::UCHAR => Stores::Bytes,
            crate::mgh::kind::INT => Stores::Integers,
            crate::mgh::kind::SHORT => Stores::Shorts,
            _ => Stores::Values,
        }
    }

    /// Whether a histogram's bins are at least 1 wide (§4.9 step 2).
    fn whole_bins(self) -> bool {
        matches!(self, Stores::Bytes | Stores::Shorts)
    }

    /// A class mean as the input's type holds it.
    pub(crate) fn stored(self, m: f32) -> f64 {
        let m = f64::from(m);
        match self {
            Stores::Bytes => m.round().clamp(0.0, 255.0),
            Stores::Shorts => m.round().clamp(-32768.0, 32767.0),
            Stores::Integers => m.round(),
            Stores::Values => m,
        }
    }
}

impl Structures {
    /// No voxel in any structure.
    pub(crate) fn empty(&mut self) {
        for (counts, n) in &mut self.counts {
            counts.fill(0.0);
            *n = 0;
        }
    }

    /// The structures of `input` with the map `inv`; `last` are those of an earlier call for the same
    /// input and map, taken again where the atlas gives every voxel the same structure. `border`: the image that
    /// says which voxels lie at a border, where it is another one (the first of several).
    pub fn new(
        atlas: &Atlas,
        input: &Image,
        inv: &[u32],
        stores: Stores,
        last: Option<Structures>,
        border: Option<&[f32]>,
    ) -> Structures {
        let [w, h, d] = input.dims;
        let wh = w * h;
        let data = &input.data;
        // each prior point's structure: its most probable label, where the node has its class with a
        // mean of 1 or more
        let maxlab = crate::model::max_prior_labels(atlas);
        let [_, py, pz] = atlas.prior_dims;
        let of_point: Vec<u8> = maxlab
            .par_iter()
            .enumerate()
            .with_min_len(4096)
            .map(|(pp, &l)| {
                let Some(k) = ALIGN.iter().position(|&a| a == i32::from(l)) else {
                    return 0;
                };
                let n = atlas.node_index(
                    atlas.node_of_prior(pp / (py * pz), 0),
                    atlas.node_of_prior((pp / pz) % py, 1),
                    atlas.node_of_prior(pp % pz, 2),
                );
                let has =
                    (atlas.class_start[n] as usize..atlas.class_start[n + 1] as usize).any(|c| {
                        atlas.class_label[c] == l
                            && stores.stored(atlas.class_mean[c * atlas.ninputs]) >= 1.0
                    });
                if has { k as u8 + 1 } else { 0 }
            })
            .collect();
        if let Some(last) = last
            && last.of_point == of_point
        {
            return last;
        }
        let mut s = vec![0u8; data.len()];
        s.par_chunks_mut(4096)
            .zip(inv.par_chunks(4096))
            .for_each(|(s, inv)| {
                for (s, &pp) in s.iter_mut().zip(inv) {
                    if pp != NONE {
                        *s = of_point[pp as usize];
                    }
                }
            });
        let once = erode(&s, input.dims);
        // white matter is eroded twice
        let white = |k: u8| k > 0 && matches!(ALIGN[k as usize - 1], 2 | 41);
        s.par_iter_mut()
            .zip(&once)
            .with_min_len(4096)
            .for_each(|(s, &k)| *s = if white(k) { k } else { 0 });
        let twice = erode(&s, input.dims);
        let border = border.unwrap_or(data);
        drop(s);
        let bins = Bins::new(data, stores);
        let whole = (0..d)
            .into_par_iter()
            .map(|z| {
                let mut n = vec![[0u32; 256]; ALIGN.len()];
                for o in z * wh..(z + 1) * wh {
                    let k = if white(once[o]) { twice[o] } else { once[o] };
                    if k != 0 && data[o] != 0.0 && !is_border(border, input.dims, o) {
                        n[k as usize - 1][bins.of(data[o])] += 1;
                    }
                }
                n
            })
            .reduce_with(|mut a, b| {
                for (a, b) in a.iter_mut().flatten().zip(b.iter().flatten()) {
                    *a += b;
                }
                a
            })
            .unwrap_or_else(|| vec![[0u32; 256]; ALIGN.len()]);
        Structures {
            of_point,
            bins,
            counts: whole
                .iter()
                .map(|n| {
                    (
                        n.iter().map(|&n| n as f32).collect(),
                        n.iter().map(|&n| n as usize).sum(),
                    )
                })
                .collect(),
        }
    }
}

/// The prior of every class's label at its node's own prior point ([`Atlas::prior_weight`]).
pub fn class_priors(atlas: &Atlas) -> Vec<f32> {
    let [_, ny, nz] = atlas.node_dims;
    (0..atlas.nodes())
        .into_par_iter()
        .with_min_len(4096)
        .flat_map_iter(|n| {
            let pp = atlas.prior_index(
                atlas.prior_of_node(n / (ny * nz), 0),
                atlas.prior_of_node((n / nz) % ny, 1),
                atlas.prior_of_node(n % nz, 2),
            );
            (atlas.class_start[n] as usize..atlas.class_start[n + 1] as usize)
                .map(move |c| atlas.prior_weight(pp, atlas.class_label[c]))
        })
        .collect()
}

/// The renormalisation by structure alignment (§4.9 steps 1 to 12) for a one-frame input,
/// `inv` each input voxel's prior point (x fastest; [`NONE`]: no structure): the affine's map
/// ([`affine_prior_points`]) in recon-all's call, a morph's inverse ([`crate::ca::map`])
/// with `-L`. Returns the exit status of a failure (the intensity file not made).
pub fn renormalize(
    p: &mut Process,
    atlas: &mut Atlas,
    input: &Image,
    inv: &[u32],
    (base, place): (&[u8], &Place),
    stores: Stores,
) -> Result<(), i32> {
    let t0 = Instant::now();
    line(
        p,
        "Starting GCAmapRenormalizeWithAlignment() without scales",
    );
    let mut structures = Structures::new(atlas, input, inv, stores, None, None);
    let weights = class_priors(atlas);
    align(p, atlas, &mut structures, &weights, (base, place))?;
    line(
        p,
        format!(
            "GCAmapRenormalizeWithAlignment() took {} min",
            f("%g", t0.elapsed().as_secs_f64() / 60.0)
        ),
    );
    Ok(())
}

/// Steps 3 to 11: the structures' histograms fitted to the atlas's, the label intensities written,
/// the class means changed. `weights`: [`class_priors`].
pub fn align(
    p: &mut Process,
    atlas: &mut Atlas,
    structures: &mut dyn Find,
    weights: &[f32],
    (base, place): (&[u8], &Place),
) -> Result<Scales, i32> {
    line(p, "renormalizing by structure alignment....");
    let input = Input::default();
    align_input(p, atlas, structures, weights, (base, place), input)
}

/// One input of several that the renormalisation is at.
#[derive(Default)]
pub struct Input {
    pub number: usize,
    /// The means that make the atlas's histograms, where they are not its own (FS-279).
    pub first: Option<Vec<f32>>,
    /// The labels' peaks as the input before left them: one the atlas has no class of keeps its.
    pub peaks: Option<Vec<f64>>,
}

/// [`align`] for `input`, the only one `atlas` holds, without its first line.
pub fn align_input(
    p: &mut Process,
    atlas: &mut Atlas,
    structures: &mut dyn Find,
    weights: &[f32],
    (base, place): (&[u8], &Place),
    input: Input,
) -> Result<Scales, i32> {
    let nlabels = atlas
        .class_label
        .iter()
        .map(|&l| l as usize)
        .max()
        .unwrap_or(0)
        .max(255)
        + 1;
    let mut sc = Scales {
        scale: vec![1.0; nlabels],
        offset: vec![0.0; nlabels],
        peak: input.peaks.unwrap_or_else(|| vec![0.0; nlabels]),
        computed: vec![false; nlabels],
    };
    line(p, format!("renormalizing input #{}", input.number));
    let b = structures.bin();
    let least_share = structures.least_share();
    // the atlas's histograms (step 3.3), every label's in one walk over the nodes: the sums of
    // single-precision priors, the nodes with z outermost and x innermost (a printed peak shows it)
    let mut histos: Vec<Option<Vec<f32>>> = vec![None; nlabels];
    let [nx, ny, nz] = atlas.node_dims;
    for k in 0..nz {
        for n in (0..ny).flat_map(|j| (0..nx).map(move |i| (i * ny + j) * nz + k)) {
            for c in atlas.class_start[n] as usize..atlas.class_start[n + 1] as usize {
                let mean = input
                    .first
                    .as_ref()
                    .map_or(atlas.class_mean[c * atlas.ninputs], |m| m[c]);
                let bin = nint(f64::from(mean)).clamp(0, 255) as usize;
                let l = usize::from(atlas.class_label[c]);
                histos[l].get_or_insert_with(|| vec![0.0; 256])[bin] += weights[c];
            }
        }
    }
    let atlas_histo = |l: usize| -> Histo {
        Histo {
            counts: histos[l].clone().unwrap_or_else(|| vec![0.0; 256]),
            pos: (0..256).map(|i| i as f64).collect(),
        }
    };
    for (k, &l) in ALIGN.iter().enumerate() {
        // 3.1, 3.2: the structure's histogram
        let (counts, n) = structures.counts(p, k, &sc)?;
        let mut mr = Histo {
            counts,
            // (single-precision numbers: a position of exactly 74 is outside a window from 75)
            pos: (1..=256).map(|i| f64::from(i as f32 * b as f32)).collect(),
        };
        if let Some(ls) = crate::diag::switch("LARMORX_CAREG_RENORM_DUMP") {
            // a diagnostic (relay 36): the structure's MR histogram's counts
            let ls = ls.to_string_lossy().into_owned();
            if ls.split(',').any(|x| x == l.to_string()) {
                let nz: Vec<String> = (0..256)
                    .filter(|&i| mr.counts[i] > 0.0)
                    .map(|i| format!("{}:{}", i, mr.counts[i]))
                    .collect();
                eprintln!("renorm dump {l} n {n} counts {}", nz.join(" "));
            }
        }
        // 3.3: the atlas histogram
        let mut at = atlas_histo(l as usize);
        let Some(g) = at.peak() else {
            continue;
        };
        at.density();
        line(
            p,
            format!(
                "gca peak = {} ({})",
                f("%2.5f", at.counts[g] as f64),
                f("%2.0f", at.pos[g])
            ),
        );
        sc.peak[l as usize] = at.pos[g];
        // 3.4: the window
        let (lo, hi) = window(l);
        for i in 0..256 {
            let ps = mr.pos[i];
            if (ps >= 0.0 && ps <= lo - 1.0) || (ps >= hi + 1.0 && ps <= 255.0) {
                mr.counts[i] = 0.0;
            }
        }
        let m = mr.peak();
        mr.fill_holes();
        mr.density();
        if let Some(m) = m {
            line(
                p,
                format!(
                    "mri peak = {} ({})",
                    f("%2.5f", mr.counts[m] as f64),
                    f("%2.0f", mr.pos[m])
                ),
            );
        }
        // 3.5: rejections
        if matches!(l, 4 | 43 | 14 | 15)
            && let Some(m) = m
            && mr.pos[m] > 55.0
        {
            line(
                p,
                format!(
                    "CSF peak too bright - rejecting (label #{l}), h_mri->bins[{m}]={}",
                    f("%.6f", mr.pos[m])
                ),
            );
            continue;
        }
        let share = m.map_or(0.0, |m| mr.counts[m] as f64);
        if m.is_none() || share < least_share {
            line(
                p,
                format!(
                    "uniform distribution in MR -rejecting arbitrary fit (label #{l}), peak_threshold={}, h_mri->counts[{}]={}",
                    f("%.6f", least_share),
                    m.map_or(-1, |v| v as i64),
                    f("%.6f", share)
                ),
            );
            continue;
        }
        if n <= 50 {
            continue;
        }
        let m = m.unwrap_or(0);
        // 3.6: the overlap
        let overlap: f64 = (0..256)
            .filter(|&i| mr.counts[i] > 0.025)
            .map(|i| at.counts[i] as f64)
            .sum();
        if let Some(least) = structures.least_overlap().filter(|_| !matches!(l, 4 | 43))
            && overlap <= least
        {
            line(
                p,
                format!(
                    "overlap = {}, overlap_threshold = {}",
                    f("%g", overlap),
                    f("%g", least)
                ),
            );
            line(
                p,
                format!(
                    "insufficient overlap {} in histograms - rejecting",
                    f("%2.4f", overlap)
                ),
            );
            continue;
        }
        // 3.7: the fit, the winner stored in single precision
        let best_a = linear_fit(&at.counts, &mr.counts);
        let best_a = f64::from(best_a as f32);
        let name = label_name(l);
        let val = f64::from(sc.peak[l as usize] as f32 * best_a as f32);
        if val < lo || val > hi || mr.pos[m] < lo || mr.pos[m] > hi {
            line(
                p,
                format!(
                    "{name}: unreasonable value ({}/{}), not in range [{}, {}] - rejecting",
                    f("%2.1f", val),
                    f("%2.1f", mr.pos[m]),
                    f("%2.0f", lo),
                    f("%2.0f", hi)
                ),
            );
            continue;
        }
        sc.computed[l as usize] = true;
        line(
            p,
            format!(
                "{name} ({l}): linear fit = {} x + {} ({n} voxels, overlap={})",
                f("%2.2f", best_a),
                f("%2.1f", 0.0),
                f("%2.3f", overlap)
            ),
        );
        let mut a = best_a;
        // a diagnostic outside FreeSurfer's behaviour: `LARMORX_CAREG_FORCE_SCALE=<label>:<scale>[,...]`
        if let Some(v) = crate::diag::switch("LARMORX_CAREG_FORCE_SCALE") {
            for item in v.to_string_lossy().split(',') {
                if let Some((fl, fa)) = item.split_once(':')
                    && fl.parse::<i32>().ok() == Some(l)
                    && let Ok(fa) = fa.parse::<f64>()
                {
                    a = fa;
                }
            }
        }
        if l == 4 || l == 43 {
            a = a.clamp(0.4, 1.5);
        } else if !(0.67..=1.5).contains(&a) {
            sc.computed[l as usize] = false;
        }
        sc.scale[l as usize] = a;
        sc.offset[l as usize] = 0.0;
        // (a peak is a single-precision number: `mri_ca_label`'s printed peaks and its too-bright
        // structures' means show it)
        sc.peak[l as usize] = f64::from(sc.peak[l as usize] as f32 * a as f32);
        line(
            p,
            format!(
                "{name} ({l}): linear fit = {} x + {} ({n} voxels, peak = {}), gca={}",
                f("%2.2f", a),
                f("%2.1f", 0.0),
                f("%2.0f", val),
                f("%2.1f", sc.peak[l as usize])
            ),
        );
        if sc.computed[l as usize] {
            structures.fitted(l);
        } else {
            sc.scale[l as usize] = 1.0;
        }
    }
    // step 5: the labels not computed
    for l in 0..nlabels {
        if sc.computed[l] || histos[l].is_none() {
            continue;
        }
        sc.scale[l] = 1.0;
        sc.offset[l] = 0.0;
        let mut at = atlas_histo(l);
        if let Some(g) = at.peak() {
            at.density();
            line(
                p,
                format!(
                    "gca peak {} = {} ({})",
                    label_name(l as i32),
                    f("%2.5f", at.counts[g] as f64),
                    f("%2.0f", at.pos[g])
                ),
            );
            sc.peak[l] = at.pos[g];
        }
    }
    // step 6
    line(p, "not using caudate to estimate GM means");
    for (a, b2) in [
        (4, 43),
        (2, 41),
        (17, 53),
        (3, 42),
        (11, 50),
        (8, 47),
        (7, 46),
        (18, 54),
        (10, 49),
        (12, 51),
        (13, 52),
        (28, 60),
    ] {
        let (ca, cb) = (sc.computed[a], sc.computed[b2]);
        if ca != cb {
            let (from, to) = if ca { (a, b2) } else { (b2, a) };
            sc.scale[to] = sc.scale[from];
            sc.offset[to] = sc.offset[from];
            sc.peak[to] = sc.peak[from];
            sc.computed[to] = true;
            line(
                p,
                format!(
                    "setting label {} based on {} = {} x + {}: {}",
                    label_name(to as i32),
                    label_name(from as i32),
                    f("%2.2f", sc.scale[to]),
                    f("%2.0f", sc.offset[to]),
                    f("%2.0f", sc.peak[to])
                ),
            );
        }
    }
    // step 7: the class means
    let mean_of = |sc: &Scales, set: &[usize]| -> (f64, f64) {
        let mut s = 0.0f32;
        let mut o = 0.0f32;
        let mut c = 0;
        for &l in set {
            if sc.computed[l] {
                s += sc.scale[l] as f32;
                o += sc.offset[l] as f32;
                c += 1;
            }
        }
        if c == 0 {
            (1.0, 0.0)
        } else {
            ((s / c as f32) as f64, (o / c as f32) as f64)
        }
    };
    let gm = mean_of(&sc, &[17, 53, 18, 54, 3, 42]);
    let wm = mean_of(&sc, &[2, 41]);
    let csf = mean_of(&sc, &[4, 43, 14, 15]);
    line(
        p,
        format!(
            "estimating mean gm scale to be {} x + {}",
            f("%2.2f", gm.0),
            f("%2.1f", gm.1)
        ),
    );
    line(
        p,
        format!(
            "estimating mean wm scale to be {} x + {}",
            f("%2.2f", wm.0),
            f("%2.1f", wm.1)
        ),
    );
    line(
        p,
        format!(
            "estimating mean csf scale to be {} x + {}",
            f("%2.2f", csf.0),
            f("%2.1f", csf.1)
        ),
    );
    // step 8
    let before: Vec<bool> = sc.computed.clone();
    let set = |sc: &mut Scales, l: usize, m: (f64, f64)| {
        sc.scale[l] = m.0;
        sc.offset[l] = m.1;
        sc.computed[l] = true;
    };
    if !sc.computed[3] && sc.computed[2] {
        set(&mut sc, 3, gm);
    }
    if !sc.computed[8] {
        set(&mut sc, 8, gm);
        line(
            p,
            format!(
                "setting left cbm cortex = {} x + {}",
                f("%2.2f", gm.0),
                f("%2.2f", gm.1)
            ),
        );
    }
    if !sc.computed[47] {
        set(&mut sc, 47, gm);
        line(
            p,
            format!(
                "setting right cbm cortex = {} x + {}",
                f("%2.2f", gm.0),
                f("%2.2f", gm.1)
            ),
        );
    }
    if !sc.computed[42] && sc.computed[41] {
        set(&mut sc, 42, gm);
    }
    if sc.computed[11] {
        let m = (sc.scale[11], sc.offset[11]);
        set(&mut sc, 26, m);
    }
    if sc.computed[50] {
        let m = (sc.scale[50], sc.offset[50]);
        set(&mut sc, 58, m);
    }
    if !sc.computed[5] && sc.computed[17] {
        let m = (sc.scale[17], sc.offset[17]);
        set(&mut sc, 5, m);
    }
    if !sc.computed[44] && sc.computed[53] {
        let m = (sc.scale[53], sc.offset[53]);
        set(&mut sc, 44, m);
    }
    set(&mut sc, 24, csf);
    set(&mut sc, 72, csf);
    let csf_set = [1, 4, 5, 14, 15, 24, 40, 43, 44, 72, 75, 76];
    let wm_set = [2, 7, 16, 41, 46, 77, 78, 79, 80, 81, 82, 186, 187];
    let gm_set = [
        3, 8, 9, 10, 11, 12, 13, 17, 18, 26, 42, 47, 48, 49, 50, 51, 52, 53, 54, 58,
    ];
    for (set_l, m) in [(&csf_set[..], csf), (&wm_set[..], wm), (&gm_set[..], gm)] {
        for &l in set_l {
            if !sc.computed[l] {
                set(&mut sc, l, m);
            }
        }
    }
    for l in 0..nlabels {
        if sc.computed[l] && !before[l] {
            // (in single precision: 60 x 1.025 is 61.5 there, which prints 62)
            let (peak, scale) = (sc.peak[l] as f32, sc.scale[l] as f32);
            sc.peak[l] = f64::from(peak * scale + sc.offset[l] as f32);
        }
    }
    // step 9: too bright
    for l in [12usize, 13, 51, 52] {
        let k = if l == 13 || l == 52 { 0.97 } else { 0.9 };
        let pl = sc.peak[l];
        if pl >= k * sc.peak[2] || pl >= k * sc.peak[41] {
            // (the peaks and their sum in single precision, the new peak and the ratio in double, the scale
            // stored in single: the one way of 72 that gives the written atlas's scales on 42 heads)
            let both = sc.peak[2] as f32 + sc.peak[41] as f32;
            let new = k * f64::from(both) / 2.0;
            let by = new / f64::from(pl as f32);
            line(
                p,
                format!(
                    "{} too bright - rescaling by {} (from {}) to {} (was {})",
                    label_name(l as i32),
                    f("%2.3f", by),
                    f("%2.3f", sc.scale[l]),
                    f("%2.1f", new),
                    f("%2.1f", pl)
                ),
            );
            sc.scale[l] = f64::from((sc.scale[l] * by) as f32);
            sc.peak[l] = f64::from(new as f32);
        }
    }
    // step 10: the label intensities
    let name = intensities_name(base);
    let mut m = b"saving intensity scales to ".to_vec();
    m.extend_from_slice(&name);
    line(p, m);
    write_intensities(p, &sc, &name, place)?;
    // step 11: the class means, the order kept
    apply_scales(atlas, &sc);
    Ok(sc)
}

/// The scale of the first histogram that makes it most like the second (`specs/freesurfer-maths.md` §5.6's
/// linear fit, the offset 0): the best starts at the correlation of scale 1; a strictly larger value wins;
/// the grid accumulated in double from 0.025 by 0.01 while at most 4 (each sum rounded: the exact values
/// decide which bin `nint(i a)` takes at a half).
pub(crate) fn linear_fit(first: &[f32], second: &[f32]) -> f64 {
    let n = first.len();
    let corr = |a: f64| -> f64 {
        let mut v = 0.0f64;
        for (i, &c) in first.iter().enumerate() {
            let j = nint(i as f64 * a);
            if (0..n as i64).contains(&j) {
                v += f64::from(c) * f64::from(second[j as usize]);
            }
        }
        for (i, &c) in second.iter().enumerate() {
            let j = nint(i as f64 / a);
            if (0..n as i64).contains(&j) {
                v += f64::from(c) * f64::from(first[j as usize]);
            }
        }
        v
    };
    let mut best = (corr(1.0), 1.0f64);
    let mut a = 0.025f64;
    while a <= 4.0 {
        let v = corr(a);
        if v > best.0 {
            best = (v, a);
        }
        a += 0.01;
    }
    best.1
}

/// A histogram's counts made shares of their sum.
pub(crate) fn densities(counts: &mut Vec<f32>) {
    let mut h = Histo {
        counts: std::mem::take(counts),
        pos: Vec::new(),
    };
    h.density();
    *counts = h.counts;
}

/// The label intensities' file of `<base>` (§3.6).
pub fn intensities_name(base: &[u8]) -> Vec<u8> {
    [base, b".label_intensities.txt"].concat()
}

/// Writes the label intensities (§3.6): `Err` with the exit status where the file cannot be made.
pub fn write_intensities(
    p: &mut Process,
    sc: &Scales,
    name: &[u8],
    place: &Place,
) -> Result<(), i32> {
    let mut text = String::new();
    for l in 0..sc.scale.len() {
        if sc.computed[l] {
            text.push_str(&format!(
                "{l} {} {} {} {}\n",
                label_name(l as i32),
                f("%2.2f", sc.scale[l]),
                f("%2.1f", sc.offset[l]),
                f("%2.0f", sc.peak[l])
            ));
        }
    }
    if std::fs::write(place.path(name), text).is_err() {
        let mut t = p.progname.clone();
        t.extend_from_slice(b": could not open intensity tracking file ");
        t.extend_from_slice(name);
        p.errno = 0;
        p.error_printf(larmorx_fs_core::process::codes::NO_FILE, &t);
        return Err(255);
    }
    Ok(())
}

/// The voxels whose 27 around them (held inside the volume) all have their value; 0 elsewhere. One
/// axis after the other: a run of three equal voxels along x, three equal such runs along y, three
/// along z.
fn erode(s: &[u8], [w, h, d]: [usize; 3]) -> Vec<u8> {
    let wh = w * h;
    let mut flat = vec![0u8; s.len()];
    flat.par_chunks_mut(wh).zip(s.par_chunks(wh)).for_each_init(
        || vec![0u8; wh],
        |runs, (flat, s)| {
            for (r, s) in runs.chunks_exact_mut(w).zip(s.chunks_exact(w)) {
                for x in 0..w {
                    let v = s[x];
                    let same = s[x.saturating_sub(1)] == v && s[(x + 1).min(w - 1)] == v;
                    r[x] = if same { v } else { 0 };
                }
            }
            for y in 0..h {
                let row = |y: usize| &runs[w * y..][..w];
                let (up, own, down) = (row(y.saturating_sub(1)), row(y), row((y + 1).min(h - 1)));
                for (x, f) in flat[w * y..][..w].iter_mut().enumerate() {
                    let v = own[x];
                    *f = if up[x] == v && down[x] == v { v } else { 0 };
                }
            }
        },
    );
    let mut out = vec![0u8; s.len()];
    out.par_chunks_mut(wh).enumerate().for_each(|(z, out)| {
        let slice = |z: usize| &flat[wh * z..][..wh];
        let (before, own, after) = (
            slice(z.saturating_sub(1)),
            slice(z),
            slice((z + 1).min(d - 1)),
        );
        for (o, out) in out.iter_mut().enumerate() {
            let v = own[o];
            *out = if before[o] == v && after[o] == v {
                v
            } else {
                0
            };
        }
    });
    out
}

/// Step 11: each class's mean `max(0, mu s + o)`, then the order of the means kept per node.
pub(crate) fn apply_scales(atlas: &mut Atlas, sc: &Scales) {
    apply_scales_telling(atlas, sc, Order::Priors, None);
}

/// How two classes whose order the scales changed are brought back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Order {
    /// Each moves towards the other by the other's prior.
    Priors,
    /// Both go to their middle, a quarter of their old distance to each side (the scales by tissue).
    Middle,
}

/// [`apply_scales`] with the lines FreeSurfer prints of the node `shown` (`-debug_voxel`).
pub(crate) fn apply_scales_telling(
    atlas: &mut Atlas,
    sc: &Scales,
    how: Order,
    shown: Option<[i32; 3]>,
) -> Vec<String> {
    let mut told = Vec::new();
    let shown = shown.and_then(|v| {
        let at = v.map(|v| usize::try_from(v).ok());
        let [Some(x), Some(y), Some(z)] = at else {
            return None;
        };
        let inside = x < atlas.node_dims[0] && y < atlas.node_dims[1] && z < atlas.node_dims[2];
        inside.then(|| atlas.node_index(x, y, z))
    });
    let n = atlas.ninputs;
    let nn = atlas.nodes();
    let [nx, ny, nz] = atlas.node_dims;
    let mut new_means = atlas.class_mean.clone();
    let eps = f32::EPSILON as f64;
    for node in 0..nn {
        if atlas.class_start[node + 1] - atlas.class_start[node] == 1 {
            // one class: no order to keep
            let c = atlas.class_start[node] as usize;
            let l = atlas.class_label[c] as usize;
            if sc.scale[l].abs() >= eps {
                let (sl, ol) = (sc.scale[l] as f32, sc.offset[l] as f32);
                let m = f64::from(atlas.class_mean[c * n]);
                new_means[c * n] = (m * f64::from(sl) + f64::from(ol)).max(0.0) as f32;
            }
            continue;
        }
        let (x, y, z) = (node / (ny * nz), (node / nz) % ny, node % nz);
        let _ = nx;
        let pp = atlas.prior_index(
            atlas.prior_of_node(x, 0),
            atlas.prior_of_node(y, 1),
            atlas.prior_of_node(z, 2),
        );
        let (a, b) = (
            atlas.class_start[node] as usize,
            atlas.class_start[node + 1] as usize,
        );
        let cls: Vec<usize> = (a..b).collect();
        let lab = |c: usize| atlas.class_label[c] as usize;
        let old: Vec<f64> = cls
            .iter()
            .map(|&c| atlas.class_mean[c * n] as f64)
            .collect();
        // `mu`, the scale and the offset the single-precision values, the product and sum in
        // double (relay 34)
        let mut new: Vec<f64> = cls
            .iter()
            .zip(&old)
            .map(|(&c, &m)| {
                let (sl, ol) = (sc.scale[lab(c)] as f32, sc.offset[lab(c)] as f32);
                (m * f64::from(sl) + f64::from(ol)).max(0.0)
            })
            .collect();
        // the ranks (relay 32, MUST): a stable sort of the means rounded to single precision,
        // from the class order at the first sort and from the previous ranking at each re-sort
        let order = |v: &[f64], from: &[usize]| -> Vec<usize> {
            let mut idx = from.to_vec();
            idx.sort_by(|&i, &j| {
                (v[i] as f32)
                    .partial_cmp(&(v[j] as f32))
                    .unwrap_or(std::cmp::Ordering::Equal)
            });
            idx
        };
        let classes: Vec<usize> = (0..cls.len()).collect();
        let before = order(&old, &classes);
        let mut after = order(&new, &classes);
        let mut corrections = 0;
        'fix: while corrections < 11 {
            if corrections > 0 {
                after = order(&new, &after);
            }
            let Some(r) = (0..cls.len()).find(|&r| lab(cls[before[r]]) != lab(cls[after[r]]))
            else {
                break;
            };
            // `i` the class at that rank after; `j` the class at the lowest rank of the ranking
            // after whose label is the label that held rank `r` before (relay 34, item 219: it
            // decides only when `-LH`/`-RH`/`-NOCEREBELLUM` left several classes of label 0)
            let i = after[r];
            let jl = lab(cls[before[r]]);
            let j = after
                .iter()
                .copied()
                .find(|&k| lab(cls[k]) == jl)
                .unwrap_or(before[r]);
            if how == Order::Middle {
                let k = before[r];
                let (middle, apart) = ((new[i] + new[k]) / 2.0, old[i] - old[k]);
                new[i] = middle + apart / 4.0;
                new[j] = middle - apart / 4.0;
                corrections += 1;
                continue;
            }
            let pi = atlas.prior_weight(pp, atlas.class_label[cls[i]]) as f64;
            let pj = atlas.prior_weight(pp, atlas.class_label[cls[j]]) as f64;
            if pi < eps && pj < eps {
                break 'fix;
            }
            let lam = pi / (pi + pj);
            let ranks = [r, after.iter().position(|&k| k == j).unwrap_or(r)];
            let mut dj = (new[j] - new[i]) * lam;
            let mut di = (new[i] - new[j]) * (1.0 - lam);
            // both below 1: the larger made +-1, a `delta` below FLT_EPSILON counting as 0 and
            // never made +-1 (relay 34, item 217)
            if dj.abs() < 1.0 && di.abs() < 1.0 {
                if dj.abs() > di.abs() && dj.abs() >= eps {
                    dj = dj.signum();
                } else if di.abs() >= eps {
                    di = di.signum();
                }
            }
            if !dj.is_finite() || !di.is_finite() {
                break 'fix;
            }
            // the corrected means kept in double (relay 34); only the ranks compare them in
            // single precision
            new[j] -= dj;
            new[i] -= di;
            // (the ranks' numbers taken for the classes', and one change for both: as FreeSurfer prints
            // them)
            if shown == Some(node) {
                let f = |fmt: &str, v: f64| {
                    let text = larmorx_fs_core::clib::printf::sprintf_f64(fmt.as_bytes(), v);
                    String::from_utf8_lossy(&text).into_owned()
                };
                told.push(format!(
                    "ordering of labels {} and {} changed, modifying means by {} ({}) and {} ({})",
                    crate::names::label_name(lab(cls[i]) as i32),
                    crate::names::label_name(jl as i32),
                    f("%2.0f", new[ranks[0]]),
                    f("%2.1f", di),
                    f("%2.0f", new[ranks[1]]),
                    f("%2.1f", di)
                ));
            }
            corrections += 1;
        }
        for (k, &c) in cls.iter().enumerate() {
            if sc.scale[lab(c)].abs() >= eps {
                if shown == Some(node) {
                    let f = |v: f64| {
                        let text = larmorx_fs_core::clib::printf::sprintf_f64(b"%2.1f", v);
                        String::from_utf8_lossy(&text).into_owned()
                    };
                    told.push(format!(
                        "scaling gc for label {} at ({x}, {y}, {z}) from {} to {}",
                        crate::names::label_name(lab(c) as i32),
                        f(old[k]),
                        f(f64::from(new[k] as f32))
                    ));
                }
                new_means[c * n] = new[k] as f32;
            }
        }
    }
    atlas.class_mean = new_means;
    told
}
