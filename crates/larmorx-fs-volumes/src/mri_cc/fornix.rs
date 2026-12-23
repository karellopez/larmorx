// SPDX-License-Identifier: Apache-2.0
//! The fornix taken off a sagittal slice of the corpus callosum (`specs/mri_cc.md` §2.5).

use larmorx_core::defects::FS_1202;
use larmorx_fs_core::mri::{Mri, types};
use larmorx_fs_core::{Process, Stop};

/// The callosum's value.
const CALLOSUM: i32 = 128;
/// A second run of voxels down a column, and one that is the fornix's.
const SECOND: i32 = 32;
const FORNIX: i32 = 96;

/// A sagittal slice: the volume's slices are its columns.
#[derive(Clone)]
pub struct Slice {
    pub width: i32,
    pub height: i32,
    pub voxels: Vec<i32>,
}

impl Slice {
    pub fn new(width: i32, height: i32) -> Slice {
        let voxels = vec![0; (width.max(0) * height.max(0)) as usize];
        Slice {
            width,
            height,
            voxels,
        }
    }

    fn at(&self, x: i32, y: i32) -> i32 {
        self.voxels[(y * self.width + x) as usize]
    }

    fn set(&mut self, x: i32, y: i32, v: i32) {
        self.voxels[(y * self.width + x) as usize] = v;
    }

    /// Whether the value lies in the column at the row, no column outside the slice.
    fn holds(&self, x: i32, y: i32, v: i32) -> bool {
        (0..self.width).contains(&x) && self.at(x, y) == v
    }

    /// Whether a voxel or one of its 8 neighbours has the value.
    fn near(&self, x: i32, y: i32, v: i32) -> bool {
        let columns = (x - 1).max(0)..=(x + 1).min(self.width - 1);
        let rows = (y - 1).max(0)..=(y + 1).min(self.height - 1);
        rows.into_iter()
            .any(|y| columns.clone().any(|x| self.at(x, y) == v))
    }
}

/// The first and the last row, from `from` up to the first one, that hold the callosum.
fn rows_up(e: &Slice, x: i32, from: i32) -> (i32, i32) {
    let mut on = (0..=from).rev().filter(|&y| e.at(x, y) == CALLOSUM);
    let first = on.next().unwrap_or(-1);
    (first, on.last().unwrap_or(first))
}

/// The slice without its fornix.
pub fn taken_off(p: &mut Process, slice: &Slice) -> Result<Slice, Stop> {
    let (w, h) = (slice.width, slice.height);
    let columns = (0..w).filter(|&x| (0..h).any(|y| slice.at(x, y) > 0));
    let (first, last) = columns.fold((w - 1, 0), |(a, b), x| (a.min(x), b.max(x)));
    let bottom = (0..h)
        .rev()
        .find(|&y| (0..w).any(|x| slice.at(x, y) > 0))
        .unwrap_or(0);
    let mut e = slice.clone();
    // the runs after the first one down each column
    for x in first..=last {
        let mut runs = 0;
        let mut before = 0;
        for y in 0..h {
            let v = slice.at(x, y);
            runs += i32::from(v != 0 && before == 0);
            before = v;
            if v != 0 && runs > 1 {
                e.set(x, y, SECOND);
            }
        }
    }
    // what is joined to the last columns, as far as a third from the first
    let mut joined = Slice::new(w, h);
    for x in (last - 1).max(0)..=last {
        for y in (0..h).filter(|&y| slice.at(x, y) != 0) {
            joined.set(x, y, CALLOSUM);
        }
    }
    for x in (last - 2 * (last - first) / 3..=last - 2).rev() {
        loop {
            let mut more = false;
            for y in 0..h {
                if e.at(x, y) != 0 && joined.at(x, y) != CALLOSUM && joined.near(x, y, CALLOSUM) {
                    joined.set(x, y, CALLOSUM);
                    more = true;
                }
            }
            if !more {
                break;
            }
        }
    }
    for (a, b) in e.voxels.iter_mut().zip(&mut joined.voxels) {
        if *a == CALLOSUM {
            *b = CALLOSUM;
        }
        if *b == CALLOSUM {
            *a = CALLOSUM;
        }
    }
    // a second run far from it is the fornix, and what touches that
    let mut seconds: Vec<[i32; 2]> = Vec::new();
    for x in first..=last {
        for y in 0..h {
            if e.at(x, y) == SECOND {
                if (x - 3..=x + 3).any(|c| joined.holds(c, y, CALLOSUM)) {
                    seconds.push([x, y]);
                } else {
                    e.set(x, y, FORNIX);
                }
            }
        }
    }
    for [x, y] in seconds {
        let v = if e.near(x, y, FORNIX) {
            FORNIX
        } else {
            CALLOSUM
        };
        e.set(x, y, v);
    }
    for x in first..=last {
        for y in (bottom - 10).max(0)..=bottom {
            if e.at(x, y) == FORNIX && (1..=3).all(|k| e.holds(x - k, y, CALLOSUM)) {
                e.set(x, y, CALLOSUM);
            }
        }
    }
    thin(p, slice, &mut e, [first, last])?;
    e.voxels.iter_mut().for_each(|v| {
        if *v == FORNIX {
            *v = 0;
        }
    });
    largest(p, slice, &e)
}

