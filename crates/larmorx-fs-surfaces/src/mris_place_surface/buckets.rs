// SPDX-License-Identifier: Apache-2.0
//! Vertices by the cube they lie in (`specs/freesurfer-surfio.md` §136.1): who is near whom.
//!
//! The cubes are 1 mm wide or so, a head has millions of them and all but a few are empty: the vertices are listed by columns of cubes, each
//! with its cube's height beside it.

use larmorx_fs_surf::shape::Four;

/// Vertices listed by cube, those of one cube in the order of their numbers.
pub(crate) struct Buckets {
    width: f32,
    low: [i32; 2],
    size: [usize; 2],
    start: Vec<u32>,
    items: Vec<u32>,
    height: Vec<i32>,
}

/// The cube of a point, in single precision.
#[inline(always)]
fn cube(p: &Four, width: f32) -> [i32; 3] {
    [p[0], p[1], p[2]].map(|c| (c / width + 1000.0) as i32)
}

impl Buckets {
    /// The listed ones of the points `at` in cubes `width` mm wide.
    pub fn new(at: &[Four], width: f32, listed: impl Fn(usize) -> bool) -> Buckets {
        let cubes: Vec<[i32; 3]> = at.iter().map(|p| cube(p, width)).collect();
        let mut low = [i32::MAX; 2];
        let mut high = [i32::MIN; 2];
        for c in &cubes {
            for k in 0..2 {
                low[k] = low[k].min(c[k]);
                high[k] = high[k].max(c[k]);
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
        let mut start = vec![0u32; size[0] * size[1] + 2];
        for (v, c) in cubes.iter().enumerate() {
            if listed(v) {
                start[place(c) + 2] += 1;
            }
        }
        for i in 2..start.len() {
            start[i] += start[i - 1];
        }
        let n = start[start.len() - 1] as usize;
        let (mut items, mut height) = (vec![0; n], vec![0; n]);
        for (v, c) in cubes.iter().enumerate() {
            if listed(v) {
                let to = &mut start[place(c) + 1];
                items[*to as usize] = v as u32;
                height[*to as usize] = c[2];
                *to += 1;
            }
        }
        start.pop();
        Buckets {
            width,
            low,
            size,
            start,
            items,
            height,
        }
    }

    /// The vertices in the cube of a point.
    #[inline(always)]
    pub fn around(&self, p: &Four) -> impl Iterator<Item = u32> + '_ {
        let c = cube(p, self.width);
        let [i, j] = [0, 1].map(|k| usize::try_from(i64::from(c[k]) - i64::from(self.low[k])));
        let column = match (i, j) {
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
