// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The thin white matter of the temporal lobe (`-tl`): `insert_thin_temporal_white_matter`
//! (`mri_ca_label/mri_ca_label.cpp` 3246-4104 of FreeSurfer 8.2.0; queue item 3.6-08, track A's
//! relay 80), with `GCAcomputeLogSampleProbabilityUsingCoords` (`utils/gca.cpp` 4254-4316).

// FreeSurfer's names of the labels in patterns
#![allow(non_upper_case_globals)]

use larmorx_core::defects::{FS_1440, FS_1800};
use larmorx_freesurfer_core::diag::check_finite;
use larmorx_freesurfer_core::log::Fatal;
use larmorx_freesurfer_core::sse;
use larmorx_freesurfer_core::utils::nint;
use larmorx_freesurfer_gca::gca::get_prior;
use larmorx_freesurfer_gca::gcalabel::{Extent, Ggca, Io, Labeler, Labels, NBR_OFFSETS};
use larmorx_freesurfer_gca::gcam::cma_label_to_name;
use larmorx_freesurfer_gca::samples::{GcaSample, gca_compute_sample_log_density};
use larmorx_freesurfer_volume::cma::{
    Left_Cerebral_Cortex, Left_Cerebral_White_Matter, Left_Hippocampus, Left_Inf_Lat_Vent,
    Left_Lateral_Ventricle, Right_Cerebral_Cortex, Right_Cerebral_White_Matter, Right_Hippocampus,
    is_hippo, is_lat_vent, is_unknown, is_wm,
};

/// `DEFAULT_CLAMP`: no log density below minus this.
const DEFAULT_CLAMP: f64 = 6.0;

/// A volume of the inputs' extent, read as `MRIgetVoxVal` reads one: 0 outside.
struct Grid {
    e: Extent,
    v: Vec<u8>,
    /// Whether a voxel outside was written (FreeSurfer writes another voxel, or outside its memory).
    outside: bool,
}

impl Grid {
    fn new(e: Extent) -> Grid {
        Grid {
            e,
            v: vec![0; e.n()],
            outside: false,
        }
    }

    fn inside(&self, x: i32, y: i32, z: i32) -> bool {
        let e = self.e;
        (0..e.w).contains(&x) && (0..e.h).contains(&y) && (0..e.d).contains(&z)
    }

    fn get(&self, x: i32, y: i32, z: i32) -> i32 {
        if self.inside(x, y, z) {
            i32::from(self.v[self.e.at(x, y, z)])
        } else {
            0
        }
    }

    fn set(&mut self, x: i32, y: i32, z: i32, val: u8) {
        if self.inside(x, y, z) {
            let v = self.e.at(x, y, z);
            self.v[v] = val;
        } else {
            self.outside = true;
        }
    }

    /// `MRIneighborsOn(mri, x, y, z, 1) != 0`: whether a face neighbour is set.
    fn touched(&self, x: i32, y: i32, z: i32) -> bool {
        NBR_OFFSETS
            .iter()
            .any(|&(i, j, k)| self.v[self.e.clamped(x + i, y + j, z + k)] != 0)
    }

    /// `mri->yi[y]`.
    fn yi(&self, y: i32) -> i32 {
        y.clamp(0, self.e.h - 1)
    }

    fn zi(&self, z: i32) -> i32 {
        z.clamp(0, self.e.d - 1)
    }
}

/// The box of the voxels looked at, both ends in.
#[derive(Clone, Copy)]
struct Bounds {
    lo: [i32; 3],
    hi: [i32; 3],
}

/// The box of the samples (`hi` starts at 0, as FreeSurfer's).
fn bounds(e: Extent, samples: &[GcaSample]) -> Bounds {
    let mut b = Bounds {
        lo: [e.w, e.h, e.d],
        hi: [0; 3],
    };
    for s in samples {
        for (a, x) in [s.x, s.y, s.z].into_iter().enumerate() {
            b.lo[a] = b.lo[a].min(x);
            b.hi[a] = b.hi[a].max(x);
        }
    }
    b
}

