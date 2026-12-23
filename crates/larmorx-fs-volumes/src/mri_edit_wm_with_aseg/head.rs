// SPDX-License-Identifier: Apache-2.0
//! The segmentation: its labels, where they are, and the distances to a structure's edges
//! (`specs/mri_edit_wm_with_aseg.md` §3.10).

use larmorx_core::defects::FS_52;
use larmorx_fs_core::mri::{Mri, types};
use larmorx_fs_core::{Process, Stop};

use crate::bits::{Bits, Step, plus};
use crate::input::to_int;
use crate::voxels::Reading;

/// The labels the edits name.
pub const UNKNOWN: u8 = 0;
pub const BRAIN_STEM: u8 = 16;
/// Structures of the left hemisphere and of the right one.
pub const WHITE: [u8; 2] = [2, 41];
pub const CORTEX: [u8; 2] = [3, 42];
pub const LATERAL_VENTRICLE: [u8; 2] = [4, 43];
pub const INF_VENTRICLE: [u8; 2] = [5, 44];
pub const THALAMUS: [u8; 2] = [10, 49];
pub const HIPPOCAMPUS: [u8; 2] = [17, 53];
pub const AMYGDALA: [u8; 2] = [18, 54];
pub const VENTRAL_DC: [u8; 2] = [28, 60];

/// The bytes that stand for a label none of the edits names: one of 5 and more, a negative one.
const OTHER: u8 = 200;
const NEGATIVE: u8 = 1;

pub const UP: Step = [0, -1, 0];
pub const DOWN: Step = [0, 1, 0];
pub const FORWARD: Step = [0, 0, 1];
pub const BACK: Step = [0, 0, -1];

/// A segmentation's labels, a byte each.
pub struct Labels {
    pub size: [i32; 3],
    codes: Vec<u8>,
    /// Where some values are no whole numbers (most of FreeSurfer's questions compare the values, not the
    /// labels they are cut to): the labels again, but none for these; and the values rounded to 0.
    exact: Option<(Vec<u8>, Vec<bool>)>,
}

impl Labels {
    pub fn of(p: &mut Process, m: &Mri) -> Result<Labels, Stop> {
        let g = &m.geom;
        let size = [g.width, g.height, g.depth];
        if let Some(codes) = whole_labels(m) {
            return Ok(Labels {
                size,
                codes,
                exact: None,
            });
        }
        let from = Reading::of(p, m, 0)?;
        let count = m.vox_per_vol as usize;
        let mut codes = vec![0u8; count];
        let mut whole = true;
        let (mut values, mut labels) = ([0f32; 1024], [0i32; 1024]);
        let mut far = Vec::new();
        for (piece, codes) in codes.chunks_mut(1024).enumerate() {
            let values = &mut values[..codes.len()];
            from.read(piece * 1024, values);
            let labels = &mut labels[..codes.len()];
            for (label, &v) in labels.iter_mut().zip(values.iter()) {
                *label = v as i32;
            }
            let pairs = || labels.iter().zip(values.iter());
            let exact = pairs().fold(true, |all, (&l, &v)| all & (l as f32 == v));
            let inside = values.iter().fold(true, |all, v| all & (v.abs() < 2e9));
            for (code, &label) in codes.iter_mut().zip(labels.iter()) {
                *code = byte_of(label);
            }
            if !(inside && exact) {
                whole = false;
                let each = values.iter().enumerate();
                let odd = each.filter(|(_, v)| v.is_nan() || v.abs() >= 2e9);
                far.extend(odd.map(|(k, &v)| (piece * 1024 + k, v)));
            }
        }
        for (k, v) in far {
            codes[k] = byte_of(to_int(p, f64::from(v)));
        }
        let exact = if whole {
            None
        } else {
            let mut values = vec![0.0; count];
            from.read(0, &mut values);
            let of = |(&code, &v): (&u8, &f32)| match () {
                () if f32::from(code) == v => code,
                () if v >= 5.0 => OTHER,
                () => NEGATIVE,
            };
            let codes = codes.iter().zip(&values).map(of).collect();
            let zero = values.iter().map(|&v| p.nint(f64::from(v)) == 0).collect();
            Some((codes, zero))
        };
        Ok(Labels { size, codes, exact })
    }

