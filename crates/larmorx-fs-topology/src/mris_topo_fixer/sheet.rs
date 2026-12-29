// SPDX-License-Identifier: Apache-2.0
//! A patch as a surface in single precision: what lies beside what, which way its faces and vertices look
//! (`specs/mris_topo_fixer.md` §4, §5 steps 3.6 and 4).

use std::sync::Arc;

use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::Mesh;
use larmorx_fs_surf::mesh::Corner;
use larmorx_fs_surf::shape::{Four, Shape};

use super::cloth::{Cloth, lists};
use crate::mris_fix_topology::bend::{Sums, across};
use crate::mris_fix_topology::moves::face_normal;

/// A patch.
#[derive(Clone, Debug, Default)]
pub(crate) struct Sheet {
    pub at: Vec<Four>,
    pub faces: Vec<[u32; 3]>,
    pub own: Vec<Vec<Corner>>,
    pub near: Vec<Vec<u32>>,
    /// The faces' and the vertices' unit normals.
    pub face: Vec<Four>,
    pub normal: Vec<Four>,
}

impl Sheet {
    pub fn new(at: Vec<Four>, faces: Vec<[u32; 3]>) -> Sheet {
        let (own, _) = lists(at.len(), &faces);
        // (around a vertex's faces in order the corner before it, then the one after: another order than the cloth's, observed in the last
        // digits of the curvatures)
        let mut near: Vec<Vec<u32>> = vec![Vec::with_capacity(8); at.len()];
        for t in &faces {
            for k in 0..3 {
                for w in [t[(k + 2) % 3], t[(k + 1) % 3]] {
                    let near = &mut near[t[k] as usize];
                    if !near.contains(&w) {
                        near.push(w);
                    }
                }
            }
        }
        Sheet {
            at,
            faces,
            own,
            near,
            face: Vec::new(),
            normal: Vec::new(),
        }
    }

    pub fn of(c: &Cloth) -> Sheet {
        let at =
            c.at.iter()
                .map(|q| [q[0] as f32, q[1] as f32, q[2] as f32, 0.0]);
        Sheet::new(at.collect(), c.faces.clone())
    }

    pub fn cloth(&self) -> Cloth {
        let at = self
            .at
            .iter()
            .map(|q| [q[0].into(), q[1].into(), q[2].into()]);
        Cloth::new(at.collect(), self.faces.clone())
    }

    /// Whether a vertex lies inside, faces all around it.
    pub fn is_inner(&self, v: usize) -> bool {
        self.near[v].len() == self.own[v].len()
    }

    /// The normals the surface library gives.
    pub fn measure(&mut self, p: &mut Process) {
        let mesh = Arc::new(Mesh::new(self.at.len(), self.faces.clone()));
        let mut s = Shape::new(mesh, std::mem::take(&mut self.at), 1);
        s.measure_normals_alone(p);
        s.measure_triangles(p);
        self.normal = std::mem::take(&mut s.normal);
        self.face = std::mem::take(&mut s.face);
        self.at = s.at;
    }

    /// The faces' normals and the sums of them around the vertices, for the vertices of `list` and their faces.
    pub fn measure_around(&mut self, faces: &[u32], list: &[u32]) {
        for &f in faces {
            let t = self.faces[f as usize];
            self.face[f as usize] = face_normal(t.map(|v| &self.at[v as usize]));
        }
        for &v in list {
            let mut n = [0f32; 3];
            for c in &self.own[v as usize] {
                let f = self.face[c.face()];
                (0..3).for_each(|k| n[k] += f[k]);
            }
            let mut l = ((n[0] * n[0] + n[1] * n[1]) + n[2] * n[2]).sqrt();
            if l < f32::EPSILON {
                l = 1.0;
            }
            self.normal[v as usize] = [n[0] / l, n[1] / l, n[2] / l, 0.0];
        }
    }

    /// The mean curvature at a vertex.
    fn bend(&self, p: &mut Process, v: usize) -> Result<f32, Stop> {
        let (q, n) = (self.at[v], self.normal[v]);
        let ([e1, e2], _) = across(&n);
        let mut sums = Sums::default();
        let (mut low, mut high) = (10_000f32, -10_000f32);
        for &w in &self.near[v] {
            let o = self.at[w as usize];
            let y = [o[0] - q[0], o[1] - q[1], o[2] - q[2]];
            let along = |e: &[f32; 3]| f64::from((e[0] * y[0] + e[1] * y[1]) + e[2] * y[2]);
            let (u, v) = (along(&e1), along(&e2));
            let height = (n[0] * y[0] + n[1] * y[1]) + n[2] * y[2];
            let square = (u * u + v * v) as f32;
            if square >= f32::EPSILON {
                let k = height / square;
                low = low.min(k);
                high = high.max(k);
            }
            sums.add(
                [(u * u) as f32, (2.0 * u * v) as f32, (v * v) as f32],
                height,
            );
        }
        let [k1, k2] = sums.solve(p, high, low)?;
        Ok((f64::from(k1 + k2) * 0.5) as f32)
    }

    /// The mean of the squares of the mean curvatures of the inner vertices.
    pub fn bent(&self, p: &mut Process) -> Result<f64, Stop> {
        let (mut sum, mut n) = (0f64, 0u32);
        for v in (0..self.at.len()).filter(|&v| self.is_inner(v)) {
            let h = self.bend(p, v)?;
            sum += f64::from(h * h);
            n += 1;
        }
        Ok(sum / f64::from(n))
    }
}
