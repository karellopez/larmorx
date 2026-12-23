// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! Which faces of a surface can meet, found fast (relay 79 of track D; larmorx's own arrangement of
//! `utils/mrishash.cpp`'s tests, [`crate::mht`]): FreeSurfer lists every face in the voxels it
//! touches and compares a face with those listed in its own voxels by `tri_tri_intersect`. Here the
//! faces are listed by the boxes of voxels around them ([`Grid`]), which any two faces with a
//! common voxel share; the pairs `tri_tri_intersect` surely answers no to are dropped many at a
//! time ([`Batch`]); and only for a pair that meets are the two faces' voxels worked out
//! ([`crate::mht::triangle_voxels`]), to know whether FreeSurfer's table would have shown one to the
//! other. The answers are its own. For [`crate::mht::Crossings`] and the surface placement's time
//! step.

// The loops over a batch index its columns by lane.
#![allow(clippy::needless_range_loop)]

use larmorx_core::wide::{self, Kernel};
use std::io::Write;

use larmorx_core::defects::Notices;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::Fatal;

use crate::mht::{VOXEL_RES, triangle_voxels};
use crate::mris::Mris;
use crate::par;
use crate::tritri::tri_tri_intersect;

/// Coordinates beyond this (mm) are left to the table itself (it ends at 1,000 mm).
pub const FAR: f32 = 900.0;
/// A face's box of more voxels is left to the table itself.
pub const MAX_BOX: i64 = 4096;
/// The longest face box (voxels) of a surface whose faces apart need no exact test ([`meet`]).
pub const TAME: i64 = 16;
/// The gap between two boxes, in mm, past which the triangles are apart.
pub const APART: f32 = 1e-3;
/// `EPSILON` (`tritri.cpp`).
pub const EPSILON: f64 = 0.000001;

/// A point, in mm.
pub type P = [f32; 3];

/// A face's box in voxels (both ends inside), each end's three numbers in the lower three 16-bit
/// fields of a word.
#[derive(Clone, Copy, Debug, Default)]
pub struct VoxBox {
    lo: u64,
    hi: u64,
}

/// The top bits of the three fields (a voxel number is below 2,000).
pub const TOPS: u64 = 0x8000_8000_8000;

/// Three numbers in one word.
#[inline]
pub fn pack(v: [i32; 3]) -> u64 {
    (v[0] as u64 & 0xffff) | (v[1] as u64 & 0xffff) << 16 | (v[2] as u64 & 0xffff) << 32
}

/// The number in field `k`.
#[inline]
pub fn field(w: u64, k: usize) -> i32 {
    (w >> (16 * k)) as i32 & 0xffff
}

impl VoxBox {
    pub fn lo(&self) -> [i32; 3] {
        std::array::from_fn(|k| field(self.lo, k))
    }

    pub fn hi(&self) -> [i32; 3] {
        std::array::from_fn(|k| field(self.hi, k))
    }

    /// Its voxels.
    pub fn count(&self) -> i64 {
        let (l, h) = (self.lo(), self.hi());
        (0..3).map(|k| i64::from(h[k] - l[k] + 1)).product()
    }

    /// Whether it is at most [`TAME`] voxels long.
    pub fn tame(&self) -> bool {
        let (l, h) = (self.lo(), self.hi());
        (0..3).all(|k| i64::from(h[k] - l[k] + 1) <= TAME)
    }

    /// Whether the box is at most [`SMALL`] voxels long.
    #[inline]
    pub fn small(&self) -> bool {
        let (lo, hi) = (self.lo(), self.hi());
        (0..3).all(|k| hi[k] - lo[k] < SMALL)
    }

    /// The box around both.
    #[inline]
    #[must_use]
    pub fn with(&self, b: &VoxBox) -> VoxBox {
        let (l, m, h, i) = (self.lo(), b.lo(), self.hi(), b.hi());
        VoxBox {
            lo: pack(std::array::from_fn(|k| l[k].min(m[k]))),
            hi: pack(std::array::from_fn(|k| h[k].max(i[k]))),
        }
    }

