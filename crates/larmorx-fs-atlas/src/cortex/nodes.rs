// SPDX-License-Identifier: Apache-2.0
//! The atlas's spheres and the nearest of their vertices (`specs/mris_ca_label.md` §3.4; `specs/freesurfer-surfio.md`
//! §148.1, §152.2).
//!
//! Many a place lies in the middle between two nodes, and the first one found counts: the vertices are looked at in the
//! order of FreeSurfer's table, whose cells hold them by their numbers. The cells here are one flat list over the box
//! the sphere fills.

use larmorx_fs_core::Process;
use larmorx_fs_core::io::CFile;
use larmorx_fs_core::process::codes;
use rayon::prelude::*;

use super::program::lossy;
use crate::em::program::End;

/// The radius of the atlas's spheres.
pub const RADIUS: f64 = 100.0;

/// An icosahedron's vertices on the sphere, and its longest edge.
pub struct Sphere {
    pub at: Vec<[f32; 3]>,
    pub faces: Vec<[u32; 3]>,
    pub longest: f64,
}

/// `p` moved along its ray to `radius` (§152.2).
fn onto(p: [f32; 3], radius: f64) -> [f32; 3] {
    let c = p.map(f64::from);
    let far = (c[0] * c[0] + c[1] * c[1] + c[2] * c[2]).sqrt();
    let d = if far.abs() < f64::from(f32::EPSILON) {
        0.0
    } else {
        1.0 - radius / far
    };
    c.map(|c| (c - d * c) as f32)
}

/// Positions moved onto the sphere, the middle of their box to 0 first.
pub fn onto_sphere(at: &mut [[f32; 3]]) {
    let (mut lo, mut hi) = ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]);
    for q in &*at {
        for a in 0..3 {
            lo[a] = lo[a].min(q[a]);
            hi[a] = hi[a].max(q[a]);
        }
    }
    // (the middle and the move in single precision: §16)
    let middle = [0, 1, 2].map(|a| 0.5 * (lo[a] + hi[a]));
    at.par_iter_mut().with_min_len(8192).for_each(|q| {
        *q = onto([0, 1, 2].map(|a| q[a] + (0.0 - middle[a])), RADIUS);
    });
}

impl Sphere {
    /// `$FREESURFER_HOME/lib/bem/ic<order>.tri`, on the sphere of 100 mm.
    pub fn read(p: &mut Process, order: i32) -> Result<Option<Sphere>, End> {
        let home = p.env.get("FREESURFER_HOME").unwrap_or(b"(null)").to_vec();
        let name = [&home[..], format!("/lib/bem/ic{order}.tri").as_bytes()].concat();
        let file = match CFile::open_whole(&name) {
            Ok(b) => b,
            Err(e) => {
                p.errno = e;
                let text = format!("read_icosahedron: could not open {}", lossy(&name));
                p.error_printf(codes::NO_FILE, text.as_bytes());
                return Ok(None);
            }
        };
        let text = String::from_utf8_lossy(file.rest());
        let mut words = text.split_ascii_whitespace();
        let mut read = || -> Option<Sphere> {
            let n: usize = words.next()?.parse().ok()?;
            let mut at = Vec::with_capacity(n);
            for _ in 0..n {
                words.next()?;
                let mut q = [0f32; 3];
                for q in &mut q {
                    *q = words.next()?.parse().ok()?;
                }
                at.push(q);
            }
            let m: usize = words.next()?.parse().ok()?;
            let mut faces = Vec::with_capacity(m);
            for _ in 0..m {
                words.next()?;
                let mut f = [0u32; 3];
                for f in &mut f {
                    *f = words.next()?.parse::<u32>().ok()?.checked_sub(1)?;
                    if *f as usize >= n {
                        return None;
                    }
                }
                // (the reader turns the faces round)
                faces.push([f[0], f[2], f[1]]);
            }
            Some(Sphere {
                at,
                faces,
                longest: 0.0,
            })
        };
        let Some(mut s) = read() else {
            return Ok(None);
        };
        onto_sphere(&mut s.at);
        let edge = |a: u32, b: u32| {
            let (a, b) = (s.at[a as usize], s.at[b as usize]);
            let d = [0, 1, 2].map(|k| f64::from(a[k]) - f64::from(b[k]));
            (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()
        };
        s.longest = s
            .faces
            .par_iter()
            .with_min_len(8192)
            .map(|&[a, b, c]| edge(a, b).max(edge(b, c)).max(edge(c, a)))
            .reduce(|| 0.0, f64::max);
        Ok(Some(s))
    }
}

/// The table of a sphere's vertices, by cells twice as wide as its longest edge.
pub struct Cells<'a> {
    at: &'a [[f32; 3]],
    size: f32,
    lo: [i32; 3],
    n: [usize; 3],
    start: Vec<u32>,
    items: Vec<u32>,
}