/// One side's sheet: from the most probable pair of voxels (one above the other) of `label`, the
/// most probable pair of each column of the growing box, one in each column.
fn grow(
    wm: &mut Grid,
    probs: &Grid,
    labels: &[i32],
    b: Bounds,
    label: i32,
    added: &mut [bool],
) -> [i32; 3] {
    let e = wm.e;
    let pair = |x: i32, y: i32, z: i32| probs.get(x, y, z) + probs.get(x, probs.yi(y + 1), z);
    let (mut pmax, mut seed) = (0, [0; 3]);
    for x in b.lo[0]..=b.hi[0] {
        for z in b.lo[2]..=b.hi[2] {
            for y in b.lo[1]..=b.hi[1] {
                if labels[e.at(x, y, z)] != label {
                    continue;
                }
                let p = pair(x, y, z);
                if p > pmax {
                    (pmax, seed) = (p, [x, y, z]);
                }
            }
        }
    }
    let [xs, ys, zs] = seed;
    wm.set(xs, ys, zs, 255);
    wm.set(xs, ys + 1, zs, 255);
    let mut lo = [(xs - 1).max(0), (ys - 1).max(0), (zs - 1).max(0)];
    let mut hi = [
        (xs + 1).min(e.w - 1),
        (ys + 2).min(e.h - 1),
        (zs + 1).min(e.d - 1),
    ];
    let column = |x: i32, z: i32| x as usize * e.d as usize + z as usize;
    added[column(xs, zs)] = true;
    loop {
        let mut nchanged = 0;
        // the box's bounds are read as they grow
        let mut x = lo[0];
        while x <= hi[0] {
            let mut z = lo[2];
            while z <= hi[2] {
                let (cx, cz) = (x, z);
                z += 1;
                if !(0..e.w).contains(&cx) || !(0..e.d).contains(&cz) {
                    // FreeSurfer's table of columns read outside it
                    wm.outside = true;
                    continue;
                }
                if added[column(cx, cz)] {
                    continue;
                }
                let (mut pmax, mut best) = (0, -1);
                for y in lo[1]..=hi[1] {
                    if wm.get(cx, y, cz) != 0 {
                        continue;
                    }
                    let p = pair(cx, y, cz);
                    if p > pmax {
                        (pmax, best) = (p, y);
                    }
                }
                if best < 0 {
                    continue;
                }
                added[column(cx, cz)] = true;
                for (a, p) in [cx, best, cz].into_iter().enumerate() {
                    if p == lo[a] {
                        lo[a] -= 1;
                    }
                    if p == hi[a] {
                        hi[a] += 1;
                    }
                }
                wm.set(cx, best, cz, 255);
                wm.set(cx, best + 1, cz, 255);
                nchanged += 1;
            }
            x += 1;
        }
        if nchanged == 0 {
            return seed;
        }
    }
}

/// `f` of every voxel of the box (x, then z, then y) until a pass changes none.
fn until_settled(b: Bounds, mut f: impl FnMut(i32, i32, i32) -> bool) {
    loop {
        let mut changed = false;
        for x in b.lo[0]..=b.hi[0] {
            for z in b.lo[2]..=b.hi[2] {
                for y in b.lo[1]..=b.hi[1] {
                    changed |= f(x, y, z);
                }
            }
        }
        if !changed {
            return;
        }
    }
}