    /// Whether two boxes share a voxel: no field of one's start is above the other's end (each
    /// difference keeps the top bit lent to it). The fourth fields are not looked at.
    #[inline(always)]
    pub fn touches(&self, b: &VoxBox) -> bool {
        const F: u64 = 0xffff_ffff_ffff;
        ((self.hi & F | TOPS) - (b.lo & F)) & ((b.hi & F | TOPS) - (self.lo & F)) & TOPS == TOPS
    }
}

/// The faces by place, in cells of 2 x 2 x 2 voxels: a face whose box is at most [`SMALL`] voxels
/// long is listed once, in the cell of its box's first voxel, and looked for from as far before a
/// box as that; the others are listed in every cell of their boxes.
#[derive(Debug, Default)]
pub struct Grid {
    small: Lists,
    large: Lists,
}

/// See [`Grid`].
pub const SMALL: i32 = 3;

/// A face's box with its number in the fourth fields.
#[derive(Clone, Copy, Debug, Default)]
pub struct Item(pub VoxBox);

impl Item {
    pub fn new(vox: VoxBox, fno: u32) -> Item {
        let f = u64::from(fno);
        Item(VoxBox {
            lo: vox.lo | (f & 0xffff) << 48,
            hi: vox.hi | (f >> 16) << 48,
        })
    }

    #[inline]
    pub fn fno(&self) -> usize {
        (self.0.lo >> 48 | self.0.hi >> 48 << 16) as usize
    }
}

/// Faces listed in cells, in slabs along x (one per thread).
#[derive(Debug, Default)]
pub struct Lists {
    lo: [i32; 3],
    dims: [i32; 3],
    /// Each x's slab.
    slab_of: Vec<u32>,
    slabs: Vec<Slab>,
}

#[derive(Debug, Default)]
pub struct Slab {
    /// Its first x.
    x0: i32,
    off: Vec<u32>,
    faces: Vec<Item>,
}

impl Lists {
    /// The faces listed in the cells `place` gives for their boxes, on `threads` threads.
    pub fn fill(
        &mut self,
        boxes: &[VoxBox],
        place: impl Fn(&VoxBox) -> Option<VoxBox> + Sync,
        threads: usize,
    ) {
        let ps = par::parts(threads, boxes.len());
        let ends = par::run_parts(&ps, vec![(); ps.len()], |a, b, ()| {
            let (mut lo, mut hi) = ([i32::MAX; 3], [i32::MIN; 3]);
            for b in boxes[a..b].iter().filter_map(&place) {
                let (l, h) = (b.lo(), b.hi());
                for k in 0..3 {
                    lo[k] = lo[k].min(l[k]);
                    hi[k] = hi[k].max(h[k]);
                }
            }
            (lo, hi)
        });
        let (mut lo, mut hi) = ([i32::MAX; 3], [i32::MIN; 3]);
        for (a, b) in ends {
            for k in 0..3 {
                lo[k] = lo[k].min(a[k]);
                hi[k] = hi[k].max(b[k]);
            }
        }
        if lo[0] > hi[0] {
            *self = Lists::default();
            return;
        }
        self.lo = lo;
        self.dims = std::array::from_fn(|k| hi[k] - lo[k] + 1);
        let nx = self.dims[0] as usize;
        // the slabs' bounds: about as many faces in each
        let mut count = vec![0u32; nx];
        let mut total = 0u64;
        for b in boxes.iter().filter_map(&place) {
            count[(field(b.lo, 0) - lo[0]) as usize] += 1;
            total += 1;
        }
        let t = threads.max(1).min(nx);
        let mut starts = vec![0usize];
        let mut sum = 0u64;
        for (x, &c) in count.iter().enumerate() {
            if starts.len() < t && sum * t as u64 >= total * starts.len() as u64 && x > 0 {
                starts.push(x);
            }
            sum += u64::from(c);
        }
        self.slab_of.clear();
        for x in 0..nx {
            let s = starts.partition_point(|&a| a <= x) - 1;
            self.slab_of.push(s as u32);
        }
        self.slabs.resize_with(starts.len(), Slab::default);
        let (dy, dz) = (self.dims[1] as usize, self.dims[2] as usize);
        let ends: Vec<usize> = starts[1..].iter().copied().chain([nx]).collect();
        let parts: Vec<(usize, usize)> = starts.iter().copied().zip(ends).collect();
        par::run_parts(&parts, self.slabs.iter_mut().collect(), |x0, x1, s| {
            s.x0 = x0 as i32;
            let cells = (x1 - x0) * dy * dz;
            s.off.clear();
            s.off.resize(cells + 1, 0);
            // each box's cells inside this slab
            let each = |f: &mut dyn FnMut(usize, Item)| {
                for (fno, &vox) in boxes.iter().enumerate() {
                    let Some(b) = place(&vox) else { continue };
                    let item = Item::new(vox, fno as u32);
                    let (l, h) = (b.lo(), b.hi());
                    for x in (l[0] - lo[0]).max(x0 as i32)..=(h[0] - lo[0]).min(x1 as i32 - 1) {
                        for y in l[1]..=h[1] {
                            let row = ((x - x0 as i32) as usize * dy + (y - lo[1]) as usize) * dz;
                            for z in l[2]..=h[2] {
                                f(row + (z - lo[2]) as usize, item);
                            }
                        }
                    }
                }
            };
            each(&mut |c, _| s.off[c] += 1);
            let mut at = 0u32;
            for o in s.off.iter_mut() {
                let c = *o;
                *o = at;
                at += c;
            }
            s.faces.clear();
            s.faces.resize(at as usize, Item::default());
            let (off, faces) = (&mut s.off, &mut s.faces);
            each(&mut |c, f| {
                faces[off[c] as usize] = f;
                off[c] += 1;
            });
            // (each cell's start is where the one before it ended)
            for c in (1..=cells).rev() {
                off[c] = off[c - 1];
            }
            off[0] = 0;
        });
    }

