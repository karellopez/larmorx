// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! Loops over a whole volume of bytes whose rows, slices and frames follow each other in memory
//! (nearly every volume of recon-all), made on the bytes themselves instead of a call for each
//! voxel (relay 83 of track C): what the loops of `arith`, `mriset` give, for a volume that has no
//! surprise for them.

use larmorx_freesurfer_mri::mri::{MRI_UCHAR, Mri};

/// The first `frames` frames of `m`, when it is such a volume.
pub(crate) fn dense(m: &Mri, frames: i32) -> Option<&[u8]> {
    let n = |v: i32| u64::try_from(v).ok().filter(|&v| v > 0);
    let (w, h, d) = (n(m.vg.width)?, n(m.vg.height)?, n(m.vg.depth)?);
    if m.mtype != MRI_UCHAR
        || m.vox_per_row != w
        || m.vox_per_slice != w.checked_mul(h)?
        || frames > m.nframes
    {
        return None;
    }
    let all = m.vox_per_slice.checked_mul(d)?.checked_mul(n(frames)?)?;
    m.chunk.as_deref()?.get(..usize::try_from(all).ok()?)
}

/// The voxels that hold `label`.
pub(crate) fn count(voxels: &[u8], label: i32) -> i32 {
    let Ok(label) = u8::try_from(label) else {
        return 0;
    };
    let n: usize = voxels
        .chunks(4096)
        .map(|c| c.iter().map(|&b| usize::from(b == label)).sum::<usize>())
        .sum();
    n as i32
}

/// The columns, rows and slices that hold `label` (`[xmin, xmax, ymin, ymax, zmin, zmax]`) in a
/// volume of `w` columns and `h` rows; `None` when no voxel does.
pub(crate) fn extent(voxels: &[u8], w: usize, h: usize, label: i32) -> Option<[i32; 6]> {
    let label = u8::try_from(label).ok()?;
    let mut b: Option<[usize; 6]> = None;
    for (k, row) in voxels.chunks_exact(w).enumerate() {
        // (a whole row at once: most hold none)
        if !row.iter().fold(false, |a, &v| a | (v == label)) {
            continue;
        }
        let first = row.iter().position(|&v| v == label).unwrap_or(0);
        let last = row.iter().rposition(|&v| v == label).unwrap_or(0);
        let (y, z) = (k % h, k / h);
        let b = b.get_or_insert([first, last, y, y, z, z]);
        *b = [
            b[0].min(first),
            b[1].max(last),
            b[2].min(y),
            b[3].max(y),
            b[4].min(z),
            b[5].max(z),
        ];
    }
    b.map(|b| b.map(|v| v as i32))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_and_extents_are_every_voxel_s() {
        let mut seed = 83u64;
        let mut below = |n: u64| {
            seed = seed
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            (seed >> 33) % n
        };
        for (w, h, d) in [(1usize, 1usize, 1usize), (7, 1, 4), (5, 9, 3), (70, 13, 6)] {
            for rare in [1u64, 5, 400, 100_000] {
                let v: Vec<u8> = (0..w * h * d)
                    .map(|_| if below(rare) == 0 { 7 } else { below(5) as u8 })
                    .collect();
                for label in [7, 2, 255, 256, -1] {
                    let (mut n, mut b) = (0, None::<[i32; 6]>);
                    for (i, &x) in v.iter().enumerate() {
                        if i32::from(x) == label {
                            n += 1;
                            let p = [i % w, i / w % h, i / (w * h)].map(|c| c as i32);
                            let e = b.get_or_insert([p[0], p[0], p[1], p[1], p[2], p[2]]);
                            for k in 0..3 {
                                e[2 * k] = e[2 * k].min(p[k]);
                                e[2 * k + 1] = e[2 * k + 1].max(p[k]);
                            }
                        }
                    }
                    assert_eq!(count(&v, label), n, "{w} {h} {d} {rare} {label}");
                    assert_eq!(extent(&v, w, h, label), b, "{w} {h} {d} {rare} {label}");
                }
            }
        }
    }
}
