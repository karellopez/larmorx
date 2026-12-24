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
//! positions until one of their vertices takes its turn, and can let two of them meet. The port
//! does the same in both modes (it keeps the earlier tries of the iteration and works those lists
//! out): on recon-all's surfaces looking where the faces are brings nothing, since the end of the
//! placement removes the faces that meet either way. [`Stepper::where_they_are`] looks there, for
//! the tests that measure it.
//!
//! FS-1861: a vertex of a box whose changed step would leave the box is put off to the last group
//! by FreeSurfer, but its lists are linked wrongly: the last group is then replaced by the rest of
//! the box's own list (moved a second time) and never moves. `reproduce` does the same as one
//! thread does; by default the vertex is put in front of the last group, which is what the code
//! means. Both run FreeSurfer's one-by-one loop ([`Stepper::one_by_one`]), as do surfaces with
//! coordinates or faces out of the ordinary and a diagnostic vertex's lines.

// The loops over the three axes index several points at once.
#![allow(clippy::needless_range_loop)]

use larmorx_core::defects::{FS_1861, Notices};
use larmorx_freesurfer_core::cstd::fmt_f;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::Fatal;
use larmorx_freesurfer_surf::coords::Io;
use larmorx_freesurfer_surf::mht::{Mht, VOXEL_RES, triangle_voxels};
use larmorx_freesurfer_surf::mris::Mris;
use larmorx_freesurfer_surf::nearfaces::{
    Batch, FAR, Grid, Item, LANES, MAX_BOX, TAME, VoxBox, apart, box_of, dot, meet, one_side,
    plane, vox_box,
};
use larmorx_freesurfer_surf::par;
use larmorx_freesurfer_surf::views::CURRENT_VERTICES;

use crate::layout::Layout;

/// `MRISAsynchronousTimeStep_optionalDxDyDzUpdate_numSubvolsPerEdge`.
const PER_EDGE: i32 = 4;
/// The group of the vertices not deep inside one box (`numSubvolsPerThread - 1`).
const SHARED: u32 = 64;
/// `MIN_NBR_DIST`.
const MIN_NBR_DIST: f64 = 0.01;
/// The rank of a vertex without a turn (ripped, or without faces).
const NO_TURN: u32 = u32::MAX;
/// The farthest (mm, along an axis) that a corner of a face near one of a vertex's can be from the
/// vertex: the box of the vertex's faces is less than two of [`TAME`] voxels long, the near face's
/// one (of a table of 1 mm: times its resolution above that).
const NEAR_REACH: f32 = 3.0 * TAME as f32 + 4.0;
/// The bits of a vertex number in a rank.
const VNO_BITS: u32 = 25;
type P = [f32; 3];

/// A surface in motion, its vertices by their places in a [`Layout`].
#[derive(Debug, Default)]
pub struct Motion {
    pub pos: Vec<P>,
    /// The gradient (`dx`, `dy`, `dz`), which a moved vertex's step replaces.
    pub grad: Vec<P>,
    /// The step (`odx`, `ody`, `odz`).
    pub od: Vec<P>,
    pub cropped: Vec<i32>,
    pub rip: Vec<bool>,
}

impl Motion {
    /// The columns of `mris`.
    pub fn of(mris: &Mris, lay: &Layout) -> Motion {
        let mut m = Motion::default();
        m.read(mris, lay);
        m
    }

    /// The columns read from the surface.
    pub fn read(&mut self, mris: &Mris, lay: &Layout) {
        *self = Motion::default();
        for &v in &lay.vno {
            let v = mris.vertex(v as usize);
            self.pos.push([v.x, v.y, v.z]);
            self.grad.push([v.dx, v.dy, v.dz]);
            self.od.push([v.odx, v.ody, v.odz]);
            self.cropped.push(v.cropped);
            self.rip.push(v.ripflag != 0);
        }
    }

    /// The positions alone put into the surface, or read from it.
    pub fn put_positions(&self, mris: &mut Mris, lay: &Layout, threads: usize) {
        let n = lay.len();
        let ps = par::parts(threads, n);
        let verts = &mut mris.vertices.as_mut().expect("MRIS::vertices is NULL")[..n];
        par::run_parts(&ps, par::cut(verts, &ps), |lo, _, vs| {
            for (v, &i) in vs.iter_mut().zip(&lay.at[lo..]) {
                [v.x, v.y, v.z] = self.pos[i as usize];
            }
        });
    }

    pub fn take_positions(&mut self, mris: &Mris, lay: &Layout, threads: usize) {
        let ps = par::parts(threads, lay.len());
        par::run_parts(&ps, par::cut(&mut self.pos, &ps), |lo, _, ps| {
            for (p, &v) in ps.iter_mut().zip(&lay.vno[lo..]) {
                let v = mris.vertex(v as usize);
                *p = [v.x, v.y, v.z];
            }
        });
    }

