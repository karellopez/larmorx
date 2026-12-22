// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The surface placement's time step (`utils/mrisurf_timeStep.cpp` lines 30-866,
//! `mrisAsynchronousTimeStep`; queue item 3.5-10; relay 79 of track D): each vertex in turn moved
//! along its gradient unless that would make one of its faces meet another face of the surface.
//!
//! FreeSurfer's order: the vertices whose faces stay inside one of 4 x 4 x 4 boxes of the surface's
//! bounding box, box after box (its threads run the boxes side by side: faces of two boxes never
//! meet), then all the others on one thread; within each group in increasing vertex number. Each
//! vertex: its faces taken out of the hash table of faces, the part of its step towards a
//! neighbour closer than 0.01 mm removed, its moved faces tested against the faces listed in the
//! voxels they touch, the vertex moved (or its step set to 0 and its count `cropped` raised), its
//! faces put back.
//!
//! What a vertex does thus depends only on where the vertices near it are at its turn, and that is
//! known without the table: where they were before the step when their turn comes later, where
//! their own step put them when it came earlier. [`Stepper`] uses it (larmorx's own arrangement,
//! for speed and threads): every vertex is evaluated at once on the run's threads as if each
//! earlier vertex had taken its whole step; the few whose step was changed or refused then make
//! the vertices near them, later in the order, be evaluated again, until nothing changes. The
//! result is the one-by-one order's, whatever the thread count. Two faces are only compared where
//! their boxes share a voxel, and where they meet FreeSurfer's lists of voxels decide whether its
//! table would have shown one to the other ([`Stepper::listed`]).
//!
//! The table of faces outlives a rejected step (FS-1862): FreeSurfer puts the vertices back where
//! they were but not the table, so the next try looks faces up in the voxels of the rejected
//! positions until one of their vertices takes its turn. The port keeps the earlier tries of the
//! iteration and works the lists out from them.
//!
//! FS-1861: a vertex of a box whose changed step would leave the box is put off to the last group
//! by FreeSurfer, but its lists are linked wrongly: the last group is then replaced by the rest of
//! the box's own list (moved a second time) and never moves. `reproduce` does the same as one
//! thread does; by default the vertex is put in front of the last group, which is what the code
//! means. Both run FreeSurfer's one-by-one loop ([`Stepper::one_by_one`]), as do surfaces with
//! coordinates or faces out of the ordinary and a diagnostic vertex's lines.

use larmorx_core::defects::{FS_1861, Notices};
use larmorx_freesurfer_core::cstd::fmt_f;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::Fatal;
use larmorx_freesurfer_surf::cols::Ring;
use larmorx_freesurfer_surf::coords::Io;
use larmorx_freesurfer_surf::mht::{Mht, VOXEL_RES, triangle_voxels};
use larmorx_freesurfer_surf::mris::{Mris, Vertex};
use larmorx_freesurfer_surf::tritri::tri_tri_intersect;
use larmorx_freesurfer_surf::{dist, par};

/// `MRISAsynchronousTimeStep_optionalDxDyDzUpdate_numSubvolsPerEdge`.
const PER_EDGE: i32 = 4;
/// The group of the vertices not deep inside one box (`numSubvolsPerThread - 1`).
const SHARED: u32 = 64;
/// `MIN_NBR_DIST`.
const MIN_NBR_DIST: f64 = 0.01;
/// The rank of a vertex without a turn (ripped, or without faces).
const NO_TURN: u32 = u32::MAX;
/// The bits of a vertex number in a rank.
const VNO_BITS: u32 = 25;
/// Coordinates beyond this (mm) take the one-by-one path (the table ends at 1,000 mm).
const FAR: f32 = 900.0;
/// A face's box of more voxels takes the one-by-one path.
const MAX_BOX: i64 = 4096;

type P = [f32; 3];

/// The surface's lists in single arrays: they do not change while a surface is positioned.
#[derive(Debug)]
pub struct Topology {
    ring: Ring,
    /// Each vertex's faces (`face_off[v]..face_off[v + 1]` of `faces`).
    face_off: Vec<u32>,
    faces: Vec<u32>,
    corners: Vec<[u32; 3]>,
    face_rip: Vec<bool>,
}

impl Topology {
    /// The lists of `mris`; `None` when one is missing or shorter than its count.
    pub fn of(mris: &Mris) -> Option<Topology> {
        let n = usize::try_from(mris.nvertices).ok()?;
        let nf = usize::try_from(mris.nfaces).ok()?;
        if n >= 1 << VNO_BITS {
            return None;
        }
        let ring = Ring::of(mris)?;
        let mut face_off = Vec::with_capacity(n + 1);
        let mut faces = Vec::with_capacity(3 * nf);
        face_off.push(0u32);
        for vno in 0..n {
            let t = mris.topology(vno);
            let k = usize::from(t.num);
            if k > 0 {
                for &f in t.f.as_deref()?.get(..k)? {
                    let f = u32::try_from(f).ok().filter(|&f| (f as usize) < nf)?;
                    faces.push(f);
                }
            }
            face_off.push(u32::try_from(faces.len()).ok()?);
        }
        let mut corners = Vec::with_capacity(nf);
        let mut face_rip = Vec::with_capacity(nf);
        for fno in 0..nf {
            let f = mris.face(fno);
            let c = |i: usize| u32::try_from(f.v[i]).ok().filter(|&v| (v as usize) < n);
            corners.push([c(0)?, c(1)?, c(2)?]);
            face_rip.push(f.ripflag != 0);
        }
        if ring.nbr.iter().any(|&v| v < 0 || v as usize >= n) {
            return None;
        }
        Some(Topology {
            ring,
            face_off,
            faces,
            corners,
            face_rip,
        })
    }

