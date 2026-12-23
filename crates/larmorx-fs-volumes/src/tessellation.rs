// SPDX-License-Identifier: Apache-2.0
//! The surface between a set of voxels and the others (`specs/mri_binarize.md` §5): every face
//! between a voxel of the set and one that is not, both inside the volume, as two triangles.
//!
//! How many corners, edges and faces it has ([`count`]) needs no surface: the faces are found 64 at
//! a time, and from them the edges and corners they meet at.

use std::sync::Mutex;

use larmorx_fs_core::mri::VolGeom;
use larmorx_fs_core::process::codes;
use larmorx_fs_core::sse::{add32, mul32};
use larmorx_fs_core::{Process, Stop};

use crate::bits::{Bits, share};

/// The most corners and faces FreeSurfer has room for.
const CORNERS: usize = 9_999_999;
const FACES: usize = 19_999_999;

/// The corners, edges and square faces of a surface.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Parts {
    pub corners: i64,
    pub edges: i64,
    pub faces: i64,
}

impl Parts {
    /// The surface's Euler number. (Cutting each square into two triangles adds an edge and a face.)
    pub fn euler(self) -> i64 {
        self.corners - self.edges + self.faces
    }
}

/// A surface of triangles.
pub struct Triangles {
    /// Each vertex's place in the lattice of the voxels' corners: column, row, slice.
    pub vertices: Vec<[i32; 3]>,
    pub faces: Vec<[u32; 3]>,
}

/// The faces of a slice's voxels towards the column, the row and the slice before, a bit each, a
/// row of corners after the other.
struct Faces {
    across: [Vec<u64>; 3],
}

/// The corners' lattice of a set: one more than the voxels on every axis.
struct Lattice<'a> {
    set: &'a Bits,
    /// Words of a row of corners.
    row: usize,
}

impl<'a> Lattice<'a> {
    fn new(set: &'a Bits) -> Lattice<'a> {
        let row = (set.size[0].max(0) as usize + 1).div_ceil(64);
        Lattice { set, row }
    }

    fn faces(&self) -> Faces {
        let n = self.row * (self.set.size[1].max(0) as usize + 1);
        Faces {
            across: std::array::from_fn(|_| vec![0; n]),
        }
    }

    /// The faces of slice `z` (none outside the volume).
    fn slice(&self, z: i32, to: &mut Faces) {
        let [w, h, d] = self.set.size;
        let inside = (0..d).contains(&z);
        let stride = self.set.words_of_row();
        let words = self.set.words();
        let line = |y: i32, z: i32| &words[self.set.row_at(y, z)..][..stride];
        let (last, end) = (w as usize / 64, !(1u64 << (w % 64)));
        for y in 0..=h {
            let at = self.row * y as usize;
            let [x_faces, y_faces, z_faces] = &mut to.across;
            let rows = [x_faces, y_faces, z_faces].map(|f| &mut f[at..at + self.row]);
            if !inside || y == h {
                rows.into_iter().for_each(|r| r.fill(0));
                continue;
            }
            let [across, along, through] = rows;
            let own = line(y, z);
            let mut before = 0;
            for (k, to) in across.iter_mut().enumerate() {
                let word = own.get(k).copied().unwrap_or(0);
                *to = word ^ (word << 1 | before >> 63);
                before = word;
            }
            across[0] &= !1;
            across[last] &= end;
            for (to, other) in [
                (along, (y > 0).then(|| line(y - 1, z))),
                (through, (z > 0).then(|| line(y, z - 1))),
            ] {
                match other {
                    Some(o) => to
                        .iter_mut()
                        .zip(own)
                        .zip(o)
                        .for_each(|((t, a), b)| *t = a ^ b),
                    None => to.fill(0),
                }
            }
        }
    }

    /// Goes through the corners of the slices `from` to `to` (left out): the surface's in each row,
    /// a bit each, and how many parts these slices hold.
    fn corners(&self, from: i32, to: i32, mut each: impl FnMut(i32, i32, &[u64])) -> Parts {
        let rows = self.set.size[1].max(0) as usize + 1;
        let (mut before, mut own) = (self.faces(), self.faces());
        self.slice(from - 1, &mut before);
        let mut parts = Parts::default();
        let mut found = vec![0u64; self.row];
        for z in from..to {
            self.slice(z, &mut own);
            for y in 0..rows {
                let line = |f: &'_ Faces, axis: usize, y: usize, k: usize| {
                    f.across[axis][self.row * y + k]
                };
                let up = |f: &'_ Faces, axis: usize, k: usize| {
                    if y > 0 { line(f, axis, y - 1, k) } else { 0 }
                };
                let (mut any, mut carry) = (0, [0u64; 5]);
                for (k, corners) in found.iter_mut().enumerate().take(self.row) {
                    let faces = [0, 1, 2].map(|a| line(&own, a, y, k));
                    let last = [0, 1].map(|a| line(&before, a, y, k));
                    // a word moved by one column: each corner's face, or edge, on its other side
                    let mut moved = |n: usize, w: u64| {
                        let m = w << 1 | carry[n];
                        carry[n] = w >> 63;
                        m
                    };
                    let [along, along_before, through] =
                        [moved(0, faces[1]), moved(1, last[1]), moved(2, faces[2])];
                    // the edges to the next corner of the slices, the rows and the columns
                    let in_z = faces[0] | up(&own, 0, k) | faces[1] | along;
                    let in_y = faces[0] | last[0] | faces[2] | through;
                    let in_x = faces[1] | last[1] | faces[2] | up(&own, 2, k);
                    let from_z = last[0] | up(&before, 0, k) | last[1] | along_before;
                    // (through and its row before are moved together)
                    let above = up(&own, 2, k);
                    let from_y = up(&own, 0, k) | up(&before, 0, k) | above | moved(3, above);
                    let corner = in_z | in_y | in_x | from_z | from_y | moved(4, in_x);
                    *corners = corner;
                    any |= corner;
                    let ones = |w: u64| i64::from(w.count_ones());
                    parts.corners += ones(corner);
                    parts.edges += ones(in_x) + ones(in_y) + ones(in_z);
                    parts.faces += faces.iter().map(|&f| ones(f)).sum::<i64>();
                }
                if any != 0 {
                    each(z, y as i32, &found);
                }
            }
            std::mem::swap(&mut before, &mut own);
        }
        parts
    }
}

