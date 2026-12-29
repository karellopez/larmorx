// SPDX-License-Identifier: Apache-2.0
//! The white matter's values (`specs/mri_watershed.md` §3.3, §3.4, §7): where the volume is flattest in a cube around the
//! head's centre.

use larmorx_core::defects::FS_1653;
use larmorx_fs_core::{Process, Stop};
use rayon::prelude::*;

use super::basins::T1;
use super::{Size, error};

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
            let below = f64::from(self.value) - 1.5 * f64::from(self.variance);
            self.min = f64::from(self.value / 2).max(below) as i32;
            self.half[0] = self.half[0].max(self.value - self.variance);
        }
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
    /// How each block varies about its mean.
    variances: Vec<f32>,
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
                            // (slices outermost: places as flat as each other are told apart by the sum's rounding)
                            let mut sum = 0f32;
                            for i in 0..3 {
                                for j in 0..3 {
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
        Table {
            side: n,
            means,
            variances,
            flat,
        }
    }

    /// The mean (whole) of the means where the volume does not vary at all; none where it varies everywhere.
    pub fn constant(&self) -> Option<i64> {
        let all = self.means.iter().zip(&self.flat);
        let (mut sum, mut n) = (0i64, 0i64);
        for (&mean, _) in all.filter(|(_, flat)| **flat == 0.0) {
            sum += (mean + 0.5) as i64;
            n += 1;
        }
        (n > 0).then(|| sum / n)
    }

    /// The voxel of the volume where a mean that is `value` itself is flattest (flatter than somewhere else).
    pub fn flattest(&self, cube: &Cube, value: i32) -> Option<[usize; 3]> {
        let n = self.side;
        let mut best: Option<(f32, usize)> = None;
        let mut roughest = f32::MIN;
        for (k, (&mean, &flat)) in self.means.iter().zip(&self.flat).enumerate() {
            if flat.is_nan() {
                continue;
            }
            roughest = roughest.max(flat);
            if mean == value as f32 && best.is_none_or(|b| flat < b.0) {
                best = Some((flat, k));
            }
        }
        best.filter(|b| b.0 < roughest).map(|(_, k)| {
            let at = [k % n, k / n % n, k / n / n];
            // (the middle of the block)
            [0, 1, 2].map(|a| cube.first[a] + at[a] + 1)
        })
    }
}

/// §3.3a: the white matter's values from the table: how often each mean comes, squared, by the sum of its blocks'
/// variances.
/// `scaled`: the largest value found before the volume was scaled, times the scale.
pub fn white(p: &mut Process, table: &Table, scaled: Option<f32>) -> Result<White, Stop> {
    let (mut count, mut sum) = ([0u64; 256], [0f64; 256]);
    let of = table.means.iter().zip(&table.variances);
    for ((&mean, &variance), flat) in of.zip(&table.flat) {
        if !flat.is_nan() {
            let k = (mean + 0.5) as usize;
            count[k] += 1;
            sum[k] += f64::from(variance);
        }
    }
    let mut t: [f64; 256] = std::array::from_fn(|k| {
        if count[k] >= 100 {
            (count[k] * count[k]) as f64 / sum[k]
        } else {
            0.0
        }
    });
    if let Some(end) = scaled {
        t[end.min(256.0) as usize..].fill(0.0);
    }
    let value = (0..256).fold(0, |best, k| if t[k] > t[best] { k } else { best });
    if value == 0 || t[value] == 0.0 {
        // (no value comes often enough: darker than any fluid)
        return Ok(White::default());
    }
    if value > 240 {
        let text = "\nw=White Matter =Intensity too high (>240)...valid input ?";
        return Err(error(p, text));
    }
    // the last place of a run at `least` or more
    let up = |t: &[f64; 256], from: usize, least: f64| {
        let run = (from..=254).take_while(|&k| t[k] >= least);
        run.last().unwrap_or(from)
    };
    let down = |t: &[f64; 256], from: usize, least: f64, to: usize| {
        let run = (to..=from).rev().take_while(|&k| t[k] >= least);
        run.last().unwrap_or(from)
    };
    // the floor below the white matter, taken off
    let low = down(&t, value, t[value] / 2.0, 1);
    if low <= 1 {
        return Err(error(p, "\n WM_HALF_MIN was too low.(1)"));
    }
    let floor = t[..low].iter().sum::<f64>() / low as f64;
    t = t.map(|v| (v - floor).max(0.0));
    let most = up(&t, value, t[value] / 2.0);
    if most == 254 {
        return Err(error(p, "\n WM_HALF_MAX was too high (254)"));
    }
    let mut max = up(&t, most, t[most] / 3.0) as i32;
    if max == 254 {
        return Err(error(p, "\n WM_MAX was too high (254)"));
    }
    let w = value as i32;
    if w < max {
        let Some(at) = crossing(&t, w, max + 1) else {
            let text = "\n Interpolation problem in the white matter curve analysis\n";
            return Err(error(p, text));
        };
        max = at as i32;
    }
    let least = down(&t, value, t[value] / 2.0, 2);
    if least <= 2 {
        return Err(error(p, "\n Problem with WM_HALF_MIN too small"));
    }
    let mut min = down(&t, least, t[least] / 2.0, 1) as i32 - 1;
    if min <= 2 {
        return Err(error(p, "\n Problem with WM_MIN too small"));
    }
    if w > min {
        let from = 3 * min / 2 - w / 2;
        if from < 0 {
            p.note(&FS_1653, "the values below the histogram taken as 0");
        }
        let Some(at) = crossing(&t, from, w) else {
            let text = "\n Interpolation problem in the white matter analysis";
            return Err(error(p, text));
        };
        min = at.max(0.0) as i32;
    }
    let mut half = [least as i32, most as i32];
    let variances: i64 = (least..=most)
        .map(|k| (count[k] as f64 / t[k]) as i64)
        .sum();
    let variance = (variances / (most - least + 1) as i64) as f64;
    if variance < 0.0 {
        return Err(error(p, "\n Problem with the variance calculation "));
    }
    let variance = variance.sqrt() as i32;
    min = (min + variance) / 2;
    if min <= half[0] - 3 * variance / 2 {
        min = half[0] - 3 * variance / 2;
    }
    let mut value = w;
    let normal = |v: i32| (v - i32::from(T1)).abs() <= 2;
    if normal(value) && normal(half[1]) && variance < 3 {
        let t1 = i32::from(T1);
        (min, half) = (min.min(t1), [half[0].min(t1), t1]);
        (value, max) = (t1, t1.max(min));
    }
    Ok(White {
        value,
        variance,
        half,
        min,
        max,
    })
}

/// Where the line of least squares through a run of a table's values is 0; a place below the table counts as 0.
fn crossing(t: &[f64; 256], from: i32, to: i32) -> Option<f64> {
    let (mut n, mut x, mut y, mut xx, mut xy) = (0.0, 0.0, 0.0, 0.0, 0.0);
    for k in from..=to {
        let v = usize::try_from(k).map_or(0.0, |k| t[k]);
        let k = f64::from(k);
        n += 1.0;
        x += k;
        y += v;
        xx += k * k;
        xy += k * v;
    }
    let slope = (n * xy - y * x) / (n * xx - x * x);
    let at = -(-(slope * x - y) / n) / slope;
    (slope != 0.0 && at.is_finite()).then_some(at)
}
