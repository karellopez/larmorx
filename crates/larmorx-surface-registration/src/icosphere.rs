// SPDX-License-Identifier: Apache-2.0
//! The regular meshes of the unit sphere: an icosahedron whose triangles are split in four, level
//! by level (Baumgardner and Frederickson, SIAM Journal on Numerical Analysis 22, 1985).
//!
//! A level's vertices are the first ones of every finer level, and the four triangles that split
//! triangle `f` are `4f` to `4f + 3` of the next level. The new vertices lie on the great circles
//! of the edges they halve, so the four small triangles tile the large one exactly: finding the
//! triangle a direction falls in is a walk down the levels ([`Icosphere::find`]).

use crate::vec3::{V3, add, cross, dot, unit};

/// A triangle and the weights of its corners.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    pub face: u32,
    pub weight: [f64; 3],
}

/// One level's mesh.
#[derive(Clone, Debug)]
pub struct Level {
    /// How many vertices it has (the first of [`Icosphere::points`]).
    pub vertices: usize,
    /// Each triangle's corners, counterclockwise seen from outside.
    pub faces: Vec<[u32; 3]>,
    /// The two vertices whose edge each new vertex halves, from the previous level's count on.
    pub parents: Vec<[u32; 2]>,
    /// Each vertex's neighbours, counterclockwise; the twelve vertices with five repeat
    /// themselves in the sixth place.
    pub ring: Vec<[u32; 6]>,
    /// The triangle between neighbours `k` and `k + 1`, and which of its corners the vertex is;
    /// the sixth is `u32::MAX` for the twelve.
    pub around: Vec<[(u32, u8); 6]>,
}

/// The meshes of level 0 (12 vertices) to a finest one.
#[derive(Clone, Debug)]
pub struct Icosphere {
    pub points: Vec<V3>,
    pub levels: Vec<Level>,
    /// The directions of the middles of level 0's triangles.
    middles: [V3; 20],
}

/// How many vertices level `l` has.
pub fn vertices(l: usize) -> usize {
    10 * (1 << (2 * l)) + 2
}

impl Icosphere {
    /// Levels 0 to `finest`.
    pub fn new(finest: usize) -> Icosphere {
        let g = (1.0 + 5.0f64.sqrt()) / 2.0;
        let corners = [
            [-1.0, g, 0.0],
            [1.0, g, 0.0],
            [-1.0, -g, 0.0],
            [1.0, -g, 0.0],
            [0.0, -1.0, g],
            [0.0, 1.0, g],
            [0.0, -1.0, -g],
            [0.0, 1.0, -g],
            [g, 0.0, -1.0],
            [g, 0.0, 1.0],
            [-g, 0.0, -1.0],
            [-g, 0.0, 1.0],
        ];
        let mut points: Vec<V3> = corners.into_iter().map(unit).collect();
        points.reserve(vertices(finest) - 12);
        let faces = vec![
            [0, 11, 5],
            [0, 5, 1],
            [0, 1, 7],
            [0, 7, 10],
            [0, 10, 11],
            [1, 5, 9],
            [5, 11, 4],
            [11, 10, 2],
            [10, 7, 6],
            [7, 1, 8],
            [3, 9, 4],
            [3, 4, 2],
            [3, 2, 6],
            [3, 6, 8],
            [3, 8, 9],
            [4, 9, 5],
            [2, 4, 11],
            [6, 2, 10],
            [8, 6, 7],
            [9, 8, 1],
        ];
        let mut levels = vec![Level::new(12, faces, Vec::new())];
        for _ in 0..finest {
            let last = &levels[levels.len() - 1];
            // the new vertex of each edge, kept at the lower end's place in its ring
            let mut middle = vec![[u32::MAX; 6]; last.vertices];
            let mut parents = Vec::with_capacity(last.faces.len() * 3 / 2);
            let mut faces = Vec::with_capacity(last.faces.len() * 4);
            for &[a, b, c] in &last.faces {
                let mut half = |a: u32, b: u32| -> u32 {
                    let (lo, hi) = (a.min(b), a.max(b));
                    let k = (0..6)
                        .find(|&k| last.ring[lo as usize][k] == hi)
                        .expect("an edge's ends are neighbours");
                    let slot = &mut middle[lo as usize][k];
                    if *slot == u32::MAX {
                        *slot = points.len() as u32;
                        points.push(unit(add(points[lo as usize], points[hi as usize])));
                        parents.push([lo, hi]);
                    }
                    *slot
                };
                let (ab, bc, ca) = (half(a, b), half(b, c), half(c, a));
                faces.extend([[a, ab, ca], [ab, b, bc], [ca, bc, c], [ab, bc, ca]]);
            }
            levels.push(Level::new(points.len(), faces, parents));
        }
        let middles = std::array::from_fn(|f| {
            let [a, b, c] = levels[0].faces[f].map(|v| points[v as usize]);
            unit(add(add(a, b), c))
        });
        Icosphere {
            points,
            levels,
            middles,
        }
    }

