// SPDX-License-Identifier: Apache-2.0
//! The piece of surface a defect's loops are cut in (`specs/mris_topo_fixer.md` §3): its positions in double precision, and what lies beside
//! what.

use larmorx_fs_surf::mesh::Corner;

/// No face beside an edge.
pub(crate) const NONE: u32 = u32::MAX;

/// A piece of surface that is cut and sewn.
#[derive(Clone, Debug, Default)]
pub(crate) struct Cloth {
    pub at: Vec<[f64; 3]>,
    pub faces: Vec<[u32; 3]>,
    /// Each vertex's faces, in the order of their numbers when nothing was cut yet, and its place in each.
    pub own: Vec<Vec<Corner>>,
    /// Each vertex's neighbours, in the order its faces' corners meet them first.
    pub near: Vec<Vec<u32>>,
}

pub(crate) fn corner(face: usize, place: usize) -> Corner {
    Corner((face as u32) << 2 | place as u32)
}

pub(crate) fn far(a: &[f64; 3], b: &[f64; 3]) -> f64 {
    let d = [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()
}

/// The faces around each of `n` vertices, and the vertices beside it.
#[allow(clippy::type_complexity)]
pub(crate) fn lists(n: usize, faces: &[[u32; 3]]) -> (Vec<Vec<Corner>>, Vec<Vec<u32>>) {
    let mut own: Vec<Vec<Corner>> = vec![Vec::with_capacity(8); n];
    let mut near: Vec<Vec<u32>> = vec![Vec::with_capacity(8); n];
    for (f, t) in faces.iter().enumerate() {
        for (k, &v) in t.iter().enumerate() {
            own[v as usize].push(corner(f, k));
            for &w in t {
                if w != v && !near[v as usize].contains(&w) {
                    near[v as usize].push(w);
                }
            }
        }
    }
    (own, near)
}

impl Cloth {
    pub fn new(at: Vec<[f64; 3]>, faces: Vec<[u32; 3]>) -> Cloth {
        let (own, near) = lists(at.len(), &faces);
        Cloth {
            at,
            faces,
            own,
            near,
        }
    }

    /// Vertices less edges plus faces.
    pub fn euler(&self) -> i64 {
        let ends: usize = self.near.iter().map(Vec::len).sum();
        self.at.len() as i64 - (ends / 2) as i64 + self.faces.len() as i64
    }

    /// The middle of a face.
    pub fn middle(&self, f: usize) -> [f64; 3] {
        let [a, b, c] = self.faces[f].map(|v| &self.at[v as usize]);
        std::array::from_fn(|k| (a[k] + b[k] + c[k]) / 3.0)
    }

    /// The face beyond each of a face's edges, from corner 0 to 1, 1 to 2, 2 to 0.
    pub fn beside(&self, f: usize) -> [u32; 3] {
        let t = self.faces[f];
        std::array::from_fn(|k| {
            let other = t[(k + 1) % 3];
            let list = self.own[t[k] as usize].iter().map(|c| c.face());
            let mut list = list.filter(|&g| g != f && self.faces[g].contains(&other));
            list.next().map_or(NONE, |g| g as u32)
        })
    }
}
