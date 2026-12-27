// SPDX-License-Identifier: Apache-2.0
//! The surface between the voxels of a label and the others, or between every two different values, as squares
//! (`specs/mri_tessellate.md` §3).
//!
//! FreeSurfer looks at the twelve faces around every corner of every voxel. Here a row of corners is looked at whole: a row of bytes for
//! each of the faces' directions, joined many at a time, says where the surface has a corner; only there are the faces looked at one by one.

/// A volume of bytes, the first axis fastest.
#[derive(Clone, Copy)]
pub(crate) struct Voxels<'a> {
    pub size: [usize; 3],
    pub of: &'a [u8],
}

/// The squares' limits: one vertex or square fewer than this ends the program.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Limits {
    pub vertices: i64,
    pub squares: i64,
}

/// What went past its limit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Full {
    Vertices,
    Squares,
}

/// A surface of squares: each vertex's place in the lattice of the voxels' corners (column, row, slice).
#[derive(Clone, Debug, Default)]
pub(crate) struct Squares {
    pub vertices: Vec<[u32; 3]>,
    pub squares: Vec<[u32; 4]>,
}

/// Of the faces of a voxel, which begin at a corner of the lattice, in the order they are made there: the voxel's place beside the corner,
/// its neighbour's, and the square's four corners beside the voxel's (each as slice, row, column).
type Side = ([usize; 3], [usize; 3], [[usize; 3]; 4]);
const SIDES: [Side; 6] = [
    (
        [0, 0, 0],
        [1, 0, 0],
        [[0, 0, 0], [0, 0, 1], [0, 1, 1], [0, 1, 0]],
    ),
    (
        [0, 0, 0],
        [0, 1, 0],
        [[0, 0, 0], [1, 0, 0], [1, 0, 1], [0, 0, 1]],
    ),
    (
        [0, 0, 0],
        [0, 0, 1],
        [[0, 0, 0], [0, 1, 0], [1, 1, 0], [1, 0, 0]],
    ),
    (
        [1, 0, 0],
        [0, 0, 0],
        [[1, 0, 0], [1, 1, 0], [1, 1, 1], [1, 0, 1]],
    ),
    (
        [0, 1, 0],
        [0, 0, 0],
        [[0, 1, 0], [0, 1, 1], [1, 1, 1], [1, 1, 0]],
    ),
    (
        [0, 0, 1],
        [0, 0, 0],
        [[0, 0, 1], [1, 0, 1], [1, 1, 1], [0, 1, 1]],
    ),
];

/// The rows of a slice's voxels, and of the corners before them.
struct Row<'a> {
    of: Option<&'a [u8]>,
}

impl<'a> Voxels<'a> {
    /// A row of voxels, when it lies in the volume.
    fn row(&self, z: Option<usize>, y: Option<usize>) -> Row<'a> {
        let [w, h, d] = self.size;
        let at = z.filter(|&z| z < d).zip(y.filter(|&y| y < h));
        Row {
            of: at.map(|(z, y)| &self.of[(z * h + y) * w..][..w]),
        }
    }
}

