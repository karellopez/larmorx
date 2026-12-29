// SPDX-License-Identifier: Apache-2.0
//! What the surface tells away from its defects (`specs/mris_fix_topology.md` §3 steps 9 and 10, §4): the intensities half a millimetre to
//! either side, how it is curved and how its faces bend, as distributions, and the logarithms a patch is judged by.

use larmorx_core::defects::FS_1528;
use larmorx_core::math;
use larmorx_fs_core::maths::histo::Histogram;
use larmorx_fs_core::maths::{Output, Returned};
use larmorx_fs_core::process::codes;
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::Mesh;
use larmorx_fs_surf::shape::{Four, Shape};
use larmorx_fs_surf::threads::{each, pieces};

use super::grid::{Grid, Image};

/// The logarithm of a single-precision number: correctly rounded, or the C library's where FreeSurfer's own results are asked for.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Logs {
    pub glibc: bool,
}

impl Logs {
    #[inline(always)]
    pub fn single(self, x: f32) -> f32 {
        if self.glibc {
            math::logf_glibc(x)
        } else {
            math::logf(x)
        }
    }

    #[inline(always)]
    pub fn double(self, x: f64) -> f64 {
        if self.glibc {
            math::log_glibc(x)
        } else {
            math::log(x)
        }
    }
}

/// The nearest whole number, halves away from 0.
#[inline(always)]
pub(crate) fn nearest(x: f64) -> i32 {
    (if x < 0.0 { x - 0.5 } else { x + 0.5 }) as i32
}

/// The intensities at the vertices: inside, outside, and the mean of the two.
#[derive(Clone, Debug, Default)]
pub(crate) struct Intensities {
    pub white: Vec<f32>,
    pub gray: Vec<f32>,
    pub border: Vec<f32>,
}

/// The intensities half a millimetre to either side of the vertices that are in no defect, each twice the median of its surroundings;
/// 0 in the defects.
pub(crate) fn intensities(
    mesh: &Mesh,
    at: &[Four],
    normal: &[Four],
    inside: &[bool],
    image: &Image,
    threads: usize,
) -> Intensities {
    let n = at.len();
    let mut all = vec![[0f32; 3]; n];
    each(threads, pieces(&mut all, 4096), |(first, to)| {
        for (i, to) in to.iter_mut().enumerate() {
            let v = first + i;
            if inside[v] {
                continue;
            }
            let (white, gray) = sides(image, &at[v], &normal[v]);
            *to = [white as f32, gray as f32, ((white + gray) / 2.0) as f32];
        }
    });
    let near = mesh.neighbours();
    for _ in 0..2 {
        let before = all.clone();
        each(threads, pieces(&mut all, 4096), |(first, to)| {
            let mut list: Vec<f32> = Vec::new();
            for (i, to) in to.iter_mut().enumerate() {
                let v = first + i;
                if inside[v] {
                    continue;
                }
                for (k, to) in to.iter_mut().enumerate() {
                    list.clear();
                    list.push(before[v][k]);
                    list.extend(
                        near.of(v)
                            .iter()
                            .filter(|w| !inside[**w as usize])
                            .map(|&w| before[w as usize][k]),
                    );
                    list.sort_unstable_by(f32::total_cmp);
                    let half = list.len() / 2;
                    *to = if list.len() % 2 == 1 {
                        list[half]
                    } else {
                        (list[half - 1] + list[half]) * 0.5
                    };
                }
            }
        });
    }
    Intensities {
        white: all.iter().map(|a| a[0]).collect(),
        gray: all.iter().map(|a| a[1]).collect(),
        border: all.iter().map(|a| a[2]).collect(),
    }
}

/// The image half a millimetre inside and outside of a point.
#[inline(always)]
pub(crate) fn sides(image: &Image, q: &Four, n: &Four) -> (f64, f64) {
    let to = |by: f64| std::array::from_fn(|k| f64::from(q[k]) + by * f64::from(n[k]));
    (image.at(to(-0.5)), image.at(to(0.5)))
}