    /// `f(faces)` for each run along z of the cells `lo..=hi`: the faces listed there.
    #[inline]
    pub fn runs(&self, lo: [i32; 3], hi: [i32; 3], mut f: impl FnMut(&[Item])) {
        let clip = |k: usize| {
            (
                (lo[k] - self.lo[k]).max(0),
                (hi[k] - self.lo[k]).min(self.dims[k] - 1),
            )
        };
        let ((x0, x1), (y0, y1), (z0, z1)) = (clip(0), clip(1), clip(2));
        if z0 > z1 {
            return;
        }
        let (dy, dz) = (self.dims[1] as usize, self.dims[2] as usize);
        for x in x0..=x1 {
            let s = &self.slabs[self.slab_of[x as usize] as usize];
            for y in y0..=y1 {
                let row = ((x - s.x0) as usize * dy + y as usize) * dz;
                let (a, b) = (s.off[row + z0 as usize], s.off[row + z1 as usize + 1]);
                f(&s.faces[a as usize..b as usize]);
            }
        }
    }
}

impl Grid {
    /// The faces of the boxes listed, on `threads` threads.
    pub fn fill(&mut self, boxes: &[VoxBox], threads: usize) {
        self.small.fill(
            boxes,
            |b| {
                let c = pack(b.lo().map(cell));
                b.small().then_some(VoxBox { lo: c, hi: c })
            },
            threads,
        );
        self.large.fill(
            boxes,
            |b| {
                (!b.small()).then_some(VoxBox {
                    lo: pack(b.lo().map(cell)),
                    hi: pack(b.hi().map(cell)),
                })
            },
            threads,
        );
    }

    /// The faces whose boxes share a voxel with `q`, once each, put in `near`.
    #[inline]
    pub fn near(&self, q: VoxBox, near: &mut Vec<Item>) {
        near.clear();
        let hi = q.hi().map(cell);
        let from = q.lo().map(|l| cell(l - SMALL + 1));
        self.small.runs(from, hi, |l| {
            let n = near.len();
            near.resize(n + l.len(), Item::default());
            let mut k = n;
            let to = &mut near[..];
            for &g in l {
                // (written always, kept when it is near: no branch)
                to[k] = g;
                k += usize::from(g.0.touches(&q));
            }
            near.truncate(k);
        });
        if self.large.dims[0] == 0 {
            return;
        }
        // (a face listed in several cells is met several times)
        let n = near.len();
        self.large.runs(q.lo().map(cell), hi, |l| {
            for &g in l {
                if g.0.touches(&q) && near[n..].iter().all(|h| h.fno() != g.fno()) {
                    near.push(g);
                }
            }
        });
    }
}

