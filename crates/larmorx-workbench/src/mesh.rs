// SPDX-License-Identifier: Apache-2.0
//! What a surface's triangles say: which vertices an edge joins, whether two surfaces have one mesh.

use rayon::prelude::*;

use crate::surface::Surface;

/// The vertices that an edge joins to each vertex, in the order of their numbers, one list behind the
/// other.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Neighbours {
    /// Where each vertex's list begins, and the end of the last one.
    start: Vec<u32>,
    vertices: Vec<u32>,
}

impl Neighbours {
    pub fn new(vertices: usize, triangles: &[[i32; 3]]) -> Neighbours {
        let mut start = vec![0u32; vertices + 1];
        for &v in triangles.as_flattened() {
            start[v as usize + 1] += 2;
        }
        for i in 0..vertices {
            start[i + 1] += start[i];
        }
        // each triangle names two neighbours of each of its vertices; most come twice
        let mut next = start.clone();
        let mut all = vec![0u32; 6 * triangles.len()];
        for t in triangles {
            for k in 0..3 {
                let at = &mut next[t[k] as usize];
                all[*at as usize] = t[(k + 1) % 3] as u32;
                all[*at as usize + 1] = t[(k + 2) % 3] as u32;
                *at += 2;
            }
        }
        let mut kept = 0;
        let mut from = 0;
        for v in 0..vertices {
            let to = start[v + 1] as usize;
            all[from..to].sort_unstable();
            let first = kept;
            for i in from..to {
                if kept == first || all[kept - 1] != all[i] {
                    all[kept] = all[i];
                    kept += 1;
                }
            }
            start[v] = first as u32;
            from = to;
        }
        start[vertices] = kept as u32;
        all.truncate(kept);
        Neighbours {
            start,
            vertices: all,
        }
    }

    /// How many pairs of a vertex and a neighbour there are.
    pub fn count(&self) -> usize {
        self.vertices.len()
    }

    /// The same in Workbench's order, which decides where no length is known: first the neighbours with lower
    /// numbers, then the others as the vertex's triangles name them, each from the vertex on.
    pub fn as_named(&self, triangles: &[[i32; 3]]) -> Neighbours {
        let mut out = self.clone();
        let mut next: Vec<u32> = (0..self.start.len() - 1)
            .map(|v| self.start[v] + self.of(v).partition_point(|&w| (w as usize) < v) as u32)
            .collect();
        let first = next.clone();
        for t in triangles {
            for k in 0..3 {
                let v = t[k] as usize;
                for w in [t[(k + 1) % 3], t[(k + 2) % 3]].map(|w| w as u32) {
                    let named = first[v] as usize..next[v] as usize;
                    if w as usize > v && !out.vertices[named].contains(&w) {
                        out.vertices[next[v] as usize] = w;
                        next[v] += 1;
                    }
                }
            }
        }
        out
    }

    /// The place of the pair of `v` and its neighbour `w` among all pairs.
    pub fn place(&self, v: u32, w: u32) -> usize {
        let mine = self.of(v as usize);
        let i = mine.iter().position(|&n| n == w);
        self.start[v as usize] as usize + i.expect("a neighbour")
    }

    /// The neighbours of a vertex.
    pub fn of(&self, v: usize) -> &[u32] {
        &self.vertices[self.start[v] as usize..self.start[v + 1] as usize]
    }
}

/// Whether two surfaces have one mesh: as many vertices and triangles, and the same triangles, or the
/// same neighbours of every vertex.
pub fn same_mesh(a: &Surface, b: &Surface) -> bool {
    a.points.len() == b.points.len()
        && a.triangles.len() == b.triangles.len()
        && (a.triangles == b.triangles
            || Neighbours::new(a.points.len(), &a.triangles)
                == Neighbours::new(b.points.len(), &b.triangles))
}

/// A triangle's area.
fn area(t: &[i32; 3], points: &[[f32; 3]]) -> f64 {
    let [a, b, c] = t.map(|v| points[v as usize].map(f64::from));
    let (u, v): ([f64; 3], [f64; 3]) = (
        std::array::from_fn(|k| b[k] - a[k]),
        std::array::from_fn(|k| c[k] - a[k]),
    );
    let n = [
        u[1] * v[2] - u[2] * v[1],
        u[2] * v[0] - u[0] * v[2],
        u[0] * v[1] - u[1] * v[0],
    ];
    0.5 * (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt()
}

/// Each vertex's area: a third of that of each triangle around it.
pub fn areas(surface: &Surface) -> Vec<f32> {
    let third: Vec<f64> = surface
        .triangles
        .par_iter()
        .with_min_len(1 << 14)
        .map(|t| area(t, &surface.points) / 3.0)
        .collect();
    let mut out = vec![0.0f64; surface.points.len()];
    for (t, a) in surface.triangles.iter().zip(third) {
        t.iter().for_each(|&v| out[v as usize] += a);
    }
    out.into_iter().map(|a| a as f32).collect()
}

/// The mean length of the triangles' sides.
pub fn mean_edge(points: &[[f32; 3]], triangles: &[[i32; 3]]) -> f32 {
    let mut edges: Vec<(i32, i32)> = triangles
        .iter()
        .flat_map(|t| [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])])
        .map(|(a, b)| (a.min(b), a.max(b)))
        .collect();
    edges.par_sort_unstable();
    edges.dedup();
    let length = |&(a, b): &(i32, i32)| {
        let (a, b) = (points[a as usize], points[b as usize]);
        let d: [f32; 3] = std::array::from_fn(|k| a[k] - b[k]);
        f64::from((d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt())
    };
    (edges.iter().map(length).sum::<f64>() / edges.len() as f64) as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn neighbours_as_the_triangles_name_them() {
        let t = [[3, 4, 1], [2, 1, 3], [1, 0, 2]];
        let n = Neighbours::new(5, &t).as_named(&t);
        assert_eq!(n.of(1), [0, 3, 4, 2]);
        assert_eq!(n.of(2), [0, 1, 3]);
        assert_eq!(n.of(3), [1, 2, 4]);
    }

    #[test]
    fn neighbours_once_each() {
        let n = Neighbours::new(5, &[[0, 1, 2], [2, 1, 3]]);
        assert_eq!(n.of(0), [1, 2]);
        assert_eq!(n.of(1), [0, 2, 3]);
        assert_eq!(n.of(2), [0, 1, 3]);
        assert_eq!(n.of(3), [1, 2]);
        assert!(n.of(4).is_empty());
        let s = |t: &[[i32; 3]]| Surface {
            points: vec![[0.0; 3]; 4],
            triangles: t.to_vec(),
            ..Surface::default()
        };
        let a = s(&[[0, 1, 2], [2, 1, 3]]);
        assert!(same_mesh(&a, &s(&[[3, 2, 1], [1, 0, 2]])));
        assert!(!same_mesh(&a, &s(&[[0, 1, 2], [0, 1, 3]])));
    }
}