    /// The sixty rotations that lay the meshes on themselves, and where each carries the vertices of
    /// level `level`: rotation `h` moves vertex `i` onto vertex `to[i]`.
    pub fn symmetries(&self, level: usize) -> Vec<([V3; 3], Vec<u32>)> {
        let at = |v: u32| self.points[v as usize];
        // the vertex that halves the edge of `a` and `b`, by level and the edge's lower end
        let middles: Vec<Vec<[(u32, u32); 6]>> = (1..=level)
            .map(|l| {
                let mut m = vec![[(u32::MAX, 0); 6]; self.levels[l - 1].vertices];
                for (k, &[a, b]) in self.levels[l].parents.iter().enumerate() {
                    let slot = m[a as usize].iter_mut().find(|s| s.0 == u32::MAX);
                    *slot.expect("a vertex has at most six edges") =
                        (b, (self.levels[l - 1].vertices + k) as u32);
                }
                m
            })
            .collect();
        let from = self.levels[0].faces[0].map(at);
        let volume = dot(from[0], cross(from[1], from[2]));
        // the rows that read a point's weights on the first triangle's corners
        let read = [
            cross(from[1], from[2]),
            cross(from[2], from[0]),
            cross(from[0], from[1]),
        ];
        let mut all = Vec::with_capacity(60);
        for face in &self.levels[0].faces {
            for turn in 0..3 {
                let onto = [0, 1, 2].map(|k| at(face[(k + turn) % 3]));
                let m: [V3; 3] = std::array::from_fn(|r| {
                    std::array::from_fn(|c| {
                        (0..3).map(|k| onto[k][r] * read[k][c]).sum::<f64>() / volume
                    })
                });
                let mut to: Vec<u32> = (0..12)
                    .map(|v| {
                        let q = [dot(m[0], at(v)), dot(m[1], at(v)), dot(m[2], at(v))];
                        let near = |w: &u32| dot(q, at(*w)) > 0.9;
                        (0..12).find(near).expect("the corners change places")
                    })
                    .collect();
                for (l, middles) in middles.iter().enumerate() {
                    for &[a, b] in &self.levels[l + 1].parents {
                        let (a, b) = (to[a as usize], to[b as usize]);
                        let edge = middles[a.min(b) as usize].iter().find(|s| s.0 == a.max(b));
                        to.push(edge.expect("an edge is carried onto an edge").1);
                    }
                }
                all.push((m, to));
            }
        }
        all
    }

    /// The finest level's number.
    pub fn finest(&self) -> usize {
        self.levels.len() - 1
    }

    /// The triangle of level `level` that the direction `p` falls in.
    #[inline]
    pub fn find(&self, p: V3, level: usize) -> Spot {
        let at = |v: u32| self.points[v as usize];
        // the icosahedron's triangle whose middle is nearest
        let mut face = 0;
        let mut best = f64::NEG_INFINITY;
        for (f, &m) in self.middles.iter().enumerate() {
            let near = dot(p, m);
            if near > best {
                (best, face) = (near, f);
            }
        }
        for l in 1..=level {
            // the middle one of the four: (ab, bc, ca)
            let [ab, bc, ca] = self.levels[l].faces[4 * face + 3].map(at);
            face = 4 * face
                + if dot(p, cross(ab, ca)) > 0.0 {
                    0
                } else if dot(p, cross(bc, ab)) > 0.0 {
                    1
                } else if dot(p, cross(ca, bc)) > 0.0 {
                    2
                } else {
                    3
                };
        }
        let [a, b, c] = self.levels[level].faces[face].map(at);
        Spot {
            face: face as u32,
            weight: weights(p, a, b, c),
        }
    }
}

/// The corners' weights of the point where the direction `p` crosses the plane of `a`, `b`, `c`,
/// none below 0.
#[inline(always)]
pub(crate) fn weights(p: V3, a: V3, b: V3, c: V3) -> [f64; 3] {
    let w = [
        dot(p, cross(b, c)).max(0.0),
        dot(p, cross(c, a)).max(0.0),
        dot(p, cross(a, b)).max(0.0),
    ];
    let s = w[0] + w[1] + w[2];
    if s > 0.0 {
        [w[0] / s, w[1] / s, w[2] / s]
    } else {
        [1.0, 0.0, 0.0]
    }
}