    fn faces_of(&self, vno: usize) -> &[u32] {
        &self.faces[self.face_off[vno] as usize..self.face_off[vno + 1] as usize]
    }
}

/// Where a vertex is before and after its turn, and when that comes.
#[derive(Clone, Copy, Debug)]
struct Turn {
    old: P,
    new: P,
    rank: u32,
}

/// A vertex's turn evaluated.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Moved {
    /// `odx`, `ody`, `odz` after it.
    od: P,
    new: P,
    filled: bool,
    /// FS-1861: the changed step leaves the vertex's box.
    leaves: bool,
}

/// The boxes of the step's groups.
#[derive(Clone, Copy, Debug, Default)]
struct Boxes {
    lo: P,
    len: P,
    verge: P,
}

impl Boxes {
    /// `MRISAsynchronousTimeStep_optionalDxDyDzUpdate_svi`: the box deep inside which a point is,
    /// or [`SHARED`].
    #[inline]
    fn of(&self, p: P) -> u32 {
        let mut svi = 0;
        for k in 0..3 {
            let at = |v: f32| c_int((v - self.lo[k]) / self.len[k]).min(PER_EDGE - 1);
            let (a, b) = (at(p[k] - self.verge[k]), at(p[k] + self.verge[k]));
            if a != b {
                return SHARED;
            }
            svi = svi * PER_EDGE + a;
        }
        svi as u32
    }
}

/// `(int) x` of a `float` on x86-64: `INT_MIN` for a NaN and beyond the range.
#[inline]
fn c_int(x: f32) -> i32 {
    if x > -2_147_483_904.0 && x < 2_147_483_648.0 {
        x as i32
    } else {
        i32::MIN
    }
}

/// A face's box in voxels (both ends inside).
#[derive(Clone, Copy, Debug, Default)]
struct VoxBox {
    lo: [i16; 3],
    hi: [i16; 3],
}

/// The faces listed by the voxels their boxes reach, in slabs along x (one per thread).
#[derive(Debug, Default)]
struct Grid {
    lo: [i32; 3],
    dims: [i32; 3],
    /// Each x's slab and its first x.
    slab_of: Vec<u32>,
    slabs: Vec<Slab>,
}

#[derive(Debug, Default)]
struct Slab {
    x0: i32,
    off: Vec<u32>,
    faces: Vec<u32>,
}

