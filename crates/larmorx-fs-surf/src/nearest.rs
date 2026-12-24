// SPDX-License-Identifier: Apache-2.0
//! The vertex nearest to a point (`specs/freesurfer-surfio.md` §148.2), among those that count at the moment it is asked.
//!
//! FreeSurfer looks through the 27 cubes of a table around the point and takes the nearest vertex no farther than a cube is wide; of
//! equals the one it meets first. Here the vertices stand in cubes of a few of them each, looked through from the point outwards until
//! no nearer one can come, and the order of FreeSurfer's cubes decides between equals.

use crate::shape::Four;

/// The vertices of a surface by the small cubes they lie in.
pub struct Nearest {
    low: [f32; 3],
    wide: f32,
    size: [i64; 3],
    first: Vec<u32>,
    items: Vec<u32>,
}

/// How many vertices a cube has, more or less.
const EACH: f64 = 3.0;
/// The most cubes on an axis.
const MOST: f32 = 512.0;
/// Half the cubes on an axis of FreeSurfer's table.
const HALF: f64 = 1000.0;

/// The place of a cube among those FreeSurfer looks through around a point: the eight on the point's own side first.
fn turn(at: &Four, q: [f64; 3], resolution: f64) -> (bool, [i64; 3]) {
    let cube = |c: f64| (c / resolution + HALF) as i64;
    let mut aside = false;
    let mut by = [0i64; 3];
    for k in 0..3 {
        let own = q[k] / resolution + HALF;
        let voxel = own as i64;
        let near = if own - voxel as f64 <= 0.5 { -1 } else { 0 };
        by[k] = cube(at[k].into()) - voxel;
        aside |= by[k] != near && by[k] != near + 1;
    }
    (aside, by)
}

impl Nearest {
    /// The vertices of `at` for which `kept` holds.
    pub fn new(at: &[Four], kept: impl Fn(usize) -> bool) -> Nearest {
        let mut low = [f32::INFINITY; 3];
        let mut high = [f32::NEG_INFINITY; 3];
        let mut n = 0u32;
        for (_, p) in at.iter().enumerate().filter(|(v, _)| kept(*v)) {
            for k in 0..3 {
                low[k] = low[k].min(p[k]);
                high[k] = high[k].max(p[k]);
            }
            n += 1;
        }
        if n == 0 {
            (low, high) = ([0.0; 3], [0.0; 3]);
        }
        // (a surface: its vertices per area, not per volume)
        let long: [f64; 3] = std::array::from_fn(|k| f64::from(high[k] - low[k]).max(1e-3));
        let around = 2.0 * (long[0] * long[1] + long[1] * long[2] + long[2] * long[0]);
        let most = long.iter().fold(0f64, |a, b| a.max(*b)) as f32;
        let wide = ((around / f64::from(n.max(1)) * EACH).sqrt() as f32).max(most / MOST);
        let size = [0, 1, 2].map(|k| ((high[k] - low[k]) / wide) as i64 + 1);
        let mut near = Nearest {
            low,
            wide,
            size,
            first: vec![0; (size[0] * size[1] * size[2]) as usize + 1],
            items: vec![0; n as usize],
        };
        let cells: Vec<Option<usize>> = (at.iter().enumerate())
            .map(|(v, p)| kept(v).then(|| near.place(near.cell(&[p[0], p[1], p[2]]))))
            .collect();
        for c in cells.iter().flatten() {
            near.first[c + 1] += 1;
        }
        for c in 1..near.first.len() {
            near.first[c] += near.first[c - 1];
        }
        let mut next = near.first.clone();
        for (v, c) in cells.iter().enumerate() {
            if let Some(c) = c {
                near.items[next[*c] as usize] = v as u32;
                next[*c] += 1;
            }
        }
        near
    }

    fn cell(&self, p: &[f32; 3]) -> [i64; 3] {
        std::array::from_fn(|k| {
            (((p[k] - self.low[k]) / self.wide).floor() as i64).clamp(0, self.size[k] - 1)
        })
    }

    fn place(&self, [x, y, z]: [i64; 3]) -> usize {
        ((x * self.size[1] + y) * self.size[2] + z) as usize
    }

