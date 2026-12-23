// SPDX-License-Identifier: Apache-2.0
//! What `mri_segment` does to its segmentation voxel by voxel (`specs/mri_segment.md` §3, steps 5, 6,
//! 9 and 10). A place past the volume's sides is the nearest one in it.

use larmorx_fs_core::mri::Mri;
use larmorx_fs_core::volume::Dst;
use larmorx_fs_core::{Process, Stop};

use super::{WHITE, bytes, bytes_mut, extents};
use crate::text::floats;

/// The part of the voxels around a bright one that have to be white, and their number.
const PART: f32 = 0.33;
const AROUND: f32 = 26.0;
/// The voxels that join two others.
const JOINING: u8 = 230;

/// The number of voxels tested or changed, and its percentage of the volume's.
fn told(p: &mut Process, m: &Mri, n: usize, what: &str) {
    let [w, h, d] = extents(m);
    let all = w.wrapping_mul(h).wrapping_mul(d) as f32;
    let percent = 100.0 * n as f32 / all;
    let line = format!(" {n:8} voxels {what} (%2.2f%%)\n");
    p.put_out(&floats(&line, &[percent]));
}

/// Places in a volume.
#[derive(Clone, Copy)]
struct Grid([i32; 3]);

impl Grid {
    fn of(m: &Mri) -> Grid {
        Grid(extents(m))
    }

    /// The place `[x, y, z]`, kept inside the volume.
    #[inline(always)]
    fn at(self, at: [i32; 3]) -> usize {
        let [w, h, _] = self.0;
        let [x, y, z]: [i32; 3] = std::array::from_fn(|k| at[k].clamp(0, self.0[k] - 1));
        (z as usize * h as usize + y as usize) * w as usize + x as usize
    }

    fn voxel(self, i: usize) -> [i32; 3] {
        let [w, h, _] = self.0.map(|n| n as usize);
        [i % w, i / w % h, i / w / h].map(|c| c as i32)
    }
}

/// Step 5: bright voxels among white ones.
pub(super) fn recover_bright(
    p: &mut Process,
    m: &Mri,
    s: &mut Mri,
    [low, high]: [f32; 2],
    slack: f32,
    _threads: usize,
) {
    let (most, needed) = (high + slack, AROUND * PART);
    p.put_out(b"MRIrecoverBrightWhite()\n");
    let line =
        " wm_low %g\n wm_hi %g\n slack %g\n pct_thresh %g\n intensity_thresh %g\n nvox_thresh %g\n";
    p.put_out(&floats(line, &[low, high, slack, PART, most, needed]));
    let (grid, from) = (Grid::of(m), bytes(m));
    let bright: [bool; 256] = std::array::from_fn(|v| v as f32 > high && v as f32 <= most);
    let white: [bool; 256] = std::array::from_fn(|v| v as f32 >= low && v as f32 <= high);
    let to = bytes_mut(s);
    let (mut tested, mut changed) = (0, 0);
    for (i, &v) in from.iter().enumerate() {
        if !bright[usize::from(v)] || to[i] >= WHITE {
            continue;
        }
        tested += 1;
        let [x, y, z] = grid.voxel(i);
        let around = (0..27).filter(|k| {
            let at = [x + k % 3 - 1, y + k / 3 % 3 - 1, z + k / 9 - 1];
            white[usize::from(from[grid.at(at)])]
        });
        if around.count() as f32 >= needed {
            to[i] = v;
            changed += 1;
        }
    }
    told(p, m, tested, "tested");
    told(p, m, changed, "changed");
}

/// Step 6: voxels of the border from which the brightness rises outwards.
pub(super) fn remove_wrong_direction(
    p: &mut Process,
    s: &mut Mri,
    [low, high]: [f32; 2],
    blur: f32,
    threads: usize,
) -> Result<(), Stop> {
    let line = "MRIremoveWrongDirection() wsize=3, lowthr=%g, hithr=%g\n";
    p.put_out(&floats(line, &[low, high]));
    let line = "  smoothing input volume with sigma = %2.3f\n";
    p.put_out(&floats(line, &[blur]));
    let kernel = p.mri_gaussian_1d(blur, 100)?;
    let smooth = p.mri_convolve_gaussian(s, Dst::New, &kernel, threads)?;
    let smooth = super::made(p, smooth)?;
    let grid = Grid::of(s);
    let among: [bool; 256] = std::array::from_fn(|v| v as f32 >= low && v as f32 <= high);
    let voxels = bytes(s).iter().enumerate();
    let tested: Vec<usize> = voxels
        .filter(|(_, v)| among[usize::from(**v)])
        .map(|(i, _)| i)
        .collect();
    let mut changed = 0;
    for &i in &tested {
        let [x, y, z] = grid.voxel(i);
        if p.mri_voxel_direction(&smooth, (x, y, z), 3)? > 0.0 {
            bytes_mut(s)[i] = 0;
            changed += 1;
        }
    }
    told(p, s, tested.len(), "tested");
    told(p, s, changed, "changed");
    Ok(())
}