impl Grid {
    /// The faces' boxes listed, on `threads` threads.
    fn fill(&mut self, boxes: &[VoxBox], threads: usize) {
        let mut lo = [i32::MAX; 3];
        let mut hi = [i32::MIN; 3];
        for b in boxes {
            for k in 0..3 {
                lo[k] = lo[k].min(i32::from(b.lo[k]));
                hi[k] = hi[k].max(i32::from(b.hi[k]));
            }
        }
        if boxes.is_empty() {
            *self = Grid::default();
            return;
        }
        self.lo = lo;
        self.dims = std::array::from_fn(|k| hi[k] - lo[k] + 1);
        let nx = self.dims[0] as usize;
        // the slabs' bounds: about as many faces in each
        let mut count = vec![0u32; nx];
        for b in boxes {
            count[(i32::from(b.lo[0]) - lo[0]) as usize] += 1;
        }
        let t = threads.max(1).min(nx);
        let mut starts = vec![0usize];
        let (mut sum, total) = (0u64, boxes.len() as u64);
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
        self.slabs.truncate(starts.len());
        let (dy, dz) = (self.dims[1] as usize, self.dims[2] as usize);
        let ends: Vec<usize> = starts[1..].iter().copied().chain([nx]).collect();
        let parts: Vec<(usize, usize)> = starts.iter().copied().zip(ends).collect();
        par::run_parts(&parts, self.slabs.iter_mut().collect(), |x0, x1, s| {
            s.x0 = x0 as i32;
            let cells = (x1 - x0) * dy * dz;
            s.off.clear();
            s.off.resize(cells + 1, 0);
            // each box's cells inside this slab
            let each = |f: &mut dyn FnMut(usize, u32)| {
                for (fno, b) in boxes.iter().enumerate() {
                    let a = (i32::from(b.lo[0]) - lo[0]).max(x0 as i32);
                    let z = (i32::from(b.hi[0]) - lo[0]).min(x1 as i32 - 1);
                    for x in a..=z {
                        for y in b.lo[1]..=b.hi[1] {
                            let row = ((x - x0 as i32) as usize * dy
                                + (i32::from(y) - lo[1]) as usize)
                                * dz;
                            for z in b.lo[2]..=b.hi[2] {
                                f(row + (i32::from(z) - lo[2]) as usize, fno as u32);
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
            s.faces.resize(at as usize, 0);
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

    /// `f(face)` for every face listed in the voxels `lo..=hi`, once each: a face is taken at the
    /// first voxel its box and this one share.
    #[inline]
    fn each(&self, boxes: &[VoxBox], q: VoxBox, mut f: impl FnMut(u32)) {
        let at = |k: usize, v: i16| i32::from(v) - self.lo[k];
        let clip = |k: usize| (at(k, q.lo[k]).max(0), at(k, q.hi[k]).min(self.dims[k] - 1));
        let ((x0, x1), (y0, y1), (z0, z1)) = (clip(0), clip(1), clip(2));
        let (dy, dz) = (self.dims[1] as usize, self.dims[2] as usize);
        for x in x0..=x1 {
            let s = &self.slabs[self.slab_of[x as usize] as usize];
            let gx = (x + self.lo[0]) as i16;
            for y in y0..=y1 {
                let gy = (y + self.lo[1]) as i16;
                let row = ((x - s.x0) as usize * dy + y as usize) * dz;
                for z in z0..=z1 {
                    let c = row + z as usize;
                    let gz = (z + self.lo[2]) as i16;
                    for &g in &s.faces[s.off[c] as usize..s.off[c + 1] as usize] {
                        let b = &boxes[g as usize];
                        if b.lo[0].max(q.lo[0]) == gx
                            && b.lo[1].max(q.lo[1]) == gy
                            && b.lo[2].max(q.lo[2]) == gz
                        {
                            f(g);
                        }
                    }
                }
            }
        }
    }
}

/// The voxel box of a box in mm, a little widened (a point of a face computed along its edges can
/// fall just outside its corners' box).
#[inline]
fn vox_box(lo: P, hi: P) -> VoxBox {
    let v = |x: f64| (x + 1000.0) as i16;
    VoxBox {
        lo: std::array::from_fn(|k| v(f64::from(lo[k]) - 1e-5)),
        hi: std::array::from_fn(|k| v(f64::from(hi[k]) + 1e-5)),
    }
}

/// A face near a vertex: its corners and where they are at the vertex's turn.
#[derive(Clone, Copy)]
struct Near {
    corners: [u32; 3],
    p: [[f64; 3]; 3],
}

/// The arrays one thread reuses from vertex to vertex.
struct Scratch {
    g: Globals,
    near: Vec<Near>,
    /// Faces that meet where FreeSurfer's outdated table does not show it, and that it shows
    /// where a table of the current positions would not (FS-1862).
    missed: u64,
    extra: u64,
}

impl Scratch {
    fn new(g: &Globals) -> Scratch {
        let mut g = g.clone();
        g.notices = Notices::new(g.notices.mode());
        Scratch {
            g,
            near: Vec::new(),
            missed: 0,
            extra: 0,
        }
    }
}

/// What the steps so far did, for the reports and the probes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Counts {
    /// Steps, and those that ran one by one.
    pub steps: u64,
    pub one_by_one: u64,
    /// Vertices whose step was refused, and the evaluations made again.
    pub filled: u64,
    pub again: u64,
    /// FS-1861's vertices.
    pub left: u64,
    /// FS-1862's faces: not shown by the outdated table, shown by it alone.
    pub missed: u64,
    pub extra: u64,
}

/// The time steps of one positioning.
#[derive(Debug)]
pub struct Stepper {
    topo: Option<Topology>,
    /// The tries of this iteration, the last the current one.
    tries: Vec<Vec<Turn>>,
    /// FreeSurfer's table, once a step of this iteration has run one by one.
    table: Option<Mht>,
    /// Each vertex's box over the iteration's tries.
    reach: Vec<(P, P)>,
    boxes: Vec<VoxBox>,
    grid: Grid,
    out: Vec<Moved>,
    stamp: Vec<u32>,
    round: u32,
    pub counts: Counts,
    /// Every step one by one (the tests').
    pub slow: bool,
}

/// `minNeighborDistance(mris)`.
fn min_neighbor_distance(mris: &Mris) -> f32 {
    let vg = &mris.vg;
    let d = MIN_NBR_DIST * f64::from(vg.xsize + vg.ysize + vg.zsize) / 3.0;
    (if MIN_NBR_DIST > d { MIN_NBR_DIST } else { d }) as f32
}

#[inline]
fn plus(a: P, b: P) -> P {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

#[inline]
fn bits(a: P) -> [u32; 3] {
    a.map(f32::to_bits)
}

/// `mrisAsynchronousTimeStep_update_odxyz`: `odx = delta_t dx + momentum odx` (in `float`), cut to
/// the length `max_mag`.
#[inline]
fn update_od(v: &mut Vertex, momentum: f32, delta_t: f32, max_mag: f32) {
    let mut od = [
        delta_t * v.dx + momentum * v.odx,
        delta_t * v.dy + momentum * v.ody,
        delta_t * v.dz + momentum * v.odz,
    ];
    let mag = f64::from((od[0] * od[0] + od[1] * od[1] + od[2] * od[2]).sqrt());
    if mag > f64::from(max_mag) {
        let m = f64::from(max_mag) / mag;
        od = od.map(|x| (f64::from(x) * m) as f32);
    }
    [v.odx, v.ody, v.odz] = od;
}

/// The smallest and largest of `a` and `b` as the C swaps them.
#[inline]
fn ends(a: f32, b: f32) -> (f32, f32) {
    if a > b { (b, a) } else { (a, b) }
}

/// The part of `od` towards each neighbour not farther than `near` removed
/// (`mrisRemoveNeighborGradientComponent`): the new step, or `None` when `ok` refuses one.
#[inline]
fn without_near_neighbours(
    x: P,
    mut od: P,
    near: f32,
    nbrs: impl Iterator<Item = P>,
    ok: impl Fn(P) -> bool,
    mut say: impl FnMut(P, P),
) -> (P, bool) {
    for n in nbrs {
        let d = [n[0] - x[0], n[1] - x[1], n[2] - x[2]];
        let dist = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
        if dist <= near {
            let d = d.map(|c| c / dist);
            let dot = d[0] * od[0] + d[1] * od[1] + d[2] * od[2];
            if dot > 0.0 {
                let new = [
                    od[0] - dot * d[0],
                    od[1] - dot * d[1],
                    od[2] - dot * d[2],
                ];
                if !ok(new) {
                    return (od, false);
                }
                say(od, new);
                od = new;
            }
        }
    }
    (od, true)
}

/// What every evaluation of a step reads.
struct Ctx<'a> {
    topo: &'a Topology,
    tries: &'a [Vec<Turn>],
    /// The current try's turns.
    turns: &'a [Turn],
    /// Each vertex's step before its turn.
    od: &'a [P],
    boxes: &'a [VoxBox],
    grid: &'a Grid,
    sub: Boxes,
    near: f32,
}

impl Ctx<'_> {
    /// Where `u` is at the turn of rank `rank`.
    #[inline]
    fn at(&self, u: u32, rank: u32) -> P {
        let t = &self.turns[u as usize];
        if t.rank < rank { t.new } else { t.old }
    }

    /// Vertex `vno`'s turn.
    fn turn(&self, vno: usize, s: &mut Scratch) -> Result<Moved, Fatal> {
        let topo = self.topo;
        let t = self.turns[vno];
        let shared = t.rank >> VNO_BITS == SHARED;
        let svi = t.rank >> VNO_BITS;
        let (od, stays) = without_near_neighbours(
            t.old,
            self.od[vno],
            self.near,
            topo.ring
                .list(vno)
                .iter()
                .map(|&u| self.at(u as u32, t.rank)),
            |new| shared || self.sub.of(plus(t.old, new)) == svi,
            |_, _| {},
        );
        if !stays {
            return Ok(Moved {
                od,
                new: t.old,
                filled: false,
                leaves: true,
            });
        }
        let new = plus(t.old, od);
        if self.filled(vno, t.rank, new, s)? {
            let od = [0.0; 3];
            return Ok(Moved {
                od,
                new: plus(t.old, od),
                filled: true,
                leaves: false,
            });
        }
        Ok(Moved {
            od,
            new,
            filled: false,
            leaves: false,
        })
    }

    /// `MHTisVectorFilled`: whether a face of `vno`, moved to `new`, meets a face the table lists
    /// in its voxels that shares no corner with it.
    fn filled(&self, vno: usize, rank: u32, new: P, s: &mut Scratch) -> Result<bool, Fatal> {
        let topo = self.topo;
        let me = vno as u32;
        let fs = topo.faces_of(vno);
        let at = |c: u32| if c == me { new } else { self.at(c, rank) };
        let (mut lo, mut hi) = (new, new);
        for &f in fs {
            for c in topo.corners[f as usize] {
                let p = at(c);
                for k in 0..3 {
                    lo[k] = lo[k].min(p[k]);
                    hi[k] = hi[k].max(p[k]);
                }
            }
        }
        s.near.clear();
        let near = &mut s.near;
        self.grid.each(self.boxes, vox_box(lo, hi), |g| {
            let c = topo.corners[g as usize];
            if c.contains(&me) || topo.face_rip[g as usize] {
                return;
            }
            near.push(Near {
                corners: c,
                p: c.map(|u| self.at(u, rank).map(f64::from)),
            });
        });
        for &f in fs {
            let fc = topo.corners[f as usize];
            let v = fc.map(|c| at(c).map(f64::from));
            // the plane of the moved face as `tri_tri_intersect` makes it: a face wholly on one
            // side of it does not meet it
            let sub = |a: [f64; 3], b: [f64; 3]| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
            let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
            let (e1, e2) = (sub(v[1], v[0]), sub(v[2], v[0]));
            let n1 = [
                e1[1] * e2[2] - e1[2] * e2[1],
                e1[2] * e2[0] - e1[0] * e2[2],
                e1[0] * e2[1] - e1[1] * e2[0],
            ];
            let d1 = -dot(n1, v[0]);
            for i in 0..s.near.len() {
                let g = s.near[i];
                let du = g.p.map(|u| dot(n1, u) + d1);
                let one_side = du[0] * du[1] > 0.0 && du[0] * du[2] > 0.0;
                if one_side && du.iter().any(|d| d.abs() > 0.000001) {
                    continue;
                }
                if g.corners.iter().any(|c| fc.contains(c)) {
                    continue;
                }
                if tri_tri_intersect(v[0], v[1], v[2], g.p[0], g.p[1], g.p[2]) != 0
                    && self.listed(v, g, rank, s)?
                {
                    return Ok(true);
                }
            }
        }
        Ok(false)
    }

    /// Whether FreeSurfer's table lists the face `near` in one of the voxels of the triangle `v`
    /// at the turn of rank `rank`: the face's voxels when the table was made, then at the turn of
    /// each of its corners those of its place taken out and those of its new place put in (the
    /// earlier tries of the iteration first, whose ends the table keeps).
    fn listed(
        &self,
        v: [[f64; 3]; 3],
        near: Near,
        rank: u32,
        s: &mut Scratch,
    ) -> Result<bool, Fatal> {
        let mut sink = std::io::sink();
        let mine = triangle_voxels(&mut s.g, &mut sink, VOXEL_RES, v)?;
        let now = triangle_voxels(&mut s.g, &mut sink, VOXEL_RES, near.p)?;
        let share = |l: &[[i32; 3]]| l.iter().any(|x| mine.contains(x));
        if self.tries.len() == 1 {
            return Ok(share(&now));
        }
        let mut list: Vec<[i32; 3]> = Vec::new();
        for (k, turns) in self.tries.iter().enumerate() {
            let last = k + 1 == self.tries.len();
            let t = near.corners.map(|c| turns[c as usize]);
            let mut p = t.map(|t| t.old.map(f64::from));
            if k == 0 {
                list = triangle_voxels(&mut s.g, &mut sink, VOXEL_RES, p)?;
            }
            let mut order = [0usize, 1, 2];
            order.sort_by_key(|&i| t[i].rank);
            for i in order {
                if t[i].rank == NO_TURN || (last && t[i].rank >= rank) {
                    continue;
                }
                let before = triangle_voxels(&mut s.g, &mut sink, VOXEL_RES, p)?;
                list.retain(|x| !before.contains(x));
                p[i] = t[i].new.map(f64::from);
                for x in triangle_voxels(&mut s.g, &mut sink, VOXEL_RES, p)? {
                    if !list.contains(&x) {
                        list.push(x);
                    }
                }
            }
        }
        let (r, fresh) = (share(&list), share(&now));
        s.missed += u64::from(fresh && !r);
        s.extra += u64::from(r && !fresh);
        Ok(r)
    }
}

impl Stepper {
    /// The steps of a positioning of `mris` (whose faces, neighbours and rip flags stay as they
    /// are while it lasts).
    pub fn new(mris: &Mris) -> Stepper {
        Stepper {
            topo: Topology::of(mris),
            tries: Vec::new(),
            table: None,
            reach: Vec::new(),
            boxes: Vec::new(),
            grid: Grid::default(),
            out: Vec::new(),
            stamp: Vec::new(),
            round: 0,
            counts: Counts::default(),
            slow: false,
        }
    }

    /// A new iteration: the table of faces made again from the current positions
    /// (`MHTcreateFaceTable`).
    pub fn begin(&mut self) {
        self.tries.clear();
        self.table = None;
    }

    /// `mrisAsynchronousTimeStep(mris, momentum, delta_t, mht, max_mag)` with the table of the
    /// iteration: the vertices' distances freed, every vertex's step (`odx`, `ody`, `odz`) computed
    /// from its gradient, ripped vertices' too, then each unripped vertex with faces moved in turn
    /// (the module's text); a moved vertex's gradient becomes its step. Returns `delta_t`.
    pub fn step(
        &mut self,
        g: &mut Globals,
        io: &mut Io,
        mris: &mut Mris,
        momentum: f32,
        delta_t: f32,
        max_mag: f32,
    ) -> Result<f64, Fatal> {
        dist::free_dists_but_not_orig(mris);
        self.counts.steps += 1;
        let n = usize::try_from(mris.nvertices).unwrap_or(0);
        if n == 0 {
            return Ok(f64::from(delta_t));
        }
        let ps = par::parts(g.threads, n);
        let mut old = vec![[0f32; 3]; n];
        let mut od = vec![[0f32; 3]; n];
        // the steps, and the box of every vertex's possible places
        let verts = &mut mris.vertices.as_mut().expect("MRIS::vertices is NULL")[..n];
        let items: Vec<_> = par::cut(verts, &ps)
            .into_iter()
            .zip(par::cut(&mut old, &ps))
            .zip(par::cut(&mut od, &ps))
            .collect();
        let ranges = par::run_parts(&ps, items, |_, _, ((vs, old), od)| {
            let mut lo = [1e8f32; 3];
            let mut hi = [-1e8f32; 3];
            let mut plain = true;
            for ((v, o), d) in vs.iter_mut().zip(old).zip(od) {
                update_od(v, momentum, delta_t, max_mag);
                *o = [v.x, v.y, v.z];
                *d = [v.odx, v.ody, v.odz];
                for k in 0..3 {
                    let (a, b) = ends(o[k], o[k] + d[k]);
                    if a < lo[k] {
                        lo[k] = a;
                    }
                    if b > hi[k] {
                        hi[k] = b;
                    }
                    plain &= a.abs() < FAR && b.abs() < FAR;
                }
            }
            (lo, hi, plain)
        });
        let (mut lo, mut hi, mut plain) = (ranges[0].0, ranges[0].1, true);
        for r in &ranges {
            for k in 0..3 {
                if r.0[k] < lo[k] {
                    lo[k] = r.0[k];
                }
                if r.1[k] > hi[k] {
                    hi[k] = r.1[k];
                }
            }
            plain &= r.2;
        }
        let near = min_neighbor_distance(mris);
        let len: P = std::array::from_fn(|k| (hi[k] - lo[k]) / PER_EDGE as f32);
        let sub = Boxes {
            lo,
            len,
            verge: len.map(|l| (f64::from(l) * 0.02) as f32 + near),
        };
        let group = groups(mris, self.topo.as_ref(), &old, &od, &sub, g.threads);
        let diag = usize::try_from(g.gdiag_no).is_ok_and(|d| d < n);
        if self.slow || diag || !plain || self.topo.is_none() || self.table.is_some() {
            self.one_by_one(g, io, mris, &group, &sub, near)?;
            return Ok(f64::from(delta_t));
        }
        if !self.at_once(g, mris, &group, &sub, near, old, &od)? {
            self.one_by_one(g, io, mris, &group, &sub, near)?;
        }
        Ok(f64::from(delta_t))
    }

    /// The step with every vertex evaluated at once (the module's text); `false`, with the surface
    /// as it was, when a face's box is too large or a vertex leaves its box (FS-1861).
    #[allow(clippy::too_many_arguments)]
    fn at_once(
        &mut self,
        g: &Globals,
        mris: &mut Mris,
        group: &[u32],
        sub: &Boxes,
        near: f32,
        old: Vec<P>,
        od: &[P],
    ) -> Result<bool, Fatal> {
        let n = old.len();
        let threads = g.threads;
        let topo = self.topo.as_ref().expect("the surface's lists");
        let ps = par::parts(threads, n);
        // each vertex's whole step, its turn, and its box over the iteration's tries: a vertex
        // that can come within `near` of a neighbour may be turned aside, as far as its step is long
        let first = self.tries.is_empty();
        if first {
            self.reach.clear();
            self.reach.resize(n, ([0.0; 3], [0.0; 3]));
        }
        let mut turns = vec![
            Turn {
                old: [0.0; 3],
                new: [0.0; 3],
                rank: NO_TURN,
            };
            n
        ];
        let len = |d: P| (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
        let items: Vec<_> = par::cut(&mut turns, &ps)
            .into_iter()
            .zip(par::cut(&mut self.reach, &ps))
            .collect();
        par::run_parts(&ps, items, |lo, _, (ts, rs)| {
            for (i, (t, r)) in ts.iter_mut().zip(rs).enumerate() {
                let v = lo + i;
                let (o, d) = (old[v], od[v]);
                t.old = o;
                t.new = o;
                let (mut a, mut b) = (o, o);
                if group[v] != NO_TURN {
                    t.rank = group[v] << VNO_BITS | v as u32;
                    t.new = plus(o, d);
                    for k in 0..3 {
                        (a[k], b[k]) = ends(o[k], t.new[k]);
                    }
                    let l = len(d);
                    let aside = topo.ring.list(v).iter().any(|&u| {
                        let u = u as usize;
                        let e = old[u];
                        let gap = len([e[0] - o[0], e[1] - o[1], e[2] - o[2]]);
                        let step = if group[u] == NO_TURN { 0.0 } else { len(od[u]) };
                        gap - l - step <= near * 1.01 + 1e-4
                    });
                    if aside {
                        for k in 0..3 {
                            a[k] = o[k] - l * 1.001;
                            b[k] = o[k] + l * 1.001;
                        }
                    }
                }
                if first {
                    *r = (a, b);
                } else {
                    for k in 0..3 {
                        r.0[k] = r.0[k].min(a[k]);
                        r.1[k] = r.1[k].max(b[k]);
                    }
                }
            }
        });
        let nf = topo.corners.len();
        self.boxes.resize(nf, VoxBox::default());
        let fps = par::parts(threads, nf);
        let reach = &self.reach;
        let large = par::run_parts(&fps, par::cut(&mut self.boxes, &fps), |lo, _, bs| {
            let mut large = false;
            for (i, b) in bs.iter_mut().enumerate() {
                let c = topo.corners[lo + i];
                let (mut a, mut z) = reach[c[0] as usize];
                for &u in &c[1..] {
                    let r = &reach[u as usize];
                    for k in 0..3 {
                        a[k] = a[k].min(r.0[k]);
                        z[k] = z[k].max(r.1[k]);
                    }
                }
                *b = vox_box(a, z);
                let size = |k: usize| i64::from(b.hi[k]) - i64::from(b.lo[k]) + 1;
                large |= size(0) * size(1) * size(2) > MAX_BOX;
            }
            large
        });
        if large.contains(&true) {
            return Ok(false);
        }
        self.grid.fill(&self.boxes, threads);
        self.tries.push(turns);
        self.out.resize(n, Moved::default());

        // every turn, each earlier one taken whole
        let (mut missed, mut extra, mut again) = (0, 0, 0u64);
        let mut changed: Vec<u32> = Vec::new();
        {
            let ctx = Ctx {
                topo,
                tries: &self.tries,
                turns: self.tries.last().expect("the current try"),
                od,
                boxes: &self.boxes,
                grid: &self.grid,
                sub: *sub,
                near,
            };
            let items: Vec<_> = par::cut(&mut self.out, &ps)
                .into_iter()
                .map(|o| (o, Scratch::new(g)))
                .collect();
            let done = par::run_parts(&ps, items, |lo, _, (out, mut s)| {
                let mut diff = Vec::new();
                for (i, o) in out.iter_mut().enumerate() {
                    let v = lo + i;
                    if ctx.turns[v].rank == NO_TURN {
                        continue;
                    }
                    match ctx.turn(v, &mut s) {
                        Ok(m) => *o = m,
                        Err(f) => return (Err(f), 0, 0),
                    }
                    if o.leaves || bits(o.new) != bits(ctx.turns[v].new) {
                        diff.push(v as u32);
                    }
                }
                (Ok(diff), s.missed, s.extra)
            });
            for (d, m, e) in done {
                changed.extend(d?);
                missed += m;
                extra += e;
            }
        }
        // the turns that see a changed one, until none changes
        self.stamp.resize(n, 0);
        let mut leaves = false;
        while !changed.is_empty() {
            let turns = self.tries.last_mut().expect("the current try");
            for &v in &changed {
                let v = v as usize;
                leaves |= self.out[v].leaves;
                turns[v].new = self.out[v].new;
            }
            if leaves {
                break;
            }
            self.round = self.round.wrapping_add(1);
            if self.round == 0 {
                self.stamp.fill(0);
                self.round = 1;
            }
            let (round, stamp) = (self.round, &mut self.stamp);
            let mut look: Vec<u32> = Vec::new();
            for &v in &changed {
                let rank = turns[v as usize].rank;
                let mut see = |w: u32| {
                    let r = turns[w as usize].rank;
                    if r > rank && r != NO_TURN && stamp[w as usize] != round {
                        stamp[w as usize] = round;
                        look.push(w);
                    }
                };
                for &u in topo.ring.list(v as usize) {
                    see(u as u32);
                }
                for &f in topo.faces_of(v as usize) {
                    self.grid.each(&self.boxes, self.boxes[f as usize], |h| {
                        topo.corners[h as usize].into_iter().for_each(&mut see);
                    });
                }
            }
            look.sort_unstable();
            again += look.len() as u64;
            let ctx = Ctx {
                topo,
                tries: &self.tries,
                turns: self.tries.last().expect("the current try"),
                od,
                boxes: &self.boxes,
                grid: &self.grid,
                sub: *sub,
                near,
            };
            let lp = par::parts(if look.len() < 64 { 1 } else { threads }, look.len());
            let items = lp.iter().map(|_| Scratch::new(g)).collect();
            let done = par::run_parts(&lp, items, |lo, hi, mut s| {
                let r: Result<Vec<Moved>, Fatal> = look[lo..hi]
                    .iter()
                    .map(|&v| ctx.turn(v as usize, &mut s))
                    .collect();
                (r, s.missed, s.extra)
            });
            let mut all = Vec::with_capacity(look.len());
            for (r, m, e) in done {
                all.extend(r?);
                missed += m;
                extra += e;
            }
            changed.clear();
            for (&v, m) in look.iter().zip(all) {
                if m.leaves || bits(m.new) != bits(ctx.turns[v as usize].new) {
                    changed.push(v);
                }
                self.out[v as usize] = m;
            }
        }
        if leaves {
            self.tries.pop();
            return Ok(false);
        }
        self.counts.again += again;
        self.counts.missed += missed;
        self.counts.extra += extra;
        // the surface moved
        let turns = self.tries.last().expect("the current try");
        let out = &self.out;
        let verts = &mut mris.vertices.as_mut().expect("MRIS::vertices is NULL")[..n];
        let filled = par::run_parts(&ps, par::cut(verts, &ps), |lo, _, vs| {
            let mut filled = 0u64;
            for (i, v) in vs.iter_mut().enumerate() {
                if turns[lo + i].rank == NO_TURN {
                    continue;
                }
                let m = &out[lo + i];
                [v.odx, v.ody, v.odz] = m.od;
                if m.filled {
                    v.cropped = v.cropped.wrapping_add(1);
                    filled += 1;
                } else {
                    v.cropped = 0;
                }
                [v.x, v.y, v.z] = m.new;
                (v.dx, v.dy, v.dz) = (v.odx, v.ody, v.odz);
            }
            filled
        });
        self.counts.filled += filled.iter().sum::<u64>();
        Ok(true)
    }

    /// FreeSurfer's table as the iteration's earlier tries left it.
    fn table_after_tries(
        &mut self,
        g: &mut Globals,
        io: &mut Io,
        mris: &mut Mris,
    ) -> Result<Mht, Fatal> {
        if let Some(t) = self.table.take() {
            return Ok(t);
        }
        if self.tries.is_empty() {
            return Mht::create_face_table(g, io.err, mris);
        }
        let n = self.tries[0].len();
        let here: Vec<P> = (0..n)
            .map(|v| {
                let v = mris.vertex(v);
                [v.x, v.y, v.z]
            })
            .collect();
        let put = |mris: &mut Mris, vno: usize, p: P| {
            let v = mris.vertex_mut(vno);
            [v.x, v.y, v.z] = p;
        };
        let mut table = None;
        for turns in &self.tries {
            for (v, t) in turns.iter().enumerate() {
                put(mris, v, t.old);
            }
            let table = match &mut table {
                Some(t) => t,
                None => table.insert(Mht::create_face_table(g, io.err, mris)?),
            };
            let mut order: Vec<usize> = (0..n).filter(|&v| turns[v].rank != NO_TURN).collect();
            order.sort_by_key(|&v| turns[v].rank);
            for v in order {
                table.remove_all_faces(g, io.err, mris, v as i32)?;
                put(mris, v, turns[v].new);
                table.add_all_faces(g, io.err, mris, v as i32)?;
            }
        }
        for (v, &p) in here.iter().enumerate() {
            put(mris, v, p);
        }
        Ok(table.expect("a try"))
    }

    /// The step as FreeSurfer's loops take it on one thread: box after box, then the last group,
    /// each a list linked by the vertices' next ones.
    fn one_by_one(
        &mut self,
        g: &mut Globals,
        io: &mut Io,
        mris: &mut Mris,
        group: &[u32],
        sub: &Boxes,
        near: f32,
    ) -> Result<(), Fatal> {
        self.counts.one_by_one += 1;
        let mut table = self.table_after_tries(g, io, mris)?;
        let mut firsts = [0usize; SHARED as usize + 1];
        let mut lasts = firsts;
        // (numbers plus 1: 0 ends a list)
        let mut next = vec![0usize; group.len()];
        for (v, &s) in group.iter().enumerate() {
            if s == NO_TURN {
                continue;
            }
            let s = s as usize;
            if firsts[s] == 0 {
                firsts[s] = v + 1;
            } else {
                next[lasts[s] - 1] = v + 1;
            }
            lasts[s] = v + 1;
        }
        for s in 0..=SHARED {
            let mut at = firsts[s as usize];
            while at != 0 {
                let vno = at - 1;
                let stays = one_vertex(g, io, mris, &mut table, vno, (s != SHARED).then_some((s, sub)), near)?;
                at = next[vno];
                if stays {
                    self.counts.filled += u64::from(mris.vertex(vno).cropped != 0);
                    continue;
                }
                // FS-1861: FreeSurfer links the rest of this box's list, not the vertex, in front
                // of the last group and loses that group
                self.counts.left += 1;
                g.notices.add(
                    &FS_1861,
                    "the placement's time step: a vertex turned aside by a neighbour leaves its box of the surface: FreeSurfer then moves the rest of the box's vertices twice and none of the last group's",
                );
                let last = &mut firsts[SHARED as usize];
                next[vno] = *last;
                *last = if g.notices.reproduce() { at } else { vno + 1 };
            }
        }
        self.table = Some(table);
        Ok(())
    }
}

/// `mrisAsynchronousTimeStep_optionalDxDyDzUpdate_oneVertex`: `false` when the vertex must wait
/// for the last group (`inside`: its box, of which it may not leave).
fn one_vertex(
    g: &mut Globals,
    io: &mut Io,
    mris: &mut Mris,
    table: &mut Mht,
    vno: usize,
    inside: Option<(u32, &Boxes)>,
    near: f32,
) -> Result<bool, Fatal> {
    let v32 = vno as i32;
    table.remove_all_faces(g, io.err, mris, v32)?;
    let v = mris.vertex(vno);
    let (x, od) = ([v.x, v.y, v.z], [v.odx, v.ody, v.odz]);
    let vt = mris.topology(vno);
    let vnum = usize::try_from(vt.vnum).unwrap_or(0);
    let list: &[i32] = if vnum == 0 {
        &[]
    } else {
        &vt.v.as_deref().expect("VERTEX_TOPOLOGY::v is NULL")[..vnum]
    };
    let diag = v32 == g.gdiag_no;
    let f2 = |x: f32| fmt_f(f64::from(x), 2, 2);
    let triple = |d: P| format!("({}, {}, {})", f2(d[0]), f2(d[1]), f2(d[2]));
    let mut said = String::new();
    let (od, stays) = without_near_neighbours(
        x,
        od,
        near,
        list.iter().map(|&u| {
            let u = mris.vertex(u as usize);
            [u.x, u.y, u.z]
        }),
        |new| inside.is_none_or(|(s, sub)| sub.of(plus(x, new)) == s),
        |a, b| {
            if diag {
                said.push_str(&format!(
                    "v {vno}: removing neighbor gradient dist {} -->  {}\n",
                    triple(a),
                    triple(b)
                ));
            }
        },
    );
    let _ = io.out.write_all(said.as_bytes());
    let v = mris.vertex_mut(vno);
    [v.odx, v.ody, v.odz] = od;
    if stays {
        if table.is_vector_filled(g, io.err, mris, v32, od[0], od[1], od[2])? != 0 {
            let v = mris.vertex_mut(vno);
            (v.odx, v.ody, v.odz) = (0.0, 0.0, 0.0);
            v.cropped = v.cropped.wrapping_add(1);
            if diag {
                let _ = writeln!(io.out, "{}", triple([0.0; 3]));
            }
        } else {
            mris.vertex_mut(vno).cropped = 0;
        }
        let v = mris.vertex_mut(vno);
        [v.x, v.y, v.z] = plus(x, [v.odx, v.ody, v.odz]);
        (v.dx, v.dy, v.dz) = (v.odx, v.ody, v.odz);
    }
    table.add_all_faces(g, io.err, mris, v32)?;
    Ok(stays)
}

/// Each vertex's group: the box deep inside which every face of it stays wherever its corners
/// go, [`SHARED`] when its faces do not agree, [`NO_TURN`] for a ripped vertex or one without
/// faces.
fn groups(
    mris: &Mris,
    topo: Option<&Topology>,
    old: &[P],
    od: &[P],
    sub: &Boxes,
    threads: usize,
) -> Vec<u32> {
    let nf = usize::try_from(mris.nfaces).unwrap_or(0);
    let mut of_face = vec![0u32; nf];
    let ps = par::parts(threads, nf);
    par::run_parts(&ps, par::cut(&mut of_face, &ps), |lo, _, fs| {
        for (i, s) in fs.iter_mut().enumerate() {
            let v = mris.face(lo + i).v;
            let (mut a, mut b) = ([0f32; 3], [0f32; 3]);
            for (c, &vno) in v.iter().enumerate() {
                let (o, d) = (old[vno as usize], od[vno as usize]);
                for k in 0..3 {
                    let (l, h) = ends(o[k], o[k] + d[k]);
                    if c == 0 || l < a[k] {
                        a[k] = l;
                    }
                    if c == 0 || h > b[k] {
                        b[k] = h;
                    }
                }
            }
            let (l, h) = (sub.of(a), sub.of(b));
            *s = if l == h { l } else { SHARED };
        }
    });
    let mut out = vec![NO_TURN; old.len()];
    let ps = par::parts(threads, old.len());
    par::run_parts(&ps, par::cut(&mut out, &ps), |lo, _, os| {
        for (i, o) in os.iter_mut().enumerate() {
            let vno = lo + i;
            if mris.vertex(vno).ripflag != 0 {
                continue;
            }
            let group = |f: &mut dyn Iterator<Item = usize>| {
                let mut s = None;
                for fno in f {
                    match s {
                        None => s = Some(of_face[fno]),
                        Some(x) if x != of_face[fno] => return Some(SHARED),
                        _ => {}
                    }
                }
                s
            };
            let s = match topo {
                Some(t) => group(&mut t.faces_of(vno).iter().map(|&f| f as usize)),
                None => {
                    let vt = mris.topology(vno);
                    let k = usize::from(vt.num);
                    let l = vt.f.as_deref().unwrap_or(&[]);
                    group(&mut l[..k.min(l.len())].iter().map(|&f| f as usize))
                }
            };
            if let Some(s) = s {
                *o = s;
            }
        }
    });
    out
}
