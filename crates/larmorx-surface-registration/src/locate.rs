// SPDX-License-Identifier: Apache-2.0
//! Which triangle of a person's sphere a direction falls in: a walk from a triangle near by, over
//! the border that the direction lies farthest behind, until none is left (the visibility walk of
//! point location in triangulations; Devillers, Pion and Teillaud 2002). Where a sphere holds
//! triangles that are turned over the walk may turn in circles; then every triangle is tried.

use rayon::prelude::*;

use crate::Error;
use crate::icosphere::{Icosphere, Spot, weights};
use crate::surface::Surface;
use crate::vec3::{V3, cross, dot, unit};

/// A sphere's mesh with each triangle's neighbours.
pub struct Mesh {
    /// Unit vectors.
    pub points: Vec<V3>,
    pub faces: Vec<[u32; 3]>,
    /// The triangle across the border opposite each corner (`u32::MAX`: none).
    across: Vec<[u32; 3]>,
}

/// The borders with no second triangle: 0 in a closed surface.
fn open(across: &[[u32; 3]]) -> usize {
    across.iter().flatten().filter(|&&f| f == u32::MAX).count()
}

impl Mesh {
    /// `sphere`, whatever its radius, as unit vectors about the origin.
    pub fn new(sphere: &Surface, name: &str) -> Result<Mesh, Error> {
        sphere.check_sphere(name)?;
        let faces = sphere.faces.clone();
        // each border once from each side, side by side after sorting
        let mut borders: Vec<(u64, u32)> = Vec::with_capacity(faces.len() * 3);
        for (f, v) in faces.iter().enumerate() {
            for k in 0..3 {
                let (a, b) = (v[(k + 1) % 3], v[(k + 2) % 3]);
                let key = (u64::from(a.min(b)) << 32) | u64::from(a.max(b));
                borders.push((key, (3 * f + k) as u32));
            }
        }
        borders.par_sort_unstable();
        let mut across = vec![[u32::MAX; 3]; faces.len()];
        let mut i = 0;
        while i + 1 < borders.len() {
            let ((k1, a), (k2, b)) = (borders[i], borders[i + 1]);
            if k1 == k2 {
                across[a as usize / 3][a as usize % 3] = b / 3;
                across[b as usize / 3][b as usize % 3] = a / 3;
                i += 2;
            } else {
                i += 1;
            }
        }
        let n = open(&across);
        if n > 0 {
            return Err(Error::Input(format!(
                "{name}: not a closed surface: {n} borders of its triangles have no other triangle beside \
                 them (where a part says nothing, keep it and give it the weight 0)"
            )));
        }
        Ok(Mesh {
            points: sphere.points.iter().map(|&p| unit(p)).collect(),
            faces,
            across,
        })
    }

    fn corners(&self, face: u32) -> [V3; 3] {
        self.faces[face as usize].map(|v| self.points[v as usize])
    }

    /// The triangle that the direction `p` falls in, walking from triangle `start`.
    pub fn find(&self, p: V3, start: u32) -> Spot {
        let mut face = start;
        for _ in 0..20_000 {
            let [a, b, c] = self.corners(face);
            let n = [cross(b, c), cross(c, a), cross(a, b)];
            let mut low = 0.0;
            let mut out = 3;
            for (k, &n) in n.iter().enumerate() {
                // the sine of the angle behind the border's plane
                let d = dot(p, n) / dot(n, n).sqrt().max(1e-300);
                if d < low {
                    (low, out) = (d, k);
                }
            }
            if out == 3 || low > -1e-12 {
                return Spot {
                    face,
                    weight: weights(p, a, b, c),
                };
            }
            match self.across[face as usize][out] {
                u32::MAX => break,
                next => face = next,
            }
        }
        self.search(p)
    }

    /// The triangle whose nearest border `p` lies farthest inside (or least outside), of all.
    fn search(&self, p: V3) -> Spot {
        let mut best = (f64::NEG_INFINITY, 0u32);
        for face in 0..self.faces.len() as u32 {
            let [a, b, c] = self.corners(face);
            let d = [cross(b, c), cross(c, a), cross(a, b)]
                .into_iter()
                .map(|n| dot(p, n) / dot(n, n).sqrt().max(1e-300))
                .fold(f64::INFINITY, f64::min);
            if d > best.0 {
                best = (d, face);
            }
        }
        let [a, b, c] = self.corners(best.1);
        Spot {
            face: best.1,
            weight: weights(p, a, b, c),
        }
    }

    /// Where each vertex of `ico`'s level `level` falls: level by level, each new vertex walking
    /// from where one end of the edge it halves fell.
    pub fn find_all(&self, ico: &Icosphere, level: usize) -> Vec<Spot> {
        let mut spots: Vec<Spot> = ico.points[..12]
            .par_iter()
            .map(|&p| self.find(p, 0))
            .collect();
        for l in &ico.levels[1..=level] {
            let first = spots.len();
            let new: Vec<Spot> = (0..l.parents.len())
                .into_par_iter()
                .with_min_len(256)
                .map(|i| self.find(ico.points[first + i], spots[l.parents[i][0] as usize].face))
                .collect();
            spots.extend(new);
        }
        spots
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A regular mesh's vertices found on another regular mesh, turned: the same triangles as the
    /// walk down its levels gives.
    #[test]
    fn the_walk_finds_what_the_levels_find() {
        let ico = Icosphere::new(4);
        let mesh = Mesh::new(
            &Surface {
                points: ico.points.clone(),
                faces: ico.levels[4].faces.clone(),
                ..Surface::default()
            },
            "test",
        )
        .unwrap();
        let turned = |p: V3| {
            unit([
                p[0] + 0.3 * p[1],
                p[1] - 0.3 * p[0] + 0.1 * p[2],
                p[2] - 0.1 * p[1],
            ])
        };
        for (i, &p) in ico.points.iter().enumerate() {
            let q = turned(p);
            // (on a border either side will do: the place is compared, not the triangle)
            let place = |s: Spot| {
                let [a, b, c] = mesh.corners(s.face);
                std::array::from_fn::<f64, 3, _>(|k| {
                    s.weight[0] * a[k] + s.weight[1] * b[k] + s.weight[2] * c[k]
                })
            };
            let by_levels = place(ico.find(q, 4));
            for found in [mesh.find(q, (i * 7 % 5120) as u32), mesh.search(q)] {
                let p = place(found);
                assert!((0..3).all(|k| (p[k] - by_levels[k]).abs() < 1e-9));
            }
        }
        let all = mesh.find_all(&ico, 4);
        for (v, s) in all.iter().enumerate() {
            let k = s.weight.iter().position(|&w| w > 1.0 - 1e-9).unwrap();
            assert_eq!(mesh.faces[s.face as usize][k] as usize, v);
        }
    }

    #[test]
    fn a_triangle_turned_over_does_not_stop_the_walk() {
        let ico = Icosphere::new(3);
        let mut points = ico.points.clone();
        // one vertex pushed over its neighbours: the triangles about it overlap
        let ring = ico.levels[3].ring[200];
        points[200] = unit(crate::vec3::add(
            crate::vec3::scale(points[ring[0] as usize], 2.5),
            crate::vec3::scale(points[200], -1.5),
        ));
        let mesh = Mesh::new(
            &Surface {
                points,
                faces: ico.levels[3].faces.clone(),
                ..Surface::default()
            },
            "test",
        )
        .unwrap();
        for (i, &p) in ico.points.iter().enumerate() {
            let s = mesh.find(p, (i % 1280) as u32);
            assert!((s.weight.iter().sum::<f64>() - 1.0).abs() < 1e-12);
        }
    }
}