/// The cell of a voxel along an axis.
#[inline]
pub fn cell(v: i32) -> i32 {
    v >> 1
}

/// The voxel box of a box in mm, a little widened (a point of a face computed along its edges can
/// fall just outside its corners' box).
#[inline]
pub fn vox_box(lo: P, hi: P) -> VoxBox {
    let v = |x: f64| (x + 1000.0) as i32;
    VoxBox {
        lo: pack(lo.map(|x| v(f64::from(x) - 1e-5))),
        hi: pack(hi.map(|x| v(f64::from(x) + 1e-5))),
    }
}

/// The box of three points.
#[inline]
pub fn box_of(p: [P; 3]) -> (P, P) {
    let mut lo = p[0];
    let mut hi = p[0];
    for q in &p[1..] {
        for k in 0..3 {
            lo[k] = lo[k].min(q[k]);
            hi[k] = hi[k].max(q[k]);
        }
    }
    (lo, hi)
}

/// Whether two triangles' boxes are more than [`APART`] apart.
#[inline]
pub fn apart(p: [P; 3], q: [P; 3]) -> bool {
    let ((a, b), (c, d)) = (box_of(p), box_of(q));
    (0..3).any(|k| c[k] - b[k] > APART || a[k] - d[k] > APART)
}

#[inline]
pub fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// The plane of a triangle as `tri_tri_intersect` makes it: its normal (twice its area long) and
/// `-normal . v0`.
#[inline]
pub fn plane(v: [[f64; 3]; 3]) -> ([f64; 3], f64) {
    let sub = |a: [f64; 3], b: [f64; 3]| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    let (e1, e2) = (sub(v[1], v[0]), sub(v[2], v[0]));
    let n = [
        e1[1] * e2[2] - e1[2] * e2[1],
        e1[2] * e2[0] - e1[0] * e2[2],
        e1[0] * e2[1] - e1[1] * e2[0],
    ];
    (n, -dot(n, v[0]))
}

/// `tri_tri_intersect`'s first answer: the three signed distances from a plane on one side of it.
#[inline]
pub fn one_side(d: [f64; 3]) -> bool {
    d[0] * d[1] > 0.0 && d[0] * d[2] > 0.0 && d.iter().any(|d| d.abs() > EPSILON)
}

/// The near faces taken together.
pub const LANES: usize = 64;

/// Near faces in columns: what tells, for many at once, that a moved face cannot meet them.
pub struct Batch {
    pub n: usize,
    pub item: [Item; LANES],
    corner: [[u32; LANES]; 3],
    /// Their corners' places less the vertex's.
    p: [[f32; LANES]; 9],
    /// Their planes: the normal and the distance of the vertex's place; the margin of a side.
    plane: [[f32; LANES]; 4],
    margin: [f32; LANES],
    /// Not 0: the face in hand cannot meet it.
    pub out: [u32; LANES],
}

impl Default for Batch {
    fn default() -> Batch {
        Batch {
            n: 0,
            item: [Item::default(); LANES],
            corner: [[0; LANES]; 3],
            p: [[0.0; LANES]; 9],
            plane: [[0.0; LANES]; 4],
            margin: [0.0; LANES],
            out: [0; LANES],
        }
    }
}

impl Batch {
    /// The lanes the loops run over: the faces' and as many as fill the last block of 16 (what
    /// those say is not looked at), so that no lane is left to be done alone.
    #[inline(always)]
    fn lanes(&self) -> usize {
        self.n.min(LANES).next_multiple_of(16)
    }

