// SPDX-License-Identifier: Apache-2.0
//! The islands and the holes of a volume (`specs/freesurfer-filter.md` §19): its clusters of voxels
//! joined by faces, the largest kept. The clusters are found in one pass through the memory.

use larmorx_fs_core::mri::{Mri, types};
use larmorx_fs_core::{Process, Stop};

use crate::text::doubles;
use crate::voxels::{PIECE, frame, store};

/// No cluster.
const NONE: u32 = u32::MAX;

/// Each voxel's cluster, numbered from 1 in the order of FreeSurfer's list (the largest first), 0
/// where `on` is false; and how many there are. `size` gives the largest magnitude in a cluster.
fn clusters(
    [w, h, d]: [usize; 3],
    on: &[bool],
    magnitude: impl Fn(usize) -> f32,
) -> (Vec<u32>, usize) {
    // the voxels joined to one before them: a forest whose roots come first in memory
    let mut root = vec![NONE; on.len()];
    fn top(root: &mut [u32], mut k: u32) -> u32 {
        while root[k as usize] != k {
            let up = root[root[k as usize] as usize];
            root[k as usize] = up;
            k = up;
        }
        k
    }
    for k in 0..on.len() {
        if !on[k] {
            continue;
        }
        let mut mine = k as u32;
        root[k] = mine;
        for (inside, step) in [(k % w > 0, 1), (k / w % h > 0, w), (k / w / h > 0, w * h)] {
            if inside && on[k - step] {
                let other = top(&mut root, (k - step) as u32);
                let (low, high) = (mine.min(other), mine.max(other));
                root[high as usize] = low;
                mine = low;
            }
        }
    }
    // each cluster's count, largest magnitude and first voxel in FreeSurfer's order
    let mut found: Vec<(usize, f32, usize)> = Vec::new();
    let mut number = vec![NONE; on.len()];
    for k in 0..on.len() {
        if !on[k] {
            continue;
        }
        let r = top(&mut root, k as u32) as usize;
        if number[r] == NONE {
            number[r] = found.len() as u32;
            found.push((0, 0.0, usize::MAX));
        }
        let c = &mut found[number[r] as usize];
        c.0 += 1;
        c.1 = c.1.max(magnitude(k));
        c.2 = c.2.min((k % w * h + k / w % h) * d + k / w / h);
    }
    let mut order: Vec<u32> = (0..found.len() as u32).collect();
    order.sort_by(|&a, &b| {
        let (a, b) = (&found[a as usize], &found[b as usize]);
        b.0.cmp(&a.0).then(b.1.total_cmp(&a.1)).then(a.2.cmp(&b.2))
    });
    let mut place = vec![0u32; found.len()];
    for (k, &c) in order.iter().enumerate() {
        place[c as usize] = k as u32 + 1;
    }
    for k in 0..on.len() {
        if on[k] {
            let r = root[k];
            let r = top(&mut root, r);
            root[k] = r;
        }
    }
    let named = root.iter().map(|&r| {
        if r == NONE {
            0
        } else {
            place[number[r as usize] as usize]
        }
    });
    (named.collect(), found.len())
}

fn extents(m: &Mri) -> [usize; 3] {
    [m.geom.width, m.geom.height, m.geom.depth].map(|n| n.max(0) as usize)
}

/// A cluster's number as a voxel of a type holds it.
fn stored(kind: i32, n: u32) -> i64 {
    i64::from(n).min(match kind {
        types::UCHAR => 255,
        types::SHORT => 32_767,
        types::USHRT => 65_535,
        _ => i64::MAX,
    })
}

