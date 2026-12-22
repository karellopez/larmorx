// SPDX-License-Identifier: Apache-2.0
//! The similarity of the head's blurred image to the atlas (spec §4.5): over the lattice points of
//! the atlas, each mapped into the head's image and sampled there trilinearly (points outside its
//! grid left out), the cosine `eta = Σ t s / √(Σ t² Σ s²)` and the ratio `q = Σ t / Σ s`.

use rayon::prelude::*;

use super::mat::Affine;

/// Points sampled together (the compiler's vectors hold 4 to 16 of them).
const LANES: usize = 16;

/// The atlas's values at a lattice's points, in the grid's order.
///
/// Positions are single-precision (within 2e-5 of a voxel in a 256³ grid), the sums double.
#[derive(Clone, Debug)]
pub struct Lattice {
    /// The points' voxel positions per axis; the last group filled up with points that are nowhere
    /// (NaN), which no comparison keeps.
    points: [Vec<[f32; LANES]>; 3],
    values: Vec<[f32; LANES]>,
    count: usize,
}

impl Lattice {
    /// The points `axes[0] x axes[1] x axes[2]` (voxel positions in the atlas's grid, first axis
    /// fastest) with the atlas's `values`, those where `mask` is 0 left out.
    pub fn new(axes: &[Vec<f64>; 3], values: &[f32], mask: Option<&[f32]>) -> Lattice {
        let mut kept: [Vec<f32>; 4] = Default::default();
        let mut i = 0;
        for &z in &axes[2] {
            for &y in &axes[1] {
                for &x in &axes[0] {
                    if mask.is_none_or(|m| m[i] != 0.0) {
                        let point = [x as f32, y as f32, z as f32, values[i]];
                        kept.iter_mut().zip(point).for_each(|(k, v)| k.push(v));
                    }
                    i += 1;
                }
            }
        }
        let count = kept[3].len();
        let group = |v: &[f32], fill: f32| -> Vec<[f32; LANES]> {
            v.chunks(LANES)
                .map(|c| {
                    let mut g = [fill; LANES];
                    g[..c.len()].copy_from_slice(c);
                    g
                })
                .collect()
        };
        let [x, y, z, t] = &kept;
        Lattice {
            points: [x, y, z].map(|v| group(v, f32::NAN)),
            values: group(t, 0.0),
            count,
        }
    }

    /// The points for which `keep` holds of their voxel positions.
    fn kept(&self, keep: impl Fn([f64; 3]) -> bool) -> Lattice {
        let mut l = self.clone();
        l.count = 0;
        for g in 0..l.values.len() {
            for i in 0..LANES {
                // (a point that is nowhere, NaN, stays nowhere)
                if keep([0, 1, 2].map(|a| f64::from(l.points[a][g][i]))) {
                    l.count += 1;
                } else {
                    l.points[0][g][i] = f32::NAN;
                }
            }
        }
        l
    }

    /// The points from `low` to `high` (mm) along every axis of the frame `frame`.
    pub fn between(&self, frame: &Affine, low: [f64; 3], high: [f64; 3]) -> Lattice {
        self.kept(|p| {
            (0..3).all(|a| {
                let f = &frame[a];
                (low[a]..=high[a]).contains(&(f[0] * p[0] + f[1] * p[1] + f[2] * p[2] + f[3]))
            })
        })
    }

    /// The points that the map `v` takes into a grid of `dims` voxels.
    pub fn inside(&self, v: &Affine, dims: [usize; 3]) -> Lattice {
        self.kept(|p| {
            (0..3).all(|a| {
                let q = v[a][0] * p[0] + v[a][1] * p[1] + v[a][2] * p[2] + v[a][3];
                q >= 0.0 && q <= (dims[a] - 1) as f64
            })
        })
    }

    /// The number of points.
    pub fn len(&self) -> usize {
        self.count
    }

