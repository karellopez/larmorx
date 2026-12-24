// SPDX-License-Identifier: Apache-2.0
//! Vertices by the cube they lie in (`specs/freesurfer-surfio.md` §136.1): who is near whom.

use larmorx_fs_surf::shape::Four;

/// Vertices listed by cube, those of one cube in the order of their numbers.
pub(crate) struct Buckets {
    width: f32,
    low: [i32; 3],
    size: [usize; 3],
    start: Vec<u32>,
    items: Vec<u32>,
}

/// The cube of a point, in single precision.
#[inline(always)]
fn cube(p: &Four, width: f32) -> [i32; 3] {
    std::array::from_fn(|k| (p[k] / width + 1000.0) as i32)
}

impl Buckets {
    /// The listed ones of the points `at` in cubes `width` mm wide.
    pub fn new(at: &[Four], width: f32, listed: impl Fn(usize) -> bool) -> Buckets {
        let cubes: Vec<[i32; 3]> = at.iter().map(|p| cube(p, width)).collect();
        let mut low = [i32::MAX; 3];
        let mut high = [i32::MIN; 3];
        for c in &cubes {
            for k in 0..3 {
                low[k] = low[k].min(c[k]);
                high[k] = high[k].max(c[k]);
            }
        }
        let size: [usize; 3] = std::array::from_fn(|k| (high[k].max(low[k]) - low[k] + 1) as usize);
        let mut b = Buckets {
            width,
            low,
            size,
            start: vec![0; size.iter().product::<usize>() + 1],
            items: Vec::new(),
        };
        let place: Vec<u32> = cubes
            .iter()
            .map(|c| b.place(c).unwrap_or(0) as u32)
            .collect();
        for (v, &c) in place.iter().enumerate() {
            if listed(v) {
                b.start[c as usize + 1] += 1;
            }
        }
        for i in 1..b.start.len() {
            b.start[i] += b.start[i - 1];
        }
        let mut next = b.start.clone();
        b.items = vec![0; b.start[b.start.len() - 1] as usize];
        for (v, &c) in place.iter().enumerate() {
            if listed(v) {
                let to = &mut next[c as usize];
                b.items[*to as usize] = v as u32;
                *to += 1;
            }
        }
        b
    }

    fn place(&self, c: &[i32; 3]) -> Option<usize> {
        let mut at = 0;
        for k in 0..3 {
            let i = usize::try_from(i64::from(c[k]) - i64::from(self.low[k])).ok()?;
            if i >= self.size[k] {
                return None;
            }
            at = at * self.size[k] + i;
        }
        Some(at)
    }

    /// The vertices in the cube of a point.
    #[inline(always)]
    pub fn around(&self, p: &Four) -> &[u32] {
        match self.place(&cube(p, self.width)) {
            Some(c) => &self.items[self.start[c] as usize..self.start[c + 1] as usize],
            None => &[],
        }
    }
}