/// How many corners, edges and faces the surface of the set has.
pub fn count(set: &Bits, threads: usize) -> Parts {
    let lattice = Lattice::new(set);
    let slices = set.size[2].max(0) + 1;
    let step = (slices as usize).div_ceil(threads.max(1) * 4).max(8);
    let starts: Vec<i32> = (0..slices).step_by(step).collect();
    let all = Mutex::new(Parts::default());
    share(threads, starts, |from| {
        let part = lattice.corners(from, (from + step as i32).min(slices), |_, _, _| ());
        let mut all = all.lock().unwrap_or_else(|e| e.into_inner());
        all.corners += part.corners;
        all.edges += part.edges;
        all.faces += part.faces;
    });
    all.into_inner().unwrap_or_else(|e| e.into_inner())
}

/// Whether FreeSurfer has room for the surface.
pub fn fits(parts: Parts) -> bool {
    parts.corners <= CORNERS as i64 && parts.faces <= FACES as i64
}

/// A pair of voxels at a corner, the first one's face towards the second: their steps from the
/// corner's own voxel (slice, row, column), the face's side, and which corner of the face this is.
struct Side {
    from: [i32; 3],
    to: [i32; 3],
    side: usize,
    corner: usize,
}

const fn side(from: [i32; 3], to: [i32; 3], side: usize, corner: usize) -> Side {
    Side {
        from,
        to,
        side,
        corner,
    }
}