/// `insert_thin_temporal_white_matter(mri_inputs, mri_labeled, gca, transform, gca_all)`: `tl`
/// holds the temporal lobe's atlas (its first known label at each voxel is what may be put
/// there), `all` the whole one. A sheet two voxels thick is grown on each side from the most
/// probable pair, one pair in each column of voxels, its gaps closed, and white matter by the
/// whole atlas's likelihood added around it (three passes); within 9 voxels of the sheet, cortex
/// on the smaller-y side becomes hippocampus where the whole atlas allows it, and hippocampus or
/// lateral ventricle on the other side becomes cortex where the temporal lobe's atlas allows it;
/// then the sheet takes the temporal lobe's labels.
///
/// FS-1440: FreeSurfer never allocates its samples' means and covariances: the program crashes at
/// the first one, so `-tl` never works. By default the step is done as its source describes it (the
/// probe `fscalabel_tl` runs FreeSurfer's own code with that memory allocated); a sample whose node
/// has no class of its label counts as unlikely, and a voxel outside the temporal lobe's prior
/// grid keeps its label (both would be read through null pointers). FS-1800: a sheet that reaches
/// the volume's face is grown outside it.
pub fn insert_thin_temporal_white_matter(
    io: &mut Io,
    tl: &Labeler,
    all: &Labeler,
    labs: &mut Labels,
    ggca: Ggca,
) -> Result<(), Fatal> {
    let e = labs.ext;
    let gca = tl.gca;
    let ni = gca.ninputs;
    let mut samples: Vec<GcaSample> = Vec::new();
    let mut missing = false;
    for x in 0..e.w {
        for z in 0..e.d {
            for y in 0..e.h {
                let v = e.at(x, y, z);
                let Some(gcap) = tl.map.gcap(gca, v) else {
                    continue;
                };
                let nl = (gcap.nlabels.max(0) as usize).min(gcap.labels.len());
                let Some(label) = gcap.labels[..nl]
                    .iter()
                    .map(|&l| i32::from(l))
                    .find(|&l| !is_unknown(l))
                else {
                    continue;
                };
                let gc = tl.source_class(v, label);
                missing |= gc.is_none();
                let mut s = GcaSample {
                    x,
                    y,
                    z,
                    label,
                    log_p: -DEFAULT_CLAMP as f32,
                    ..GcaSample::default()
                };
                if let Some(gc) = gc {
                    s.means = gc.means.clone();
                    s.covars = gc.covars.clone();
                }
                let p = get_prior(gcap, label);
                s.prior = p;
                s.prior_log = f64::from(tl.libm.logf(p));
                samples.push(s);
            }
        }
    }
    let b = bounds(e, &samples);
    let _ = writeln!(
        io.out,
        "allocating {} TL samples, box [{}, {}, {}] -> [{}, {}, {}]...",
        samples.len(),
        b.lo[0],
        b.lo[1],
        b.lo[2],
        b.hi[0],
        b.hi[1],
        b.hi[2]
    );
    if !samples.is_empty() {
        io.g.notices.add(
            &FS_1440,
            format!(
                "insert_thin_temporal_white_matter: {} samples{}",
                samples.len(),
                if missing {
                    ", some of a label without a class at its node"
                } else {
                    ""
                }
            ),
        );
        if io.g.notices.reproduce() {
            return Err(Fatal::Exit(139));
        }
    }
    // GCAcomputeLogSampleProbabilityUsingCoords
    let mut total = 0.0f64;
    let mut probs = Grid::new(e);
    let mut labels = vec![0i32; e.n()];
    for s in &mut samples {
        let v = e.at(s.x, s.y, s.z);
        if !s.means.is_empty() {
            let vals = tl.vals.at(v);
            let p = gca_compute_sample_log_density(io.g, io.out, io.err, &tl.libm, s, vals, ni)?;
            let p = if p < -DEFAULT_CLAMP {
                -DEFAULT_CLAMP
            } else {
                p
            };
            total = sse::add64(total, p);
            s.log_p = p as f32;
            if !total.is_finite() {
                check_finite(io.g, io.err, "3", total);
                let _ = writeln!(
                    io.out,
                    "total log p not finite at ({}, {}, {})",
                    s.x, s.y, s.z
                );
            }
        }
        let p = sse::mul(sse::mul(tl.libm.expf(s.log_p), 255.0), 20.0);
        let p = if p > 255.0 { 255.0 } else { p };
        probs.v[v] = nint(io.g, f64::from(p)).clamp(0, 255) as u8;
        labels[v] = s.label;
    }
    let mut wm = Grid::new(e);
    let mut added = vec![false; e.w as usize * e.d as usize];
    for (label, side) in [
        (Left_Cerebral_White_Matter, "LH"),
        (Right_Cerebral_White_Matter, "RH"),
    ] {
        let [x, y, z] = grow(&mut wm, &probs, &labels, b, label, &mut added);
        let _ = writeln!(io.out, "using ({x}, {y}, {z}) as seed point for {side}");
    }
    // gaps of one voxel closed, across x or z
    until_settled(b, |x, y, z| {
        if wm.get(x, y, z) != 0 || x <= 0 || x >= e.w || z <= 0 || z >= e.d {
            return false;
        }
        let n = [
            wm.get(x + 1, y, z),
            wm.get(x - 1, y, z),
            wm.get(x, y, z - 1),
            wm.get(x, y, z + 1),
        ];
        let close = (n[0] != 0 && n[1] != 0) || (n[2] != 0 && n[3] != 0);
        if close {
            let m = n.into_iter().max().unwrap_or(0);
            wm.set(x, y, z, m as u8);
        }
        close
    });
    // a step of the sheet along z made whole
    until_settled(b, |x, y, z| {
        if wm.get(x, y, z) != 0 {
            return false;
        }
        let mut changed = false;
        for (near, far) in [(y + 1, y - 1), (y - 1, y + 1)] {
            let (near, far) = (wm.yi(near), wm.yi(far));
            if wm.get(x, near, z) != 0
                && (wm.get(x, far, wm.zi(z + 1)) != 0 || wm.get(x, far, wm.zi(z - 1)) != 0)
            {
                changed = true;
                wm.set(x, y, z, 255);
            }
        }
        changed
    });
    for _ in 0..3 {
        for x in b.lo[0]..=b.hi[0] {
            for z in b.lo[2]..=b.hi[2] {
                for y in b.lo[1]..=b.hi[1] {
                    let v = e.at(x, y, z);
                    if wm.v[v] != 0 || !wm.touched(x, y, z) || !is_wm(all.likeliest_label(io, v)?) {
                        continue;
                    }
                    wm.v[v] = 128;
                }
            }
        }
    }
    for x in b.lo[0]..=b.hi[0] {
        for z in b.lo[2]..=b.hi[2] {
            for y in (b.lo[1] - 1)..=(b.hi[1] + 1) {
                if y < 0 || y >= e.h || wm.get(x, y, z) != 255 {
                    continue;
                }
                for i in 1..10 {
                    let change = |io: &mut Io, labs: &mut Labels, yi: i32, new: i32| {
                        let v = e.at(x, yi, z);
                        if ggca.at(x, yi, z) {
                            let _ = writeln!(
                                io.out,
                                "({x}, {yi}, {z}) {} changed to {} in insert tl",
                                cma_label_to_name(labs.v[v]),
                                cma_label_to_name(new)
                            );
                        }
                        labs.set(v, new);
                    };
                    let yi = wm.yi(y - i);
                    let v = e.at(x, yi, z);
                    let hippo = match labs.v[v] {
                        Left_Cerebral_Cortex => Left_Hippocampus,
                        Right_Cerebral_Cortex => Right_Hippocampus,
                        _ => 0,
                    };
                    if hippo != 0 && all.label_exists(v, hippo) {
                        change(io, labs, yi, hippo);
                    }
                    let yi = wm.yi(y + i);
                    let v = e.at(x, yi, z);
                    let label = labs.v[v];
                    if is_hippo(label) || is_lat_vent(label) {
                        let left = matches!(
                            label,
                            Left_Hippocampus | Left_Lateral_Ventricle | Left_Inf_Lat_Vent
                        );
                        let cortex = if left {
                            Left_Cerebral_Cortex
                        } else {
                            Right_Cerebral_Cortex
                        };
                        if tl.label_exists(v, cortex) {
                            change(io, labs, yi, cortex);
                        }
                    }
                }
            }
        }
    }
    if wm.outside {
        io.g.notices.add(
            &FS_1800,
            "insert_thin_temporal_white_matter: the sheet reaches a face of the volume",
        );
    }
    for s in &samples {
        let v = e.at(s.x, s.y, s.z);
        if wm.v[v] == 0 {
            continue;
        }
        if ggca.at(s.x, s.y, s.z) {
            let _ = writeln!(
                io.out,
                "changing voxel ({}, {}, {}) from {} to {}",
                s.x,
                s.y,
                s.z,
                cma_label_to_name(labs.v[v]),
                cma_label_to_name(s.label)
            );
        }
        labs.set(v, s.label);
    }
    Ok(())
}