    fn place(&self, [x, y, z]: [i32; 3]) -> usize {
        let [w, h, _] = self.size.map(|n| n as usize);
        x as usize + w * (y as usize + h * z as usize)
    }

    /// The nearest voxel of the volume.
    fn inside(&self, at: [i32; 3]) -> [i32; 3] {
        std::array::from_fn(|a| at[a].clamp(0, self.size[a] - 1))
    }

    /// The label at a voxel; outside the volume, that of the nearest one.
    pub fn near(&self, at: [i32; 3]) -> u8 {
        self.codes[self.place(self.inside(at))]
    }

    /// [`Labels::near`] for a value that is a label exactly.
    pub fn near_exact(&self, at: [i32; 3]) -> u8 {
        let codes = self.exact.as_ref().map_or(&self.codes, |(codes, _)| codes);
        codes[self.place(self.inside(at))]
    }

    /// The label at a voxel; unknown outside the volume, where FreeSurfer reads other memory.
    pub fn at(&self, p: &mut Process, at: [i32; 3]) -> u8 {
        if self.inside(at) == at {
            return self.codes[self.place(at)];
        }
        note_outside(p);
        UNKNOWN
    }

    /// Whether a voxel's value is a label exactly; false outside the volume.
    pub fn is_exactly(&self, label: u8, at: [i32; 3]) -> bool {
        self.inside(at) == at && self.near_exact(at) == label
    }

    /// The labels, a byte each, in the memory's order.
    pub fn codes(&self) -> &[u8] {
        &self.codes
    }

    /// Whether at most one voxel of the window around a voxel has a value that does not round to 0.
    pub fn almost_all_unknown(&self, at: [i32; 3], reach: i32) -> bool {
        let steps = || -reach..=reach;
        let [first, last] = [-reach, reach].map(|by| self.inside(plus(at, [by; 3])));
        let whole = (0..3).all(|a| last[a] - first[a] == 2 * reach);
        let known = |k: usize| match &self.exact {
            None => self.codes[k] != UNKNOWN,
            Some((_, zero)) => !zero[k],
        };
        let mut count = 0;
        for dz in steps() {
            for dy in steps() {
                let row = |dx| self.place(self.inside(plus(at, [dx, dy, dz])));
                count += if whole {
                    let from = row(-reach);
                    (from..=from + 2 * reach as usize)
                        .filter(|&k| known(k))
                        .count()
                } else {
                    steps().filter(|&dx| known(row(dx))).count()
                };
                if count > 1 {
                    return false;
                }
            }
        }
        true
    }

    /// The voxels of each group of labels.
    pub fn sets<const N: usize>(&self, groups: [&[u8]; N]) -> [Bits; N] {
        Bits::groups(self.size, &self.codes, &membership(groups))
    }

    /// The voxels whose value is one of a group's labels exactly.
    pub fn exact_sets<const N: usize>(&self, groups: [&[u8]; N]) -> [Bits; N] {
        let codes = self.exact.as_ref().map_or(&self.codes, |(codes, _)| codes);
        Bits::groups(self.size, codes, &membership(groups))
    }

    /// The first of `most` steps from a voxel at which a label passes, one more when none does.
    pub fn steps(&self, at: [i32; 3], by: Step, most: i32, test: impl Fn(u8) -> bool) -> i32 {
        let there = |n: i32| test(self.near_exact([0, 1, 2].map(|a| at[a] + n * by[a])));
        (1..=most).find(|&n| there(n)).unwrap_or(most + 1)
    }

    /// Whether one of the labels is within `most` steps.
    pub fn within(&self, labels: &[u8], at: [i32; 3], by: Step, most: i32) -> bool {
        self.steps(at, by, most, |l| labels.contains(&l)) <= most
    }

