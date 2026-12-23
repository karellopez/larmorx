// SPDX-License-Identifier: Apache-2.0
//! The white matter being edited: a volume of bytes, and which of its voxels are on.

use larmorx_core::defects::FS_1236;
use larmorx_fs_core::Process;

use super::head::note_outside;
use crate::bits::{Bits, Step, plus};

/// The smallest value of white matter, and the value of what the program turns on.
pub const ON: u8 = 5;
pub const FILLED: u8 = 250;

/// A volume's bytes with its extents.
pub struct Bytes<'a> {
    pub size: [i32; 3],
    pub voxels: &'a mut [u8],
    /// Whether a column outside a row is the memory's next voxel (FreeSurfer's), or the row's last.
    next_row: bool,
}

impl<'a> Bytes<'a> {
    pub fn new(p: &Process, size: [i32; 3], voxels: &'a mut [u8]) -> Self {
        let next_row = p.mode().reproduce();
        Bytes {
            size,
            voxels,
            next_row,
        }
    }

    /// A voxel's place; none outside the slices and rows, where FreeSurfer reads other memory.
    pub fn place(&self, p: &mut Process, [x, y, z]: [i32; 3]) -> Option<usize> {
        let [w, h, d] = self.size;
        let rows = (0..h).contains(&y) && (0..d).contains(&z);
        if rows && (0..w).contains(&x) {
            return Some((x + w * (y + h * z)) as usize);
        }
        p.note(
            &FS_1236,
            "0 is read there and nothing written; beside a row, its last voxel (FreeSurfer's next one with reproduce)",
        );
        if !rows {
            return None;
        }
        let x = if self.next_row { x } else { x.clamp(0, w - 1) };
        let k = i64::from(x) + i64::from(w) * i64::from(y + h * z);
        usize::try_from(k).ok().filter(|&k| k < self.voxels.len())
    }

    /// The value at a voxel, 0 outside.
    pub fn at(&self, p: &mut Process, at: [i32; 3]) -> u8 {
        self.place(p, at).map_or(0, |k| self.voxels[k])
    }

    /// The nearest voxel of the volume.
    pub fn inside(&self, at: [i32; 3]) -> [i32; 3] {
        std::array::from_fn(|a| at[a].clamp(0, self.size[a] - 1))
    }
}

pub struct White<'a> {
    pub bytes: Bytes<'a>,
    pub on: Bits,
}

impl<'a> White<'a> {
    pub fn new(bytes: Bytes<'a>) -> Self {
        let on = Bits::of(bytes.size, bytes.voxels, |v| v >= ON);
        White { bytes, on }
    }

    pub fn is_on(&self, p: &mut Process, at: [i32; 3]) -> bool {
        self.bytes.at(p, at) >= ON
    }

    pub fn put(&mut self, p: &mut Process, at: [i32; 3], value: u8) {
        if let Some(k) = self.bytes.place(p, at) {
            self.bytes.voxels[k] = value;
            let [w, h, _] = self.bytes.size.map(|n| n as usize);
            let at = [k % w, k / w % h, k / w / h].map(|n| n as i32);
            if value >= ON {
                self.on.set(at);
            } else {
                self.on.clear(at);
            }
        }
    }

    /// The first of `most` steps at which the white matter is on (or off), one more when none is.
    pub fn steps(&self, at: [i32; 3], by: Step, most: i32, on: bool) -> i32 {
        let there = |n: i32| {
            let there = self.bytes.inside([0, 1, 2].map(|a| at[a] + n * by[a]));
            self.on.has(there) == on
        };
        (1..=most).find(|&n| there(n)).unwrap_or(most + 1)
    }

    /// Whether the white matter is on within `most` steps.
    pub fn on_within(&self, at: [i32; 3], by: Step, most: i32) -> bool {
        self.steps(at, by, most, true) <= most
    }

    /// How many voxels of the window of a voxel and its 26 neighbours are on by the input, not by an edit.
    pub fn on_before_around(&self, at: [i32; 3]) -> usize {
        let mut count = 0;
        for dz in -1..=1 {
            for dy in -1..=1 {
                for dx in -1..=1 {
                    let [x, y, z] = self.bytes.inside(plus(at, [dx, dy, dz]));
                    let [w, h, _] = self.bytes.size;
                    let v = self.bytes.voxels[(x + w * (y + h * z)) as usize];
                    count += usize::from(v >= ON && v != FILLED);
                }
            }
        }
        count
    }
}

/// A white matter larger than its segmentation: every edit then asks for labels it does not have.
pub fn check_extents(p: &mut Process, white: [i32; 3], labels: [i32; 3]) {
    if (0..3).any(|a| white[a] > labels[a]) {
        note_outside(p);
    }
}
