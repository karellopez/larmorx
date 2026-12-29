// SPDX-License-Identifier: Apache-2.0
//! Vertices by the cube they lie in (`specs/freesurfer-surfio.md` §136.1): who is near whom.
//!
//! The cubes are 1 mm wide or so, a head has millions of them and all but a few are empty: the vertices are listed by columns of cubes, each
//! with its cube's height beside it.

use larmorx_core::wide::{self, Kernel};
use larmorx_fs_surf::shape::Four;
use larmorx_fs_surf::threads::{each, pieces};

/// How many cubes FreeSurfer's table has on an axis.
const SIDE: i32 = 2000;

/// Vertices listed by cube, those of one cube in the order of their numbers.
pub(crate) struct Buckets {
    width: f32,
    low: [i32; 2],
    size: [usize; 2],
    start: Vec<u32>,
    items: Vec<u32>,
    height: Vec<i32>,
    /// Whether a point outside FreeSurfer's table finds nothing (FS-910).
    bounded: bool,
}

/// The cube of a point, in single precision.
#[inline(always)]
fn cube(p: &Four, width: f32) -> [i32; 3] {
    [p[0], p[1], p[2]].map(|c| (c / width + 1000.0) as i32)
}

/// The cubes of many points: [`cube`] of each.
struct Cubes<'a> {
    at: &'a [Four],
    width: f32,
    to: &'a mut [[i32; 3]],
}

impl Kernel for Cubes<'_> {
    type Out = ();
    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        // (cut towards 0 without a conversion, which would be made one by one: the whole number nearest to a number below 2^22 stands in
        // the last bits of its sum with 2^23)
        const TWO_23: f32 = 8_388_608.0;
        const TOP: f32 = 4_194_304.0;
        let mut far = false;
        for (p, to) in self.at.iter().zip(&mut *self.to) {
            let mut c = [0i32; 4];
            for k in 0..4 {
                let x = p[k] / self.width + 1000.0;
                far |= !(0.0..TOP).contains(&x);
                let sum = x + TWO_23;
                let above = i32::from(sum - TWO_23 > x);
                c[k] = sum.to_bits() as i32 - TWO_23.to_bits() as i32 - above;
            }
            *to = [c[0], c[1], c[2]];
        }
        if far {
            for (p, to) in self.at.iter().zip(self.to) {
                *to = cube(p, self.width);
            }
        }
    }
}

impl Buckets {
    /// The listed ones of the points `at` in cubes `width` mm wide.
    pub fn new(
        at: &[Four],
        width: f32,
        listed: impl Fn(usize) -> bool + Sync,
        threads: usize,
    ) -> Buckets {
        Buckets::make(at, width, listed, false, threads)
    }

    /// The same in FreeSurfer's table of 2,000 cubes on each axis: what lies outside is kept at its edge, and nothing is found
    /// around a point outside (FS-910).
    pub fn bounded(
        at: &[Four],
        width: f32,
        listed: impl Fn(usize) -> bool + Sync,
        threads: usize,
    ) -> Buckets {
        Buckets::make(at, width, listed, true, threads)
    }

    fn make(
        at: &[Four],
        width: f32,
        listed: impl Fn(usize) -> bool + Sync,
        bounded: bool,
        threads: usize,
    ) -> Buckets {
        const SOME: usize = 4096;
        let mut cubes = vec![[0i32; 3]; at.len()];
        let mut ends = vec![([i32::MAX; 2], [i32::MIN; 2]); at.len().div_ceil(SOME)];
        let jobs = pieces(&mut cubes, SOME).into_iter().zip(&mut ends);
        each(threads, jobs.collect(), |((first, cubes), (low, high))| {
            wide::run(Cubes {
                at: &at[first..][..cubes.len()],
                width,
                to: cubes,
            });
            for c in cubes {
                if bounded {
                    *c = c.map(|c| c.clamp(0, SIDE - 1));
                }
                for k in 0..2 {
                    low[k] = low[k].min(c[k]);
                    high[k] = high[k].max(c[k]);
                }
            }
        });
        let mut low = [i32::MAX; 2];
        let mut high = [i32::MIN; 2];
        for (l, h) in ends {
            for k in 0..2 {
                low[k] = low[k].min(l[k]);
                high[k] = high[k].max(h[k]);
            }
        }
        // (a surface so far out that its columns would fill the memory lies outside FreeSurfer's table too)
        let size = [0, 1].map(|k| {
            let n = i64::from(high[k].max(low[k])) - i64::from(low[k]) + 1;
            n.min(20_000) as usize
        });
        let place = |c: &[i32; 3]| {
            let [i, j] =
                [0, 1].map(|k| ((i64::from(c[k]) - i64::from(low[k])) as usize).min(size[k] - 1));
            i * size[1] + j
        };
        // which column each lies in (none: not listed), and how many lie in each slab of columns
        let mut column = vec![u32::MAX; at.len()];
        let mut counts = vec![Vec::new(); at.len().div_ceil(SOME)];
        let jobs = pieces(&mut column, SOME).into_iter().zip(&mut counts);
        each(threads, jobs.collect(), |((first, column), counts)| {
            *counts = vec![0u32; size[0]];
            for (i, to) in column.iter_mut().enumerate() {
                if listed(first + i) {
                    let c = place(&cubes[first + i]);
                    counts[c / size[1]] += 1;
                    *to = c as u32;
                }
            }
        });
        let slabs: Vec<usize> = (0..size[0])
            .map(|i| counts.iter().map(|c| c[i] as usize).sum())
            .collect();
        let n = slabs.iter().sum::<usize>();
        // each thread takes some slabs and looks through all points for theirs
        let (mut items, mut height) = (vec![0; n], vec![0; n]);
        let mut start = vec![0u32; size[0] * size[1] + 1];
        let share = n.div_ceil(threads).max(1);
        let mut jobs = Vec::new();
        {
            let (mut items, mut height) = (&mut items[..], &mut height[..]);
            let mut starts = &mut start[..size[0] * size[1]];
            let (mut slab, mut before) = (0, 0);
            while slab < size[0] {
                let (first, mut count) = (slab, 0);
                while slab < size[0] && (count < share || slab == first) {
                    count += slabs[slab];
                    slab += 1;
                }
                let own;
                (own, starts) = starts.split_at_mut((slab - first) * size[1]);
                let (a, b);
                (a, items) = items.split_at_mut(count);
                (b, height) = height.split_at_mut(count);
                jobs.push((first * size[1], before, own, a, b));
                before += count;
            }
        }
        each(threads, jobs, |(first, before, start, items, height)| {
            let own = |c: u32| (c as usize).wrapping_sub(first);
            for &c in &column {
                if let Some(count) = start.get_mut(own(c)) {
                    *count += 1;
                }
            }
            let mut sum = 0;
            for s in start.iter_mut() {
                sum += std::mem::replace(s, sum);
            }
            for (v, &c) in column.iter().enumerate() {
                if let Some(to) = start.get_mut(own(c)) {
                    items[*to as usize] = v as u32;
                    height[*to as usize] = cubes[v][2];
                    *to += 1;
                }
            }
            // (each one's number is its list's end now: the next one's start)
            start.rotate_right(1);
            start[0] = 0;
            start.iter_mut().for_each(|s| *s += before as u32);
        });
        start[size[0] * size[1]] = n as u32;
        Buckets {
            width,
            low,
            size,
            start,
            items,
            height,
            bounded,
        }
    }