    #[inline]
    pub fn put(&mut self, g: Item, corners: [u32; 3], p: [P; 3], o: P) {
        let i = self.n % LANES;
        self.item[i] = g;
        for c in 0..3 {
            self.corner[c][i] = corners[c];
            for k in 0..3 {
                self.p[3 * c + k][i] = p[c][k] - o[k];
            }
        }
        self.n = i + 1;
    }

    /// The faces' planes, in `float` ([`Batch::one_side_for_certain`]).
    pub fn planes(&mut self, reach: f32) {
        wide::run(Planes { b: self, reach });
    }

    #[inline(always)]
    fn make_planes(&mut self, reach: f32) {
        let p = &self.p;
        for i in 0..self.lanes().min(LANES) {
            let e = |a: usize| p[a][i] - p[a % 3][i];
            let (a0, a1, a2) = (e(3), e(4), e(5));
            let (b0, b1, b2) = (e(6), e(7), e(8));
            let n0 = a1 * b2 - a2 * b1;
            let n1 = a2 * b0 - a0 * b2;
            let n2 = a0 * b1 - a1 * b0;
            self.plane[0][i] = n0;
            self.plane[1][i] = n1;
            self.plane[2][i] = n2;
            self.plane[3][i] = -(n0 * p[0][i] + n1 * p[1][i] + n2 * p[2][i]);
            // (the sum of the squares is at least the largest one)
            let e2 = (a0 * a0 + a1 * a1 + a2 * a2) + (b0 * b0 + b1 * b1 + b2 * b2);
            self.margin[i] = 1e-5 * e2 * reach + 2e-6;
        }
    }

    /// The faces that have one of the corners `shared` or no voxel in the box `vox`.
    #[inline]
    pub fn cannot_meet(&mut self, shared: &[u32], vox: &VoxBox) {
        wide::run(Shares {
            b: self,
            shared,
            vox,
        });
    }

    #[inline(always)]
    fn mark_shares(&mut self, shared: &[u32], vox: &VoxBox) {
        let n = self.lanes().min(LANES);
        for i in 0..n {
            self.out[i] = u32::from(!vox.touches(&self.item[i].0));
        }
        let c = &self.corner;
        for &s in shared {
            for i in 0..n {
                self.out[i] |= u32::from((c[0][i] == s) | (c[1][i] == s) | (c[2][i] == s));
            }
        }
    }

    /// The faces that, for certain, do not meet the face `f`: those that lie on one side of its
    /// plane or that leave it on one side of theirs (`tri_tri_intersect` then answers no at its
    /// first or second question, in `double`), and those whose box is apart from its box with no
    /// corner near the other's plane ([`meet`]). In `float`, relative to a point near them all
    /// (`o`), with a margin above the arithmetic's error: with `e` a triangle's longest side and
    /// `reach` the farthest corner's distance, its normal is within `5e-7 e^2` and a distance from
    /// its plane within `6e-6 e^2 reach` of the exact value.
    #[inline]
    pub fn one_side_for_certain(&mut self, f: &[P; 3], o: P, reach: f32) {
        wide::run(Sides {
            b: self,
            f,
            o,
            reach,
        });
    }

