// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `-relabel_unlikely`: `GCArelabelUnlikely` with `find_unlikely_voxels_in_region` and
//! `change_unlikely_voxels` (`mri_ca_label/mri_ca_label.cpp` 4997-5310 of FreeSurfer 8.2.0; queue
//! item 3.6-08, track A's relay 79).
//!
//! Each voxel in a random order (`MRIcomputeVoxelPermutation`, five rounds at most) whose label is
//! not both its atlas position's most likely label and the first labelling's: the voxels of its
//! window with a prior below the threshold (hypointensities and voxels already at their most
//! likely label left out) that carry its own label take their most likely label at once, and keep
//! it when the window's mean Gibbs log posterior (`GCAwindowPosteriorLogProbability`) grows. A
//! voxel is visited again only when a change was kept within half a window of it in the round
//! before (`mri_unchanged`, eroded).
//!
//! FreeSurfer evaluates every voxel of both windows at each visit (54 to 1,458 posteriors); a
//! voxel's posterior depends on its own label and its six neighbours', so the port keeps each one
//! until one of those changes ([`Posteriors`]), and the window's mean grows or not by what the
//! changed voxels and their neighbours in it gain. Where that gain is further from 0 than the
//! largest error the roundings of the two sums can make ([`margin`]), its sign is FreeSurfer's
//! comparison; elsewhere the same numbers are added up in the same order and compared. A window
//! without a voxel to change is left (FreeSurfer's two sums are then the same number). An atlas or
//! an input that can print from inside a posterior (values that are not finite, several inputs)
//! takes FreeSurfer's own steps.

use larmorx_freesurfer_core::log::Fatal;
use larmorx_freesurfer_core::sse;
use larmorx_freesurfer_gca::gcalabel::{
    Extent, Io, Labeler, Labels, NBR_OFFSETS, Nearest, NearestIndex,
};
use larmorx_freesurfer_gca::gcam::cma_label_to_name;
use larmorx_freesurfer_gca::gibbs::{Marks, Place, dilate_marks, erode_marks, voxel_permutation};
use larmorx_freesurfer_io::mriio::mri_write;
use larmorx_freesurfer_mri::mri::{MGZ_INTENT_UNKNOWN, MRI_INT, Mri, mri_alloc, mri_copy_header};
use larmorx_freesurfer_mri::voxel::mri_set_vox_val;
use larmorx_freesurfer_volume::cma::is_wmsa;

/// Each voxel's `GCAvoxelGibbsLogPosterior(.., 1)` at the labels as they are (a NaN: not taken yet).
pub struct Posteriors<'a> {
    p: Vec<f64>,
    near: Nearest<'a>,
    index: NearestIndex,
    /// Whether no posterior can print (`Labeler::quiet`).
    quiet: bool,
}

/// The largest difference the roundings can make between two sums of `n` posteriors of at most
/// `largest` each, both divided by `n`, and their exact difference: each sum's error is at most
/// `(n - 1) u` times the sum of the magnitudes (`u` = 2^-53, half `f64::EPSILON`); four times that,
/// with room for the divisions and the gain's own additions.
fn margin(n: usize, largest: f64) -> f64 {
    let n = n as f64;
    4.0 * (n + 8.0) * f64::EPSILON * n * largest
}

impl<'a> Posteriors<'a> {
    pub fn new(ext: Extent) -> Posteriors<'a> {
        Posteriors {
            p: vec![f64::NAN; ext.n()],
            near: Nearest::default(),
            index: NearestIndex::default(),
            quiet: false,
        }
    }

    #[inline(always)]
    fn at(
        &mut self,
        io: &mut Io,
        lab: &Labeler<'a>,
        labs: &Labels,
        v: usize,
    ) -> Result<f64, Fatal> {
        let p = self.p[v];
        if !p.is_nan() {
            return Ok(p);
        }
        let p = match lab.map.flat() {
            Some(flat) if self.quiet => {
                let nbrs = lab.neighbours(&labs.v, v);
                lab.quick_posterior(flat, &mut self.index, v, labs.v[v], &nbrs, 1.0)
            }
            _ => lab.voxel_log_posterior(io, &mut self.near, labs, v, 1.0)?,
        };
        self.p[v] = p;
        Ok(p)
    }

    /// `GCAwindowPosteriorLogProbability` of the voxels `win`: their posteriors added up in order
    /// over their count.
    fn mean(
        &mut self,
        io: &mut Io,
        lab: &Labeler<'a>,
        labs: &Labels,
        win: &[u32],
    ) -> Result<f64, Fatal> {
        let mut total = 0.0f64;
        for &u in win {
            total = sse::add64(total, self.at(io, lab, labs, u as usize)?);
        }
        Ok(sse::div64(total, win.len() as f64))
    }
}

/// A voxel's window clamped into the volume (a voxel at a face as often as it comes), x outermost,
/// then y, then z.
fn window(e: Extent, [x, y, z]: [i32; 3], w: i32, out: &mut Vec<u32>) {
    out.clear();
    for xk in -w..=w {
        for yk in -w..=w {
            for zk in -w..=w {
                out.push(e.clamped(x + xk, y + yk, z + zk) as u32);
            }
        }
    }
}