    /// Whether the lattice has no point.
    pub fn is_empty(&self) -> bool {
        self.count == 0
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

/// Groups of points summed together: a piece of work for one thread. The sums of the pieces are added in the
/// lattice's order, so the result is the same whatever the thread count.
const PIECE: usize = 96;

/// The running sums of one comparison.
#[derive(Clone, Copy, Default)]
struct Sums {
    n: f64,
    st: f64,
    ss: f64,
    tt: f64,
    s: f64,
    t: f64,
}

impl Sums {
    fn add(&mut self, o: &Sums) {
        self.n += o.n;
        self.st += o.st;
        self.ss += o.ss;
        self.tt += o.tt;
        self.s += o.s;
        self.t += o.t;
    }

    fn result(&self) -> Match {
        Match {
            n: self.n as usize,
            eta: self.st / (self.tt * self.ss).sqrt(),
            q: self.t / self.s,
        }
    }
}

/// The image's grid as the sampling needs it.
#[derive(Clone, Copy)]
struct Sampler<'a> {
    data: &'a [f32],
    /// The last position inside along each axis.
    last: [f32; 3],
    /// The last cell's first voxel (the last cell holds the grid's last face too).
    cell: [i32; 3],
    /// The strides, and the next voxel's offset along each axis (0 in a grid one voxel thick,
    /// where the fraction is 0 too).
    stride: [usize; 3],
    next: [usize; 3],
}

impl<'a> Sampler<'a> {
    fn new(image: &'a Image) -> Sampler<'a> {
        let d = image.dims;
        let stride = [1, d[0], d[0] * d[1]];
        Sampler {
            data: &image.data,
            last: d.map(|n| (n - 1) as f32),
            cell: d.map(|n| n.max(2) as i32 - 2),
            stride,
            next: [0, 1, 2].map(|a| if d[a] > 1 { stride[a] } else { 0 }),
        }
    }

    /// Adds the points `x y z` with the atlas's values `t`, mapped by `v` (its first three rows in
    /// single precision), to `sums`.
    #[inline(always)]
    fn add(
        &self,
        v: &[[f32; 4]; 3],
        [x, y, z]: [&[f32; LANES]; 3],
        t: &[f32; LANES],
        sums: &mut Sums,
    ) {
        // where each point falls: its cell, its place in the cell, 1 inside the grid and 0 outside
        let mut cell = [[0i32; LANES]; 3];
        let mut part = [[0.0f32; LANES]; 3];
        let mut kept = [1.0f32; LANES];
        for a in 0..3 {
            let ([r0, r1, r2, r3], last, end) = (v[a], self.last[a], self.cell[a]);
            for i in 0..LANES {
                let p = r0 * x[i] + r1 * y[i] + r2 * z[i] + r3;
                let inside = (p >= 0.0) & (p <= last);
                let p = if inside { p } else { 0.0 };
                kept[i] = if inside { kept[i] } else { 0.0 };
                let whole = (p as i32).min(end);
                cell[a][i] = whole;
                part[a][i] = p - whole as f32;
            }
        }
        // the cells' corners
        let mut low = [[0.0f32; LANES]; 4];
        let mut high = [[0.0f32; LANES]; 4];
        let [nx, ny, nz] = self.next;
        for i in 0..LANES {
            let o = cell[0][i] as usize
                + cell[1][i] as usize * self.stride[1]
                + cell[2][i] as usize * self.stride[2];
            for (c, o) in [o, o + ny, o + nz, o + nz + ny].into_iter().enumerate() {
                low[c][i] = self.data[o];
                high[c][i] = self.data[o + nx];
            }
        }
        let mut s = [0.0f32; LANES];
        for i in 0..LANES {
            let (fx, fy, fz) = (part[0][i], part[1][i], part[2][i]);
            let along = |c: usize| low[c][i] + fx * (high[c][i] - low[c][i]);
            let (a, b) = (along(0), along(1));
            let (c, d) = (along(2), along(3));
            let (e, g) = (a + fy * (b - a), c + fy * (d - c));
            s[i] = kept[i] * (e + fz * (g - e));
        }
        for i in 0..LANES {
            let (s, t) = (f64::from(s[i]), f64::from(kept[i] * t[i]));
            sums.n += f64::from(kept[i]);
            sums.st += s * t;
            sums.ss += s * s;
            sums.tt += t * t;
            sums.s += s;
            sums.t += t;
        }
    }
}

/// The atlas's lattice against the image under each of `N` maps from atlas voxels to image
/// voxels, on the current thread pool.
///
/// A search's maps are close to each other: taking a point under all of them before the next keeps
/// their voxels in the processor's cache.
pub fn compare_all<const N: usize>(l: &Lattice, image: &Image, maps: &[Affine; N]) -> [Match; N] {
    let g = Sampler::new(image);
    let pieces: Vec<[Sums; N]> = (0..l.values.len().div_ceil(PIECE))
        .into_par_iter()
        .map(|p| l.piece(p, &g, maps))
        .collect();
    let mut all = [Sums::default(); N];
    for piece in &pieces {
        for (a, s) in all.iter_mut().zip(piece) {
            a.add(s);
        }
    }
    all.map(|s| s.result())
}

/// The atlas's lattice against the image, `v` the map from atlas voxels to image voxels, on the
/// calling thread ([`compare_all`]'s numbers).
pub fn compare(l: &Lattice, image: &Image, v: &Affine) -> Match {
    let g = Sampler::new(image);
    let mut all = Sums::default();
    for p in 0..l.values.len().div_ceil(PIECE) {
        all.add(&l.piece(p, &g, std::array::from_ref(v))[0]);
    }
    all.result()
}

impl Lattice {
    /// The sums over the piece `p` of the points under each map.
    fn piece<const N: usize>(&self, p: usize, g: &Sampler, maps: &[Affine; N]) -> [Sums; N] {
        let maps = maps.map(|m| [m[0], m[1], m[2]].map(|r| r.map(|v| v as f32)));
        let mut sums = [Sums::default(); N];
        let [x, y, z] = &self.points;
        for i in p * PIECE..((p + 1) * PIECE).min(self.values.len()) {
            for (v, s) in maps.iter().zip(&mut sums) {
                g.add(v, [&x[i], &y[i], &z[i]], &self.values[i], s);
            }
        }
        sums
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
        let axes = [vec![0.0, 2.0, 5.0], vec![0.0, 4.0], vec![1.0, 3.0]];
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
        assert!((m.eta - 1.0).abs() < 1e-14);
        let m = compare(&Lattice::new(&axes, &at(0.5), None), &im, &IDENTITY);
        assert_eq!(m.q, 0.5);
        let mask: Vec<f32> = (0..12).map(|i| (i % 2) as f32 * 15.0).collect();
        let l = Lattice::new(&axes, &at(1.0), Some(&mask));
        assert_eq!(l.len(), 6);
    }

