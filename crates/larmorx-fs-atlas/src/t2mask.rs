// SPDX-License-Identifier: Apache-2.0
//! The atlas programs' T2 mask (`specs/freesurfer-filter.md` §37: `-t2mask`, `-amask`): the input's
//! voxels that a T2 image shows to be outside the brain set to 0. The volumes are kept as bytes, 0 or
//! 1, whatever the T2's type; a change of a neighbourhood is three passes over rows.

use larmorx_core::defects::{FS_334, FS_338, FS_615};
use larmorx_fs_core::mri::types;
use larmorx_fs_core::mri::volume::Mri;
use larmorx_fs_core::process::codes;
use larmorx_fs_core::{Process, Stop};
use rayon::prelude::*;

use crate::em::intensity::values;

/// How often the mask grows into the bright voxels outside the brain.
const PASSES: usize = 5;

/// A volume of 0 and 1.
#[derive(Clone)]
struct Bits {
    v: Vec<u8>,
    dims: [usize; 3],
}

impl Bits {
    fn of(m: &Mri, inside: impl Fn(f32) -> bool + Sync) -> Bits {
        let v = values(m).into_par_iter().map(|v| u8::from(inside(v)));
        let g = &m.geom;
        Bits {
            v: v.collect(),
            dims: [g.width, g.height, g.depth].map(|v| v.max(0) as usize),
        }
    }

    /// Each voxel the largest (`grow`) or the smallest value of its 3 x 3 x 3 neighbourhood within the
    /// volume.
    fn neighbourhood(&mut self, grow: bool) {
        let pick = |a: u8, b: u8| if grow { a.max(b) } else { a.min(b) };
        let [w, h, _] = self.dims;
        let plane = w * h;
        if self.v.is_empty() {
            return;
        }
        // along x and y within each slice
        self.v.par_chunks_mut(plane).for_each(|slice| {
            for row in slice.chunks_mut(w) {
                let mut before = row[0];
                for x in 0..w {
                    let here = row[x];
                    let after = if x + 1 < w { row[x + 1] } else { here };
                    row[x] = pick(pick(before, here), after);
                    before = here;
                }
            }
            along(slice, w, h, &pick);
        });
        let depth = self.dims[2];
        // along z: the slices as rows of one plane
        let old = self.v.clone();
        self.v
            .par_chunks_mut(plane)
            .enumerate()
            .for_each(|(z, out)| {
                for near in [z.checked_sub(1), Some(z + 1).filter(|&z| z < depth)] {
                    let Some(near) = near else { continue };
                    let other = &old[near * plane..(near + 1) * plane];
                    out.iter_mut()
                        .zip(other)
                        .for_each(|(a, &b)| *a = pick(*a, b));
                }
            });
    }

    /// The largest region joined by faces alone.
    fn largest(&mut self, p: &mut Process) -> Result<(), Stop> {
        let [w, h, d] = self.dims.map(|v| v as i32);
        let mut m = p.mri_alloc(w, h, d, types::UCHAR, 1, true)?;
        m.voxels = Some(std::mem::take(&mut self.v));
        p.largest_component_6(&mut m, rayon::current_num_threads())?;
        self.v = m.voxels.unwrap_or_default();
        self.v.iter_mut().for_each(|v| *v = u8::from(*v != 0));
        Ok(())
    }

    fn inverted(mut self) -> Bits {
        self.v.iter_mut().for_each(|v| *v ^= 1);
        self
    }
}

/// The bytes of a voxel that holds 1.
fn one_as(kind: i32) -> &'static [u8] {
    match kind {
        types::SHORT | types::USHRT => &[1, 0],
        types::INT => &[1, 0, 0, 0],
        types::FLOAT => &[0, 0, 0x80, 0x3f],
        _ => &[1],
    }
}

/// Each row of a slice picked with the rows before and after it.
fn along(slice: &mut [u8], w: usize, h: usize, pick: &impl Fn(u8, u8) -> u8) {
    let mut before = slice[..w].to_vec();
    let mut here = vec![0; w];
    for y in 0..h {
        here.copy_from_slice(&slice[y * w..(y + 1) * w]);
        for x in 0..w {
            let after = if y + 1 < h {
                slice[(y + 1) * w + x]
            } else {
                here[x]
            };
            slice[y * w + x] = pick(pick(before[x], here[x]), after);
        }
        std::mem::swap(&mut before, &mut here);
    }
}

