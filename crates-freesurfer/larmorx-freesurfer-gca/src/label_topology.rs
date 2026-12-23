// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The small disconnected pieces of each structure given to their neighbours:
//! `GCAconstrainLabelTopology`, `gcaReclassifySegment`, `gcaReclassifyVoxel` (`utils/gca.cpp`
//! 7158-7370 of FreeSurfer 8.2.0; queue item 3.6-09, track A's relay 79, for `mri_ca_label`).

use larmorx_freesurfer_core::cstd::fmt_f;
use larmorx_freesurfer_core::log::Fatal;
use larmorx_freesurfer_core::sse;
use larmorx_freesurfer_core::utils::nint;
use larmorx_freesurfer_filter::segment::{mri_find_max_segment_number, mri_segment};
use larmorx_freesurfer_mri::mri::Mri;
use larmorx_freesurfer_mri::voxel::mri_set_vox_val;
use larmorx_freesurfer_volume::arith::Pair;
use larmorx_freesurfer_volume::cma::{
    Left_choroid_plexus, MAX_CMA_LABEL, Right_choroid_plexus, is_brain, is_lat_vent,
    label_with_no_topology_constraint,
};
use larmorx_freesurfer_volume::mriset::mri_dilate_label;

use crate::gcalabel::{BIG_AND_NEGATIVE, Io, Labeler, Labels, Nearest};
use crate::gcam::cma_label_to_name;

/// `MIN_SEG_PCT`: a segment holding less than this share of its label's voxels is given away.
const MIN_SEG_PCT: f64 = 0.15;
/// gca.cpp's own `PRIOR_FACTOR` (not `mri_ca_label`'s `-prior`).
const PRIOR_FACTOR: f64 = 0.1;
/// `choroid_labels`: never given to a voxel of a lateral ventricle's piece.
const CHOROID_LABELS: [i32; 2] = [Left_choroid_plexus, Right_choroid_plexus];

impl<'a> Labeler<'a> {
    /// `GCAconstrainLabelTopology(gca, mri_inputs, mri, mri, transform, vent_topo_dist,
    /// vent_topo_volume_thresh1, vent_topo_volume_thresh2)`: for each brain label in turn (the
    /// hypointensities, choroid plexus and others without a constraint left out), its connected
    /// segments (`MRIsegment`) with less than 15 % of its voxels are given, voxel by voxel, the
    /// neighbouring label with the largest Gibbs log posterior. A lateral ventricle's segment is
    /// kept when its volume is above `thresh2` (` !!!!!!!!! ventricle segment <j> ...` printed), or
    /// above `thresh1` and it touches the largest segment of the label dilated by `vent_topo_dist`
    /// mm; the others take no choroid plexus. `mri`: the labels' volume, kept as `labs`.
    #[allow(clippy::too_many_arguments)]
    pub fn constrain_label_topology(
        &self,
        io: &mut Io,
        mri_inputs: &Mri,
        mri: &mut Mri,
        labs: &mut Labels,
        vent_topo_dist: f64,
        thresh1: f64,
        thresh2: f64,
    ) -> Result<(), Fatal> {
        let (xs, ys, zs) = (
            mri_inputs.vg.xsize,
            mri_inputs.vg.ysize,
            mri_inputs.vg.zsize,
        );
        let voxel_volume = f64::from(sse::mul(sse::mul(xs, ys), zs));
        let size = sse::div(sse::add(sse::add(xs, ys), zs), 3.0);
        let ndilate = nint(io.g, sse::div64(vent_topo_dist, f64::from(size)));
        let mut near = Nearest::default();
        // MRIvoxelsInLabel of every label, kept up to date
        let mut nvox = vec![0i32; MAX_CMA_LABEL as usize + 1];
        for &l in &labs.v {
            if let Some(n) = usize::try_from(l).ok().and_then(|l| nvox.get_mut(l)) {
                *n += 1;
            }
        }
        for i in 1..=MAX_CMA_LABEL {
            let n = nvox[i as usize];
            if !is_brain(i) || n == 0 || label_with_no_topology_constraint(i) {
                continue;
            }
            let vent = is_lat_vent(i);
            // the voxels of the largest segment of the dilated label
            let mut main_segment: Option<Vec<bool>> = None;
            if vent {
                let dilated = mri_dilate_label(io.g, io.out, io.err, Pair::New(mri), i, ndilate)?
                    .into_new()
                    .expect("a new volume");
                let seg = mri_segment(io.g, io.out, io.err, &dilated, i as f32, i as f32)?;
                let s = mri_find_max_segment_number(&seg);
                let mut marks = vec![false; labs.v.len()];
                if let Some(s) = seg.segments.get(s.max(0) as usize) {
                    for v in &s.voxels {
                        marks[labs.ext.at(v.x.into(), v.y.into(), v.z.into())] = true;
                    }
                }
                main_segment = Some(marks);
            }
            let exclude: &[i32] = if vent { &CHOROID_LABELS } else { &[] };
            let seg = mri_segment(io.g, io.out, io.err, mri, i as f32, i as f32)?;
            for (j, s) in seg
                .segments
                .iter()
                .take(seg.nsegments.max(0) as usize)
                .enumerate()
            {
                let nv = s.voxels.len();
                let volume = nv as f64 * voxel_volume;
                if vent {
                    let touches = || {
                        s.voxels.first().is_some_and(|v| {
                            main_segment
                                .as_ref()
                                .is_some_and(|m| m[labs.ext.at(v.x.into(), v.y.into(), v.z.into())])
                        })
                    };
                    if volume > thresh2 || (volume > thresh1 && touches()) {
                        if volume > thresh2 {
                            let _ = writeln!(
                                io.out,
                                " !!!!!!!!! ventricle segment {j} with volume {} above threshold {} - not erasing !!!!!!!!!!",
                                fmt_f(volume, 2, 0),
                                fmt_f(thresh2, 2, 0)
                            );
                        }
                        continue;
                    }
                }
                if f64::from(sse::div(nv as f32, n as f32)) < MIN_SEG_PCT {
                    for v in &s.voxels {
                        let v = labs.ext.at(v.x.into(), v.y.into(), v.z.into());
                        self.reclassify_voxel(io, &mut near, mri, labs, &mut nvox, v, i, exclude)?;
                    }
                }
            }
        }
        Ok(())
    }

