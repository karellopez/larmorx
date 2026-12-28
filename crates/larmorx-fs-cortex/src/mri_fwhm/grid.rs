// SPDX-License-Identifier: Apache-2.0
//! Where the program looks: the mask, and the box around it that the work is done in.
//!
//! Outside a mask everything is 0 before a masked smoothing and after it, so a frame is taken out of the volume as the box around the
//! mask's voxels, worked on there and put back; terms that are 0 change no sum of numbers.

use larmorx_fs_core::mri::{Mri, types};

/// A `float` as a volume holds it.
pub(super) type Number = [u8; 4];

#[inline(always)]
pub(super) fn get(v: &Number) -> f32 {
    f32::from_le_bytes(*v)
}

/// Every value changed.
#[inline(always)]
pub(super) fn change(values: &mut [Number], to: impl Fn(f32) -> f32) {
    for v in values {
        *v = to(get(v)).to_le_bytes();
    }
}

/// A volume's voxels as `float`s in the file's order, frame after frame.
pub(super) fn numbers(m: &Mri) -> &[Number] {
    m.voxels.as_deref().unwrap_or_default().as_chunks().0
}

pub(super) fn numbers_mut(m: &mut Mri) -> &mut [Number] {
    m.voxels
        .as_deref_mut()
        .unwrap_or_default()
        .as_chunks_mut()
        .0
}

pub(super) fn extents(m: &Mri) -> [usize; 3] {
    [m.geom.width, m.geom.height, m.geom.depth].map(|n| n.max(0) as usize)
}

/// A box of a volume's grid.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Part {
    /// The grid's extent.
    pub grid: [usize; 3],
    pub from: [usize; 3],
    /// The box's own extent.
    pub n: [usize; 3],
}

impl Part {
    pub fn all(grid: [usize; 3]) -> Part {
        Part {
            grid,
            from: [0; 3],
            n: grid,
        }
    }

    /// The smallest box around the voxels of `inside`.
    fn around(grid: [usize; 3], inside: &[bool]) -> Part {
        let [w, h, d] = grid;
        let (mut from, mut to) = (grid, [0; 3]);
        for (row, line) in inside.chunks(w.max(1)).enumerate() {
            let Some(first) = line.iter().position(|&i| i) else {
                continue;
            };
            let last = line.iter().rposition(|&i| i).unwrap_or(first);
            for (k, a, b) in [
                (0, first, last),
                (1, row % h, row % h),
                (2, row / h, row / h),
            ] {
                from[k] = from[k].min(a);
                to[k] = to[k].max(b + 1);
            }
        }
        debug_assert_eq!(inside.len(), w * h * d);
        let n = std::array::from_fn(|k| to[k].saturating_sub(from[k]));
        Part { grid, from, n }
    }

    pub fn voxels(&self) -> usize {
        self.n.iter().product()
    }

    /// Whether each voxel of the box lies on none of the grid's faces.
    pub fn off_faces(&self) -> Vec<bool> {
        let [x, y, z] = std::array::from_fn(|k| {
            let at = move |i: usize| self.from[k] + i;
            move |i: usize| at(i) > 0 && at(i) + 1 < self.grid[k]
        });
        let mut off = Vec::with_capacity(self.voxels());
        for s in 0..self.n[2] {
            for r in 0..self.n[1] {
                let row = y(r) && z(s);
                off.extend((0..self.n[0]).map(|c| row && x(c)));
            }
        }
        off
    }

    /// Each row of the box: where it begins in the grid.
    pub fn rows(&self) -> impl Iterator<Item = usize> + '_ {
        let [w, h, _] = self.grid;
        let [x, y, z] = self.from;
        (0..self.n[2])
            .flat_map(move |s| (0..self.n[1]).map(move |r| ((z + s) * h + y + r) * w + x))
    }

    /// The box out of something with a value a voxel of the grid.
    pub fn out_of<T: Copy>(&self, all: &[T]) -> Vec<T> {
        let mut out = Vec::with_capacity(self.voxels());
        for at in self.rows() {
            out.extend_from_slice(&all[at..at + self.n[0]]);
        }
        out
    }

    /// The box put into a frame that is 0 elsewhere.
    pub fn put(&self, values: &[Number], frame: &mut [Number]) {
        frame.fill([0; 4]);
        for (at, row) in self.rows().zip(values.chunks_exact(self.n[0].max(1))) {
            frame[at..at + self.n[0]].copy_from_slice(row);
        }
    }

    pub fn is_all(&self) -> bool {
        self.n == self.grid
    }
}

/// Takes the voxels out of a mask that have one outside it around them (a voxel beyond the volume's faces is none).
pub(super) fn erode([w, h, d]: [usize; 3], inside: &mut [bool]) {
    for (n, step) in [(w, 1), (h, w), (d, w * h)] {
        let was = inside.to_vec();
        for (i, v) in inside.iter_mut().enumerate() {
            let at = i / step % n;
            *v = was[i] && (at == 0 || was[i - step]) && (at + 1 == n || was[i + step]);
        }
    }
}

/// A volume's values, whatever their type: 1 in the mask, 0 outside.
pub(super) fn fill(m: &mut Mri, inside: &[bool]) {
    let size = m.bytes_per_vox.max(1) as usize;
    let one = match m.kind {
        types::FLOAT => 1f32.to_le_bytes(),
        _ => 1i32.to_le_bytes(),
    };
    let bytes = m.voxels.as_deref_mut().unwrap_or_default();
    for (to, &i) in bytes.chunks_exact_mut(size).zip(inside) {
        to.fill(0);
        if i {
            let n = size.min(one.len());
            to[..n].copy_from_slice(&one[..n]);
        }
    }
}

/// The voxels that count.
pub(super) struct Mask {
    /// Whether there is one: without one every voxel counts.
    pub given: bool,
    /// Whether each voxel of the grid is in it; empty where there is no mask.
    pub inside: Vec<bool>,
    /// The voxel size of the mask's own file, where the mask is smoothed by that one.
    pub sizes: Option<[f32; 3]>,
    /// The box around them.
    pub part: Part,
}

impl Mask {
    pub fn none(grid: [usize; 3]) -> Mask {
        Mask {
            given: false,
            inside: Vec::new(),
            sizes: None,
            part: Part::all(grid),
        }
    }

    pub fn of(grid: [usize; 3], inside: Vec<bool>) -> Mask {
        Mask {
            given: true,
            sizes: None,
            part: Part::around(grid, &inside),
            inside,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_box_around_a_mask() {
        let grid = [5, 4, 3];
        let mut inside = vec![false; 60];
        for [x, y, z] in [[1, 2, 1], [3, 1, 1], [2, 2, 2]] {
            inside[(z * 4 + y) * 5 + x] = true;
        }
        let m = Mask::of(grid, inside);
        assert_eq!((m.part.from, m.part.n), ([1, 1, 1], [3, 2, 2]));
        let all: Vec<Number> = (0..60).map(|v| (v as f32).to_le_bytes()).collect();
        let taken = m.part.out_of(&all);
        assert_eq!(get(&taken[4]), 32.0);
        let mut frame = vec![[1; 4]; 60];
        m.part.put(&taken, &mut frame);
        assert_eq!(frame[26], 26f32.to_le_bytes());
        assert_eq!((frame[25], frame[29]), ([0; 4], [0; 4]));
        // (nothing inside: a box of nothing)
        assert_eq!(Mask::of(grid, vec![false; 60]).part.voxels(), 0);
    }
}
