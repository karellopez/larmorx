// SPDX-License-Identifier: Apache-2.0
//! The similarity of the head's blurred image to the atlas (spec §4.5): over the lattice points of
//! the atlas, each mapped into the head's image and sampled there trilinearly (points outside its
//! grid left out), the cosine `eta = Σ t s / √(Σ t² Σ s²)` and the ratio `q = Σ t / Σ s`.

use super::mat::Affine;

/// The atlas's values at a lattice's points, in the grid's order.
#[derive(Clone, Debug)]
pub struct Lattice {
    /// The points' voxel indices per axis.
    points: [Vec<f64>; 3],
    values: Vec<f64>,
}

impl Lattice {
    /// The points `axes[0] x axes[1] x axes[2]` (first axis fastest) with the atlas's `values`,
    /// those where `mask` is 0 left out.
    pub fn new(axes: &[Vec<usize>; 3], values: &[f32], mask: Option<&[f32]>) -> Lattice {
        let mut l = Lattice {
            points: [Vec::new(), Vec::new(), Vec::new()],
            values: Vec::new(),
        };
        let mut i = 0;
        for &z in &axes[2] {
            for &y in &axes[1] {
                for &x in &axes[0] {
                    if mask.is_none_or(|m| m[i] != 0.0) {
                        l.points[0].push(x as f64);
                        l.points[1].push(y as f64);
                        l.points[2].push(z as f64);
                        l.values.push(f64::from(values[i]));
                    }
                    i += 1;
                }
            }
        }
        l
    }

    /// The number of points.
    pub fn len(&self) -> usize {
        self.values.len()
    }

    /// Whether the lattice has no point.
    pub fn is_empty(&self) -> bool {
        self.values.is_empty()
    }
}

/// The head's blurred image.
#[derive(Clone, Debug)]
pub struct Image {
    pub dims: [usize; 3],
    /// First index fastest.
    pub data: Vec<f32>,
}

/// What one comparison gives.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Match {
    /// The points inside the head's grid.
    pub n: usize,
    pub eta: f64,
    pub q: f64,
}

impl Match {
    /// The translation grids' ranking number.
    pub fn rank(&self) -> f64 {
        self.n as f64 * self.eta
    }

    /// The searches' cost.
    pub fn cost(&self) -> f64 {
        1.0 - self.eta
    }
}

/// The atlas's lattice against the image, `v` the map from atlas voxels to image voxels.
///
/// The sums run in the lattice's order (one answer whatever the thread count).
pub fn compare(l: &Lattice, image: &Image, v: &Affine) -> Match {
    let [nx, ny, nz] = image.dims;
    let last = [(nx - 1) as f64, (ny - 1) as f64, (nz - 1) as f64];
    // the next voxel along each axis (none in a grid one voxel thick: the fraction is 0 there)
    let next = [
        nx.min(2) - 1,
        (ny.min(2) - 1) * nx,
        (nz.min(2) - 1) * nx * ny,
    ];
    // the cell's first voxel: the last cell holds the grid's last face too
    let cell = [nx.max(2) - 2, ny.max(2) - 2, nz.max(2) - 2];
    let (mut n, mut st, mut ss, mut tt, mut s1, mut t1) = (0usize, 0.0, 0.0, 0.0, 0.0, 0.0);
    let [xs, ys, zs] = &l.points;
    for (((&x, &y), &z), &t) in xs.iter().zip(ys).zip(zs).zip(&l.values) {
        let p = [
            v[0][0] * x + v[0][1] * y + v[0][2] * z + v[0][3],
            v[1][0] * x + v[1][1] * y + v[1][2] * z + v[1][3],
            v[2][0] * x + v[2][1] * y + v[2][2] * z + v[2][3],
        ];
        let inside = p[0] >= 0.0
            && p[0] <= last[0]
            && p[1] >= 0.0
            && p[1] <= last[1]
            && p[2] >= 0.0
            && p[2] <= last[2];
        if !inside {
            continue;
        }
        let i = [
            (p[0] as usize).min(cell[0]),
            (p[1] as usize).min(cell[1]),
            (p[2] as usize).min(cell[2]),
        ];
        let f = [p[0] - i[0] as f64, p[1] - i[1] as f64, p[2] - i[2] as f64];
        let o = (i[2] * ny + i[1]) * nx + i[0];
        let along_x = |o: usize| {
            let (a, b) = (f64::from(image.data[o]), f64::from(image.data[o + next[0]]));
            a + f[0] * (b - a)
        };
        let (a, b) = (along_x(o), along_x(o + next[1]));
        let (c, d) = (along_x(o + next[2]), along_x(o + next[2] + next[1]));
        let (e, g) = (a + f[1] * (b - a), c + f[1] * (d - c));
        let s = e + f[2] * (g - e);
        n += 1;
        st += s * t;
        ss += s * s;
        tt += t * t;
        s1 += s;
        t1 += t;
    }
    Match {
        n,
        eta: st / (tt * ss).sqrt(),
        q: t1 / s1,
    }
}

#[cfg(test)]
mod tests {
    use super::super::mat::IDENTITY;
    use super::*;

    fn image() -> Image {
        let dims = [6, 5, 4];
        let data = (0..120)
            .map(|i| {
                let (x, y, z) = (i % 6, (i / 6) % 5, i / 30);
                (10 + 3 * x + 5 * y + 7 * z) as f32
            })
            .collect();
        Image { dims, data }
    }

    #[test]
    fn an_image_against_itself_and_a_multiple() {
        let im = image();
        let axes = [vec![0, 2, 5], vec![0, 4], vec![1, 3]];
        let at = |k: f32| {
            let mut v = Vec::new();
            for z in [1, 3] {
                for y in [0, 4] {
                    for x in [0, 2, 5] {
                        v.push(k * im.data[(z * 5 + y) * 6 + x]);
                    }
                }
            }
            v
        };
        let m = compare(&Lattice::new(&axes, &at(1.0), None), &im, &IDENTITY);
        assert_eq!((m.n, m.q), (12, 1.0));
        assert!((m.eta - 1.0).abs() < 1e-15);
        let m = compare(&Lattice::new(&axes, &at(0.5), None), &im, &IDENTITY);
        assert_eq!(m.q, 0.5);
        let mask: Vec<f32> = (0..12).map(|i| (i % 2) as f32 * 15.0).collect();
        let l = Lattice::new(&axes, &at(1.0), Some(&mask));
        assert_eq!(l.len(), 6);
    }

    #[test]
    fn a_linear_image_is_sampled_exactly_and_points_outside_are_left_out() {
        let im = image();
        let l = Lattice::new(&[vec![0, 1, 2, 3, 4, 5], vec![2], vec![1]], &[1.0; 6], None);
        let mut v = IDENTITY;
        v[0][3] = 0.25;
        v[1][3] = 0.5;
        // x = 5.25 is outside; the others give 10 + 3 (x + 0.25) + 12.5 + 7
        let m = compare(&l, &im, &v);
        assert_eq!(m.n, 5);
        let sum: f64 = (0..5).map(|x| 29.5 + 3.0 * (x as f64 + 0.25)).sum();
        assert!((m.q - 5.0 / sum).abs() < 1e-15);
        v[0][3] = f64::NAN;
        let m = compare(&l, &im, &v);
        assert!(m.n == 0 && m.eta.is_nan());
    }
}