    #[inline(always)]
    fn mark_sides(&mut self, f: &[P; 3], o: P, reach: f32) {
        let sub = |a: P, b: P| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
        let (e1, e2) = (sub(f[1], f[0]), sub(f[2], f[0]));
        let n = [
            e1[1] * e2[2] - e1[2] * e2[1],
            e1[2] * e2[0] - e1[0] * e2[2],
            e1[0] * e2[1] - e1[1] * e2[0],
        ];
        let v = f.map(|p| sub(p, o));
        let d = -(n[0] * v[0][0] + n[1] * v[0][1] + n[2] * v[0][2]);
        let e = e1.iter().chain(&e2).fold(0f32, |m, x| m.max(x.abs()));
        let m = 1e-5 * e * e * reach + 2e-6;
        // (a normal's part twice an area: far below the size [`meet`] still takes for ordinary)
        let small = n.iter().all(|n| n.abs() < 90.0);
        let (lo, hi) = box_of(v);
        let (c, q) = (&self.p, &self.plane);
        for i in 0..self.lanes().min(LANES) {
            let sides = |a: f32, b: f32, c: f32, m: f32| {
                let above = (a > m) & (b > m) & (c > m);
                let below = (a < -m) & (b < -m) & (c < -m);
                let clear = (a.abs() > m) & (b.abs() > m) & (c.abs() > m);
                (above | below, clear)
            };
            let at = |k: usize| n[0] * c[k][i] + n[1] * c[k + 1][i] + n[2] * c[k + 2][i] + d;
            let (one, clear) = sides(at(0), at(3), at(6), m);
            let of = |v: P| q[0][i] * v[0] + q[1][i] * v[1] + q[2][i] * v[2] + q[3][i];
            let (other, clear2) = sides(of(v[0]), of(v[1]), of(v[2]), self.margin[i]);
            let small2 = (q[0][i].abs() < 90.0) & (q[1][i].abs() < 90.0) & (q[2][i].abs() < 90.0);
            // (twice [`APART`]: the places are taken less `o` here)
            let away = |k: usize| {
                let (a, b, c) = (c[k][i], c[3 + k][i], c[6 + k][i]);
                (a.min(b).min(c) - hi[k] > 2.0 * APART) | (lo[k] - a.max(b).max(c) > 2.0 * APART)
            };
            let apart = (away(0) | away(1) | away(2)) & clear & clear2 & small & small2;
            self.out[i] |= u32::from(one | other | apart);
        }
    }
}

/// [`Batch`]'s loops in the processor's widest vectors ([`wide`]; relay 81 of track D): what they
/// mark is the same at any width.
struct Planes<'a> {
    b: &'a mut Batch,
    reach: f32,
}

impl Kernel for Planes<'_> {
    type Out = ();
    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        self.b.make_planes(self.reach);
    }
}

struct Shares<'a> {
    b: &'a mut Batch,
    shared: &'a [u32],
    vox: &'a VoxBox,
}

impl Kernel for Shares<'_> {
    type Out = ();
    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        self.b.mark_shares(self.shared, self.vox);
    }
}

struct Sides<'a> {
    b: &'a mut Batch,
    f: &'a [P; 3],
    o: P,
    reach: f32,
}

impl Kernel for Sides<'_> {
    type Out = ();
    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        self.b.mark_sides(self.f, self.o, self.reach);
    }
}

/// `tri_tri_intersect(v, u)` where `u` is not on one side of `v`'s plane (its normal `n1`, the
/// distances `du`). `apart`: the triangles' boxes are more than [`APART`] mm apart along an axis.
///
/// Two triangles apart do not meet, and the routine says so unless it takes a corner to lie in the
/// other's plane: it compares the pieces of the line the planes share, and each piece's ends are
/// computed on the triangle's own edges, to better than a thousandth of [`APART`] while every
/// distance from the planes is above its `EPSILON` and the triangles are of ordinary size. So it
/// is only asked where a distance is that small or the boxes are not apart.
#[inline]
pub fn meet(v: [[f64; 3]; 3], n1: [f64; 3], du: [f64; 3], u: [[f64; 3]; 3], apart: bool) -> bool {
    if apart {
        let (n2, d2) = plane(u);
        let dv = v.map(|v| dot(n2, v) + d2);
        if one_side(dv) {
            return false;
        }
        let clear = |d: [f64; 3]| d.iter().all(|d| d.abs() > EPSILON);
        let small = |n: [f64; 3]| n.iter().all(|n| n.abs() < 100.0);
        if clear(du) && clear(dv) && small(n1) && small(n2) {
            return false;
        }
    }
    tri_tri_intersect(v[0], v[1], v[2], u[0], u[1], u[2]) != 0
}