    /// The steps to a structure's edge in a direction: to the first voxel with no voxel of the
    /// structure in the 9 after it; none in `most` steps.
    pub fn to_edge(&self, label: u8, at: [i32; 3], by: Step, most: i32) -> Option<i32> {
        (0..most).find(|&n| {
            let there = [0, 1, 2].map(|a| at[a] + n * by[a]);
            !self.within(&[label], self.inside(there), by, 9)
        })
    }

    pub fn to_superior_edge(&self, label: u8, at: [i32; 3]) -> i32 {
        self.to_edge(label, at, UP, self.size[1]).unwrap_or(-1)
    }

    pub fn to_inferior_edge(&self, label: u8, at: [i32; 3]) -> i32 {
        self.to_edge(label, at, DOWN, self.size[1]).unwrap_or(-1)
    }

    /// (FreeSurfer takes as many steps as the volume has rows, not slices.)
    pub fn to_anterior_edge(&self, label: u8, at: [i32; 3]) -> i32 {
        self.to_edge(label, at, FORWARD, self.size[1]).unwrap_or(-1)
    }

    pub fn to_lateral_edge(&self, label: u8, at: [i32; 3], left: bool) -> i32 {
        let by = [if left { 1 } else { -1 }, 0, 0];
        let width = self.size[0];
        self.to_edge(label, at, by, width).unwrap_or(width)
    }

    /// Whether a voxel of the hippocampus' surroundings is at its medial edge.
    pub fn at_medial_edge(&self, at: [i32; 3], right: usize) -> bool {
        let dx = if right == 1 { 1 } else { -1 };
        let beside = [UNKNOWN, BRAIN_STEM, VENTRAL_DC[right]];
        let further = |n: i32| self.near(plus(at, [n * dx, 0, 0]));
        self.within(&beside, at, [dx, 0, 0], 9)
            && !(5..=10).any(|n| {
                let l = further(n);
                HIPPOCAMPUS.contains(&l) || AMYGDALA.contains(&l)
            })
    }

    /// Whether a voxel of the amygdala has none of its label in the 9 in front of it.
    pub fn at_anterior_edge_of_amygdala(&self, at: [i32; 3]) -> bool {
        let l = self.near(at);
        AMYGDALA.contains(&l) && !self.within(&[l], at, FORWARD, 9)
    }
}

pub fn note_outside(p: &mut Process) {
    p.note(&FS_52, "a label outside the segmentation is unknown");
}

/// The labels of a volume of `int`, all far from what a `float` cannot hold.
fn whole_labels(m: &Mri) -> Option<Vec<u8>> {
    let count = m.vox_per_vol as usize;
    let bytes = m.voxels.as_deref()?.get(..4 * count)?;
    if m.kind != types::INT {
        return None;
    }
    let mut codes = vec![0; count];
    for (codes, bytes) in codes.chunks_mut(1024).zip(bytes.chunks(4096)) {
        let labels = bytes.as_chunks::<4>().0;
        let mut far = false;
        for (code, label) in codes.iter_mut().zip(labels) {
            let label = i32::from_le_bytes(*label);
            far |= label.wrapping_add(1 << 24) as u32 > 1 << 25;
            *code = byte_of(label);
        }
        if far {
            return None;
        }
    }
    Some(codes)
}

fn byte_of(label: i32) -> u8 {
    // (without a branch: many labels at a time)
    let known = label.clamp(0, 256) as u16;
    let known = if known == 256 {
        u16::from(OTHER)
    } else {
        known
    };
    (if label < 0 {
        u16::from(NEGATIVE)
    } else {
        known
    }) as u8
}

fn membership<const N: usize>(groups: [&[u8]; N]) -> [u32; 256] {
    let mut sets = [0; 256];
    for (k, group) in groups.into_iter().enumerate() {
        for &label in group {
            debug_assert!(label != 0);
            sets[usize::from(label)] |= 1 << k;
        }
    }
    sets
}