/// `MRIremoveVolumeIslands` of the first frame: a new volume with the voxels of the `keep` largest
/// clusters, and those that are in none; none after the message for a `keep` of 0.
pub fn remove_islands(
    p: &mut Process,
    m: &Mri,
    thresh: f64,
    keep: i32,
) -> Result<Option<Mri>, Stop> {
    if keep == 0 {
        p.put_out(b"ERROR: MRIremoveVolumeIslands(): nKeep==0\n");
        return Ok(None);
    }
    let v = frame(p, m, 0, 1)?;
    let kept = islands(p, m.kind, extents(m), &v, thresh, keep);
    Ok(Some(fill(p, m, |k| if kept[k] { v[k] } else { 0.0 })?))
}

/// The voxels that stay, after the line that counts the clusters.
fn islands(
    p: &mut Process,
    kind: i32,
    size: [usize; 3],
    v: &[f32],
    thresh: f64,
    keep: i32,
) -> Vec<bool> {
    let least = thresh as f32;
    let on: Vec<bool> = v.iter().map(|v| v.abs() >= least).collect();
    let (numbers, count) = clusters(size, &on, |k| v[k].abs());
    let line = format!("MRIremoveVolumeIslands() thresh=%g, nKeep={keep}, nclusters = {count}\n");
    p.put_out(&doubles(&line, &[thresh]));
    let stays = |&n: &u32| stored(kind, n) <= i64::from(keep);
    numbers.iter().map(stays).collect()
}

/// `MRIremoveVolumeHoles` of the first frame: a new volume where the voxels at or below `thresh`
/// that are not in the `keep` largest clusters of such voxels are `value`.
pub fn remove_holes(
    p: &mut Process,
    m: &Mri,
    thresh: f64,
    keep: i32,
    value: f32,
) -> Result<Option<Mri>, Stop> {
    let line = format!("MRIremoveVolumeHoles() thresh=%g, nKeep={keep}\n");
    p.put_out(&doubles(&line, &[thresh]));
    if keep == 0 {
        p.put_out(b"ERROR: MRIremoveVolumeHoles(): nKeep==0\n");
        return Ok(None);
    }
    let v = frame(p, m, 0, 1)?;
    let above = |v: f32| f64::from(v) > thresh;
    let background: Vec<f32> = v.iter().map(|&v| f32::from(u8::from(!above(v)))).collect();
    let kept = islands(p, types::INT, extents(m), &background, 0.5, keep);
    let stays = |k: usize| kept[k] && background[k] == 1.0;
    let new = |k: usize| match () {
        () if stays(k) => 0.0,
        () if above(v[k]) => v[k],
        () => value,
    };
    Ok(Some(fill(p, m, new)?))
}

/// A volume of one frame like another, its voxels given.
fn fill(p: &mut Process, m: &Mri, value: impl Fn(usize) -> f32 + Sync) -> Result<Mri, Stop> {
    let g = &m.geom;
    let mut out = p.mri_alloc_sequence(g.width, g.height, g.depth, m.kind, 1)?;
    p.mri_copy_header(m, Some(&mut out))?;
    p.copy_pulse_parameters(m, &mut out);
    store(
        p,
        &mut out,
        0,
        (1, PIECE),
        || (),
        |(), k, to| {
            for (i, v) in to.iter_mut().enumerate() {
                *v = value(k + i);
            }
        },
    )?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::clusters;

    #[test]
    fn the_largest_cluster_is_the_first() {
        // two rows of five: a U shape, whose arms meet late, and a pair
        let on = [
            true, false, true, false, false, //
            true, false, true, false, true, //
            true, true, true, false, true,
        ];
        let (n, count) = clusters([5, 3, 1], &on, |_| 1.0);
        assert_eq!(count, 2);
        assert_eq!(n, [1, 0, 1, 0, 0, 1, 0, 1, 0, 2, 1, 1, 1, 0, 2]);
        // of equal clusters the one of the larger value, then the one met first, columns outermost
        let on = [false, true, false, true, false, true];
        let (n, _) = clusters([3, 2, 1], &on, |k| if k == 5 { 2.0 } else { 1.0 });
        assert_eq!(n, [0, 3, 0, 2, 0, 1]);
    }
}