/// Whether each face of `mris` meets another that shares no corner with it, as `MHTdoesFaceIntersect`
/// answers from a fresh table of the current positions at 1 mm; `None` for a surface with
/// coordinates or faces out of the ordinary (the table itself must be asked).
pub(crate) fn crossing_faces(g: &Globals, mris: &Mris) -> Result<Option<Vec<bool>>, Fatal> {
    let nf = usize::try_from(mris.nfaces).unwrap_or(0);
    let threads = g.threads;
    let place = |f: usize| -> Option<([u32; 3], [P; 3])> {
        let v = mris.face(f).v;
        let mut c = [0u32; 3];
        let mut p = [[0f32; 3]; 3];
        for k in 0..3 {
            c[k] = u32::try_from(v[k]).ok()?;
            let v = mris.vertices.as_deref()?.get(v[k] as usize)?;
            p[k] = [v.x, v.y, v.z];
        }
        let plain = p.iter().flatten().all(|x| x.abs() < FAR);
        plain.then_some((c, p))
    };
    // the faces in the order of their places (blocks of 8 mm, then of 2 mm)
    let mut faces: Vec<(u64, u32)> = Vec::with_capacity(nf);
    let mut at: Vec<([u32; 3], [P; 3])> = Vec::with_capacity(nf);
    for f in 0..nf {
        let Some(x) = place(f) else {
            return Ok(None);
        };
        let q = x.1[0].map(|x| (x + 1000.0) as u64);
        let key = |s: u32| q.iter().fold(0u64, |k, q| k << 9 | (q >> s & 0x1ff));
        faces.push((key(3) << 27 | key(1), f as u32));
        at.push(x);
    }
    faces.sort_unstable();
    let at: Vec<_> = faces.iter().map(|&(_, f)| at[f as usize]).collect();
    let rip: Vec<bool> = faces
        .iter()
        .map(|&(_, f)| mris.face(f as usize).ripflag != 0)
        .collect();
    let boxes: Vec<VoxBox> = at
        .iter()
        .map(|(_, p)| {
            let (a, b) = box_of(*p);
            vox_box(a, b)
        })
        .collect();
    if boxes.iter().any(|b| b.count() > MAX_BOX) {
        return Ok(None);
    }
    let tame = boxes.iter().all(VoxBox::tame);
    let mut grid = Grid::default();
    grid.fill(&boxes, threads);
    let ps = par::parts(threads, nf);
    let mut hit = vec![false; nf];
    let items: Vec<_> = par::cut(&mut hit, &ps)
        .into_iter()
        .map(|h| {
            let mut g = g.clone();
            g.notices = Notices::new(g.notices.mode());
            (h, g)
        })
        .collect();
    let done = par::run_parts(&ps, items, |lo, _, (hits, mut gl)| {
        let (mut near, mut b) = (Vec::new(), Box::<Batch>::default());
        for (i, hit) in hits.iter_mut().enumerate() {
            let i = lo + i;
            if rip[i] {
                continue;
            }
            let (corners, p) = &at[i];
            grid.near(boxes[i], &mut near);
            let o = p[0];
            // (every near face shares a voxel with this one: within its box and theirs)
            let reach = 2.0 * TAME as f32 + 4.0;
            let mut next = 0;
            while next < near.len() && !*hit {
                b.n = 0;
                while next < near.len() && b.n < LANES {
                    let n = near[next];
                    next += 1;
                    if !rip[n.fno()] {
                        let (c, q) = at[n.fno()];
                        b.put(n, c, q, o);
                    }
                }
                b.cannot_meet(corners, &boxes[i]);
                if tame {
                    b.planes(reach);
                    b.one_side_for_certain(p, o, reach);
                }
                for k in 0..b.n {
                    if b.out[k] == 0 && meets(&mut gl, *p, at[b.item[k].fno()].1, tame)? {
                        *hit = true;
                        break;
                    }
                }
            }
        }
        Ok::<_, Fatal>(())
    });
    for d in done {
        d?;
    }
    let mut out = vec![false; nf];
    for (&(_, f), h) in faces.iter().zip(hit) {
        out[f as usize] = h;
    }
    Ok(Some(out))
}