/// How the surface's pairs of curvatures and its normals' dots are spread, and how its two intensities go together.
#[derive(Clone, Debug)]
pub(crate) struct Spread {
    /// The logarithms of the pairs' frequencies, the first curvature's bins side by side; each axis's first value and bin.
    pairs: Vec<f32>,
    from: [f32; 2],
    size: [f32; 2],
    /// The means of the two curvatures over their usual values.
    pub curvatures: [f32; 2],
    /// The logarithms of the frequencies of the dots of a vertex's normal with the ways to its neighbours; the first bin and its size.
    dots: Vec<f32>,
    first_dot: f64,
    dot_size: f64,
    /// The frequencies of pairs of intensities (inside, outside).
    pub joint: Grid,
    pub logs: Logs,
}

const BINS: usize = 100;

/// The mean of a histogram over the bins that hold a hundredth of its largest count or more.
pub(crate) fn usual_mean(h: &Histogram) -> f32 {
    let most = h
        .counts
        .iter()
        .fold(0f32, |m, &c| if c > m { c } else { m });
    let (mut sum, mut count) = (0f32, 0f32);
    for (b, &c) in h.counts.iter().enumerate() {
        if f64::from(c) >= 0.01 * f64::from(most) {
            sum += (h.bins[b] - h.bin_size / 2.0) * c;
            count += c;
        }
    }
    sum / count
}

/// Counts of none made `floor`, and all of them divided by `by`.
fn frequencies(h: &mut Histogram, floor: f32, by: f32) {
    for c in &mut h.counts {
        if *c == 0.0 {
            *c = floor;
        }
        *c /= by;
    }
}

pub(crate) fn smoothed(p: &mut Process, h: &Histogram) -> Result<Histogram, Stop> {
    let mut copy = h.clone();
    match p.histo_smooth(&mut copy, Output::New, 2.0)? {
        Returned::New(s) => Ok(s),
        _ => Ok(copy),
    }
}

/// The distribution of the curvatures' pairs.
pub(crate) struct Pairs {
    pub image: Vec<f32>,
    pub from: [f32; 2],
    pub size: [f32; 2],
    pub means: [f32; 2],
    /// The two curvatures' own distributions.
    pub each: [Histogram; 2],
}

pub(crate) fn curvature_pairs(k: &[[f32; 2]]) -> Pairs {
    let (mut low, mut high) = ([100_000f32; 2], [-100_000f32; 2]);
    for q in k {
        for a in 0..2 {
            if q[a] < low[a] {
                low[a] = q[a];
            }
            if q[a] > high[a] {
                high[a] = q[a];
            }
        }
    }
    let low = low.map(|l| if l < -3.0 { -3.0 } else { l });
    let high = high.map(|h| if h > 3.0 { 3.0 } else { h });
    let size: [f32; 2] = std::array::from_fn(|a| (high[a] - low[a]) / BINS as f32);
    let mut each_one = [0, 1].map(|a| {
        let mut h = Histogram::new(BINS as i32);
        h.bin_size = size[a];
        // (each bin from the one before: observed)
        h.bins[0] = low[a];
        for b in 1..BINS {
            h.bins[b] = h.bins[b - 1] + size[a];
        }
        h
    });
    let mut image = vec![0f32; BINS * BINS];
    for q in k {
        let bin = [0, 1].map(|a| (((q[a] - low[a]) / size[a]) as i32).clamp(0, BINS as i32 - 1));
        for a in 0..2 {
            each_one[a].counts[bin[a] as usize] += 1.0;
        }
        image[bin[1] as usize * BINS + bin[0] as usize] += 1.0;
    }
    for h in &mut each_one {
        frequencies(h, 0.01, k.len() as f32);
    }
    let mut sum = 0f32;
    for x in 0..BINS {
        for y in 0..BINS {
            let c = &mut image[y * BINS + x];
            if c.abs() < f32::EPSILON {
                *c = 0.1;
            }
            sum += *c;
        }
    }
    for c in &mut image {
        *c /= sum;
    }
    Pairs {
        image,
        from: low,
        size,
        means: [usual_mean(&each_one[0]), usual_mean(&each_one[1])],
        each: each_one,
    }
}

