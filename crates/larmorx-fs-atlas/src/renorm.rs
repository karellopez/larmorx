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
use crate::reg::P3;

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

/// The morph's inverse (§4.10): each input voxel's prior point (x outermost index into the prior
/// grid), [`NONE`] where it falls outside the prior grid before the clamp.
pub fn inverse_prior_points(pos: &[P3], dims: [usize; 3], img: [usize; 3]) -> Vec<u32> {
    let [_, ny, nz] = dims;
    inverse_volumes(pos, dims, img)
        .par_iter()
        .with_min_len(4096)
        .map(|v| {
            let p = [0, 1, 2].map(|a| nint(v[a] as f64));
            if (0..3).any(|a| p[a] < 0 || p[a] >= dims[a] as i64) {
                NONE
            } else {
                ((p[0] as usize * ny + p[1] as usize) * nz + p[2] as usize) as u32
            }
        })
        .collect()
}

/// The morph's inverse (§4.10): the three index volumes on the input's grid (x fastest), each
/// voxel the prior-grid coordinates `(i, j, k)` of the node splatted there, the others filled
/// outward from the control voxels.
pub fn inverse_volumes(pos: &[P3], dims: [usize; 3], img: [usize; 3]) -> Vec<[f32; 3]> {
    let [w, h, d] = img;
    let nv = w * h * d;
    // splat each node's indices and a weight of 1 trilinearly around its position (clamped)
    let mut acc = vec![[0.0f32; 4]; nv];
    let [nx, ny, nz] = dims;
    for i in 0..nx {
        for j in 0..ny {
            for k in 0..nz {
                let p = pos[(i * ny + j) * nz + k];
                let c = [0, 1, 2].map(|a| p[a].clamp(0.0, (img[a] - 1) as f64));
                let m = c.map(|v| v.floor() as usize);
                let q = [0, 1, 2].map(|a| (m[a] + 1).min(img[a] - 1));
                let fr = [0, 1, 2].map(|a| c[a] - m[a] as f64);
                for corner in 0..8 {
                    let sel = [corner & 4 != 0, corner & 2 != 0, corner & 1 != 0];
                    let mut wgt = 1.0;
                    let mut v = [0usize; 3];
                    for a in 0..3 {
                        if sel[a] {
                            wgt *= fr[a];
                            v[a] = q[a];
                        } else {
                            wgt *= 1.0 - fr[a];
                            v[a] = m[a];
                        }
                    }
                    if wgt == 0.0 {
                        continue;
                    }
                    let o = v[0] + w * (v[1] + h * v[2]);
                    let wf = wgt as f32;
                    acc[o][0] += wf * i as f32;
                    acc[o][1] += wf * j as f32;
                    acc[o][2] += wf * k as f32;
                    acc[o][3] += wf;
                }
            }
        }
    }
    // the controls; the other voxels filled outward from them, layer by layer (each voxel the
    // mean of its filled 6-neighbours: FREE within the band, spec §4.10)
    let mut val = vec![[0.0f32; 3]; nv];
    let mut filled = vec![false; nv];
    let mut front = Vec::new();
    for o in 0..nv {
        let a = acc[o];
        if a[3] > 0.0 {
            val[o] = [a[0] / a[3], a[1] / a[3], a[2] / a[3]];
            if a[3] >= 0.1 {
                filled[o] = true;
                front.push(o);
            }
        }
    }
    let nb = |o: usize| -> [Option<usize>; 6] {
        let (x, y, z) = (o % w, (o / w) % h, o / (w * h));
        [
            (x > 0).then(|| o - 1),
            (x + 1 < w).then(|| o + 1),
            (y > 0).then(|| o - w),
            (y + 1 < h).then(|| o + w),
            (z > 0).then(|| o - w * h),
            (z + 1 < d).then(|| o + w * h),
        ]
    };
    let mut queued = filled.clone();
    while !front.is_empty() {
        let mut next = Vec::new();
        for &o in &front {
            for q in nb(o).into_iter().flatten() {
                if !queued[q] {
                    queued[q] = true;
                    next.push(q);
                }
            }
        }
        next.sort_unstable();
        let newv: Vec<[f32; 3]> = next
            .iter()
            .map(|&o| {
                let mut s = [0.0f32; 3];
                let mut c = 0.0f32;
                for q in nb(o).into_iter().flatten() {
                    if filled[q] {
                        for a in 0..3 {
                            s[a] += val[q][a];
                        }
                        c += 1.0;
                    }
                }
                [s[0] / c, s[1] / c, s[2] / c]
            })
            .collect();
        for (&o, v) in next.iter().zip(newv) {
            val[o] = v;
            filled[o] = true;
        }
        front = next;
    }
    val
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
                        ((new - old).abs() / old.abs()) as f64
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
const ALIGN: [i32; 27] = [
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

/// The renormalisation by structure alignment (§4.9 steps 1 to 12) for a one-frame byte input,
/// `inv` each input voxel's prior point (x fastest; [`NONE`]: no structure): the affine's map
/// ([`affine_prior_points`]) in recon-all's call, a morph's inverse ([`inverse_prior_points`])
/// with `-L`. Returns the exit status of a failure (the intensity file not made).
pub fn renormalize(
    p: &mut Process,
    atlas: &mut Atlas,
    input: &Image,
    inv: &[u32],
    (base, place): (&[u8], &Place),
    byte_input: bool,
) -> Result<(), i32> {
    let t0 = Instant::now();
    line(
        p,
        "Starting GCAmapRenormalizeWithAlignment() without scales",
    );
    line(p, "renormalizing by structure alignment....");
    let [w, h, d] = input.dims;
    let nv = w * h * d;
    let data = &input.data;
    // border voxels (step 1)
    let border: Vec<bool> = (0..nv)
        .into_par_iter()
        .with_min_len(4096)
        .map(|o| {
            let (x, y, z) = (o % w, (o / w) % h, o / (w * h));
            let v = data[o];
            let n = [
                data[x.saturating_sub(1) + w * (y + h * z)],
                data[(x + 1).min(w - 1) + w * (y + h * z)],
                data[x + w * (y.saturating_sub(1) + h * z)],
                data[x + w * ((y + 1).min(h - 1) + h * z)],
                data[x + w * (y + h * z.saturating_sub(1))],
                data[x + w * (y + h * (z + 1).min(d - 1))],
            ];
            n.iter().any(|&q| (q - v).abs() >= 15.0)
        })
        .collect();
    let maxlab = crate::model::max_prior_labels(atlas);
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
        peak: vec![0.0; nlabels],
        computed: vec![false; nlabels],
    };
    line(p, "renormalizing input #0");
    // the MR histogram's bins (step 2)
    let vmin = data.iter().copied().fold(f32::INFINITY, f32::min) as f64;
    let vmax = data.iter().copied().fold(f32::NEG_INFINITY, f32::max) as f64;
    // the bin size held in single precision (step 2)
    let mut b = ((vmax - vmin) / 255.0) as f32 as f64;
    if byte_input && b < 1.0 {
        b = 1.0;
    }
    let bin_of = |v: f64| -> usize { nint((v - vmin) / b).clamp(0, 255) as usize };
    // each voxel's structure label: its prior point's most probable label (§4.10)
    let [_, py, pz] = atlas.prior_dims;
    let node_of = |pp: usize| -> usize {
        let (x, y, z) = (pp / (py * pz), (pp / pz) % py, pp % pz);
        atlas.node_index(
            atlas.node_of_prior(x, 0),
            atlas.node_of_prior(y, 1),
            atlas.node_of_prior(z, 2),
        )
    };
    let stored = |m: f32| -> f64 {
        if byte_input {
            (m as f64).round().clamp(0.0, 255.0)
        } else {
            m as f64
        }
    };
    let atlas_histo = |atlas: &Atlas, l: u16| -> Histo {
        let mut hst = Histo {
            counts: vec![0.0; 256],
            pos: (0..256).map(|i| i as f64).collect(),
        };
        let [nx, ny, nz] = atlas.node_dims;
        for x in 0..nx {
            for y in 0..ny {
                for z in 0..nz {
                    let n = atlas.node_index(x, y, z);
                    let pp = atlas.prior_index(
                        atlas.prior_of_node(x, 0),
                        atlas.prior_of_node(y, 1),
                        atlas.prior_of_node(z, 2),
                    );
                    for c in atlas.class_start[n] as usize..atlas.class_start[n + 1] as usize {
                        if atlas.class_label[c] != l {
                            continue;
                        }
                        let pr = atlas.prior_weight(pp, l);
                        if pr != 0.0 {
                            let bin = nint(atlas.class_mean[c * atlas.ninputs] as f64).clamp(0, 255)
                                as usize;
                            hst.counts[bin] += pr;
                        }
                    }
                }
            }
        }
        hst
    };
    for &l in ALIGN.iter() {
        let lu = l as u16;
        // 3.1: the structure, eroded
        let member: Vec<bool> = (0..nv)
            .into_par_iter()
            .with_min_len(4096)
            .map(|o| {
                let pp = inv[o];
                if pp == NONE || maxlab[pp as usize] != lu {
                    return false;
                }
                let n = node_of(pp as usize);
                (atlas.class_start[n] as usize..atlas.class_start[n + 1] as usize).any(|c| {
                    atlas.class_label[c] == lu && stored(atlas.class_mean[c * atlas.ninputs]) >= 1.0
                })
            })
            .collect();
        let times = if l == 2 || l == 41 { 2 } else { 1 };
        let mut s = member;
        for _ in 0..times {
            s = erode(&s, input.dims);
        }
        // 3.2: the MR histogram
        let mut mr = Histo {
            counts: vec![0.0; 256],
            pos: (0..256).map(|i| (i + 1) as f64 * b).collect(),
        };
        let mut n = 0usize;
        for o in 0..nv {
            if s[o] && data[o] != 0.0 && !border[o] {
                mr.counts[bin_of(data[o] as f64)] += 1.0;
                n += 1;
            }
        }
        if let Some(ls) = crate::diag::switch("LARMORX_CAREG_RENORM_DUMP") {
            // a diagnostic (relay 36): the structure's size and its MR histogram's counts
            let ls = ls.to_string_lossy().into_owned();
            if ls.split(',').any(|x| x == l.to_string()) {
                let size = s.iter().filter(|&&v| v).count();
                let nz: Vec<String> = (0..256)
                    .filter(|&i| mr.counts[i] > 0.0)
                    .map(|i| format!("{}:{}", i, mr.counts[i]))
                    .collect();
                eprintln!(
                    "renorm dump {l} eroded {size} n {n} counts {}",
                    nz.join(" ")
                );
            }
        }
        // 3.3: the atlas histogram
        let mut at = atlas_histo(atlas, lu);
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
        if m.is_none() || share < 0.01 {
            line(
                p,
                format!(
                    "uniform distribution in MR -rejecting arbitrary fit (label #{l}), peak_threshold=0.010000, h_mri->counts[{}]={}",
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
        // 3.7: the fit (`specs/freesurfer-maths.md` §5.6's linear fit): the best starts at the
        // correlation of scale 1, offset 0; a strictly larger value wins; the grid accumulated in
        // double from 0.025 by 0.01 while at most 4 (each sum rounded: the exact values decide
        // which bin `nint(i a)` takes at a half); the winner stored in single precision
        let corr = |a: f64| -> f64 {
            let mut v = 0.0f64;
            for i in 0..256 {
                let j = nint(i as f64 * a);
                if (0..256).contains(&j) {
                    v += at.counts[i] as f64 * mr.counts[j as usize] as f64;
                }
            }
            for i in 0..256 {
                let j = nint(i as f64 / a);
                if (0..256).contains(&j) {
                    v += mr.counts[i] as f64 * at.counts[j as usize] as f64;
                }
            }
            v
        };
        let mut best_a = 1.0f64;
        let mut best_v = corr(1.0);
        let mut a = 0.025f64;
        while a <= 4.0 {
            let v = corr(a);
            if crate::diag::switch("LARMORX_CAREG_FITDUMP").is_some() && (0.5..1.7).contains(&a) {
                eprintln!("fitdump {l} a {a:.3} v {v:.6}");
            }
            if v > best_v {
                best_v = v;
                best_a = a;
            }
            a += 0.01;
        }
        let best_a = f64::from(best_a as f32);
        let name = label_name(l);
        let val = sc.peak[l as usize] * best_a;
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
        sc.peak[l as usize] *= a;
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
        if !sc.computed[l as usize] {
            sc.scale[l as usize] = 1.0;
        }
    }
    // step 5: the labels not computed
    let present: Vec<bool> = {
        let mut v = vec![false; nlabels];
        for &l in &atlas.class_label {
            v[l as usize] = true;
        }
        v
    };
    for l in 0..nlabels {
        if sc.computed[l] || !present[l] {
            continue;
        }
        sc.scale[l] = 1.0;
        sc.offset[l] = 0.0;
        let mut at = atlas_histo(atlas, l as u16);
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
            sc.peak[l] = sc.peak[l] * sc.scale[l] + sc.offset[l];
        }
    }
    // step 9: too bright
    for l in [12usize, 13, 51, 52] {
        let k = if l == 13 || l == 52 { 0.97 } else { 0.9 };
        let pl = sc.peak[l];
        if pl >= k * sc.peak[2] || pl >= k * sc.peak[41] {
            let new = k * (sc.peak[2] + sc.peak[41]) / 2.0;
            line(
                p,
                format!(
                    "{} too bright - rescaling by {} (from {}) to {} (was {})",
                    label_name(l as i32),
                    f("%2.3f", new / pl),
                    f("%2.3f", sc.scale[l]),
                    f("%2.1f", new),
                    f("%2.1f", pl)
                ),
            );
            sc.scale[l] *= new / pl;
            sc.peak[l] = new;
        }
    }
    // step 10: the label intensities
    let mut name = base.to_vec();
    name.extend_from_slice(b".label_intensities.txt");
    let mut m = b"saving intensity scales to ".to_vec();
    m.extend_from_slice(&name);
    line(p, m);
    let mut text = String::new();
    for l in 0..nlabels {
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
    if std::fs::write(place.path(&name), text).is_err() {
        let mut t = b"mri_ca_register: could not open intensity tracking file ".to_vec();
        t.extend_from_slice(&name);
        p.errno = 0;
        p.error_printf(larmorx_fs_core::process::codes::NO_FILE, &t);
        return Err(255);
    }
    // step 11: the class means, the order kept
    apply_scales(atlas, &sc);
    line(
        p,
        format!(
            "GCAmapRenormalizeWithAlignment() took {} min",
            f("%g", t0.elapsed().as_secs_f64() / 60.0)
        ),
    );
    Ok(())
}

/// 3 x 3 x 3 erosion (edges clamped).
fn erode(s: &[bool], dims: [usize; 3]) -> Vec<bool> {
    let [w, h, d] = dims;
    (0..s.len())
        .into_par_iter()
        .with_min_len(4096)
        .map(|o| {
            if !s[o] {
                return false;
            }
            let (x, y, z) = (o % w, (o / w) % h, o / (w * h));
            for dz in -1i64..=1 {
                let zz = (z as i64 + dz).clamp(0, d as i64 - 1) as usize;
                for dy in -1i64..=1 {
                    let yy = (y as i64 + dy).clamp(0, h as i64 - 1) as usize;
                    for dx in -1i64..=1 {
                        let xx = (x as i64 + dx).clamp(0, w as i64 - 1) as usize;
                        if !s[xx + w * (yy + h * zz)] {
                            return false;
                        }
                    }
                }
            }
            true
        })
        .collect()
}

/// Step 11: each class's mean `max(0, mu s + o)`, then the order of the means kept per node.
pub(crate) fn apply_scales(atlas: &mut Atlas, sc: &Scales) {
    let n = atlas.ninputs;
    let nn = atlas.nodes();
    let [nx, ny, nz] = atlas.node_dims;
    let mut new_means = atlas.class_mean.clone();
    let eps = f32::EPSILON as f64;
    for node in 0..nn {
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
            let pi = atlas.prior_weight(pp, atlas.class_label[cls[i]]) as f64;
            let pj = atlas.prior_weight(pp, atlas.class_label[cls[j]]) as f64;
            if pi < eps && pj < eps {
                break 'fix;
            }
            let lam = pi / (pi + pj);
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
            corrections += 1;
        }
        for (k, &c) in cls.iter().enumerate() {
            if sc.scale[lab(c)].abs() >= eps {
                new_means[c * n] = new[k] as f32;
            }
        }
    }
    atlas.class_mean = new_means;
}
