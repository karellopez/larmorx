// SPDX-License-Identifier: Apache-2.0
//! The corpus callosum divided along its length, and its labels in the segmentation
//! (`specs/mri_cc.md` §4.1, §4.2).

use larmorx_fs_core::maths::Returned;
use larmorx_fs_core::maths::matrix::Matrix;
use larmorx_fs_core::mri::{Mri, types};
use larmorx_fs_core::{Process, Stop};

use super::upright::{Sides, box_of, slab_fits};
use super::{CRASHED, Callosum, FIRST_LABEL, Labels};
use crate::bits::Bits;

/// The label of a fornix.
const FORNIX: i32 = 250;
/// The first label of a callosum in another number of divisions than five, and the last one.
const OTHERS: i32 = 230;
const LAST_LABEL: i32 = 255;
/// How far before its first voxel the callosum is divided.
const BEFORE: f32 = 10.0;

impl Callosum {
    /// Each voxel of the slab by its part of the callosum's length; how many each part has.
    pub fn divide(
        &mut self,
        p: &mut Process,
        (n, thickness): (i32, i32),
        kind: i32,
    ) -> Result<Vec<f32>, Stop> {
        let centre = self.centre.map(|v| p.nint(v));
        let [x, y, z] = centre;
        p.put_out(format!("cc center is found at {x} {y} {z}\n").as_bytes());
        let (means, e) = self.direction(p)?;
        let along = |v: [i32; 3]| {
            let parts = [0, 1, 2].map(|k| (f64::from(v[k]) - means[k]) * e[k]);
            (parts[0] + parts[1] + parts[2]) as f32
        };
        let [w, h, d] = self.size;
        let (mut low, mut high) = (256.0f32, 0.0f32);
        if (0..w).contains(&x) {
            for y in 0..h {
                for z in (0..d).filter(|&z| self.at([x, y, z]) != 0) {
                    let v = along([x, y, z]);
                    low = low.min(v);
                    high = high.max(v);
                }
            }
        }
        slab_fits(p, x, thickness, w)?;
        let part = (high - low + 1.0) / n as f32;
        let mut counts = vec![0.0f32; n.max(0) as usize];
        // (a volume of bytes holds no more than 255)
        let value = |k: i32| match kind {
            types::UCHAR => ((k + 1) * 20 + 10).clamp(0, 255),
            _ => (k + 1) * 20 + 10,
        };
        let first = self.values.len() as i32;
        self.values.extend((-2..n.max(0)).map(value));
        for x in x.saturating_sub(thickness).max(0)..=x.saturating_add(thickness).min(w - 1) {
            for y in 0..h {
                for z in 0..d {
                    let at = [x, y, z];
                    if self.at(at) == 0 {
                        continue;
                    }
                    let v = along(at);
                    if v >= low - BEFORE {
                        // (C's int of a value beyond its own)
                        let k = f64::from(((v - low) / part).floor());
                        let k = if k.abs() < 2_147_483_648.0 {
                            k as i32
                        } else {
                            i32::MIN
                        };
                        let k = k.max(0).min(n - 1).max(-2);
                        if let Some(count) = counts.get_mut(k as usize) {
                            *count += 1.0;
                        }
                        self.set(at, (first + k + 2) as u8);
                    }
                }
            }
        }
        Ok(counts)
    }

    /// The callosum's mean place and its direction from back to front.
    fn direction(&self, p: &mut Process) -> Result<([f64; 3], [f64; 3]), Stop> {
        // (only as large as its voxels need, from the first voxel on: their places stay)
        let ends = self.ends();
        let size = ends.map_or([1; 3], |b| b.map(|[_, last]| last + 1));
        let mut volume = p.mri_alloc(size[0], size[1], size[2], types::UCHAR, 1, true)?;
        let to = volume.voxels.as_deref_mut().unwrap_or_default();
        for z in 0..size[2] {
            for y in 0..size[1] {
                for x in 0..size[0] {
                    let v = self.at([x, y, z]);
                    to[((z * size[1] + y) * size[0] + x) as usize] = v as u8;
                }
            }
        }
        let Returned::New(mut directions) = p.matrix_identity(3, None)? else {
            return Err(CRASHED);
        };
        let mut sizes = [0.0; 3];
        let (_, means) = p.mri_principle_components(&volume, &mut directions, &mut sizes, 1)?;
        p.put_out(b"eigenvectors:\n");
        p.matrix_print(Some(false), Some(&directions), 5);
        let up = |c: i32| directions.at(3, c).abs();
        let mut c = 1;
        for other in [2, 3] {
            if up(other) > up(c) {
                c = other;
            }
        }
        let e = [1, 2, 3].map(|r| directions.at(r, c));
        let e = if e[2] < 0.0 { e.map(|v| -v) } else { e };
        Ok((means, e.map(f64::from)))
    }