    /// The columns (but the flags) put into the surface.
    pub fn write(&self, mris: &mut Mris, lay: &Layout, threads: usize) {
        let n = lay.len();
        let ps = par::parts(threads, n);
        let verts = &mut mris.vertices.as_mut().expect("MRIS::vertices is NULL")[..n];
        par::run_parts(&ps, par::cut(verts, &ps), |lo, _, vs| {
            for (v, &i) in vs.iter_mut().zip(&lay.at[lo..]) {
                let i = i as usize;
                [v.x, v.y, v.z] = self.pos[i];
                [v.dx, v.dy, v.dz] = self.grad[i];
                [v.odx, v.ody, v.odz] = self.od[i];
                v.cropped = self.cropped[i];
            }
        });
    }
}

/// Where a vertex is before and after its turn, and when that comes.
#[derive(Clone, Copy, Debug)]
#[repr(align(32))]
struct Turn {
    /// Before, after.
    at: [P; 2],
    rank: u32,
}

impl Turn {
    /// Where it is at the turn of rank `rank`.
    #[inline]
    fn seen(&self, rank: u32) -> P {
        self.at[usize::from(self.rank < rank)]
    }
}

/// A vertex's turn evaluated.
#[derive(Clone, Copy, Debug, Default)]
struct Moved {
    /// `odx`, `ody`, `odz` after it.
    od: P,
    new: P,
    /// The step was refused: the vertex's face and the other face that would have met.
    filled: Option<(u32, u32)>,
    /// A neighbour was near enough to turn the step.
    near: bool,
    /// FS-1861: the changed step leaves the vertex's box.
    leaves: bool,
    /// FS-1862: the pairs of faces the table shows otherwise than one of the current positions.
    missed: u32,
    extra: u32,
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

/// A face near a vertex: its corners and where they are at the vertex's turn.
#[derive(Clone, Copy)]
struct Near {
    corners: [u32; 3],
    p: [[f64; 3]; 3],
}

/// A vertex's face with the vertex moved: its corners, places and voxels.
struct Side {
    fno: u32,
    corners: [u32; 3],
    p: [P; 3],
    vox: VoxBox,
}

/// The arrays one thread reuses from vertex to vertex.
struct Scratch {
    g: Globals,
    near: Vec<Item>,
    batch: Box<Batch>,
    sides: Vec<Side>,
    /// The vertices whose face near the face in hand is to be looked at ([`Ctx::now_meet`]).
    asked: Vec<(u32, Item)>,
    /// Faces that meet where FreeSurfer's outdated table does not show it, and that it shows
    /// where a table of the current positions would not (FS-1862).
    missed: u32,
    extra: u32,
}

impl Scratch {
    fn new(g: &Globals) -> Scratch {
        let mut g = g.clone();
        g.notices = Notices::new(g.notices.mode());
        Scratch {
            g,
            near: Vec::new(),
            batch: Box::default(),
            sides: Vec::new(),
            asked: Vec::new(),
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
#[derive(Debug, Default)]
pub struct Stepper {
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
    slow: bool,
    /// The faces looked for where they are at every try (FS-1862 corrected). No program sets it:
    /// what the correction would change is measured with it.
    pub where_they_are: bool,
    /// The resolution of FreeSurfer's table of faces (mm).
    res: f32,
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
fn update_od(d: P, od: &mut P, momentum: f32, delta_t: f32, max_mag: f32) {
    let mut o: P = std::array::from_fn(|k| delta_t * d[k] + momentum * od[k]);
    let mag = f64::from((o[0] * o[0] + o[1] * o[1] + o[2] * o[2]).sqrt());
    if mag > f64::from(max_mag) {
        let m = f64::from(max_mag) / mag;
        o = o.map(|x| (f64::from(x) * m) as f32);
    }
    *od = o;
}

/// The smallest and largest of `a` and `b` as the C swaps them.
#[inline]
fn ends(a: f32, b: f32) -> (f32, f32) {
    if a > b { (b, a) } else { (a, b) }
}

/// The part of `od` towards each neighbour not farther than `near` removed
/// (`mrisRemoveNeighborGradientComponent`): the new step, whether `ok` took every change, and
/// whether a neighbour was that near.
#[inline]
fn without_near_neighbours(
    x: P,
    mut od: P,
    near: f32,
    nbrs: impl Iterator<Item = P>,
    ok: impl Fn(P) -> bool,
    mut say: impl FnMut(P, P),
) -> (P, bool, bool) {
    let mut close = false;
    for n in nbrs {
        let dist = distance(n, x);
        if dist <= near {
            close = true;
            let d = [n[0] - x[0], n[1] - x[1], n[2] - x[2]].map(|c| c / dist);
            let dot = d[0] * od[0] + d[1] * od[1] + d[2] * od[2];
            if dot > 0.0 {
                let new = [od[0] - dot * d[0], od[1] - dot * d[1], od[2] - dot * d[2]];
                if !ok(new) {
                    return (od, false, close);
                }
                say(od, new);
                od = new;
            }
        }
    }
    (od, true, close)
}

/// The box of the voxels, `res` mm wide, of FreeSurfer's table around a box in mm (`x / res + 1000`;
/// a little widened, as [`vox_box`]'s, and by the division's rounding). Two faces its lists show to
/// each other share one: at any other width than the table's, two faces apart that `tri_tri_intersect`
/// takes for crossing ones could be missed.
#[inline]
fn voxels(lo: P, hi: P, res: f32) -> VoxBox {
    if res == 1.0 {
        return vox_box(lo, hi);
    }
    vox_box(lo.map(|x| x / res - 1e-4), hi.map(|x| x / res + 1e-4))
}

/// Whether a box leaves the table (1,000 voxels to each side; at 1 mm no coordinate does, [`FAR`]).
#[inline]
fn beyond(lo: P, hi: P, res: f32) -> bool {
    let out = |x: f32| (x / res).abs() >= 999.0 || res.is_nan();
    res != 1.0 && (lo.into_iter().any(out) || hi.into_iter().any(out))
}

/// The distance between two points, in `float`.
#[inline]
fn distance(a: P, b: P) -> f32 {
    let d = [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()
}

/// What every evaluation of a step reads (every index a place).
struct Ctx<'a> {
    topo: &'a Layout,
    tries: &'a [Vec<Turn>],
    /// The current try's turns.
    turns: &'a [Turn],
    /// Each vertex's step before its turn.
    od: &'a [P],
    grid: &'a Grid,
    sub: Boxes,
    near: f32,
    /// No face's box is longer than [`TAME`] voxels.
    tame: bool,
    where_they_are: bool,
    /// The table's resolution ([`Stepper::set_resolution`]).
    res: f32,
}

impl Ctx<'_> {
    /// Where `u` is at the turn of rank `rank`.
    #[inline]
    fn at(&self, u: u32, rank: u32) -> P {
        self.turns[u as usize].seen(rank)
    }

    /// Vertex `vno`'s turn.
    fn turn(&self, vno: usize, s: &mut Scratch) -> Result<Moved, Fatal> {
        let topo = self.topo;
        let t = self.turns[vno];
        let x = t.at[0];
        let svi = t.rank >> VNO_BITS;
        let mut m = Moved::default();
        let stays;
        (m.od, stays, m.near) = without_near_neighbours(
            x,
            self.od[vno],
            self.near,
            topo.ring
                .list(vno)
                .iter()
                .map(|&u| self.at(u as u32, t.rank)),
            |new| svi == SHARED || self.sub.of(plus(x, new)) == svi,
            |_, _| {},
        );
        if !stays {
            m.new = x;
            m.leaves = true;
            return Ok(m);
        }
        m.new = plus(x, m.od);
        (s.missed, s.extra) = (0, 0);
        m.filled = self.filled(vno, t.rank, m.new, s)?;
        (m.missed, m.extra) = (s.missed, s.extra);
        if m.filled.is_some() {
            m.od = [0.0; 3];
            m.new = plus(x, m.od);
        }
        Ok(m)
    }

    /// The vertices whose turn may be another one now that vertex `v` has moved to another place
    /// at its own, put in `found`: of its later neighbours all but those surely refused again; of
    /// the later corners of the faces near its own, those that were refused because of one of its
    /// faces and those that moved and now meet one.
    fn affected(
        &self,
        v: u32,
        boxes: &[VoxBox],
        out: &[Moved],
        changed: &impl Fn(u32) -> bool,
        s: &mut Scratch,
        found: &mut Vec<u32>,
    ) -> Result<(), Fatal> {
        let topo = self.topo;
        let rank = self.turns[v as usize].rank;
        let later = |w: u32| {
            let r = self.turns[w as usize].rank;
            r > rank && r != NO_TURN
        };
        let ring = topo.ring.list(v as usize);
        for &w in ring {
            let w = w as u32;
            if later(w) && !self.refused_again(w as usize, &out[w as usize], changed) {
                found.push(w);
            }
        }
        let own = || {
            let faces = topo.faces_of(v as usize).iter();
            faces.copied().filter(|&g| !topo.face_rip[g as usize])
        };
        // the faces near any of its own (looked up once), with each later corner that moved
        let around = own().map(|g| boxes[g as usize]);
        let Some(around) = around.reduce(|a, b| a.with(&b)) else {
            return Ok(());
        };
        let mut near = std::mem::take(&mut s.near);
        self.grid.near(around, &mut near);
        s.asked.clear();
        for &h in &near {
            for w in topo.corners[h.fno()] {
                if !later(w) {
                    continue;
                }
                match out[w as usize].filled {
                    None => s.asked.push((w, h)),
                    // (another vertex of the two faces is another call's)
                    Some((_, by)) => {
                        if topo.corners[by as usize].contains(&v) && found.last() != Some(&w) {
                            found.push(w);
                        }
                    }
                }
            }
        }
        s.near = near;
        let asked = std::mem::take(&mut s.asked);
        for part in asked.chunks(LANES) {
            self.now_meet(v, part, boxes, own(), s, found)?;
        }
        s.asked = asked;
        Ok(())
    }

    /// The vertices of `part` (each with one of its faces, not one of `v`'s) that moved at their
    /// turn and whose face meets one of the faces `own` of vertex `v` then, put in `found`.
    fn now_meet(
        &self,
        v: u32,
        part: &[(u32, Item)],
        boxes: &[VoxBox],
        own: impl Iterator<Item = u32>,
        s: &mut Scratch,
        found: &mut Vec<u32>,
    ) -> Result<(), Fatal> {
        let topo = self.topo;
        let o = self.turns[v as usize].at[1];
        let near_reach = NEAR_REACH * self.res.max(1.0);
        let mut rank = [0u32; LANES];
        s.batch.n = 0;
        for (&(w, h), rank) in part.iter().zip(&mut rank) {
            let turn = &self.turns[w as usize];
            *rank = turn.rank;
            let hc = topo.corners[h.fno()];
            let p = hc.map(|c| {
                if c == w {
                    turn.at[1]
                } else {
                    self.at(c, turn.rank)
                }
            });
            s.batch.put(h, hc, p, o);
        }
        if self.tame {
            s.batch.planes(near_reach);
        }
        let mut again = [false; LANES];
        for g in own {
            // (a face that shares a corner with this one never meets it)
            let gc = topo.corners[g as usize];
            s.batch.cannot_meet(&gc, &boxes[g as usize]);
            if self.tame {
                // where the face is at each turn: one of a few places
                let base = s.batch.out;
                let t = gc.map(|c| &self.turns[c as usize]);
                let mut when = [0u8; LANES];
                for (when, &rank) in when[..part.len()].iter_mut().zip(&rank) {
                    *when = (0..3).fold(0, |b, k| b | u8::from(t[k].rank < rank) << k);
                }
                let (mut out, mut done) = (base, 0u8);
                for i in 0..part.len() {
                    let now = when[i];
                    if done >> now & 1 != 0 || base[i] != 0 {
                        continue;
                    }
                    done |= 1 << now;
                    let p: [P; 3] = std::array::from_fn(|k| t[k].at[usize::from(now >> k & 1)]);
                    s.batch.out = [0; LANES];
                    s.batch.one_side_for_certain(&p, o, near_reach);
                    for ((out, b), &when) in out.iter_mut().zip(&s.batch.out).zip(&when) {
                        *out |= b * u32::from(when == now);
                    }
                }
                s.batch.out = out;
            }
            for (i, &(w, h)) in part.iter().enumerate() {
                if s.batch.out[i] == 0 && !again[i] && self.now_meets(w, h.fno() as u32, g, s)? {
                    again[i] = true;
                    found.push(w);
                }
            }
        }
        Ok(())
    }

    /// Whether the face `h` of vertex `w`, which moved at its turn, meets the face `g` then.
    fn now_meets(&self, w: u32, h: u32, g: u32, s: &mut Scratch) -> Result<bool, Fatal> {
        let t = &self.turns[w as usize];
        let v = self.topo.corners[h as usize]
            .map(|c| if c == w { t.at[1] } else { self.at(c, t.rank) });
        let corners = self.topo.corners[g as usize];
        let p = corners.map(|c| self.at(c, t.rank));
        let (v64, u) = (v.map(|p| p.map(f64::from)), p.map(|p| p.map(f64::from)));
        let (n, d) = plane(v64);
        let du = u.map(|u| dot(n, u) + d);
        if one_side(du) {
            return Ok(false);
        }
        Ok(meet(v64, n, du, u, self.tame && apart(v, p))
            && self.listed(v64, Near { corners, p: u }, t.rank, s)?)
    }

    /// Whether the turn `m` of vertex `w`, refused, is refused again whatever the vertices
    /// `changed` have just become: neither of the two faces that would meet has one, and none of
    /// its neighbours turns its step.
    fn refused_again(&self, w: usize, m: &Moved, changed: &impl Fn(u32) -> bool) -> bool {
        let Some((f, g)) = m.filled else {
            return false;
        };
        let topo = self.topo;
        let t = self.turns[w];
        let same = |f: u32| !topo.corners[f as usize].iter().any(|&c| changed(c));
        !m.near
            && same(f)
            && same(g)
            && topo.ring.list(w).iter().all(|&u| {
                !changed(u as u32) || distance(self.at(u as u32, t.rank), t.at[0]) > self.near
            })
    }

    /// `MHTisVectorFilled`: whether a face of `vno`, moved to `new`, meets a face the table lists
    /// in its voxels that shares no corner with it.
    fn filled(
        &self,
        vno: usize,
        rank: u32,
        new: P,
        s: &mut Scratch,
    ) -> Result<Option<(u32, u32)>, Fatal> {
        let topo = self.topo;
        let me = vno as u32;
        s.sides.clear();
        let (mut lo, mut hi) = (new, new);
        for &f in topo.faces_of(vno) {
            let corners = topo.corners[f as usize];
            let p = corners.map(|c| if c == me { new } else { self.at(c, rank) });
            let (a, b) = box_of(p);
            for k in 0..3 {
                lo[k] = lo[k].min(a[k]);
                hi[k] = hi[k].max(b[k]);
            }
            s.sides.push(Side {
                fno: f,
                corners,
                p,
                vox: voxels(a, b, self.res),
            });
        }
        self.grid.near(voxels(lo, hi, self.res), &mut s.near);
        // the farthest a near face can be from the vertex, along an axis
        let reach = (0..3)
            .map(|k| (hi[k] - new[k]).max(new[k] - lo[k]))
            .fold(0.0, f32::max)
            + (TAME as f32 + 2.0) * self.res.max(1.0);
        let mut next = 0;
        while next < s.near.len() {
            let b = &mut *s.batch;
            b.n = 0;
            while next < s.near.len() && b.n < LANES {
                let g = s.near[next];
                next += 1;
                let fno = g.fno();
                let corners = topo.corners[fno];
                // (the vertex's own faces share it with every moved one; ripped faces are not in
                // the table)
                if corners.contains(&me) || topo.face_rip[fno] {
                    continue;
                }
                b.put(g, corners, corners.map(|u| self.at(u, rank)), new);
            }
            if self.tame {
                b.planes(reach);
            }
            let met = self.batch_meets(me, rank, new, reach, s)?;
            if met.is_some() {
                return Ok(met);
            }
        }
        Ok(None)
    }

    /// Whether a moved face of `me` (`s.sides`) meets a face of the batch the table lists.
    fn batch_meets(
        &self,
        me: u32,
        rank: u32,
        new: P,
        reach: f32,
        s: &mut Scratch,
    ) -> Result<Option<(u32, u32)>, Fatal> {
        let topo = self.topo;
        for j in 0..s.sides.len() {
            let f = &s.sides[j];
            // (none of the near faces has the vertex itself)
            let mut shared = [u32::MAX; 2];
            for (s, c) in shared
                .iter_mut()
                .zip(f.corners.into_iter().filter(|&c| c != me))
            {
                *s = c;
            }
            s.batch.cannot_meet(&shared, &f.vox);
            if self.tame {
                s.batch.one_side_for_certain(&f.p, new, reach);
            }
            let mut exact = None;
            for i in 0..s.batch.n {
                if s.batch.out[i] != 0 {
                    continue;
                }
                let f = &s.sides[j];
                let corners = topo.corners[s.batch.item[i].fno()];
                let (v, m, d) = *exact.get_or_insert_with(|| {
                    let v = f.p.map(|p| p.map(f64::from));
                    let (m, d) = plane(v);
                    (v, m, d)
                });
                let p = corners.map(|u| self.at(u, rank));
                let u = p.map(|p| p.map(f64::from));
                // a face wholly on one side of the moved one does not meet it
                let du = u.map(|u| dot(m, u) + d);
                if one_side(du) {
                    continue;
                }
                if meet(v, m, du, u, self.tame && apart(f.p, p))
                    && self.listed(v, Near { corners, p: u }, rank, s)?
                {
                    return Ok(Some((s.sides[j].fno, s.batch.item[i].fno() as u32)));
                }
            }
        }
        Ok(None)
    }

    /// Whether FreeSurfer's table lists the face `near` in one of the voxels of the triangle `v`
    /// at the turn of rank `rank`: the face's voxels when the table was made, then at the turn of
    /// each of its corners those of its place taken out and those of its new place put in (the
    /// earlier tries of the iteration first, whose ends the table keeps); or whether they
    /// share a voxel where they are (FS-1862, [`Stepper::where_they_are`]).
    fn listed(
        &self,
        v: [[f64; 3]; 3],
        near: Near,
        rank: u32,
        s: &mut Scratch,
    ) -> Result<bool, Fatal> {
        let mut sink = std::io::sink();
        let mine = triangle_voxels(&mut s.g, &mut sink, self.res, v)?;
        let now = triangle_voxels(&mut s.g, &mut sink, self.res, near.p)?;
        let share = |l: &[[i32; 3]]| l.iter().any(|x| mine.contains(x));
        if self.tries.len() == 1 {
            return Ok(share(&now));
        }
        let mut list: Vec<[i32; 3]> = Vec::new();
        for (k, turns) in self.tries.iter().enumerate() {
            let last = k + 1 == self.tries.len();
            let t = near.corners.map(|c| turns[c as usize]);
            let mut p = t.map(|t| t.at[0].map(f64::from));
            if k == 0 {
                list = triangle_voxels(&mut s.g, &mut sink, self.res, p)?;
            }
            let mut order = [0usize, 1, 2];
            order.sort_by_key(|&i| t[i].rank);
            for i in order {
                if t[i].rank == NO_TURN || (last && t[i].rank >= rank) {
                    continue;
                }
                let before = triangle_voxels(&mut s.g, &mut sink, self.res, p)?;
                list.retain(|x| !before.contains(x));
                p[i] = t[i].at[1].map(f64::from);
                for x in triangle_voxels(&mut s.g, &mut sink, self.res, p)? {
                    if !list.contains(&x) {
                        list.push(x);
                    }
                }
            }
        }
        let (r, fresh) = (share(&list), share(&now));
        s.missed += u32::from(fresh && !r);
        s.extra += u32::from(r && !fresh);
        Ok(if self.where_they_are { fresh } else { r })
    }
}

impl Stepper {
    /// The steps of a positioning; `slow`: every one vertex after vertex.
    pub fn new(slow: bool) -> Stepper {
        Stepper {
            slow,
            res: VOXEL_RES,
            ..Default::default()
        }
    }

    /// The table of faces made at `res` mm from the next iteration on
    /// (`MHTcreateFaceTable_Resolution`), not at [`VOXEL_RES`].
    pub fn set_resolution(&mut self, res: f32) {
        self.res = res;
    }

    /// A new iteration: the table of faces made again from the current positions
    /// (`MHTcreateFaceTable`).
    pub fn begin(&mut self) {
        self.tries.clear();
        self.table = None;
    }

    /// `mrisAsynchronousTimeStep(mris, momentum, delta_t, mht, max_mag)` with the table of the
    /// iteration, on the columns `m`: every vertex's step computed from its gradient, ripped
    /// vertices' too, then each unripped vertex with faces moved in turn (the module's text); a
    /// moved vertex's gradient becomes its step. `mris` gives its voxel size, and lends its records
    /// to the one-by-one path. (The current distances, which FreeSurfer frees first, are the
    /// caller's to free.) Returns `delta_t`.
    #[allow(clippy::too_many_arguments)]
    pub fn step(
        &mut self,
        g: &mut Globals,
        io: &mut Io,
        mris: &mut Mris,
        lay: &Layout,
        m: &mut Motion,
        momentum: f32,
        delta_t: f32,
        max_mag: f32,
    ) -> Result<f64, Fatal> {
        self.counts.steps += 1;
        let n = lay.len();
        if n == 0 {
            return Ok(f64::from(delta_t));
        }
        let ps = par::parts(g.threads, n);
        // the steps, and the box of every vertex's possible places
        let (pos, grad) = (&m.pos, &m.grad);
        let ranges = par::run_parts(&ps, par::cut(&mut m.od, &ps), |at, _, ods| {
            let mut lo = [1e8f32; 3];
            let mut hi = [-1e8f32; 3];
            let mut plain = true;
            for (i, od) in ods.iter_mut().enumerate() {
                let o = pos[at + i];
                update_od(grad[at + i], od, momentum, delta_t, max_mag);
                for k in 0..3 {
                    let (a, b) = ends(o[k], o[k] + od[k]);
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
        let (mut lo, mut hi, mut plain) = (ranges[0].0, ranges[0].1, n < 1 << VNO_BITS);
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
        let group = groups(lay, m, &sub, g.threads);
        let diag = usize::try_from(g.gdiag_no).is_ok_and(|d| d < n);
        if !self.slow
            && !diag
            && plain
            && self.table.is_none()
            && self.at_once(g, lay, m, &group, &sub, near)?
        {
            return Ok(f64::from(delta_t));
        }
        m.write(mris, lay, g.threads);
        let mut by_vertex = vec![NO_TURN; n];
        for (i, &v) in lay.vno.iter().enumerate() {
            by_vertex[v as usize] = group[i];
        }
        self.one_by_one(g, io, mris, lay, &by_vertex, &sub, near)?;
        m.read(mris, lay);
        Ok(f64::from(delta_t))
    }

    /// The step with every vertex evaluated at once (the module's text); `false`, with the surface
    /// as it was, when a face's box is too large or a vertex leaves its box (FS-1861).
    fn at_once(
        &mut self,
        g: &Globals,
        topo: &Layout,
        m: &mut Motion,
        group: &[u32],
        sub: &Boxes,
        near: f32,
    ) -> Result<bool, Fatal> {
        let n = topo.len();
        let threads = g.threads;
        let (old, od, cropped) = (&m.pos, &m.od, &m.cropped);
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
                at: [[0.0; 3]; 2],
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
                t.at = [o, o];
                let (mut a, mut b) = (o, o);
                if group[v] != NO_TURN {
                    t.rank = group[v] << VNO_BITS | topo.vno[v];
                    // (a vertex refused at its last turn is expected to be refused again)
                    let step = plus(o, d);
                    t.at[1] = if cropped[v] == 0 {
                        step
                    } else {
                        plus(o, [0.0; 3])
                    };
                    for k in 0..3 {
                        (a[k], b[k]) = ends(o[k], step[k]);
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
        let (reach, res) = (&self.reach, self.res);
        let large = par::run_parts(&fps, par::cut(&mut self.boxes, &fps), |lo, _, bs| {
            let (mut large, mut tame) = (false, true);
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
                *b = voxels(a, z, res);
                large |= b.count() > MAX_BOX || beyond(a, z, res);
                tame &= b.tame();
            }
            (large, tame)
        });
        if large.iter().any(|l| l.0) {
            return Ok(false);
        }
        let tame = large.iter().all(|l| l.1);
        self.grid.fill(&self.boxes, threads);
        self.tries.push(turns);
        self.out.resize(n, Moved::default());

        // every turn, each earlier one as expected
        let mut again = 0u64;
        let mut changed: Vec<u32> = Vec::new();
        {
            let ctx = Ctx {
                topo,
                tries: &self.tries,
                turns: self.tries.last().expect("the current try"),
                od,
                grid: &self.grid,
                sub: *sub,
                near,
                tame,
                where_they_are: self.where_they_are,
                res: self.res,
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
                    *o = ctx.turn(v, &mut s)?;
                    if o.leaves || bits(o.new) != bits(ctx.turns[v].at[1]) {
                        diff.push(v as u32);
                    }
                }
                Ok::<_, Fatal>(diff)
            });
            for d in done {
                changed.extend(d?);
            }
        }
        // the turns that see a changed one, until none changes
        self.stamp.resize(n, 0);
        let mut leaves = false;
        while !changed.is_empty() {
            let turns = self.tries.last_mut().expect("the current try");
            self.round = self.round.wrapping_add(1);
            if self.round == 0 {
                self.stamp.fill(0);
                self.round = 1;
            }
            let new = self.round;
            for &v in &changed {
                let v = v as usize;
                leaves |= self.out[v].leaves;
                turns[v].at[1] = self.out[v].new;
                self.stamp[v] = new;
            }
            if leaves {
                break;
            }
            let ctx = Ctx {
                topo,
                tries: &self.tries,
                turns: self.tries.last().expect("the current try"),
                od,
                grid: &self.grid,
                sub: *sub,
                near,
                tame,
                where_they_are: self.where_they_are,
                res: self.res,
            };
            // (short lists of long work: parts from 256 items on)
            let pieces = |n: usize| -> Vec<(usize, usize)> {
                let t = if n < 256 { 1 } else { threads.max(1) };
                (0..t).map(|k| (k * n / t, (k + 1) * n / t)).collect()
            };
            let cp = pieces(changed.len());
            let (boxes, stamp, out) = (&self.boxes, &self.stamp, &self.out);
            let has_new = |u: u32| stamp[u as usize] == new;
            let items = cp.iter().map(|_| Scratch::new(g)).collect();
            let found = par::run_parts(&cp, items, |lo, hi, mut s| {
                let mut found: Vec<u32> = Vec::new();
                for &v in &changed[lo..hi] {
                    ctx.affected(v, boxes, out, &has_new, &mut s, &mut found)?;
                }
                Ok::<_, Fatal>(found)
            });
            let mut look: Vec<u32> = Vec::new();
            for f in found {
                look.extend(f?);
            }
            look.sort_unstable();
            look.dedup();
            let lp = pieces(look.len());
            let items = lp.iter().map(|_| Scratch::new(g)).collect();
            let done = par::run_parts(&lp, items, |lo, hi, mut s| {
                let mut all = Vec::new();
                for &w in &look[lo..hi] {
                    all.push((w, ctx.turn(w as usize, &mut s)?));
                }
                Ok::<_, Fatal>(all)
            });
            let mut next = Vec::new();
            for d in done {
                for (w, m) in d? {
                    again += 1;
                    if m.leaves || bits(m.new) != bits(ctx.turns[w as usize].at[1]) {
                        next.push(w);
                    }
                    self.out[w as usize] = m;
                }
            }
            changed = next;
        }
        if leaves {
            self.tries.pop();
            return Ok(false);
        }
        self.counts.again += again;
        // the surface moved
        let turns = self.tries.last().expect("the current try");
        let out = &self.out;
        let items: Vec<_> = par::cut(&mut m.pos, &ps)
            .into_iter()
            .zip(par::cut(&mut m.grad, &ps))
            .zip(par::cut(&mut m.od, &ps))
            .zip(par::cut(&mut m.cropped, &ps))
            .collect();
        let filled = par::run_parts(&ps, items, |lo, _, (((pos, grad), od), cropped)| {
            let (mut filled, mut missed, mut extra) = (0u64, 0, 0);
            for i in 0..pos.len() {
                if turns[lo + i].rank == NO_TURN {
                    continue;
                }
                let m = &out[lo + i];
                missed += u64::from(m.missed);
                extra += u64::from(m.extra);
                if m.filled.is_some() {
                    cropped[i] = cropped[i].wrapping_add(1);
                    filled += 1;
                } else {
                    cropped[i] = 0;
                }
                (pos[i], od[i], grad[i]) = (m.new, m.od, m.od);
            }
            (filled, missed, extra)
        });
        for (f, m, e) in filled {
            self.counts.filled += f;
            self.counts.missed += m;
            self.counts.extra += e;
        }
        Ok(true)
    }

    /// FreeSurfer's table as the iteration's earlier tries left it (FS-1862), or one of the current
    /// positions with [`Stepper::where_they_are`].
    fn table_after_tries(
        &mut self,
        g: &mut Globals,
        io: &mut Io,
        mris: &mut Mris,
        lay: &Layout,
    ) -> Result<Mht, Fatal> {
        if let Some(t) = self.table.take() {
            return Ok(t);
        }
        if self.tries.is_empty() || self.where_they_are {
            return Mht::create_face_table_resolution(g, io.err, mris, CURRENT_VERTICES, self.res);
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
            for (i, t) in turns.iter().enumerate() {
                put(mris, lay.vno[i] as usize, t.at[0]);
            }
            let table = match &mut table {
                Some(t) => t,
                None => table.insert(Mht::create_face_table_resolution(
                    g,
                    io.err,
                    mris,
                    CURRENT_VERTICES,
                    self.res,
                )?),
            };
            let mut order: Vec<usize> = (0..n).filter(|&v| turns[v].rank != NO_TURN).collect();
            order.sort_by_key(|&v| turns[v].rank);
            for i in order {
                let v = lay.vno[i] as usize;
                table.remove_all_faces(g, io.err, mris, v as i32)?;
                put(mris, v, turns[i].at[1]);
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
    #[allow(clippy::too_many_arguments)]
    fn one_by_one(
        &mut self,
        g: &mut Globals,
        io: &mut Io,
        mris: &mut Mris,
        lay: &Layout,
        group: &[u32],
        sub: &Boxes,
        near: f32,
    ) -> Result<(), Fatal> {
        self.counts.one_by_one += 1;
        let mut table = self.table_after_tries(g, io, mris, lay)?;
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
                let stays = one_vertex(
                    g,
                    io,
                    mris,
                    &mut table,
                    vno,
                    (s != SHARED).then_some((s, sub)),
                    near,
                )?;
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
        if !self.where_they_are {
            self.table = Some(table);
        }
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
    let (od, stays, _) = without_near_neighbours(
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
fn groups(lay: &Layout, m: &Motion, sub: &Boxes, threads: usize) -> Vec<u32> {
    let mut of_face = vec![0u32; lay.corners.len()];
    let ps = par::parts(threads, of_face.len());
    par::run_parts(&ps, par::cut(&mut of_face, &ps), |lo, _, fs| {
        for (s, corners) in fs.iter_mut().zip(&lay.corners[lo..]) {
            let (mut a, mut b) = ([0f32; 3], [0f32; 3]);
            for (c, &i) in corners.iter().enumerate() {
                let (o, d) = (m.pos[i as usize], m.od[i as usize]);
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
    let mut out = vec![NO_TURN; lay.len()];
    let ps = par::parts(threads, out.len());
    par::run_parts(&ps, par::cut(&mut out, &ps), |lo, _, os| {
        for (i, o) in os.iter_mut().enumerate() {
            let fs = lay.faces_of(lo + i);
            if m.rip[lo + i] || fs.is_empty() {
                continue;
            }
            let s = of_face[fs[0] as usize];
            *o = if fs[1..].iter().all(|&f| of_face[f as usize] == s) {
                s
            } else {
                SHARED
            };
        }
    });
    out
}