/// The columns before the fornix made no thicker than the callosum above it.
fn thin(
    p: &mut Process,
    slice: &Slice,
    e: &mut Slice,
    [first, last]: [i32; 2],
) -> Result<(), Stop> {
    let (w, h) = (e.width, e.height);
    let mut start = w - 1;
    let (mut sum, mut squares, mut count) = (0.0f64, 0.0f64, 0);
    for x in first..=last {
        let meets = |y: &i32| slice.at(x, *y) == CALLOSUM && e.at(x, *y) == FORNIX;
        let Some(y) = (0..h).find(meets) else {
            continue;
        };
        start = start.min(x);
        let (low, high) = rows_up(e, x, y);
        let thickness = f64::from(low - high + 1);
        sum += thickness;
        squares += thickness * thickness;
        count += 1;
    }
    if count == 0 {
        p.put_out(b"WARNING: min_x_fornix not set\n");
    } else {
        p.put_out(format!("min_x_fornix = {start}\n").as_bytes());
    }
    let mean = sum / f64::from(count);
    let spread = (squares / f64::from(count) - mean * mean).sqrt();
    let limit = (mean + 3.0 * spread).ceil();
    let known = !limit.is_nan();
    let limit = if known { limit as i32 } else { i32::MIN };
    let mut erased = false;
    for x in (start - 3).max(0)..=start {
        let (low, high) = rows_up(e, x, h - 1);
        if low.wrapping_sub(high).wrapping_add(1) < limit {
            continue;
        }
        let off = (0..low).rev().find(|&y| e.at(x, y) != CALLOSUM);
        let from = match off {
            Some(off) if off > high => off,
            _ => high.wrapping_add(limit).wrapping_sub(1),
        };
        for y in from.max(0)..h {
            if e.at(x, y) == CALLOSUM {
                erased = true;
                if known || p.mode().reproduce() {
                    e.set(x, y, FORNIX);
                }
            }
        }
    }
    if !known && erased {
        let what = match p.mode().reproduce() {
            true => "FreeSurfer's cut",
            false => "nothing taken off the slice",
        };
        p.note(&FS_1202, what);
    }
    Ok(())
}

/// The slice's voxels of the largest part of `e`.
fn largest(p: &mut Process, slice: &Slice, e: &Slice) -> Result<Slice, Stop> {
    let mut volume = p.mri_alloc(e.width, e.height, 1, types::UCHAR, 1, true)?;
    let voxels = volume.voxels.as_deref_mut().unwrap_or_default();
    for (to, &v) in voxels.iter_mut().zip(&e.voxels) {
        *to = v as u8;
    }
    let mut out = Slice::new(e.width, e.height);
    for [x, y, _] in largest_of(p, &volume)? {
        out.set(x, y, slice.at(x, y));
    }
    Ok(out)
}

/// The voxels of a volume's largest part of values from 1 to 255.
pub fn largest_of(p: &mut Process, volume: &Mri) -> Result<Vec<[i32; 3]>, Stop> {
    let parts = p.mri_segment(volume, 1.0, 255.0)?;
    let mut most = None::<usize>;
    for (k, s) in parts.segments.iter().enumerate() {
        if most.is_none_or(|m| s.area > parts.segments[m].area) {
            most = Some(k);
        }
    }
    let voxels = most.map(|k| &parts.segments[k].voxels);
    Ok(voxels
        .into_iter()
        .flatten()
        .map(|v| v.map(i32::from))
        .collect())
}