    /// The vertex nearest to `q` among those for which `free` holds now, and its distance; `None` where none is as near as
    /// `resolution`, the width of the cubes of FreeSurfer's table. `at`: the positions the vertices were put in with.
    pub fn find(
        &self,
        at: &[Four],
        q: [f32; 3],
        resolution: f32,
        free: impl Fn(u32) -> bool,
    ) -> Option<(u32, f32)> {
        let middle = self.cell(&q);
        let q = q.map(f64::from);
        let resolution = f64::from(resolution);
        let limit = resolution * resolution;
        let mut best: Option<(f64, u32)> = None;
        // how far the point is from the sides of a box of cubes around its own
        let reach = |r: i64| {
            (0..3).fold(f64::INFINITY, |least, k| {
                let side = |c: i64| f64::from(self.low[k]) + c as f64 * f64::from(self.wide);
                let (a, b) = (middle[k] - r, middle[k] + r + 1);
                let below = if a <= 0 {
                    f64::INFINITY
                } else {
                    q[k] - side(a)
                };
                let above = if b >= self.size[k] {
                    f64::INFINITY
                } else {
                    side(b) - q[k]
                };
                least.min(below).min(above)
            })
        };
        let last = (0..3).fold(0, |m, k| m.max(middle[k]).max(self.size[k] - 1 - middle[k]));
        for r in 0..=last {
            let range = |k: usize| (middle[k] - r).max(0)..=(middle[k] + r).min(self.size[k] - 1);
            for x in range(0) {
                for y in range(1) {
                    let wall = (x - middle[0]).abs() == r || (y - middle[1]).abs() == r;
                    for z in range(2) {
                        if !wall && (z - middle[2]).abs() != r {
                            continue;
                        }
                        let c = self.place([x, y, z]);
                        let these = self.first[c] as usize..self.first[c + 1] as usize;
                        for &v in &self.items[these] {
                            if !free(v) {
                                continue;
                            }
                            let p = &at[v as usize];
                            let [dx, dy, dz] = [0, 1, 2].map(|k| f64::from(p[k]) - q[k]);
                            let d = dx * dx + dy * dy + dz * dz;
                            let nearer = match best {
                                None => true,
                                Some((least, _)) if d != least => d < least,
                                Some((_, w)) => {
                                    let own = (turn(p, q, resolution), v);
                                    own < (turn(&at[w as usize], q, resolution), w)
                                }
                            };
                            if nearer {
                                best = Some((d, v));
                            }
                        }
                    }
                }
            }
            // (a little less than the box's sides: they are rounded)
            let sure = (reach(r) - 1e-3).max(0.0);
            if sure * sure > best.map_or(limit, |b| b.0.min(limit)) {
                break;
            }
        }
        best.filter(|(d, _)| d.sqrt() <= resolution)
            .map(|(d, v)| (v, d.sqrt() as f32))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Beside a look at every vertex, with vertices in one place and points far away.
    #[test]
    fn the_nearest_of_all() {
        let mut state = 3u32;
        let mut draw = |wide: f32| {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (state >> 8) as f32 / (1 << 24) as f32 * wide - wide / 2.0
        };
        let mut at: Vec<Four> = (0..900)
            .map(|_| [draw(30.0), draw(20.0), draw(3.0), 0.0])
            .collect();
        for v in 1..60 {
            at[v * 10] = at[v * 10 - 7];
        }
        let near = Nearest::new(&at, |v| v % 5 != 0);
        for i in 0..4000 {
            let far = if i % 7 == 0 { 90.0 } else { 34.0 };
            let q = [draw(far), draw(24.0), draw(9.0)];
            for resolution in [1.5f32, 10.0] {
                let mut want: Option<(f64, u32)> = None;
                for (v, p) in at.iter().enumerate() {
                    let d: f64 = (0..3)
                        .map(|k| f64::from(p[k]) - f64::from(q[k]))
                        .map(|d| d * d)
                        .sum();
                    let free = v % 5 != 0 && v % 3 != 0;
                    if free && d.sqrt() <= resolution.into() && want.is_none_or(|w| d < w.0) {
                        want = Some((d, v as u32));
                    }
                }
                let have = near.find(&at, q, resolution, |v| v % 3 != 0);
                assert_eq!(have.map(|h| h.0), want.map(|w| w.1), "{q:?}");
            }
        }
    }
}