    /// `gcaReclassifyVoxel`: the voxel given the label of its 3 x 3 x 3 neighbourhood (`old_label`,
    /// `exclude` and the largest label number left out, in ascending order) with the largest Gibbs
    /// log posterior (the last of equal ones; 0 when there is none).
    #[allow(clippy::too_many_arguments)]
    fn reclassify_voxel(
        &self,
        io: &mut Io,
        near: &mut Nearest<'a>,
        mri: &mut Mri,
        labs: &mut Labels,
        nvox: &mut [i32],
        v: usize,
        old_label: i32,
        exclude: &[i32],
    ) -> Result<(), Fatal> {
        let e = labs.ext;
        let [x, y, z] = e.xyz(v);
        let mut nbrs: Vec<i32> = Vec::with_capacity(27);
        for zk in -1..=1 {
            for yk in -1..=1 {
                for xk in -1..=1 {
                    let l = labs.v[e.clamped(x + xk, y + yk, z + zk)];
                    if l != old_label
                        && (0..MAX_CMA_LABEL).contains(&l)
                        && !exclude.contains(&l)
                        && !nbrs.contains(&l)
                    {
                        nbrs.push(l);
                    }
                }
            }
        }
        nbrs.sort_unstable();
        let was = labs.v[v];
        let (mut new_label, mut max_p) = (0, 10.0 * BIG_AND_NEGATIVE);
        for &l in &nbrs {
            labs.set(v, l);
            let p = self.voxel_log_posterior(io, near, labs, v, PRIOR_FACTOR)?;
            if self.debug_voxel() == Some(v) {
                // how many of the 27 voxels have it (the voxel itself as it was)
                labs.set(v, was);
                let n = labs.count_nbhd(x, y, z, l);
                let _ = write!(
                    io.out,
                    "gcaReclassifyVoxel: nbr_labels[{l}] = {n}\ngcaReclassifyVoxel:({x}, {y}, {z}): Label = {} ({l}), VoxelGibbsLogPosterior = {}, max_p = {}\n",
                    cma_label_to_name(l),
                    fmt_f(p, 0, 2),
                    fmt_f(max_p, 0, 2)
                );
                if p >= max_p {
                    let _ = writeln!(
                        io.out,
                        "   replacing max_p with this p and label from {}({old_label}) to {}({l})",
                        cma_label_to_name(old_label),
                        cma_label_to_name(l)
                    );
                }
            }
            if p >= max_p {
                max_p = p;
                new_label = l;
            }
        }
        labs.set(v, new_label);
        for (l, by) in [(was, -1), (labs.v[v], 1)] {
            if let Some(n) = usize::try_from(l).ok().and_then(|l| nvox.get_mut(l)) {
                *n += by;
            }
        }
        mri_set_vox_val(io.g, io.err, mri, x, y, z, 0, new_label as f32, 0)?;
        Ok(())
    }
}