/// `mask` opened: `n` times the smallest value around each voxel, then `n` times the largest.
fn open(p: &mut Process, mask: &mut Bits, n: usize) {
    let before = mask.v.clone();
    for _ in 0..n {
        mask.neighbourhood(false);
    }
    // the box the first dilation writes, a voxel wider than what is left of the mask
    let [w, h, _] = mask.dims;
    let (mut lo, mut hi) = ([usize::MAX; 3], [0; 3]);
    for (r, row) in mask.v.chunks(w.max(1)).enumerate() {
        let Some(first) = row.iter().position(|&v| v != 0) else {
            continue;
        };
        let last = row.iter().rposition(|&v| v != 0).unwrap_or(first);
        for (a, (from, to)) in [(first, last), (r % h, r % h), (r / h, r / h)]
            .into_iter()
            .enumerate()
        {
            lo[a] = lo[a].min(from.saturating_sub(1));
            hi[a] = hi[a].max(to + 1);
        }
    }
    mask.neighbourhood(true);
    let outside = |o: usize| {
        let at = [o % w, o / w % h, o / w / h];
        (0..3).any(|a| at[a] < lo[a] || at[a] > hi[a])
    };
    let left: Vec<usize> = (0..before.len())
        .filter(|&o| before[o] != 0 && outside(o))
        .collect();
    if !left.is_empty() {
        p.note(
            &FS_338,
            "the T2 mask's dark voxels opened (FreeSurfer keeps those outside the eroded ones' box)",
        );
        if p.mode().reproduce() {
            for o in left {
                mask.v[o] = before[o];
            }
        }
    }
    for _ in 1..n {
        mask.neighbourhood(true);
    }
}

/// The voxels of `input` outside the brain set to 0: where the T2 is dark (below `thresh`) outside the
/// brain (`aparc`: a segmentation), and the bright voxels beside such, five times. Without a
/// segmentation the largest dark region alone counts, and FreeSurfer crashes (FS-615): the exit status
/// then. `tells`: the mask says that it was used.
pub fn mask(
    p: &mut Process,
    input: &mut Mri,
    t2: &Mri,
    aparc: Option<&Mri>,
    thresh: f64,
    tells: bool,
) -> Result<Option<i32>, Stop> {
    let mut dark = Bits::of(t2, |v| f64::from(v) < thresh);
    let far = match aparc {
        Some(a) => {
            let mut brain = Bits::of(a, |v| v >= 1.0 || v.is_nan());
            brain.neighbourhood(true);
            let mut outside = brain.inverted();
            outside.largest(p)?;
            if outside.dims != dark.dims {
                p.errno = 0;
                p.error_printf(codes::BAD_PARM, b"MRIcheckVolDims: dimension mismatch");
                return Ok(Some(larmorx_fs_core::messages::exit_status(
                    codes::BAD_PARM,
                )));
            }
            dark.v
                .iter_mut()
                .zip(&outside.v)
                .for_each(|(a, &b)| *a &= b);
            open(p, &mut dark, 3);
            Some(outside)
        }
        None => {
            dark.largest(p)?;
            p.note(
                &FS_615,
                "a T2 mask without a segmentation: no voxel is too near to the brain",
            );
            None
        }
    };
    let mut kept = dark.inverted();
    // (the crash is at the first voxel that the dark region leaves)
    let without = far.is_none() && p.mode().reproduce();
    if without && kept.v.iter().any(|&v| v != 0) {
        p.flush();
        return Ok(Some(139));
    }
    let bright = Bits::of(t2, |v| v >= thresh as f32);
    let [w, h, d] = kept.dims;
    let plane = w * h;
    // whether the neighbour at voxel `x` of the row that begins at `row` is erased
    let bytes = if t2.kind == types::UCHAR {
        None
    } else {
        p.note(
            &FS_334,
            "the neighbours of a T2 mask made from a volume that is not of bytes",
        );
        p.mode().reproduce().then(|| one_as(t2.kind))
    };
    let erased = |old: &[u8], row: usize, x: usize| match bytes {
        None => old[row + x] == 0,
        // (byte `x` of the row, whatever its voxels' size)
        Some(one) => old[row + x / one.len()] == 0 || one[x % one.len()] == 0,
    };
    let mut removed = 0usize;
    for _ in 0..PASSES {
        let old = kept.v.clone();
        removed += kept
            .v
            .par_chunks_mut(plane.max(1))
            .enumerate()
            .map(|(z, out)| {
                let mut n = 0;
                for y in 0..h {
                    for x in 0..w {
                        let o = (z * h + y) * w + x;
                        if old[o] == 0
                            || bright.v[o] == 0
                            || far.as_ref().is_some_and(|f| f.v[o] == 0)
                        {
                            continue;
                        }
                        let row = o - x;
                        let beside = (x > 0 && erased(&old, row, x - 1))
                            || (x + 1 < w && erased(&old, row, x + 1))
                            || (y > 0 && erased(&old, row - w, x))
                            || (y + 1 < h && erased(&old, row + w, x))
                            || (z > 0 && erased(&old, row - plane, x))
                            || (z + 1 < d && erased(&old, row + plane, x));
                        if beside {
                            out[y * w + x] = 0;
                            n += 1;
                        }
                    }
                }
                n
            })
            .sum::<usize>();
        p.put_out(format!("{removed} T2-bright exterior voxels removed\n").as_bytes());
    }
    if tells {
        p.put_out(b"MRImask(): AllowDiffGeom = 1\n");
    }
    if without {
        p.flush();
        p.errno = 0;
        p.error_printf(codes::BAD_PARM, b"MRIfree: null pointer\n");
    }
    let size = input.bytes_per_vox as usize;
    if let Some(v) = input.voxels.as_deref_mut() {
        for (v, &k) in v.chunks_mut(size.max(1)).zip(&kept.v) {
            if k == 0 {
                v.fill(0);
            }
        }
    }
    Ok(None)
}
