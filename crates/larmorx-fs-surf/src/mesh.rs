// SPDX-License-Identifier: Apache-2.0
//! A surface's faces and what follows from them: the corners around each vertex, its neighbours, the
//! number of edges. Flat lists with one table of starts each, made when they are first asked for.

use std::sync::OnceLock;

/// A corner of a face: the face's number times 4, plus the corner's place in it (0, 1, 2).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Corner(pub u32);

impl Corner {
    /// The face.
    #[inline(always)]
    pub fn face(self) -> usize {
        (self.0 >> 2) as usize
    }

    /// The vertex's place in it.
    #[inline(always)]
    pub fn place(self) -> usize {
        (self.0 & 3) as usize
    }
}

/// A list per vertex, one after the other.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lists<T> {
    start: Vec<u32>,
    items: Vec<T>,
}

impl<T> Lists<T> {
    /// Vertex `v`'s list.
    #[inline(always)]
    pub fn of(&self, v: usize) -> &[T] {
        &self.items[self.start[v] as usize..self.start[v + 1] as usize]
    }

    /// The length of the longest list.
    pub fn longest(&self) -> usize {
        self.start
            .windows(2)
            .map(|w| w[1] - w[0])
            .max()
            .unwrap_or(0) as usize
    }

    /// The lists without those of the vertices that are out, whose own are empty, and without these vertices in the others.
    pub(crate) fn without(&self, out: &[bool]) -> Lists<u32>
    where
        T: Copy + Into<u32>,
    {
        let mut items = Vec::with_capacity(self.items.len());
        let mut start = vec![0];
        for (v, out_too) in out.iter().enumerate() {
            if !out_too {
                let own = self.of(v).iter().map(|&w| w.into());
                items.extend(own.filter(|&w| !out[w as usize]));
            }
            start.push(items.len() as u32);
        }
        Lists { start, items }
    }

    /// All lists' items, vertex by vertex.
    pub fn items(&self) -> &[T] {
        &self.items
    }
}

/// The faces over a number of vertices.
#[derive(Clone, Debug)]
pub struct Mesh {
    vertices: usize,
    faces: Vec<[u32; 3]>,
    corners: OnceLock<Lists<Corner>>,
    neighbours: OnceLock<Lists<u32>>,
    arrangement: OnceLock<std::sync::Arc<crate::average::Arrangement>>,
}

impl PartialEq for Mesh {
    fn eq(&self, other: &Mesh) -> bool {
        self.vertices == other.vertices && self.faces == other.faces
    }
}

impl Mesh {
    /// The faces (three vertex numbers each, counter-clockwise seen from outside) over `vertices` vertices.
    ///
    /// # Panics
    /// When a face names a vertex that is not there, or the faces are 2^30 or more.
    pub fn new(vertices: usize, faces: Vec<[u32; 3]>) -> Mesh {
        assert!(faces.len() < 1 << 30, "a mesh of 2^30 faces or more");
        assert!(
            Mesh::outside(vertices, &faces).is_none(),
            "a face names a vertex the mesh does not have"
        );
        Mesh {
            vertices,
            faces,
            corners: OnceLock::new(),
            neighbours: OnceLock::new(),
            arrangement: OnceLock::new(),
        }
    }

    /// The vertices arranged for passes over their neighbours, by the positions of the first caller.
    pub fn arrangement(&self, at: &[crate::shape::Four]) -> &crate::average::Arrangement {
        self.arrangement
            .get_or_init(|| std::sync::Arc::new(crate::average::Arrangement::new(self, at)))
    }

    /// The first corner whose vertex number is at or above `vertices` (a file's negative number counts too).
    pub fn outside(vertices: usize, faces: &[[u32; 3]]) -> Option<(usize, usize)> {
        let n = vertices.min(u32::MAX as usize) as u32;
        // a block at a time without a branch; the place only in a block that has one
        for (b, block) in faces.chunks(1024).enumerate() {
            let bad = block.iter().fold(false, |bad, f| {
                bad | (f[0] >= n) | (f[1] >= n) | (f[2] >= n)
            });
            if bad {
                for (i, f) in block.iter().enumerate() {
                    if let Some(k) = f.iter().position(|&v| v >= n) {
                        return Some((b * 1024 + i, k));
                    }
                }
            }
        }
        None
    }

    /// The number of vertices.
    pub fn vertices(&self) -> usize {
        self.vertices
    }

    /// The faces.
    pub fn faces(&self) -> &[[u32; 3]] {
        &self.faces
    }

