// SPDX-License-Identifier: Apache-2.0
//! The corpus callosum in the volume made upright (`specs/mri_cc.md` §2.3, §2.4, §2.6): the white
//! matter of one side that touches the other's, the slab around its best slice, without the fornix.

use larmorx_core::defects::{FS_53, FS_1201, FS_1215};
use larmorx_fs_core::maths::matrix::Matrix;
use larmorx_fs_core::mri::types;
use larmorx_fs_core::process::codes;
use larmorx_fs_core::{Process, Stop};
use rayon::prelude::*;

use super::fornix::{Slice, largest_of, taken_off};
use super::{Callosum, failed};
use crate::bits::Bits;
use crate::mri_fill::moved::Moved;

/// The left and the right white matter, as the bytes here have them.
pub const LEFT: u8 = 1;
pub const RIGHT: u8 = 2;
/// The columns that FreeSurfer's table of slices holds.
const TABLE: i32 = 500;
/// The callosum's value once it is closed.
const CLOSED: i32 = 100;

/// White matter's sides as bytes on a grid.
pub struct Sides {
    pub size: [i32; 3],
    pub bytes: Vec<u8>,
}

impl Sides {
    /// The first and last column, row and slice with any.
    fn within(&self) -> [[i32; 2]; 3] {
        let [w, h, _] = self.size.map(|n| n.max(1) as usize);
        let mut out = [[i32::MAX, -1]; 3];
        for (r, row) in self.bytes.chunks(w).enumerate() {
            let Some(first) = row.iter().position(|&v| v != 0) else {
                continue;
            };
            let last = row.iter().rposition(|&v| v != 0).unwrap_or(first);
            for (k, [a, b]) in [[first, last], [r % h; 2], [r / h; 2]]
                .into_iter()
                .enumerate()
            {
                out[k] = [out[k][0].min(a as i32), out[k][1].max(b as i32)];
            }
        }
        out
    }

    /// Moved onto the same grid by a transform, each voxel the nearest one.
    pub fn moved(&self, p: &mut Process, by: &Matrix, threads: usize) -> Result<Sides, Stop> {
        let mut bytes = vec![0; self.bytes.len()];
        let source = p.mri_alloc(1, 1, 1, types::UCHAR, 1, true)?;
        let Some(moved) = Moved::new(p, &source, Some(by))? else {
            return Ok(Sides {
                size: self.size,
                bytes,
            });
        };
        let [w, h, _] = self.size.map(|n| n.max(1) as usize);
        let within = self.within();
        let rows = bytes.par_chunks_mut(w).enumerate();
        crate::segmentation::parallel(threads, || {
            rows.for_each(|(r, row)| {
                let at = [(r % h) as i32, (r / h) as i32];
                moved.nearest_row(&self.bytes, self.size, within, at, row);
            });
        });
        Ok(Sides {
            size: self.size,
            bytes,
        })
    }
}

/// A sagittal plane of a set of voxels.
fn plane_of(set: &Bits, x: i32, value: i32) -> Slice {
    let [_, h, d] = set.size;
    let mut out = Slice::new(d, h);
    for y in 0..h {
        for z in 0..d {
            if set.has([x, y, z]) {
                out.voxels[(y * d + z) as usize] = value;
            }
        }
    }
    out
}