    #[test]
    fn several_maps_give_each_one_s_numbers_at_any_thread_count() {
        let im = Image {
            dims: [40, 40, 40],
            data: (0..64000).map(|i| ((i * 7919) % 251) as f32).collect(),
        };
        let axis: Vec<f64> = (0..40).step_by(2).map(f64::from).collect();
        let values: Vec<f32> = (0..8000).map(|i| ((i * 31) % 97) as f32 + 1.0).collect();
        let l = Lattice::new(&[axis.clone(), axis.clone(), axis], &values, None);
        let maps = [0.0, 0.3, 1.7].map(|d| {
            let mut m = IDENTITY;
            m[0][3] = d;
            m[1][0] = d / 50.0;
            m
        });
        for threads in [1, 3, 8] {
            larmorx_core::parallel::with_threads(threads, || {
                let all = compare_all(&l, &im, &maps);
                for (m, r) in maps.iter().zip(all) {
                    assert_eq!(compare(&l, &im, m), r);
                }
            })
            .unwrap();
        }
    }

    #[test]
    fn points_out_of_reach_are_left_out() {
        let im = image();
        let l = Lattice::new(
            &[(0..6).map(f64::from).collect(), vec![2.0], vec![1.0]],
            &[1.0; 6],
            None,
        );
        let mut frame = IDENTITY;
        frame[0][3] = -3.0;
        let near = l.between(&frame, [-2.0, -9.0, -9.0], [2.0, 9.0, 9.0]);
        assert_eq!(near.len(), 5);
        assert_eq!(compare(&near, &im, &IDENTITY).n, 5);
    }

    #[test]
    fn a_linear_image_is_sampled_exactly_and_points_outside_are_left_out() {
        let im = image();
        let l = Lattice::new(
            &[(0..6).map(f64::from).collect(), vec![2.0], vec![1.0]],
            &[1.0; 6],
            None,
        );
        let mut v = IDENTITY;
        v[0][3] = 0.25;
        v[1][3] = 0.5;
        // x = 5.25 is outside; the others give 10 + 3 (x + 0.25) + 12.5 + 7
        let m = compare(&l, &im, &v);
        assert_eq!(m.n, 5);
        let sum: f64 = (0..5).map(|x| 29.5 + 3.0 * (x as f64 + 0.25)).sum();
        assert!((m.q - 5.0 / sum).abs() < 1e-8);
        v[0][3] = f64::NAN;
        let m = compare(&l, &im, &v);
        assert!(m.n == 0 && m.eta.is_nan());
    }
}