/// Step 10: white voxels with fewer than two others beside them, until none is left.
pub(super) fn remove_strands(p: &mut Process, s: &mut Mri) {
    p.put_out(b"MRIremove1dStructures(): max_iter=10000, thresh=2, WM_MIN_VAL=5\n");
    let size = extents(s);
    let grid = Grid::of(s);
    let steps = [1, size[0] as usize, size[0] as usize * size[1] as usize];
    let v = bytes_mut(s);
    let beside = |v: &[u8], i: usize| {
        let at = grid.voxel(i);
        let mut n = 0;
        for k in 0..3 {
            n += u32::from(at[k] > 0 && v[i - steps[k]] >= WHITE);
            n += u32::from(at[k] + 1 < size[k] && v[i + steps[k]] >= WHITE);
        }
        n
    };
    let mut removed = 0;
    // (a pass goes on from the voxels it changed: one behind it is met by the next pass, and what a
    // whole pass would find again is what lies beside a removed voxel)
    let mut left: Vec<usize> = (0..v.len()).filter(|&i| v[i] >= WHITE).collect();
    loop {
        let mut next = Vec::new();
        let mut changed = false;
        for &i in &left {
            if v[i] < WHITE || beside(v, i) >= 2 {
                continue;
            }
            v[i] = 0;
            (removed, changed) = (removed + 1, true);
            let at = grid.voxel(i);
            for k in 0..3 {
                if at[k] > 0 {
                    next.push(i - steps[k]);
                }
                if at[k] + 1 < size[k] {
                    next.push(i + steps[k]);
                }
            }
        }
        if !changed {
            break;
        }
        next.sort_unstable();
        next.dedup();
        left = next;
    }
    let line = format!(" {removed} sparsely connected voxels removed in 1 iterations\n");
    p.put_out(line.as_bytes());
}

/// Step 9: voxels that touch by an edge or a corner alone joined by others.
pub(super) fn join_diagonals(p: &mut Process, s: &mut Mri) {
    let line = format!("MRIfilterMorphology() WM_MIN_VAL={WHITE}, DIAGONAL_FILL={JOINING}\n");
    p.put_out(line.as_bytes());
    let grid = Grid::of(s);
    let v = bytes_mut(s);
    // the 20 neighbours by an edge or a corner
    let steps: Vec<[i32; 3]> = (0..27)
        .map(|k| [k % 3 - 1, k / 3 % 3 - 1, k / 9 - 1])
        .filter(|d| d.iter().filter(|&&c| c != 0).count() > 1)
        .collect();
    let moved = |[x, y, z]: [i32; 3], [a, b, c]: [i32; 3]| [x + a, y + b, z + c];
    // the places between a voxel and a neighbour: along each step that is not 0
    let between = |at: [i32; 3], d: [i32; 3]| {
        (0..3).filter(move |&k| d[k] != 0).map(move |k| {
            let mut to = at;
            to[k] += d[k];
            grid.at(to)
        })
    };
    let alone = |v: &[u8], at: [i32; 3], d: [i32; 3]| between(at, d).all(|i| v[i] < WHITE);
    let mut total = 0;
    loop {
        let mut added = 0;
        for i in 0..v.len() {
            if v[i] < WHITE {
                continue;
            }
            let at = grid.voxel(i);
            for &d in &steps {
                if v[grid.at(moved(at, d))] < WHITE || !alone(v, at, d) {
                    continue;
                }
                for j in between(at, d).collect::<Vec<_>>() {
                    v[j] = JOINING;
                    let to = grid.voxel(j);
                    let wrong = steps
                        .iter()
                        .any(|&e| v[grid.at(moved(to, e))] > 0 && alone(v, to, e));
                    if wrong {
                        v[j] = 0;
                    } else {
                        added += 1;
                    }
                }
            }
        }
        if added == 0 {
            break;
        }
        total += added;
    }
    p.put_err(format!("{total} diagonally connected voxels added...\n").as_bytes());
}
