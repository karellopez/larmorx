// SPDX-License-Identifier: Apache-2.0
//! The vertices a read moves (`specs/freesurfer-surfio.md` §40, §86 step 7): one whose faces' corner normals add up to
//! nothing (two faces back to back, a fold flat on itself) is moved by up to 0.001 mm an axis, and its neighbours with
//! it, up to five times, each move the hash of the round, the vertex and a counter.
//!
//! The corner normals are made face by face, several faces at a time, and added to their vertices in the order of the
//! faces, which is the order of each vertex's list.

use larmorx_core::wide::{self, Kernel};

use crate::columns::Columns;
use crate::lanes::{LANES, Many, Single, corner_normals};
use crate::measure::shift;
use crate::mesh::Mesh;

/// The sum of every vertex's corner normals.
struct Sums<'a> {
    faces: &'a [[u32; 3]],
    at: &'a Columns,
    sum: &'a mut [[f32; 4]],
}

impl Kernel for Sums<'_> {
    type Out = ();

    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        let (blocks, rest) = self.faces.as_chunks::<LANES>();
        let mut add = |f: &[u32; 3], n: [[f32; 3]; 3]| {
            for (&v, n) in f.iter().zip(n) {
                let s = &mut self.sum[v as usize];
                *s = [s[0] + n[0], s[1] + n[1], s[2] + n[2], 0.0];
            }
        };
        for block in blocks {
            // the block's numbers by corner and axis
            let mut p = [[[0f32; LANES]; 3]; 3];
            for (i, f) in block.iter().enumerate() {
                for k in 0..3 {
                    let v = f[k] as usize;
                    p[k][0][i] = self.at.x[v];
                    p[k][1][i] = self.at.y[v];
                    p[k][2][i] = self.at.z[v];
                }
            }
            let n = corner_normals(p.map(|c| c.map(Many)));
            for (i, f) in block.iter().enumerate() {
                add(f, n.map(|c| c.map(|a| a.0[i])));
            }
        }
        for f in rest {
            add(f, normals_of(self.at, f));
        }
    }
}

/// One face's corner normals.
fn normals_of(at: &Columns, f: &[u32; 3]) -> [[f32; 3]; 3] {
    corner_normals(f.map(|v| at.at(v as usize).map(Single))).map(|c| c.map(|n| n.0))
}

/// Whether a sum of corner normals has a direction.
fn directed(s: [f32; 3]) -> bool {
    ((s[0] * s[0] + s[1] * s[1]) + s[2] * s[2]).sqrt() > 0.0
}

/// The vertices with faces whose corner normals have no direction together.
fn undirected(mesh: &Mesh, at: &Columns) -> Vec<u32> {
    let mut sum = vec![[0f32; 4]; mesh.vertices()];
    wide::run(Sums {
        faces: mesh.faces(),
        at,
        sum: &mut sum,
    });
    sum.iter()
        .enumerate()
        .filter(|(_, s)| !directed([s[0], s[1], s[2]]))
        .map(|(v, _)| v as u32)
        .filter(|&v| !mesh.corners().of(v as usize).is_empty())
        .collect()
}

/// Moves the vertices FreeSurfer's read moves; how many there were.
pub(crate) fn settle(mesh: &Mesh, at: &mut Columns) -> usize {
    let mut kept = undirected(mesh, at);
    let first = kept.len();
    for round in 0..5 {
        if round > 0 {
            kept.retain(|&v| {
                let mut s = [0f32; 3];
                for c in mesh.corners().of(v as usize) {
                    let n = normals_of(at, &mesh.faces()[c.face()])[c.place()];
                    for (s, n) in s.iter_mut().zip(n) {
                        *s += n;
                    }
                }
                !directed(s)
            });
        }
        if kept.is_empty() {
            break;
        }
        for &v in &kept {
            let mut counter = 0;
            let mut moved = |at: &mut Columns, w: usize| {
                let t = at.at(w).map(|c| {
                    let c = c + shift(round, v, counter);
                    counter += 1;
                    c
                });
                at.set(w, t);
            };
            moved(at, v as usize);
            for &w in mesh.neighbours().of(v as usize) {
                moved(at, w as usize);
            }
        }
    }
    first
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A strip of 100 faces, and at its end two faces back to back on a vertex of their own.
    #[test]
    fn only_a_vertex_without_a_direction_moves() {
        let n = 52u32;
        let mut p: Vec<[f32; 3]> = (0..n)
            .map(|i| [i as f32 * 0.7, (i % 2) as f32, (i * i % 7) as f32 * 0.1])
            .collect();
        let mut f: Vec<[u32; 3]> = (0..n - 2)
            .map(|i| {
                if i % 2 == 0 {
                    [i, i + 1, i + 2]
                } else {
                    [i + 1, i, i + 2]
                }
            })
            .collect();
        let flat = Mesh::new(p.len(), f.clone());
        let mut at = Columns::from_triples(p.iter().copied());
        assert_eq!(settle(&flat, &mut at), 0);
        assert_eq!(at, Columns::from_triples(p.iter().copied()));
        p.push([3.0, -4.0, 2.0]);
        f.extend([[0, 1, n], [1, 0, n]]);
        let m = Mesh::new(p.len(), f);
        let mut at = Columns::from_triples(p.iter().copied());
        assert_eq!(settle(&m, &mut at), 1);
        let moved: Vec<usize> = (0..p.len()).filter(|&v| at.at(v) != p[v]).collect();
        assert_eq!(moved, [0, 1, n as usize]);
        for v in moved {
            for (a, b) in at.at(v).iter().zip(p[v]) {
                assert!((a - b).abs() <= 0.0051);
            }
        }
    }

    #[test]
    fn every_width_gives_the_same_sums() {
        let n = 200usize;
        let at = Columns::from_triples((0..n).map(|i| {
            let r = |k: usize| ((i * 7919 + k * 104_729) % 1000) as f32 / 37.0;
            [r(1), r(2), r(3)]
        }));
        let faces: Vec<[u32; 3]> = (0..n as u32 - 2).map(|i| [i, i + 1, i + 2]).collect();
        let sums = |w| {
            let mut sum = vec![[0f32; 4]; n];
            wide::run_at(
                w,
                Sums {
                    faces: &faces,
                    at: &at,
                    sum: &mut sum,
                },
            );
            sum
        };
        let one = sums(wide::Width::Ordinary);
        for w in wide::widths() {
            assert_eq!(one, sums(w));
        }
    }
}