    /// The corners around each vertex, in the order of the faces (`specs/freesurfer-surfio.md` §86, steps 2 and 3): a vertex a
    /// face holds twice has that face twice, both times with its last place.
    pub fn corners(&self) -> &Lists<Corner> {
        self.corners.get_or_init(|| {
            let mut start = vec![0u32; self.vertices + 1];
            for &v in self.faces.as_flattened() {
                start[v as usize + 1] += 1;
            }
            let mut sum = 0;
            for s in &mut start {
                sum += *s;
                *s = sum;
            }
            // each vertex's next free place, in the table of starts moved by one vertex; moved back at the end
            let mut items = vec![Corner(0); 3 * self.faces.len()];
            for (f, q) in self.faces.iter().enumerate() {
                for (k, &v) in q.iter().enumerate() {
                    let last = if q[2] == v {
                        2
                    } else if q[1] == v {
                        1
                    } else {
                        k
                    };
                    let at = &mut start[v as usize];
                    items[*at as usize] = Corner((f as u32) << 2 | last as u32);
                    *at += 1;
                }
            }
            start.copy_within(..self.vertices, 1);
            start[0] = 0;
            Lists { start, items }
        })
    }

    /// Each vertex's neighbours in FreeSurfer's order (§87): around its faces in order, the corner before it, then the one
    /// after it, each when it is not in the list yet.
    pub fn neighbours(&self) -> &Lists<u32> {
        self.neighbours.get_or_init(|| {
            let corners = self.corners();
            let mut start = Vec::with_capacity(self.vertices + 1);
            let mut items: Vec<u32> = Vec::with_capacity(2 * corners.items.len());
            start.push(0);
            for v in 0..self.vertices {
                let from = items.len();
                for c in corners.of(v) {
                    let (f, k) = (self.faces[c.face()], c.place());
                    for n in [f[(k + 2) % 3], f[(k + 1) % 3]] {
                        if !items[from..].contains(&n) {
                            items.push(n);
                        }
                    }
                }
                start.push(items.len() as u32);
            }
            items.shrink_to_fit();
            Lists { start, items }
        })
    }

    /// The mesh with some neighbours taken from the lists, each a vertex and the one it loses; the faces stay.
    pub(crate) fn without_links(&self, gone: &[[u32; 2]]) -> Mesh {
        let near = self.neighbours();
        let mut lists: Vec<Vec<u32>> = (0..self.vertices).map(|v| near.of(v).to_vec()).collect();
        for &[v, w] in gone {
            let list = &mut lists[v as usize];
            if let Some(k) = list.iter().position(|&x| x == w) {
                list.remove(k);
            }
        }
        Mesh::new(self.vertices, self.faces.clone()).with_lists(&lists)
    }

    /// The mesh with its faces' corners in another order (each face the same three vertices); the neighbours' lists stay as they are.
    pub(crate) fn with_corners(&self, faces: Vec<[u32; 3]>) -> Mesh {
        let near = self.neighbours().clone();
        Mesh {
            neighbours: OnceLock::from(near),
            ..Mesh::new(self.vertices, faces)
        }
    }

    /// The mesh with each vertex's neighbours in the order an icosahedron's reader lists them (§89): around its faces in
    /// order, the other two corners in the face's order.
    pub(crate) fn listed_by_faces(self) -> Mesh {
        let mut lists: Vec<Vec<u32>> = vec![Vec::new(); self.vertices];
        for f in &self.faces {
            for k in 0..3 {
                for (i, &n) in f.iter().enumerate() {
                    let list = &mut lists[f[k] as usize];
                    if i != k && !list.contains(&n) {
                        list.push(n);
                    }
                }
            }
        }
        self.with_lists(&lists)
    }

    fn with_lists(self, lists: &[Vec<u32>]) -> Mesh {
        let mut start = vec![0u32];
        for l in lists {
            start.push(start[start.len() - 1] + l.len() as u32);
        }
        let items = lists.concat();
        Mesh {
            neighbours: OnceLock::from(Lists { start, items }),
            ..self
        }
    }

    /// The number of edges: the pairs of vertices some face joins (a vertex joined to itself counts none).
    pub fn edges(&self) -> usize {
        if let Some(n) = self.neighbours.get() {
            return (0..self.vertices)
                .map(|v| n.of(v).iter().filter(|&&w| w as usize > v).count())
                .sum();
        }
        // each face's three pairs under their smaller vertex, then the distinct ones of each short list
        let pairs = |f: &[u32; 3]| [(f[0], f[1]), (f[1], f[2]), (f[2], f[0])];
        let mut start = vec![0u32; self.vertices + 1];
        for f in &self.faces {
            for (a, b) in pairs(f) {
                start[a.min(b) as usize] += 1;
            }
        }
        let mut sum = 0;
        for s in &mut start {
            sum += *s;
            *s = sum;
        }
        let mut items = vec![0u32; 3 * self.faces.len()];
        for f in &self.faces {
            for (a, b) in pairs(f) {
                let at = &mut start[a.min(b) as usize];
                *at -= 1;
                items[*at as usize] = a.max(b);
            }
        }
        let mut edges = 0;
        for v in 0..self.vertices {
            let list = &items[start[v] as usize..start[v + 1] as usize];
            for (i, &w) in list.iter().enumerate() {
                edges += usize::from(w as usize != v && !list[..i].contains(&w));
            }
        }
        edges
    }

    /// The Euler number: vertices less edges plus faces (2 for a closed surface without a handle, 2 less for each handle).
    pub fn euler(&self) -> i64 {
        self.vertices as i64 - self.edges() as i64 + self.faces.len() as i64
    }

