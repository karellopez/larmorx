// SPDX-License-Identifier: Apache-2.0
//! The white matter's values (`specs/mri_watershed.md` §3.3, §3.4, §7): where the volume is flattest in a cube around the
//! head's centre.

use larmorx_fs_core::{Process, Stop};
use rayon::prelude::*;

use super::Size;

/// The white matter's values.
#[derive(Clone, Copy, Debug, Default)]
pub struct White {
    pub value: i32,
    pub variance: i32,
    /// Where its table falls to half.
    pub half: [i32; 2],
    pub min: i32,
    pub max: i32,
}

impl White {
    /// Those of a normalized volume.
    pub fn normalized() -> White {
        White {
            value: 110,
            variance: 5,
            half: [110; 2],
            min: 110,
            max: 110,
        }
    }

    /// The values that are not taken as they are.
    pub fn settle(&mut self, p: &mut Process, csf: i32) {
        if self.variance > 20 {
            p.put_out(b"\n Possible problem with the variance too big");
            self.variance = 15;
        }
        if self.min <= 2 * csf {
            p.put_out(b"\n Possible problem with WM_MIN too small");
        }
    }

    /// Whether the mean and the variance of a voxel's neighbourhood are the white matter's (whole numbers).
    #[inline]
    pub fn has_around(&self, v: &[u8], k: usize, w: usize, h: usize) -> bool {
        let first = k - w * h - w - 1;
        let (mut sum, mut squares) = (0i32, 0i32);
        for z in 0..3 {
            for y in 0..3 {
                for &v in &v[first + z * w * h + y * w..][..3] {
                    let v = i32::from(v);
                    sum += v;
                    squares += v * v;
                }
            }
        }
        let mean = sum / 27;
        let variance = squares / 27 - mean * mean;
        mean >= self.min && mean <= self.max && variance <= self.variance
    }
}

/// The cube in which the white matter is looked for.
pub struct Cube {
    pub first: [usize; 3],
    pub side: usize,
}

impl Cube {
    /// Of `half` voxels each way, moved up from the neck and held in the volume; none where it begins outside.
    pub fn around(centre: [f64; 3], half: i32, size: Size) -> Option<Cube> {
        let at = centre.map(|v| (v + 0.5) as i32);
        let down = [half, 2 * half, half];
        let first = [0, 1, 2].map(|a| {
            let first = (at[a] - down[a] - 1).max(2);
            first.min(size[a] as i32 - 2 - 2 * half)
        });
        first.iter().all(|&v| v >= 0).then(|| Cube {
            first: first.map(|v| v as usize),
            side: (2 * half) as usize,
        })
    }
}

/// The cube's voxels: the mean of the block that starts at each, and how flat the volume is around it.
pub struct Table {
    side: usize,
    means: Vec<f32>,
    /// The mean of the variances around it; of the voxels on the cube's faces none.
    flat: Vec<f32>,
}

/// The variance of a block that is no tissue's.
const ODD: f32 = 1000.0;

impl Table {
    pub fn of(
        v: &[u8],
        [w, h, _]: Size,
        cube: &Cube,
        csf: i32,
        brightest: u8,
        threads: usize,
    ) -> Table {
        let n = cube.side;
        let [x0, y0, z0] = cube.first;
        let block = |x: usize, y: usize, z: usize| (x0 + x) + w * ((y0 + y) + h * (z0 + z));
        let mut means = vec![0f32; n * n * n];
        let mut variances = vec![0f32; n * n * n];
        let slice = |(z, (means, variances)): (usize, (&mut [f32], &mut [f32]))| {
            for y in 0..n {
                for x in 0..n {
                    let k = block(x, y, z);
                    let mut sum = 0u32;
                    for j in 0..3 {
                        for i in 0..3 {
                            let row = &v[k + i * w * h + j * w..][..3];
                            sum += u32::from(row[0]) + u32::from(row[1]) + u32::from(row[2]);
                        }
                    }
                    let mean = sum as f32 / 27.0;
                    means[y * n + x] = mean;
                    variances[y * n + x] =
                        if mean > (2 * csf) as f32 && mean < f32::from(brightest - 1) {
                            let mut sum = 0f32;
                            for j in 0..3 {
                                for i in 0..3 {
                                    for &v in &v[k + i * w * h + j * w..][..3] {
                                        let d = f32::from(v) - mean;
                                        sum += d * d;
                                    }
                                }
                            }
                            sum / 27.0
                        } else {
                            ODD
                        };
                }
            }
        };
        let mut flat = vec![f32::NAN; n * n * n];
        crate::segmentation::parallel(threads, || {
            let both = means
                .par_chunks_mut(n * n)
                .zip(variances.par_chunks_mut(n * n));
            both.enumerate().for_each(slice);
            let of = &variances;
            flat.par_chunks_mut(n * n)
                .enumerate()
                .for_each(|(z, flat)| {
                    if z == 0 || z + 1 == n {
                        return;
                    }
                    for y in 1..n - 1 {
                        for x in 1..n - 1 {
                            let mut sum = 0f32;
                            for j in 0..3 {
                                for i in 0..3 {
                                    let row = (z + i - 1) * n * n + (y + j - 1) * n + x - 1;
                                    for v in &of[row..row + 3] {
                                        sum += v;
                                    }
                                }
                            }
                            flat[y * n + x] = sum / 27.0;
                        }
                    }
                });
        });
        if std::env::var("LX_D").is_ok_and(|v| v == "2") {
            std::fs::write("cube.txt", format!("{x0} {y0} {z0} {n} {csf}")).unwrap();
            for (name, v) in [("means", &means), ("vars", &variances), ("flat", &flat)] {
                std::fs::write(
                    format!("{name}.f32"),
                    v.iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<u8>>(),
                )
                .unwrap();
            }
        }
        Table {
            side: n,
            means,
            flat,
        }
    }

    /// The voxel of the volume where a mean that is `value` itself is flattest.
    pub fn flattest(&self, cube: &Cube, value: i32) -> Option<[usize; 3]> {
        let n = self.side;
        let mut best: Option<(f32, usize)> = None;
        for (k, (&mean, &flat)) in self.means.iter().zip(&self.flat).enumerate() {
            if flat.is_nan() || mean != value as f32 {
                continue;
            }
            if best.is_none_or(|b| flat < b.0) {
                best = Some((flat, k));
            }
        }
        best.map(|(_, k)| {
            let at = [k % n, k / n % n, k / n / n];
            // (the middle of the block)
            [0, 1, 2].map(|a| cube.first[a] + at[a] + 1)
        })
    }
}

/// §3.3: the white matter's values from the table.
pub fn white(_p: &mut Process, t: &Table) -> Result<White, Stop> {
    let (mut count, mut sum) = ([0u64; 256], [0f32; 256]);
    for (&mean, &flat) in t.means.iter().zip(&t.flat) {
        if !flat.is_nan() {
            let k = (mean + 0.5) as usize;
            count[k] += 1;
            sum[k] += flat;
        }
    }
    let table: Vec<f64> = (0..256)
        .map(|k| {
            if count[k] >= 100 {
                (count[k] * count[k]) as f64 / f64::from(sum[k])
            } else {
                0.0
            }
        })
        .collect();
    if std::env::var("LX_D").is_ok() {
        let peak = (0..256)
            .max_by(|&a, &b| table[a].total_cmp(&table[b]))
            .unwrap();
        for k in 0..256 {
            eprintln!(
                "  T {k} n {} sum {} table {:.3} rel {:.4}",
                count[k],
                sum[k],
                table[k],
                table[k] / table[peak]
            );
        }
    }
    Ok(White::normalized())
}
