// SPDX-License-Identifier: Apache-2.0
//! The white matter of a segmentation as control points (`specs/mri_normalize.md` §2.2): its middle,
//! the ridges of its depth, without the voxels far darker than those around them.
//!
//! FreeSurfer makes the distance to the white matter's surface over the whole volume. The ridges
//! read it at the voxels at least one voxel deep and beside them, so here the march outside ends
//! after a few voxels, both marches run in the box around the white matter, and the suppression
//! looks at those voxels alone. The voxels' places stay those of the whole volume: FreeSurfer's
//! arithmetic on them decides its ties.

use larmorx_fs_core::mri::types;
use larmorx_fs_core::process::{Process, Stop};
use larmorx_fs_core::volume::{Dst, VolOut};

use super::search::Head;
use crate::bits::Bits;

/// How far the march outside goes. The voxels beside one that is at least 1 deep are at most 1.5 away, those
/// a rounding error can reach 3.5, and no value below this one depends on where the march ends.
const OUTSIDE: f32 = 4.0;
/// The voxels around the white matter's box that the marches see.
const MARGIN: i32 = 8;

/// The voxels at least 1 deep in the white matter where its depth is not less than on both sides
/// along its gradient; none where the white matter comes near the volume's sides or a march gives
/// nothing.
pub(super) fn ridges(p: &mut Process, white: &Bits, sizes: [f32; 3]) -> Result<Option<Bits>, Stop> {
    let Some([rows, slices]) = white.rows() else {
        return Ok(None);
    };
    let mut columns = [i32::MAX, 0];
    for z in slices[0]..=slices[1] {
        for y in rows[0]..=rows[1] {
            if let Some([a, b]) = white.columns(y, z) {
                columns = [columns[0].min(a), columns[1].max(b)];
            }
        }
    }
    let mut from = [0; 3];
    let mut size = [0usize; 3];
    for (k, [a, b]) in [columns, rows, slices].into_iter().enumerate() {
        if a < 3 || b + 4 > white.size[k] {
            return Ok(None);
        }
        from[k] = (a - MARGIN).max(0);
        size[k] = ((b + MARGIN + 1).min(white.size[k]) - from[k]) as usize;
    }
    let [w, h, d] = size;
    let mut labels = p.mri_alloc(w as i32, h as i32, d as i32, types::FLOAT, 1, true)?;
    let voxels = labels.voxels.as_deref_mut().unwrap_or_default();
    let voxels = voxels.as_chunks_mut::<4>().0;
    let place = |x: i32, y: i32, z: i32| {
        let [x, y, z] = [x - from[0], y - from[1], z - from[2]].map(|c| c as usize);
        (z * h + y) * w + x
    };
    let width = white.size[0].max(1) as usize;
    let at = |i: usize| {
        let (x, r) = (i % width, (i / width) as i32);
        [x as i32, r % white.size[1], r / white.size[1]]
    };
    for i in white.places() {
        let [x, y, z] = at(i);
        voxels[place(x, y, z)] = 1f32.to_le_bytes();
    }
    // (1: outside, 2: inside; a limit at or below 0 is twice the volume's longest side)
    let most = 2 * white.size.iter().max().copied().unwrap_or(0);
    let outside = p.mri_extract_distance_map(&mut labels, Dst::New, 1, OUTSIDE, 1, None)?;
    let inside = p.mri_extract_distance_map(&mut labels, Dst::New, 1, most as f32, 2, None)?;
    drop(labels);
    let (VolOut::New(outside), VolOut::New(inside)) = (outside, inside) else {
        return Ok(None);
    };
    // the depth: positive inside
    let read = |m: &larmorx_fs_core::mri::Mri, i: usize| {
        let voxels = m.voxels.as_deref().unwrap_or_default().as_chunks::<4>().0;
        f32::from_le_bytes(voxels[i])
    };
    let depth: Vec<f32> = (0..w * h * d)
        .map(|i| {
            let (a, b) = (read(&inside, i), read(&outside, i));
            let v = if a < 0.0 { a } else { b };
            v * sizes[0] * -1.0
        })
        .collect();
    drop((inside, outside));
    let depth = Depth {
        v: &depth,
        size,
        from,
        double: sizes.map(|s| 2.0 * f64::from(s)),
    };
    let mut found = Bits::none(white.size);
    for i in white.places() {
        let at = at(i);
        if depth.at(at) >= 1.0 && depth.is_ridge(at) {
            found.set(at);
        }
    }
    Ok(Some(found))
}