    /// The vertices in the cube of a point.
    #[inline(always)]
    pub fn around(&self, p: &Four) -> impl Iterator<Item = u32> + '_ {
        self.cube(cube(p, self.width))
    }

    /// The vertices in the cube of a point and in those up to `by` cubes away on each axis.
    pub fn about(&self, p: &Four, by: i32) -> impl Iterator<Item = u32> + '_ {
        let [x, y, z] = cube(p, self.width);
        let side = move || -by..=by;
        side()
            .flat_map(move |i| side().map(move |j| (i, j)))
            .flat_map(move |(i, j)| side().map(move |k| [x + i, y + j, z + k]))
            .flat_map(|c| self.cube(c))
    }

    /// Whether FreeSurfer's table does not reach to a point.
    pub fn is_beyond(&self, p: &Four) -> bool {
        !cube(p, self.width).iter().all(|c| (0..SIDE).contains(c))
    }

    #[inline(always)]
    fn cube(&self, c: [i32; 3]) -> impl Iterator<Item = u32> + '_ {
        let [i, j] = [0, 1].map(|k| usize::try_from(i64::from(c[k]) - i64::from(self.low[k])));
        let column = match (i, j) {
            _ if self.bounded && !c.iter().all(|c| (0..SIDE).contains(c)) => 0..0,
            (Ok(i), Ok(j)) if i < self.size[0] && j < self.size[1] => {
                let c = i * self.size[1] + j;
                self.start[c] as usize..self.start[c + 1] as usize
            }
            _ => 0..0,
        };
        let height = &self.height[column.clone()];
        height
            .iter()
            .zip(&self.items[column])
            .filter(move |(h, _)| **h == c[2])
            .map(|(_, v)| *v)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each point's cube holds, in order, the points a look at all of them finds there.
    #[test]
    fn beside_every_point() {
        let mut state = 5u32;
        let mut draw = || {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (state >> 8) as f32 / (1 << 24) as f32
        };
        for (reach, width) in [(6.0, 1.0), (9.0, 1.37), (3000.0, 1.0)] {
            let at: Vec<Four> = (0..900)
                .map(|i| {
                    let p = [0; 3].map(|_| reach * (draw() - 0.5));
                    let p = if i % 9 == 0 { p.map(f32::round) } else { p };
                    [p[0], p[1], p[2], 0.0]
                })
                .collect();
            let near = Buckets::new(
                &at,
                width,
                |v| v % 7 != 0,
                1 + at.len() % 2 + usize::from(width > 1.0) * 2,
            );
            for p in &at {
                let want = (0..at.len() as u32)
                    .filter(|&w| w % 7 != 0 && cube(&at[w as usize], width) == cube(p, width));
                assert!(near.around(p).eq(want));
                let c = cube(p, width);
                let mut want: Vec<u32> = (0..at.len() as u32)
                    .filter(|&w| {
                        let q = cube(&at[w as usize], width);
                        w % 7 != 0 && (0..3).all(|k| (q[k] - c[k]).abs() <= 1)
                    })
                    .collect();
                let mut got: Vec<u32> = near.about(p, 1).collect();
                want.sort_unstable();
                got.sort_unstable();
                assert_eq!(got, want);
            }
            assert_eq!(near.around(&[1e9, 0.0, 0.0, 0.0]).count(), 0);
        }
    }
}