/// Whether the triangle `v` meets `u` and shares a voxel with it.
fn meets(g: &mut Globals, v: [P; 3], u: [P; 3], tame: bool) -> Result<bool, Fatal> {
    let wide = |t: [P; 3]| t.map(|p| p.map(f64::from));
    let (v64, u64) = (wide(v), wide(u));
    let (n, d) = plane(v64);
    let du = u64.map(|u| dot(n, u) + d);
    if one_side(du) || !meet(v64, n, du, u64, tame && apart(v, u)) {
        return Ok(false);
    }
    let sink: &mut dyn Write = &mut std::io::sink();
    let mine = triangle_voxels(g, sink, VOXEL_RES, v64)?;
    let its = triangle_voxels(g, sink, VOXEL_RES, u64)?;
    Ok(its.iter().any(|x| mine.contains(x)))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A small generator (xorshift).
    struct Rng(u64);

    impl Rng {
        fn unit(&mut self) -> f32 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            (self.0 >> 40) as f32 / (1u64 << 24) as f32
        }

        fn point(&mut self, o: P, size: f32) -> P {
            o.map(|x| x + size * (self.unit() - 0.5))
        }
    }

    /// The early answers are `tri_tri_intersect`'s: random triangles near each other, some nearly
    /// in one plane, some with a corner in the other's, some thin.
    #[test]
    fn early_answers_are_the_routines() {
        let mut r = Rng(0x5eed_1234_9876_0001);
        let (mut certain, mut far, mut met) = (0, 0, 0);
        for round in 0..200_000 {
            let o = [80.0 * r.unit(), -60.0 * r.unit(), 70.0 * r.unit()];
            let size = [0.3, 1.0, 2.5][round % 3];
            let v: [P; 3] = std::array::from_fn(|_| r.point(o, size));
            let o2 = r.point(o, 2.0);
            let mut u: [P; 3] = std::array::from_fn(|_| r.point(o2, size));
            if round % 5 == 0 {
                // nearly the first one's plane
                for p in &mut u {
                    let (a, b) = (3.0 * r.unit() - 1.0, 3.0 * r.unit() - 1.0);
                    let lift = 1e-5 * (r.unit() - 0.5);
                    *p = std::array::from_fn(|k| {
                        v[0][k] + a * (v[1][k] - v[0][k]) + b * (v[2][k] - v[0][k]) + lift
                    });
                }
            }
            if round % 7 == 0 {
                u[1] = u[0].map(|x| x + 1e-4 * r.unit());
            }
            let wide = |t: [P; 3]| t.map(|p| p.map(f64::from));
            let (v64, u64) = (wide(v), wide(u));
            let answer = tri_tri_intersect(v64[0], v64[1], v64[2], u64[0], u64[1], u64[2]) != 0;
            met += u32::from(answer);
            let mut b = Batch::default();
            b.put(Item::default(), [3, 4, 5], u, o);
            b.planes(40.0);
            b.one_side_for_certain(&v, o, 40.0);
            if b.out[0] != 0 {
                certain += 1;
                assert!(!answer, "{v:?} {u:?}");
            }
            let (n, d) = plane(v64);
            let du = u64.map(|u| dot(n, u) + d);
            let gap = apart(v, u);
            far += u32::from(gap);
            let mine = !one_side(du) && meet(v64, n, du, u64, gap);
            assert_eq!(mine, answer, "{v:?} {u:?}");
        }
        assert!(
            certain > 50_000 && far > 10_000 && met > 5_000,
            "{certain} {far} {met}"
        );
    }

    #[test]
    fn boxes_that_share_a_voxel_touch() {
        let b = |lo: [i32; 3], hi: [i32; 3]| VoxBox {
            lo: pack(lo),
            hi: pack(hi),
        };
        let a = b([1000, 3, 7], [1002, 5, 7]);
        for (c, touch) in [
            (b([1002, 5, 7], [1009, 9, 9]), true),
            (b([1003, 3, 7], [1004, 5, 7]), false),
            (b([0, 0, 0], [999, 1999, 1999]), false),
            (b([0, 0, 0], [1999, 1999, 1999]), true),
            (b([1001, 6, 0], [1001, 8, 9]), false),
        ] {
            assert_eq!(a.touches(&c), touch);
            assert_eq!(Item::new(c, u32::MAX - 5).0.touches(&a), touch);
            assert_eq!(Item::new(c, u32::MAX - 5).fno(), (u32::MAX - 5) as usize);
        }
    }
}