/// The depth in the box, asked by the places of the whole volume.
struct Depth<'a> {
    v: &'a [f32],
    size: [usize; 3],
    from: [i32; 3],
    /// Twice the voxels' sizes.
    double: [f64; 3],
}

impl Depth<'_> {
    #[inline]
    fn at(&self, at: [i32; 3]) -> f32 {
        let [x, y, z]: [usize; 3] = std::array::from_fn(|k| (at[k] - self.from[k]) as usize);
        self.v[(z * self.size[1] + y) * self.size[0] + x]
    }

    /// `MRIsampleVolume` inside the box.
    fn sample(&self, p: [f64; 3]) -> f64 {
        if p.iter()
            .all(|c| (c.trunc() - c).abs() < f64::from(f32::EPSILON))
        {
            return self.at(p.map(|c| (c + 0.5) as i32)).into();
        }
        let low = p.map(|c| c as i32);
        let up: [f64; 3] = std::array::from_fn(|k| p[k] - f64::from(low[k]));
        let down = up.map(|c| 1.0 - c);
        let mut sum = 0.0;
        for corner in 0..8 {
            let is = [corner >> 2 & 1, corner >> 1 & 1, corner & 1];
            let w: [f64; 3] = std::array::from_fn(|k| if is[k] == 0 { down[k] } else { up[k] });
            let v = f64::from(self.at(std::array::from_fn(|k| low[k] + is[k])));
            let term = w[0] * w[1] * w[2] * v;
            sum = if corner == 0 { term } else { sum + term };
        }
        sum
    }

    /// `MRInonMaxSuppress`'s question: no sample one voxel away along the gradient, on either side,
    /// is deeper.
    fn is_ridge(&self, at: [i32; 3]) -> bool {
        let own = f64::from(self.at(at));
        let gradient: [f64; 3] = std::array::from_fn(|k| {
            let step = |by: i32| {
                let mut to = at;
                to[k] += by;
                f64::from(self.at(to))
            };
            (step(1) - step(-1)) / self.double[k]
        });
        // the slices' direction first, then the rows', the columns'
        let mut axis = 2;
        for k in [1, 0] {
            if gradient[k].abs() > gradient[axis].abs() {
                axis = k;
            }
        }
        let p = at.map(f64::from);
        let along = (p[axis] + gradient[axis]) - p[axis];
        if along.abs() < 1e-15 {
            return true;
        }
        let u = 1.0 / along;
        let ahead = self.sample(std::array::from_fn(|k| p[k] + u * gradient[k]));
        let behind = || self.sample(std::array::from_fn(|k| p[k] - u * gradient[k]));
        !(ahead > own || behind() > own)
    }
}

/// §2.2, step 3: the control points of value below `least` that are more than `below` darker than
/// the brightest control point within 5 voxels go, the columns outermost: how many.
pub(super) fn remove_dark(control: &mut Bits, head: Head, least: f32, below: i32) -> i32 {
    let [w, h, d] = control.size;
    let place = |x: i32, y: i32, z: i32| ((z * h + y) * w + x) as usize;
    let mut dark: Vec<[i32; 3]> = control
        .places()
        .filter(|&i| head.at(i) < least)
        .map(|i| {
            let r = i as i32 / w;
            [i as i32 % w, r % h, r / h]
        })
        .collect();
    dark.sort_unstable();
    let mut removed = 0;
    for [x, y, z] in dark {
        let mut most = 0f64;
        for z in (z - 5).max(0)..(z + 6).min(d) {
            for y in (y - 5).max(0)..(y + 6).min(h) {
                for x in (x - 5).max(0)..(x + 6).min(w) {
                    if control.has([x, y, z]) {
                        most = most.max(head.at(place(x, y, z)).into());
                    }
                }
            }
        }
        if head.at(place(x, y, z)) + (below as f32) < most as f32 {
            control.clear([x, y, z]);
            removed += 1;
        }
    }
    removed
}