impl<'a> Cells<'a> {
    pub fn new(s: &'a Sphere) -> Cells<'a> {
        let size = (2.0 * s.longest) as f32;
        // (a vertex's cell in single precision)
        let cell = |q: &[f32; 3]| q.map(|v| (v / size + 1000.0) as i32);
        let (mut lo, mut hi) = ([i32::MAX; 3], [i32::MIN; 3]);
        for q in &s.at {
            let c = cell(q);
            for a in 0..3 {
                lo[a] = lo[a].min(c[a]);
                hi[a] = hi[a].max(c[a]);
            }
        }
        let n = [0, 1, 2].map(|a| (hi[a] - lo[a] + 1).max(0) as usize);
        let place = |c: [i32; 3]| {
            let [x, y, z] = [0, 1, 2].map(|a| (c[a] - lo[a]) as usize);
            (x * n[1] + y) * n[2] + z
        };
        let mut start = vec![0u32; n[0] * n[1] * n[2] + 1];
        for q in &s.at {
            start[place(cell(q)) + 1] += 1;
        }
        for k in 1..start.len() {
            start[k] += start[k - 1];
        }
        let mut next = start.clone();
        let mut items = vec![0u32; s.at.len()];
        for (v, q) in s.at.iter().enumerate() {
            let at = &mut next[place(cell(q))];
            items[*at as usize] = v as u32;
            *at += 1;
        }
        Cells {
            at: &s.at,
            size,
            lo,
            n,
            start,
            items,
        }
    }

    /// The vertices of cell `c` against the best so far.
    #[inline]
    fn look(&self, c: [i32; 3], q: [f64; 3], best: &mut (f64, Option<u32>)) {
        let mut at = [0usize; 3];
        for a in 0..3 {
            let v = c[a] - self.lo[a];
            if v < 0 || v as usize >= self.n[a] {
                return;
            }
            at[a] = v as usize;
        }
        let k = (at[0] * self.n[1] + at[1]) * self.n[2] + at[2];
        for &v in &self.items[self.start[k] as usize..self.start[k + 1] as usize] {
            let p = self.at[v as usize];
            let d = [0, 1, 2].map(|a| f64::from(p[a]) - q[a]);
            let far = d[0] * d[0] + d[1] * d[1] + d[2] * d[2];
            if far < best.0 {
                *best = (far, Some(v));
            }
        }
    }

    /// The vertex nearest to `q` in the 27 cells around its own; the first found of equally near ones.
    pub fn nearest(&self, q: [f32; 3]) -> Option<u32> {
        let size = f64::from(self.size);
        let q = q.map(f64::from);
        let place = q.map(|v| v / size + 1000.0);
        let own = place.map(|v| v as i32);
        // the side of its cell the point lies on
        let side = [0, 1, 2].map(|a| {
            if place[a] - f64::from(own[a]) <= 0.5 {
                -1
            } else {
                0
            }
        });
        let mut best = (1e6f64, None);
        for k in 0..8 {
            let up = [k >> 2 & 1, k >> 1 & 1, k & 1];
            self.look([0, 1, 2].map(|a| own[a] + side[a] + up[a]), q, &mut best);
        }
        if best.0.sqrt() > size / 2.0 {
            for k in 0..27 {
                let off = [k / 9 - 1, k / 3 % 3 - 1, k % 3 - 1];
                let seen = (0..3).all(|a| off[a] == side[a] || off[a] == side[a] + 1);
                if !seen {
                    self.look([0, 1, 2].map(|a| own[a] + off[a]), q, &mut best);
                }
            }
        }
        // (nothing farther than a cell is an answer)
        best.1.filter(|_| best.0.sqrt() <= size)
    }

    /// The nearest vertex of each point.
    pub fn all(&self, points: &[[f32; 3]]) -> Vec<Option<u32>> {
        points
            .par_iter()
            .with_min_len(1024)
            .map(|&q| self.nearest(q))
            .collect()
    }
}