/// The surface of the voxels of `label`, or between every two different values without one. `tell` is called before every slice.
pub(crate) fn squares(
    v: Voxels,
    label: Option<u8>,
    limits: Limits,
    mut tell: impl FnMut(usize, &Squares),
) -> Result<Squares, Full> {
    let [w, h, d] = v.size;
    let mut out = Squares::default();
    if v.of.is_empty() {
        return Ok(out);
    }
    // the numbers of the corners of this slice and of the next, and whether a corner is one of the surface's
    let wide = w + 1;
    let mut numbers = [vec![0u32; wide * (h + 1)], vec![0u32; wide * (h + 1)]];
    let mut flags = vec![0u8; wide * (h + 1)];
    let mut next = vec![0u8; wide * (h + 1)];
    let count = |z: usize, flags: &mut [u8]| {
        flags.fill(0);
        for (y, to) in flags.chunks_exact_mut(wide).enumerate() {
            corners(v, label, [z, y], to);
        }
    };
    count(0, &mut flags);
    for z in 0..=d {
        tell(z, &out);
        // (the squares that begin in this slice have corners in the next one: these are numbered after the last of this)
        let first = out.vertices.len();
        for (i, _) in flags.iter().enumerate().filter(|(_, f)| **f != 0) {
            numbers[0][i] = out.vertices.len() as u32;
            out.vertices
                .push([(i % wide) as u32, (i / wide) as u32, z as u32]);
        }
        if z < d {
            count(z + 1, &mut next);
            let mut n = out.vertices.len() as u32;
            for (to, _) in numbers[1].iter_mut().zip(&next).filter(|(_, f)| **f != 0) {
                *to = n;
                n += 1;
            }
        }
        for k in first..out.vertices.len() {
            if k as i64 >= limits.vertices - 1 {
                return Err(Full::Vertices);
            }
            let [x, y, _] = out.vertices[k].map(|c| c as usize);
            if x == w || y == h || z == d {
                continue;
            }
            for (own, other, at) in &SIDES {
                let beside = |[a, b, c]: &[usize; 3]| {
                    Some([z.checked_sub(*a)?, y.checked_sub(*b)?, x.checked_sub(*c)?])
                };
                let (Some(own), Some(other)) = (beside(own), beside(other)) else {
                    continue;
                };
                let value = |[z, y, x]: [usize; 3]| v.of[(z * h + y) * w + x];
                let (a, b) = (value(own), value(other));
                let looks = match label {
                    Some(l) => a == l && b != l,
                    None => a != b,
                };
                if !looks {
                    continue;
                }
                if out.squares.len() as i64 >= limits.squares - 1 {
                    return Err(Full::Squares);
                }
                out.squares.push(at.map(|[c, b, a]| {
                    let slice = own[0] + c - z;
                    numbers[slice][(own[1] + b) * wide + own[2] + a]
                }));
            }
        }
        numbers.swap(0, 1);
        std::mem::swap(&mut flags, &mut next);
    }
    Ok(out)
}

/// Which corners of a row are the surface's: those with a face between two of the eight voxels around them.
fn corners(v: Voxels, label: Option<u8>, [z, y]: [usize; 2], to: &mut [u8]) {
    let (before, above) = (z.checked_sub(1), y.checked_sub(1));
    let rows = [
        v.row(before, above).of,
        v.row(before, Some(y)).of,
        v.row(Some(z), above).of,
        v.row(Some(z), Some(y)).of,
    ];
    let apart = |a: u8, b: u8| match label {
        Some(l) => u8::from((a == l) != (b == l)),
        None => u8::from(a != b),
    };
    let w = v.size[0];
    // two rows beside each other: each face has a corner at either end
    for (i, j) in [(0, 1), (2, 3), (0, 2), (1, 3)] {
        if let (Some(a), Some(b)) = (rows[i], rows[j]) {
            if a == b {
                continue;
            }
            for ((to, a), b) in to[..w].iter_mut().zip(a).zip(b) {
                *to |= apart(*a, *b);
            }
            for ((to, a), b) in to[1..].iter_mut().zip(a).zip(b) {
                *to |= apart(*a, *b);
            }
        }
    }
    // two voxels one after the other in a row
    for r in rows.into_iter().flatten() {
        for ((to, a), b) in to[1..w].iter_mut().zip(r).zip(&r[1..]) {
            *to |= apart(*a, *b);
        }
    }
}

impl Squares {
    /// Each square as two triangles, cut along the one or the other diagonal by turns as FreeSurfer's library cuts it.
    pub fn triangles(&self) -> Vec<[u32; 3]> {
        let mut faces = Vec::with_capacity(2 * self.squares.len());
        for &[a, b, c, d] in &self.squares {
            let sum = (1.9 * f64::from(a)).sqrt() + (3.5 * f64::from(b)).sqrt();
            if sum.round() as i64 % 2 == 0 {
                faces.extend([[a, b, d], [c, d, b]]);
            } else {
                faces.extend([[a, b, c], [a, c, d]]);
            }
        }
        faces
    }
}