impl Level {
    fn new(vertices: usize, faces: Vec<[u32; 3]>, parents: Vec<[u32; 2]>) -> Level {
        let none = (u32::MAX, 0u8);
        let mut around = vec![[none; 6]; vertices];
        for (f, v) in faces.iter().enumerate() {
            for (k, &a) in v.iter().enumerate() {
                let slot = around[a as usize]
                    .iter()
                    .position(|s| s.0 == u32::MAX)
                    .expect("a vertex has at most six triangles");
                around[a as usize][slot] = (f as u32, k as u8);
            }
        }
        let mut ring = vec![[0u32; 6]; vertices];
        for (v, slots) in around.iter_mut().enumerate() {
            let n = slots.iter().filter(|s| s.0 != u32::MAX).count();
            // from the first triangle on, each next one starts where the last one ended
            for i in 1..n {
                let (f, k) = slots[i - 1];
                let end = faces[f as usize][(k as usize + 2) % 3];
                let next = (i..n)
                    .find(|&j| {
                        let (f, k) = slots[j];
                        faces[f as usize][(k as usize + 1) % 3] == end
                    })
                    .expect("the triangles around a vertex close");
                slots.swap(i, next);
            }
            ring[v] = [v as u32; 6];
            for i in 0..n {
                let (f, k) = slots[i];
                ring[v][i] = faces[f as usize][(k as usize + 1) % 3];
            }
        }
        Level {
            vertices,
            faces,
            parents,
            ring,
            around,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vec3::scale;

    #[test]
    fn the_levels_are_closed_meshes() {
        let ico = Icosphere::new(4);
        for (l, level) in ico.levels.iter().enumerate() {
            assert_eq!(level.vertices, vertices(l));
            assert_eq!(level.faces.len(), 20 << (2 * l));
            let mut area = 0.0;
            for f in &level.faces {
                let [a, b, c] = f.map(|v| ico.points[v as usize]);
                let volume = dot(a, cross(b, c));
                assert!(volume > 0.0, "counterclockwise from outside");
                area += volume / 2.0;
            }
            assert!(area < 4.0 * std::f64::consts::PI);
            for (v, ring) in level.ring.iter().enumerate() {
                let n = if v < 12 { 5 } else { 6 };
                assert_eq!(ring[5] as usize == v, n == 5);
                for k in 0..n {
                    let (f, c) = level.around[v][k];
                    let f = level.faces[f as usize];
                    assert_eq!(f[c as usize] as usize, v);
                    assert_eq!(f[(c as usize + 1) % 3], ring[k]);
                    assert_eq!(f[(c as usize + 2) % 3], ring[(k + 1) % n]);
                }
            }
        }
    }

    #[test]
    fn sixty_rotations_lay_the_mesh_on_itself() {
        let ico = Icosphere::new(4);
        let all = ico.symmetries(4);
        assert_eq!(all.len(), 60);
        for (i, (m, to)) in all.iter().enumerate() {
            let mut seen = vec![false; ico.points.len()];
            for (p, &t) in ico.points.iter().zip(to) {
                let q = [dot(m[0], *p), dot(m[1], *p), dot(m[2], *p)];
                assert!((dot(q, ico.points[t as usize]) - 1.0).abs() < 1e-12);
                assert!(!std::mem::replace(&mut seen[t as usize], true));
            }
            assert!(all[..i].iter().all(|other| other.1 != *to), "all differ");
        }
    }

    #[test]
    fn a_direction_falls_in_the_triangle_found() {
        let ico = Icosphere::new(5);
        let mut z = 7u64;
        let mut next = || {
            z = z
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            (z >> 11) as f64 / (1u64 << 53) as f64 * 2.0 - 1.0
        };
        for _ in 0..2000 {
            let p = unit([next(), next(), next()]);
            for l in 0..=5 {
                let s = ico.find(p, l);
                let [a, b, c] =
                    ico.levels[l].faces[s.face as usize].map(|v| ico.points[v as usize]);
                let q = add(
                    add(scale(a, s.weight[0]), scale(b, s.weight[1])),
                    scale(c, s.weight[2]),
                );
                let q = unit(q);
                assert!(dot(p, q) > 1.0 - 1e-14, "{p:?} {q:?}");
            }
        }
        // a vertex is found with itself as the only corner
        for v in [0usize, 11, 100, 9000] {
            let s = ico.find(ico.points[v], 5);
            let k = s.weight.iter().position(|&w| w > 1.0 - 1e-12).unwrap();
            assert_eq!(ico.levels[5].faces[s.face as usize][k] as usize, v);
        }
    }
}
