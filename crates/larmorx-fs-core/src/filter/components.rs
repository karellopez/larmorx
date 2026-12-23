// SPDX-License-Identifier: Apache-2.0
//! The connected components (`specs/freesurfer-filter.md` §15): `RemoveHoles`, `GetLargestCC6`,
//! `GetLargestCC18`, `GrassFire6` and `GrassFire18`, on runs of voxels ([`super::runs`]).

use larmorx_core::defects::FS_561;

use super::runs::{Regions, Touch};
use super::{Elem, F32, extents, frame_mut, plain, row_values};
use crate::mri::{Mri, types};
use crate::process::{Process, Stop};

/// The global Sobel table of the columns' derivative that FreeSurfer's 2-D image code reads.
pub const SX: [f32; 9] = [-0.25, 0.0, 0.25, -0.5, 0.0, 0.5, -0.25, 0.0, 0.25];
/// The table of the rows' derivative.
pub const SY: [f32; 9] = [-0.25, -0.5, -0.25, 0.0, 0.0, 0.0, 0.25, 0.5, 0.25];

/// A region [`Process::grass_fire`] grew: its voxels and the bounds of their columns, rows and slices.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fire {
    pub size: i32,
    pub bounds: [[i32; 2]; 3],
}

impl Process {
    /// The voxels above 0 (`above`) or the others, in regions.
    fn regions(
        &mut self,
        m: &Mri,
        above: bool,
        touch: Touch,
        threads: usize,
    ) -> Result<Regions, Stop> {
        let n = extents(m);
        let slow = if plain(m, 0) && row_values(m, 0, 0, 0, &mut []) {
            None
        } else {
            Some(self.values_slowly(m, 0)?)
        };
        let of = |v: &[f32], flags: &mut [bool]| {
            for (f, &v) in flags.iter_mut().zip(v) {
                // (a NaN is no background)
                *f = if above { v > 0.0 } else { v <= 0.0 };
            }
        };
        Ok(Regions::find(
            n,
            touch,
            threads,
            |y, z, flags: &mut [bool]| match &slow {
                Some(v) => of(&v[(z * n[1] + y) * n[0]..][..n[0]], flags),
                None => {
                    let mut row = [0f32; 256];
                    if n[0] <= row.len() {
                        row_values(m, 0, y, z, &mut row[..n[0]]);
                        of(&row[..n[0]], flags);
                    } else {
                        let mut row = vec![0f32; n[0]];
                        row_values(m, 0, y, z, &mut row);
                        of(&row, flags);
                    }
                }
            },
        ))
    }

    /// Every voxel of frame 0 outside the runs that `keep` keeps becomes `value`.
    fn keep_runs(
        &mut self,
        m: &mut Mri,
        r: &Regions,
        keep: impl Fn(usize) -> bool,
        value: f32,
    ) -> Result<(), Stop> {
        let [w, h, _] = extents(m);
        let fast = plain(m, 0).then_some(m.kind);
        let mut next = 0;
        let set = |p: &mut Process, m: &mut Mri, from: usize, to: usize| -> Result<(), Stop> {
            match fast {
                Some(types::UCHAR) => frame_mut(m, 0)[from..to].fill(value as u8),
                Some(types::FLOAT) => {
                    F32::all_mut(frame_mut(m, 0))[from..to].fill(value.to_le_bytes())
                }
                _ => {
                    for i in from..to {
                        let (row, x) = (i / w, i % w);
                        p.mri_set_vox_val(
                            m,
                            x as i32,
                            (row % h) as i32,
                            (row / h) as i32,
                            0,
                            value,
                            0,
                        )?;
                    }
                }
            }
            Ok(())
        };
        for (row, region, run) in r.each_run() {
            if keep(region) {
                let from = row * w + run.x as usize;
                set(self, m, next, from)?;
                next = from + run.len as usize;
            }
        }
        let all = extents(m).iter().product();
        set(self, m, next, all)
    }