/// How often the window of half width `w` around `c` holds coordinate `u` of an axis of `n` voxels:
/// once, but at the faces, where the coordinates past them are clamped to.
fn times(c: i32, w: i32, n: i32, u: i32) -> i32 {
    if n == 1 {
        2 * w + 1
    } else if u == 0 {
        (w - c).max(0) + 1
    } else if u == n - 1 {
        (c + w - u).max(0) + 1
    } else {
        1
    }
}

/// `GCArelabelUnlikely(gca, mri_inputs, transform, mri, mri, mri_independent_posterior,
/// prior_thresh, whalf)` on `labs`; `independent`: the first labelling; `post`: the posteriors kept
/// (still right after a call before it when no label changed in between). Prints `<n> voxels
/// changed in iteration <i> of unlikely voxel relabeling` for each round, the last one a round
/// without a change (or the fifth). `header`: the labels' volume, for the header of `vl.mgz`, which
/// `-debug_voxel` leaves in the run's folder: the unlikely voxels of the last window that held the
/// voxel asked for.
#[allow(clippy::too_many_arguments)]
pub fn gca_relabel_unlikely<'a>(
    io: &mut Io,
    place: Place,
    lab: &Labeler<'a>,
    post: &mut Posteriors<'a>,
    labs: &mut Labels,
    independent: Option<&Labels>,
    prior_thresh: f64,
    whalf: i32,
    header: &Mri,
) -> Result<(), Fatal> {
    let e = labs.ext;
    let debug = lab.debug_voxel();
    // the last window's unlikely voxels that held the voxel to report on (`vl.mgz`)
    let mut list: Option<Vec<(usize, i32)>> = None;
    let prior_label: Vec<i32> = (0..labs.v.len()).map(|v| lab.max_prior_label(v)).collect();
    // whether a voxel's label is one the window's search takes (find_unlikely_voxels_in_region)
    let unlikely = |labs: &Labels, v: usize| -> bool {
        let l = labs.v[v];
        l != prior_label[v] && !is_wmsa(l) && f64::from(lab.prior_of(v, l)) < prior_thresh
    };
    let mut flag: Vec<u8> = (0..labs.v.len())
        .map(|v| u8::from(unlikely(labs, v)))
        .collect();
    // the voxels with a flagged one in their window: the others are left at once (within a call
    // the flags only go out: a changed voxel is at its most likely label)
    let mut near_flag = flag.clone();
    for _ in 0..whalf {
        dilate_marks(&mut near_flag, e);
    }
    let bound = lab.largest_posterior(labs);
    post.quiet = bound.is_some();
    let limit = bound.map(|b| margin(((2 * whalf.max(0) + 1) as usize).pow(3), b));
    let mut unchanged = vec![0u8; e.n()];
    let mut order = Vec::new();
    let (mut win, mut change): (Vec<u32>, Vec<u32>) = (Vec::new(), Vec::new());
    // the voxels of the window whose posterior the change moves, with their posterior before it
    let mut moved: Vec<(u32, f64)> = Vec::new();
    for i in 0..5 {
        let mut nchanged = 0i32;
        voxel_permutation(io, place.env, e, &mut order)?;
        let look = {
            let (unchanged, near_flag) = (&unchanged, &near_flag);
            Marks::of(io.g.threads, e.n(), |v| {
                unchanged[v] == 0 && near_flag[v] != 0
            })
        };
        // every voxel is visited, or was left as unchanged
        unchanged.fill(1);
        for &v in &order {
            let v = v as usize;
            if !look.has(v) {
                continue;
            }
            let label = labs.v[v];
            if is_wmsa(label)
                || (label == prior_label[v] && independent.is_some_and(|p| p.v[v] == label))
            {
                continue;
            }
            let c = e.xyz(v);
            let in_window = |u: u32| {
                let p = e.xyz(u as usize);
                (0..3).all(|k| (p[k] - c[k]).abs() <= whalf)
            };
            // how often the window holds a voxel (more than once only at the volume's faces)
            let held = |u: u32| {
                let p = e.xyz(u as usize);
                times(c[0], whalf, e.w, p[0])
                    * times(c[1], whalf, e.h, p[1])
                    * times(c[2], whalf, e.d, p[2])
            };
            // the voxels to change (each once: a window at a face holds some of them more often)
            change.clear();
            let (lo, hi) = (c.map(|a| (a - whalf).max(0)), c.map(|a| a + whalf));
            for z in lo[2]..=hi[2].min(e.d - 1) {
                for y in lo[1]..=hi[1].min(e.h - 1) {
                    let row = e.at(lo[0], y, z)..e.at(hi[0].min(e.w - 1), y, z) + 1;
                    let o = row.start;
                    for (k, &f) in flag[row].iter().enumerate() {
                        if f != 0 && labs.v[o + k] == label {
                            change.push((o + k) as u32);
                        }
                    }
                }
            }
            // whether the window's list (every label's unlikely voxels) holds the voxel asked for
            let listed = debug.filter(|&d| flag[d] != 0 && in_window(d as u32));
            let asked = listed.map(|d| labs.v[d]);
            if listed.is_some() {
                window(e, c, whalf, &mut win);
                list = Some(
                    win.iter()
                        .map(|&u| u as usize)
                        .filter(|&u| flag[u] != 0)
                        .map(|u| (u, labs.v[u]))
                        .collect(),
                );
            }
            if change.is_empty() && limit.is_some() {
                continue;
            }
            let before = match limit {
                Some(_) => None,
                // FreeSurfer's own steps: the window's mean before the change
                None => {
                    window(e, c, whalf, &mut win);
                    Some(post.mean(io, lab, labs, &win)?)
                }
            };
            moved.clear();
            for &u in &change {
                let p = e.xyz(u as usize);
                moved.push((u, 0.0));
                for (dx, dy, dz) in NBR_OFFSETS {
                    moved.push((e.clamped(p[0] + dx, p[1] + dy, p[2] + dz) as u32, 0.0));
                }
            }
            moved.sort_unstable_by_key(|m| m.0);
            moved.dedup_by_key(|m| m.0);
            if limit.is_some() {
                for m in moved.iter_mut().filter(|m| in_window(m.0)) {
                    m.1 = post.at(io, lab, labs, m.0 as usize)?;
                }
            }
            for &u in &change {
                labs.set(u as usize, prior_label[u as usize]);
            }
            let keep = if let Some(limit) = limit {
                let mut gain = 0.0f64;
                for m in &moved {
                    post.p[m.0 as usize] = f64::NAN;
                    if in_window(m.0) {
                        let after = post.at(io, lab, labs, m.0 as usize)?;
                        gain += f64::from(held(m.0)) * (after - m.1);
                    }
                }
                if gain.abs() > limit {
                    gain > 0.0
                } else {
                    // the two sums as FreeSurfer adds them
                    window(e, c, whalf, &mut win);
                    let after = post.mean(io, lab, labs, &win)?;
                    let swap = |post: &mut Posteriors, moved: &mut [(u32, f64)]| {
                        for m in moved.iter_mut().filter(|m| in_window(m.0)) {
                            std::mem::swap(&mut post.p[m.0 as usize], &mut m.1);
                        }
                    };
                    swap(post, &mut moved);
                    let before = post.mean(io, lab, labs, &win)?;
                    swap(post, &mut moved);
                    // `if (posterior_after <= posterior_before)` undoes the change
                    !matches!(
                        after.partial_cmp(&before),
                        Some(std::cmp::Ordering::Less | std::cmp::Ordering::Equal)
                    )
                }
            } else {
                for m in &moved {
                    post.p[m.0 as usize] = f64::NAN;
                }
                let after = post.mean(io, lab, labs, &win)?;
                !matches!(
                    after.partial_cmp(&before.expect("the mean before the change")),
                    Some(std::cmp::Ordering::Less | std::cmp::Ordering::Equal)
                )
            };
            if keep {
                if let (Some(d), Some(old)) = (listed, asked)
                    && labs.v[d] != old
                {
                    let [x, y, z] = e.xyz(d);
                    let _ = writeln!(
                        io.out,
                        "iter = {i}: change_unlikely_voxels: changing label at ({x}, {y}, {z}) from {} to {}",
                        cma_label_to_name(old),
                        cma_label_to_name(labs.v[d])
                    );
                }
                for &u in &change {
                    flag[u as usize] = u8::from(unlikely(labs, u as usize));
                }
                unchanged[v] = 0;
                // FreeSurfer counts a voxel as often as the window holds it
                nchanged += change.iter().map(|&u| held(u)).sum::<i32>();
            } else {
                for &u in &change {
                    labs.v[u as usize] = label;
                }
                for m in &moved {
                    post.p[m.0 as usize] = if limit.is_some() && in_window(m.0) {
                        m.1
                    } else {
                        f64::NAN
                    };
                }
            }
        }
        let _ = writeln!(
            io.out,
            "{nchanged} voxels changed in iteration {i} of unlikely voxel relabeling"
        );
        if nchanged == 0 {
            break;
        }
        for _ in 0..whalf {
            erode_marks(&mut unchanged, e);
        }
    }
    if let Some(list) = list {
        // FreeSurfer writes the volume at every such window: the last one stays
        let mut m = mri_alloc(io.g, io.out, io.err, e.w, e.h, e.d, MRI_INT)?;
        mri_copy_header(io.g, io.out, io.err, header, Some(&mut m))?;
        for (v, l) in list {
            let [x, y, z] = e.xyz(v);
            mri_set_vox_val(io.g, io.err, &mut m, x, y, z, 0, l as f32, 0)?;
        }
        let (env, dir) = (place.env, place.dir);
        let intent = MGZ_INTENT_UNKNOWN;
        mri_write(
            io.g, io.out, io.err, env, dir, &mut m, "vl.mgz", None, intent,
        )?;
    }
    Ok(())
}
