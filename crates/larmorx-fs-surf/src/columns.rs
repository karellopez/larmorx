// SPDX-License-Identifier: Apache-2.0
//! Three numbers per vertex as three columns: the form every loop over a surface's vertices reads.

/// A triple of numbers per vertex (positions, normals), each axis a column of its own.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Columns {
    pub x: Vec<f32>,
    pub y: Vec<f32>,
    pub z: Vec<f32>,
}

impl Columns {
    /// Zeros for `n` vertices.
    pub fn zeros(n: usize) -> Columns {
        Columns {
            x: vec![0.0; n],
            y: vec![0.0; n],
            z: vec![0.0; n],
        }
    }

    /// The columns of a list of triples.
    pub fn from_triples(t: impl ExactSizeIterator<Item = [f32; 3]>) -> Columns {
        let n = t.len();
        let mut c = Columns {
            x: Vec::with_capacity(n),
            y: Vec::with_capacity(n),
            z: Vec::with_capacity(n),
        };
        for [x, y, z] in t {
            c.x.push(x);
            c.y.push(y);
            c.z.push(z);
        }
        c
    }

    /// The number of vertices.
    pub fn len(&self) -> usize {
        self.x.len()
    }

    /// Whether there is no vertex.
    pub fn is_empty(&self) -> bool {
        self.x.is_empty()
    }

    /// Vertex `v`'s triple.
    #[inline(always)]
    pub fn at(&self, v: usize) -> [f32; 3] {
        [self.x[v], self.y[v], self.z[v]]
    }

    /// Sets vertex `v`'s triple.
    #[inline(always)]
    pub fn set(&mut self, v: usize, t: [f32; 3]) {
        self.x[v] = t[0];
        self.y[v] = t[1];
        self.z[v] = t[2];
    }

    /// Every vertex's triple in order.
    pub fn triples(&self) -> impl ExactSizeIterator<Item = [f32; 3]> + '_ {
        (0..self.len()).map(|v| self.at(v))
    }
}