/// The distribution of the dots of the vertices' normals with the ways to their neighbours. (Its product where a sum is meant is
/// FreeSurfer's, FS-627.)
fn normal_dots(p: &mut Process, s: &Shape) -> Result<Histogram, Stop> {
    let dots = || {
        (0..s.vertices()).flat_map(|v| {
            let (q, n) = (s.at[v], s.normal[v]);
            s.rings.within(v, 1).iter().map(move |&w| {
                let o = s.at[w as usize];
                let d = [o[0] - q[0], o[1] - q[1], o[2] - q[2]];
                d[1] * n[1] * d[2] * n[2] + d[0] * n[0]
            })
        })
    };
    let (mut low, mut high) = (100_000f32, -100_000f32);
    for d in dots() {
        if d < low {
            low = d;
        }
        if d > high {
            high = d;
        }
    }
    let mut h = Histogram::new(BINS as i32);
    h.bin_size = (high - low) / (BINS - 2) as f32;
    h.bins[0] = low - h.bin_size;
    for b in 1..BINS {
        h.bins[b] = h.bins[b - 1] + h.bin_size;
    }
    let mut n = 0;
    for d in dots() {
        let b = (((d - h.bins[0]) / h.bin_size) as i32).clamp(0, BINS as i32 - 1);
        h.counts[b as usize] += 1.0;
        n += 1;
    }
    frequencies(&mut h, 0.01, n as f32);
    smoothed(p, &h)
}

/// The frequencies of the pairs of intensities at the vertices that are in no defect.
fn joint(p: &mut Process, i: &Intensities, inside: &[bool]) -> Result<Grid, Stop> {
    const SIDE: usize = 256;
    let mut h = vec![0f32; SIDE * SIDE];
    for (v, _) in inside.iter().enumerate().filter(|(_, d)| !**d) {
        let (x, y) = (p.nint(i.white[v].into()), p.nint(i.gray[v].into()));
        if !(0..256).contains(&x) || i.gray[v] < 0.0 || y > 255 {
            let b = p.nint(i.border[v].into());
            let t = format!("gray/white vals out of [0 255] range ({x}, {b})");
            p.error_exit(codes::BAD_PARM, t.as_bytes())?;
            return Err(Stop::Exit(1));
        }
        h[y as usize * SIDE + x as usize] += 1.0;
    }
    let mut sum = 0f32;
    for x in 0..SIDE {
        for y in 0..SIDE {
            let c = &mut h[y * SIDE + x];
            if c.abs() < f32::EPSILON {
                *c = 0.1;
            }
            sum += *c;
        }
    }
    for c in &mut h {
        *c /= sum;
    }
    Ok(Grid::of([SIDE, SIDE, 1], h))
}

impl Spread {
    /// From every vertex's curvatures, the surface whose dots are counted, and the intensities outside the defects.
    pub fn new(
        p: &mut Process,
        curvatures: &[[f32; 2]],
        dots: &Shape,
        i: &Intensities,
        inside: &[bool],
    ) -> Result<Spread, Stop> {
        let logs = Logs {
            glibc: super::GLIBC,
        };
        let pairs = curvature_pairs(curvatures);
        let h = normal_dots(p, dots)?;
        Ok(Spread {
            pairs: pairs.image.iter().map(|&c| logs.single(c)).collect(),
            from: pairs.from,
            size: pairs.size,
            curvatures: pairs.means,
            dots: h.counts.iter().map(|&c| logs.single(c)).collect(),
            first_dot: h.bins[0].into(),
            dot_size: h.bin_size.into(),
            joint: joint(p, i, inside)?,
            logs,
        })
    }