/// The faces around a corner in the order FreeSurfer makes them.
const SIDES: [Side; 24] = [
    side([0, -1, -1], [-1, -1, -1], 0, 2),
    side([0, -1, 0], [-1, -1, 0], 0, 3),
    side([0, 0, 0], [-1, 0, 0], 0, 0),
    side([0, 0, -1], [-1, 0, -1], 0, 1),
    side([-1, 0, -1], [-1, -1, -1], 2, 2),
    side([-1, 0, 0], [-1, -1, 0], 2, 1),
    side([0, 0, 0], [0, -1, 0], 2, 0),
    side([0, 0, -1], [0, -1, -1], 2, 3),
    side([-1, -1, 0], [-1, -1, -1], 4, 2),
    side([-1, 0, 0], [-1, 0, -1], 4, 3),
    side([0, 0, 0], [0, 0, -1], 4, 0),
    side([0, -1, 0], [0, -1, -1], 4, 1),
    side([-1, -1, -1], [0, -1, -1], 1, 2),
    side([-1, -1, 0], [0, -1, 0], 1, 1),
    side([-1, 0, 0], [0, 0, 0], 1, 0),
    side([-1, 0, -1], [0, 0, -1], 1, 3),
    side([-1, -1, -1], [-1, 0, -1], 3, 2),
    side([-1, -1, 0], [-1, 0, 0], 3, 3),
    side([0, -1, 0], [0, 0, 0], 3, 0),
    side([0, -1, -1], [0, 0, -1], 3, 1),
    side([-1, -1, -1], [-1, -1, 0], 5, 2),
    side([-1, 0, -1], [-1, 0, 0], 5, 1),
    side([0, 0, -1], [0, 0, 0], 5, 0),
    side([0, -1, -1], [0, -1, 0], 5, 3),
];

/// The surface of the set, its vertices and faces in FreeSurfer's order.
pub fn tessellate(p: &mut Process, set: &Bits) -> Result<Triangles, Stop> {
    let [w, h, d] = set.size;
    let lattice = Lattice::new(set);
    let mut vertices: Vec<[i32; 3]> = Vec::new();
    let mut squares: Vec<[u32; 4]> = Vec::new();
    // the number of each voxel's face on each side, for this slice's voxels and the one before's
    let plane = 6 * (w.max(0) as usize) * (h.max(0) as usize);
    let mut numbers = [vec![0u32; plane], vec![0u32; plane]];
    let mut full = None;
    let mut slice = 0;
    lattice.corners(0, d.max(0) + 1, |z, y, row| {
        if full.is_some() {
            return;
        }
        if slice != z {
            slice = z;
            numbers.swap(0, 1);
        }
        for (k, &word) in row.iter().enumerate() {
            let mut left = word;
            while left != 0 {
                let x = 64 * k as i32 + left.trailing_zeros() as i32;
                left &= left - 1;
                if vertices.len() == CORNERS {
                    full = Some("max vertices 10000000 exceeded");
                    return;
                }
                let own = vertices.len() as u32;
                vertices.push([x, y, z]);
                // the eight voxels around the corner: inside the volume, and in the set
                let (mut inside, mut on) = (0u8, 0u8);
                for n in 0..8 {
                    let at = [x - (n & 1), y - (n >> 1 & 1), z - (n >> 2)];
                    if (0..3).all(|k| (0..set.size[k]).contains(&at[k])) {
                        inside |= 1 << n;
                        on |= u8::from(set.has(at)) << n;
                    }
                }
                let bit = |v: [i32; 3]| 1u8 << (-v[2] + 2 * -v[1] + 4 * -v[0]);
                for s in &SIDES {
                    let (a, b) = (bit(s.from), bit(s.to));
                    if inside & a == 0 || inside & b == 0 || on & a == 0 || on & b != 0 {
                        continue;
                    }
                    let [dz, dy, dx] = s.from;
                    // (a face between two slices belongs to the pair met last)
                    let table = usize::from(dz != 0 && s.side != 1);
                    let at = s.side * plane / 6 + ((y + dy) * w + x + dx) as usize;
                    if s.corner == 0 {
                        if squares.len() == FACES {
                            full = Some("max faces 20000000 exceeded");
                            return;
                        }
                        numbers[table][at] = squares.len() as u32;
                        squares.push([0; 4]);
                    }
                    squares[numbers[table][at] as usize][s.corner] = own;
                }
            }
        }
    });
    if let Some(what) = full {
        let text = [&p.progname[..], b": ", what.as_bytes()].concat();
        p.error_exit(codes::NO_MEMORY, &text)?;
    }
    let mut faces = Vec::with_capacity(2 * squares.len());
    for [a, b, c, d] in squares {
        // FreeSurfer's way to cut a square along the one or the other diagonal by turns
        let sum = (1.9 * f64::from(a)).sqrt() + (3.5 * f64::from(b)).sqrt();
        if sum.round() as i64 % 2 == 0 {
            faces.extend([[a, b, d], [c, d, b]]);
        } else {
            faces.extend([[a, b, c], [a, c, d]]);
        }
    }
    Ok(Triangles { vertices, faces })
}