    fn ends(&self) -> Option<[[i32; 2]; 3]> {
        let mut set = Bits::none(self.size);
        let [w, h, _] = self.size.map(|n| n.max(1) as usize);
        for (k, _) in self.codes.iter().enumerate().filter(|(_, c)| **c != 0) {
            set.set([k % w, k / w % h, k / w / h].map(|v| v as i32));
        }
        box_of(&set)
    }
}

/// The callosum's labels in the segmentation, and the fornix's.
pub fn label(
    p: &mut Process,
    labels: &mut Labels<'_>,
    callosum: Callosum,
    fornix: Option<Vec<u8>>,
    (back, n, threads): (&Matrix, i32, usize),
) -> Result<Option<Sides>, Stop> {
    let size = callosum.size;
    let values = callosum.values;
    let parts = Sides {
        size,
        bytes: callosum.codes,
    };
    let parts = parts.moved(p, back, threads)?;
    let fornix = match fornix {
        Some(bytes) => Some(Sides { size, bytes }.moved(p, back, threads)?),
        None => None,
    };
    for (k, &code) in parts.bytes.iter().enumerate() {
        let c = values[usize::from(code)];
        if c > 0 {
            let part = (c - 10) / 20 - 1;
            let part = part.min(n - 1).max(0);
            let label = match n {
                5 => FIRST_LABEL + part,
                _ => (OTHERS + part).min(LAST_LABEL),
            };
            labels.set(p, k, label)?;
        } else if fornix.as_ref().is_some_and(|f| f.bytes[k] != 0) {
            labels.set(p, k, FORNIX)?;
        }
    }
    drop(parts);
    fill_gaps(p, labels)?;
    for (label, end) in [(254, 255), (252, 251)] {
        lower_parts(p, labels, label, end)?;
    }
    Ok(fornix)
}

/// White matter with a callosum's label on both sides of its row: the next one's.
fn fill_gaps(p: &mut Process, labels: &mut Labels<'_>) -> Result<(), Stop> {
    let width = labels.size[0].max(1) as usize;
    for start in (0..labels.codes.len()).step_by(width) {
        for k in start + 1..start + width - 1 {
            if matches!(labels.at(k), 2 | 41)
                && let [Some(_), Some(next)] = [k - 1, k + 1].map(|k| labels.callosum_at(k))
            {
                labels.set(p, k, next)?;
            }
        }
    }
    Ok(())
}

/// The parts of a label that lie below its largest one are the callosum's end.
fn lower_parts(p: &mut Process, labels: &mut Labels<'_>, label: i32, end: i32) -> Result<(), Stop> {
    let [w, h, _] = labels.size.map(|n| n.max(1) as usize);
    let mut ends = [[i32::MAX, -1]; 3];
    let voxels: Vec<usize> = (0..labels.codes.len())
        .filter(|&k| labels.callosum_at(k) == Some(label))
        .collect();
    for &k in &voxels {
        for (b, v) in ends.iter_mut().zip([k % w, k / w % h, k / w / h]) {
            *b = [b[0].min(v as i32), b[1].max(v as i32)];
        }
    }
    if voxels.is_empty() {
        return Ok(());
    }
    let size = ends.map(|[a, b]| b - a + 1);
    let mut volume: Mri = p.mri_alloc(size[0], size[1], size[2], types::UCHAR, 1, true)?;
    let to = volume.voxels.as_deref_mut().unwrap_or_default();
    for &k in &voxels {
        let [x, y, z] = [k % w, k / w % h, k / w / h].map(|v| v as i32);
        let [x, y, z] = [x - ends[0][0], y - ends[1][0], z - ends[2][0]];
        to[((z * size[1] + y) * size[0] + x) as usize] = 1;
    }
    let parts = p.mri_segment(&volume, 1.0, 1.0)?.segments;
    if parts.len() < 2 {
        return Ok(());
    }
    let largest =
        (1..parts.len()).fold(0, |m, k| if parts[k].area > parts[m].area { k } else { m });
    let last_row = parts[largest].bounds[3];
    for part in &parts {
        if part.bounds[2] <= last_row {
            continue;
        }
        p.put_out(b"error in mid anterior detected - correcting...\n");
        for v in &part.voxels {
            let [x, y, z] = [0, 1, 2].map(|k| (i32::from(v[k]) + ends[k][0]) as usize);
            labels.set(p, (z * h + y) * w + x, end)?;
        }
    }
    Ok(())
}