/// The most callosum voxels in one slice, and what grows from them there.
fn slab(sides: [&Bits; 2], x: i32, thickness: i32) -> Bits {
    let size = sides[0].size;
    let [_, h, d] = size;
    let mut touching = sides[0].near(1);
    touching.meet(sides[1]);
    let mut other = sides[1].near(1);
    other.meet(sides[0]);
    touching.join(&other);
    let white = |x: i32, y: i32, z: i32| {
        (0..size[0]).contains(&x) && sides.iter().any(|s| s.has([x, y, z]))
    };
    let at = |y: i32, z: i32| (y * d + z) as usize;
    let mut slice = plane_of(&touching, x, 1).voxels;
    let near = |slice: &[i32], y: i32, z: i32| -> i32 {
        // (a voxel past an edge is the one at the edge)
        let rows = [y - 1, y, y + 1].map(|y| y.clamp(0, h - 1));
        let slices = [z - 1, z, z + 1].map(|z| z.clamp(0, d - 1));
        rows.iter()
            .map(|&y| slices.iter().map(|&z| slice[at(y, z)]).sum::<i32>())
            .sum()
    };
    loop {
        let mut more = false;
        for y in 0..h {
            for z in 0..d {
                if slice[at(y, z)] == 0 && white(x, y, z) && near(&slice, y, z) > 1 {
                    slice[at(y, z)] = 1;
                    more = true;
                }
            }
        }
        if !more {
            break;
        }
    }
    let mut out = Bits::none(size);
    let mut put = |x: i32, slice: &[i32]| {
        if !(0..size[0]).contains(&x) {
            return;
        }
        for y in 0..h {
            for z in (0..d).filter(|&z| slice[at(y, z)] != 0) {
                out.set([x, y, z]);
            }
        }
    };
    put(x, &slice);
    // each slice from the one before it, on both sides
    let mut last = [slice.clone(), slice];
    for step in 1..=thickness {
        for (slice, x) in last.iter_mut().zip([x + step, x - step]) {
            let mut next = vec![0; slice.len()];
            for y in 0..h {
                for z in 0..d {
                    if white(x, y, z) && near(slice, y, z) > 0 {
                        next[at(y, z)] = 1;
                    }
                }
            }
            put(x, &next);
            *slice = next;
        }
    }
    out
}

/// What is found: the callosum, and the fornix with it where that is asked for.
pub struct Found {
    pub callosum: Callosum,
    pub fornix: Option<Bits>,
    /// The callosum's middle column.
    pub column: i32,
}

/// The callosum of the upright white matter; `y0`, `z0` the plane's row and slice.
pub fn callosum(
    p: &mut Process,
    sides: &Sides,
    [y0, z0]: [i32; 2],
    thickness: i32,
    (fornix, threads): (bool, usize),
) -> Result<Found, Stop> {
    let mut sets = [0u32; 256];
    sets[usize::from(LEFT)] = 1;
    sets[usize::from(RIGHT)] = 2;
    let [left, right] = Bits::groups::<2>(sides.size, &sides.bytes, &sets);
    let first = box_of(&left).map_or(sides.size[0], |b| b[0][0]);
    let last = box_of(&right).map_or(0, |b| b[0][1]);
    if first > last {
        let text = b"no WM voxels found with norm > 40 -- check skull stripping\n";
        return Err(failed(p, codes::UNSUPPORTED, text));
    }
    let [first, last] = [first.min(last) - 1, first.max(last) + 1];
    let text = format!("updating x range to be [{first}, {last}] in xformed coordinates\n");
    p.put_out(text.as_bytes());
    if last - first > TABLE - 1 {
        p.note(&FS_1201, "an error");
        let text = format!(
            "{} slices between the hemispheres' extents, more than its table of {TABLE} (FreeSurfer writes past it here)\n",
            last - first + 1
        );
        return Err(failed(p, codes::BAD_PARM, text.as_bytes()));
    }
    // how many voxels of either side touch the other's in each column
    let mut counts = vec![0u32; (last - first + 1) as usize];
    for [a, b] in [[&left, &right], [&right, &left]] {
        let mut touching = b.near(1);
        touching.meet(a);
        let width = sides.size[0];
        for k in touching.places() {
            let x = k as i32 % width;
            if let Some(n) = counts.get_mut((x - first) as usize) {
                *n += 1;
            }
        }
    }
    let most = counts.iter().max().copied().unwrap_or(0);
    let best = counts.iter().position(|&n| n == most).unwrap_or(0) as i32;
    let best = if most == 0 { first } else { first + best };
    p.put_out(format!("best xformed slice {best}\n").as_bytes());
    slab_fits(p, best, thickness, sides.size[0])?;
    let whole = slab([&left, &right], best, thickness);
    // the parts of it that lie within a few voxels of each other are one: the largest one
    let kept = {
        let mut out = Bits::none(whole.size);
        if let Some((volume, corner)) = cropped(p, &whole.near(4))? {
            for v in largest_of(p, &volume)? {
                out.set([0, 1, 2].map(|k| v[k] + corner[k]));
            }
        }
        out.meet(&whole);
        out
    };
    // the fornix off each slice of the slab
    let mut cut = Bits::none(kept.size);
    let [w, h, d] = kept.size;
    for x in best - thickness..=best + thickness {
        if !(0..w).contains(&x) {
            continue;
        }
        let slice = taken_off(p, &plane_of(&kept, x, 128))?;
        for y in 0..h {
            for z in 0..d {
                if slice.voxels[(y * d + z) as usize] != 0 {
                    cut.set([x, y, z]);
                }
            }
        }
    }
    let fornix = fornix.then(|| {
        let mut rest = kept;
        rest.leave_out(&cut);
        rest
    });
    let closed = cut.near(1).inner(1, threads);
    // (FreeSurfer's next step, dark white matter added back, and its search of the callosum's thickest
    // place ask for voxels of 128 where the closed ones hold 100: they change nothing)
    let mut callosum = Callosum::new(sides.size, CLOSED);
    callosum.put(&closed);
    callosum.centre = [best, y0, z0].map(f64::from);
    Ok(Found {
        callosum,
        fornix,
        column: best,
    })
}