    /// How usual a pair of curvatures is.
    #[inline(always)]
    pub fn of_curvatures(&self, k: [f32; 2]) -> f32 {
        let b = [0, 1].map(|a| {
            (((k[a] - self.from[a]) / self.size[a]) as i32).clamp(0, BINS as i32 - 1) as usize
        });
        self.pairs[b[1] * BINS + b[0]]
    }

    /// How usual the dots of a vertex's normal with the ways to its neighbours are, on average.
    #[inline(always)]
    pub fn of_dots(&self, q: &Four, n: &Four, near: impl Iterator<Item = Four>) -> f64 {
        let (mut sum, mut count) = (0f64, 0u32);
        for o in near {
            // (the way there in double precision too: observed)
            let way = |k: usize| f64::from(o[k]) - f64::from(q[k]);
            let dot: f64 = (0..3).map(|k| way(k) * f64::from(n[k])).sum();
            let b = (dot - self.first_dot) / self.dot_size;
            sum += f64::from(self.dots[nearest(b).clamp(0, BINS as i32 - 1) as usize]);
            count += 1;
        }
        sum / f64::from(count)
    }

    /// How usual a pair of intensities is.
    #[inline(always)]
    pub fn of_intensities(&self, (white, gray): (f64, f64)) -> f64 {
        self.logs.double(self.joint.at([white, gray, 0.0]))
    }
}

/// The intensities around a defect.
#[derive(Clone, Debug)]
pub(crate) struct Around {
    /// The logarithms of the white and the gray counts.
    pub white: Vec<f32>,
    pub gray: Vec<f32>,
    /// The means of the two and their logarithms.
    pub means: [f32; 2],
    pub mean_logs: [f32; 2],
    /// The two distributions, white and gray.
    pub counts: [Histogram; 2],
}

/// The vertices within four edges of a defect's hull that are in no defect: their intensities' distributions. `near` gives a vertex's
/// neighbours to two edges.
pub(crate) fn around<'a>(
    p: &mut Process,
    hull: &[u32],
    inside: &[bool],
    near: impl Fn(u32) -> &'a [u32],
    i: &Intensities,
    logs: Logs,
) -> Result<Around, Stop> {
    let mut seen = std::collections::HashSet::new();
    let mut list: Vec<u32> = hull.iter().copied().filter(|v| seen.insert(*v)).collect();
    let mut from = 0;
    for _ in 0..2 {
        let to = list.len();
        for k in from..to {
            for &w in near(list[k]) {
                if seen.insert(w) {
                    list.push(w);
                }
            }
        }
        from = to;
    }
    list.retain(|&v| !inside[v as usize]);
    let mut late = false;
    let mut distribution = |of: &[f32]| {
        let mut h = Histogram::new(256);
        for b in 0..256 {
            h.bins[b] = b as f32;
        }
        for &v in &list {
            let b = nearest(of[v as usize].into());
            if b == 256 {
                late = true;
                if p.mode().reproduce() {
                    continue;
                }
            }
            h.counts[b.clamp(0, 255) as usize] += 1.0;
        }
        frequencies(&mut h, 0.1, list.len() as f32);
        smoothed(p, &h)
    };
    let (white, gray) = (distribution(&i.white)?, distribution(&i.gray)?);
    if late {
        p.note(&FS_1528, "an intensity that rounds to 256 beside a defect");
    }
    let means = [usual_mean(&white), usual_mean(&gray)];
    let table = |h: &Histogram| {
        h.counts
            .iter()
            .map(|&c| logs.single(c))
            .collect::<Vec<f32>>()
    };
    let counts = [white, gray];
    let (white, gray) = (table(&counts[0]), table(&counts[1]));
    let bin = |v: f32| nearest(v.into()).clamp(0, 255) as usize;
    Ok(Around {
        mean_logs: [white[bin(means[0])], gray[bin(means[1])]],
        white,
        gray,
        means,
        counts,
    })
}