    /// `RemoveHoles(vol)`: the background joined by faces to the background of the first row of the first
    /// slice stays, every other voxel becomes 1.
    pub fn remove_holes(&mut self, m: &mut Mri, threads: usize) -> Result<(), Stop> {
        if extents(m).contains(&0) {
            return Ok(());
        }
        let r = self.regions(m, false, Touch::Faces, threads)?;
        let mut outside = vec![false; r.runs.len()];
        for (row, region, _) in r.each_run() {
            if row > 0 {
                break;
            }
            outside[region] = true;
        }
        self.keep_runs(m, &r, |k| outside[k], 1.0)
    }

    /// `GetLargestCC6(vol)`: the largest region of voxels above 0 joined by faces stays, every other voxel becomes 0.
    pub fn largest_component_6(&mut self, m: &mut Mri, threads: usize) -> Result<(), Stop> {
        self.largest_component(m, Touch::Faces, threads)
    }

    /// `GetLargestCC18(vol)`: joined by faces and edges.
    pub fn largest_component_18(&mut self, m: &mut Mri, threads: usize) -> Result<(), Stop> {
        self.largest_component(m, Touch::Edges, threads)
    }

    fn largest_component(&mut self, m: &mut Mri, touch: Touch, threads: usize) -> Result<(), Stop> {
        let [w, h, d] = extents(m);
        if w * h * d == 0 {
            return Ok(());
        }
        let r = self.regions(m, true, touch, threads)?;
        // each region's voxels, and its first one with the rows outermost, then the columns, then the slices
        let mut size = vec![(0u64, u64::MAX); r.runs.len()];
        for (row, region, run) in r.each_run() {
            let s = &mut size[region];
            s.0 += u64::from(run.len);
            s.1 =
                s.1.min((((row % h) * w + run.x as usize) * d + row / h) as u64);
        }
        let best = (0..size.len())
            .filter(|&k| size[k].0 > 0)
            .min_by_key(|&k| (std::cmp::Reverse(size[k].0), size[k].1));
        self.keep_runs(m, &r, |k| Some(k) == best, 0.0)
    }

    /// `GrassFire6` (`edges` false) or `GrassFire18`: voxel `at` labelled `label` in `labels`, then the region of
    /// voxels above 0 whose label is 0 joined to it; its size and bounds.
    pub fn grass_fire(
        &mut self,
        m: &Mri,
        labels: &mut Mri,
        label: i32,
        at: [i32; 3],
        edges: bool,
    ) -> Result<Option<Fire>, Stop> {
        let [x, y, z] = at;
        self.mri_set_vox_val(labels, x, y, z, 0, label as f32, 0)?;
        if self.mri_get_vox_val(labels, x, y, z, 0, 0)? == 0.0 {
            self.note(&FS_561, "a region grown with a label its volume holds as 0: refused (FreeSurfer never ends)");
            return Ok(None);
        }
        let e = [m.geom.width, m.geom.height, m.geom.depth];
        let mut fire = Fire {
            size: 0,
            bounds: at.map(|c| [c, c]),
        };
        let mut queue = vec![at];
        while let Some(p) = queue.pop() {
            fire.size += 1;
            for k in 0..3 {
                fire.bounds[k] = [fire.bounds[k][0].min(p[k]), fire.bounds[k][1].max(p[k])];
            }
            for dz in -1..=1i32 {
                for dy in -1..=1i32 {
                    for dx in -1..=1i32 {
                        let steps = dx.abs() + dy.abs() + dz.abs();
                        let q = [p[0] + dx, p[1] + dy, p[2] + dz];
                        if steps == 0
                            || steps > 1 + i32::from(edges)
                            || (0..3).any(|k| q[k] < 0 || q[k] >= e[k])
                        {
                            continue;
                        }
                        if self.mri_get_vox_val(labels, q[0], q[1], q[2], 0, 0)? == 0.0
                            && self.mri_get_vox_val(m, q[0], q[1], q[2], 0, 0)? > 0.0
                        {
                            self.mri_set_vox_val(labels, q[0], q[1], q[2], 0, label as f32, 0)?;
                            queue.push(q);
                        }
                    }
                }
            }
        }
        Ok(Some(fire))
    }
}