/// The slab inside the volume's columns, or the end (FS-1215).
pub fn slab_fits(p: &mut Process, x: i32, thickness: i32, width: i32) -> Result<(), Stop> {
    if x.wrapping_add(thickness) < width {
        return Ok(());
    }
    if p.mode().reproduce() {
        // (FreeSurfer's slab goes on in the next rows, and past the last one out of the volume)
        p.note(&FS_1215, "only the volume's own columns");
        p.note(&FS_53, "a slab past the volume's columns");
        return Ok(());
    }
    p.note(&FS_1215, "an error");
    let text = format!(
        "the callosum's slab (column {x}, half thickness {thickness}: -t) reaches past the volume's last column {}\n",
        width - 1
    );
    Err(failed(p, codes::BAD_PARM, text.as_bytes()))
}

/// The first and last column, row and slice of a set.
pub fn box_of(set: &Bits) -> Option<[[i32; 2]; 3]> {
    let [rows, slices] = set.rows()?;
    let mut columns = [i32::MAX, -1];
    for z in slices[0]..=slices[1] {
        for y in rows[0]..=rows[1] {
            if let Some([a, b]) = set.columns(y, z) {
                columns = [columns[0].min(a), columns[1].max(b)];
            }
        }
    }
    Some([columns, rows, slices])
}

/// The box of a set as a volume of bytes, with its first voxel.
fn cropped(
    p: &mut Process,
    set: &Bits,
) -> Result<Option<(larmorx_fs_core::mri::Mri, [i32; 3])>, Stop> {
    let Some(ends) = box_of(set) else {
        return Ok(None);
    };
    let [w, h, d] = ends.map(|[a, b]| b - a + 1);
    let mut out = p.mri_alloc(w, h, d, types::UCHAR, 1, true)?;
    let to = out.voxels.as_deref_mut().unwrap_or_default();
    let corner = ends.map(|e| e[0]);
    for z in 0..d {
        for y in 0..h {
            for x in 0..w {
                let is = set.has([x + corner[0], y + corner[1], z + corner[2]]);
                to[((z * h + y) * w + x) as usize] = u8::from(is);
            }
        }
    }
    Ok(Some((out, corner)))
}