    /// The mesh with its vertices renumbered ([`Order`]); the faces keep their order and their corners' order, so that a
    /// sum over a vertex's faces adds the same numbers in the same order.
    pub fn renumbered(&self, order: &Order) -> Mesh {
        let faces = self
            .faces
            .iter()
            .map(|f| f.map(|v| order.new_of[v as usize]))
            .collect();
        Mesh::new(self.vertices, faces)
    }
}

/// A numbering of a surface's vertices beside its file's: along a curve that keeps near vertices near in memory, or any
/// other.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Order {
    old_of: Vec<u32>,
    new_of: Vec<u32>,
}

impl Order {
    /// The order that puts vertex `old_of[i]` at place `i`.
    ///
    /// # Panics
    /// When `old_of` does not name every vertex once.
    pub fn new(old_of: Vec<u32>) -> Order {
        let mut new_of = vec![u32::MAX; old_of.len()];
        for (i, &v) in old_of.iter().enumerate() {
            assert!(
                new_of[v as usize] == u32::MAX,
                "an order names a vertex twice"
            );
            new_of[v as usize] = i as u32;
        }
        Order { old_of, new_of }
    }

    /// The vertex at each place.
    pub fn old_of(&self) -> &[u32] {
        &self.old_of
    }

    /// The place of each vertex.
    pub fn new_of(&self) -> &[u32] {
        &self.new_of
    }

    /// The order that takes this one back.
    #[must_use]
    pub fn inverse(&self) -> Order {
        Order {
            old_of: self.new_of.clone(),
            new_of: self.old_of.clone(),
        }
    }

    /// A column of values in the new order.
    pub fn arranged<T: Copy>(&self, column: &[T]) -> Vec<T> {
        self.old_of.iter().map(|&v| column[v as usize]).collect()
    }

    /// A column of values in the new order given back in the file's.
    pub fn restored<T: Copy>(&self, column: &[T]) -> Vec<T> {
        self.new_of.iter().map(|&v| column[v as usize]).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The octahedron, and a strip of it (two faces fewer).
    fn octahedron() -> Vec<[u32; 3]> {
        vec![
            [0, 1, 4],
            [1, 2, 4],
            [2, 3, 4],
            [3, 0, 4],
            [1, 0, 5],
            [2, 1, 5],
            [3, 2, 5],
            [0, 3, 5],
        ]
    }

    #[test]
    fn lists_of_a_closed_and_an_open_surface() {
        let m = Mesh::new(6, octahedron());
        assert_eq!(m.edges(), 12);
        assert_eq!(m.euler(), 2);
        let c: Vec<(usize, usize)> = m
            .corners()
            .of(0)
            .iter()
            .map(|c| (c.face(), c.place()))
            .collect();
        assert_eq!(c, [(0, 0), (3, 1), (4, 1), (7, 0)]);
        // around the faces in order: the corner before, then the one after
        assert_eq!(m.neighbours().of(0), [4, 1, 3, 5]);
        assert_eq!(m.edges(), 12);
        assert_eq!((m.corners().longest(), m.neighbours().longest()), (4, 4));
        let open = Mesh::new(7, octahedron()[..6].to_vec());
        assert_eq!((open.edges(), open.euler()), (11, 2));
        assert!(open.neighbours().of(6).is_empty());
        assert_eq!(open.neighbours().items().len(), 22);
        assert_eq!(Mesh::new(0, vec![]).euler(), 0);
    }

    #[test]
    fn a_vertex_twice_in_a_face() {
        let m = Mesh::new(3, vec![[0, 0, 1], [0, 1, 2]]);
        assert_eq!(m.edges(), 3);
        let c: Vec<u32> = m.corners().of(0).iter().map(|c| c.0).collect();
        assert_eq!(c, [1, 1, 4]);
        assert_eq!(m.neighbours().of(0), [0, 1, 2]);
        assert_eq!(m.edges(), 3);
    }

    #[test]
    fn a_face_outside() {
        let mut f = vec![[0u32, 1, 2]; 3000];
        assert_eq!(Mesh::outside(3, &f), None);
        f[2047][1] = u32::MAX;
        f[2048][0] = 3;
        assert_eq!(Mesh::outside(3, &f), Some((2047, 1)));
    }

    #[test]
    fn renumbered_and_back() {
        let m = Mesh::new(6, octahedron());
        let o = Order::new(vec![3, 5, 0, 1, 4, 2]);
        let r = m.renumbered(&o);
        let col = [10, 11, 12, 13, 14, 15];
        let new = o.arranged(&col);
        assert_eq!(new, [13, 15, 10, 11, 14, 12]);
        assert_eq!(o.restored(&new), col);
        for (a, b) in m.faces().iter().zip(r.faces()) {
            assert_eq!(a.map(|v| col[v as usize]), b.map(|v| new[v as usize]));
        }
        // the lists keep their order
        let back: Vec<u32> = r
            .neighbours()
            .of(2)
            .iter()
            .map(|&v| o.old_of[v as usize])
            .collect();
        assert_eq!(back, m.neighbours().of(0));
    }
}