/// Whether the directions of a vertex's faces cancel out: the set's voxels touch each other there by an
/// edge or a corner alone, or are one voxel thin.
pub fn folds_on_itself(at: &[[f32; 3]], faces: &[[u32; 3]]) -> bool {
    let mut sums = vec![[0f32; 3]; at.len()];
    for face in faces {
        let [a, b, c] = face.map(|v| at[v as usize]);
        let less = |a: [f32; 3], b: [f32; 3]| [0, 1, 2].map(|k| a[k] - b[k]);
        let (u, v) = (less(b, a), less(c, a));
        let n = [0, 1, 2].map(|k| {
            let (i, j) = ((k + 1) % 3, (k + 2) % 3);
            u[i] * v[j] - u[j] * v[i]
        });
        let long = n.iter().map(|v| v * v).sum::<f32>().sqrt();
        for v in face {
            let sum = &mut sums[*v as usize];
            (0..3).for_each(|k| sum[k] += n[k] / long);
        }
    }
    // (else the sum is at least the length of one face's direction)
    sums.iter()
        .any(|s| s.iter().map(|v| v * v).sum::<f32>() < 1e-3)
}

/// The vertices' positions in the surfaces' coordinates of a volume of this geometry.
pub fn positions(p: &mut Process, t: &Triangles, g: &VolGeom) -> Result<Vec<[f32; 3]>, Stop> {
    let m = p.surface_ras_from_voxel(&mut g.clone())?;
    let rows = [1, 2, 3].map(|r| [1, 2, 3, 4].map(|c| m.at(r, c)));
    let place = |v: &[i32; 3]| {
        let [x, y, z] = v.map(|n| n as f32 - 0.5);
        rows.map(|r| {
            let s = add32(mul32(r[0], x), mul32(r[1], y));
            add32(add32(s, mul32(r[2], z)), r[3])
        })
    };
    Ok(t.vertices.iter().map(place).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use larmorx_fs_surf::mesh::Mesh;

    /// The counted parts are those of the surface itself, for sets of every density and rows of
    /// one word and of two.
    #[test]
    fn the_counted_parts_are_the_surfaces() {
        let noise = |k: u64| k.wrapping_mul(0x9e37_79b9_7f4a_7c15) >> 40;
        let sizes = [
            [5, 6, 7],
            [15, 12, 14],
            [1, 4, 3],
            [63, 3, 4],
            [64, 5, 3],
            [70, 4, 20],
        ];
        for (n, size) in sizes.into_iter().enumerate() {
            for one_in in [1, 2, 5, 40] {
                let count_of = size.iter().product::<i32>() as u64;
                let bytes: Vec<u8> = (0..count_of)
                    .map(|k| u8::from(noise(1 + k + 7919 * n as u64) % one_in == 0))
                    .collect();
                let set = Bits::of(size, &bytes, |v| v != 0);
                let parts = count(&set, 1);
                assert_eq!(parts, count(&set, 3), "on three threads");
                let mut p = Process::silent(Default::default(), Default::default());
                let t = tessellate(&mut p, &set).unwrap_or_else(|_| panic!("no surface"));
                let mesh = Mesh::new(t.vertices.len(), t.faces);
                assert_eq!(mesh.vertices() as i64, parts.corners, "{size:?} {one_in}");
                assert_eq!(
                    mesh.faces().len() as i64,
                    2 * parts.faces,
                    "{size:?} {one_in}"
                );
                assert_eq!(mesh.euler(), parts.euler(), "{size:?} {one_in}");
            }
        }
    }
}
