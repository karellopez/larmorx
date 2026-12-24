// SPDX-License-Identifier: Apache-2.0
//! The options that change finished labels (`specs/mri_ca_label.md` §5.11, §5.12).

/// §5.12: where the two volumes differ and either label is in the list, the voxel takes the other
/// volume's. Returns how many changed.
pub fn from_segmentation(labels: &mut [i32], other: &[i32], list: &[i32]) -> u64 {
    let mut n = 0;
    for (l, &o) in labels.iter_mut().zip(other) {
        if *l != o && (list.contains(l) || list.contains(&o)) {
            *l = o;
            n += 1;
        }
    }
    n
}

/// §5.11: a putamen voxel with cortex among its neighbours (`near` 1: the 6, 2: the 18, 3: the 26)
/// becomes its side's white matter. Returns the voxels changed.
pub fn white_by_putamen(labels: &mut [i32], [w, h, d]: [usize; 3], near: i32) -> Vec<usize> {
    let before = labels.to_vec();
    let mut changed = Vec::new();
    for (o, l) in labels.iter_mut().enumerate() {
        let (white, cortex) = match *l {
            12 => (2, 3),
            51 => (41, 42),
            _ => continue,
        };
        let at = [o % w, (o / w) % h, o / (w * h)].map(|v| v as i64);
        let touches = (-1i64..=1).any(|dz| {
            (-1i64..=1).any(|dy| {
                (-1i64..=1).any(|dx| {
                    let steps = dx.abs() + dy.abs() + dz.abs();
                    let q = [at[0] + dx, at[1] + dy, at[2] + dz];
                    steps > 0
                        && steps <= i64::from(near)
                        && q.iter()
                            .zip([w, h, d])
                            .all(|(&v, n)| v >= 0 && v < n as i64)
                        && before[q[0] as usize + w * (q[1] as usize + h * q[2] as usize)] == cortex
                })
            })
        });
        if touches {
            *l = white;
            changed.push(o);
        }
    }
    changed
}
